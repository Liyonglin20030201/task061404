use assert_cmd::Command;
use predicates::prelude::*;

#[test]
fn test_cli_help() {
    Command::cargo_bin("deployer")
        .unwrap()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Cloud server deployment assistant"));
}

#[test]
fn test_cli_version() {
    Command::cargo_bin("deployer")
        .unwrap()
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains("deployer"));
}

#[test]
fn test_cli_info_no_config() {
    Command::cargo_bin("deployer")
        .unwrap()
        .arg("--config")
        .arg("nonexistent.toml")
        .arg("info")
        .assert()
        .failure();
}

#[test]
fn test_cli_check_with_fixture() {
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deploy.toml");

    Command::cargo_bin("deployer")
        .unwrap()
        .arg("--config")
        .arg(fixture)
        .arg("check")
        .assert()
        .success()
        .stdout(predicate::str::contains("Config: OK"));
}

#[test]
fn test_cli_logs_empty() {
    Command::cargo_bin("deployer")
        .unwrap()
        .arg("logs")
        .assert()
        .success();
}

#[test]
fn test_cli_init_creates_file() {
    let temp_dir = tempfile::tempdir().unwrap();
    Command::cargo_bin("deployer")
        .unwrap()
        .current_dir(temp_dir.path())
        .arg("init")
        .assert()
        .success()
        .stdout(predicate::str::contains("Created deploy.toml"));

    assert!(temp_dir.path().join("deploy.toml").exists());
}
