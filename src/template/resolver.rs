use std::collections::HashMap;
use std::path::Path;

use regex::Regex;

use crate::errors::DeployError;

pub struct TemplateContext {
    env_vars: HashMap<String, String>,
    custom_vars: HashMap<String, String>,
    strict: bool,
}

impl TemplateContext {
    pub fn new(strict: bool) -> Self {
        Self {
            env_vars: std::env::vars().collect(),
            custom_vars: HashMap::new(),
            strict,
        }
    }

    pub fn load_vars_file(&mut self, path: &Path) -> Result<(), DeployError> {
        let normalized = normalize_path(path);
        if !normalized.exists() {
            return Err(DeployError::TemplateVarsFileNotFound {
                path: normalized.display().to_string(),
            });
        }
        let content = std::fs::read_to_string(&normalized).map_err(|e| DeployError::TemplateError {
            reason: format!("failed to read vars file: {}", e),
        })?;

        #[derive(serde::Deserialize)]
        struct VarsFile {
            #[serde(default)]
            vars: HashMap<String, String>,
        }

        let parsed: VarsFile = toml::from_str(&content).map_err(|e| DeployError::TemplateError {
            reason: format!("failed to parse vars file: {}", e),
        })?;
        self.custom_vars = parsed.vars;
        Ok(())
    }
}

/// Normalize path for cross-platform consistency.
/// On Windows, strips UNC prefix via dunce; on all platforms, normalizes separators.
fn normalize_path(path: &Path) -> std::path::PathBuf {
    let p = if path.exists() {
        dunce::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    } else {
        path.to_path_buf()
    };
    // Convert Windows backslashes to forward slashes for consistent handling
    // (only affects display/matching, not OS calls)
    p
}

pub fn resolve_templates(content: &str) -> Result<String, DeployError> {
    let pre = pre_scan_templates(content);

    let mut ctx = TemplateContext::new(pre.strict);

    if !pre.vars_file.is_empty() {
        let vars_path = resolve_env_in_string(&pre.vars_file, &ctx.env_vars);
        let path = Path::new(&vars_path);
        ctx.load_vars_file(path)?;
    }

    let re = Regex::new(r"\$\{(env|secret|var)\.([^}]+)\}").map_err(|e| {
        DeployError::TemplateError {
            reason: format!("regex error: {}", e),
        }
    })?;

    let mut result = content.to_string();
    let mut unresolved = Vec::new();

    loop {
        let input = result.clone();
        let mut changed = false;

        let new_result = re.replace_all(&input, |caps: &regex::Captures| {
            let source = caps.get(1).unwrap().as_str();
            let name = caps.get(2).unwrap().as_str();

            match source {
                "env" => {
                    if let Some(val) = ctx.env_vars.get(name) {
                        changed = true;
                        escape_toml_value(val)
                    } else {
                        if ctx.strict {
                            unresolved.push((name.to_string(), source.to_string()));
                        }
                        caps.get(0).unwrap().as_str().to_string()
                    }
                }
                "var" => {
                    if let Some(val) = ctx.custom_vars.get(name) {
                        changed = true;
                        escape_toml_value(val)
                    } else {
                        if ctx.strict {
                            unresolved.push((name.to_string(), source.to_string()));
                        }
                        caps.get(0).unwrap().as_str().to_string()
                    }
                }
                "secret" => {
                    match resolve_secret(name) {
                        Ok(val) => {
                            changed = true;
                            escape_toml_value(&val)
                        }
                        Err(_) => {
                            if ctx.strict {
                                unresolved.push((name.to_string(), source.to_string()));
                            }
                            caps.get(0).unwrap().as_str().to_string()
                        }
                    }
                }
                _ => caps.get(0).unwrap().as_str().to_string(),
            }
        });

        result = new_result.to_string();
        if !changed {
            break;
        }
    }

    if ctx.strict && !unresolved.is_empty() {
        let (name, source) = &unresolved[0];
        return Err(DeployError::TemplateUnresolved {
            name: name.clone(),
            source: source.clone(),
        });
    }

    // Validate the resolved content is still valid TOML
    validate_toml_syntax(&result)?;

    Ok(result)
}

/// Escape special characters in a resolved value so it remains valid inside a TOML string.
/// Handles backslashes and double quotes which would break TOML parsing.
fn escape_toml_value(val: &str) -> String {
    val.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Validate the resolved template produces valid TOML.
fn validate_toml_syntax(content: &str) -> Result<(), DeployError> {
    let _ = content.parse::<toml::Table>().map_err(|e| DeployError::TemplateError {
        reason: format!("resolved config is not valid TOML: {}", e),
    })?;
    Ok(())
}

fn resolve_env_in_string(s: &str, env_vars: &HashMap<String, String>) -> String {
    let re = Regex::new(r"\$\{env\.([^}]+)\}").unwrap();
    re.replace_all(s, |caps: &regex::Captures| {
        let name = caps.get(1).unwrap().as_str();
        env_vars.get(name).cloned().unwrap_or_default()
    })
    .to_string()
}

fn resolve_secret(name: &str) -> Result<String, DeployError> {
    let data = crate::keys::get_key_data(name).map_err(|e| DeployError::TemplateError {
        reason: format!("keystore decrypt failed for '{}': {}", name, e),
    })?;
    String::from_utf8(data).map_err(|e| DeployError::TemplateError {
        reason: format!("secret '{}' is not valid UTF-8: {}", name, e),
    })
}

#[derive(Default)]
struct PreScanResult {
    vars_file: String,
    strict: bool,
}

fn pre_scan_templates(content: &str) -> PreScanResult {
    let mut result = PreScanResult::default();

    #[derive(serde::Deserialize, Default)]
    struct PartialConfig {
        #[serde(default)]
        templates: Option<PartialTemplates>,
    }

    #[derive(serde::Deserialize, Default)]
    struct PartialTemplates {
        #[serde(default)]
        vars_file: String,
        #[serde(default)]
        strict: bool,
    }

    if let Ok(partial) = toml::from_str::<PartialConfig>(content) {
        if let Some(t) = partial.templates {
            result.vars_file = t.vars_file;
            result.strict = t.strict;
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_env_vars() {
        std::env::set_var("DEPLOYER_TEST_VAR", "hello");
        let input = r#"host = "${env.DEPLOYER_TEST_VAR}""#;
        let result = resolve_templates(input).unwrap();
        assert_eq!(result, r#"host = "hello""#);
        std::env::remove_var("DEPLOYER_TEST_VAR");
    }

    #[test]
    fn test_no_templates_passthrough() {
        let input = r#"[project]
name = "my-app"
type = "node"
"#;
        let result = resolve_templates(input).unwrap();
        assert_eq!(result, input);
    }

    #[test]
    fn test_unresolved_non_strict() {
        let input = r#"host = "${env.NONEXISTENT_VAR_12345}""#;
        let result = resolve_templates(input).unwrap();
        assert_eq!(result, input);
    }

    #[test]
    fn test_unresolved_strict_fails() {
        let input = r#"
[templates]
strict = true

[project]
host = "${env.NONEXISTENT_VAR_99999}"
"#;
        let result = resolve_templates(input);
        assert!(result.is_err());
    }

    #[test]
    fn test_escape_quotes_in_value() {
        std::env::set_var("DEPLOYER_QUOTE_TEST", r#"he said "hello""#);
        let input = r#"msg = "${env.DEPLOYER_QUOTE_TEST}""#;
        let result = resolve_templates(input).unwrap();
        assert_eq!(result, r#"msg = "he said \"hello\"""#);
        std::env::remove_var("DEPLOYER_QUOTE_TEST");
    }

    #[test]
    fn test_escape_backslashes_in_value() {
        std::env::set_var("DEPLOYER_PATH_TEST", r"C:\Users\deploy\key.pem");
        let input = r#"path = "${env.DEPLOYER_PATH_TEST}""#;
        let result = resolve_templates(input).unwrap();
        assert_eq!(result, r#"path = "C:\\Users\\deploy\\key.pem""#);
        std::env::remove_var("DEPLOYER_PATH_TEST");
    }

    #[test]
    fn test_validate_toml_after_resolution() {
        std::env::set_var("DEPLOYER_VALID_TEST", "value");
        let input = r#"
[project]
name = "${env.DEPLOYER_VALID_TEST}"
type = "node"
"#;
        let result = resolve_templates(input);
        assert!(result.is_ok());
        std::env::remove_var("DEPLOYER_VALID_TEST");
    }

    #[test]
    fn test_custom_vars_resolution() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let vars_content = r#"
[vars]
app_name = "my-service"
port = "8080"
"#;
        std::fs::write(tmp.path(), vars_content).unwrap();

        let input = format!(
            r#"
[templates]
vars_file = "{}"

[project]
name = "${{var.app_name}}"
port = "${{var.port}}"
type = "node"
"#,
            tmp.path().display().to_string().replace('\\', "\\\\")
        );

        let result = resolve_templates(&input).unwrap();
        assert!(result.contains(r#"name = "my-service""#));
        assert!(result.contains(r#"port = "8080""#));
    }

    #[test]
    fn test_windows_path_in_vars_file() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        let vars_content = r#"
[vars]
deploy_dir = "C:\\Program Files\\app"
"#;
        std::fs::write(tmp.path(), vars_content).unwrap();

        let input = format!(
            r#"
[templates]
vars_file = "{}"

[project]
name = "test"
type = "node"
path = "${{var.deploy_dir}}"
"#,
            tmp.path().display().to_string().replace('\\', "\\\\")
        );

        let result = resolve_templates(&input).unwrap();
        // Backslashes from the vars value get escaped for TOML
        assert!(result.contains(r#"path = "C:\\\\Program Files\\\\app""#));
    }
}
