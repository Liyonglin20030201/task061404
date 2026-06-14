use std::path::Path;

#[test]
fn test_env_var_resolution_in_config() {
    std::env::set_var("DEPLOYER_TEST_HOST", "10.0.0.1");
    std::env::set_var("DEPLOYER_TEST_USER", "admin");

    let config_content = r#"
[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"
skip = false

[servers.test]
host = "${env.DEPLOYER_TEST_HOST}"
port = 22
user = "${env.DEPLOYER_TEST_USER}"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.test.service]
type = "systemd"
name = "app"

[advanced]
retry_max_attempts = 2
retry_base_delay_ms = 500
retry_max_delay_ms = 5000
connection_timeout_secs = 5
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let cfg = deployer::config::Config::load(tmp.path()).unwrap();
    assert_eq!(cfg.servers["test"].host, "10.0.0.1");
    assert_eq!(cfg.servers["test"].user, "admin");

    std::env::remove_var("DEPLOYER_TEST_HOST");
    std::env::remove_var("DEPLOYER_TEST_USER");
}

#[test]
fn test_no_template_passthrough() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("deploy.toml");
    let cfg = deployer::config::Config::load(&fixture).unwrap();
    assert_eq!(cfg.project.name, "test-app");
    assert_eq!(cfg.servers["test"].host, "127.0.0.1");
}

#[test]
fn test_custom_vars_file_resolution() {
    let vars_content = r#"
[vars]
app_host = "192.168.1.100"
app_port = "8080"
"#;

    let vars_file = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(vars_file.path(), vars_content).unwrap();

    let config_content = format!(
        r#"
[templates]
vars_file = "{}"

[project]
name = "templated-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.prod]
host = "${{var.app_host}}"
port = 22
user = "deploy"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.prod.service]
type = "systemd"
name = "app"

[advanced]
connection_timeout_secs = 5
"#,
        vars_file.path().display().to_string().replace('\\', "\\\\")
    );

    let cfg_file = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(cfg_file.path(), &config_content).unwrap();

    let cfg = deployer::config::Config::load(cfg_file.path()).unwrap();
    assert_eq!(cfg.servers["prod"].host, "192.168.1.100");
}

#[test]
fn test_strict_mode_fails_on_unresolved() {
    let config_content = r#"
[templates]
strict = true

[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.test]
host = "${env.DEPLOYER_NONEXISTENT_VAR_XYZ987}"
port = 22
user = "test"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.test.service]
type = "systemd"
name = "app"

[advanced]
connection_timeout_secs = 5
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let result = deployer::config::Config::load(tmp.path());
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("Template variable unresolved"));
}

#[test]
fn test_unresolved_non_strict_passes() {
    let config_content = r#"
[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.test]
host = "${env.DEPLOYER_SHOULD_NOT_EXIST_999}"
port = 22
user = "test"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.test.service]
type = "systemd"
name = "app"

[advanced]
connection_timeout_secs = 5
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    // Non-strict mode (default): unresolved vars are left as-is
    // The TOML will still parse since the ${...} is inside a string
    let result = deployer::config::Config::load(tmp.path());
    assert!(result.is_ok());
    let cfg = result.unwrap();
    assert_eq!(cfg.servers["test"].host, "${env.DEPLOYER_SHOULD_NOT_EXIST_999}");
}

#[test]
fn test_template_resolver_direct() {
    std::env::set_var("DEPLOYER_TMPL_TEST", "resolved_value");
    let input = r#"key = "${env.DEPLOYER_TMPL_TEST}""#;
    let result = deployer::template::resolve_templates(input).unwrap();
    assert_eq!(result, r#"key = "resolved_value""#);
    std::env::remove_var("DEPLOYER_TMPL_TEST");
}

#[test]
fn test_vars_file_not_found_error() {
    let config_content = r#"
[templates]
vars_file = "/nonexistent/path/vars.toml"
strict = false

[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.test]
host = "127.0.0.1"
port = 22
user = "test"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.test.service]
type = "systemd"
name = "app"
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let result = deployer::config::Config::load(tmp.path());
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("vars file not found"));
}

#[test]
fn test_secret_resolution_failure_non_strict() {
    // In non-strict mode, unresolvable secrets are left as-is
    let input = r#"password = "${secret.nonexistent_key}""#;
    let result = deployer::template::resolve_templates(input).unwrap();
    assert_eq!(result, r#"password = "${secret.nonexistent_key}""#);
}

#[test]
fn test_secret_resolution_failure_strict() {
    let config_content = r#"
[templates]
strict = true

[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.test]
host = "127.0.0.1"
port = 22
user = "test"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"
key = "${secret.missing_ssh_key}"

[servers.test.service]
type = "systemd"
name = "app"
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let result = deployer::config::Config::load(tmp.path());
    assert!(result.is_err());
    let err = result.unwrap_err().to_string();
    assert!(err.contains("unresolved") || err.contains("decrypt"));
}

#[test]
fn test_toml_validation_after_resolution() {
    // If a resolved value breaks TOML syntax, it should fail
    std::env::set_var("DEPLOYER_BREAK_TOML", "value\nwith\nnewlines");
    let input = r#"key = "${env.DEPLOYER_BREAK_TOML}""#;
    let result = deployer::template::resolve_templates(input);
    // Newlines in a basic string are invalid TOML - should fail validation
    assert!(result.is_err());
    std::env::remove_var("DEPLOYER_BREAK_TOML");
}

#[test]
fn test_quotes_in_resolved_value() {
    std::env::set_var("DEPLOYER_QUOTE_INTEG", r#"he said "hello""#);
    let input = r#"msg = "${env.DEPLOYER_QUOTE_INTEG}""#;
    let result = deployer::template::resolve_templates(input).unwrap();
    assert_eq!(result, r#"msg = "he said \"hello\"""#);
    std::env::remove_var("DEPLOYER_QUOTE_INTEG");
}

#[test]
fn test_backslashes_in_resolved_value() {
    std::env::set_var("DEPLOYER_PATH_INTEG", r"C:\Users\deploy\keys\id_rsa");
    let input = r#"path = "${env.DEPLOYER_PATH_INTEG}""#;
    let result = deployer::template::resolve_templates(input).unwrap();
    assert_eq!(result, r#"path = "C:\\Users\\deploy\\keys\\id_rsa""#);
    std::env::remove_var("DEPLOYER_PATH_INTEG");
}

#[test]
fn test_windows_backslash_path_in_vars_file() {
    let vars_content = r#"
[vars]
key_path = "C:\\Users\\deploy\\.ssh\\id_rsa"
"#;
    let vars_file = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(vars_file.path(), vars_content).unwrap();

    let config_content = format!(
        r#"
[templates]
vars_file = "{}"

[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.test]
host = "127.0.0.1"
port = 22
user = "test"
key = "${{var.key_path}}"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.test.service]
type = "systemd"
name = "app"
"#,
        vars_file.path().display().to_string().replace('\\', "\\\\")
    );

    let cfg_file = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(cfg_file.path(), &config_content).unwrap();

    let cfg = deployer::config::Config::load(cfg_file.path()).unwrap();
    // The value should contain the original backslash path (escaped for TOML, then parsed back)
    assert!(cfg.servers["test"].key.contains("Users"));
    assert!(cfg.servers["test"].key.contains("deploy"));
}
