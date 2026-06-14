pub mod build;
pub mod context;
pub mod deps;
pub mod env_check;
pub mod health;
pub mod parallel;
pub mod restart;
pub mod scan;
pub mod upload;

use anyhow::Result;
use chrono::Utc;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use uuid::Uuid;

use crate::cli::DeployArgs;
use crate::db::logs::DeploymentLog;
use crate::db::versions::VersionRecord;
use crate::notify;
use crate::project;
use context::PipelineContext;

pub async fn run_deploy(ctx: PipelineContext<'_>, args: &DeployArgs) -> Result<()> {
    let mp = MultiProgress::new();
    let style = ProgressStyle::default_spinner()
        .template("{spinner:.green} [{elapsed_precise}] {msg}")
        .unwrap();

    let deploy_id = Uuid::new_v4().to_string();
    let started_at = Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let version_tag = args.tag.clone().unwrap_or_else(|| {
        Utc::now().format("%Y%m%d-%H%M%S").to_string()
    });

    let log = DeploymentLog {
        deploy_id: deploy_id.clone(),
        target_server: args.target.clone(),
        project_name: ctx.config.project.name.clone(),
        project_type: ctx.config.project.project_type.clone(),
        version_tag: version_tag.clone(),
        artifact_hash: String::new(),
        status: "in_progress".to_string(),
        started_at: started_at.clone(),
        finished_at: None,
        duration_ms: None,
        error_message: None,
    };
    ctx.db.record_deployment(&log)?;

    let start_time = std::time::Instant::now();

    let result = execute_pipeline(&ctx, args, &mp, &style, &deploy_id, &version_tag).await;

    let duration_ms = start_time.elapsed().as_millis() as i64;

    match &result {
        Ok(()) => {
            ctx.db.update_deployment_status(&deploy_id, "success", None, Some(duration_ms))?;
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(style.clone());
            pb.finish_with_message("Deploy completed successfully!");

            if ctx.config.notifications.on_success {
                let _ = notify::send_notification(
                    &ctx.config.notifications,
                    &ctx.config.project.name,
                    &args.target,
                    "success",
                    &version_tag,
                    None,
                ).await;
            }
        }
        Err(e) => {
            let err_msg = e.to_string();
            ctx.db.update_deployment_status(&deploy_id, "failed", Some(&err_msg), Some(duration_ms))?;

            if ctx.config.notifications.on_failure {
                let _ = notify::send_notification(
                    &ctx.config.notifications,
                    &ctx.config.project.name,
                    &args.target,
                    "failed",
                    &version_tag,
                    Some(&err_msg),
                ).await;
            }
        }
    }

    result
}

async fn execute_pipeline(
    ctx: &PipelineContext<'_>,
    args: &DeployArgs,
    mp: &MultiProgress,
    style: &ProgressStyle,
    deploy_id: &str,
    version_tag: &str,
) -> Result<()> {
    // Stage 1: Project scan
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(style.clone());
    pb.set_message("Scanning project...");
    let project_type = scan::scan_project(&ctx.config)?;
    pb.finish_with_message(format!("Project scanned: {}", project_type.as_str()));

    // Stage 2: Environment check
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(style.clone());
    pb.set_message("Checking environment...");
    env_check::check_environment(&project_type)?;
    pb.finish_with_message("Environment OK");

    if args.dry_run {
        println!("Dry run complete. Would deploy to: {}", args.target);
        return Ok(());
    }

    // Stage 3: Dependencies
    if !ctx.config.project.deps.skip {
        let pb = mp.add(ProgressBar::new_spinner());
        pb.set_style(style.clone());
        pb.set_message("Installing dependencies...");
        deps::install_deps(&ctx.config, &project_type).await?;
        pb.finish_with_message("Dependencies installed");
    }

    // Stage 4: Build
    let artifact_hash = if !args.skip_build {
        let pb = mp.add(ProgressBar::new_spinner());
        pb.set_style(style.clone());
        pb.set_message("Building project...");
        let hash = match build::run_build(&ctx.config, &project_type, None).await {
            Ok(h) => h,
            Err(e) => {
                pb.finish_with_message("Build FAILED - aborting deployment");
                return Err(e);
            }
        };
        pb.finish_with_message("Build complete");
        hash
    } else {
        String::from("skipped")
    };

    // Stage 5: Backup current version
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(style.clone());
    pb.set_message("Backing up current version...");
    let backup_path = format!("{}/{}", ctx.server.backup_path, version_tag);
    if let Err(e) = backup_current(ctx, &backup_path).await {
        pb.finish_with_message(format!("Backup skipped: {}", e));
    } else {
        let record = VersionRecord {
            target_server: args.target.clone(),
            version_tag: version_tag.to_string(),
            artifact_hash: artifact_hash.clone(),
            remote_path: backup_path,
            deploy_id: deploy_id.to_string(),
            is_current: true,
            created_at: String::new(),
        };
        ctx.db.record_version(&record)?;
        ctx.db.prune_versions(&args.target, ctx.config.rollback.max_versions)?;
        pb.finish_with_message("Current version backed up");
    }

    // Stage 6: Upload (only reached if build succeeded)
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(style.clone());
    pb.set_message("Uploading artifacts...");
    let artifact_path = std::path::PathBuf::from(&ctx.config.project.build_dir);
    match upload::upload_artifacts(ctx.server, &artifact_path, &ctx.config.advanced).await {
        Ok(()) => pb.finish_with_message("Artifacts uploaded"),
        Err(e) => {
            pb.finish_with_message("Upload FAILED - aborting deployment");
            return Err(e);
        }
    }

    // Stage 7: Restart (only reached if upload succeeded)
    let pb = mp.add(ProgressBar::new_spinner());
    pb.set_style(style.clone());
    pb.set_message("Restarting service...");
    match restart::restart_service(ctx.server).await {
        Ok(()) => pb.finish_with_message("Service restarted"),
        Err(e) => {
            pb.finish_with_message("Restart FAILED - aborting deployment");
            return Err(e);
        }
    }

    // Stage 8: Health check
    if !args.skip_health {
        if let Some(health_cfg) = &ctx.server.health {
            let pb = mp.add(ProgressBar::new_spinner());
            pb.set_style(style.clone());
            pb.set_message("Running health check...");
            health::check_health(health_cfg, health_cfg.timeout_secs).await?;
            pb.finish_with_message("Health check passed");
        }
    }

    Ok(())
}

async fn backup_current(ctx: &PipelineContext<'_>, backup_path: &str) -> Result<()> {
    let cmd = format!(
        "mkdir -p {} && cp -r {}/* {} 2>/dev/null || true",
        backup_path, ctx.server.deploy_path, backup_path
    );
    crate::remote::exec::remote_exec(ctx.server, &cmd).await?;
    Ok(())
}
