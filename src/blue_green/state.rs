use anyhow::Result;
use crate::db::Database;
use crate::errors::DeployError;

#[derive(Debug, Clone, PartialEq)]
pub enum Environment {
    Blue,
    Green,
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
    pub last_switch_at: Option<String>,
    pub last_deploy_id: Option<String>,
}

pub fn load_state(db: &Database, project_name: &str) -> Result<BlueGreenState> {
    let conn = db.conn();
    let result = conn.query_row(
        "SELECT active_env, last_switch_at, last_deploy_id FROM blue_green_state WHERE project_name = ?1",
        rusqlite::params![project_name],
        |row| {
            Ok(BlueGreenState {
                project_name: project_name.to_string(),
                active_env: Environment::from_str(&row.get::<_, String>(0)?),
                last_switch_at: row.get(1)?,
                last_deploy_id: row.get(2)?,
            })
        },
    );

    match result {
        Ok(state) => Ok(state),
        Err(rusqlite::Error::QueryReturnedNoRows) => {
            Ok(BlueGreenState {
                project_name: project_name.to_string(),
                active_env: Environment::Blue,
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
        "INSERT INTO blue_green_state (project_name, active_env, last_switch_at)
         VALUES (?1, ?2, datetime('now'))
         ON CONFLICT(project_name) DO UPDATE SET
            active_env = ?2,
            last_switch_at = datetime('now'),
            updated_at = datetime('now')",
        rusqlite::params![project_name, new_active.as_str()],
    )?;
    Ok(())
}
