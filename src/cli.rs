use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "kali-mcp",
    version,
    about = "MCP stdio server for explicitly authorized security testing"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
    #[arg(long, global = true)]
    pub config: Option<PathBuf>,
    #[arg(long, global = true)]
    pub dry_run: bool,
}

#[derive(Subcommand)]
pub enum Command {
    Serve,
    ListTools,
    History {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}
