use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::config::Config;
use crate::errors::DeployError;
use crate::project::ProjectType;
use crate::util::process;

pub async fn run_build(
    config: &Config,
    project_type: &ProjectType,
    platform: Option<&str>,
) -> Result<String> {
    let command = if !config.project.build.command.is_empty() {
        config.project.build.command.clone()
    } else {
        auto_detect_build_command(project_type, platform)
    };

    let mut env = config.project.build.env.clone();
    if let Some(p) = platform {
        if *project_type == ProjectType::Go {
            let parts: Vec<&str> = p.split('-').collect();
            if parts.len() == 2 {
                env.insert("GOOS".to_string(), parts[0].to_string());
                env.insert("GOARCH".to_string(), parts[1].to_string());
            }
        }
    }

    tracing::info!("Building: {}", command);

    // Remove old build artifacts BEFORE building so that a failed build
    // cannot leave stale output from a prior run for the pipeline to pick up.
    let build_dir = Path::new(&config.project.build_dir);
    if build_dir.exists() {
        std::fs::remove_dir_all(build_dir)?;
    }

    process::run_command_checked(&command, &env).await?;

    if !build_dir.exists() {
        return Err(DeployError::ArtifactsMissing {
            path: config.project.build_dir.clone(),
        }
        .into());
    }

    let has_files = std::fs::read_dir(build_dir)?
        .filter_map(|e| e.ok())
        .any(|e| e.path().is_file());
    if !has_files {
        return Err(DeployError::ArtifactsMissing {
            path: config.project.build_dir.clone(),
        }
        .into());
    }

    let hash = compute_dir_hash(build_dir)?;
    tracing::info!("Build artifacts hash: {}", hash);
    Ok(hash)
}

fn auto_detect_build_command(project_type: &ProjectType, platform: Option<&str>) -> String {
    let dir = Path::new(".");
    match project_type {
        ProjectType::Node => crate::project::node::NodeProject::get_build_command(dir),
        ProjectType::Python => crate::project::python::PythonProject::get_build_command(dir),
        ProjectType::Go => crate::project::golang::GoProject::get_build_command(platform),
        ProjectType::Unknown => "echo 'no build configured'".to_string(),
    }
}

fn compute_dir_hash(dir: &Path) -> Result<String> {
    let mut hasher = Sha256::new();

    if dir.is_file() {
        let content = std::fs::read(dir)?;
        hasher.update(&content);
    } else {
        let mut entries: Vec<_> = std::fs::read_dir(dir)?
            .filter_map(|e| e.ok())
            .collect();
        entries.sort_by_key(|e| e.path());

        for entry in entries {
            let path = entry.path();
            if path.is_file() {
                hasher.update(path.file_name().unwrap().to_string_lossy().as_bytes());
                let content = std::fs::read(&path)?;
                hasher.update(&content);
            }
        }
    }

    Ok(hex::encode(hasher.finalize()))
}
