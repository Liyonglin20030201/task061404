use anyhow::Result;
use std::time::Duration;
use std::net::TcpStream;

use crate::config::ServerConfig;
use crate::errors::DeployError;
use crate::util::retry::RetryConfig;

pub async fn connect(server: &ServerConfig) -> Result<()> {
    let retry = RetryConfig::new(3, 2000, 15000);

    let host = server.host.clone();
    let port = server.port;

    retry
        .execute(|attempt| {
            let host = host.clone();
            async move {
                tracing::debug!("SSH connectivity check attempt {} to {}:{}", attempt + 1, host, port);

                let addr = format!("{}:{}", host, port);
                TcpStream::connect_timeout(
                    &addr.parse().map_err(|e: std::net::AddrParseError| {
                        DeployError::SshConnectionFailed {
                            host: host.clone(),
                            port,
                            attempts: attempt + 1,
                            reason: e.to_string(),
                        }
                    })?,
                    Duration::from_secs(10),
                )
                .map_err(|e| DeployError::SshConnectionFailed {
                    host: host.clone(),
                    port,
                    attempts: attempt + 1,
                    reason: e.to_string(),
                })?;

                Ok(())
            }
        })
        .await
        .map_err(|e| e.into())
}

pub async fn test_connection(server: &ServerConfig) -> Result<()> {
    let addr = format!("{}:{}", server.host, server.port);
    TcpStream::connect_timeout(
        &addr.parse()?,
        Duration::from_secs(5),
    )?;
    Ok(())
}

pub fn build_ssh_args(server: &ServerConfig) -> Vec<String> {
    let mut args = Vec::new();
    args.push("-o".to_string());
    args.push("StrictHostKeyChecking=no".to_string());
    args.push("-o".to_string());
    args.push("ConnectTimeout=10".to_string());
    args.push("-p".to_string());
    args.push(server.port.to_string());

    if !server.key.is_empty() {
        if let Ok(key_data) = crate::keys::get_key_data(&server.key) {
            let temp_dir = std::env::temp_dir();
            let temp_key = temp_dir.join(format!("deployer_key_{}", server.key));
            if std::fs::write(&temp_key, &key_data).is_ok() {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(&temp_key, std::fs::Permissions::from_mode(0o600));
                }
                args.push("-i".to_string());
                args.push(temp_key.display().to_string());
            }
        }
    }

    args
}

pub fn ssh_target(server: &ServerConfig) -> String {
    format!("{}@{}", server.user, server.host)
}
