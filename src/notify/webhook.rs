use anyhow::Result;
use serde_json::json;

use crate::config::{DingTalkConfig, FeishuConfig, SlackConfig};

pub async fn send_slack(config: &SlackConfig, message: &str) -> Result<()> {
    let client = reqwest::Client::new();
    let payload = json!({
        "channel": config.channel,
        "text": message,
    });

    let response = client
        .post(&config.webhook_url)
        .json(&payload)
        .send()
        .await?;

    if !response.status().is_success() {
        anyhow::bail!("Slack webhook returned status: {}", response.status());
    }

    tracing::info!("Slack notification sent");
    Ok(())
}

pub async fn send_dingtalk(config: &DingTalkConfig, message: &str) -> Result<()> {
    let client = reqwest::Client::new();

    let url = if !config.secret.is_empty() {
        let timestamp = chrono::Utc::now().timestamp_millis();
        format!("{}&timestamp={}", config.webhook_url, timestamp)
    } else {
        config.webhook_url.clone()
    };

    let payload = json!({
        "msgtype": "text",
        "text": {
            "content": message,
        }
    });

    let response = client.post(&url).json(&payload).send().await?;

    if !response.status().is_success() {
        anyhow::bail!("DingTalk webhook returned status: {}", response.status());
    }

    tracing::info!("DingTalk notification sent");
    Ok(())
}

pub async fn send_feishu(config: &FeishuConfig, message: &str) -> Result<()> {
    let client = reqwest::Client::new();
    let payload = json!({
        "msg_type": "text",
        "content": {
            "text": message,
        }
    });

    let response = client
        .post(&config.webhook_url)
        .json(&payload)
        .send()
        .await?;

    if !response.status().is_success() {
        anyhow::bail!("Feishu webhook returned status: {}", response.status());
    }

    tracing::info!("Feishu notification sent");
    Ok(())
}
