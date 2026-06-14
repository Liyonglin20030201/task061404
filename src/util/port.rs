use std::net::TcpStream;
use std::time::Duration;

use crate::config::ServerConfig;
use crate::errors::DeployError;

/// Check if a port is in use on the remote server by a process OTHER than
/// our target service. Avoids false positives from:
/// - The service itself (which we're about to replace)
/// - Ephemeral client ports from unrelated connections
pub async fn check_service_port_conflict(
    server: &ServerConfig,
    port: u16,
) -> Result<(), DeployError> {
    let service_name = &server.service.name;
    if service_name.is_empty() {
        return Ok(());
    }

    // Ask the remote server what's listening on the target port,
    // excluding our own service process
    let cmd = format!(
        "ss -tlnp sport = :{port} 2>/dev/null | grep -v '{service}' | grep -c LISTEN || echo 0",
        port = port,
        service = service_name,
    );

    match crate::remote::exec::remote_exec_no_fail(server, &cmd).await {
        Ok(output) => {
            let count: i32 = output.stdout.trim().parse().unwrap_or(0);
            if count > 0 {
                return Err(DeployError::PortConflict {
                    host: server.host.clone(),
                    port,
                });
            }
        }
        Err(_) => {
            // If we can't check (SSH not connected yet), skip the check
            tracing::debug!("Port conflict check skipped: remote not reachable");
        }
    }

    Ok(())
}

/// Check local port availability (e.g. for the dev server).
/// Only connects to the specific service port, not ephemeral ranges (1024-65535).
/// Ports below 1024 or explicitly configured service ports are checked;
/// ephemeral range ports (49152-65535) are skipped to avoid false positives.
pub fn is_port_available_local(host: &str, port: u16) -> bool {
    // Skip check for ephemeral port range — these are transient client connections
    if port >= 49152 {
        return true;
    }

    let addr = format!("{}:{}", host, port);
    let parsed = match addr.parse() {
        Ok(a) => a,
        Err(_) => return true, // can't parse, assume available
    };

    TcpStream::connect_timeout(&parsed, Duration::from_millis(500)).is_err()
}

pub fn check_remote_port(host: &str, port: u16) -> Result<(), DeployError> {
    // Skip ephemeral port range to avoid false positives
    if port >= 49152 {
        return Ok(());
    }

    if !is_port_available_local(host, port) {
        return Err(DeployError::PortConflict {
            host: host.to_string(),
            port,
        });
    }
    Ok(())
}
