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

/// Scans the sama_like fixture, modeled on a real app (Flutter 3.38.4, AGP
/// 8.11.1, flutter_test as the only dev dependency).
fn scan_sama(extra: &[&str]) -> Value {
    let out = bin()
        .args(["scan", "--format", "json", "--pub-cache"])
        .arg(fixtures().join("sama_like_cache"))
        .args(extra)
        .arg(fixtures().join("sama_like"))
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    serde_json::from_slice(&out.stdout).unwrap()
}

fn has_pkg(r: &Value, name: &str) -> bool {
    r["packages"].as_array().unwrap().iter().any(|p| p["name"] == name)
}

fn finding<'a>(p: &'a Value, rule: &str) -> &'a Value {
    p["findings"].as_array().unwrap().iter().find(|f| f["rule"] == rule).unwrap_or_else(|| panic!("{rule} missing"))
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
    for rule in ["APP-KGP-APPLIED", "APP-AGP-BELOW-8-5-1", "APP-AGP-BELOW-FLUTTER-MIN", "MUI-LEGACY-IMPORT"] {
        assert!(app.contains(&rule.to_string()), "app missing {rule}: {app:?}");
    }

    let camera = pkg(&r, "camera_legacy");
    assert_eq!(camera["summary"]["agp9"], "blocker");
    assert_eq!(camera["summary"]["swift_pm"], "blocker");
    assert_eq!(camera["summary"]["page_size_16k"], "ready");
    // Podspec only, no Swift or Objective-C source: UIScene cannot be judged.
    assert_eq!(camera["summary"]["uiscene"], "unknown");
    assert_eq!(rules(camera), vec!["16K-READY", "AGP9-KGP-APPLIED", "SPM-MISSING", "UISCENE-NO-SOURCES"]);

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
    // non-blocking Flutter version check, then the Android build tools that
    // Flutter 3.50 requires (before any Android build step), then 16 KB.
    assert!(r["project"]["flutter_version"].is_null());
    assert!(r["plan"][0]["migration"].is_null());
    assert_eq!(r["plan"][0]["title"], "Check that Flutter is 3.50.2 or later");
    assert_eq!(r["plan"][0]["blocking"], false);
    assert_eq!(r["plan"][1]["migration"], "agp9");
    assert!(r["plan"][1]["title"].as_str().unwrap().starts_with("Move the app to AGP 9.3.1, Gradle 9.5.0"));
    assert_eq!(r["plan"][1]["blocking"], true);
    assert_eq!(r["plan"][2]["migration"], "page_size_16k");
}

#[test]
fn index_turns_blockers_into_upgrades() {
    let index = fixtures().join("index.json");
    let r = scan_json(&["--index", index.to_str().unwrap()]);
    assert_eq!(pkg(&r, "camera_legacy")["latest"]["version"], "0.11.2");
    let plan = r["plan"].as_array().unwrap();
    let upgrade = plan.iter().find(|s| s["kind"] == "upgrade").expect("an upgrade step");
    assert_eq!(upgrade["order"], 2, "right after the Flutter step");
    let cam = upgrade["upgrades"].as_array().unwrap().iter().find(|u| u["package"] == "camera_legacy").unwrap();
    assert_eq!(cam["to"], "0.11.2");
    assert!(cam["fixes"].as_array().unwrap().contains(&serde_json::json!("agp9")), "{cam}");
    assert!(upgrade["commands"].as_array().unwrap().iter().any(|c| c.as_str().unwrap().contains("--dry-run")));
    // scanner_sdk's latest is the same version: it stays a blocker with no upgrade.
    let stuck = plan
        .iter()
        .find(|s| s["migration"] == "page_size_16k" && s["packages"] == serde_json::json!(["scanner_sdk"]))
        .unwrap();
    assert!(stuck["title"].as_str().unwrap().contains("no ready version"));
}

#[test]
fn sama_like_project_facts_and_flutter_step() {
    let r = scan_sama(&[]);
    let path = r["project"]["path"].as_str().unwrap();
    assert!(!path.starts_with(r"\\?\"), "verbatim Windows path: {path}");
    assert!(!r["app"]["root"].as_str().unwrap().starts_with(r"\\?\"));
    assert_eq!(r["project"]["flutter_version"], "3.38.4");
    assert_eq!(r["project"]["agp_version"], "8.11.1");
    assert_eq!(r["project"]["ios_deployment_target"], "13.0");

    let first = &r["plan"][0];
    assert!(first["migration"].is_null(), "{first}");
    assert_eq!(first["title"], "Upgrade Flutter to 3.50.2 or later");
    assert_eq!(first["commands"], serde_json::json!(["flutter upgrade"]));
    assert!(first["detail"].as_str().unwrap().contains("Flutter 3.38.4 is installed"));
    assert!(first["detail"].as_str().unwrap().contains("3.50.2"));

    // AGP 8.11.1 aligns native libraries: no AGP 8.5.1 step. Flutter 3.50
    // needs AGP 9.1.1+, Gradle 9.3.1+ and KGP 2.4.10+; the app's
    // kotlin-android remains.
    assert_eq!(r["project"]["gradle_version"], "8.12");
    assert_eq!(r["project"]["kgp_version"], "2.2.20");
    let app = rules(&r["app"]);
    assert!(!app.contains(&"APP-AGP-BELOW-8-5-1".to_string()), "{app:?}");
    assert!(app.contains(&"APP-KGP-APPLIED".to_string()));
    for rule in ["APP-AGP-BELOW-FLUTTER-MIN", "APP-GRADLE-BELOW-FLUTTER-MIN", "APP-KGP-BELOW-FLUTTER-MIN"] {
        assert!(app.contains(&rule.to_string()), "app missing {rule}: {app:?}");
    }
    let tools = r["plan"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["title"].as_str().unwrap().starts_with("Move the app to AGP 9.3.1, Gradle 9.5.0"))
        .expect("Android tools step");
    assert_eq!(tools["blocking"], true);
    assert!(first["detail"].as_str().unwrap().contains("needs AGP 9.1.1+ and Gradle 9.3.1+"), "{first}");

    // Imports and exports are counted in their own files.
    let import = finding(&r["app"], "MUI-LEGACY-IMPORT");
    assert_eq!(import["title"], "Imports Material/Cupertino from the SDK (5 imports in 4 files)");
    assert_eq!(import["evidence"].as_array().unwrap().len(), 3);
    let export = finding(&r["app"], "MUI-LEGACY-EXPORT");
    assert_eq!(export["title"], "Re-exports Material/Cupertino from the SDK (2 exports in 2 files)");

    let tts = pkg(&r, "tts_like");
    assert_eq!(tts["summary"]["agp9"], "blocker");
    assert_eq!(tts["summary"]["swift_pm"], "blocker");
    assert_eq!(pkg(&r, "widgets_like")["summary"]["material_ui"], "warning");
    assert_eq!(pkg(&r, "meta")["dependency"], "transitive");
}

#[test]
fn sama_like_dev_only_packages() {
    let r = scan_sama(&[]);
    // leak_tracker_flutter_testing comes only through flutter_test.
    assert!(!has_pkg(&r, "leak_tracker_flutter_testing"));
    assert!(!has_pkg(&r, "flutter_test") && !has_pkg(&r, "flutter"));
    let notes: Vec<&str> = r["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert!(
        notes.iter().any(|n| n.starts_with("1 package used only by dev dependencies") && n.contains("--include-dev")),
        "{notes:?}"
    );
    assert!(!notes.iter().any(|n| n.starts_with("Dev-only detection was skipped")), "{notes:?}");

    let r = scan_sama(&["--include-dev"]);
    let leak = pkg(&r, "leak_tracker_flutter_testing");
    assert_eq!(leak["dependency"], "dev_only");
    assert_eq!(leak["summary"]["material_ui"], "warning");
    assert_eq!(pkg(&r, "widgets_like")["dependency"], "direct_main");
    assert_eq!(pkg(&r, "meta")["dependency"], "transitive");
    assert!(!r["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("--include-dev shows")));
}

#[test]
fn sama_like_latest_with_nothing_to_report_is_an_upgrade() {
    let index = fixtures().join("sama_like_index.json");
    let r = scan_sama(&["--index", index.to_str().unwrap()]);
    let widgets = pkg(&r, "widgets_like");
    assert_eq!(widgets["latest"]["version"], "1.0.5");
    assert_eq!(widgets["latest"]["summary"]["material_ui"], "not_applicable");
    let plan = r["plan"].as_array().unwrap();
    let upgrade = plan.iter().find(|s| s["kind"] == "upgrade").expect("an upgrade step");
    assert_eq!(upgrade["packages"], serde_json::json!(["widgets_like"]));
    assert_eq!(upgrade["upgrades"][0]["from"], "1.0.4");
    assert_eq!(upgrade["upgrades"][0]["to"], "1.0.5");
    assert_eq!(upgrade["upgrades"][0]["fixes"], serde_json::json!(["material_ui"]));
    assert!(!plan.iter().any(|s| s["migration"] == "material_ui"
        && s["packages"].as_array().is_some_and(|p| p.iter().any(|n| n == "widgets_like"))
        && s["title"].as_str().unwrap().contains("no ready version")));
}

#[test]
fn legacy_app_skips_dev_only_detection_without_package_config() {
    // No package_config.json: the flutter SDK package cannot be read, so
    // nothing is called dev-only, and a note says why.
    let r = scan_json(&[]);
    let notes: Vec<&str> = r["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert!(
        notes.iter().any(|n| n.starts_with("Dev-only detection was skipped") && n.contains("flutter")),
        "{notes:?}"
    );
    assert!(r["packages"].as_array().unwrap().iter().all(|p| p["dependency"] != "dev_only"));
    assert_eq!(pkg(&r, "meta")["dependency"], "transitive");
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

/// Copies a fixture directory tree (files only, no symlinks).
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

#[test]
fn packages_pinned_by_the_flutter_sdk_are_left_out() {
    // Like flutter_riverpod 3.x, widgets_like lists flutter_test under
    // `dependencies`: leak_tracker_flutter_testing then ships, but only
    // through an SDK package that pins its version.
    let tmp = tempfile::tempdir().unwrap();
    for dir in ["sama_like", "sama_like_sdk", "sama_like_cache"] {
        copy_tree(&fixtures().join(dir), &tmp.path().join(dir));
    }
    let pubspec = tmp.path().join("sama_like_cache/hosted/pub.dev/widgets_like-1.0.4/pubspec.yaml");
    let text = std::fs::read_to_string(&pubspec).unwrap();
    std::fs::write(&pubspec, text.replace("  meta: ^1.15.0", "  meta: ^1.15.0\n  flutter_test:\n    sdk: flutter"))
        .unwrap();
    let run = |extra: &[&str]| -> Value {
        let out = bin()
            .args(["scan", "--format", "json", "--pub-cache"])
            .arg(tmp.path().join("sama_like_cache"))
            .args(extra)
            .arg(tmp.path().join("sama_like"))
            .output()
            .unwrap();
        assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
        serde_json::from_slice(&out.stdout).unwrap()
    };
    let r = run(&[]);
    assert!(!has_pkg(&r, "leak_tracker_flutter_testing"));
    let notes: Vec<&str> = r["notes"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    let note = notes.iter().find(|n| n.starts_with("1 package comes with the Flutter SDK")).expect("a note");
    assert!(
        note.contains("leak_tracker_flutter_testing (through flutter_test, which widgets_like depends on) has material_ui findings"),
        "{note}"
    );
    // meta ships through widgets_like itself, so it is an ordinary transitive package.
    assert_eq!(pkg(&r, "meta")["dependency"], "transitive");
    assert_eq!(pkg(&r, "meta")["via"], serde_json::json!(["widgets_like"]));

    let r = run(&["--include-dev"]);
    assert_eq!(pkg(&r, "leak_tracker_flutter_testing")["dependency"], "with_flutter");
}

#[test]
fn badge_prints_snippets() {
    let out = bin().args(["badge", "url_launcher"]).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "Markdown (README.md on GitHub and pub.dev):\n\
         [![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)\n\
         \n\
         HTML:\n\
         <a href=\"https://ababacarcisse.github.io/flutterready/packages/url_launcher.html\"><img src=\"https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg\" alt=\"FlutterReady status of url_launcher\"></a>\n\
         \n\
         Badge image: https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg\n\
         Report page: https://ababacarcisse.github.io/flutterready/packages/url_launcher.html\n\
         \n\
         The badge is rebuilt every night for the plugins in the public index.\n\
         Not in it yet? Add `url_launcher` to data/extra-packages.txt in a pull request:\n\
         https://github.com/ababacarcisse/flutterready/blob/main/data/extra-packages.txt\n"
    );

    let out = bin()
        .args(["badge", "camera", "--format", "markdown", "--index-url", "https://me.github.io/fr/"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "[![FlutterReady](https://me.github.io/fr/badges/camera.svg)](https://me.github.io/fr/packages/camera.html)\n"
    );

    let out = bin().args(["badge", "camera", "--format", "json"]).output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["badge_url"], "https://ababacarcisse.github.io/flutterready/badges/camera.svg");
    assert_eq!(v["page_url"], "https://ababacarcisse.github.io/flutterready/packages/camera.html");
}

#[test]
fn badge_refuses_bad_names_and_urls() {
    for bad in ["Camera", "camera-android", "1camera", "camera@0.11.0", "class", "../x"] {
        let out = bin().args(["badge", bad]).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{bad}");
        assert!(out.stdout.is_empty(), "{bad}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with("error:") && (err.contains("pub package name") || err.contains("without a version")),
            "{err}"
        );
    }
    let out = bin().args(["badge", "camera", "--index-url", "http://me.github.io"]).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn report_prints_the_issue_and_sends_nothing() {
    let args = [
        "report",
        "--kind",
        "false-positive",
        "--rule",
        "UISCENE-APP-DELEGATE-ONLY",
        "--package",
        "uni_links",
        "--package-version",
        "0.5.1",
        "--summary",
        "Reported as app-delegate-only but it adds a scene delegate",
        "--by",
        "agent",
    ];
    let out = bin().args(args).output().unwrap();
    assert!(out.status.success(), "stderr: {}", String::from_utf8_lossy(&out.stderr));
    let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    let os_url = os.replace(' ', "%20");
    let version = env!("CARGO_PKG_VERSION");
    let rules = flutterready::RULES_VERSION;
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!(
            "Title:  False positive (UISCENE-APP-DELEGATE-ONLY, uni_links 0.5.1): Reported as app-delegate-only but it adds a scene delegate\n\
             Labels: agent-report, bug\n\
             Form:   agent-bug.yml\n\
             \n\
             Body:\n\
             \n\
             ### FlutterReady version\n\n{version}\n\n\
             ### Rules version\n\n{rules}\n\n\
             ### OS and architecture\n\n{os}\n\n\
             ### Kind\n\nfalse-positive\n\n\
             ### Rule id\n\nUISCENE-APP-DELEGATE-ONLY\n\n\
             ### Package\n\nuni_links\n\n\
             ### Package version\n\n0.5.1\n\n\
             ### Summary\n\nReported as app-delegate-only but it adds a scene delegate\n\n\
             ### Reported by\n\nan AI agent\n\n\
             <sub>Prepared with `ready report`.</sub>\n\
             \n\
             1. Search existing issues first; if one matches, add to it instead:\n   \
             https://github.com/ababacarcisse/flutterready/issues?q=is%3Aissue%20UISCENE-APP-DELEGATE-ONLY\n\
             2. Read the report. If you agree to make it public, open this link: it fills the form on GitHub.\n   \
             Nothing is sent until you submit the form there.\n   \
             https://github.com/ababacarcisse/flutterready/issues/new?template=agent-bug.yml\
             &title=False%20positive%20%28UISCENE-APP-DELEGATE-ONLY%2C%20uni_links%200.5.1%29%3A%20Reported%20as%20app-delegate-only%20but%20it%20adds%20a%20scene%20delegate\
             &labels=agent-report%2Cbug&version={version}&rules-version={rules}&os={os_url}&kind=false-positive\
             &rule=UISCENE-APP-DELEGATE-ONLY&package=uni_links&package-version=0.5.1\
             &summary=Reported%20as%20app-delegate-only%20but%20it%20adds%20a%20scene%20delegate&reported-by=an%20AI%20agent\n\
             \n\
             FlutterReady never posts anything itself.\n"
        )
    );

    let out = bin().args(args).args(["--format", "url"]).output().unwrap();
    let url = String::from_utf8(out.stdout).unwrap();
    assert!(url.starts_with("https://github.com/ababacarcisse/flutterready/issues/new?template=agent-bug.yml&"));
    assert_eq!(url.lines().count(), 1);

    let out = bin().args(args).args(["--format", "json"]).output().unwrap();
    let v: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["labels"], serde_json::json!(["agent-report", "bug"]));
    assert_eq!(v["url_complete"], true);

    let out = bin()
        .args([
            "report",
            "--kind",
            "suggestion",
            "--summary",
            "Mail me@example.com about /home/me/app",
            "--format",
            "markdown",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let body = String::from_utf8(out.stdout).unwrap();
    assert!(body.contains("### Summary\n\nMail [removed] about [removed]\n") && body.contains("a person"), "{body}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert!(err.contains("summary: an email address") && err.contains("summary: an absolute path"), "{err}");
}

#[test]
fn report_refuses_bad_input() {
    for extra in [
        &["--kind", "bug", "--summary", "s", "--rule", "NOT-A-RULE"][..],
        &["--kind", "bug", "--summary", "s", "--package", "Camera"],
        &["--kind", "bug", "--summary", "s", "--package", "camera", "--package-version", "latest"],
        &["--kind", "bug", "--summary", "two\nlines"],
        &["--kind", "false-positive", "--summary", "which rule?"],
        &["--kind", "rant", "--summary", "s"],
    ] {
        let out = bin().arg("report").args(extra).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{extra:?}");
        assert!(out.stdout.is_empty(), "{extra:?}");
    }
}
