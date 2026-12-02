mod cli;
mod config;
mod mcp;
mod validation;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, Command};
use kali_mcp_core::ToolRegistry;
use serde_json::{json, Value};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let context = config::load_context(cli.config, cli.dry_run)?;
    let registry = ToolRegistry::new();
    kali_mcp_tools::register_all(&registry);

    match cli.command {
        Command::ListTools => println!(
            "{}",
            serde_json::to_string_pretty(&schemas_json(&registry))?
        ),
        Command::History { limit } => {
            for record in context.repo.history(limit)? {
                println!(
                    "{}",
                    json!({
                        "id": record.id,
                        "tool": record.tool_name,
                        "arguments": record.arguments,
                        "exit_code": record.exit_code,
                        "duration_ms": record.duration_ms,
                        "status": record.status,
                        "created_at": record.created_at,
                        "stdout": record.stdout,
                        "stderr": record.stderr
                    })
                );
            }
        }
        Command::Serve => mcp::serve(registry, context).await?,
    }
    Ok(())
}

fn schemas_json(registry: &ToolRegistry) -> Value {
    Value::Array(
        registry
            .schemas()
            .into_iter()
            .map(|schema| {
                json!({
                    "name": schema.name,
                    "description": schema.description,
                    "inputSchema": schema.input_schema
                })
            })
            .collect(),
    )
}
