use anyhow::{Context, Result};
use kali_mcp_core::{
    AppConfig, ExecutionEngine, ExecutionRepository, SqliteExecutionRepository, ToolContext,
};
use serde::Deserialize;
use std::{path::PathBuf, sync::Arc};

#[derive(Debug, Deserialize, Default)]
struct FileConfig {
    db_path: Option<String>,
    timeout_secs: Option<u64>,
    dry_run: Option<bool>,
}

pub fn load_context(config_path: Option<PathBuf>, cli_dry_run: bool) -> Result<ToolContext> {
    let config_path = config_path.unwrap_or_else(default_config_path);
    let file = if config_path.exists() {
        let contents = std::fs::read_to_string(&config_path)
            .with_context(|| format!("reading {}", config_path.display()))?;
        toml::from_str::<FileConfig>(&contents)
            .with_context(|| format!("parsing {}", config_path.display()))?
    } else {
        FileConfig::default()
    };

    let db_path = file.db_path.unwrap_or_else(default_db_path);
    if let Some(parent) = PathBuf::from(&db_path).parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating database directory {}", parent.display()))?;
    }
    let repository: Arc<dyn ExecutionRepository> =
        Arc::new(SqliteExecutionRepository::new(&db_path)?);
    let config = Arc::new(AppConfig {
        db_path,
        timeout_secs: file.timeout_secs.unwrap_or(300).clamp(1, 600),
        dry_run: cli_dry_run || file.dry_run.unwrap_or(false),
    });

    Ok(ToolContext {
        repo: repository,
        executor: Arc::new(ExecutionEngine),
        config,
    })
}

fn default_config_path() -> PathBuf {
    home_dir().join(".config/kali-mcp/config.toml")
}

fn default_db_path() -> String {
    home_dir()
        .join(".local/share/kali-mcp/executions.sqlite3")
        .to_string_lossy()
        .into_owned()
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}
