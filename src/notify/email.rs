use anyhow::Result;
use lettre::message::header::ContentType;
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

use crate::config::EmailConfig;

pub async fn send_email(
    config: &EmailConfig,
    project: &str,
    status: &str,
    body: &str,
) -> Result<()> {
    let subject = format!("[Deployer] {} - {}", project, status.to_uppercase());

    let password = if !config.password_key.is_empty() {
        match crate::keys::get_key_data(&config.password_key) {
            Ok(data) => String::from_utf8_lossy(&data).to_string(),
            Err(_) => {
                tracing::warn!("Could not retrieve SMTP password from keystore");
                return Ok(());
            }
        }
    } else {
        String::new()
    };

    let creds = Credentials::new(config.username.clone(), password);

    let mailer = AsyncSmtpTransport::<Tokio1Executor>::relay(&config.smtp_host)?
        .port(config.smtp_port)
        .credentials(creds)
        .build();

    for to_addr in &config.to {
        let email = Message::builder()
            .from(config.from.parse()?)
            .to(to_addr.parse()?)
            .subject(&subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body.to_string())?;

        mailer.send(email).await?;
    }

    tracing::info!("Email notification sent to {} recipients", config.to.len());
    Ok(())
}
