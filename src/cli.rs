use clap::{Parser, Subcommand, Args};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "deployer", version, about = "Cloud server deployment assistant")]
pub struct Cli {
    #[arg(short, long, global = true, default_value = "deploy.toml")]
    pub config: PathBuf,

    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,

    #[arg(long, global = true)]
    pub non_interactive: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    /// Initialize a new deploy.toml in the current project
    Init(InitArgs),
    /// Run the full deployment pipeline
    Deploy(DeployArgs),
    /// Run only the build stage locally
    Build(BuildArgs),
    /// Upload artifacts to remote without restarting
    Upload(UploadArgs),
    /// Restart the remote service
    Restart(RestartArgs),
    /// Check remote service health
    Health(HealthArgs),
    /// Rollback to a previous deployment version
    Rollback(RollbackArgs),
    /// View deployment history logs
    Logs(LogsArgs),
    /// Manage SSH keys and secrets
    Keys(KeysArgs),
    /// Validate the current configuration
    Check(CheckArgs),
    /// Show detected project info
    Info,
    /// Approve a pending deployment
    Approve(ApproveArgs),
    /// Reject a pending deployment
    Reject(RejectArgs),
    /// Show blue-green deployment status
    BlueGreenStatus,
}

#[derive(Args)]
pub struct InitArgs {
    #[arg(long)]
    pub force: bool,
}

#[derive(Args)]
pub struct DeployArgs {
    #[arg(short, long, default_value = "")]
    pub target: String,

    /// Deploy to a named server group
    #[arg(long)]
    pub target_group: Option<String>,

    /// Failure strategy for multi-server deploys
    #[arg(long, default_value = "fail-fast")]
    pub fail_strategy: String,

    #[arg(long)]
    pub skip_build: bool,

    #[arg(long)]
    pub skip_health: bool,

    #[arg(long)]
    pub dry_run: bool,

    #[arg(long)]
    pub tag: Option<String>,

    /// Require approval before deploying to remote
    #[arg(long)]
    pub require_approval: bool,

    /// Resume a previously-approved deployment
    #[arg(long)]
    pub resume: Option<String>,
}

#[derive(Args)]
pub struct BuildArgs {
    #[arg(long)]
    pub platform: Option<String>,
}

#[derive(Args)]
pub struct UploadArgs {
    #[arg(short, long)]
    pub target: String,

    #[arg(long)]
    pub artifact: Option<PathBuf>,
}

#[derive(Args)]
pub struct RestartArgs {
    #[arg(short, long)]
    pub target: String,
}

#[derive(Args)]
pub struct HealthArgs {
    #[arg(short, long)]
    pub target: String,

    #[arg(long, default_value = "60")]
    pub timeout: u64,
}

#[derive(Args)]
pub struct RollbackArgs {
    #[arg(short, long)]
    pub target: String,

    #[arg(long)]
    pub version: Option<String>,

    #[arg(long)]
    pub list: bool,
}

#[derive(Args)]
pub struct LogsArgs {
    #[arg(short = 'n', long, default_value = "20")]
    pub count: usize,

    #[arg(short, long)]
    pub target: Option<String>,

    #[arg(long)]
    pub status: Option<String>,

    #[arg(long)]
    pub json: bool,
}

#[derive(Args)]
pub struct KeysArgs {
    #[command(subcommand)]
    pub action: KeysAction,
}

#[derive(Subcommand)]
pub enum KeysAction {
    /// Add a new key/secret to the encrypted store
    Add {
        name: String,
        #[arg(long)]
        file: Option<PathBuf>,
    },
    /// Remove a key from the store
    Remove { name: String },
    /// List stored key names
    List,
    /// Change the master password
    Rekey,
}

#[derive(Args)]
pub struct CheckArgs {
    #[arg(long)]
    pub remote: bool,
}

#[derive(Args)]
pub struct ApproveArgs {
    /// Deployment ID to approve
    pub deploy_id: String,

    /// Approver identity
    #[arg(long, env = "DEPLOYER_USER")]
    pub approver: String,

    /// Optional comment
    #[arg(long)]
    pub comment: Option<String>,
}

#[derive(Args)]
pub struct RejectArgs {
    /// Deployment ID to reject
    pub deploy_id: String,

    /// Rejector identity
    #[arg(long, env = "DEPLOYER_USER")]
    pub approver: String,

    /// Rejection reason
    #[arg(long)]
    pub reason: Option<String>,
}
