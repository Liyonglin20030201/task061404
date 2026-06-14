use anyhow::Result;
use std::process::Command;

use crate::errors::DeployError;
use crate::project::ProjectType;

pub fn check_environment(project_type: &ProjectType) -> Result<()> {
    check_tool("ssh", None)?;

    match project_type {
        ProjectType::Node => {
            check_tool("node", Some("18.0.0"))?;
            check_tool("npm", None)?;
        }
        ProjectType::Python => {
            check_tool("python", Some("3.9.0"))?;
            check_tool("pip", None)?;
        }
        ProjectType::Go => {
            check_tool("go", Some("1.21.0"))?;
        }
        ProjectType::Unknown => {}
    }

    Ok(())
}

fn check_tool(name: &str, min_version: Option<&str>) -> Result<()> {
    let which_result = which::which(name);
    if which_result.is_err() {
        return Err(DeployError::ToolMissing {
            tool: name.to_string(),
        }
        .into());
    }

    if let Some(required) = min_version {
        let version = get_tool_version(name);
        if let Some(found) = version {
            if !version_satisfies(&found, required) {
                return Err(DeployError::ToolVersionMismatch {
                    tool: name.to_string(),
                    required: required.to_string(),
                    found,
                }
                .into());
            }
        }
    }

    tracing::debug!("Tool '{}' found", name);
    Ok(())
}

fn get_tool_version(name: &str) -> Option<String> {
    let version_arg = match name {
        "go" => "version",
        _ => "--version",
    };

    let output = Command::new(name).arg(version_arg).output().ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let text = if stdout.is_empty() { &stderr } else { &stdout };

    extract_version(text)
}

fn extract_version(text: &str) -> Option<String> {
    let re_like: Vec<char> = text.chars().collect();
    let mut start = None;
    let mut end = 0;

    for (i, ch) in re_like.iter().enumerate() {
        if ch.is_ascii_digit() && start.is_none() {
            start = Some(i);
        }
        if start.is_some() && (ch.is_ascii_digit() || *ch == '.') {
            end = i + 1;
        } else if start.is_some() {
            break;
        }
    }

    start.map(|s| re_like[s..end].iter().collect())
}

fn version_satisfies(found: &str, required: &str) -> bool {
    let parse = |v: &str| -> Vec<u32> {
        v.split('.')
            .filter_map(|s| s.parse().ok())
            .collect()
    };

    let f = parse(found);
    let r = parse(required);

    for i in 0..r.len().max(f.len()) {
        let fv = f.get(i).copied().unwrap_or(0);
        let rv = r.get(i).copied().unwrap_or(0);
        if fv > rv {
            return true;
        }
        if fv < rv {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version_satisfies() {
        assert!(version_satisfies("18.17.0", "18.0.0"));
        assert!(version_satisfies("20.0.0", "18.0.0"));
        assert!(!version_satisfies("16.0.0", "18.0.0"));
        assert!(version_satisfies("3.11.0", "3.9.0"));
        assert!(version_satisfies("1.21.0", "1.21.0"));
    }

    #[test]
    fn test_extract_version() {
        assert_eq!(extract_version("node v18.17.0"), Some("18.17.0".to_string()));
        assert_eq!(extract_version("Python 3.11.4"), Some("3.11.4".to_string()));
        assert_eq!(extract_version("go version go1.21.0 linux/amd64"), Some("1.21.0".to_string()));
    }
}
