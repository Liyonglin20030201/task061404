use anyhow::Result;
use rusqlite::Connection;
use serde::Serialize;

#[derive(Debug, Serialize, Clone)]
pub struct DeploymentLog {
    pub deploy_id: String,
    pub target_server: String,
    pub project_name: String,
    pub project_type: String,
    pub version_tag: String,
    pub artifact_hash: String,
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub duration_ms: Option<i64>,
    pub error_message: Option<String>,
}

pub fn insert_deployment(conn: &Connection, log: &DeploymentLog) -> Result<()> {
    conn.execute(
        "INSERT INTO deployments (deploy_id, target_server, project_name, project_type, version_tag, artifact_hash, status, started_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            log.deploy_id,
            log.target_server,
            log.project_name,
            log.project_type,
            log.version_tag,
            log.artifact_hash,
            log.status,
            log.started_at,
        ],
    )?;
    Ok(())
}

pub fn update_status(
    conn: &Connection,
    deploy_id: &str,
    status: &str,
    error_message: Option<&str>,
    duration_ms: Option<i64>,
) -> Result<()> {
    conn.execute(
        "UPDATE deployments SET status = ?1, error_message = ?2, duration_ms = ?3, finished_at = datetime('now') WHERE deploy_id = ?4",
        rusqlite::params![status, error_message, duration_ms, deploy_id],
    )?;
    Ok(())
}

pub fn query_logs(
    conn: &Connection,
    count: usize,
    target: Option<&str>,
    status: Option<&str>,
) -> Result<Vec<DeploymentLog>> {
    let mut sql = String::from(
        "SELECT deploy_id, target_server, project_name, project_type, version_tag, artifact_hash, status, started_at, finished_at, duration_ms, error_message FROM deployments WHERE 1=1",
    );
    let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

    if let Some(t) = target {
        sql.push_str(" AND target_server = ?");
        params.push(Box::new(t.to_string()));
    }
    if let Some(s) = status {
        sql.push_str(" AND status = ?");
        params.push(Box::new(s.to_string()));
    }
    sql.push_str(" ORDER BY started_at DESC LIMIT ?");
    params.push(Box::new(count as i64));

    let mut stmt = conn.prepare(&sql)?;
    let param_refs: Vec<&dyn rusqlite::types::ToSql> = params.iter().map(|p| p.as_ref()).collect();
    let rows = stmt.query_map(param_refs.as_slice(), |row| {
        Ok(DeploymentLog {
            deploy_id: row.get(0)?,
            target_server: row.get(1)?,
            project_name: row.get(2)?,
            project_type: row.get(3)?,
            version_tag: row.get(4)?,
            artifact_hash: row.get(5)?,
            status: row.get(6)?,
            started_at: row.get(7)?,
            finished_at: row.get(8)?,
            duration_ms: row.get(9)?,
            error_message: row.get(10)?,
        })
    })?;

    let mut logs = Vec::new();
    for row in rows {
        logs.push(row?);
    }
    Ok(logs)
}
