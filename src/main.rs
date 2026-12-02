use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use kali_mcp_core::{
    AppConfig, ExecutionEngine, ExecutionRepository, SqliteExecutionRepository, ToolContext,
    ToolRegistry,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Parser)]
#[command(
    name = "kali-mcp",
    version,
    about = "MCP stdio server for explicitly authorized security testing"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[arg(long, global = true)]
    config: Option<PathBuf>,
    #[arg(long, global = true)]
    dry_run: bool,
}
#[derive(Subcommand)]
enum Command {
    Serve,
    ListTools,
    History {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
}
#[derive(Debug, Deserialize, Default)]
struct FileConfig {
    db_path: Option<String>,
    timeout_secs: Option<u64>,
    dry_run: Option<bool>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let config_path = cli.config.unwrap_or_else(default_config_path);
    let file = if config_path.exists() {
        toml::from_str::<FileConfig>(
            &std::fs::read_to_string(&config_path)
                .with_context(|| format!("reading {}", config_path.display()))?,
        )?
    } else {
        FileConfig::default()
    };
    let db_path = file.db_path.unwrap_or_else(default_db_path);
    let cfg = Arc::new(AppConfig {
        db_path: db_path.clone(),
        timeout_secs: file.timeout_secs.unwrap_or(300).clamp(1, 600),
        dry_run: cli.dry_run || file.dry_run.unwrap_or(false),
    });
    if let Some(parent) = PathBuf::from(&db_path).parent() {
        std::fs::create_dir_all(parent).ok();
    }
    let repo: Arc<dyn ExecutionRepository> = Arc::new(SqliteExecutionRepository::new(&db_path)?);
    let registry = ToolRegistry::new();
    kali_mcp_tools::register_all(&registry);
    match cli.command {
        Command::ListTools => println!(
            "{}",
            serde_json::to_string_pretty(&schemas_json(&registry))?
        ),
        Command::History { limit } => {
            for r in repo.history(limit)? {
                println!(
                    "{}",
                    json!({"id":r.id,"tool":r.tool_name,"arguments":r.arguments,"exit_code":r.exit_code,"duration_ms":r.duration_ms,"status":r.status,"created_at":r.created_at,"stdout":r.stdout,"stderr":r.stderr})
                );
            }
        }
        Command::Serve => {
            serve(
                registry,
                ToolContext {
                    repo,
                    executor: Arc::new(ExecutionEngine),
                    config: cfg,
                },
            )
            .await?
        }
    }
    Ok(())
}

fn default_config_path() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".config/kali-mcp/config.toml")
}
fn default_db_path() -> String {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".local/share/kali-mcp/executions.sqlite3")
        .to_string_lossy()
        .into_owned()
}
fn schemas_json(registry: &ToolRegistry) -> Value {
    Value::Array(
        registry
            .schemas()
            .into_iter()
            .map(
                |s| json!({"name":s.name,"description":s.description,"inputSchema":s.input_schema}),
            )
            .collect(),
    )
}

async fn serve(registry: ToolRegistry, ctx: ToolContext) -> Result<()> {
    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin).lines();
    let mut stdout = tokio::io::stdout();
    while let Some(line) = reader.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let parsed: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                write(&mut stdout,json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}})).await?;
                continue;
            }
        };
        if parsed.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
            continue;
        }
        let id = parsed.get("id").cloned();
        let method = parsed.get("method").and_then(Value::as_str).unwrap_or("");
        let params = parsed.get("params").cloned().unwrap_or_else(|| json!({}));
        let Some(id) = id else {
            if method == "notifications/initialized" {
                continue;
            } else {
                continue;
            }
        };
        let result = match method {
            "initialize" => Ok(
                json!({"protocolVersion":params.get("protocolVersion").cloned().unwrap_or(json!("2025-06-18")),"capabilities":{"tools":{"listChanged":true}},"serverInfo":{"name":"kali-mcp","version":env!("CARGO_PKG_VERSION")}}),
            ),
            "ping" => Ok(json!({})),
            "tools/list" => Ok(
                json!({"tools":registry.schemas().into_iter().map(|s|json!({"name":s.name,"description":s.description,"inputSchema":s.input_schema})).collect::<Vec<_>>()}),
            ),
            "tools/call" => call_tool(&registry, &ctx, &params)
                .await
                .map_err(|e| (-32000, e)),
            _ => Err((-32601, format!("method not found: {method}"))),
        };
        let response = match result {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        write(&mut stdout, response).await?;
    }
    Ok(())
}

async fn call_tool(
    registry: &ToolRegistry,
    ctx: &ToolContext,
    params: &Value,
) -> std::result::Result<Value, String> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or("tools/call requires name")?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let tool = registry
        .resolve(name)
        .ok_or_else(|| format!("unknown tool: {name}"))?;
    validate_schema(&tool.input_schema(), &args)?;
    let output = tool.execute(args, ctx).await.map_err(|e| e.to_string())?;
    Ok(json!({"content":[{"type":"text","text":output.content}],"isError":output.is_error}))
}

fn validate_schema(schema: &Value, value: &Value) -> std::result::Result<(), String> {
    if schema.get("type").and_then(Value::as_str) == Some("object") {
        let obj = value.as_object().ok_or("arguments must be an object")?;
        if let Some(required) = schema.get("required").and_then(Value::as_array) {
            for key in required {
                let k = key.as_str().unwrap_or("");
                if !obj.contains_key(k) {
                    return Err(format!("missing required argument: {k}"));
                }
            }
        }
        let props = schema
            .get("properties")
            .and_then(Value::as_object)
            .ok_or("invalid tool schema")?;
        for (key, val) in obj {
            let prop = props.get(key);
            if prop.is_none() && schema.get("additionalProperties") == Some(&Value::Bool(false)) {
                return Err(format!("unknown argument: {key}"));
            }
            if let Some(p) = prop {
                validate_value(key, p, val)?;
            }
        }
    }
    Ok(())
}
fn validate_value(name: &str, schema: &Value, value: &Value) -> std::result::Result<(), String> {
    let expected = schema.get("type").and_then(Value::as_str).unwrap_or("");
    let ok = match expected {
        "string" => value.is_string(),
        "integer" => value.as_i64().is_some(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        _ => true,
    };
    if !ok {
        return Err(format!("{name} must be {expected}"));
    }
    if let Some(enums) = schema.get("enum").and_then(Value::as_array) {
        if !enums.contains(value) {
            return Err(format!("{name} has an unsupported value"));
        }
    }
    if let Some(n) = value.as_u64() {
        if let Some(min) = schema.get("minimum").and_then(Value::as_u64) {
            if n < min {
                return Err(format!("{name} must be at least {min}"));
            }
        }
        if let Some(max) = schema.get("maximum").and_then(Value::as_u64) {
            if n > max {
                return Err(format!("{name} must be at most {max}"));
            }
        }
    }
    Ok(())
}
async fn write(out: &mut tokio::io::Stdout, value: Value) -> Result<()> {
    out.write_all(serde_json::to_string(&value)?.as_bytes())
        .await?;
    out.write_all(b"\n").await?;
    out.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validates_required_and_schema_types() {
        let s = json!({"type":"object","required":["target"],"properties":{"target":{"type":"string"},"count":{"type":"integer","minimum":1}},"additionalProperties":false});
        assert!(validate_schema(&s, &json!({"target":"host","count":2})).is_ok());
        assert!(validate_schema(&s, &json!({})).is_err());
        assert!(validate_schema(&s, &json!({"target":5})).is_err());
        assert!(validate_schema(&s, &json!({"target":"x","extra":true})).is_err());
    }
}
