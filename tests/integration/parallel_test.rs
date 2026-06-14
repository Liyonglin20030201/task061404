use std::collections::HashMap;

#[test]
fn test_resolve_single_target() {
    let mut servers = HashMap::new();
    servers.insert("prod".to_string(), make_server("10.0.0.1"));
    servers.insert("staging".to_string(), make_server("10.0.0.2"));

    let cfg = make_config(servers, HashMap::new());

    let targets = deployer::pipeline::parallel::resolve_targets(&cfg, "prod", None).unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].0, "prod");
    assert_eq!(targets[0].1.host, "10.0.0.1");
}

#[test]
fn test_resolve_comma_separated_targets() {
    let mut servers = HashMap::new();
    servers.insert("prod".to_string(), make_server("10.0.0.1"));
    servers.insert("staging".to_string(), make_server("10.0.0.2"));
    servers.insert("dev".to_string(), make_server("10.0.0.3"));

    let cfg = make_config(servers, HashMap::new());

    let targets = deployer::pipeline::parallel::resolve_targets(&cfg, "prod,staging,dev", None).unwrap();
    assert_eq!(targets.len(), 3);
    let names: Vec<&str> = targets.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"prod"));
    assert!(names.contains(&"staging"));
    assert!(names.contains(&"dev"));
}

#[test]
fn test_resolve_target_group() {
    let mut servers = HashMap::new();
    servers.insert("web1".to_string(), make_server("10.0.0.1"));
    servers.insert("web2".to_string(), make_server("10.0.0.2"));
    servers.insert("db1".to_string(), make_server("10.0.0.3"));

    let mut groups = HashMap::new();
    groups.insert("web".to_string(), vec!["web1".to_string(), "web2".to_string()]);

    let cfg = make_config(servers, groups);

    let targets = deployer::pipeline::parallel::resolve_targets(&cfg, "", Some("web")).unwrap();
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].0, "web1");
    assert_eq!(targets[1].0, "web2");
}

#[test]
fn test_resolve_unknown_target_fails() {
    let servers = HashMap::new();
    let cfg = make_config(servers, HashMap::new());

    let result = deployer::pipeline::parallel::resolve_targets(&cfg, "nonexistent", None);
    assert!(result.is_err());
}

#[test]
fn test_resolve_unknown_group_fails() {
    let servers = HashMap::new();
    let cfg = make_config(servers, HashMap::new());

    let result = deployer::pipeline::parallel::resolve_targets(&cfg, "", Some("nonexistent"));
    assert!(result.is_err());
}

#[test]
fn test_resolve_group_with_missing_member_fails() {
    let mut servers = HashMap::new();
    servers.insert("web1".to_string(), make_server("10.0.0.1"));

    let mut groups = HashMap::new();
    groups.insert("all".to_string(), vec!["web1".to_string(), "web2".to_string()]);

    let cfg = make_config(servers, groups);

    let result = deployer::pipeline::parallel::resolve_targets(&cfg, "", Some("all"));
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("web2"));
}

#[test]
fn test_fail_strategy_parsing() {
    use deployer::pipeline::parallel::FailStrategy;
    match FailStrategy::from_str("fail-fast") {
        FailStrategy::FailFast => {}
        _ => panic!("Expected FailFast"),
    }
    match FailStrategy::from_str("continue-all") {
        FailStrategy::ContinueAll => {}
        _ => panic!("Expected ContinueAll"),
    }
    match FailStrategy::from_str("unknown") {
        FailStrategy::FailFast => {} // default
        _ => panic!("Expected default FailFast"),
    }
}

#[test]
fn test_server_deploy_result_types() {
    use deployer::pipeline::parallel::{ServerDeployResult, ServerDeployStatus};
    let result = ServerDeployResult {
        server_name: "test".to_string(),
        status: ServerDeployStatus::Success,
        duration: std::time::Duration::from_secs(5),
        error: None,
    };
    assert_eq!(result.status, ServerDeployStatus::Success);
    assert!(result.error.is_none());
}

#[test]
fn test_comma_separated_with_spaces() {
    let mut servers = HashMap::new();
    servers.insert("a".to_string(), make_server("1.1.1.1"));
    servers.insert("b".to_string(), make_server("2.2.2.2"));

    let cfg = make_config(servers, HashMap::new());

    let targets = deployer::pipeline::parallel::resolve_targets(&cfg, "a , b", None).unwrap();
    assert_eq!(targets.len(), 2);
    assert_eq!(targets[0].0, "a");
    assert_eq!(targets[1].0, "b");
}

#[test]
fn test_default_max_parallel_is_20() {
    let cfg: deployer::config::ParallelConfig = Default::default();
    assert_eq!(cfg.max_parallel, 20);
}

#[test]
fn test_parallel_config_from_toml() {
    let config_content = r#"
[project]
name = "test"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.a]
host = "10.0.0.1"
port = 22
user = "deploy"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.a.service]
type = "systemd"
name = "app"

[parallel]
max_parallel = 5
fail_strategy = "continue-all"
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let cfg = deployer::config::Config::load(tmp.path()).unwrap();
    assert_eq!(cfg.parallel.max_parallel, 5);
    assert_eq!(cfg.parallel.fail_strategy, "continue-all");
}

#[test]
fn test_server_deploy_status_skipped() {
    use deployer::pipeline::parallel::{ServerDeployResult, ServerDeployStatus};
    let result = ServerDeployResult {
        server_name: "cancelled_server".to_string(),
        status: ServerDeployStatus::Skipped,
        duration: std::time::Duration::from_millis(10),
        error: None,
    };
    assert_eq!(result.status, ServerDeployStatus::Skipped);
}

#[test]
fn test_many_targets_within_semaphore_limit() {
    // Create 25 servers (more than default max_parallel=20)
    let mut servers = HashMap::new();
    for i in 0..25 {
        servers.insert(format!("s{}", i), make_server(&format!("10.0.0.{}", i)));
    }
    let cfg = make_config(servers, HashMap::new());

    let target_str = (0..25).map(|i| format!("s{}", i)).collect::<Vec<_>>().join(",");
    let targets = deployer::pipeline::parallel::resolve_targets(&cfg, &target_str, None).unwrap();
    assert_eq!(targets.len(), 25);
    // Semaphore will limit to 20 concurrent, but all 25 should be resolved
}

// Helper functions

fn make_server(host: &str) -> deployer::config::ServerConfig {
    deployer::config::ServerConfig {
        host: host.to_string(),
        port: 22,
        user: "deploy".to_string(),
        key: String::new(),
        deploy_path: "/opt/app".to_string(),
        backup_path: "/opt/app/backups".to_string(),
        service: Default::default(),
        health: None,
    }
}

fn make_config(
    servers: HashMap<String, deployer::config::ServerConfig>,
    server_groups: HashMap<String, Vec<String>>,
) -> deployer::config::Config {
    deployer::config::Config {
        project: deployer::config::ProjectConfig {
            name: "test".to_string(),
            project_type: "node".to_string(),
            entry: String::new(),
            build_dir: "dist".to_string(),
            artifact_pattern: String::new(),
            build: Default::default(),
            deps: Default::default(),
        },
        servers,
        server_groups,
        rollback: Default::default(),
        notifications: Default::default(),
        advanced: Default::default(),
        templates: Default::default(),
        parallel: Default::default(),
        blue_green: None,
        approval: Default::default(),
    }
}
