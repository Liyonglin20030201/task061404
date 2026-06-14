use anyhow::Result;
use std::collections::HashMap;

use crate::config::Config;
use crate::project::{self, ProjectType};
use crate::util::process;

pub async fn install_deps(config: &Config, project_type: &ProjectType) -> Result<()> {
    let command = if !config.project.deps.command.is_empty() {
        config.project.deps.command.clone()
    } else {
        auto_detect_deps_command(project_type)
    };

    tracing::info!("Installing dependencies: {}", command);
    process::run_command_checked(&command, &HashMap::new()).await?;
    tracing::info!("Dependencies installed successfully");
    Ok(())
}

fn auto_detect_deps_command(project_type: &ProjectType) -> String {
    let dir = std::path::Path::new(".");
    match project_type {
        ProjectType::Node => crate::project::node::NodeProject::get_deps_command(dir),
        ProjectType::Python => crate::project::python::PythonProject::get_deps_command(dir),
        ProjectType::Go => crate::project::golang::GoProject::get_deps_command(),
        ProjectType::Unknown => project::get_default_deps_command(project_type).to_string(),
    }
}
