//! MCP server over stdio (`ready mcp`), for Claude Code, Cursor and others.
//!
//! Speaks both the stateless 2026-07-28 revision (`server/discover`,
//! per-request `_meta`) and the older `initialize` handshake. Messages are
//! newline-delimited JSON-RPC; logs go to stderr only.

use crate::model::{Migration, ScanReport, Status};
use crate::rules::catalog;
use crate::scan::{ScanOptions, scan};
use crate::verify::{Platform, verify};
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

pub const SUPPORTED_VERSIONS: &[&str] = &["2026-07-28", "2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const LATEST_LEGACY: &str = "2025-11-25";
const MAX_MESSAGE_BYTES: usize = 4 * 1024 * 1024;
const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const INSTRUCTIONS: &str = "FlutterReady checks a Flutter app's dependencies for the 2026-2027 migrations \
(16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui). Start with ready_scan on the app \
folder, follow ready_plan step by step, use ready_explain for any rule id, and finish only when \
ready_verify_build passes for android (and ios on macOS). Never disable tests or checks to make a build pass.";

fn server_info() -> Value {
    json!({"name": "flutterready", "title": "FlutterReady", "version": crate::TOOL_VERSION})
}

fn tools() -> Value {
    let path = json!({"type": "string", "description": "Absolute path of the Flutter app (folder with pubspec.yaml and pubspec.lock)."});
    json!([
        {
            "name": "ready_check_package",
            "title": "Check a pub.dev package",
            "description": "Downloads a published package from pub.dev (latest or a given version) and reports its readiness for each migration.",
            "inputSchema": {"type": "object", "properties": {
                "name": {"type": "string", "description": "Package name, for example camera_android."},
                "version": {"type": "string", "description": "Exact version. Omit for the latest."}
            }, "required": ["name"], "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "ready_explain",
            "title": "Explain a rule",
            "description": "Explains a FlutterReady rule id (for example AGP9-KGP-APPLIED): what it means, how to fix it and the official guide. Without rule_id, lists all rules.",
            "inputSchema": {"type": "object", "properties": {"rule_id": {"type": "string"}}, "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
        },
        {
            "name": "ready_plan",
            "title": "Migration plan",
            "description": "Ordered migration plan for the app, with commands: upgrade Flutter (kind flutter), upgrade the packages whose newer version fixes something (kind upgrade, with an `upgrades` list of package, from, to, fixes, still_open, via), then one migration at a time (kind migration). Follow the steps in order.",
            "inputSchema": {"type": "object", "properties": {
                "project_path": path,
                "online": {"type": "boolean", "description": "Check pub.dev for newer versions that fix blockers.", "default": true}
            }, "required": ["project_path"], "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "ready_scan",
            "title": "Scan a Flutter app",
            "description": "Reads pubspec.lock (transitive dependencies included) and the packages in the local pub cache, and reports per package and per migration: ready, warning or blocker, with file and line evidence.",
            "inputSchema": {"type": "object", "properties": {
                "project_path": path,
                "online": {"type": "boolean", "description": "Check pub.dev for newer versions of packages that are not ready.", "default": false},
                "include_dev": {"type": "boolean", "default": false, "description": "Also report packages that do not ship (dev dependencies) and packages pinned by the Flutter SDK (for example leak_tracker_flutter_testing through flutter_test)."}
            }, "required": ["project_path"], "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": true}
        },
        {
            "name": "ready_verify_build",
            "title": "Verify with a real build",
            "description": "Runs `flutter build apk --debug` (android) or `flutter build ios --no-codesign --debug` (ios, macOS only) in the project and returns success, the last output lines and the FlutterReady rules matching known errors. Can take several minutes.",
            "inputSchema": {"type": "object", "properties": {
                "project_path": path,
                "platform": {"type": "string", "enum": ["android", "ios"]},
                "timeout_minutes": {"type": "integer", "minimum": 1, "maximum": 120, "default": 30}
            }, "required": ["project_path", "platform"], "additionalProperties": false},
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false}
        }
    ])
}

/// A compact, agent-friendly view of a scan.
pub fn compact(r: &ScanReport) -> Value {
    let pkg = |p: &crate::model::PackageReport| {
        let summary: serde_json::Map<String, Value> = Migration::ALL
            .iter()
            .filter(|m| p.status(**m) != Status::NotApplicable)
            .map(|m| (m.id().to_string(), json!(p.status(*m))))
            .collect();
        let findings: Vec<Value> = p
            .findings
            .iter()
            .filter(|f| f.status >= Status::Unknown)
            .map(|f| json!({"rule": f.rule, "status": f.status, "title": f.title, "evidence": f.evidence.iter().take(3).collect::<Vec<_>>()}))
            .collect();
        let mut v = json!({"name": p.name, "version": p.version, "dependency": p.dependency, "summary": summary,
               "findings": findings, "latest": p.latest, "error": p.error, "root": p.root});
        if !p.via.is_empty() {
            v["via"] = json!(p.via);
        }
        v
    };
    let packages: Vec<Value> = r
        .packages
        .iter()
        .filter(|p| p.worst() >= Status::Unknown || p.error.is_some() || !p.native_platforms.is_empty())
        .map(pkg)
        .collect();
    // `next_step` is the first plan step, so an agent knows where to start
    // without reading the whole plan.
    json!({"schema_version": r.schema_version, "project": r.project, "app": pkg(&r.app), "packages": packages,
           "totals": r.totals, "next_step": r.plan.first(), "plan": r.plan, "notes": r.notes})
}

fn text_result(text: String, structured: Option<Value>, is_error: bool) -> Value {
    let mut v = json!({"content": [{"type": "text", "text": text}], "isError": is_error});
    if let Some(s) = structured {
        v["structuredContent"] = s;
    }
    v
}

fn arg_str<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(Value::as_str)
}

fn arg_bool(args: &Value, key: &str, default: bool) -> bool {
    args.get(key).and_then(Value::as_bool).unwrap_or(default)
}

pub fn call_tool(name: &str, args: &Value) -> Value {
    match name {
        "ready_scan" | "ready_plan" => {
            let Some(path) = arg_str(args, "project_path") else {
                return text_result("project_path is required".into(), None, true);
            };
            let opts = ScanOptions {
                project: PathBuf::from(path),
                include_dev: arg_bool(args, "include_dev", false),
                online: arg_bool(args, "online", name == "ready_plan"),
                cache_dir: crate::pubdev::default_cache_dir(),
                ..Default::default()
            };
            match scan(&opts) {
                Ok(r) if name == "ready_scan" => text_result(crate::render::markdown(&r), Some(compact(&r)), false),
                Ok(r) => {
                    let mut md = String::from("## Migration plan\n\n");
                    for s in &r.plan {
                        md.push_str(&format!(
                            "{}. [{}] {}\n",
                            s.order,
                            s.migration.map_or("Flutter", |m| m.short()),
                            s.title
                        ));
                        if !s.packages.is_empty() {
                            md.push_str(&format!("   packages: {}\n", s.packages.join(", ")));
                        }
                        for c in &s.commands {
                            md.push_str(&format!("   $ {c}\n"));
                        }
                        if !s.detail.is_empty() {
                            md.push_str(&format!("   {}\n", s.detail));
                        }
                    }
                    text_result(md, Some(json!({"plan": r.plan, "notes": r.notes})), false)
                }
                Err(e) => text_result(format!("scan failed: {e:#}"), None, true),
            }
        }
        "ready_explain" => match arg_str(args, "rule_id") {
            None => {
                let list: Vec<Value> = catalog::RULES
                    .iter()
                    .map(|r| json!({"id": r.id, "migration": r.migration, "status": r.status, "summary": r.summary}))
                    .collect();
                text_result(
                    serde_json::to_string_pretty(&list).unwrap_or_default(),
                    Some(json!({"rules": list})),
                    false,
                )
            }
            Some(id) => match catalog::find(id) {
                Some(doc) => text_result(
                    format!(
                        "{} ({}, {})\n\n{}\n\nFix: {}\n\nGuide: {}",
                        doc.id,
                        doc.migration.title(),
                        doc.status,
                        doc.summary,
                        doc.fix,
                        doc.docs
                    ),
                    Some(json!(doc)),
                    false,
                ),
                None => text_result(
                    format!("unknown rule {id:?}; call ready_explain without rule_id to list rules"),
                    None,
                    true,
                ),
            },
        },
        "ready_check_package" => {
            let Some(pkg) = arg_str(args, "name") else {
                return text_result("name is required".into(), None, true);
            };
            let client = match crate::pubdev::Client::new(None, crate::pubdev::default_cache_dir()) {
                Ok(c) => c,
                Err(e) => return text_result(format!("{e:#}"), None, true),
            };
            match client.analyze_version(pkg, arg_str(args, "version")) {
                Ok(r) => {
                    let mut t = format!("{} {}\n", r.name, r.version);
                    for m in Migration::ALL {
                        t.push_str(&format!("- {}: {}\n", m.title(), r.status(m)));
                    }
                    for f in r.findings.iter().filter(|f| f.status > Status::Ready) {
                        t.push_str(&format!("  {} {}: {}\n", f.status, f.rule, f.title));
                    }
                    text_result(t, Some(json!(r)), false)
                }
                Err(e) => text_result(format!("{e:#}"), None, true),
            }
        }
        "ready_verify_build" => {
            let (Some(path), Some(platform)) =
                (arg_str(args, "project_path"), arg_str(args, "platform").and_then(Platform::parse))
            else {
                return text_result("project_path and platform (android|ios) are required".into(), None, true);
            };
            let minutes = args.get("timeout_minutes").and_then(Value::as_u64).unwrap_or(30).clamp(1, 120);
            match verify(std::path::Path::new(path), platform, Duration::from_secs(minutes * 60), None) {
                Ok(r) => {
                    let head = if r.success {
                        "BUILD OK".to_string()
                    } else if r.timed_out {
                        "BUILD TIMED OUT".into()
                    } else {
                        "BUILD FAILED".into()
                    };
                    let mut t = format!("{head}: {} ({} s)\n", r.command, r.duration_secs);
                    for d in &r.diagnoses {
                        t.push_str(&format!("matches {}: {}\n", d.rule, d.line));
                    }
                    let tail_start = r.tail.len().saturating_sub(60);
                    t.push_str("\n--- last output lines ---\n");
                    t.push_str(&r.tail[tail_start..].join("\n"));
                    text_result(t, Some(json!(r)), !r.success)
                }
                Err(e) => text_result(format!("{e:#}"), None, true),
            }
        }
        _ => text_result(format!("unknown tool {name:?}"), None, true),
    }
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
        "tools/list" => json!({"tools": tools(), "ttlMs": 3_600_000, "cacheScope": "public"}),
        "tools/call" => {
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return Some(error(&id, -32602, "missing tool name", None));
            };
            let args = params.get("arguments").cloned().unwrap_or(json!({}));
            if !args.is_object() {
                return Some(error(&id, -32602, "arguments must be an object", None));
            }
            if !tools().as_array().is_some_and(|t| t.iter().any(|x| x["name"] == name)) {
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

use std::io::Read;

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
            vec!["ready_check_package", "ready_explain", "ready_plan", "ready_scan", "ready_verify_build"]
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
