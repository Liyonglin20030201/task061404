pub mod strategy;

use anyhow::Result;

use crate::config::ServerConfig;
use crate::db::Database;
use crate::errors::DeployError;
use crate::remote::exec::remote_exec;

pub async fn perform_rollback(
    server: &ServerConfig,
    target: &str,
    version: Option<&str>,
    db: &Database,
) -> Result<()> {
    let record = if let Some(tag) = version {
        match db.get_version_by_tag(target, tag)? {
            Some(r) => r,
            None => {
                println!("Error: version '{}' not found for server '{}'.", tag, target);
                let recent = db.list_successful_versions(target, 5)?;
                if !recent.is_empty() {
                    println!("\nRecent successful versions:");
                    for v in &recent {
                        let marker = if v.is_current { " (current)" } else { "" };
                        println!("  {} - {}{}", v.version_tag, v.created_at, marker);
                    }
                }
                anyhow::bail!("Rollback aborted.");
            }
        }
    } else {
        db.get_previous_version(target)?
            .ok_or_else(|| DeployError::NoPreviousVersion {
                target: target.to_string(),
            })?
    };

    println!(
        "Rolling back '{}' to version '{}' (from {})",
        target, record.version_tag, record.created_at
    );

    // Restore from backup
    let restore_cmd = format!(
        "rm -rf {}/* && cp -r {}/* {}/ 2>/dev/null || true",
        server.deploy_path, record.remote_path, server.deploy_path
    );
    tracing::info!("Restoring from: {}", record.remote_path);
    remote_exec(server, &restore_cmd).await?;

    // Restart service
    crate::pipeline::restart::restart_service(server).await?;

    // Update version tracking
    db.set_current_version(target, &record.version_tag)?;

    // Health check if configured
    if let Some(health_cfg) = &server.health {
        match crate::pipeline::health::check_health(health_cfg, health_cfg.timeout_secs).await {
            Ok(()) => println!("Rollback successful - health check passed"),
            Err(e) => {
                println!("WARNING: Rollback completed but health check failed: {}", e);
            }
        }
    } else {
        println!("Rollback completed (no health check configured)");
    }

    Ok(())
}
