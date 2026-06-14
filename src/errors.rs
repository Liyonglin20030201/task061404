use thiserror::Error;

#[derive(Error, Debug)]
pub enum DeployError {
    #[error("Config file not found at {path}: run `deployer init` to create one")]
    ConfigNotFound { path: String },

    #[error("Invalid config: {field} - {reason}")]
    ConfigInvalid { field: String, reason: String },

    #[error("Could not detect project type: no package.json, pyproject.toml/requirements.txt, or go.mod found")]
    ProjectTypeUnknown,

    #[error("Entry point not found: {path}")]
    EntryPointMissing { path: String },

    #[error("Required tool not found: {tool}. Install it or add to PATH")]
    ToolMissing { tool: String },

    #[error("Tool version too old: {tool} requires >={required}, found {found}")]
    ToolVersionMismatch {
        tool: String,
        required: String,
        found: String,
    },

    #[error("Build failed (exit code {code}):\n{stderr}")]
    BuildFailed { code: i32, stderr: String },

    #[error("Build artifacts not found at {path} after build completed")]
    ArtifactsMissing { path: String },

    #[error("SSH connection failed to {host}:{port} after {attempts} attempts: {reason}")]
    SshConnectionFailed {
        host: String,
        port: u16,
        attempts: u32,
        reason: String,
    },

    #[error("Upload interrupted at {bytes_sent}/{total_bytes} bytes, all retries exhausted")]
    UploadInterrupted { bytes_sent: u64, total_bytes: u64 },

    #[error("Remote command failed: {command}\nExit code: {code}\nStderr: {stderr}")]
    RemoteCommandFailed {
        command: String,
        code: i32,
        stderr: String,
    },

    #[error("Health check failed: {url} returned {status} (expected {expected}) after {retries} retries")]
    HealthCheckFailed {
        url: String,
        status: u16,
        expected: u16,
        retries: u32,
    },

    #[error("Port {port} is already in use on {host}")]
    PortConflict { host: String, port: u16 },

    #[error("No previous version found for server {target}. Cannot rollback.")]
    NoPreviousVersion { target: String },

    #[error("Requested version {version} not found in history for {target}")]
    VersionNotFound { target: String, version: String },

    #[error("Key '{name}' not found in keystore")]
    KeyNotFound { name: String },

    #[error("Failed to decrypt keystore: wrong password or corrupted data")]
    KeystoreDecryptFailed,

    #[error("Template variable unresolved: {name} (source: {source})")]
    TemplateUnresolved { name: String, source: String },

    #[error("Template vars file not found: {path}")]
    TemplateVarsFileNotFound { path: String },

    #[error("Template resolution error: {reason}")]
    TemplateError { reason: String },

    #[error("Blue-green switch failed: {reason}")]
    BlueGreenSwitchFailed { reason: String },

    #[error("Blue-green state corrupted: {reason}")]
    BlueGreenStateCorrupted { reason: String },

    #[error("Multi-server deployment failed: {summary}")]
    MultiServerFailure { summary: String },

    #[error("Approval required: deployment {deploy_id} is pending ({approved}/{required} approvers)")]
    ApprovalPending { deploy_id: String, approved: u32, required: u32 },

    #[error("Approval timed out for deployment {deploy_id}")]
    ApprovalTimedOut { deploy_id: String },

    #[error("Deployment {deploy_id} was rejected by {rejector}")]
    ApprovalRejected { deploy_id: String, rejector: String },

    #[error("Cannot resume deployment {deploy_id}: status is {status}")]
    ApprovalInvalidResume { deploy_id: String, status: String },

    #[error("Approver '{approver}' is not in the allowed approvers list")]
    ApproverNotAllowed { approver: String },

    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
