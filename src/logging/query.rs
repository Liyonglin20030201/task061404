use crate::db::logs::DeploymentLog;

pub fn format_log_entry(log: &DeploymentLog) -> String {
    let status_icon = match log.status.as_str() {
        "success" => "[OK]",
        "failed" => "[FAIL]",
        "rolled_back" => "[ROLLBACK]",
        "in_progress" => "[...]",
        _ => "[?]",
    };

    let duration = log
        .duration_ms
        .map(|d| format!(" ({}ms)", d))
        .unwrap_or_default();

    let error = log
        .error_message
        .as_deref()
        .map(|e| format!("\n    Error: {}", e))
        .unwrap_or_default();

    format!(
        "{} {} -> {} | {} | v{}{}{}\n    ID: {}",
        status_icon,
        log.project_name,
        log.target_server,
        log.started_at,
        log.version_tag,
        duration,
        error,
        log.deploy_id,
    )
}

pub fn format_log_table(logs: &[DeploymentLog]) -> String {
    if logs.is_empty() {
        return "No deployment logs found.".to_string();
    }

    let mut output = String::new();
    output.push_str(&format!(
        "{:<8} {:<15} {:<12} {:<20} {:<15} {:<10}\n",
        "STATUS", "PROJECT", "TARGET", "STARTED", "VERSION", "DURATION"
    ));
    output.push_str(&"-".repeat(80));
    output.push('\n');

    for log in logs {
        let duration = log
            .duration_ms
            .map(|d| format!("{}ms", d))
            .unwrap_or_else(|| "-".to_string());

        output.push_str(&format!(
            "{:<8} {:<15} {:<12} {:<20} {:<15} {:<10}\n",
            log.status, log.project_name, log.target_server, log.started_at, log.version_tag, duration
        ));
    }

    output
}
