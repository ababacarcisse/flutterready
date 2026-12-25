//! MCP server over stdio (`ready mcp`): JSON-RPC framing, version negotiation
//! and the read loop. What each tool does is in `mcp/tools.rs`.
//!
//! Speaks both the stateless 2026-07-28 revision (`server/discover`,
//! per-request `_meta`) and the older `initialize` handshake. Messages are
//! newline-delimited JSON-RPC; logs go to stderr only.

mod tools;

pub use tools::{call_tool, compact};

use serde_json::{Value, json};
use std::io::{BufRead, Read, Write};

pub const SUPPORTED_VERSIONS: &[&str] = &["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const LATEST_LEGACY: &str = "2025-11-25";
const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const INSTRUCTIONS: &str = "FlutterReady checks a Flutter app's dependencies for the 2026-2027 migrations \
(16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui). Start with ready_scan on the app \
folder, follow ready_plan step by step, use ready_explain for any rule id, and finish only when \
ready_verify_build passes for android (and ios on macOS). Never disable tests or checks to make a build pass. \
When a result is wrong (confirmed by a real build or the official guide), FlutterReady crashes, or a rule is missing, \
ready_report prepares a GitHub issue: show it to the user and let them decide; it never posts anything.";

fn server_info() -> Value {
    json!({"name": "flutterready", "title": "FlutterReady", "version": crate::TOOL_VERSION})
}

fn error(id: &Value, code: i64, message: &str, data: Option<Value>) -> Value {
    let mut e = json!({"code": code, "message": message});
    if let Some(d) = data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e})
}

/// Handles one JSON-RPC message. Returns None for notifications.
pub fn handle(msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned();
    let method = msg.get("method").and_then(Value::as_str);
    let (Some(id), Some(method)) = (id, method) else {
        return None; // notification or a response: nothing to send
    };
    let params = msg.get("params").cloned().unwrap_or(json!({}));
    let requested = params.get("_meta").and_then(|m| m.get(META_VERSION)).and_then(Value::as_str);
    if let Some(v) = requested
        && !SUPPORTED_VERSIONS.contains(&v)
    {
        return Some(error(
            &id,
            -32022,
            "Unsupported protocol version",
            Some(json!({"supported": SUPPORTED_VERSIONS, "requested": v})),
        ));
    }
    let modern = requested == Some("2026-07-28");
    let mut result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(LATEST_LEGACY);
            let version =
                if SUPPORTED_VERSIONS.contains(&asked) && asked != "2026-07-28" { asked } else { LATEST_LEGACY };
            json!({"protocolVersion": version, "capabilities": {"tools": {"listChanged": false}}, "serverInfo": server_info(), "instructions": INSTRUCTIONS})
        }
        "server/discover" => json!({
            "supportedVersions": SUPPORTED_VERSIONS,
            "capabilities": {"tools": {}},
            "instructions": INSTRUCTIONS,
            "ttlMs": 3_600_000, "cacheScope": "public"
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools::definitions(), "ttlMs": 3_600_000, "cacheScope": "public"}),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(error(&id, -32602, "missing tool name", None));
            };
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            if !args.is_object() {
                return Some(error(&id, -32602, "arguments must be an object", None));
            }
            if !tools::definitions().as_array().is_some_and(|t| t.iter().any(|x| x["name"] == name)) {
                return Some(error(&id, -32602, &format!("unknown tool {name:?}"), None));
            }
            call_tool(name, &args)
        }
        _ => return Some(error(&id, -32601, &format!("method not found: {method}"), None)),
    };
    result["resultType"] = json!("complete");
    if modern || method == "server/discover" {
        result["_meta"] = json!({META_SERVER: server_info()});
    }
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Runs the stdio loop until stdin closes.
pub fn serve() -> anyhow::Result<()> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout().lock();
    let mut reader = stdin.lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        // Read one line, but never buffer more than MAX_MESSAGE_BYTES.
        let n = (&mut reader).take(MAX_MESSAGE_BYTES as u64 + 1).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if line.len() > MAX_MESSAGE_BYTES {
            let resp = error(&Value::Null, -32600, "message too large", None);
            writeln!(stdout, "{resp}")?;
            stdout.flush()?;
            // Skip the rest of the oversized line.
            let mut sink = Vec::new();
            reader.read_until(b'\n', &mut sink)?;
            continue;
        }
        let text = String::from_utf8_lossy(&line);
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let responses: Vec<Value> = match serde_json::from_str::<Value>(text) {
            Ok(Value::Array(batch)) => batch.iter().filter_map(handle).collect(),
            Ok(msg) => handle(&msg).into_iter().collect(),
            Err(_) => vec![error(&Value::Null, -32700, "parse error", None)],
        };
        for r in responses {
            writeln!(stdout, "{r}")?;
        }
        stdout.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_handshake_and_list() {
        let init = handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"t","version":"1"}}})).unwrap();
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        let list = handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"})).unwrap();
        let names: Vec<&str> =
            list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec![
                "ready_check_package",
                "ready_explain",
                "ready_plan",
                "ready_report",
                "ready_scan",
                "ready_verify_build"
            ]
        );
    }

    #[test]
    fn unknown_client_version_falls_back() {
        let init =
            handle(&json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"1999-01-01"}}))
                .unwrap();
        assert_eq!(init["result"]["protocolVersion"], LATEST_LEGACY);
    }

    #[test]
    fn modern_discover_and_version_error() {
        let d = handle(&json!({"jsonrpc":"2.0","id":"d","method":"server/discover","params":{"_meta":{META_VERSION:"2026-07-28"}}})).unwrap();
        assert_eq!(d["result"]["resultType"], "complete");
        assert_eq!(d["result"]["_meta"][META_SERVER]["name"], "flutterready");
        let bad = handle(
            &json!({"jsonrpc":"2.0","id":3,"method":"tools/list","params":{"_meta":{META_VERSION:"2099-01-01"}}}),
        )
        .unwrap();
        assert_eq!(bad["error"]["code"], -32022);
    }

    #[test]
    fn explain_and_errors() {
        let r = handle(&json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"ready_explain","arguments":{"rule_id":"spm-missing"}}})).unwrap();
        assert_eq!(r["result"]["isError"], false);
        assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("Package.swift"));
        let u = handle(&json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"rm_rf","arguments":{}}}))
            .unwrap();
        assert_eq!(u["error"]["code"], -32602);
        let m = handle(&json!({"jsonrpc":"2.0","id":6,"method":"nope"})).unwrap();
        assert_eq!(m["error"]["code"], -32601);
        let s = handle(&json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"ready_scan","arguments":{"project_path":"/definitely/not/here"}}})).unwrap();
        assert_eq!(s["result"]["isError"], true);
    }
}
