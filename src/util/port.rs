use std::net::TcpStream;
use std::time::Duration;

pub fn is_port_available(host: &str, port: u16) -> bool {
    let addr = format!("{}:{}", host, port);
    TcpStream::connect_timeout(
        &addr.parse().unwrap_or_else(|_| {
            format!("127.0.0.1:{}", port).parse().unwrap()
        }),
        Duration::from_secs(2),
    )
    .is_err()
}

pub fn check_remote_port(host: &str, port: u16) -> Result<(), crate::errors::DeployError> {
    if !is_port_available(host, port) {
        return Err(crate::errors::DeployError::PortConflict {
            host: host.to_string(),
            port,
        });
    }
    Ok(())
}
