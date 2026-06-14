use std::path::Path;

#[test]
fn test_detect_node_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("node_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Node);
}

#[test]
fn test_detect_python_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("python_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Python);
}

#[test]
fn test_detect_go_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("go_project");
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Go);
}

#[test]
fn test_detect_unknown_project() {
    let dir = std::env::temp_dir();
    let result = deployer::project::detect_project_type(&dir);
    assert_eq!(result, deployer::project::ProjectType::Unknown);
}

#[test]
fn test_project_type_from_str() {
    assert_eq!(
        deployer::project::ProjectType::from_str("node"),
        deployer::project::ProjectType::Node
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("python"),
        deployer::project::ProjectType::Python
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("go"),
        deployer::project::ProjectType::Go
    );
    assert_eq!(
        deployer::project::ProjectType::from_str("unknown"),
        deployer::project::ProjectType::Unknown
    );
}

/// Verifies that run_build deletes the build directory before building,
/// so stale artifacts from a prior run cannot leak into a failed build.
#[tokio::test]
async fn test_build_clears_stale_artifacts_before_running() {
    let tmp = tempfile::tempdir().unwrap();
    let build_dir = tmp.path().join("dist");

    // Simulate leftover artifacts from a previous successful build
    std::fs::create_dir_all(&build_dir).unwrap();
    std::fs::write(build_dir.join("old_bundle.js"), b"stale").unwrap();
    assert!(build_dir.join("old_bundle.js").exists());

    // Configure a build that will FAIL (non-zero exit)
    let cfg = deployer::config::Config {
        project: deployer::config::ProjectConfig {
            name: "test".to_string(),
            project_type: "node".to_string(),
            entry: String::new(),
            build_dir: build_dir.display().to_string(),
            artifact_pattern: String::new(),
            build: deployer::config::BuildConfig {
                command: "exit 1".to_string(),
                env: Default::default(),
                platform: String::new(),
            },
            deps: Default::default(),
        },
        servers: Default::default(),
        server_groups: Default::default(),
        rollback: Default::default(),
        notifications: Default::default(),
        advanced: Default::default(),
        templates: Default::default(),
        parallel: Default::default(),
        blue_green: None,
        approval: Default::default(),
    };

    let result = deployer::pipeline::build::run_build(
        &cfg,
        &deployer::project::ProjectType::Node,
        None,
    )
    .await;

    // Build must have failed
    assert!(result.is_err());

    // The stale artifacts must have been deleted BEFORE the build ran,
    // so they cannot possibly be uploaded by subsequent pipeline stages
    assert!(!build_dir.join("old_bundle.js").exists());
}

/// Verifies that rollback lists recent successful versions when the
/// requested version tag does not exist in the database.
#[test]
fn test_rollback_lists_successful_versions_on_missing() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Insert 6 successful deploys and 1 failed
    for i in 0..7 {
        let status = if i == 3 { "failed" } else { "success" };
        let log = deployer::db::logs::DeploymentLog {
            deploy_id: format!("d-{}", i),
            target_server: "prod".to_string(),
            project_name: "app".to_string(),
            project_type: "node".to_string(),
            version_tag: format!("v1.{}", i),
            artifact_hash: format!("h{}", i),
            status: status.to_string(),
            started_at: format!("2024-06-{:02}T10:00:00Z", i + 1),
            finished_at: None,
            duration_ms: None,
            error_message: None,
        };
        db.record_deployment(&log).unwrap();

        let version = deployer::db::versions::VersionRecord {
            target_server: "prod".to_string(),
            version_tag: format!("v1.{}", i),
            artifact_hash: format!("h{}", i),
            remote_path: format!("/bak/v1.{}", i),
            deploy_id: format!("d-{}", i),
            is_current: i == 6,
            created_at: String::new(),
        };
        db.record_version(&version).unwrap();
    }

    // Query for a non-existent version
    let found = db.get_version_by_tag("prod", "v999").unwrap();
    assert!(found.is_none());

    // list_successful_versions must return exactly 5, excluding the failed one
    let recent = db.list_successful_versions("prod", 5).unwrap();
    assert_eq!(recent.len(), 5);
    for v in &recent {
        assert_ne!(v.version_tag, "v1.3"); // v1.3 was the failed deploy
    }
}
