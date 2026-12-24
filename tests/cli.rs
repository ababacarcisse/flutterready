//! End-to-end tests of the `ready` binary on realistic fixtures.

use serde_json::Value;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ready"));
    // Keep tests hermetic: no network cache shared with the user.
    c.env("FLUTTERREADY_CACHE", std::env::temp_dir().join("flutterready-test-cache"));
    c.env("NO_COLOR", "1");
    // The installed Flutter version must come from the fixtures only.
    c.env_remove("FLUTTER_ROOT");
    c
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

fn scan_json(extra: &[&str]) -> Value {
    let out = bin()
        .args(["scan", "--format", "json", "--pub-cache"])
        .arg(fixtures().join("pub_cache"))
        .args(extra)
        .arg(fixtures().join("legacy_app"))
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn pkg<'a>(r: &'a Value, name: &str) -> &'a Value {
    r["packages"].as_array().unwrap().iter().find(|p| p["name"] == name).unwrap_or_else(|| panic!("{name} missing"))
}

fn rules(p: &Value) -> Vec<String> {
    p["findings"].as_array().unwrap().iter().map(|f| f["rule"].as_str().unwrap().to_string()).collect()
}

#[test]
fn legacy_app_statuses() {
    let r = scan_json(&[]);
    // App-level findings.
    assert_eq!(r["project"]["agp_version"], "8.3.2");
    assert_eq!(r["project"]["ios_deployment_target"], "12.0");
    let app = rules(&r["app"]);
    for rule in ["APP-KGP-APPLIED", "APP-AGP-BELOW-8-5-1", "APP-AGP-BELOW-9", "MUI-LEGACY-IMPORT"] {
        assert!(app.contains(&rule.to_string()), "app missing {rule}: {app:?}");
    }

    let camera = pkg(&r, "camera_legacy");
    assert_eq!(camera["summary"]["agp9"], "blocker");
    assert_eq!(camera["summary"]["swift_pm"], "blocker");
    assert_eq!(camera["summary"]["page_size_16k"], "ready");
    assert_eq!(rules(camera), vec!["16K-READY", "AGP9-KGP-APPLIED", "SPM-MISSING"]);

    let share = pkg(&r, "share_modern");
    assert_eq!(share["summary"]["agp9"], "ready");
    assert_eq!(share["summary"]["material_ui"], "ready");
    assert!(rules(share).contains(&"SPM-MIN-ABOVE-APP".to_string()));

    let scanner = pkg(&r, "scanner_sdk");
    assert_eq!(scanner["summary"]["page_size_16k"], "blocker");
    let ev = &scanner["findings"][0]["evidence"];
    assert_eq!(ev.as_array().unwrap().len(), 1, "only the unaligned arm64 library: {ev}");

    let old = rules(pkg(&r, "old_vibration"));
    for rule in [
        "AGP9-KGP-APPLIED",
        "AGP9-NAMESPACE-MISSING",
        "AGP9-OLD-VARIANT-API",
        "SPM-NO-FLUTTERFRAMEWORK",
        "SPM-MIN-ABOVE-APP",
    ] {
        assert!(old.contains(&rule.to_string()), "old_vibration missing {rule}: {old:?}");
    }

    assert_eq!(pkg(&r, "forked_plugin")["summary"]["agp9"], "warning");
    assert_eq!(pkg(&r, "forked_plugin")["source"], "git");
    assert_eq!(pkg(&r, "local_tools")["summary"]["page_size_16k"], "warning");
    assert_eq!(pkg(&r, "fancy_widgets")["summary"]["material_ui"], "warning");
    assert_eq!(pkg(&r, "url_opener")["summary"]["agp9"], "not_applicable");
    assert_eq!(pkg(&r, "url_opener_android")["summary"]["agp9"], "ready");
    assert!(pkg(&r, "vanished_pkg")["error"].as_str().unwrap().contains("not found"));
    // Dev dependencies and SDK packages are skipped.
    assert!(r["packages"].as_array().unwrap().iter().all(|p| p["name"] != "lint_helper" && p["name"] != "flutter"));
    // No SDK can be found for this fixture: the plan starts with a
    // non-blocking Flutter version check, then 16 KB.
    assert!(r["project"]["flutter_version"].is_null());
    assert!(r["plan"][0]["migration"].is_null());
    assert_eq!(r["plan"][0]["title"], "Check that Flutter is 3.50.2 or later");
    assert_eq!(r["plan"][0]["blocking"], false);
    assert_eq!(r["plan"][1]["migration"], "page_size_16k");
}

#[test]
fn index_turns_blockers_into_upgrades() {
    let index = fixtures().join("index.json");
    let r = scan_json(&["--index", index.to_str().unwrap()]);
    assert_eq!(pkg(&r, "camera_legacy")["latest"]["version"], "0.11.2");
    let plan = r["plan"].as_array().unwrap();
    let upgrade = plan
        .iter()
        .find(|s| s["migration"] == "agp9" && s["title"].as_str().unwrap().starts_with("Upgrade"))
        .expect("an upgrade step for AGP 9");
    assert_eq!(upgrade["packages"], serde_json::json!(["camera_legacy"]));
    assert!(upgrade["commands"][0].as_str().unwrap().contains("--major-versions camera_legacy"));
    // scanner_sdk's latest is the same version: it stays a blocker with no upgrade.
    let stuck = plan
        .iter()
        .find(|s| s["migration"] == "page_size_16k" && s["packages"] == serde_json::json!(["scanner_sdk"]))
        .unwrap();
    assert!(stuck["title"].as_str().unwrap().contains("no ready version"));
}

#[test]
fn include_dev_adds_dev_dependencies() {
    let r = scan_json(&["--include-dev"]);
    assert_eq!(pkg(&r, "lint_helper")["summary"]["material_ui"], "warning");
}

#[test]
fn fail_on_blocker_exit_code() {
    let st = bin()
        .args(["scan", "--fail-on", "blocker", "--pub-cache"])
        .arg(fixtures().join("pub_cache"))
        .arg(fixtures().join("legacy_app"))
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert_eq!(st.code(), Some(1));
}

#[test]
fn text_and_markdown_render() {
    for fmt in ["text", "markdown"] {
        let out = bin()
            .args(["scan", "--format", fmt, "--pub-cache"])
            .arg(fixtures().join("pub_cache"))
            .arg(fixtures().join("legacy_app"))
            .output()
            .unwrap();
        let s = String::from_utf8(out.stdout).unwrap();
        assert!(s.contains("camera_legacy"), "{fmt}: {s}");
        assert!(!s.contains('\x1b'), "{fmt} output has escape codes");
    }
}

#[test]
fn package_config_takes_precedence() {
    // Copy the app to a temp dir with a package_config.json pointing at a
    // relocated cache: the scanner must use it instead of the pub cache layout.
    let tmp = tempfile::tempdir().unwrap();
    let app = tmp.path().join("app");
    copy_dir(&fixtures().join("legacy_app"), &app);
    let moved = tmp.path().join("elsewhere/camera");
    copy_dir(&fixtures().join("pub_cache/hosted/pub.dev/camera_legacy-0.10.5+9"), &moved);
    std::fs::create_dir_all(app.join(".dart_tool")).unwrap();
    // A file URI as pub writes it: file:///home/... or file:///C:/Users/...
    let path = moved.display().to_string().replace('\\', "/").replace(' ', "%20");
    let uri = if path.starts_with('/') { format!("file://{path}") } else { format!("file:///{path}") };
    std::fs::write(
        app.join(".dart_tool/package_config.json"),
        format!(
            r#"{{"configVersion":2,"packages":[{{"name":"camera_legacy","rootUri":"{uri}","packageUri":"lib/"}}]}}"#
        ),
    )
    .unwrap();
    let empty_cache = tmp.path().join("empty_cache");
    std::fs::create_dir_all(&empty_cache).unwrap();
    let out = bin().args(["scan", "--format", "json", "--pub-cache"]).arg(&empty_cache).arg(&app).output().unwrap();
    let r: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(pkg(&r, "camera_legacy")["summary"]["agp9"], "blocker");
    assert!(pkg(&r, "share_modern")["error"].is_string());
}

#[test]
fn errors_are_reported_cleanly() {
    let out = bin().args(["scan", "/definitely/not/a/project"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).starts_with("error:"));
    let out = bin().args(["explain", "NOPE"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let out = bin().args(["explain", "16k-unaligned-so"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).contains("2**14"));
}

#[test]
fn mcp_stdio_session() {
    let mut child = bin().arg("mcp").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut send = move |v: Value| {
        writeln!(stdin, "{v}").unwrap();
        stdin.flush().unwrap();
    };
    let mut recv = || {
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        serde_json::from_str::<Value>(&line).unwrap()
    };
    send(
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"test","version":"0"}}}),
    );
    assert_eq!(recv()["result"]["serverInfo"]["name"], "flutterready");
    send(serde_json::json!({"jsonrpc":"2.0","method":"notifications/initialized"}));
    send(
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"ready_scan","arguments":{"project_path": fixtures().join("legacy_app")}}}),
    );
    let r = recv();
    // The MCP scan uses the real pub cache, so it may not find the fixture
    // packages; it must still succeed and report the app's own findings.
    assert_eq!(r["result"]["isError"], false, "{r}");
    let app_rules: Vec<&str> = r["result"]["structuredContent"]["app"]["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["rule"].as_str().unwrap())
        .collect();
    assert!(app_rules.contains(&"APP-KGP-APPLIED"));
    send(Value::String("not json-rpc".into()));
    send(serde_json::json!({"jsonrpc":"2.0","id":3,"method":"ping"}));
    assert_eq!(recv()["id"], 3);
    drop(send);
    let _ = child.wait();
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), dest).unwrap();
        }
    }
}
