use anyhow::Result;
use rusqlite::Connection;

pub fn run_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER NOT NULL,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        ",
    )?;

    let current_version: i32 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);

    if current_version < 1 {
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS deployments (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                deploy_id       TEXT NOT NULL UNIQUE,
                target_server   TEXT NOT NULL,
                project_name    TEXT NOT NULL,
                project_type    TEXT NOT NULL,
                version_tag     TEXT NOT NULL DEFAULT '',
                artifact_hash   TEXT NOT NULL DEFAULT '',
                status          TEXT NOT NULL DEFAULT 'in_progress',
                started_at      TEXT NOT NULL,
                finished_at     TEXT,
                duration_ms     INTEGER,
                error_message   TEXT,
                config_snapshot TEXT,
                created_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_deployments_target ON deployments(target_server);
            CREATE INDEX IF NOT EXISTS idx_deployments_status ON deployments(status);
            CREATE INDEX IF NOT EXISTS idx_deployments_started ON deployments(started_at DESC);

            CREATE TABLE IF NOT EXISTS versions (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                target_server   TEXT NOT NULL,
                version_tag     TEXT NOT NULL,
                artifact_hash   TEXT NOT NULL,
                remote_path     TEXT NOT NULL,
                deploy_id       TEXT NOT NULL,
                is_current      INTEGER NOT NULL DEFAULT 0,
                created_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_versions_target ON versions(target_server);

            CREATE TABLE IF NOT EXISTS keystore_meta (
                id              INTEGER PRIMARY KEY AUTOINCREMENT,
                key_name        TEXT NOT NULL UNIQUE,
                key_type        TEXT NOT NULL,
                fingerprint     TEXT,
                added_at        TEXT NOT NULL DEFAULT (datetime('now')),
                last_used_at    TEXT
            );

            INSERT INTO schema_version (version) VALUES (1);
            ",
        )?;
    }

    Ok(())
}
