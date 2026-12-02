# kali-mcp

`kali-mcp` is a Rust CLI and MCP server for authorized security testing. It exposes registered tool adapters through the official `rmcp` stdio transport, validates tool arguments, and stores execution history in SQLite. Its architecture is tool-agnostic: Nmap, sqlmap, and Nuclei are the adapters currently included by default.

The application is the MCP host. The tool adapters live in [`kali-mcp-tools`](https://github.com/hebertcisco/kali-mcp-tools), and their shared execution and persistence contracts live in [`kali-mcp-core`](https://github.com/hebertcisco/kali-mcp-core).

## Requirements

- Nmap, sqlmap, and Nuclei installed and available on `PATH` for tool execution.
- An MCP client that can launch a local stdio server.

The tools are not bundled or installed by `kali-mcp`. `list-tools` works without them, but actual scans require the corresponding executable.

## Install and run

After the crate has been published to crates.io:

```sh
cargo install kali-mcp
kali-mcp list-tools
kali-mcp serve
```

`list-tools` prints the registered tools and their input schemas as JSON. `serve` starts the MCP stdio server and waits for requests. `history` prints recent saved executions as one JSON object per line:

```sh
kali-mcp history
kali-mcp history --limit 100
```

The history limit defaults to 20 and is capped at 1,000 records.

## MCP client setup

Configure the client to launch `kali-mcp` with `serve` as its argument. For clients that use the common `mcpServers` JSON format:

```json
{
  "mcpServers": {
    "kali-mcp": {
      "command": "kali-mcp",
      "args": ["serve"]
    }
  }
}
```

If the client cannot find the executable, use its absolute path in `command`. The server communicates over stdin and stdout; stdout is reserved for MCP protocol messages.

The built-in registry currently includes `nmap_scan`, `sqlmap_check`, and `nuclei_scan`. Each requires an explicitly authorized target. Nmap supports optional `ports` and `scan_type` (`connect` or `service`, default `service`). sqlmap accepts an HTTP(S) `url` and fixes `risk` and `level` to `1`. Nuclei accepts a host or HTTP(S) `target` and an optional `rate_limit` from `1` to `20` (default `5`). See [`kali-mcp-tools`](https://github.com/hebertcisco/kali-mcp-tools) for full input details.

## Add tool adapters

`kali-mcp-core` does not depend on any scanner. Implement its `Tool` contract for an in-process adapter or `ExternalCommandTool` for a wrapper around an executable, then register the adapter in a `ToolRegistry` with `registry.register(Arc::new(MyAdapter))`. The registry exposes each adapter's name, description, and input schema to the MCP host.

The `kali-mcp` binary currently registers the adapters from `kali-mcp-tools` when it starts; it does not discover plugins at runtime. To add adapters to this server, include their Rust implementation and register them during startup. Applications can also use `kali-mcp-core` to build a separate host with their own registry. See the adapter example and safety guidance in [`kali-mcp-tools`](https://github.com/hebertcisco/kali-mcp-tools).

## Configuration

By default, configuration is read from `~/.config/kali-mcp/config.toml`. Pass `--config PATH` to use another file. If the selected file does not exist, defaults are used.

```toml
# Optional. Defaults to ~/.local/share/kali-mcp/executions.sqlite3
db_path = "/path/to/executions.sqlite3"

# Optional. Defaults to 300 seconds; values are clamped to 1–600.
timeout_secs = 300

# Optional. Defaults to false.
dry_run = false
```

A command-line `--dry-run` flag also enables dry-run mode and overrides `dry_run = false`. In dry-run mode, tool calls return the generated executable and arguments without launching the tool or recording an execution. For example:

```sh
kali-mcp --dry-run serve
```

Execution records include tool arguments, exit status, duration, and captured stdout/stderr. Store the SQLite database accordingly, since scan output and target details may be sensitive.

## Development

The manifests use versioned crates.io dependencies so each repository can be cloned independently. If you are developing from this three-repository checkout before `kali-mcp-core` and `kali-mcp-tools` are published, use temporary local Cargo patches for the checks:

```sh
cargo fmt --check
cargo test --config 'patch.crates-io.kali-mcp-core.path="../kali-mcp-core"' --config 'patch.crates-io.kali-mcp-tools.path="../kali-mcp-tools"'
cargo clippy --config 'patch.crates-io.kali-mcp-core.path="../kali-mcp-core"' --config 'patch.crates-io.kali-mcp-tools.path="../kali-mcp-tools"' --all-targets --all-features -- -D warnings
cargo package --list --allow-dirty --config 'patch.crates-io.kali-mcp-core.path="../kali-mcp-core"' --config 'patch.crates-io.kali-mcp-tools.path="../kali-mcp-tools"'
```

Run `cargo doc --open` to build and read the Rust documentation. See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution and release guidance. Crates are published in dependency order: core, tools, then this application.

## Security and license

Only run scans against systems you own or have explicit permission to assess. Argument validation prevents shell interpretation and rejects malformed inputs; it does not grant authorization or replace target scoping. Report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).

Licensed under MIT; see [LICENSE](LICENSE).
