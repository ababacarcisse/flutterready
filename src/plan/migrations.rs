//! The migration steps, one function per migration, in plan order: 16 KB
//! pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui. Each
//! adds the app's own changes, the plugins with no ready version, and a check
//! build. Packages that an upgrade fixes are in the upgrade step instead.

use super::{Builder, count_packages};
use crate::model::{Finding, Migration, PackageReport, ScanReport, SourceKind, Status};
use crate::rules::Ver;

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

/// Adds the steps for the plugins not ready for `m` that no upgrade fixes.
/// Returns true when any package is at `at_least` or worse for `m` (unknown
/// aside), whether an upgrade fixes it or not.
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

/// True when the app itself has a finding with this rule id.
fn app_has(r: &ScanReport, rule: &str) -> bool {
    r.app.findings.iter().any(|f| f.rule == rule)
}

/// 16 KB memory pages.
pub(super) fn page_size_steps(b: &mut Builder, r: &ScanReport) {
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
        b,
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
}

/// AGP 9 and built-in Kotlin.
pub(super) fn agp9_steps(b: &mut Builder, r: &ScanReport) {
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
        b,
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
}

/// Swift Package Manager.
pub(super) fn swiftpm_steps(b: &mut Builder, r: &ScanReport) {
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
            let b: Vec<&Finding> =
                p.findings.iter().filter(|f| f.migration == m && f.status == Status::Blocker).collect();
            !b.is_empty() && b.iter().all(|f| f.rule == "SPM-MIN-ABOVE-APP")
        })
        .map(|p| p.name.as_str())
        .collect();
    let spm_packages: Vec<PackageReport> =
        r.packages.iter().filter(|p| !only_min.contains(&p.name.as_str())).cloned().collect();
    let spm_view = ScanReport { packages: spm_packages, ..r.clone() };
    plugin_steps(
        b,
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
}

/// material_ui / cupertino_ui.
pub(super) fn material_ui_steps(b: &mut Builder, r: &ScanReport) {
    let m = Migration::MaterialUi;
    let deps_legacy: Vec<&PackageReport> = r.packages.iter().filter(|p| p.status(m) >= Status::Warning).collect();
    if !deps_legacy.is_empty() {
        plugin_steps(
            b,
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
}
