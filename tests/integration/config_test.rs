use std::path::Path;

#[test]
fn test_load_valid_config() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deploy.toml");

    let cfg = deployer::config::Config::load(&fixture).unwrap();
    assert_eq!(cfg.project.name, "test-app");
    assert_eq!(cfg.project.project_type, "node");
    assert_eq!(cfg.servers.len(), 1);
    assert!(cfg.servers.contains_key("test"));
}

#[test]
fn test_load_nonexistent_config() {
    let result = deployer::config::Config::load(Path::new("nonexistent.toml"));
    assert!(result.is_err());
}

#[test]
fn test_config_validation_empty_name() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deploy.toml");

    let mut cfg = deployer::config::Config::load(&fixture).unwrap();
    cfg.project.name = String::new();
    let result = deployer::config::validate(&cfg);
    assert!(result.is_err());
}

#[test]
fn test_config_validation_invalid_type() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deploy.toml");

    let mut cfg = deployer::config::Config::load(&fixture).unwrap();
    cfg.project.project_type = "ruby".to_string();
    let result = deployer::config::validate(&cfg);
    assert!(result.is_err());
}
