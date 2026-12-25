//! The MCP tools: their definitions (`tools/list`) and what each call runs.
//! Every tool answers with a text block and, on success, structured JSON. The
//! JSON-RPC framing and version negotiation are in `mcp/mod.rs`.

use crate::model::{Migration, PlanStep, ScanReport, Status};
use crate::rules::catalog;
use crate::scan::{ScanOptions, scan};
use crate::verify::{Platform, verify};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

/// The tool definitions returned by `tools/list`, sorted by name.
pub(super) fn definitions() -> Value {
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
            "name": "ready_report",
            "title": "Prepare a feedback report",
            "description": "Prepares a GitHub issue for the FlutterReady project about a wrong result (false-positive), a problem it missed (missed), a crash or invalid output (bug), or an idea (suggestion). It sends nothing: it returns the title, labels, Markdown body and a URL that opens GitHub's form already filled in. Rules: never submit or open the URL without the user's explicit yes, after they have read the report; search existing issues first (search_url) and add to a matching one instead; one problem per report; give the rule id and the package version when there is one; put no private data in the text (no paths of the user's machine, app names, file contents, emails, tokens or secrets; a redaction pass masks what looks private and lists it in `removed`). Report a wrong status only when a real build or the official guide confirms it.",
            "inputSchema": {"type": "object", "properties": {
                "kind": {"type": "string", "enum": ["bug", "false-positive", "missed", "suggestion"]},
                "rule": {"type": "string", "description": "Rule id the report is about, for example UISCENE-APP-DELEGATE-ONLY. Required for false-positive."},
                "package": {"type": "string", "description": "pub.dev package name, without a version."},
                "package_version": {"type": "string", "description": "Version of that package, for example 0.5.1."},
                "summary": {"type": "string", "maxLength": crate::report::MAX_SUMMARY, "description": "One line: what is wrong, or the idea."},
                "details": {"type": "string", "maxLength": crate::report::MAX_DETAILS, "description": "What shows it: the plugin file and line, the build error, the official guide."},
                "expected": {"type": "string", "maxLength": crate::report::MAX_EXPECTED_ACTUAL, "description": "What the result should be."},
                "actual": {"type": "string", "maxLength": crate::report::MAX_EXPECTED_ACTUAL, "description": "What FlutterReady reported."}
            }, "required": ["kind", "summary"], "additionalProperties": false},
            "annotations": {"readOnlyHint": true, "openWorldHint": false}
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

/// Runs one tool and returns its MCP result: a text block for the model and,
/// when it succeeded, the same data as `structuredContent`.
pub fn call_tool(name: &str, args: &Value) -> Value {
    match name {
        "ready_scan" | "ready_plan" => scan_or_plan(name, args),
        "ready_explain" => explain(args),
        "ready_check_package" => check_package(args),
        "ready_verify_build" => verify_build(args),
        "ready_report" => report(args),
        _ => text_result(format!("unknown tool {name:?}"), None, true),
    }
}

/// `ready_scan` (Markdown report and compact JSON) or `ready_plan` (the steps
/// as a short list, online by default).
fn scan_or_plan(name: &str, args: &Value) -> Value {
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
        Ok(r) => text_result(plan_markdown(&r.plan), Some(json!({"plan": r.plan, "notes": r.notes})), false),
        Err(e) => text_result(format!("scan failed: {e:#}"), None, true),
    }
}

/// The plan as a numbered Markdown list, with packages, commands and detail.
fn plan_markdown(plan: &[PlanStep]) -> String {
    let mut md = String::from("## Migration plan\n\n");
    for s in plan {
        md.push_str(&format!("{}. [{}] {}\n", s.order, s.migration.map_or("Flutter", |m| m.short()), s.title));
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
    md
}

/// `ready_explain`: one rule, or the list of every rule.
fn explain(args: &Value) -> Value {
    match arg_str(args, "rule_id") {
        None => {
            let list: Vec<Value> = catalog::RULES
                .iter()
                .map(|r| json!({"id": r.id, "migration": r.migration, "status": r.status, "summary": r.summary}))
                .collect();
            text_result(serde_json::to_string_pretty(&list).unwrap_or_default(), Some(json!({"rules": list})), false)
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
    }
}

/// `ready_check_package`: downloads one package from pub.dev and analyses it.
fn check_package(args: &Value) -> Value {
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

/// `ready_report`: prepares a GitHub issue for the user to review. Nothing
/// is sent; the agent shows it and the user decides.
fn report(args: &Value) -> Value {
    use crate::report::{Env, Input, Kind, Reporter, build, next_step};
    let Some(kind) = arg_str(args, "kind").and_then(Kind::parse) else {
        return text_result("kind is required: bug, false-positive, missed or suggestion".into(), None, true);
    };
    let text = |key: &str| arg_str(args, key).map(str::to_string);
    let input = Input {
        kind: Some(kind),
        rule: text("rule"),
        package: text("package"),
        package_version: text("package_version"),
        summary: text("summary").unwrap_or_default(),
        details: text("details"),
        expected: text("expected"),
        actual: text("actual"),
        by: Reporter::Agent,
    };
    match build(&input, &Env::current()) {
        Ok(r) => {
            let next = next_step(&r);
            let mut t = format!("Title: {}\nLabels: {}\n\n{}\n", r.title, r.labels.join(", "), r.body);
            if !r.removed.is_empty() {
                t.push_str(&format!("Changed to keep private data out: {}\n", r.removed.join("; ")));
            }
            t.push_str(&format!("URL: {}\n\nNext step: {next}\n", r.url));
            let structured = json!({"title": r.title, "labels": r.labels, "body": r.body, "url": r.url,
                "url_complete": r.url_complete, "search_url": r.search_url, "removed": r.removed, "next_step": next});
            text_result(t, Some(structured), false)
        }
        Err(e) => text_result(format!("{e:#}"), None, true),
    }
}

/// `ready_verify_build`: runs a real build and reports the verdict, the
/// matched rules and the last 60 output lines.
fn verify_build(args: &Value) -> Value {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StepKind;

    #[test]
    fn definitions_are_sorted_and_closed() {
        let defs = definitions();
        let tools = defs.as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        for t in tools {
            assert_eq!(t["inputSchema"]["additionalProperties"], false, "{}", t["name"]);
        }
    }

    #[test]
    fn report_tool_prepares_an_issue_and_sends_nothing() {
        let r = call_tool(
            "ready_report",
            &json!({"kind": "false-positive", "rule": "uiscene-app-delegate-only", "package": "uni_links",
                    "package_version": "0.5.1", "summary": "Reported as app-delegate-only but it adds a scene delegate",
                    "details": "Seen in /Users/me/app with token ghp_abcdefghijklmnopqrstuvwxyz0123"}),
        );
        assert_eq!(r["isError"], false, "{r}");
        let s = &r["structuredContent"];
        assert_eq!(s["labels"], json!(["agent-report", "bug"]));
        assert!(
            s["title"].as_str().unwrap().starts_with("False positive (UISCENE-APP-DELEGATE-ONLY, uni_links 0.5.1)")
        );
        assert!(s["body"].as_str().unwrap().contains("### Reported by\n\nan AI agent"));
        assert!(
            s["url"]
                .as_str()
                .unwrap()
                .starts_with("https://github.com/ababacarcisse/flutterready/issues/new?template=agent-bug.yml&title=")
        );
        assert_eq!(s["removed"], json!(["details: an absolute path", "details: a token or key"]));
        let body = s["body"].as_str().unwrap();
        assert!(!body.contains("/Users/me") && !body.contains("ghp_"));
        let next = s["next_step"].as_str().unwrap();
        assert!(next.starts_with("Show this report to the user. If they agree, they open the URL (or paste the body) to create the issue. Search existing issues first: https://github.com/ababacarcisse/flutterready/issues?q="));
        for key in ["title", "labels", "body", "url", "removed", "next_step"] {
            assert!(!s[key].is_null(), "{key}");
        }
        // Bad input is a tool error that says what to fix.
        for args in [
            json!({"kind": "rant", "summary": "s"}),
            json!({"kind": "bug"}),
            json!({"kind": "bug", "summary": "s", "rule": "NOPE"}),
            json!({"kind": "bug", "summary": "s", "package": "Bad-Name"}),
            json!({"kind": "bug", "summary": "s", "package": "camera", "package_version": "latest"}),
        ] {
            assert_eq!(call_tool("ready_report", &args)["isError"], true, "{args}");
        }
    }

    #[test]
    fn report_schema_matches_the_inputs() {
        let defs = definitions();
        let t = defs.as_array().unwrap().iter().find(|t| t["name"] == "ready_report").unwrap();
        let props: Vec<&String> = t["inputSchema"]["properties"].as_object().unwrap().keys().collect();
        let mut want = vec!["actual", "details", "expected", "kind", "package", "package_version", "rule", "summary"];
        want.sort();
        let mut got: Vec<&str> = props.iter().map(|s| s.as_str()).collect();
        got.sort();
        assert_eq!(got, want);
        assert_eq!(t["inputSchema"]["required"], json!(["kind", "summary"]));
        assert_eq!(t["annotations"]["readOnlyHint"], true);
        let d = t["description"].as_str().unwrap();
        for must in [
            "never submit",
            "search existing issues first",
            "one problem per report",
            "rule id",
            "package version",
            "no private data",
        ] {
            assert!(d.to_lowercase().contains(must), "description lacks {must:?}");
        }
    }

    #[test]
    fn plan_markdown_lists_packages_commands_and_detail() {
        let step = PlanStep {
            order: 1,
            kind: StepKind::Migration,
            migration: Some(Migration::Agp9),
            title: "Move off kotlin-android".into(),
            packages: vec!["a".into(), "b".into()],
            commands: vec!["flutter pub upgrade".into()],
            detail: "Then build.".into(),
            blocking: true,
            upgrades: vec![],
        };
        assert_eq!(
            plan_markdown(&[step]),
            format!(
                "## Migration plan\n\n1. [{}] Move off kotlin-android\n   packages: a, b\n   $ flutter pub upgrade\n   Then build.\n",
                Migration::Agp9.short()
            )
        );
    }

    #[test]
    fn missing_arguments_are_tool_errors() {
        for name in ["ready_scan", "ready_plan", "ready_check_package", "ready_verify_build", "ready_report", "nope"] {
            assert_eq!(call_tool(name, &json!({}))["isError"], true, "{name}");
        }
    }
}
