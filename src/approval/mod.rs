pub mod store;

use anyhow::Result;
use crate::db::Database;
use crate::errors::DeployError;

pub use store::{ApprovalRecord, ApprovalStatus, ApproverAction};

pub fn request_approval(
    db: &Database,
    deploy_id: &str,
    project_name: &str,
    required_count: u32,
    timeout_hours: u64,
    artifact_hash: &str,
    config_snapshot: Option<&str>,
) -> Result<()> {
    store::create_approval(db, deploy_id, project_name, required_count, timeout_hours, artifact_hash, config_snapshot)
}

pub fn approve(
    db: &Database,
    deploy_id: &str,
    approver: &str,
    allowed_approvers: &[String],
    comment: Option<&str>,
) -> Result<ApprovalRecord> {
    if !allowed_approvers.is_empty() && !allowed_approvers.iter().any(|a| a == approver) {
        return Err(DeployError::ApproverNotAllowed {
            approver: approver.to_string(),
        }.into());
    }

    // Check timeout before allowing approval
    let record = check_approval_status(db, deploy_id)?;
    if record.status != ApprovalStatus::Pending {
        return Err(DeployError::ApprovalInvalidResume {
            deploy_id: deploy_id.to_string(),
            status: format!("cannot approve: status is already '{}'", record.status.as_str()),
        }.into());
    }

    store::record_action(db, deploy_id, approver, "approved", comment)?;
    let record = store::get_approval(db, deploy_id)?;

    if record.approved_count >= record.required_count {
        store::update_status(db, deploy_id, ApprovalStatus::Approved)?;
    }

    store::get_approval(db, deploy_id)
}

pub fn reject(
    db: &Database,
    deploy_id: &str,
    rejector: &str,
    allowed_approvers: &[String],
    reason: Option<&str>,
) -> Result<ApprovalRecord> {
    if !allowed_approvers.is_empty() && !allowed_approvers.iter().any(|a| a == rejector) {
        return Err(DeployError::ApproverNotAllowed {
            approver: rejector.to_string(),
        }.into());
    }

    let record = check_approval_status(db, deploy_id)?;
    if record.status != ApprovalStatus::Pending {
        return Err(DeployError::ApprovalInvalidResume {
            deploy_id: deploy_id.to_string(),
            status: format!("cannot reject: status is already '{}'", record.status.as_str()),
        }.into());
    }

    store::record_action(db, deploy_id, rejector, "rejected", reason)?;
    store::update_status(db, deploy_id, ApprovalStatus::Rejected)?;
    store::get_approval(db, deploy_id)
}

/// Check approval status with automatic timeout enforcement.
/// If the approval has been pending longer than timeout_hours, it is automatically
/// marked as cancelled and an error is returned.
pub fn check_approval_status(db: &Database, deploy_id: &str) -> Result<ApprovalRecord> {
    let record = store::get_approval(db, deploy_id)?;

    if record.status == ApprovalStatus::Pending {
        let now = chrono::Utc::now();
        if let Ok(timeout_at) = chrono::NaiveDateTime::parse_from_str(&record.timeout_at, "%Y-%m-%d %H:%M:%S") {
            let timeout_utc = timeout_at.and_utc();
            if now > timeout_utc {
                // Auto-cancel: 24h (or configured hours) without approval
                store::update_status(db, deploy_id, ApprovalStatus::TimedOut)?;
                return store::get_approval(db, deploy_id);
            }
        }
    }

    Ok(record)
}

/// Scan all pending approvals and auto-cancel any that have exceeded their timeout.
/// Call this periodically or at startup.
pub fn expire_stale_approvals(db: &Database) -> Result<u32> {
    let pending = store::list_pending(db, None)?;
    let now = chrono::Utc::now();
    let mut expired_count = 0u32;

    for record in pending {
        if let Ok(timeout_at) = chrono::NaiveDateTime::parse_from_str(&record.timeout_at, "%Y-%m-%d %H:%M:%S") {
            let timeout_utc = timeout_at.and_utc();
            if now > timeout_utc {
                store::update_status(db, &record.deploy_id, ApprovalStatus::TimedOut)?;
                expired_count += 1;
                tracing::info!("Auto-cancelled approval {} (timed out)", record.deploy_id);
            }
        }
    }

    Ok(expired_count)
}

/// Returns the list of deploy_ids that were expired (for notification purposes).
pub fn expire_stale_approvals_with_ids(db: &Database) -> Result<Vec<(String, String)>> {
    let pending = store::list_pending(db, None)?;
    let now = chrono::Utc::now();
    let mut expired = Vec::new();

    for record in pending {
        if let Ok(timeout_at) = chrono::NaiveDateTime::parse_from_str(&record.timeout_at, "%Y-%m-%d %H:%M:%S") {
            let timeout_utc = timeout_at.and_utc();
            if now > timeout_utc {
                store::update_status(db, &record.deploy_id, ApprovalStatus::TimedOut)?;
                expired.push((record.deploy_id.clone(), record.project_name.clone()));
                tracing::info!("Auto-cancelled approval {} (timed out)", record.deploy_id);
            }
        }
    }

    Ok(expired)
}

pub fn validate_resume(
    db: &Database,
    deploy_id: &str,
    current_artifact_hash: &str,
) -> Result<()> {
    let record = check_approval_status(db, deploy_id)?;

    match record.status {
        ApprovalStatus::Approved => {}
        ApprovalStatus::Pending => {
            return Err(DeployError::ApprovalPending {
                deploy_id: deploy_id.to_string(),
                approved: record.approved_count,
                required: record.required_count,
            }.into());
        }
        ApprovalStatus::Rejected => {
            return Err(DeployError::ApprovalRejected {
                deploy_id: deploy_id.to_string(),
                rejector: "reviewer".to_string(),
            }.into());
        }
        ApprovalStatus::TimedOut => {
            return Err(DeployError::ApprovalTimedOut {
                deploy_id: deploy_id.to_string(),
            }.into());
        }
        ApprovalStatus::Cancelled => {
            return Err(DeployError::ApprovalInvalidResume {
                deploy_id: deploy_id.to_string(),
                status: "cancelled".to_string(),
            }.into());
        }
    }

    if !record.artifact_hash.is_empty()
        && !current_artifact_hash.is_empty()
        && record.artifact_hash != current_artifact_hash
    {
        return Err(DeployError::ApprovalInvalidResume {
            deploy_id: deploy_id.to_string(),
            status: "artifact hash mismatch - rebuild required".to_string(),
        }.into());
    }

    Ok(())
}
