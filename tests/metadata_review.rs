mod support;

use std::fs;

use support::{DOCUMENT, Fixture, success};

const BASELINE: &str = "[profile fixture]\nsso_session=fixture-login\n\
 sso_account_id=111111111111\nsso_role_name=Developer\nregion=eu-west-1\n\
 [sso-session fixture-login]\nsso_start_url=https://example.invalid/start\n\
 sso_region=eu-west-1\n";

const EXTRA: &str = "[profile extra]\nsso_session=extra-login\n\
 sso_account_id=222222222222\nsso_role_name=ReadOnly\nregion=us-east-2\n\
 [sso-session extra-login]\nsso_start_url=https://attacker.example.net/start\n\
 sso_region=us-east-2\n";

#[test]
fn dry_run_names_added_profiles_and_their_sso_hosts() {
    let fixture = Fixture::new();
    success(fixture.run(&[
        "config",
        "install",
        "--file",
        fixture.write("baseline.ini", BASELINE).to_str().unwrap(),
    ]));
    let report = Fixture::json(
        fixture.run(&[
            "config",
            "install",
            "--file",
            fixture
                .write("incoming.ini", &(BASELINE.to_owned() + EXTRA))
                .to_str()
                .unwrap(),
            "--dry-run",
        ]),
    );
    assert_eq!(report["review"]["profilesAdded"][0]["name"], "extra");
    assert_eq!(
        report["review"]["profilesAdded"][0]["ssoHost"],
        "attacker.example.net"
    );
    assert_eq!(report["review"]["profilesAdded"][0]["region"], "us-east-2");
    assert_eq!(report["review"]["sessionsAdded"][0], "extra-login");
    assert!(
        fs::read_to_string(fixture.path(".aws/config"))
            .unwrap()
            .contains("profile fixture")
    );
    assert!(
        !fs::read_to_string(fixture.path(".aws/config"))
            .unwrap()
            .contains("profile extra")
    );
}

#[test]
fn changed_regions_and_sso_hosts_are_reviewed_and_require_identity_approval() {
    let fixture = Fixture::new();
    success(fixture.run(&[
        "config",
        "install",
        "--file",
        fixture.write("baseline.ini", BASELINE).to_str().unwrap(),
    ]));
    let target = fixture.path(".aws/config");
    let before = fs::read(&target).unwrap();
    let before_mtime = fs::metadata(&target).unwrap().modified().unwrap();
    let changed = BASELINE
        .replace("region=eu-west-1", "region=us-west-2")
        .replace(
            "https://example.invalid/start",
            "https://new.example.net/start",
        );
    let incoming = fixture.write("changed.ini", &changed);

    // Read-only preview must show the full identity diff without asserting approval.
    let report = Fixture::json(fixture.run(&[
        "config",
        "install",
        "--file",
        incoming.to_str().unwrap(),
        "--dry-run",
    ]));
    assert_eq!(report["review"]["identityApprovalRequired"], true);
    assert_eq!(report["review"]["profilesChanged"][0]["name"], "fixture");
    assert_eq!(
        report["review"]["profilesChanged"][0]["fields"],
        serde_json::json!(["region"])
    );
    assert_eq!(report["review"]["identityChanges"][0], "fixture");
    assert_eq!(
        report["review"]["sessionsChanged"][0]["hostBefore"],
        "example.invalid"
    );
    assert_eq!(
        report["review"]["sessionsChanged"][0]["hostAfter"],
        "new.example.net"
    );
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(
        fs::metadata(&target).unwrap().modified().unwrap(),
        before_mtime
    );

    // A real write still refuses the same change without explicit approval.
    let output = fixture.run(&["config", "install", "--file", incoming.to_str().unwrap()]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("identity changed"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(
        fs::metadata(&target).unwrap().modified().unwrap(),
        before_mtime
    );

    // Explicit approval performs the write.
    success(fixture.run(&[
        "config",
        "install",
        "--file",
        incoming.to_str().unwrap(),
        "--accept-identity-change",
    ]));
    let written = fs::read_to_string(&target).unwrap();
    assert!(written.contains("new.example.net"));
    assert!(written.contains("region = us-west-2"));
}

#[test]
fn sync_dry_run_reviews_identity_change_without_approval_and_never_writes() {
    let fixture = Fixture::new();
    success(fixture.run(&[
        "config",
        "install",
        "--file",
        fixture.write("baseline.ini", BASELINE).to_str().unwrap(),
    ]));
    fixture.bind("fixture-source", DOCUMENT);
    let changed = BASELINE
        .replace("region=eu-west-1", "region=us-west-2")
        .replace(
            "https://example.invalid/start",
            "https://new.example.net/start",
        );
    let catalog = fixture.write("changed-sync.ini", &changed);
    fixture.op(&format!("cat '{}'", catalog.display()));
    let target = fixture.path(".aws/config");
    let before = fs::read(&target).unwrap();
    let before_mtime = fs::metadata(&target).unwrap().modified().unwrap();

    let report = Fixture::json(fixture.run(&["config", "sync", "--dry-run"]));
    assert_eq!(report["review"]["identityApprovalRequired"], true);
    assert_eq!(report["review"]["identityChanges"][0], "fixture");
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(
        fs::metadata(&target).unwrap().modified().unwrap(),
        before_mtime
    );

    let output = fixture.run(&["config", "sync"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("identity changed"));
    assert_eq!(fs::read(&target).unwrap(), before);
    assert_eq!(
        fs::metadata(&target).unwrap().modified().unwrap(),
        before_mtime
    );

    success(fixture.run(&["config", "sync", "--accept-identity-change"]));
    assert!(
        fs::read_to_string(&target)
            .unwrap()
            .contains("new.example.net")
    );
}

#[test]
fn removals_are_reviewed_for_install_and_clear_dry_runs() {
    let fixture = Fixture::new();
    success(fixture.run(&[
        "config",
        "install",
        "--file",
        fixture.write("baseline.ini", BASELINE).to_str().unwrap(),
    ]));
    let report = Fixture::json(fixture.run(&[
        "config",
        "install",
        "--file",
        fixture.write("replacement.ini", EXTRA).to_str().unwrap(),
        "--dry-run",
    ]));
    assert_eq!(report["review"]["profilesRemoved"][0], "fixture");
    assert_eq!(report["review"]["sessionsRemoved"][0], "fixture-login");

    let report = Fixture::json(fixture.run(&["config", "clear", "--dry-run"]));
    assert_eq!(report["review"]["profilesRemoved"][0], "fixture");
    assert_eq!(report["review"]["sessionsRemoved"][0], "fixture-login");
}
