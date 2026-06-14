use anyhow::Result;
use crate::db::Database;
use crate::errors::DeployError;

pub struct SwitchLockGuard<'a> {
    db: &'a Database,
    project_name: String,
}

impl<'a> SwitchLockGuard<'a> {
    pub fn acquire(db: &'a Database, project_name: &str) -> Result<Self> {
        let conn = db.conn();
        let affected = conn.execute(
            "INSERT INTO deploy_locks (lock_key, holder, acquired_at)
             VALUES (?1, ?2, datetime('now'))
             ON CONFLICT(lock_key) DO UPDATE SET
                holder = excluded.holder,
                acquired_at = excluded.acquired_at
             WHERE datetime('now') > datetime(deploy_locks.acquired_at, '+5 minutes')",
            rusqlite::params![
                format!("bg_switch:{}", project_name),
                std::process::id().to_string(),
            ],
        )?;
        if affected == 0 {
            return Err(DeployError::BlueGreenStateCorrupted {
                reason: format!(
                    "another switch operation is in progress for '{}'. Wait or resolve manually.",
                    project_name
                ),
            }.into());
        }
        Ok(Self {
            db,
            project_name: project_name.to_string(),
        })
    }

    pub fn release(self) -> Result<()> {
        self.release_inner()
    }

    fn release_inner(&self) -> Result<()> {
        let conn = self.db.conn();
        conn.execute(
            "DELETE FROM deploy_locks WHERE lock_key = ?1",
            rusqlite::params![format!("bg_switch:{}", self.project_name)],
        )?;
        Ok(())
    }
}

impl<'a> Drop for SwitchLockGuard<'a> {
    fn drop(&mut self) {
        let _ = self.release_inner();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Environment {
    Blue,
    Green,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SwitchPhase {
    Stable,
    Switching,
    Draining,
}

impl SwitchPhase {
    pub fn as_str(&self) -> &str {
        match self {
            SwitchPhase::Stable => "stable",
            SwitchPhase::Switching => "switching",
            SwitchPhase::Draining => "draining",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "switching" => SwitchPhase::Switching,
            "draining" => SwitchPhase::Draining,
            _ => SwitchPhase::Stable,
        }
    }
}

impl Environment {
    pub fn opposite(&self) -> Self {
        match self {
            Environment::Blue => Environment::Green,
            Environment::Green => Environment::Blue,
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Environment::Blue => "blue",
            Environment::Green => "green",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "green" => Environment::Green,
            _ => Environment::Blue,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BlueGreenState {
    pub project_name: String,
    pub active_env: Environment,
    pub switch_phase: SwitchPhase,
    pub last_switch_at: Option<String>,
    pub last_deploy_id: Option<String>,
}

pub fn load_state(db: &Database, project_name: &str) -> Result<BlueGreenState> {
    let conn = db.conn();
    let result = conn.query_row(
        "SELECT active_env, last_switch_at, last_deploy_id, switch_phase FROM blue_green_state WHERE project_name = ?1",
        rusqlite::params![project_name],
        |row| {
            Ok(BlueGreenState {
                project_name: project_name.to_string(),
                active_env: Environment::from_str(&row.get::<_, String>(0)?),
                last_switch_at: row.get(1)?,
                last_deploy_id: row.get(2)?,
                switch_phase: SwitchPhase::from_str(&row.get::<_, String>(3).unwrap_or_default()),
            })
        },
    );

    match result {
        Ok(state) => Ok(state),
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            Ok(BlueGreenState {
                project_name: project_name.to_string(),
                active_env: Environment::Blue,
                switch_phase: SwitchPhase::Stable,
                last_switch_at: None,
                last_deploy_id: None,
            })
        }
        Err(e) => Err(DeployError::BlueGreenStateCorrupted {
            reason: e.to_string(),
        }.into()),
    }
}

pub fn save_state(db: &Database, project_name: &str, new_active: &Environment) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "INSERT INTO blue_green_state (project_name, active_env, switch_phase, last_switch_at)
         VALUES (?1, ?2, 'stable', datetime('now'))
         ON CONFLICT(project_name) DO UPDATE SET
            active_env = ?2,
            switch_phase = 'stable',
            last_switch_at = datetime('now'),
            updated_at = datetime('now')",
        rusqlite::params![project_name, new_active.as_str()],
    )?;
    Ok(())
}

pub fn mark_switching(db: &Database, project_name: &str) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "UPDATE blue_green_state SET switch_phase = 'switching', updated_at = datetime('now') WHERE project_name = ?1",
        rusqlite::params![project_name],
    )?;
    Ok(())
}

pub fn mark_draining(db: &Database, project_name: &str) -> Result<()> {
    let conn = db.conn();
    conn.execute(
        "UPDATE blue_green_state SET switch_phase = 'draining', updated_at = datetime('now') WHERE project_name = ?1",
        rusqlite::params![project_name],
    )?;
    Ok(())
}

