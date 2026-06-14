use std::path::Path;

pub struct NodeProject;

impl NodeProject {
    pub fn validate(dir: &Path) -> Vec<String> {
        let mut issues = Vec::new();

        if !dir.join("package.json").exists() {
            issues.push("package.json not found".to_string());
        }

        if !dir.join("node_modules").exists() {
            issues.push("node_modules not found - run `npm install` first".to_string());
        }

        issues
    }

    pub fn detect_package_manager(dir: &Path) -> &'static str {
        if dir.join("pnpm-lock.yaml").exists() {
            "pnpm"
        } else if dir.join("yarn.lock").exists() {
            "yarn"
        } else if dir.join("bun.lockb").exists() {
            "bun"
        } else {
            "npm"
        }
    }

    pub fn get_deps_command(dir: &Path) -> String {
        let pm = Self::detect_package_manager(dir);
        match pm {
            "pnpm" => "pnpm install --frozen-lockfile".to_string(),
            "yarn" => "yarn install --frozen-lockfile".to_string(),
            "bun" => "bun install --frozen-lockfile".to_string(),
            _ => "npm ci".to_string(),
        }
    }

    pub fn get_build_command(dir: &Path) -> String {
        let pm = Self::detect_package_manager(dir);
        format!("{} run build", pm)
    }
}
