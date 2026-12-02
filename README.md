# kali-mcp

A Rust CLI and MCP server for explicitly authorized security testing. It serves Nmap, sqlmap, and Nuclei over the official `rmcp` stdio transport, validates tool arguments, and persists execution history in SQLite.

## Install and run

```sh
cargo install kali-mcp
kali-mcp list-tools
kali-mcp serve
kali-mcp history --limit 20
kali-mcp --dry-run serve
```

Configuration defaults to `~/.config/kali-mcp/config.toml`; pass `--config PATH` to select another file. Supported keys are `db_path`, `timeout_secs` (clamped to 1–600), and `dry_run`. The database defaults to `~/.local/share/kali-mcp/executions.sqlite3`. `serve` reserves stdout for MCP protocol messages; diagnostics are emitted by the SDK as appropriate on stderr.

For an MCP client, configure the command as `kali-mcp` with argument `serve`. Make sure `nmap`, `sqlmap`, and `nuclei` are installed and available on `PATH`. Run scans only against systems you are authorized to assess.

## Development

The application uses the published `kali-mcp-core` and `kali-mcp-tools` crates; clone this repository independently. Run `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test`, and `cargo package --list`. See [CONTRIBUTING.md](CONTRIBUTING.md) for the release order.

## License and security

MIT; see [LICENSE](LICENSE). Please report vulnerabilities privately as described in [SECURITY.md](SECURITY.md).
