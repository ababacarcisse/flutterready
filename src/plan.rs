//! Turns a scan into an ordered migration plan.
//!
//! Order: 16 KB pages first (Google Play blocks updates from 1 February 2027),
//! then AGP 9 / built-in Kotlin, Swift Package Manager, and material_ui.

use crate::model::{Migration, PackageReport, PlanStep, ScanReport, SourceKind, Status};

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
        let order = self.steps.len() + 1;
        self.steps.push(PlanStep { order, migration: Some(migration), title, packages, commands, detail, blocking });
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

fn describe_upgrades(ps: &[&PackageReport]) -> String {
    ps.iter()
        .map(|p| {
            format!("{} {} -> {}", p.name, p.version, p.latest.as_ref().map(|l| l.version.as_str()).unwrap_or("?"))
        })
        .collect::<Vec<_>>()
        .join(", ")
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
    if !s.upgradable.is_empty() {
        let n = names(&s.upgradable);
        b.push(
            m,
            format!("Upgrade {} package(s) whose latest version is ready for {}", n.len(), m.title()),
            n.clone(),
            vec![format!("flutter pub upgrade --major-versions {}", n.join(" "))],
            format!(
                "{}. Transitive packages may need their parent upgraded too; check `flutter pub deps` and the changelogs for breaking changes.",
                describe_upgrades(&s.upgradable)
            ),
            true,
        );
    }
    if !s.stuck.is_empty() {
        let n = names(&s.stuck);
        b.push(
            m,
            format!("{} package(s) {what} and have no ready version yet", n.len()),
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
            format!("{} package(s) {what}: check for a newer version", n.len()),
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
        "bundle native libraries not aligned to 16 KB",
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
        "block built-in Kotlin (kotlin-android, missing namespace or removed plugins)",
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
    let mut needs: Vec<(String, crate::rules::Ver)> = Vec::new();
    for p in &r.packages {
        for f in p.findings.iter().filter(|f| f.rule == "SPM-MIN-ABOVE-APP") {
            if let Some(v) = f
                .title
                .split("needs iOS ")
                .nth(1)
                .and_then(|t| crate::rules::Ver::parse(t.split(',').next().unwrap_or("")))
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
        "are not ready for Swift Package Manager",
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
            "still import the in-SDK Material/Cupertino libraries",
            "They still build (deprecated, not removed). Wrap the app with MaterialUiCompatibilityBridge in MaterialApp.builder until they migrate.",
        );
    }
    if app_has(r, "MUI-LEGACY-IMPORT") || app_has(r, "MUI-LEGACY-EXPORT") {
        b.push(m, "Migrate the app's imports to material_ui / cupertino_ui".into(), vec![],
            vec!["flutter pub add material_ui".into(), "flutter pub add cupertino_ui   # if you use Cupertino".into(), "dart fix --apply --code=migrate_design_widgets".into()],
            "Requires Flutter 3.47+ (deprecated in 3.50). Restrict flutter_localizations to `show GlobalWidgetsLocalizations` if you get ambiguous_import errors.".into(), false);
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
        }
    }

    fn report(packages: Vec<PackageReport>) -> ScanReport {
        let app = PackageReport {
            source: SourceKind::App,
            dependency: DependencyKind::Root,
            ..pkg("app", Migration::Agp9, Status::NotApplicable, None)
        };
        ScanReport {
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
        let agp: Vec<_> = plan.iter().filter(|s| s.migration == Some(Migration::Agp9)).collect();
        assert!(agp[0].title.starts_with("Upgrade 1 package"));
        assert_eq!(agp[0].packages, vec!["fixed_later"]);
        assert_eq!(agp[1].packages, vec!["still_broken"]);
        assert!(agp.last().unwrap().title.contains("Turn on built-in Kotlin"));
        assert!(agp.last().unwrap().detail.contains("only after the steps above"));
        // Orders are 1..n.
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
        let mui: Vec<_> = plan.iter().filter(|s| s.migration == Some(Migration::MaterialUi)).collect();
        assert!(mui[0].title.starts_with("Upgrade 1 package"), "{:?}", mui[0].title);
        assert_eq!(mui[0].packages, vec!["widgets_like"]);
        assert!(mui[0].detail.contains("widgets_like 1.0.0 -> 1.0.5"));
        assert!(!plan.iter().any(|s| s.title.contains("no ready version")));
    }
}
