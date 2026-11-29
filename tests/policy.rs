use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap()
}

fn exists(path: &str) -> bool {
    Path::new(&root().join(path)).exists()
}

#[test]
fn msrv_is_declared_once_and_matches_the_pinned_toolchain() {
    let manifest = read("Cargo.toml");
    assert!(manifest.contains("rust-version = \"1.85\""), "{manifest}");
    assert!(manifest.contains("edition = \"2024\""), "{manifest}");
    let toolchain = read("rust-toolchain.toml");
    assert!(toolchain.contains("channel = \"1.85.0\""), "{toolchain}");
    assert!(exists("scripts/check-msrv.sh"));
}

#[test]
fn dependency_policy_is_explicit_for_licenses_bans_sources_and_advisories() {
    let policy = read("deny.toml");
    for required in [
        "[advisories]",
        "yanked = \"deny\"",
        "unmaintained = \"all\"",
        "ignore = []",
        "[licenses]",
        "allow = [",
        "[bans]",
        "multiple-versions = \"deny\"",
        "wildcards = \"deny\"",
        "[sources]",
        "unknown-registry = \"deny\"",
        "unknown-git = \"deny\"",
    ] {
        assert!(policy.contains(required), "missing {required} in deny.toml");
    }
    assert!(!policy.contains("\"*\"") && !policy.contains("'*'"));
    assert!(policy.contains("\"MIT\""));
    assert!(policy.contains("\"Apache-2.0\""));
}

#[test]
fn flake_declares_platforms_and_real_shell_clippy_format_checks() {
    let flake = read("flake.nix");
    for system in ["x86_64-linux", "aarch64-linux", "aarch64-darwin"] {
        assert!(flake.contains(system), "missing platform {system}");
    }
    assert!(!flake.contains("x86_64-darwin"));
    for check in [
        "clippy",
        "formatting",
        "shells",
        "interactive",
        "msrv",
        "security-contract",
    ] {
        assert!(flake.contains(check), "missing flake check {check}");
    }
    assert!(flake.contains("aws-profile-selector-msrv"));
    assert!(flake.contains("awsProfileSecurityVersion = 1"));
    assert!(flake.contains("aws-profile-selector-base"));
    assert!(flake.contains("basePackage"));
    assert!(flake.contains("cargo clippy --offline --locked --all-targets -- -D warnings"));
}

#[test]
fn shell_integrations_and_documented_contracts_are_present() {
    assert!(exists("shell/awsps.nu"));
    assert!(exists("shell/awsps.bash"));
    let nushell = read("shell/awsps.nu");
    assert!(nushell.contains("to nuon --serialize"));
    let readme = read("README.md");
    for required in [
        "1.85",
        "x86_64-linux",
        "aarch64-linux",
        "aarch64-darwin",
        "symlink",
        "proxy",
        "biometric",
    ] {
        assert!(readme.contains(required), "README missing {required}");
    }
}
