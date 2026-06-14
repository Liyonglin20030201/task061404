#[test]
fn test_database_migration() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();
}

#[test]
fn test_record_and_query_deployment() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let log = deployer::db::logs::DeploymentLog {
        deploy_id: "test-001".to_string(),
        target_server: "production".to_string(),
        project_name: "my-app".to_string(),
        project_type: "node".to_string(),
        version_tag: "v1.0.0".to_string(),
        artifact_hash: "abc123".to_string(),
        status: "success".to_string(),
        started_at: "2024-01-01T00:00:00Z".to_string(),
        finished_at: None,
        duration_ms: None,
        error_message: None,
    };

    db.record_deployment(&log).unwrap();

    let logs = db.query_logs(10, None, None).unwrap();
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].deploy_id, "test-001");
    assert_eq!(logs[0].status, "success");
}

#[test]
fn test_update_deployment_status() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let log = deployer::db::logs::DeploymentLog {
        deploy_id: "test-002".to_string(),
        target_server: "staging".to_string(),
        project_name: "my-app".to_string(),
        project_type: "python".to_string(),
        version_tag: "v2.0.0".to_string(),
        artifact_hash: "def456".to_string(),
        status: "in_progress".to_string(),
        started_at: "2024-01-01T00:00:00Z".to_string(),
        finished_at: None,
        duration_ms: None,
        error_message: None,
    };

    db.record_deployment(&log).unwrap();
    db.update_deployment_status("test-002", "failed", Some("build error"), Some(5000))
        .unwrap();

    let logs = db.query_logs(10, Some("staging"), None).unwrap();
    assert_eq!(logs[0].status, "failed");
}

#[test]
fn test_version_tracking() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // First need a deployment record for FK
    let log = deployer::db::logs::DeploymentLog {
        deploy_id: "deploy-001".to_string(),
        target_server: "prod".to_string(),
        project_name: "app".to_string(),
        project_type: "go".to_string(),
        version_tag: "v1".to_string(),
        artifact_hash: "hash1".to_string(),
        status: "success".to_string(),
        started_at: "2024-01-01T00:00:00Z".to_string(),
        finished_at: None,
        duration_ms: None,
        error_message: None,
    };
    db.record_deployment(&log).unwrap();

    let v1 = deployer::db::versions::VersionRecord {
        target_server: "prod".to_string(),
        version_tag: "v1".to_string(),
        artifact_hash: "hash1".to_string(),
        remote_path: "/backups/v1".to_string(),
        deploy_id: "deploy-001".to_string(),
        is_current: true,
        created_at: String::new(),
    };
    db.record_version(&v1).unwrap();

    let versions = db.list_versions("prod").unwrap();
    assert_eq!(versions.len(), 1);
    assert!(versions[0].is_current);
}

#[test]
fn test_query_logs_with_filter() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    for i in 0..5 {
        let log = deployer::db::logs::DeploymentLog {
            deploy_id: format!("test-{:03}", i),
            target_server: if i % 2 == 0 { "prod" } else { "staging" }.to_string(),
            project_name: "app".to_string(),
            project_type: "node".to_string(),
            version_tag: format!("v{}", i),
            artifact_hash: format!("hash{}", i),
            status: if i < 3 { "success" } else { "failed" }.to_string(),
            started_at: format!("2024-01-0{}T00:00:00Z", i + 1),
            finished_at: None,
            duration_ms: None,
            error_message: None,
        };
        db.record_deployment(&log).unwrap();
    }

    let prod_logs = db.query_logs(10, Some("prod"), None).unwrap();
    assert_eq!(prod_logs.len(), 3);

    let failed_logs = db.query_logs(10, None, Some("failed")).unwrap();
    assert_eq!(failed_logs.len(), 2);
}

#[test]
fn test_list_successful_versions_only() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Create 3 deployments: 2 success, 1 failed
    for (i, status) in [(0, "success"), (1, "failed"), (2, "success")] {
        let log = deployer::db::logs::DeploymentLog {
            deploy_id: format!("deploy-{}", i),
            target_server: "prod".to_string(),
            project_name: "app".to_string(),
            project_type: "node".to_string(),
            version_tag: format!("v{}", i),
            artifact_hash: format!("hash{}", i),
            status: status.to_string(),
            started_at: format!("2024-01-0{}T00:00:00Z", i + 1),
            finished_at: None,
            duration_ms: None,
            error_message: None,
        };
        db.record_deployment(&log).unwrap();

        let version = deployer::db::versions::VersionRecord {
            target_server: "prod".to_string(),
            version_tag: format!("v{}", i),
            artifact_hash: format!("hash{}", i),
            remote_path: format!("/backups/v{}", i),
            deploy_id: format!("deploy-{}", i),
            is_current: i == 2,
            created_at: String::new(),
        };
        db.record_version(&version).unwrap();
    }

    // list_successful_versions should only return the 2 successful ones
    let successful = db.list_successful_versions("prod", 5).unwrap();
    assert_eq!(successful.len(), 2);
    for v in &successful {
        // none of them should be from deploy-1 (the failed one)
        assert_ne!(v.deploy_id, "deploy-1");
    }
}

#[test]
fn test_rollback_missing_version_does_not_exist() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Version that doesn't exist
    let result = db.get_version_by_tag("prod", "v999");
    assert!(result.is_ok());
    assert!(result.unwrap().is_none());
}
