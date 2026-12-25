//! Plan tests on reports built by hand: step order, upgrade splits and the
//! Flutter step.

use super::*;
use crate::model::*;
use std::collections::BTreeMap;

fn pkg(name: &str, m: Migration, s: Status, latest: Option<(&str, Status)>) -> PackageReport {
    let mut summary: BTreeMap<Migration, Status> = Migration::ALL.iter().map(|&x| (x, Status::NotApplicable)).collect();
    summary.insert(m, s);
    PackageReport {
        name: name.into(),
        version: "1.0.0".into(),
        source: SourceKind::Hosted,
        dependency: DependencyKind::DirectMain,
        is_plugin: true,
        native_platforms: vec!["android".into()],
        root: None,
        summary,
        findings: vec![],
        latest: latest.map(|(v, st)| Latest { version: v.into(), summary: [(m, st)].into_iter().collect() }),
        error: None,
        via: vec![],
    }
}

fn report(packages: Vec<PackageReport>) -> ScanReport {
    let app = PackageReport {
        source: SourceKind::App,
        dependency: DependencyKind::Root,
        ..pkg("app", Migration::Agp9, Status::NotApplicable, None)
    };
    ScanReport {
        schema_version: SCHEMA_VERSION,
        tool: "flutterready".into(),
        tool_version: "0".into(),
        rules_version: "0".into(),
        project: ProjectInfo::default(),
        app,
        totals: Totals::default(),
        packages,
        plan: vec![],
        notes: vec![],
    }
}

#[test]
fn splits_upgradable_and_stuck() {
    let r = report(vec![
        pkg("fixed_later", Migration::Agp9, Status::Blocker, Some(("2.0.0", Status::Ready))),
        pkg("still_broken", Migration::Agp9, Status::Blocker, Some(("1.0.0", Status::Blocker))),
        pkg("fine", Migration::Agp9, Status::Ready, None),
    ]);
    let plan = build(&r);
    // The package with a ready newer version is in the one upgrade step.
    let up = plan.iter().find(|s| s.kind == StepKind::Upgrade).unwrap();
    assert_eq!(up.title, "Upgrade 1 package to versions that fix their findings");
    assert_eq!(up.packages, vec!["fixed_later"]);
    assert_eq!(up.upgrades[0].fixes, vec![Migration::Agp9]);
    assert!(up.blocking);
    assert_eq!(up.commands[0], "flutter pub upgrade --major-versions --dry-run fixed_later");
    let agp: Vec<_> = plan.iter().filter(|s| s.migration == Some(Migration::Agp9)).collect();
    assert_eq!(agp[0].packages, vec!["still_broken"]);
    assert!(agp.last().unwrap().title.contains("Turn on built-in Kotlin"));
    assert!(agp.last().unwrap().detail.contains("only after the plugin steps above"));
    // Orders are 1..n.
    assert!(plan.iter().enumerate().all(|(i, s)| s.order == i + 1));
}

#[test]
fn app_kotlin_android_goes_with_the_switch() {
    // Removing the app's kotlin-android while built-in Kotlin is off would
    // stop MainActivity.kt from compiling: it is one step with the switch,
    // after the plugin steps.
    let mut r = report(vec![pkg("still_broken", Migration::Agp9, Status::Blocker, Some(("1.0.0", Status::Blocker)))]);
    r.app.findings.push(Finding {
        rule: "APP-KGP-APPLIED".into(),
        migration: Migration::Agp9,
        status: Status::Blocker,
        title: "The app module applies kotlin-android".into(),
        detail: String::new(),
        evidence: vec![],
    });
    let plan = build(&r);
    let agp: Vec<_> = plan.iter().filter(|s| s.migration == Some(Migration::Agp9)).collect();
    assert_eq!(agp[0].packages, vec!["still_broken"]);
    let last = agp.last().unwrap();
    assert_eq!(last.title, "Turn on built-in Kotlin and remove kotlin-android from the app");
    assert!(last.detail.contains("In one change"), "{}", last.detail);
    assert!(!plan.iter().any(|s| s.title.starts_with("Remove kotlin-android")));
}

#[test]
fn flutter_step_comes_first() {
    let mut r = report(vec![]);
    r.project.flutter_version = Some("3.38.4".into());
    r.project.agp_version = Some("8.11.1".into());
    let plan = build(&r);
    assert_eq!(plan[0].migration, None);
    assert_eq!(plan[0].title, "Upgrade Flutter to 3.50.2 or later");
    assert_eq!(plan[0].commands, vec!["flutter upgrade"]);
    assert!(plan[0].blocking);
    assert!(plan[0].detail.starts_with("Flutter 3.38.4 is installed."), "{}", plan[0].detail);
    assert!(plan[0].detail.contains("3.44 (AGP 9 with android.builtInKotlin=false)"), "{}", plan[0].detail);
    assert!(plan[0].detail.contains("3.47 (android.builtInKotlin=true, material_ui / cupertino_ui 1.0)"));
    assert!(!plan[0].detail.contains("Swift Package Manager"), "no iOS in this project");

    // Only the releases newer than the installed one are listed.
    r.project.flutter_version = Some("3.50.1".into());
    let plan = build(&r);
    assert_eq!(
        plan[0].detail,
        "Flutter 3.50.1 is installed. Releases this plan relies on: 3.50.2 (flutter gen-l10n generates \
         material_ui / cupertino_ui delegates; 3.50.0 and 3.50.1 still use the deprecated ones)."
    );

    // A pre-release of the target is older than the target.
    r.project.flutter_version = Some("3.50.2-0.1.pre".into());
    assert_eq!(build(&r)[0].migration, None);

    for recent in ["3.50.2", "3.51.0-0.1.pre", "4.0.0"] {
        r.project.flutter_version = Some(recent.into());
        assert!(build(&r).iter().all(|s| s.migration.is_some()), "{recent}");
    }

    r.project.flutter_version = None;
    let plan = build(&r);
    assert_eq!(plan[0].title, "Check that Flutter is 3.50.2 or later");
    assert_eq!(plan[0].commands, vec!["flutter --version"]);
    assert!(!plan[0].blocking);
    assert!(plan.iter().enumerate().all(|(i, s)| s.order == i + 1));
}

#[test]
fn latest_with_nothing_to_report_is_an_upgrade() {
    // A newer version that no longer touches Material at all has an
    // all-not_applicable summary: it is ready, and the package belongs in
    // the upgrade step, not in the "no ready version" step.
    let mut p = pkg("widgets_like", Migration::MaterialUi, Status::Warning, None);
    p.native_platforms = vec![];
    p.latest = Some(Latest {
        version: "1.0.5".into(),
        summary: Migration::ALL.iter().map(|&x| (x, Status::NotApplicable)).collect(),
    });
    assert_eq!(p.latest.as_ref().unwrap().worst(), Status::Ready);
    let plan = build(&report(vec![p]));
    let up = plan.iter().find(|s| s.kind == StepKind::Upgrade).unwrap();
    assert_eq!(up.packages, vec!["widgets_like"]);
    assert_eq!(
        up.upgrades,
        vec![PackageUpgrade {
            package: "widgets_like".into(),
            from: "1.0.0".into(),
            to: "1.0.5".into(),
            direct: true,
            fixes: vec![Migration::MaterialUi],
            still_open: vec![],
            via: vec![],
        }]
    );
    // material_ui alone never blocks.
    assert!(!up.blocking);
    assert!(!plan.iter().any(|s| s.title.contains("no ready version")));
}

#[test]
fn upgrade_step_lists_partial_fixes_pins_and_parents() {
    let mut direct = pkg("printing", Migration::SwiftPm, Status::Blocker, None);
    direct.summary.insert(Migration::MaterialUi, Status::Warning);
    direct.latest = Some(Latest {
        version: "6.0.0".into(),
        summary: [(Migration::SwiftPm, Status::Ready), (Migration::MaterialUi, Status::Warning)].into_iter().collect(),
    });
    let mut transitive = pkg("url_launcher_android", Migration::Agp9, Status::Blocker, Some(("6.3.35", Status::Ready)));
    transitive.dependency = DependencyKind::Transitive;
    transitive.via = vec!["url_launcher".into()];
    let mut r = report(vec![direct, transitive]);
    r.project.pinned_dependencies =
        [("pdf".to_string(), "3.12.0".to_string()), ("printing".into(), "5.14.3".into())].into_iter().collect();
    let plan = build(&r);
    let up = plan.iter().find(|s| s.kind == StepKind::Upgrade).unwrap();
    assert_eq!(
        up.commands,
        vec![
            "flutter pub upgrade --major-versions --dry-run printing",
            "flutter pub upgrade --major-versions printing",
            "flutter pub upgrade url_launcher_android",
        ]
    );
    assert_eq!(up.upgrades[0].still_open, vec![Migration::MaterialUi]);
    assert_eq!(up.upgrades[1].via, vec!["url_launcher"]);
    assert!(up.detail.contains("pubspec.yaml pins pdf: 3.12.0"), "{}", up.detail);
    assert!(up.detail.contains("replaces the exact pins of printing"), "{}", up.detail);
    // printing still waits for material_ui, so it stays in that step too.
    assert!(plan.iter().any(|s| s.migration == Some(Migration::MaterialUi) && s.packages == vec!["printing"]));
    // Nothing is listed in a migration's own "Upgrade" step any more.
    assert!(!plan.iter().any(|s| s.kind == StepKind::Migration && s.title.starts_with("Upgrade ")));
}

fn uiscene_finding(rule: &str, status: Status) -> Finding {
    Finding {
        rule: rule.into(),
        migration: Migration::UiScene,
        status,
        title: String::new(),
        detail: String::new(),
        evidence: vec![],
    }
}

#[test]
fn uiscene_steps_for_app_plugins_and_launch_setup() {
    let mut stuck = pkg("uni_links", Migration::UiScene, Status::Blocker, Some(("0.5.1", Status::Blocker)));
    stuck.version = "0.5.1".into();
    let mut wm = pkg("workmanager_apple", Migration::UiScene, Status::Warning, None);
    wm.findings = vec![uiscene_finding("UISCENE-LAUNCH-API", Status::Warning)];
    let mut r = report(vec![stuck, wm]);
    r.app.findings = vec![
        uiscene_finding("APP-UISCENE-MANUAL", Status::Blocker),
        uiscene_finding("APP-UISCENE-ROOT-VIEW-CONTROLLER", Status::Blocker),
    ];
    let titles: Vec<String> =
        build(&r).into_iter().filter(|s| s.migration == Some(Migration::UiScene)).map(|s| s.title).collect();
    assert_eq!(
        titles,
        vec![
            "Migrate the AppDelegate to UIScene by hand",
            "1 package not ready for UIScene (app-delegate events or the app delegate's window) has no ready version yet",
            "Call the launch setup of 1 package from AppDelegate",
            "Test the iOS app with UIScene",
        ]
    );

    let mut r = report(vec![]);
    r.app.findings = vec![uiscene_finding("APP-UISCENE-AUTO", Status::Warning)];
    let plan = build(&r);
    let auto = plan.iter().find(|s| s.title == "Let Flutter migrate the app to UIScene").unwrap();
    assert!(!auto.blocking);
    assert!(auto.detail.contains("3.41") && auto.detail.contains("Xcode 27"));

    // Nothing to do: no UIScene step at all.
    assert!(build(&report(vec![])).iter().all(|s| s.migration != Some(Migration::UiScene)));
}
