#[derive(Debug, Clone, PartialEq)]
pub enum RollbackStrategy {
    Full,
    BinaryOnly,
    ConfigPreserve,
}

impl RollbackStrategy {
    pub fn from_str(s: &str) -> Self {
        match s {
            "binary_only" => RollbackStrategy::BinaryOnly,
            "config_preserve" => RollbackStrategy::ConfigPreserve,
            _ => RollbackStrategy::Full,
        }
    }

    pub fn restore_command(&self, backup_path: &str, deploy_path: &str) -> String {
        match self {
            RollbackStrategy::Full => {
                format!(
                    "rm -rf {deploy}/* && cp -r {backup}/* {deploy}/",
                    deploy = deploy_path,
                    backup = backup_path,
                )
            }
            RollbackStrategy::BinaryOnly => {
                format!(
                    "find {deploy} -type f -executable -delete && cp -r {backup}/bin/* {deploy}/bin/ 2>/dev/null || cp {backup}/* {deploy}/",
                    deploy = deploy_path,
                    backup = backup_path,
                )
            }
            RollbackStrategy::ConfigPreserve => {
                format!(
                    "find {deploy} ! -name '*.toml' ! -name '*.yaml' ! -name '*.yml' ! -name '*.env' -type f -delete && cp -r {backup}/* {deploy}/ && git checkout -- {deploy}/*.toml {deploy}/*.yaml 2>/dev/null || true",
                    deploy = deploy_path,
                    backup = backup_path,
                )
            }
        }
    }
}
