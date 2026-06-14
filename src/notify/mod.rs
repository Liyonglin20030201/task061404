pub mod email;
pub mod webhook;

use anyhow::Result;

use crate::config::NotificationsConfig;

pub async fn send_notification(
    config: &NotificationsConfig,
    project: &str,
    target: &str,
    status: &str,
    version: &str,
    error: Option<&str>,
) -> Result<()> {
    let message = format_message(project, target, status, version, error);

    if let Some(slack) = &config.slack {
        if let Err(e) = webhook::send_slack(slack, &message).await {
            tracing::warn!("Slack notification failed: {}", e);
        }
    }

    if let Some(dingtalk) = &config.dingtalk {
        if let Err(e) = webhook::send_dingtalk(dingtalk, &message).await {
            tracing::warn!("DingTalk notification failed: {}", e);
        }
    }

    if let Some(feishu) = &config.feishu {
        if let Err(e) = webhook::send_feishu(feishu, &message).await {
            tracing::warn!("Feishu notification failed: {}", e);
        }
    }

    if let Some(email_config) = &config.email {
        if let Err(e) = email::send_email(email_config, project, status, &message).await {
            tracing::warn!("Email notification failed: {}", e);
        }
    }

    Ok(())
}

fn format_message(
    project: &str,
    target: &str,
    status: &str,
    version: &str,
    error: Option<&str>,
) -> String {
    let icon = match status {
        "success" => "[OK]",
        "failed" => "[FAIL]",
        "rolled_back" => "[ROLLBACK]",
        _ => "[INFO]",
    };

    let mut msg = format!(
        "{} Deploy {} | {} -> {} | version: {}",
        icon, status, project, target, version
    );

    if let Some(err) = error {
        msg.push_str(&format!("\nError: {}", err));
    }

    msg
}
