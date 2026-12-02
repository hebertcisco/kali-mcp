# kali-mcp-server

CLI executable for the kali-mcp stdio server. Commands: `serve`, `list-tools`, and `history --limit N`. Configuration defaults to `~/.config/kali-mcp/config.toml`; `--config PATH` selects another file and `--dry-run` displays the command spec without executing.

Run `cargo run -- list-tools` or `cargo run -- serve`. The local checkout uses path dependencies on sibling repositories. Replace those paths with Git or crates.io dependencies when cloning this crate on its own.
