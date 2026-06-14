use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Result;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::cli::DeployArgs;
use crate::config::{Config, ServerConfig};
use crate::db::Database;
use crate::errors::DeployError;
use crate::pipeline;

#[derive(Debug, Clone)]
pub struct ServerDeployResult {
    pub server_name: String,
    pub status: ServerDeployStatus,
    pub duration: Duration,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ServerDeployStatus {
    Success,
    Failed,
    Skipped,
}

pub enum FailStrategy {
    FailFast,
    ContinueAll,
}

impl FailStrategy {
    pub fn from_str(s: &str) -> Self {
        match s {
            "continue-all" => FailStrategy::ContinueAll,
            _ => FailStrategy::FailFast,
        }
    }
}

pub fn resolve_targets(
    config: &Config,
    target: &str,
    target_group: Option<&str>,
) -> Result<Vec<(String, ServerConfig)>> {
    if let Some(group) = target_group {
        let members = config.server_groups.get(group)
            .ok_or_else(|| anyhow::anyhow!("Server group '{}' not found in config", group))?;
        let mut servers = Vec::new();
        for name in members {
            let server = config.servers.get(name)
                .ok_or_else(|| anyhow::anyhow!("Server '{}' (in group '{}') not found in config", name, group))?;
            servers.push((name.clone(), server.clone()));
        }
        return Ok(servers);
    }

    if target.is_empty() {
        anyhow::bail!("No target specified. Use --target or --target-group");
    }

    let targets: Vec<&str> = target.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    let mut servers = Vec::new();
    for name in targets {
        let server = config.servers.get(name)
            .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", name))?;
        servers.push((name.to_string(), server.clone()));
    }
    Ok(servers)
}

pub async fn run_parallel_deploy(
    servers: Vec<(String, ServerConfig)>,
    config: &Config,
    args: &DeployArgs,
    _db: &Database,
    mp: &MultiProgress,
    style: &ProgressStyle,
    _deploy_id: &str,
    version_tag: &str,
    _artifact_hash: &str,
) -> Result<Vec<ServerDeployResult>> {
    let max_parallel = config.parallel.max_parallel;
    let fail_fast = matches!(FailStrategy::from_str(&args.fail_strategy), FailStrategy::FailFast);

    let semaphore = Arc::new(Semaphore::new(max_parallel));
    let cancelled = Arc::new(AtomicBool::new(false));

    let mut join_set = JoinSet::new();

    for (server_name, server_config) in servers {
        let sem = semaphore.clone();
        let cancel = cancelled.clone();
        let sn = server_name.clone();
        let sc = server_config.clone();
        let backup_base = sc.backup_path.clone();
        let vt = version_tag.to_string();
        let advanced = config.advanced.clone();
        let skip_health = args.skip_health;
        let use_fail_fast = fail_fast;

        let pb = mp.add(ProgressBar::new_spinner());
        pb.set_style(style.clone());
        pb.set_message(format!("[{}] Waiting...", sn));

        join_set.spawn(async move {
            let start = std::time::Instant::now();

            // Check cancellation before waiting for semaphore
            if use_fail_fast && cancel.load(Ordering::Relaxed) {
                pb.finish_with_message(format!("[{}] Skipped (fail-fast)", sn));
                return ServerDeployResult {
                    server_name: sn,
                    status: ServerDeployStatus::Skipped,
                    duration: start.elapsed(),
                    error: None,
                };
            }

            let _permit = sem.acquire().await.unwrap();

            // Re-check after acquiring permit - another task may have failed while we waited
            if use_fail_fast && cancel.load(Ordering::Relaxed) {
                pb.finish_with_message(format!("[{}] Skipped (fail-fast)", sn));
                return ServerDeployResult {
                    server_name: sn,
                    status: ServerDeployStatus::Skipped,
                    duration: start.elapsed(),
                    error: None,
                };
            }

            pb.set_message(format!("[{}] Deploying...", sn));

            let result = deploy_to_server(&sc, &sn, &vt, &backup_base, &advanced, skip_health, &*cancel, use_fail_fast).await;

            match result {
                Ok(()) => {
                    pb.finish_with_message(format!("[{}] Success", sn));
                    ServerDeployResult {
                        server_name: sn,
                        status: ServerDeployStatus::Success,
                        duration: start.elapsed(),
                        error: None,
                    }
                }
                Err(e) => {
                    let err_msg = e.to_string();
                    pb.finish_with_message(format!("[{}] FAILED: {}", sn, &err_msg));
                    if use_fail_fast {
                        cancel.store(true, Ordering::Relaxed);
                    }
                    // Clean up partially-uploaded artifacts on this server
                    let cleanup_cmd = format!("rm -rf {}/.deployer_tmp 2>/dev/null || true", sc.deploy_path);
                    let _ = crate::remote::exec::remote_exec_no_fail(&sc, &cleanup_cmd).await;
                    ServerDeployResult {
                        server_name: sn,
                        status: ServerDeployStatus::Failed,
                        duration: start.elapsed(),
                        error: Some(err_msg),
                    }
                }
            }
        });
    }

    let mut results = Vec::new();
    while let Some(result) = join_set.join_next().await {
        match result {
            Ok(r) => results.push(r),
            Err(e) => {
                results.push(ServerDeployResult {
                    server_name: "unknown".to_string(),
                    status: ServerDeployStatus::Failed,
                    duration: Duration::ZERO,
                    error: Some(format!("task panic: {}", e)),
                });
            }
        }
    }

    let failures: Vec<_> = results.iter()
        .filter(|r| r.status == ServerDeployStatus::Failed)
        .collect();

    if !failures.is_empty() {
        let summary = failures.iter()
            .map(|f| format!("{}: {}", f.server_name, f.error.as_deref().unwrap_or("unknown")))
            .collect::<Vec<_>>()
            .join("; ");
        return Err(DeployError::MultiServerFailure { summary }.into());
    }

    Ok(results)
}

async fn deploy_to_server(
    server: &ServerConfig,
    _server_name: &str,
    version_tag: &str,
    backup_base: &str,
    advanced: &crate::config::AdvancedConfig,
    skip_health: bool,
    cancelled: &AtomicBool,
    fail_fast: bool,
) -> Result<()> {
    // Backup
    let backup_path = format!("{}/{}", backup_base, version_tag);
    let backup_cmd = format!(
        "mkdir -p {} && cp -r {}/* {} 2>/dev/null || true",
        backup_path, server.deploy_path, backup_path
    );
    crate::remote::exec::remote_exec(server, &backup_cmd).await?;

    if fail_fast && cancelled.load(Ordering::Relaxed) {
        anyhow::bail!("cancelled by fail-fast before upload");
    }

    // Upload
    let artifact_path = std::path::PathBuf::from(&server.deploy_path);
    pipeline::upload::upload_artifacts(server, &artifact_path, advanced).await?;

    if fail_fast && cancelled.load(Ordering::Relaxed) {
        // Clean up uploaded artifacts since we won't restart
        let cleanup_cmd = format!("rm -rf {}/.deployer_tmp 2>/dev/null || true", server.deploy_path);
        let _ = crate::remote::exec::remote_exec_no_fail(server, &cleanup_cmd).await;
        anyhow::bail!("cancelled by fail-fast before restart");
    }

    // Restart
    pipeline::restart::restart_service(server).await?;

    // Health check
    if !skip_health {
        if let Some(health_cfg) = &server.health {
            pipeline::health::check_health(health_cfg, health_cfg.timeout_secs).await?;
        }
    }

    Ok(())
}
