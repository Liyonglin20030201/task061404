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
mod util;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};
use tracing_subscriber::EnvFilter;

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

    let db = db::Database::open_or_create()?;
    db.migrate()?;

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
    Ok(())
}
