use anyhow::Result;
use std::path::Path;

use crate::config::Config;
use crate::errors::DeployError;
use crate::project::{self, ProjectType};

pub fn scan_project(config: &Config) -> Result<ProjectType> {
    let dir = Path::new(".");

    let project_type = if !config.project.project_type.is_empty() {
        ProjectType::from_str(&config.project.project_type)
    } else {
        project::detect_project_type(dir)
    };

    if project_type == ProjectType::Unknown {
        return Err(DeployError::ProjectTypeUnknown.into());
    }

    if !config.project.entry.is_empty() {
        let entry_path = dir.join(&config.project.entry);
        if !entry_path.exists() {
            return Err(DeployError::EntryPointMissing {
                path: config.project.entry.clone(),
            }
            .into());
        }
    }

    let issues = match &project_type {
        ProjectType::Node => crate::project::node::NodeProject::validate(dir),
        ProjectType::Python => crate::project::python::PythonProject::validate(dir),
        ProjectType::Go => crate::project::golang::GoProject::validate(dir),
        ProjectType::Unknown => vec![],
    };

    for issue in &issues {
        tracing::warn!("Project issue: {}", issue);
    }

    Ok(project_type)
}
