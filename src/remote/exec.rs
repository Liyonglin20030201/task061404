use anyhow::Result;
use std::process::Stdio;
use tokio::process::Command;

use crate::config::ServerConfig;
use crate::errors::DeployError;
use crate::remote::session;

pub struct CommandOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub async fn remote_exec(server: &ServerConfig, command: &str) -> Result<CommandOutput> {
    let ssh_args = session::build_ssh_args(server);
    let target = session::ssh_target(server);

    tracing::debug!("Remote exec on {}: {}", target, command);

    let mut cmd = Command::new("ssh");
    for arg in &ssh_args {
        cmd.arg(arg);
    }
    cmd.arg(&target);
    cmd.arg(command);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let output = cmd.output().await?;
    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if exit_code != 0 {
        return Err(DeployError::RemoteCommandFailed {
            command: command.to_string(),
            code: exit_code,
            stderr: stderr.clone(),
        }
        .into());
    }

    Ok(CommandOutput {
        exit_code,
        stdout,
        stderr,
    })
}

pub async fn remote_exec_no_fail(server: &ServerConfig, command: &str) -> Result<CommandOutput> {
    let ssh_args = session::build_ssh_args(server);
    let target = session::ssh_target(server);

    let mut cmd = Command::new("ssh");
    for arg in &ssh_args {
        cmd.arg(arg);
    }
    cmd.arg(&target);
    cmd.arg(command);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let output = cmd.output().await?;
    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    Ok(CommandOutput {
        exit_code,
        stdout,
        stderr,
    })
}
