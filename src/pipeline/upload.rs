use anyhow::Result;
use std::path::Path;

use crate::config::{AdvancedConfig, ServerConfig};
use crate::remote::transfer;
use crate::util::retry::RetryConfig;

pub async fn upload_artifacts(
    server: &ServerConfig,
    artifact_path: &Path,
    advanced: &AdvancedConfig,
) -> Result<()> {
    let retry = RetryConfig::new(
        advanced.retry_max_attempts,
        advanced.retry_base_delay_ms,
        advanced.retry_max_delay_ms,
    );

    let deploy_path = server.deploy_path.clone();
    let server_clone = server.clone();
    let artifact = artifact_path.to_path_buf();

    retry
        .execute(|attempt| {
            let server = server_clone.clone();
            let deploy_path = deploy_path.clone();
            let artifact = artifact.clone();
            async move {
                tracing::info!("Upload attempt {}", attempt + 1);

                if artifact.is_dir() {
                    transfer::upload_dir(&server, &artifact, &deploy_path)
                        .await
                        .map_err(|e| anyhow::anyhow!("Upload failed: {}", e))?;
                } else {
                    let filename = artifact
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy();
                    let remote_path = format!("{}/{}", deploy_path, filename);
                    transfer::upload_file(&server, &artifact, &remote_path)
                        .await
                        .map_err(|e| anyhow::anyhow!("Upload failed: {}", e))?;
                }

                Ok::<(), anyhow::Error>(())
            }
        })
        .await?;

    tracing::info!("Upload completed successfully");
    Ok(())
}
