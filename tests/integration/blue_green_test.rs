use deployer::blue_green::state::{Environment, SwitchLockGuard, SwitchPhase, load_state, save_state, mark_switching, mark_draining};

#[test]
fn test_environment_toggle() {
    assert_eq!(Environment::Blue.opposite(), Environment::Green);
    assert_eq!(Environment::Green.opposite(), Environment::Blue);
}

#[test]
fn test_environment_as_str() {
    assert_eq!(Environment::Blue.as_str(), "blue");
    assert_eq!(Environment::Green.as_str(), "green");
}

#[test]
fn test_environment_from_str() {
    assert_eq!(Environment::from_str("blue"), Environment::Blue);
    assert_eq!(Environment::from_str("green"), Environment::Green);
    assert_eq!(Environment::from_str("unknown"), Environment::Blue); // default
}

#[test]
fn test_default_state_is_blue() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.project_name, "my-app");
    assert_eq!(state.active_env, Environment::Blue);
    assert!(state.last_switch_at.is_none());
    assert!(state.last_deploy_id.is_none());
}

#[test]
fn test_save_and_load_state() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    save_state(&db, "my-app", &Environment::Green).unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.active_env, Environment::Green);
    assert!(state.last_switch_at.is_some());
}

#[test]
fn test_save_state_upserts() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    save_state(&db, "my-app", &Environment::Green).unwrap();
    save_state(&db, "my-app", &Environment::Blue).unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.active_env, Environment::Blue);
}

#[test]
fn test_multiple_projects_independent() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    save_state(&db, "app-a", &Environment::Green).unwrap();
    save_state(&db, "app-b", &Environment::Blue).unwrap();

    let state_a = load_state(&db, "app-a").unwrap();
    let state_b = load_state(&db, "app-b").unwrap();

    assert_eq!(state_a.active_env, Environment::Green);
    assert_eq!(state_b.active_env, Environment::Blue);
}

#[test]
fn test_blue_green_config_fields() {
    let config_content = r#"
[project]
name = "bg-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.blue]
host = "10.0.0.1"
port = 22
user = "deploy"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.blue.service]
type = "systemd"
name = "app"

[servers.green]
host = "10.0.0.2"
port = 22
user = "deploy"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.green.service]
type = "systemd"
name = "app"

[blue_green]
enabled = true
blue_server = "blue"
green_server = "green"
switch_script = "/opt/scripts/switch.sh"
switch_timeout_secs = 60
verify_after_switch = true
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let cfg = deployer::config::Config::load(tmp.path()).unwrap();
    let bg = cfg.blue_green.unwrap();
    assert!(bg.enabled);
    assert_eq!(bg.blue_server, "blue");
    assert_eq!(bg.green_server, "green");
    assert_eq!(bg.switch_script, "/opt/scripts/switch.sh");
    assert_eq!(bg.switch_timeout_secs, 60);
    assert!(bg.verify_after_switch);
}

#[test]
fn test_switch_lock_acquire_and_release() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let lock = SwitchLockGuard::acquire(&db, "my-app").unwrap();
    lock.release().unwrap();

    // Should be able to re-acquire after release
    let lock2 = SwitchLockGuard::acquire(&db, "my-app").unwrap();
    lock2.release().unwrap();
}

#[test]
fn test_switch_lock_prevents_concurrent_access() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let _lock = SwitchLockGuard::acquire(&db, "my-app").unwrap();

    // Second acquire on same project should fail (lock held)
    let result = SwitchLockGuard::acquire(&db, "my-app");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("another switch operation"));
}

#[test]
fn test_switch_lock_independent_projects() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let _lock_a = SwitchLockGuard::acquire(&db, "app-a").unwrap();
    // Different project should not be blocked
    let lock_b = SwitchLockGuard::acquire(&db, "app-b").unwrap();
    lock_b.release().unwrap();
}

#[test]
fn test_switch_lock_auto_release_on_drop() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    {
        let _lock = SwitchLockGuard::acquire(&db, "my-app").unwrap();
        // lock dropped here
    }

    // Should succeed after drop-released lock
    let lock = SwitchLockGuard::acquire(&db, "my-app").unwrap();
    lock.release().unwrap();
}

#[test]
fn test_switch_phase_detection_blocks_deploy() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Simulate an incomplete switch
    save_state(&db, "my-app", &Environment::Green).unwrap();
    mark_switching(&db, "my-app").unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.switch_phase, SwitchPhase::Switching);
    assert_ne!(state.switch_phase, SwitchPhase::Stable);
}

#[test]
fn test_switch_phase_draining_detection() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    save_state(&db, "my-app", &Environment::Blue).unwrap();
    mark_draining(&db, "my-app").unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.switch_phase, SwitchPhase::Draining);
}

#[test]
fn test_switch_phase_stable_after_full_cycle() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    save_state(&db, "my-app", &Environment::Green).unwrap();
    mark_switching(&db, "my-app").unwrap();
    mark_draining(&db, "my-app").unwrap();
    // Final save_state resets to stable
    save_state(&db, "my-app", &Environment::Green).unwrap();

    let state = load_state(&db, "my-app").unwrap();
    assert_eq!(state.switch_phase, SwitchPhase::Stable);
    assert_eq!(state.active_env, Environment::Green);
}
