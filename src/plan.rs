//! Turns a scan into an ordered migration plan.
//!
//! Order: Flutter itself first (every migration needs a recent SDK), then
//! 16 KB pages (Google Play blocks updates from 1 February 2027), AGP 9 /
//! built-in Kotlin, Swift Package Manager, and material_ui.
//!
//! Flutter versions quoted here come from docs.flutter.dev: AGP 9 is supported
//! from 3.44 with android.builtInKotlin=false, built-in Kotlin needs 3.47,
//! Swift Package Manager is the default from 3.44, material_ui / cupertino_ui
//! 1.0 are published from 3.47, the in-SDK libraries are deprecated in 3.50,
//! and `flutter gen-l10n` generates material_ui / cupertino_ui delegates from
//! 3.50.2.

use crate::model::{
    DependencyKind, Migration, PackageReport, PackageUpgrade, PlanStep, ScanReport, SourceKind, Status, StepKind,
};
use crate::rules::Ver;

/// The Flutter version every step of the plan can rely on.
pub const FLUTTER_TARGET: Ver = Ver(3, 50, 2);

struct Builder {
    steps: Vec<PlanStep>,
}

impl Builder {
    fn push(
        &mut self,
        migration: Migration,
        title: String,
        packages: Vec<String>,
        commands: Vec<String>,
        detail: String,
        blocking: bool,
    ) {
        self.push_step(PlanStep {
            order: 0,
            kind: StepKind::Migration,
            migration: Some(migration),
            title,
            packages,
            commands,
            detail,
            blocking,
            upgrades: vec![],
        });
    }

    /// Upgrading Flutter itself.
    fn push_flutter(&mut self, title: String, commands: Vec<String>, detail: String, blocking: bool) {
        self.push_step(PlanStep {
            order: 0,
            kind: StepKind::Flutter,
            migration: None,
            title,
            packages: vec![],
            commands,
            detail,
            blocking,
            upgrades: vec![],
        });
    }

    fn push_step(&mut self, mut step: PlanStep) {
        step.order = self.steps.len() + 1;
        self.steps.push(step);
    }
}

/// True when the installed version is older than `min`. A pre-release of
/// `min` itself (`3.50.2-0.1.pre`) counts as older.
fn older_than(installed: &str, min: Ver) -> Option<bool> {
    let v = Ver::parse(installed)?;
    let pre = installed.split('+').next().is_some_and(|core| core.contains('-'));
    Some(v < min || (v == min && pre))
}

/// What each Flutter release brings that this project's plan relies on,
/// keeping only the releases newer than `installed` (all of them when unknown).
fn flutter_requirements(r: &ScanReport, installed: Option<&str>) -> Vec<String> {
    let android = r.project.agp_version.is_some()
        || r.app.findings.iter().any(|f| f.migration == Migration::Agp9)
        || r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "android"));
    let darwin = r.project.ios_deployment_target.is_some()
        || r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "ios" || x == "macos"));
    let (android, darwin) = if android || darwin { (android, darwin) } else { (true, true) };

    let mut by_release: Vec<(Ver, Vec<&str>)> = Vec::new();
    let mut add = |v: Ver, what: &'static str| match by_release.iter_mut().find(|(x, _)| *x == v) {
        Some((_, items)) => items.push(what),
        None => by_release.push((v, vec![what])),
    };
    if android {
        add(Ver(3, 44, 0), "AGP 9 with android.builtInKotlin=false");
    }
    if darwin {
        add(Ver(3, 44, 0), "Swift Package Manager by default");
    }
    if android {
        add(Ver(3, 47, 0), "android.builtInKotlin=true");
    }
    add(Ver(3, 47, 0), "material_ui / cupertino_ui 1.0");
    add(Ver(3, 50, 0), "in-SDK Material/Cupertino deprecated");
    add(
        FLUTTER_TARGET,
        "flutter gen-l10n generates material_ui / cupertino_ui delegates; 3.50.0 and 3.50.1 still use the \
         deprecated ones",
    );
    by_release
        .into_iter()
        .filter(|(v, _)| installed.and_then(|i| older_than(i, *v)).unwrap_or(true))
        .map(|(v, items)| format!("{v} ({})", items.join(", ")))
        .collect()
}

fn flutter_step(b: &mut Builder, r: &ScanReport) {
    let installed = r.project.flutter_version.as_deref();
    match installed.map(|v| (v, older_than(v, FLUTTER_TARGET))) {
        Some((v, Some(true))) => b.push_flutter(
            format!("Upgrade Flutter to {FLUTTER_TARGET} or later"),
            vec!["flutter upgrade".into()],
            format!(
                "Flutter {v} is installed. Releases this plan relies on: {}.",
                flutter_requirements(r, installed).join("; ")
            ),
            true,
        ),
        Some((_, Some(false))) => {}
        // Unknown or unreadable version.
        _ => b.push_flutter(
            format!("Check that Flutter is {FLUTTER_TARGET} or later"),
            vec!["flutter --version".into()],
            format!(
                "The installed Flutter version could not be read (run `flutter pub get` so \
                 .dart_tool/package_config.json points at the SDK). Releases this plan relies on: {}.",
                flutter_requirements(r, None).join("; ")
            ),
            false,
        ),
    }
}

/// Packages that are not ready for `m`, split by what can be done about them.
struct Split<'a> {
    upgradable: Vec<&'a PackageReport>,
    stuck: Vec<&'a PackageReport>,
    unknown_latest: Vec<&'a PackageReport>,
}

fn split(packages: &[PackageReport], m: Migration, at_least: Status) -> Split<'_> {
    let mut s = Split { upgradable: vec![], stuck: vec![], unknown_latest: vec![] };
    for p in packages.iter().filter(|p| p.status(m) >= at_least && p.status(m) != Status::Unknown) {
        match &p.latest {
            // `Latest::status` counts "nothing to report" (not_applicable) as
            // ready, like every other place that shows a newer version.
            Some(l) if l.version != p.version && l.status(m) <= Status::Ready => s.upgradable.push(p),
            Some(_) => s.stuck.push(p),
            None if p.source == SourceKind::Hosted => s.unknown_latest.push(p),
            None => s.stuck.push(p),
        }
    }
    s
}

fn names(ps: &[&PackageReport]) -> Vec<String> {
    ps.iter().map(|p| p.name.clone()).collect()
}

/// `1 package`, `3 packages`.
fn count_packages(n: usize) -> String {
    if n == 1 { "1 package".into() } else { format!("{n} packages") }
}

/// Migrations where the package is not ready: warnings and blockers.
fn open_migrations(p: &PackageReport) -> Vec<Migration> {
    Migration::ALL.into_iter().filter(|&m| p.status(m) >= Status::Warning).collect()
}

/// Every package whose newer version makes at least one migration ready.
pub fn upgrades(r: &ScanReport) -> Vec<PackageUpgrade> {
    r.packages
        .iter()
        .filter(|p| p.error.is_none())
        .filter_map(|p| {
            let l = p.latest.as_ref().filter(|l| l.version != p.version)?;
            let open = open_migrations(p);
            let (fixes, still_open): (Vec<Migration>, Vec<Migration>) =
                open.into_iter().partition(|&m| l.status(m) <= Status::Ready);
            if fixes.is_empty() {
                return None;
            }
            Some(PackageUpgrade {
                package: p.name.clone(),
                from: p.version.clone(),
                to: l.version.clone(),
                direct: matches!(
                    p.dependency,
                    DependencyKind::DirectMain | DependencyKind::DirectDev | DependencyKind::DirectOverridden
                ),
                fixes,
                still_open,
                via: p.via.clone(),
            })
        })
        .collect()
}

/// One step that upgrades every package whose newer version fixes something,
/// before the migrations, so that no package is listed twice.
fn upgrade_step(b: &mut Builder, r: &ScanReport) {
    let ups = upgrades(r);
    if ups.is_empty() {
        return;
    }
    let direct: Vec<&str> = ups.iter().filter(|u| u.direct).map(|u| u.package.as_str()).collect();
    let transitive: Vec<&str> = ups.iter().filter(|u| !u.direct).map(|u| u.package.as_str()).collect();
    let mut commands = Vec::new();
    if !direct.is_empty() {
        // The dry run changes nothing; without it, a failed resolution can
        // still leave pubspec.yaml rewritten.
        commands.push(format!("flutter pub upgrade --major-versions --dry-run {}", direct.join(" ")));
        commands.push(format!("flutter pub upgrade --major-versions {}", direct.join(" ")));
    }
    if !transitive.is_empty() {
        commands.push(format!("flutter pub upgrade {}", transitive.join(" ")));
    }
    // Each package and what it fixes is in `upgrades`; the detail is advice.
    let mut detail = String::new();
    if ups.iter().any(|u| u.direct) {
        detail.push_str("A new major version can change APIs: read the changelogs and run your tests.");
    }
    let pins = &r.project.pinned_dependencies;
    let pinned_upgrades: Vec<&str> = direct.iter().copied().filter(|d| pins.contains_key(*d)).collect();
    let other_pins: Vec<String> =
        pins.iter().filter(|(n, _)| !direct.contains(&n.as_str())).map(|(n, v)| format!("{n}: {v}")).collect();
    if !direct.is_empty() && !other_pins.is_empty() {
        detail.push_str(&format!(
            " Run the dry run first: pubspec.yaml pins {}, and if pub says one of them blocks the upgrade, add \
             it to both commands.",
            other_pins.join(", ")
        ));
    } else if !direct.is_empty() {
        detail.push_str(" Run the dry run first: it changes nothing and names any constraint that blocks the upgrade.");
    }
    if !pinned_upgrades.is_empty() {
        detail.push_str(&format!(
            " --major-versions replaces the exact pins of {} with ^ constraints.",
            pinned_upgrades.join(", ")
        ));
    }
    if !transitive.is_empty() {
        if !detail.is_empty() {
            detail.push(' ');
        }
        detail.push_str(
            "A transitive package only moves within its parent's constraint: if `flutter pub upgrade` does not \
             reach the version, upgrade the direct dependency it comes through.",
        );
    }
    let blocking = ups.iter().any(|u| {
        r.packages
            .iter()
            .find(|p| p.name == u.package)
            .is_some_and(|p| u.fixes.iter().any(|&m| p.status(m) == Status::Blocker))
    });
    let packages = ups.iter().map(|u| u.package.clone()).collect();
    b.push_step(PlanStep {
        order: 0,
        kind: StepKind::Upgrade,
        migration: None,
        title: format!("Upgrade {} to versions that fix their findings", count_packages(ups.len())),
        packages,
        commands,
        detail,
        blocking,
        upgrades: ups,
    });
}

fn plugin_steps(
    b: &mut Builder,
    r: &ScanReport,
    m: Migration,
    at_least: Status,
    what: &str,
    stuck_advice: &str,
) -> bool {
    let s = split(&r.packages, m, at_least);
    // Packages with a ready newer version are in the upgrade step.
    if !s.stuck.is_empty() {
        let n = names(&s.stuck);
        b.push(
            m,
            format!(
                "{} {what} {} no ready version yet",
                count_packages(n.len()),
                if n.len() == 1 { "has" } else { "have" }
            ),
            n,
            vec![],
            stuck_advice.into(),
            true,
        );
    }
    if !s.unknown_latest.is_empty() {
        let n = names(&s.unknown_latest);
        b.push(
            m,
            format!("{} {what}: check for a newer version", count_packages(n.len())),
            n,
            vec!["ready scan --online".into()],
            "Run with --online (or --index) to learn whether a newer release fixes them.".into(),
            true,
        );
    }
    !(s.upgradable.is_empty() && s.stuck.is_empty() && s.unknown_latest.is_empty())
}

fn app_has(r: &ScanReport, rule: &str) -> bool {
    r.app.findings.iter().any(|f| f.rule == rule)
}

pub fn build(r: &ScanReport) -> Vec<PlanStep> {
    let mut b = Builder { steps: vec![] };

    // 0. Flutter itself, then the packages that a newer version fixes.
    flutter_step(&mut b, r);
    upgrade_step(&mut b, r);

    // 1. 16 KB pages.
    let m = Migration::PageSize16k;
    if app_has(r, "APP-AGP-BELOW-8-5-1") {
        b.push(
            m,
            "Upgrade the Android Gradle Plugin to 8.5.1 or later".into(),
            vec![],
            vec![],
            "Older AGP versions do not 16 KB-align uncompressed native libraries in the APK/AAB.".into(),
            true,
        );
    }
    let had_16k = plugin_steps(
        &mut b,
        r,
        m,
        Status::Blocker,
        "bundling native libraries not aligned to 16 KB",
        "Ask the maintainers for a build with NDK r28+, or replace the plugin. Google Play blocks app updates without 16 KB support from 1 February 2027.",
    );
    if had_16k || r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "android")) {
        b.push(
            m,
            "Check the release build for 16 KB alignment".into(),
            vec![],
            vec![
                "flutter build apk --release".into(),
                "zipalign -c -P 16 -v 4 build/app/outputs/flutter-apk/app-release.apk".into(),
            ],
            "Maven dependencies can bring native libraries that static analysis cannot see.".into(),
            false,
        );
    }

    // 2. AGP 9 / built-in Kotlin.
    let m = Migration::Agp9;
    if app_has(r, "APP-AGP-BELOW-9") {
        b.push(m, "Move the app to AGP 9 with built-in Kotlin still off".into(), vec![], vec![],
            "Needs Flutter 3.44+. The Flutter tool adds android.builtInKotlin=false and android.newDsl=false to gradle.properties during flutter run/build; keep them while plugins migrate.".into(), false);
    }
    if app_has(r, "APP-KGP-APPLIED") {
        b.push(m, "Remove kotlin-android from android/app/build.gradle(.kts)".into(), vec![], vec![],
            "Delete the kotlin-android plugin id and replace android { kotlinOptions { ... } } with kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }.".into(), true);
    }
    let had_agp = plugin_steps(
        &mut b,
        r,
        m,
        Status::Blocker,
        "blocking built-in Kotlin (kotlin-android, missing namespace or removed plugins)",
        "Open an issue upstream with the official migration guide, or fork the plugin, apply the fix (`ready explain AGP9-KGP-APPLIED`) and use it through dependency_overrides with a git URL. Consider an alternative plugin.",
    );
    let blockers_left = had_agp || app_has(r, "APP-KGP-APPLIED");
    b.push(
        m,
        "Turn on built-in Kotlin".into(),
        vec![],
        vec!["flutter build apk --debug".into()],
        if blockers_left {
            "Set android.builtInKotlin=true in android/gradle.properties only after the steps above: one unmigrated plugin breaks the whole build. Requires Flutter 3.47+.".into()
        } else {
            "No blocker found: set android.builtInKotlin=true in android/gradle.properties (Flutter 3.47+) and confirm with a real build.".into()
        },
        false,
    );

    // 3. Swift Package Manager.
    let m = Migration::SwiftPm;
    let has_darwin = r.packages.iter().any(|p| p.native_platforms.iter().any(|x| x == "ios" || x == "macos"));
    // Deployment target: one app change fixes every SPM-MIN-ABOVE-APP finding.
    let mut needs: Vec<(String, Ver)> = Vec::new();
    for p in &r.packages {
        for f in p.findings.iter().filter(|f| f.rule == "SPM-MIN-ABOVE-APP") {
            if let Some(v) =
                f.title.split("needs iOS ").nth(1).and_then(|t| Ver::parse(t.split(',').next().unwrap_or("")))
            {
                needs.push((p.name.clone(), v));
            }
        }
    }
    if let Some(max) = needs.iter().map(|(_, v)| *v).max() {
        let mut pk: Vec<String> = needs.iter().map(|(n, _)| n.clone()).collect();
        pk.dedup();
        b.push(
            m,
            format!("Raise the iOS deployment target to {max}"),
            pk,
            vec![],
            format!("Set IPHONEOS_DEPLOYMENT_TARGET = {max} in ios/Runner.xcodeproj (and `platform :ios, '{max}'` in ios/Podfile if you keep one)."),
            true,
        );
    }
    let only_min: Vec<&str> = r
        .packages
        .iter()
        .filter(|p| {
            let b: Vec<&crate::model::Finding> =
                p.findings.iter().filter(|f| f.migration == m && f.status == Status::Blocker).collect();
            !b.is_empty() && b.iter().all(|f| f.rule == "SPM-MIN-ABOVE-APP")
        })
        .map(|p| p.name.as_str())
        .collect();
    let spm_packages: Vec<PackageReport> =
        r.packages.iter().filter(|p| !only_min.contains(&p.name.as_str())).cloned().collect();
    let spm_view = ScanReport { packages: spm_packages, ..r.clone() };
    plugin_steps(
        &mut b,
        &spm_view,
        m,
        Status::Blocker,
        "not ready for Swift Package Manager",
        "They keep a CocoaPods fallback in the app (trunk read-only since 2 December 2026). Prefer an alternative with Package.swift, raise the deployment target if a plugin needs it, or ask the maintainer.",
    );
    if app_has(r, "APP-SPM-DISABLED") {
        b.push(
            m,
            "Remove enable-swift-package-manager: false from pubspec.yaml".into(),
            vec![],
            vec![],
            "Do it once every plugin above has a Package.swift.".into(),
            false,
        );
    }
    if has_darwin {
        b.push(
            m,
            "Build iOS with Swift Package Manager".into(),
            vec![],
            vec![
                "flutter config --enable-swift-package-manager".into(),
                "flutter build ios --no-codesign --debug".into(),
            ],
            "Swift Package Manager is the default since Flutter 3.44; the first build migrates the Xcode project."
                .into(),
            false,
        );
    }

    // 4. material_ui / cupertino_ui.
    let m = Migration::MaterialUi;
    let deps_legacy: Vec<&PackageReport> = r.packages.iter().filter(|p| p.status(m) >= Status::Warning).collect();
    if !deps_legacy.is_empty() {
        plugin_steps(
            &mut b,
            r,
            m,
            Status::Warning,
            "still importing the in-SDK Material/Cupertino libraries",
            "They still build (deprecated, not removed). Until they migrate, wrap the app in MaterialUiCompatibilityBridge (and CupertinoUiCompatibilityBridge for Cupertino) in MaterialApp.builder, with `// ignore: deprecated_member_use`: the bridges are temporary and deprecated by design.",
        );
    }
    if app_has(r, "MUI-LEGACY-IMPORT") || app_has(r, "MUI-LEGACY-EXPORT") {
        let mut detail = String::from(
            "material_ui / cupertino_ui 1.0 need Flutter 3.47+; the in-SDK libraries are deprecated in 3.50. \
             If you use flutter gen-l10n, use Flutter 3.50.2+, which generates material_ui / cupertino_ui \
             delegates (3.50.0 and 3.50.1 still generate the deprecated ones). If the analyzer then reports \
             ambiguous_import for GlobalMaterialLocalizations or GlobalCupertinoLocalizations, import \
             flutter_localizations with `show GlobalWidgetsLocalizations` and take the other two from \
             material_ui / cupertino_ui.",
        );
        if let Some(f) = r.app.findings.iter().find(|f| f.rule == "MUI-LEGACY-EXPORT") {
            let files: Vec<&str> = f.evidence.iter().map(|e| e.file.as_str()).collect();
            detail.push_str(&format!(
                " dart fix does not rewrite re-exports: change `export 'package:flutter/material.dart'` to \
                 `export 'package:material_ui/material_ui.dart'` by hand (and cupertino likewise){}.",
                if files.is_empty() { String::new() } else { format!(", in {}", files.join(", ")) }
            ));
        }
        b.push(
            m,
            "Migrate the app's imports to material_ui / cupertino_ui".into(),
            vec![],
            vec![
                "flutter pub add material_ui".into(),
                "flutter pub add cupertino_ui   # if you use Cupertino".into(),
                "dart fix --apply --code=migrate_design_widgets".into(),
                "flutter analyze".into(),
            ],
            detail,
            false,
        );
    }
    b.steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use std::collections::BTreeMap;

    fn pkg(name: &str, m: Migration, s: Status, latest: Option<(&str, Status)>) -> PackageReport {
        let mut summary: BTreeMap<Migration, Status> =
            Migration::ALL.iter().map(|&x| (x, Status::NotApplicable)).collect();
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
        assert!(agp.last().unwrap().detail.contains("only after the steps above"));
        // Orders are 1..n.
        assert!(plan.iter().enumerate().all(|(i, s)| s.order == i + 1));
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
            summary: [(Migration::SwiftPm, Status::Ready), (Migration::MaterialUi, Status::Warning)]
                .into_iter()
                .collect(),
        });
        let mut transitive =
            pkg("url_launcher_android", Migration::Agp9, Status::Blocker, Some(("6.3.35", Status::Ready)));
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
}
