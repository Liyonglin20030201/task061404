pub mod logs;
pub mod migrations;
pub mod versions;

use anyhow::Result;
use rusqlite::Connection;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use self::logs::DeploymentLog;
use self::versions::VersionRecord;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open_or_create() -> Result<Self> {
        let db_path = Self::db_path()?;
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(&db_path)?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn db_path() -> Result<PathBuf> {
        let base = dirs::home_dir()
            .ok_or_else(|| anyhow::anyhow!("Cannot determine home directory"))?;
        Ok(base.join(".deployer").join("deployer.db"))
    }

    pub fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }

    pub fn migrate(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        migrations::run_migrations(&conn)?;
        Ok(())
    }

    pub fn record_deployment(&self, log: &DeploymentLog) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        logs::insert_deployment(&conn, log)
    }

    pub fn update_deployment_status(
        &self,
        deploy_id: &str,
        status: &str,
        error_message: Option<&str>,
        duration_ms: Option<i64>,
    ) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        logs::update_status(&conn, deploy_id, status, error_message, duration_ms)
    }

    pub fn query_logs(
        &self,
        count: usize,
        target: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<DeploymentLog>> {
        let conn = self.conn.lock().unwrap();
        logs::query_logs(&conn, count, target, status)
    }

    pub fn record_version(&self, record: &VersionRecord) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        versions::insert_version(&conn, record)
    }

    pub fn list_versions(&self, target: &str) -> Result<Vec<VersionRecord>> {
        let conn = self.conn.lock().unwrap();
        versions::list_versions(&conn, target)
    }

    pub fn list_successful_versions(&self, target: &str, limit: usize) -> Result<Vec<VersionRecord>> {
        let conn = self.conn.lock().unwrap();
        versions::list_successful_versions(&conn, target, limit)
    }

    pub fn get_previous_version(&self, target: &str) -> Result<Option<VersionRecord>> {
        let conn = self.conn.lock().unwrap();
        versions::get_previous_version(&conn, target)
    }

    pub fn get_version_by_tag(&self, target: &str, tag: &str) -> Result<Option<VersionRecord>> {
        let conn = self.conn.lock().unwrap();
        versions::get_version_by_tag(&conn, target, tag)
    }

    pub fn set_current_version(&self, target: &str, version_tag: &str) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        versions::set_current(&conn, target, version_tag)
    }

    pub fn prune_versions(&self, target: &str, max_keep: usize) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        versions::prune_versions(&conn, target, max_keep)
    }
}
