pub mod golang;
pub mod node;
pub mod python;

use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectType {
    Node,
    Python,
    Go,
    Unknown,
}

impl ProjectType {
    pub fn as_str(&self) -> &str {
        match self {
            ProjectType::Node => "node",
            ProjectType::Python => "python",
            ProjectType::Go => "go",
            ProjectType::Unknown => "unknown",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "node" | "nodejs" | "javascript" | "typescript" => ProjectType::Node,
            "python" | "py" => ProjectType::Python,
            "go" | "golang" => ProjectType::Go,
            _ => ProjectType::Unknown,
        }
    }
}

pub fn detect_project_type(dir: &Path) -> ProjectType {
    if dir.join("package.json").exists() {
        return ProjectType::Node;
    }
    if dir.join("go.mod").exists() {
        return ProjectType::Go;
    }
    if dir.join("pyproject.toml").exists()
        || dir.join("setup.py").exists()
        || dir.join("requirements.txt").exists()
    {
        return ProjectType::Python;
    }
    ProjectType::Unknown
}

pub fn get_default_build_command(project_type: &ProjectType) -> &str {
    match project_type {
        ProjectType::Node => "npm run build",
        ProjectType::Python => "python -m build",
        ProjectType::Go => "go build -o bin/app ./...",
        ProjectType::Unknown => "echo 'No build command configured'",
    }
}

pub fn get_default_deps_command(project_type: &ProjectType) -> &str {
    match project_type {
        ProjectType::Node => "npm ci",
        ProjectType::Python => "pip install -r requirements.txt",
        ProjectType::Go => "go mod download",
        ProjectType::Unknown => "echo 'No deps command configured'",
    }
}
