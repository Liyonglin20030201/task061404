use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::errors::DeployError;
use crate::project::ProjectType;

#[derive(Debug, Deserialize, Serialize)]
pub struct Config {
    pub project: ProjectConfig,
    #[serde(default)]
    pub servers: HashMap<String, ServerConfig>,
    #[serde(default)]
    pub rollback: RollbackConfig,
    #[serde(default)]
    pub notifications: NotificationsConfig,
    #[serde(default)]
    pub advanced: AdvancedConfig,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ProjectConfig {
    pub name: String,
    #[serde(rename = "type")]
    pub project_type: String,
    #[serde(default)]
    pub entry: String,
    #[serde(default = "default_build_dir")]
    pub build_dir: String,
    #[serde(default)]
    pub artifact_pattern: String,
    #[serde(default)]
    pub build: BuildConfig,
    #[serde(default)]
    pub deps: DepsConfig,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct BuildConfig {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub platform: String,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct DepsConfig {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub skip: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_user")]
    pub user: String,
    #[serde(default)]
    pub key: String,
    pub deploy_path: String,
    #[serde(default)]
    pub backup_path: String,
    #[serde(default)]
    pub service: ServiceConfig,
    pub health: Option<HealthConfig>,
}

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct ServiceConfig {
    #[serde(rename = "type", default = "default_service_type")]
    pub service_type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pre_restart: String,
    #[serde(default)]
    pub post_restart: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct HealthConfig {
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default = "default_expected_status")]
    pub expected_status: u16,
    #[serde(default = "default_timeout_secs")]
    pub timeout_secs: u64,
    #[serde(default = "default_retries")]
    pub retries: u32,
    #[serde(default = "default_interval_secs")]
    pub interval_secs: u64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RollbackConfig {
    #[serde(default = "default_max_versions")]
    pub max_versions: usize,
    #[serde(default = "default_strategy")]
    pub strategy: String,
}

impl Default for RollbackConfig {
    fn default() -> Self {
        Self {
            max_versions: 10,
            strategy: "full".to_string(),
        }
    }
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub struct NotificationsConfig {
    #[serde(default)]
    pub on_success: bool,
    #[serde(default)]
    pub on_failure: bool,
    pub slack: Option<SlackConfig>,
    pub dingtalk: Option<DingTalkConfig>,
    pub feishu: Option<FeishuConfig>,
    pub email: Option<EmailConfig>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SlackConfig {
    pub webhook_url: String,
    #[serde(default)]
    pub channel: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct DingTalkConfig {
    pub webhook_url: String,
    #[serde(default)]
    pub secret: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct FeishuConfig {
    pub webhook_url: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct EmailConfig {
    pub smtp_host: String,
    #[serde(default = "default_smtp_port")]
    pub smtp_port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password_key: String,
    pub from: String,
    pub to: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct AdvancedConfig {
    #[serde(default = "default_retry_max")]
    pub retry_max_attempts: u32,
    #[serde(default = "default_retry_base_delay")]
    pub retry_base_delay_ms: u64,
    #[serde(default = "default_retry_max_delay")]
    pub retry_max_delay_ms: u64,
    #[serde(default = "default_chunk_size")]
    pub upload_chunk_size: String,
    #[serde(default)]
    pub port_check: bool,
    #[serde(default)]
    pub port_kill_existing: bool,
    #[serde(default = "default_conn_timeout")]
    pub connection_timeout_secs: u64,
}

impl Default for AdvancedConfig {
    fn default() -> Self {
        Self {
            retry_max_attempts: 3,
            retry_base_delay_ms: 1000,
            retry_max_delay_ms: 30000,
            upload_chunk_size: "4MB".to_string(),
            port_check: true,
            port_kill_existing: false,
            connection_timeout_secs: 10,
        }
    }
}

fn default_build_dir() -> String { "dist".to_string() }
fn default_port() -> u16 { 22 }
fn default_user() -> String { "root".to_string() }
fn default_service_type() -> String { "systemd".to_string() }
fn default_method() -> String { "GET".to_string() }
fn default_expected_status() -> u16 { 200 }
fn default_timeout_secs() -> u64 { 30 }
fn default_retries() -> u32 { 5 }
fn default_interval_secs() -> u64 { 3 }
fn default_max_versions() -> usize { 10 }
fn default_strategy() -> String { "full".to_string() }
fn default_smtp_port() -> u16 { 587 }
fn default_retry_max() -> u32 { 3 }
fn default_retry_base_delay() -> u64 { 1000 }
fn default_retry_max_delay() -> u64 { 30000 }
fn default_chunk_size() -> String { "4MB".to_string() }
fn default_conn_timeout() -> u64 { 10 }

impl Config {
    pub fn load(path: &Path) -> Result<Self, DeployError> {
        if !path.exists() {
            return Err(DeployError::ConfigNotFound {
                path: path.display().to_string(),
            });
        }
        let content = std::fs::read_to_string(path).map_err(|e| DeployError::ConfigInvalid {
            field: "file".to_string(),
            reason: e.to_string(),
        })?;
        let config: Config = toml::from_str(&content).map_err(|e| DeployError::ConfigInvalid {
            field: "toml".to_string(),
            reason: e.to_string(),
        })?;
        Ok(config)
    }
}

pub fn validate(cfg: &Config) -> Result<(), DeployError> {
    if cfg.project.name.is_empty() {
        return Err(DeployError::ConfigInvalid {
            field: "project.name".to_string(),
            reason: "must not be empty".to_string(),
        });
    }
    let valid_types = ["node", "python", "go"];
    if !valid_types.contains(&cfg.project.project_type.as_str()) {
        return Err(DeployError::ConfigInvalid {
            field: "project.type".to_string(),
            reason: format!("must be one of: {}", valid_types.join(", ")),
        });
    }
    for (name, server) in &cfg.servers {
        if server.host.is_empty() {
            return Err(DeployError::ConfigInvalid {
                field: format!("servers.{}.host", name),
                reason: "must not be empty".to_string(),
            });
        }
        if server.deploy_path.is_empty() {
            return Err(DeployError::ConfigInvalid {
                field: format!("servers.{}.deploy_path", name),
                reason: "must not be empty".to_string(),
            });
        }
    }
    Ok(())
}

pub fn generate_template(project_type: &ProjectType) -> String {
    let (type_str, entry, build_cmd, deps_cmd, build_dir) = match project_type {
        ProjectType::Node => (
            "node",
            "src/index.ts",
            "npm run build",
            "npm ci",
            "dist",
        ),
        ProjectType::Python => (
            "python",
            "main.py",
            "python -m build",
            "pip install -r requirements.txt",
            "dist",
        ),
        ProjectType::Go => (
            "go",
            "main.go",
            "go build -o bin/app ./cmd/...",
            "go mod download",
            "bin",
        ),
        ProjectType::Unknown => (
            "node",
            "src/index.ts",
            "npm run build",
            "npm ci",
            "dist",
        ),
    };

    format!(
        r#"[project]
name = "my-app"
type = "{type_str}"
entry = "{entry}"
build_dir = "{build_dir}"
artifact_pattern = "{build_dir}/**"

[project.build]
command = "{build_cmd}"

[project.deps]
command = "{deps_cmd}"
skip = false

[servers.production]
host = "your-server-ip"
port = 22
user = "deploy"
key = "prod_key"
deploy_path = "/opt/apps/my-app"
backup_path = "/opt/apps/my-app/backups"

[servers.production.service]
type = "systemd"
name = "my-app"
pre_restart = ""
post_restart = ""

[servers.production.health]
url = "http://localhost:3000/health"
expected_status = 200
timeout_secs = 30
retries = 5
interval_secs = 3

[rollback]
max_versions = 10
strategy = "full"

[notifications]
on_success = true
on_failure = true

# [notifications.slack]
# webhook_url = "https://hooks.slack.com/services/..."
# channel = "#deploys"

# [notifications.dingtalk]
# webhook_url = "https://oapi.dingtalk.com/robot/send?access_token=..."
# secret = "SEC..."

# [notifications.feishu]
# webhook_url = "https://open.feishu.cn/open-apis/bot/v2/hook/..."

# [notifications.email]
# smtp_host = "smtp.example.com"
# smtp_port = 587
# from = "alerts@example.com"
# to = ["dev@example.com"]
# password_key = "smtp_password"

[advanced]
retry_max_attempts = 3
retry_base_delay_ms = 1000
retry_max_delay_ms = 30000
upload_chunk_size = "4MB"
port_check = true
port_kill_existing = false
connection_timeout_secs = 10
"#
    )
}
