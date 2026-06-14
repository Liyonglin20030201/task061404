use anyhow::Result;
use crate::db::Database;

#[derive(Debug, Clone, PartialEq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    TimedOut,
    Cancelled,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &str {
        match self {
            ApprovalStatus::Pending => "pending",
            ApprovalStatus::Approved => "approved",
            ApprovalStatus::Rejected => "rejected",
            ApprovalStatus::TimedOut => "timed_out",
            ApprovalStatus::Cancelled => "cancelled",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "approved" => ApprovalStatus::Approved,
            "rejected" => ApprovalStatus::Rejected,
            "timed_out" => ApprovalStatus::TimedOut,
            "cancelled" => ApprovalStatus::Cancelled,
            _ => ApprovalStatus::Pending,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ApprovalRecord {
    pub deploy_id: String,
    pub project_name: String,
    pub status: ApprovalStatus,
    pub required_count: u32,
    pub approved_count: u32,
    pub rejected_count: u32,
    pub artifact_hash: String,
    pub config_snapshot: Option<String>,
    pub requested_at: String,
    pub timeout_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ApproverAction {
    pub approver: String,
    pub action: String,
    pub comment: Option<String>,
    pub created_at: String,
}

pub fn create_approval(
    db: &Database,
    deploy_id: &str,
    project_name: &str,
    required_count: u32,
    timeout_hours: u64,
    artifact_hash: &str,
    config_snapshot: Option<&str>,
) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "INSERT INTO approvals (deploy_id, project_name, required_count, artifact_hash, config_snapshot, timeout_at)
         VALUES (?1, ?2, ?3, ?4, ?5, datetime('now', '+' || ?6 || ' hours'))",
        rusqlite::params![deploy_id, project_name, required_count, artifact_hash, config_snapshot.unwrap_or(""), timeout_hours as i64],
    )?;
    Ok(())
}

pub fn get_approval(db: &Database, deploy_id: &str) -> Result<ApprovalRecord> {
    let conn = db.conn();
    let record = conn.query_row(
        "SELECT deploy_id, project_name, status, required_count, approved_count, rejected_count,
                artifact_hash, config_snapshot, requested_at, timeout_at, resolved_at
         FROM approvals WHERE deploy_id = ?1",
        rusqlite::params![deploy_id],
        |row| {
            Ok(ApprovalRecord {
                deploy_id: row.get(0)?,
                project_name: row.get(1)?,
                status: ApprovalStatus::from_str(&row.get::<_, String>(2)?),
                required_count: row.get(3)?,
                approved_count: row.get(4)?,
                rejected_count: row.get(5)?,
                artifact_hash: row.get(6)?,
                config_snapshot: row.get(7)?,
                requested_at: row.get(8)?,
                timeout_at: row.get(9)?,
                resolved_at: row.get(10)?,
            })
        },
    )?;
    Ok(record)
}

pub fn record_action(
    db: &Database,
    deploy_id: &str,
    approver: &str,
    action: &str,
    comment: Option<&str>,
) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "INSERT INTO approval_actions (deploy_id, approver, action, comment)
         VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![deploy_id, approver, action, comment.unwrap_or("")],
    )?;

    let count_field = if action == "approved" { "approved_count" } else { "rejected_count" };
    conn.execute(
        &format!("UPDATE approvals SET {} = {} + 1 WHERE deploy_id = ?1", count_field, count_field),
        rusqlite::params![deploy_id],
    )?;
    Ok(())
}

pub fn update_status(db: &Database, deploy_id: &str, status: ApprovalStatus) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "UPDATE approvals SET status = ?1, resolved_at = datetime('now') WHERE deploy_id = ?2",
        rusqlite::params![status.as_str(), deploy_id],
    )?;
    Ok(())
}

pub fn list_pending(db: &Database, project_name: Option<&str>) -> Result<Vec<ApprovalRecord>> {
    let conn = db.conn();
    let mut sql = "SELECT deploy_id, project_name, status, required_count, approved_count, rejected_count,
                          artifact_hash, config_snapshot, requested_at, timeout_at, resolved_at
                   FROM approvals WHERE status = 'pending'".to_string();
    if project_name.is_some() {
        sql.push_str(" AND project_name = ?1");
    }
    sql.push_str(" ORDER BY requested_at DESC");

    let mut stmt = conn.prepare(&sql)?;
    let rows = if let Some(pn) = project_name {
        stmt.query_map(rusqlite::params![pn], |row| {
            Ok(ApprovalRecord {
                deploy_id: row.get(0)?,
                project_name: row.get(1)?,
                status: ApprovalStatus::from_str(&row.get::<_, String>(2)?),
                required_count: row.get(3)?,
                approved_count: row.get(4)?,
                rejected_count: row.get(5)?,
                artifact_hash: row.get(6)?,
                config_snapshot: row.get(7)?,
                requested_at: row.get(8)?,
                timeout_at: row.get(9)?,
                resolved_at: row.get(10)?,
            })
        })?
    } else {
        stmt.query_map([], |row| {
            Ok(ApprovalRecord {
                deploy_id: row.get(0)?,
                project_name: row.get(1)?,
                status: ApprovalStatus::from_str(&row.get::<_, String>(2)?),
                required_count: row.get(3)?,
                approved_count: row.get(4)?,
                rejected_count: row.get(5)?,
                artifact_hash: row.get(6)?,
                config_snapshot: row.get(7)?,
                requested_at: row.get(8)?,
                timeout_at: row.get(9)?,
                resolved_at: row.get(10)?,
            })
        })?
    };

    let mut results = Vec::new();
    for row in rows {
        results.push(row?);
    }
    Ok(results)
}
