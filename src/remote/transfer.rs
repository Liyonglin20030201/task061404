use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use tokio::process::Command;
use std::process::Stdio;

use crate::config::ServerConfig;
use crate::remote::session;

pub async fn upload_file(
    server: &ServerConfig,
    local_path: &Path,
    remote_path: &str,
) -> Result<()> {
    let ssh_args = session::build_ssh_args(server);
    let target = session::ssh_target(server);

    let file_size = std::fs::metadata(local_path)?.len();
    let pb = ProgressBar::new(file_size);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")
            .unwrap()
            .progress_chars("=>-"),
    );
    pb.set_message(format!("Uploading {}", local_path.display()));

    let remote_dest = format!("{}:{}", target, remote_path);

    let mut cmd = Command::new("scp");
    cmd.arg("-o").arg("StrictHostKeyChecking=no");
    cmd.arg("-o").arg("ConnectTimeout=10");
    cmd.arg("-P").arg(server.port.to_string());

    // Add key if specified
    for i in 0..ssh_args.len() {
        if ssh_args[i] == "-i" && i + 1 < ssh_args.len() {
            cmd.arg("-i").arg(&ssh_args[i + 1]);
            break;
        }
    }

    cmd.arg(local_path.to_string_lossy().as_ref());
    cmd.arg(&remote_dest);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let output = cmd.output().await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("SCP upload failed: {}", stderr);
    }

    pb.finish_with_message(format!("Uploaded {} ({} bytes)", local_path.display(), file_size));
    Ok(())
}

pub async fn upload_dir(
    server: &ServerConfig,
    local_dir: &Path,
    remote_dir: &str,
) -> Result<()> {
    // Create remote directory first
    let mkdir_cmd = format!("mkdir -p {}", remote_dir);
    crate::remote::exec::remote_exec(server, &mkdir_cmd).await?;

    let ssh_args = session::build_ssh_args(server);
    let target = session::ssh_target(server);
    let remote_dest = format!("{}:{}", target, remote_dir);

    let mut cmd = Command::new("scp");
    cmd.arg("-r"); // recursive
    cmd.arg("-o").arg("StrictHostKeyChecking=no");
    cmd.arg("-o").arg("ConnectTimeout=10");
    cmd.arg("-P").arg(server.port.to_string());

    for i in 0..ssh_args.len() {
        if ssh_args[i] == "-i" && i + 1 < ssh_args.len() {
            cmd.arg("-i").arg(&ssh_args[i + 1]);
            break;
        }
    }

    cmd.arg(local_dir.to_string_lossy().as_ref());
    cmd.arg(&remote_dest);
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let output = cmd.output().await?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("SCP directory upload failed: {}", stderr);
    }

    println!("Directory uploaded: {} -> {}", local_dir.display(), remote_dir);
    Ok(())
}
