mod cli;
mod config;
mod db;
mod errors;
mod keys;
mod logging;
mod notify;
mod pipeline;
mod project;
mod remote;
mod rollback;
mod template;
mod util;
mod blue_green;
mod approval;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};
use tracing_subscriber::EnvFilter;

use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    let filter = match cli.verbose {
        0 => "deployer=info",
        1 => "deployer=debug",
        _ => "deployer=trace",
    };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .init();

    let db = Arc::new(db::Database::open_or_create()?);
    db.migrate()?;

    // Spawn background approval-expiry poller (checks every 5 minutes)
    let poller_db = db.clone();
    let _poller_handle = tokio::spawn(async move {
        approval_expiry_poller(poller_db).await;
    });

    match cli.command {
        Command::Init(args) => cmd_init(args).await,
        Command::Deploy(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_deploy(args, cfg, &db, cli.non_interactive).await
        }
        Command::Build(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_build(args, cfg).await
        }
        Command::Upload(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_upload(args, cfg, &db).await
        }
        Command::Restart(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_restart(args, cfg).await
        }
        Command::Health(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_health(args, cfg).await
        }
        Command::Rollback(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_rollback(args, cfg, &db).await
        }
        Command::Logs(args) => cmd_logs(args, &db).await,
        Command::Keys(args) => cmd_keys(args).await,
        Command::Check(args) => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_check(args, cfg).await
        }
        Command::Info => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_info(cfg).await
        }
        Command::Approve(args) => cmd_approve(args, &db).await,
        Command::Reject(args) => cmd_reject(args, &db).await,
        Command::BlueGreenStatus => {
            let cfg = config::Config::load(&cli.config)?;
            cmd_blue_green_status(cfg, &db).await
        }
    }
}

async fn cmd_init(args: cli::InitArgs) -> Result<()> {
    use std::path::Path;

    let path = Path::new("deploy.toml");
    if path.exists() && !args.force {
        anyhow::bail!("deploy.toml already exists. Use --force to overwrite.");
    }

    let project_type = project::detect_project_type(Path::new("."));
    let template = config::generate_template(&project_type);
    std::fs::write(path, template)?;
    println!("Created deploy.toml (detected project type: {})", project_type.as_str());
    Ok(())
}

async fn cmd_deploy(
    args: cli::DeployArgs,
    cfg: config::Config,
    db: &db::Database,
    non_interactive: bool,
) -> Result<()> {
    // Blue-green mode
    if let Some(bg) = &cfg.blue_green {
        if bg.enabled {
            return blue_green::run_blue_green_deploy(&cfg, bg, &args, db).await;
        }
    }

    // Multi-server parallel mode
    let targets = pipeline::parallel::resolve_targets(&cfg, &args.target, args.target_group.as_deref())?;
    if targets.len() > 1 {
        let mp = indicatif::MultiProgress::new();
        let style = indicatif::ProgressStyle::default_spinner()
            .template("{spinner:.green} [{elapsed_precise}] {msg}")
            .unwrap();

        println!("Deploying to {} servers in parallel (max_parallel={})...", targets.len(), cfg.parallel.max_parallel);

        let results = pipeline::parallel::run_parallel_deploy(
            targets,
            &cfg,
            &args,
            db,
            &mp,
            &style,
            "",
            "",
            "",
        ).await?;

        println!("\nDeployment summary:");
        for r in &results {
            let icon = match r.status {
                pipeline::parallel::ServerDeployStatus::Success => "[OK]",
                pipeline::parallel::ServerDeployStatus::Failed => "[FAIL]",
                pipeline::parallel::ServerDeployStatus::Skipped => "[SKIP]",
            };
            println!("  {} {} ({:.1}s)", icon, r.server_name, r.duration.as_secs_f64());
        }
        return Ok(());
    }

    // Single-server mode
    let ctx = pipeline::context::PipelineContext::new(cfg, args.target.clone(), db, non_interactive)?;
    pipeline::run_deploy(ctx, &args).await
}

async fn cmd_build(args: cli::BuildArgs, cfg: config::Config) -> Result<()> {
    let project_type = project::detect_project_type(std::path::Path::new("."));
    pipeline::build::run_build(&cfg, &project_type, args.platform.as_deref()).await?;
    Ok(())
}

async fn cmd_upload(args: cli::UploadArgs, cfg: config::Config, db: &db::Database) -> Result<()> {
    let server = cfg
        .servers
        .get(&args.target)
        .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", args.target))?;
    let artifact = args.artifact.unwrap_or_else(|| {
        std::path::PathBuf::from(&cfg.project.build_dir)
    });
    pipeline::upload::upload_artifacts(server, &artifact, &cfg.advanced).await
}

async fn cmd_restart(args: cli::RestartArgs, cfg: config::Config) -> Result<()> {
    let server = cfg
        .servers
        .get(&args.target)
        .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", args.target))?;
    pipeline::restart::restart_service(server).await
}

async fn cmd_health(args: cli::HealthArgs, cfg: config::Config) -> Result<()> {
    let server = cfg
        .servers
        .get(&args.target)
        .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", args.target))?;
    let health_cfg = server.health.as_ref().ok_or_else(|| {
        anyhow::anyhow!("No health check configured for server '{}'", args.target)
    })?;
    pipeline::health::check_health(health_cfg, args.timeout).await
}

async fn cmd_rollback(
    args: cli::RollbackArgs,
    cfg: config::Config,
    db: &db::Database,
) -> Result<()> {
    let server = cfg
        .servers
        .get(&args.target)
        .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", args.target))?;

    if args.list {
        let versions = db.list_versions(&args.target)?;
        if versions.is_empty() {
            println!("No versions recorded for server '{}'", args.target);
        } else {
            println!("Available versions for '{}':", args.target);
            for v in &versions {
                let marker = if v.is_current { " (current)" } else { "" };
                println!("  {} - {}{}", v.version_tag, v.created_at, marker);
            }
        }
        return Ok(());
    }

    rollback::perform_rollback(server, &args.target, args.version.as_deref(), db).await
}

async fn cmd_logs(args: cli::LogsArgs, db: &db::Database) -> Result<()> {
    let logs = db.query_logs(args.count, args.target.as_deref(), args.status.as_deref())?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&logs)?);
    } else {
        if logs.is_empty() {
            println!("No deployment logs found.");
        } else {
            for log in &logs {
                let status_icon = match log.status.as_str() {
                    "success" => "[OK]",
                    "failed" => "[FAIL]",
                    "rolled_back" => "[ROLLBACK]",
                    _ => "[...]",
                };
                println!(
                    "{} {} -> {} | {} | {}",
                    status_icon, log.project_name, log.target_server, log.version_tag, log.started_at
                );
            }
        }
    }
    Ok(())
}

async fn cmd_keys(args: cli::KeysArgs) -> Result<()> {
    match args.action {
        cli::KeysAction::Add { name, file } => keys::add_key(&name, file.as_deref()).await,
        cli::KeysAction::Remove { name } => keys::remove_key(&name).await,
        cli::KeysAction::List => keys::list_keys().await,
        cli::KeysAction::Rekey => keys::rekey().await,
    }
}

async fn cmd_check(args: cli::CheckArgs, cfg: config::Config) -> Result<()> {
    println!("Checking configuration...");
    config::validate(&cfg)?;
    println!("  Config: OK");

    let project_type = project::detect_project_type(std::path::Path::new("."));
    println!("  Project type: {}", project_type.as_str());

    pipeline::env_check::check_environment(&project_type)?;
    println!("  Environment: OK");

    if args.remote {
        for (name, server) in &cfg.servers {
            print!("  SSH to {}: ", name);
            match remote::session::test_connection(server).await {
                Ok(()) => println!("OK"),
                Err(e) => println!("FAILED ({})", e),
            }
        }
    }

    println!("All checks passed.");
    Ok(())
}

async fn cmd_info(cfg: config::Config) -> Result<()> {
    let project_type = project::detect_project_type(std::path::Path::new("."));
    println!("Project: {}", cfg.project.name);
    println!("Type: {}", project_type.as_str());
    println!("Build dir: {}", cfg.project.build_dir);
    println!("Servers:");
    for (name, server) in &cfg.servers {
        println!("  {} -> {}@{}:{}", name, server.user, server.host, server.port);
    }
    if !cfg.server_groups.is_empty() {
        println!("Server groups:");
        for (name, members) in &cfg.server_groups {
            println!("  {} -> [{}]", name, members.join(", "));
        }
    }
    if let Some(bg) = &cfg.blue_green {
        if bg.enabled {
            println!("Blue-green: enabled (blue={}, green={})", bg.blue_server, bg.green_server);
        }
    }
    if cfg.approval.enabled {
        println!("Approval: required ({} approvers)", cfg.approval.required_approvers);
    }
    Ok(())
}

async fn cmd_approve(args: cli::ApproveArgs, db: &db::Database) -> Result<()> {
    let cfg_path = std::path::Path::new("deploy.toml");
    let allowed = if cfg_path.exists() {
        let cfg = config::Config::load(cfg_path)?;
        cfg.approval.allowed_approvers
    } else {
        Vec::new()
    };

    let record = approval::approve(db, &args.deploy_id, &args.approver, &allowed, args.comment.as_deref())?;
    println!(
        "Approved by {}. Status: {} ({}/{} approvers)",
        args.approver,
        record.status.as_str(),
        record.approved_count,
        record.required_count,
    );
    if record.status == approval::ApprovalStatus::Approved {
        println!("Deployment approved! Resume with: deployer deploy --resume {} --target <target>", args.deploy_id);
    }
    Ok(())
}

async fn cmd_reject(args: cli::RejectArgs, db: &db::Database) -> Result<()> {
    let cfg_path = std::path::Path::new("deploy.toml");
    let allowed = if cfg_path.exists() {
        let cfg = config::Config::load(cfg_path)?;
        cfg.approval.allowed_approvers
    } else {
        Vec::new()
    };

    let record = approval::reject(db, &args.deploy_id, &args.approver, &allowed, args.reason.as_deref())?;
    println!("Rejected by {}. Status: {}", args.approver, record.status.as_str());
    Ok(())
}

async fn cmd_blue_green_status(cfg: config::Config, db: &db::Database) -> Result<()> {
    let state = blue_green::get_status(db, &cfg.project.name)?;
    println!("Blue-green status for '{}':", state.project_name);
    println!("  Active environment: {}", state.active_env.as_str());
    if let Some(ts) = &state.last_switch_at {
        println!("  Last switch: {}", ts);
    }
    if let Some(id) = &state.last_deploy_id {
        println!("  Last deploy ID: {}", id);
    }
    if let Some(bg) = &cfg.blue_green {
        println!("  Blue server: {}", bg.blue_server);
        println!("  Green server: {}", bg.green_server);
    }
    Ok(())
}

async fn approval_expiry_poller(db: Arc<db::Database>) {
    let interval = tokio::time::Duration::from_secs(300); // 5 minutes
    loop {
        tokio::time::sleep(interval).await;
        match approval::expire_stale_approvals_with_ids(&db) {
            Ok(expired) => {
                for (deploy_id, project_name) in &expired {
                    tracing::warn!(
                        "Approval for deploy {} ({}) auto-cancelled due to timeout",
                        deploy_id, project_name
                    );
                    // Attempt to send notification about the timeout
                    let cfg_path = std::path::Path::new("deploy.toml");
                    if let Ok(cfg) = config::Config::load(cfg_path) {
                        if cfg.notifications.on_failure {
                            let _ = notify::send_notification(
                                &cfg.notifications,
                                project_name,
                                "approval",
                                "timed_out",
                                deploy_id,
                                Some("approval timed out after configured hours with no response"),
                            ).await;
                        }
                    }
                }
            }
            Err(e) => {
                tracing::debug!("Approval expiry poll error: {}", e);
            }
        }
    }
}
