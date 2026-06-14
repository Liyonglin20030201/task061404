use std::path::Path;

pub struct PythonProject;

impl PythonProject {
    pub fn validate(dir: &Path) -> Vec<String> {
        let mut issues = Vec::new();

        let has_pyproject = dir.join("pyproject.toml").exists();
        let has_setup = dir.join("setup.py").exists();
        let has_requirements = dir.join("requirements.txt").exists();

        if !has_pyproject && !has_setup && !has_requirements {
            issues.push("No Python project file found (pyproject.toml, setup.py, or requirements.txt)".to_string());
        }

        issues
    }

    pub fn detect_tool(dir: &Path) -> &'static str {
        if dir.join("poetry.lock").exists() {
            "poetry"
        } else if dir.join("Pipfile.lock").exists() {
            "pipenv"
        } else if dir.join("pyproject.toml").exists() {
            "pip"
        } else {
            "pip"
        }
    }

    pub fn get_deps_command(dir: &Path) -> String {
        let tool = Self::detect_tool(dir);
        match tool {
            "poetry" => "poetry install --no-dev".to_string(),
            "pipenv" => "pipenv install --deploy".to_string(),
            _ => {
                if dir.join("requirements.txt").exists() {
                    "pip install -r requirements.txt".to_string()
                } else {
                    "pip install .".to_string()
                }
            }
        }
    }

    pub fn get_build_command(dir: &Path) -> String {
        let tool = Self::detect_tool(dir);
        match tool {
            "poetry" => "poetry build".to_string(),
            _ => "python -m build".to_string(),
        }
    }
}
