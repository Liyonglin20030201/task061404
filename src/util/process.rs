use anyhow::Result;
use std::collections::HashMap;
use std::process::Stdio;
use tokio::process::Command;

pub struct ProcessOutput {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

pub async fn run_command(
    cmd: &str,
    env: &HashMap<String, String>,
) -> Result<ProcessOutput> {
    let (shell, flag) = if cfg!(windows) {
        ("cmd", "/C")
    } else {
        ("sh", "-c")
    };

    let mut command = Command::new(shell);
    command
        .arg(flag)
        .arg(cmd)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    for (key, value) in env {
        command.env(key, value);
    }

    tracing::debug!("Running: {}", cmd);
    let output = command.output().await?;

    let exit_code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    if !stdout.is_empty() {
        tracing::debug!("stdout: {}", stdout.trim());
    }
    if !stderr.is_empty() {
        tracing::debug!("stderr: {}", stderr.trim());
    }

    Ok(ProcessOutput {
        exit_code,
        stdout,
        stderr,
    })
}

pub async fn run_command_checked(
    cmd: &str,
    env: &HashMap<String, String>,
) -> Result<ProcessOutput> {
    let output = run_command(cmd, env).await?;
    if output.exit_code != 0 {
        return Err(crate::errors::DeployError::BuildFailed {
            code: output.exit_code,
            stderr: output.stderr.clone(),
        }
        .into());
    }
    Ok(output)
}
