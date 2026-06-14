pub mod state;

use anyhow::Result;

use crate::config::BlueGreenConfig;
use crate::db::Database;
use crate::errors::DeployError;
use crate::remote;

use state::{BlueGreenState, Environment, SwitchLockGuard, SwitchPhase};

pub async fn run_blue_green_deploy(
    config: &crate::config::Config,
    bg_config: &BlueGreenConfig,
    args: &crate::cli::DeployArgs,
    db: &Database,
) -> Result<()> {
    // Acquire distributed lock to prevent concurrent switch operations
    let lock = SwitchLockGuard::acquire(db, &config.project.name)?;

    let state = state::load_state(db, &config.project.name)?;

    if state.switch_phase != SwitchPhase::Stable {
        return Err(DeployError::BlueGreenStateCorrupted {
            reason: format!(
                "previous switch did not complete (phase={}). Run `deployer blue-green-status` and resolve manually.",
                state.switch_phase.as_str()
            ),
        }.into());
    }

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

    let switch_cmd = &bg_config.switch_script;
    if switch_cmd.is_empty() {
        return Err(DeployError::BlueGreenSwitchFailed {
            reason: "switch_script is empty".to_string(),
        }.into());
    }

    // Persist intent BEFORE executing switch - crash recovery can detect incomplete switch
    state::save_state(db, &config.project.name, &inactive_env)?;
    state::mark_switching(db, &config.project.name)?;

    tracing::info!("Switching traffic: {} -> {}", state.active_env.as_str(), inactive_env.as_str());

    if let Err(e) = remote::exec::remote_exec(active_server, switch_cmd).await {
        // Rollback state on switch failure
        state::save_state(db, &config.project.name, &state.active_env)?;
        return Err(DeployError::BlueGreenSwitchFailed {
            reason: format!("switch script failed: {}", e),
        }.into());
    }

    // Drain old connections from the previously-active environment
    state::mark_draining(db, &config.project.name)?;
    let drain_cmd = format!(
        "ss -tnp state established | grep -v ':{port}' || true; sleep 1; ss -K dst {host} || true",
        port = server.port,
        host = active_server.host,
    );
    let _ = remote::exec::remote_exec_no_fail(active_server, &drain_cmd).await;

    // Mark stable after drain completes
    state::save_state(db, &config.project.name, &inactive_env)?;
    lock.release()?;
    tracing::info!("Traffic switched to {}, old connections drained", inactive_env.as_str());

    Ok(())
}

pub fn get_status(db: &Database, project_name: &str) -> Result<BlueGreenState> {
    state::load_state(db, project_name)
}
