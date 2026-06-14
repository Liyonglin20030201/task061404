use anyhow::Result;
use std::time::Duration;
use tokio::time::sleep;

use crate::config::HealthConfig;
use crate::errors::DeployError;

pub async fn check_health(config: &HealthConfig, timeout_override: u64) -> Result<()> {
    let timeout = if timeout_override > 0 {
        timeout_override
    } else {
        config.timeout_secs
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout))
        .danger_accept_invalid_certs(true)
        .build()?;

    let mut last_status = 0u16;

    for attempt in 0..config.retries {
        tracing::debug!(
            "Health check attempt {}/{}: {}",
            attempt + 1,
            config.retries,
            config.url
        );

        match client.get(&config.url).send().await {
            Ok(response) => {
                last_status = response.status().as_u16();
                if last_status == config.expected_status {
                    tracing::info!("Health check passed (status {})", last_status);
                    return Ok(());
                }
                tracing::warn!(
                    "Health check: got status {}, expected {}",
                    last_status,
                    config.expected_status
                );
            }
            Err(e) => {
                tracing::warn!("Health check failed: {}", e);
            }
        }

        if attempt + 1 < config.retries {
            sleep(Duration::from_secs(config.interval_secs)).await;
        }
    }

    Err(DeployError::HealthCheckFailed {
        url: config.url.clone(),
        status: last_status,
        expected: config.expected_status,
        retries: config.retries,
    }
    .into())
}
