use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;
use std::process::Command;

use tempfile::TempDir;

struct Fixture(TempDir);

impl Fixture {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-profile-selector"));
        command
            .env_clear()
            .env("HOME", self.0.path())
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("SHELL", "/bin/sh")
            .current_dir(self.0.path());
        command
    }
}

fn write(path: &PathBuf, bytes: &[u8], mode: u32) {
    fs::write(path, bytes).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[test]
fn fifo_and_device_configuration_sources_fail_fast_instead_of_blocking() {
    let fixture = Fixture::new();
    let credentials = fixture.path("credentials");
    write(&credentials, b"[legacy]\n", 0o600);
    for source in ["config-fifo", "config-dir"] {
        let path = fixture.path(source);
        if source.ends_with("fifo") {
            assert!(
                Command::new("mkfifo")
                    .arg(&path)
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            fs::create_dir(&path).unwrap();
        }
        let output = fixture
            .command()
            .env("AWS_CONFIG_FILE", &path)
            .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
            .args(["-l"])
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("regular file"),
            "{:?}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    let output = fixture
        .command()
        .env("AWS_CONFIG_FILE", "/dev/zero")
        .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
        .args(["-l"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("regular file"));
}

#[test]
fn oversized_or_shared_writable_sources_are_refused_before_reading() {
    let fixture = Fixture::new();
    let credentials = fixture.path("credentials");
    write(&credentials, b"[legacy]\n", 0o600);
    let oversized = fixture.path("config-large");
    write(&oversized, &vec![b'x'; 4 * 1024 * 1024 + 1], 0o600);
    let output = fixture
        .command()
        .env("AWS_CONFIG_FILE", &oversized)
        .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
        .args(["-l"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("exceeds"));

    let shared = fixture.path("config-shared");
    write(&shared, b"[profile shared]\n", 0o664);
    let output = fixture
        .command()
        .env("AWS_CONFIG_FILE", &shared)
        .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
        .args(["-l"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("writable by another user"));
}

#[test]
fn symlinked_regular_sources_remain_supported_but_symlinked_fifos_do_not() {
    let fixture = Fixture::new();
    let credentials = fixture.path("credentials");
    write(&credentials, b"[legacy]\n", 0o600);
    let real = fixture.path("real-config");
    write(&real, b"[profile linked]\n", 0o600);
    let link = fixture.path("config-link");
    symlink(&real, &link).unwrap();
    let output = fixture
        .command()
        .env("AWS_CONFIG_FILE", &link)
        .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
        .args(["-l"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "legacy\nlinked\n"
    );

    let fifo = fixture.path("config-fifo");
    assert!(
        Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let fifo_link = fixture.path("config-fifo-link");
    symlink(&fifo, &fifo_link).unwrap();
    let output = fixture
        .command()
        .env("AWS_CONFIG_FILE", &fifo_link)
        .env("AWS_SHARED_CREDENTIALS_FILE", &credentials)
        .args(["-l"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("regular file"));
}
