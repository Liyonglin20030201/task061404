pub mod state;

use anyhow::Result;

use crate::config::BlueGreenConfig;
use crate::db::Database;
use crate::errors::DeployError;
use crate::remote;

use state::{BlueGreenState, Environment};

pub async fn run_blue_green_deploy(
    config: &crate::config::Config,
    bg_config: &BlueGreenConfig,
    args: &crate::cli::DeployArgs,
    db: &Database,
) -> Result<()> {
    let state = state::load_state(db, &config.project.name)?;
    let inactive_env = state.active_env.opposite();

    let target_server_name = match inactive_env {
        Environment::Blue => &bg_config.blue_server,
        Environment::Green => &bg_config.green_server,
    };

    let server = config
        .servers
        .get(target_server_name)
        .ok_or_else(|| anyhow::anyhow!(
            "Blue-green server '{}' not found in config",
            target_server_name
        ))?;

    tracing::info!(
        "Blue-green deploy: active={}, deploying to {} ({})",
        state.active_env.as_str(),
        inactive_env.as_str(),
        target_server_name
    );

    let ctx = crate::pipeline::context::PipelineContext::new(
        config.clone(),
        target_server_name.clone(),
        db,
        false,
    )?;

    crate::pipeline::run_deploy(ctx, args).await?;

    let active_server_name = match state.active_env {
        Environment::Blue => &bg_config.blue_server,
        Environment::Green => &bg_config.green_server,
    };
    let active_server = config
        .servers
        .get(active_server_name)
        .ok_or_else(|| anyhow::anyhow!(
            "Blue-green active server '{}' not found in config",
            active_server_name
        ))?;

    tracing::info!("Switching traffic: {} -> {}", state.active_env.as_str(), inactive_env.as_str());

    let switch_cmd = &bg_config.switch_script;
    if switch_cmd.is_empty() {
        return Err(DeployError::BlueGreenSwitchFailed {
            reason: "switch_script is empty".to_string(),
        }.into());
    }

    match remote::exec::remote_exec(active_server, switch_cmd).await {
        Ok(_) => {
            state::save_state(db, &config.project.name, &inactive_env)?;
            tracing::info!("Traffic switched to {}", inactive_env.as_str());
            Ok(())
        }
        Err(e) => {
            Err(DeployError::BlueGreenSwitchFailed {
                reason: format!("switch script failed: {}", e),
            }.into())
        }
    }
}

pub fn get_status(db: &Database, project_name: &str) -> Result<BlueGreenState> {
    state::load_state(db, project_name)
}
