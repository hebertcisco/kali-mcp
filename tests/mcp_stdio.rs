use serde_json::{json, Value};
use std::{
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn stdio_supports_initialize_list_and_call_without_non_protocol_stdout() {
    let base = std::env::temp_dir().join(format!("kali-mcp-stdio-{}", std::process::id()));
    let config_path = base.with_extension("toml");
    let db_path = base.with_extension("sqlite3");
    std::fs::write(
        &config_path,
        format!(
            "db_path = {:?}\ndry_run = true\n",
            db_path.to_string_lossy()
        ),
    )
    .unwrap();

    let requests = [
        json!({
            "jsonrpc":"2.0", "id":1, "method":"initialize", "params":{
                "protocolVersion":"2025-06-18", "capabilities":{},
                "clientInfo":{"name":"test-client", "version":"1"}
            }
        }),
        json!({"jsonrpc":"2.0", "method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0", "id":2, "method":"tools/list", "params":{}}),
        json!({"jsonrpc":"2.0", "id":3, "method":"tools/call", "params":{
            "name":"nmap_scan", "arguments":{"target":"127.0.0.1"}
        }}),
    ];
    let mut child = Command::new(env!("CARGO_BIN_EXE_kali-mcp"))
        .args(["--config", config_path.to_str().unwrap(), "serve"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        for request in requests {
            writeln!(stdin, "{request}").unwrap();
        }
    }
    let output = child.wait_with_output().unwrap();
    let _ = std::fs::remove_file(config_path);
    let _ = std::fs::remove_file(&db_path);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let responses: Vec<Value> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).expect("stdout must contain only JSON-RPC"))
        .collect();
    let response_by_id = |id| {
        responses
            .iter()
            .find(|response| response["id"] == id)
            .unwrap()
    };

    assert_eq!(
        response_by_id(1)["result"]["serverInfo"]["name"],
        "kali-mcp"
    );
    let names: Vec<&str> = response_by_id(2)["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "amass_scan",
            "apktool_decode",
            "commix_check",
            "exploitdb_papers",
            "findomain_scan",
            "gdb_debug",
            "gophish_start",
            "gospider_crawl",
            "hashcat_crack",
            "hydra_crack",
            "jboss_linux_run",
            "jboss_win_run",
            "john_crack",
            "medusa_crack",
            "metagoofil_scan",
            "msf_pattern",
            "msfconsole_run",
            "msfvenom_generate",
            "mxcheck_scan",
            "ncrack_crack",
            "nmap_scan",
            "nuclei_scan",
            "rebind_run",
            "setoolkit_run",
            "smtp_user_enum",
            "spiderfoot_scan",
            "sqlmap_check",
            "sqlninja_check",
            "sqlsus_check",
            "swaks_verify",
            "tcpdump_capture",
            "wpscan_scan",
        ]
    );
    let call = &response_by_id(3)["result"];
    assert_eq!(call["isError"], false);
    assert!(call["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("\"program\":\"nmap\""));
}
