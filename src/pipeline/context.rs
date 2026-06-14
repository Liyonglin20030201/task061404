use anyhow::Result;

use crate::config::{Config, ServerConfig};
use crate::db::Database;

pub struct PipelineContext<'a> {
    pub config: Config,
    pub server: ServerConfig,
    pub target_name: String,
    pub db: &'a Database,
    pub non_interactive: bool,
}

impl<'a> PipelineContext<'a> {
    pub fn new(
        config: Config,
        target: String,
        db: &'a Database,
        non_interactive: bool,
    ) -> Result<Self> {
        let server = config
            .servers
            .get(&target)
            .ok_or_else(|| anyhow::anyhow!("Server '{}' not found in config", target))?
            .clone();

        Ok(Self {
            config,
            server,
            target_name: target,
            db,
            non_interactive,
        })
    }
}
