use deployer::approval::{self, ApprovalStatus};

#[test]
fn test_create_and_get_approval() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(
        &db,
        "deploy-001",
        "my-app",
        2,
        24,
        "abc123hash",
        Some("{}"),
    ).unwrap();

    let record = approval::check_approval_status(&db, "deploy-001").unwrap();
    assert_eq!(record.deploy_id, "deploy-001");
    assert_eq!(record.project_name, "my-app");
    assert_eq!(record.status, ApprovalStatus::Pending);
    assert_eq!(record.required_count, 2);
    assert_eq!(record.approved_count, 0);
    assert_eq!(record.artifact_hash, "abc123hash");
}

#[test]
fn test_single_approver_workflow() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-002", "my-app", 1, 24, "hash1", None).unwrap();

    let record = approval::approve(&db, "deploy-002", "alice", &[], None).unwrap();
    assert_eq!(record.approved_count, 1);

    let record = approval::check_approval_status(&db, "deploy-002").unwrap();
    assert_eq!(record.status, ApprovalStatus::Approved);
}

#[test]
fn test_multi_approver_workflow() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-003", "my-app", 3, 24, "hash1", None).unwrap();

    let record = approval::approve(&db, "deploy-003", "alice", &[], Some("LGTM")).unwrap();
    assert_eq!(record.approved_count, 1);
    assert_eq!(record.status, ApprovalStatus::Pending);

    let record = approval::approve(&db, "deploy-003", "bob", &[], None).unwrap();
    assert_eq!(record.approved_count, 2);
    assert_eq!(record.status, ApprovalStatus::Pending);

    let record = approval::approve(&db, "deploy-003", "charlie", &[], None).unwrap();
    assert_eq!(record.approved_count, 3);

    let record = approval::check_approval_status(&db, "deploy-003").unwrap();
    assert_eq!(record.status, ApprovalStatus::Approved);
}

#[test]
fn test_rejection_workflow() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-004", "my-app", 2, 24, "hash1", None).unwrap();

    let record = approval::reject(&db, "deploy-004", "bob", &[], Some("Not ready")).unwrap();
    assert_eq!(record.status, ApprovalStatus::Rejected);
    assert_eq!(record.rejected_count, 1);
}

#[test]
fn test_approver_not_allowed() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-005", "my-app", 1, 24, "hash1", None).unwrap();

    let allowed = vec!["alice".to_string(), "bob".to_string()];
    let result = approval::approve(&db, "deploy-005", "charlie", &allowed, None);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("not in the allowed approvers"));
}

#[test]
fn test_validate_resume_approved() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-006", "my-app", 1, 24, "hash1", None).unwrap();
    approval::approve(&db, "deploy-006", "alice", &[], None).unwrap();

    let result = approval::validate_resume(&db, "deploy-006", "hash1");
    assert!(result.is_ok());
}

#[test]
fn test_validate_resume_pending_fails() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-007", "my-app", 2, 24, "hash1", None).unwrap();
    approval::approve(&db, "deploy-007", "alice", &[], None).unwrap();

    let result = approval::validate_resume(&db, "deploy-007", "hash1");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("pending"));
}

#[test]
fn test_validate_resume_rejected_fails() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-008", "my-app", 1, 24, "hash1", None).unwrap();
    approval::reject(&db, "deploy-008", "bob", &[], Some("no")).unwrap();

    let result = approval::validate_resume(&db, "deploy-008", "hash1");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("rejected"));
}

#[test]
fn test_validate_resume_hash_mismatch() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-009", "my-app", 1, 24, "hash_original", None).unwrap();
    approval::approve(&db, "deploy-009", "alice", &[], None).unwrap();

    let result = approval::validate_resume(&db, "deploy-009", "hash_different");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("artifact hash mismatch"));
}

#[test]
fn test_timeout_detection() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Create with 0 hours timeout (already expired)
    approval::request_approval(&db, "deploy-010", "my-app", 1, 0, "hash1", None).unwrap();

    let record = approval::check_approval_status(&db, "deploy-010").unwrap();
    assert_eq!(record.status, ApprovalStatus::TimedOut);
}

#[test]
fn test_list_pending_approvals() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "deploy-011", "app-a", 1, 24, "h1", None).unwrap();
    approval::request_approval(&db, "deploy-012", "app-b", 1, 24, "h2", None).unwrap();
    approval::request_approval(&db, "deploy-013", "app-a", 1, 24, "h3", None).unwrap();

    // Approve one
    approval::approve(&db, "deploy-011", "alice", &[], None).unwrap();

    let pending = approval::store::list_pending(&db, None).unwrap();
    assert_eq!(pending.len(), 2);

    let pending_a = approval::store::list_pending(&db, Some("app-a")).unwrap();
    assert_eq!(pending_a.len(), 1);
    assert_eq!(pending_a[0].deploy_id, "deploy-013");
}

#[test]
fn test_approval_config_parsing() {
    let config_content = r#"
[project]
name = "test-app"
type = "node"
build_dir = "dist"

[project.build]
command = "echo build"

[project.deps]
command = "echo deps"

[servers.prod]
host = "10.0.0.1"
port = 22
user = "deploy"
deploy_path = "/opt/app"
backup_path = "/opt/app/backups"

[servers.prod.service]
type = "systemd"
name = "app"

[approval]
enabled = true
required_approvers = 3
timeout_hours = 48
allowed_approvers = ["alice", "bob", "charlie"]
notify_on_pending = true
"#;

    let tmp = tempfile::NamedTempFile::with_suffix(".toml").unwrap();
    std::fs::write(tmp.path(), config_content).unwrap();

    let cfg = deployer::config::Config::load(tmp.path()).unwrap();
    assert!(cfg.approval.enabled);
    assert_eq!(cfg.approval.required_approvers, 3);
    assert_eq!(cfg.approval.timeout_hours, 48);
    assert_eq!(cfg.approval.allowed_approvers.len(), 3);
    assert!(cfg.approval.notify_on_pending);
}

#[test]
fn test_db_migration_v2_creates_tables() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let conn = db.conn();

    // Verify blue_green_state table exists
    let count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='blue_green_state'",
        [],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(count, 1);

    // Verify approvals table exists
    let count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='approvals'",
        [],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(count, 1);

    // Verify approval_actions table exists
    let count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='approval_actions'",
        [],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn test_expire_stale_approvals_batch() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Create multiple approvals with 0-hour timeout (already expired)
    approval::request_approval(&db, "exp-001", "app-a", 1, 0, "h1", None).unwrap();
    approval::request_approval(&db, "exp-002", "app-b", 2, 0, "h2", None).unwrap();
    approval::request_approval(&db, "exp-003", "app-c", 1, 24, "h3", None).unwrap(); // not expired

    let expired = approval::expire_stale_approvals(&db).unwrap();
    assert_eq!(expired, 2);

    // Verify statuses
    let r1 = approval::check_approval_status(&db, "exp-001").unwrap();
    assert_eq!(r1.status, ApprovalStatus::TimedOut);

    let r2 = approval::check_approval_status(&db, "exp-002").unwrap();
    assert_eq!(r2.status, ApprovalStatus::TimedOut);

    // exp-003 should still be pending (24h timeout)
    let r3 = approval::check_approval_status(&db, "exp-003").unwrap();
    assert_eq!(r3.status, ApprovalStatus::Pending);
}

#[test]
fn test_expire_stale_approvals_with_ids() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "notify-001", "my-app", 1, 0, "h1", None).unwrap();
    approval::request_approval(&db, "notify-002", "my-app", 1, 0, "h2", None).unwrap();

    let expired = approval::expire_stale_approvals_with_ids(&db).unwrap();
    assert_eq!(expired.len(), 2);
    assert!(expired.iter().any(|(id, _)| id == "notify-001"));
    assert!(expired.iter().any(|(id, _)| id == "notify-002"));
    // All should have project_name "my-app"
    assert!(expired.iter().all(|(_, pn)| pn == "my-app"));
}

#[test]
fn test_cannot_approve_after_timeout() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "timeout-approve", "my-app", 1, 0, "h1", None).unwrap();

    // check_approval_status auto-marks as timed out
    let record = approval::check_approval_status(&db, "timeout-approve").unwrap();
    assert_eq!(record.status, ApprovalStatus::TimedOut);

    // Attempting to approve should fail
    let result = approval::approve(&db, "timeout-approve", "alice", &[], None);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("cannot approve"));
}

#[test]
fn test_cannot_reject_after_timeout() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    approval::request_approval(&db, "timeout-reject", "my-app", 1, 0, "h1", None).unwrap();

    // Auto-expire
    let _ = approval::check_approval_status(&db, "timeout-reject").unwrap();

    let result = approval::reject(&db, "timeout-reject", "bob", &[], Some("too late"));
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("cannot reject"));
}

#[test]
fn test_deploy_locks_table_created() {
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    let conn = db.conn();
    let count: i32 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='deploy_locks'",
        [],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn test_cross_module_rollback_with_approval_timeout() {
    // Scenario: A deploy is pending approval, times out,
    // and the system correctly reports it cannot be resumed.
    let db = deployer::db::Database::open_in_memory().unwrap();
    db.migrate().unwrap();

    // Create an approval that will time out immediately
    approval::request_approval(&db, "cross-001", "my-app", 2, 0, "artifact_v1", None).unwrap();

    // Simulate time passing - check status triggers auto-timeout
    let record = approval::check_approval_status(&db, "cross-001").unwrap();
    assert_eq!(record.status, ApprovalStatus::TimedOut);

    // Attempting to resume deployment after timeout should fail
    let result = approval::validate_resume(&db, "cross-001", "artifact_v1");
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("timed out"));
}
