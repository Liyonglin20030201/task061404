use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

use crate::errors::DeployError;
use crate::project::ProjectType;

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    pub project: ProjectConfig,
    #[serde(default)]
    pub servers: HashMap<String, ServerConfig>,
    #[serde(default)]
    pub server_groups: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub rollback: RollbackConfig,
    #[serde(default)]
    pub notifications: NotificationsConfig,
    #[serde(default)]
    pub advanced: AdvancedConfig,
    #[serde(default)]
    pub templates: TemplatesConfig,
    #[serde(default)]
    pub parallel: ParallelConfig,
    pub blue_green: Option<BlueGreenConfig>,
    #[serde(default)]
    pub approval: ApprovalConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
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

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct BuildConfig {
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub env: HashMap<String, String>,
    #[serde(default)]
    pub platform: String,
}

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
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

#[derive(Debug, Deserialize, Serialize, Clone)]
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

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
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

#[derive(Debug, Deserialize, Serialize, Clone)]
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

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct TemplatesConfig {
    #[serde(default)]
    pub vars_file: String,
    #[serde(default)]
    pub strict: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ParallelConfig {
    #[serde(default = "default_max_parallel")]
    pub max_parallel: usize,
    #[serde(default = "default_fail_strategy")]
    pub fail_strategy: String,
}

impl Default for ParallelConfig {
    fn default() -> Self {
        Self {
            max_parallel: 20,
            fail_strategy: "fail-fast".to_string(),
        }
    }
}

fn default_max_parallel() -> usize { 20 }
fn default_fail_strategy() -> String { "fail-fast".to_string() }

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct BlueGreenConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub blue_server: String,
    #[serde(default)]
    pub green_server: String,
    #[serde(default)]
    pub switch_script: String,
    #[serde(default = "default_switch_timeout")]
    pub switch_timeout_secs: u64,
    #[serde(default)]
    pub verify_after_switch: bool,
}

fn default_switch_timeout() -> u64 { 30 }

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ApprovalConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_required_approvers")]
    pub required_approvers: u32,
    #[serde(default = "default_timeout_hours")]
    pub timeout_hours: u64,
    #[serde(default)]
    pub allowed_approvers: Vec<String>,
    #[serde(default)]
    pub notify_on_pending: bool,
}

impl Default for ApprovalConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            required_approvers: 1,
            timeout_hours: 24,
            allowed_approvers: Vec::new(),
            notify_on_pending: false,
        }
    }
}

fn default_required_approvers() -> u32 { 1 }
fn default_timeout_hours() -> u64 { 24 }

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
        let resolved = crate::template::resolve_templates(&content)?;
        let config: Config = toml::from_str(&resolved).map_err(|e| DeployError::ConfigInvalid {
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

# [servers.staging]
# host = "staging-server-ip"
# port = 22
# user = "deploy"
# key = "staging_key"
# deploy_path = "/opt/apps/my-app"
# backup_path = "/opt/apps/my-app/backups"

# [server_groups]
# all = ["production", "staging"]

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

# [templates]
# vars_file = "deploy.vars.toml"
# strict = false

[parallel]
max_parallel = 20
fail_strategy = "fail-fast"

# [blue_green]
# enabled = false
# blue_server = "production"
# green_server = "staging"
# switch_script = "/opt/scripts/switch-traffic.sh"
# switch_timeout_secs = 30
# verify_after_switch = true

# [approval]
# enabled = false
# required_approvers = 2
# timeout_hours = 24
# allowed_approvers = ["alice", "bob"]
# notify_on_pending = true
"#
    )
}
