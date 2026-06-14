use anyhow::Result;
use rusqlite::Connection;

#[derive(Debug, Clone)]
pub struct VersionRecord {
    pub target_server: String,
    pub version_tag: String,
    pub artifact_hash: String,
    pub remote_path: String,
    pub deploy_id: String,
    pub is_current: bool,
    pub created_at: String,
}

pub fn insert_version(conn: &Connection, record: &VersionRecord) -> Result<()> {
    conn.execute(
        "UPDATE versions SET is_current = 0 WHERE target_server = ?1",
        rusqlite::params![record.target_server],
    )?;
    conn.execute(
        "INSERT INTO versions (target_server, version_tag, artifact_hash, remote_path, deploy_id, is_current)
         VALUES (?1, ?2, ?3, ?4, ?5, 1)",
        rusqlite::params![
            record.target_server,
            record.version_tag,
            record.artifact_hash,
            record.remote_path,
            record.deploy_id,
        ],
    )?;
    Ok(())
}

pub fn list_versions(conn: &Connection, target: &str) -> Result<Vec<VersionRecord>> {
    let mut stmt = conn.prepare(
        "SELECT target_server, version_tag, artifact_hash, remote_path, deploy_id, is_current, created_at
         FROM versions WHERE target_server = ?1 ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map(rusqlite::params![target], |row| {
        Ok(VersionRecord {
            target_server: row.get(0)?,
            version_tag: row.get(1)?,
            artifact_hash: row.get(2)?,
            remote_path: row.get(3)?,
            deploy_id: row.get(4)?,
            is_current: row.get::<_, i32>(5)? != 0,
            created_at: row.get(6)?,
        })
    })?;

    let mut versions = Vec::new();
    for row in rows {
        versions.push(row?);
    }
    Ok(versions)
}

pub fn get_previous_version(conn: &Connection, target: &str) -> Result<Option<VersionRecord>> {
    let mut stmt = conn.prepare(
        "SELECT target_server, version_tag, artifact_hash, remote_path, deploy_id, is_current, created_at
         FROM versions WHERE target_server = ?1 AND is_current = 0
         ORDER BY created_at DESC LIMIT 1",
    )?;
    let mut rows = stmt.query_map(rusqlite::params![target], |row| {
        Ok(VersionRecord {
            target_server: row.get(0)?,
            version_tag: row.get(1)?,
            artifact_hash: row.get(2)?,
            remote_path: row.get(3)?,
            deploy_id: row.get(4)?,
            is_current: row.get::<_, i32>(5)? != 0,
            created_at: row.get(6)?,
        })
    })?;

    match rows.next() {
        Some(Ok(record)) => Ok(Some(record)),
        Some(Err(e)) => Err(e.into()),
        None => Ok(None),
    }
}

pub fn get_version_by_tag(
    conn: &Connection,
    target: &str,
    tag: &str,
) -> Result<Option<VersionRecord>> {
    let mut stmt = conn.prepare(
        "SELECT target_server, version_tag, artifact_hash, remote_path, deploy_id, is_current, created_at
         FROM versions WHERE target_server = ?1 AND version_tag = ?2",
    )?;
    let mut rows = stmt.query_map(rusqlite::params![target, tag], |row| {
        Ok(VersionRecord {
            target_server: row.get(0)?,
            version_tag: row.get(1)?,
            artifact_hash: row.get(2)?,
            remote_path: row.get(3)?,
            deploy_id: row.get(4)?,
            is_current: row.get::<_, i32>(5)? != 0,
            created_at: row.get(6)?,
        })
    })?;

    match rows.next() {
        Some(Ok(record)) => Ok(Some(record)),
        Some(Err(e)) => Err(e.into()),
        None => Ok(None),
    }
}

pub fn set_current(conn: &Connection, target: &str, version_tag: &str) -> Result<()> {
    conn.execute(
        "UPDATE versions SET is_current = 0 WHERE target_server = ?1",
        rusqlite::params![target],
    )?;
    conn.execute(
        "UPDATE versions SET is_current = 1 WHERE target_server = ?1 AND version_tag = ?2",
        rusqlite::params![target, version_tag],
    )?;
    Ok(())
}

pub fn prune_versions(conn: &Connection, target: &str, max_keep: usize) -> Result<()> {
    conn.execute(
        "DELETE FROM versions WHERE target_server = ?1 AND id NOT IN (
            SELECT id FROM versions WHERE target_server = ?1 ORDER BY created_at DESC LIMIT ?2
        )",
        rusqlite::params![target, max_keep as i64],
    )?;
    Ok(())
}

pub fn list_successful_versions(
    conn: &Connection,
    target: &str,
    limit: usize,
) -> Result<Vec<VersionRecord>> {
    let mut stmt = conn.prepare(
        "SELECT v.target_server, v.version_tag, v.artifact_hash, v.remote_path, v.deploy_id, v.is_current, v.created_at
         FROM versions v
         INNER JOIN deployments d ON v.deploy_id = d.deploy_id
         WHERE v.target_server = ?1 AND d.status = 'success'
         ORDER BY v.created_at DESC
         LIMIT ?2",
    )?;
    let rows = stmt.query_map(rusqlite::params![target, limit as i64], |row| {
        Ok(VersionRecord {
            target_server: row.get(0)?,
            version_tag: row.get(1)?,
            artifact_hash: row.get(2)?,
            remote_path: row.get(3)?,
            deploy_id: row.get(4)?,
            is_current: row.get::<_, i32>(5)? != 0,
            created_at: row.get(6)?,
        })
    })?;

    let mut versions = Vec::new();
    for row in rows {
        versions.push(row?);
    }
    Ok(versions)
}
