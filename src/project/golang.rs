use std::path::Path;

pub struct GoProject;

impl GoProject {
    pub fn validate(dir: &Path) -> Vec<String> {
        let mut issues = Vec::new();

        if !dir.join("go.mod").exists() {
            issues.push("go.mod not found".to_string());
        }

        issues
    }

    pub fn get_deps_command() -> String {
        "go mod download".to_string()
    }

    pub fn get_build_command(platform: Option<&str>) -> String {
        let mut cmd = String::new();
        if let Some(p) = platform {
            let parts: Vec<&str> = p.split('-').collect();
            if parts.len() == 2 {
                cmd.push_str(&format!("GOOS={} GOARCH={} ", parts[0], parts[1]));
            }
        }
        cmd.push_str("go build -ldflags=\"-s -w\" -o bin/app ./...");
        cmd
    }
}
