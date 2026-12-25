//! Renderer tests on reports built by hand: layout at several widths, ASCII,
//! color and escaping. End-to-end CLI tests live in tests/cli.rs.

use super::layout::width;
use super::*;
use crate::model::{
    DependencyKind, Evidence, Finding, Latest, Migration, PackageReport, PlanStep, ProjectInfo, ScanReport, SourceKind,
    Status, StepKind, Totals,
};
use crate::verify::{Diagnosis, Platform, VerifyResult};
use std::collections::BTreeMap;

fn summary(pairs: &[(Migration, Status)]) -> BTreeMap<Migration, Status> {
    let mut m: BTreeMap<Migration, Status> = Migration::ALL.iter().map(|&m| (m, Status::NotApplicable)).collect();
    m.extend(pairs.iter().copied());
    m
}

fn finding(rule: &str, m: Migration, status: Status, title: &str, evidence: usize) -> Finding {
    Finding {
        rule: rule.into(),
        migration: m,
        status,
        title: title.into(),
        detail: format!(
            "Detail of {rule}: a long explanation that should wrap nicely on narrow terminals and stay readable."
        ),
        evidence: (1..=evidence as u32)
            .map(|i| Evidence::at(format!("lib/f{i}.dart"), i, format!("line {i}")))
            .collect(),
    }
}

fn package(name: &str, version: &str, native: bool, findings: Vec<Finding>) -> PackageReport {
    PackageReport {
        name: name.into(),
        version: version.into(),
        source: SourceKind::Hosted,
        dependency: DependencyKind::DirectMain,
        is_plugin: native,
        native_platforms: if native { vec!["android".into(), "ios".into()] } else { vec![] },
        root: None,
        summary: crate::model::summarize(&findings),
        findings,
        latest: None,
        error: None,
        via: vec![],
    }
}

fn latest(version: &str, pairs: &[(Migration, Status)]) -> Option<Latest> {
    Some(Latest { version: version.into(), summary: summary(pairs) })
}

fn step(order: usize, migration: Option<Migration>, title: &str, commands: &[&str], detail: &str) -> PlanStep {
    PlanStep {
        order,
        kind: if migration.is_some() { StepKind::Migration } else { StepKind::Flutter },
        migration,
        title: title.into(),
        packages: vec![],
        commands: commands.iter().map(|c| c.to_string()).collect(),
        detail: detail.into(),
        blocking: true,
        upgrades: vec![],
    }
}

fn report(app_findings: Vec<Finding>, packages: Vec<PackageReport>) -> ScanReport {
    let mut app = package("shop_app", "1.4.0+12", false, app_findings);
    app.source = SourceKind::App;
    app.dependency = DependencyKind::Root;
    ScanReport {
        schema_version: crate::model::SCHEMA_VERSION,
        tool: "flutterready".into(),
        tool_version: "0.2.0".into(),
        rules_version: "2026.12.2".into(),
        project: ProjectInfo {
            name: "shop_app".into(),
            path: "/work/shop_app".into(),
            flutter_version: Some("3.38.4".into()),
            agp_version: Some("8.3.2".into()),
            ..Default::default()
        },
        app,
        packages,
        totals: Totals::default(),
        plan: vec![
            step(0, None, "Upgrade Flutter to 3.50.2 or later", &["flutter upgrade"], "Newer releases fix several migrations at once, and this sentence is long enough to wrap on any terminal width we support."),
            step(1, Some(Migration::Agp9), "Upgrade camera_legacy", &["flutter pub upgrade --major-versions camera_legacy"], ""),
        ],
        notes: vec!["Static analysis only: native libraries from Maven/CocoaPods dependencies and runtime behaviour are not checked. Confirm with `ready verify-build`.".into()],
    }
}

/// A report that exercises every section.
fn sample() -> ScanReport {
    let mut camera = package(
        "camera_legacy",
        "0.10.5+9",
        true,
        vec![
            finding("16K-READY", Migration::PageSize16k, Status::Ready, "Ready for 16 KB pages", 0),
            finding("AGP9-KGP-APPLIED", Migration::Agp9, Status::Blocker, "Applies the Kotlin Gradle Plugin", 4),
        ],
    );
    camera.latest = latest("0.11.2", &[(Migration::PageSize16k, Status::Ready), (Migration::Agp9, Status::Ready)]);
    let mut scanner = package(
        "scanner_sdk",
        "2.1.0",
        true,
        vec![finding("16K-UNALIGNED-SO", Migration::PageSize16k, Status::Blocker, "Unaligned libraries", 1)],
    );
    scanner.latest = latest("2.1.0", &[(Migration::PageSize16k, Status::Blocker)]);
    // A newer version with nothing to report at all: it is ready.
    let mut quiet = package(
        "quiet_plugin",
        "1.0.0",
        true,
        vec![finding("AGP9-KGP-CONDITIONAL", Migration::Agp9, Status::Warning, "kotlin-android under a condition", 1)],
    );
    quiet.latest = latest("1.0.5", &[]);
    let pure = package(
        "pure_widgets",
        "3.0.1",
        false,
        vec![finding(
            "MUI-LEGACY-IMPORT",
            Migration::MaterialUi,
            Status::Warning,
            "Imports Material/Cupertino from the SDK (2 imports in 2 files)",
            2,
        )],
    );
    let mut vanished = package("vanished_pkg", "0.1.0", false, vec![]);
    vanished.error = Some("not found locally: run `flutter pub get` first".into());
    let mut dev = package(
        "dev_tool",
        "1.0.0",
        true,
        vec![finding("SPM-MISSING", Migration::SwiftPm, Status::Blocker, "no Package.swift", 1)],
    );
    dev.dependency = DependencyKind::DevOnly;
    let app = vec![
        finding(
            "MUI-LEGACY-IMPORT",
            Migration::MaterialUi,
            Status::Warning,
            "Imports Material/Cupertino from the SDK (470 imports in 467 files)",
            5,
        ),
        finding(
            "MUI-LEGACY-EXPORT",
            Migration::MaterialUi,
            Status::Warning,
            "Re-exports Material/Cupertino from the SDK (3 exports in 3 files)",
            3,
        ),
        finding(
            "APP-KGP-BELOW-FLUTTER-MIN",
            Migration::Agp9,
            Status::Warning,
            "Kotlin Gradle Plugin 2.1.0 is below Flutter 3.50's minimum (2.4.10)",
            0,
        ),
    ];
    report(app, vec![camera, dev, pure, quiet, scanner, vanished])
}

fn opts(width: usize) -> TextOptions {
    TextOptions { width, ..TextOptions::default() }
}

/// The lines of one section, from its title to the next title.
fn section<'a>(out: &'a str, title: &str) -> Vec<&'a str> {
    let mut lines =
        out.lines().skip_while(|l| l.trim_end() != format!(" {title}") && !l.starts_with(&format!(" {title}  ")));
    let mut v = vec![];
    if lines.next().is_none() {
        return v;
    }
    v.extend(lines.take_while(|l| !(l.starts_with(' ') && !l.starts_with("  ") && !l.trim().is_empty())));
    v
}

#[test]
fn blockers_show_the_upgrade_or_its_absence() {
    let out = render_text(&sample(), &opts(100));
    let b = section(&out, "Blockers").join("\n");
    assert!(b.contains("camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)"), "{b}");
    assert!(b.contains("scanner_sdk 2.1.0  → no ready version yet"), "{b}");
    assert!(b.contains("✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin"), "{b}");
    // Two evidence lines by default, then a count.
    assert!(b.contains("lib/f2.dart:2") && !b.contains("lib/f3.dart:3"), "{b}");
    assert!(b.contains("2 more"), "{b}");
    assert!(b.contains("ready explain AGP9-KGP-APPLIED"), "{b}");
    // Dev-only packages are labelled.
    assert!(b.contains("dev_tool 1.0.0 dev only"), "{b}");
}

#[test]
fn latest_with_nothing_to_report_is_ready() {
    let out = render_text(&sample(), &opts(120));
    assert!(!out.contains("n/a"), "{out}");
    let table = section(&out, "Plugins with native code").join("\n");
    assert!(table.contains("→ 1.0.5 ready"), "{table}");
    let warnings = section(&out, "Warnings").join("\n");
    assert!(warnings.contains("quiet_plugin 1.0.0") && warnings.contains("→ 1.0.5 fixes it"), "{warnings}");
}

#[test]
fn app_material_imports_collapse_to_one_line() {
    let out = render_text(&sample(), &opts(100));
    let m = section(&out, "material_ui");
    let app: Vec<_> = m.iter().filter(|l| l.contains("Your app")).collect();
    assert_eq!(app.len(), 1, "{m:?}");
    assert!(app[0].contains("470 imports in 467 files, 3 re-exports"), "{}", app[0]);
    // No import evidence outside --verbose.
    assert!(!out.contains("lib/f5.dart"), "{out}");
    let verbose = render_text(&sample(), &TextOptions { verbose: true, ..opts(100) });
    assert!(verbose.contains("lib/f5.dart:5"), "verbose shows evidence");
    assert!(verbose.contains("16K-READY"), "verbose shows ready findings");
}

#[test]
fn pure_dart_material_package_only_in_its_section() {
    let out = render_text(&sample(), &opts(100));
    assert!(!section(&out, "Plugins with native code").join("\n").contains("pure_widgets"));
    assert!(!section(&out, "Warnings").join("\n").contains("pure_widgets"));
    assert!(section(&out, "material_ui").join("\n").contains("pure_widgets"));
    let all = render_text(&sample(), &TextOptions { all: true, ..opts(100) });
    assert!(section(&all, "Packages").join("\n").contains("pure_widgets"));
}

#[test]
fn problems_list_missing_packages() {
    let out = render_text(&sample(), &opts(100));
    let p = section(&out, "Problems").join("\n");
    assert!(p.contains("vanished_pkg 0.1.0  not found locally"), "{p}");
    assert!(!section(&out, "Plugins with native code").join("\n").contains("vanished_pkg"));
}

#[test]
fn general_plan_step_has_the_flutter_tag() {
    let out = render_text(&sample(), &opts(100));
    let plan = section(&out, "Plan");
    assert!(plan[0].starts_with("  0  [Flutter]") && plan[0].contains("Upgrade Flutter to 3.50.2"), "{plan:?}");
    assert!(plan.iter().any(|l| l.trim() == "$ flutter upgrade"), "{plan:?}");
    let only = render_plan(&sample().plan, &opts(70));
    assert!(only.starts_with(" Plan  2 steps\n"), "{only}");
    assert!(only.contains("[Flutter] Upgrade Flutter"), "{only}");
    assert!(render_plan(&[], &opts(70)).contains("Nothing to do"));
}

#[test]
fn summary_counts_and_next_step() {
    let out = render_text(&sample(), &opts(120));
    let s = section(&out, "Summary").join("\n");
    assert!(s.contains("✖  16 KB pages") && s.contains("1 blocker"), "{s}");
    assert!(s.contains("1 blocker · 2 warnings · 2 fixed by upgrading"), "{s}");
    assert!(s.contains("app + 1 package use SDK Material (deprecated)"), "{s}");
    assert!(s.contains("Next step: Upgrade Flutter to 3.50.2 or later"), "{s}");
    // The dev-only blocker does not count: SwiftPM is not concerned.
    assert!(s.contains("Swift Package Manager    not concerned"), "{s}");
}

#[test]
fn wrapped_prose_fits_the_width() {
    for w in [60, 70, 100, 120] {
        for ascii in [false, true] {
            let out = render_text(&sample(), &TextOptions { width: w, ascii, verbose: true, ..TextOptions::default() });
            for line in out.lines().filter(|l| !l.trim_start().starts_with("$ ")) {
                assert!(width(line) <= w, "width {w}, ascii {ascii}: {} > {w}: {line:?}", width(line));
            }
        }
    }
    // Wrapping keeps a hanging indent.
    let out = render_text(&sample(), &opts(60));
    let notes = section(&out, "Notes");
    assert!(notes.len() > 1 && notes[1].starts_with("    ") && !notes[1].starts_with("     "), "{notes:?}");
    // Narrow tables show glyphs only.
    let row = |out: &str| {
        section(out, "Plugins with native code").into_iter().find(|l| l.contains("camera_legacy")).unwrap().to_string()
    };
    assert!(!row(&out).contains("blocker"), "{}", row(&out));
    assert!(row(&render_text(&sample(), &opts(120))).contains("● ready    ✖ blocker"));
}

#[test]
fn width_is_clamped() {
    let out = render_text(&sample(), &opts(10));
    assert!(out.lines().filter(|l| !l.contains("$ ")).all(|l| width(l) <= MIN_WIDTH));
}

#[test]
fn color_only_when_asked() {
    let plain = render_text(&sample(), &opts(100));
    assert!(!plain.contains('\x1b'));
    let colored = render_text(&sample(), &TextOptions { color: true, ..opts(100) });
    assert!(colored.contains("\x1b[31m"), "red for blockers");
    // Colors never replace glyphs and words.
    let stripped: String = strip_ansi(&colored);
    assert_eq!(stripped, plain);
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            for d in it.by_ref() {
                if d.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[test]
fn ascii_output_is_pure_ascii() {
    let mut r = sample();
    r.packages[0].findings[1].evidence[0].snippet = Some("café → naïve…".into());
    r.packages[0].findings[1].title = "Applies “kotlin-android” — 日本".into();
    let opts = TextOptions { ascii: true, verbose: true, ..opts(100) };
    let out = render_text(&r, &opts);
    assert!(out.is_ascii(), "{out}");
    assert!(out.contains("[XX]") && out.contains("->"));
    assert!(render_plan(&r.plan, &opts).is_ascii());
    assert!(render_package(&r.packages[0], &opts).is_ascii());
}

#[test]
fn package_text_cannot_inject_escapes() {
    let mut r = sample();
    r.packages[0].name = "evil\x1b[2Jpkg".into();
    r.packages[0].findings[1].title = "clear\x1b]0;owned\x07 \u{202e}txet".into();
    r.packages[0].findings[1].evidence[0].snippet = Some("x\x1b[31my\rz".into());
    r.notes.push("note\x1b[1m".into());
    for color in [false, true] {
        let out = render_text(&r, &TextOptions { color, verbose: true, ..opts(100) });
        assert!(!out.contains("\x1b[2J") && !out.contains("\x1b]0;") && !out.contains('\x07'), "{out:?}");
        assert!(!out.contains('\r') && !out.contains('\u{202e}'));
        if !color {
            assert!(!out.contains('\x1b'));
        }
    }
    let md = markdown(&r);
    assert!(!md.contains('\x1b') && !md.contains('\u{202e}'));
}

#[test]
fn check_view() {
    let r = sample();
    let out = render_package(&r.packages[0], &opts(100));
    assert!(out.contains("camera_legacy 0.10.5+9"));
    assert!(out.contains("Native code: android, ios"));
    assert!(out.contains("✖  AGP 9 / built-in Kotlin  blocker · → 0.11.2 fixes it"), "{out}");
    let f = section(&out, "Findings").join("\n");
    // Worst first, ready last.
    assert!(f.find("AGP9-KGP-APPLIED").unwrap() < f.find("16K-READY").unwrap(), "{f}");
    assert!(f.contains("lib/f3.dart:3") && !f.contains("lib/f4.dart:4"), "three evidence lines: {f}");
}

#[test]
fn verify_view() {
    let mut v = VerifyResult {
        platform: Platform::Android,
        command: "flutter build apk --debug".into(),
        success: false,
        exit_code: Some(1),
        timed_out: false,
        duration_secs: 42,
        diagnoses: vec![Diagnosis {
            rule: "AGP9-KGP-APPLIED".into(),
            line: "Plugin kotlin-android is not allowed".into(),
        }],
        tail: vec!["> Task :app:compileDebugKotlin FAILED".into()],
    };
    let out = render_verify(&v, &opts(100));
    assert!(out.contains("✖ BUILD FAILED  flutter build apk --debug · 42 s · exit code 1"), "{out}");
    assert!(
        out.contains("AGP9-KGP-APPLIED  Plugin kotlin-android") && out.contains("$ ready explain AGP9-KGP-APPLIED")
    );
    v.success = true;
    v.diagnoses.clear();
    assert!(render_verify(&v, &opts(100)).contains("● BUILD OK"));
    v.success = false;
    v.timed_out = true;
    let out = render_verify(&v, &TextOptions { ascii: true, ..opts(100) });
    assert!(out.contains("[!!] TIMED OUT") && out.is_ascii(), "{out}");
}

#[test]
fn markdown_has_the_same_sections() {
    let md = markdown(&sample());
    for s in [
        "### Summary",
        "### Plugins with native code",
        "### Blockers",
        "### Warnings",
        "### material_ui",
        "### Problems",
        "### Plan",
    ] {
        assert!(md.contains(s), "missing {s}: {md}");
    }
    assert!(md.contains("| camera_legacy | 0.10.5+9 |"));
    assert!(md.contains("→ 1.0.5 ✅"), "{md}");
    assert!(md.contains("0. **[Flutter]** Upgrade Flutter"), "{md}");
    assert!(!md.contains("n/a"));
}

#[test]
fn upgrade_step_rows_fit_the_width() {
    use crate::model::PackageUpgrade;
    let up = |package: &str, from: &str, to: &str, still: Vec<Migration>, via: Vec<&str>| PackageUpgrade {
        package: package.into(),
        from: from.into(),
        to: to.into(),
        direct: via.is_empty(),
        fixes: vec![Migration::Agp9, Migration::SwiftPm],
        still_open: still,
        via: via.into_iter().map(String::from).collect(),
    };
    let mut s =
        step(2, None, "Upgrade 3 packages to versions that fix their findings", &["flutter pub upgrade x"], "Run it.");
    s.kind = StepKind::Upgrade;
    s.upgrades = vec![
        up("printing", "5.14.3", "6.0.0", vec![Migration::MaterialUi], vec![]),
        up("shared_preferences_android", "2.4.23", "2.5.5", vec![], vec!["shared_preferences", "supabase_flutter"]),
        up("x", "1.0.0", "2.0.0", vec![], vec![]),
    ];
    for w in [60, 72, 100, 140] {
        for ascii in [false, true] {
            let out = render_plan(std::slice::from_ref(&s), &TextOptions { width: w, ascii, ..TextOptions::default() });
            assert!(out.contains("[Packages]"), "{out}");
            for line in out.lines().filter(|l| !l.trim_start().starts_with('$')) {
                assert!(width(line) <= w, "{w} {ascii}: {line:?}\n{out}");
            }
            assert!(out.contains("still open") && out.contains("via shared_preferences"), "{out}");
            if ascii {
                assert!(out.is_ascii(), "{out}");
            }
        }
    }
}
