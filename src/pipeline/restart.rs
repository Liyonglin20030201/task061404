use anyhow::Result;

use crate::config::ServerConfig;
use crate::remote::exec::{remote_exec, remote_exec_no_fail};

pub async fn restart_service(server: &ServerConfig) -> Result<()> {
    let service = &server.service;

    // Pre-restart hook
    if !service.pre_restart.is_empty() {
        tracing::info!("Running pre-restart hook: {}", service.pre_restart);
        remote_exec(server, &service.pre_restart).await?;
    }

    // Restart based on service type
    let restart_cmd = match service.service_type.as_str() {
        "systemd" => format!("sudo systemctl restart {}", service.name),
        "pm2" => format!("pm2 restart {}", service.name),
        "supervisor" => format!("sudo supervisorctl restart {}", service.name),
        other => {
            anyhow::bail!("Unknown service type: '{}'. Use systemd, pm2, or supervisor.", other);
        }
    };

    tracing::info!("Restarting service: {}", restart_cmd);
    remote_exec(server, &restart_cmd).await?;

    // Verify service is running
    let verify_cmd = match service.service_type.as_str() {
        "systemd" => format!("systemctl is-active {}", service.name),
        "pm2" => format!("pm2 show {} | grep status | grep online", service.name),
        "supervisor" => format!("supervisorctl status {} | grep RUNNING", service.name),
        _ => String::new(),
    };

    if !verify_cmd.is_empty() {
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        let output = remote_exec_no_fail(server, &verify_cmd).await?;
        if output.exit_code != 0 {
            tracing::warn!("Service may not be running properly after restart");
        }
    }

    // Post-restart hook
    if !service.post_restart.is_empty() {
        tracing::info!("Running post-restart hook: {}", service.post_restart);
        remote_exec(server, &service.post_restart).await?;
    }

    tracing::info!("Service restarted successfully");
    Ok(())
}
