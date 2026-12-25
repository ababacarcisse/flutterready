//! Facts about the app project itself (not its dependencies): AGP and Gradle
//! versions, gradle.properties, deployment targets, SwiftPM integration and the
//! app's own findings. The installed Flutter version comes from `project/sdk.rs`.

mod sdk;
pub(crate) mod toolchain;
mod uiscene;

use crate::files::{DirFiles, PackageFiles};
use crate::gradle::{Script, version_after};
use crate::model::{
    DependencyKind, Evidence, Finding, Migration, PackageReport, ProjectInfo, SourceKind, Status, summarize,
};
use crate::pubspec::Pubspec;
use crate::rules::{RuleContext, Ver, agp9, material};
use std::path::Path;

pub use sdk::{flutter_sdk_candidates, installed_flutter_version, is_valid_flutter_version, sdk_version};

/// The app analysed: project facts, its own findings, and the context the
/// package rules need (deployment targets).
pub struct AppAnalysis {
    pub info: ProjectInfo,
    pub report: PackageReport,
    pub ctx: RuleContext,
}

fn read_small(path: &Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > 16 * 1024 * 1024 {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// Highest `KEY = x.y;` value in an Xcode project file.
fn pbx_setting(pbx: &str, key: &str) -> Option<Ver> {
    pbx.lines()
        .filter_map(|l| {
            let t = l.trim();
            let rest = t.strip_prefix(key)?.trim_start().strip_prefix('=')?;
            Ver::parse(rest.trim().trim_end_matches(';'))
        })
        .max()
}

fn podfile_platform(podfile: &str, platform: &str) -> Option<Ver> {
    podfile.lines().find_map(|l| {
        let t = l.trim();
        if t.starts_with('#') {
            return None;
        }
        let rest = t.strip_prefix("platform")?.trim_start().strip_prefix(&format!(":{platform}"))?;
        let rest = rest.trim_start().strip_prefix(',')?.trim();
        Ver::parse(rest.trim_matches(|c| c == '\'' || c == '"'))
    })
}

fn gradle_property(props: &str, key: &str) -> Option<bool> {
    props.lines().find_map(|l| {
        let t = l.trim();
        if t.starts_with('#') {
            return None;
        }
        let (k, v) = t.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        match v.trim() {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }
    })
}

/// First version declared for `plugin_id` (plugins block) or `classpath_prefix`
/// (buildscript classpath) in the app's settings or root build file.
fn plugin_version(android: &Path, plugin_id: &str, classpath_prefix: &str) -> Option<String> {
    for f in ["settings.gradle.kts", "settings.gradle", "build.gradle.kts", "build.gradle"] {
        let Some(text) = read_small(&android.join(f)) else { continue };
        let code = crate::gradle::strip_comments(&text);
        for line in code.lines() {
            if let Some(v) = version_after(line, plugin_id) {
                return Some(v);
            }
            if let Some(idx) = line.find(classpath_prefix) {
                let rest = &line[idx + classpath_prefix.len()..];
                let v: String =
                    rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn agp_version(android: &Path) -> Option<String> {
    plugin_version(android, "com.android.application", "com.android.tools.build:gradle:")
}

fn kgp_version(android: &Path) -> Option<String> {
    plugin_version(android, "org.jetbrains.kotlin.android", "org.jetbrains.kotlin:kotlin-gradle-plugin:")
}

fn gradle_wrapper_version(android: &Path) -> Option<String> {
    let text = read_small(&android.join("gradle/wrapper/gradle-wrapper.properties"))?;
    let line = text.lines().find(|l| l.trim_start().starts_with("distributionUrl"))?;
    let idx = line.find("gradle-")?;
    let rest = &line[idx + "gradle-".len()..];
    let v: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let v = v.trim_end_matches('.').to_string();
    (!v.is_empty()).then_some(v)
}

fn app_finding(
    rule: &str,
    migration: Migration,
    status: Status,
    title: String,
    detail: String,
    evidence: Vec<Evidence>,
) -> Finding {
    Finding { rule: rule.into(), migration, status, title, detail, evidence }
}

/// Analyses the app. `flutter_package_root` is the root of the `flutter`
/// package from package_config.json, used to find the installed SDK.
pub fn analyze(
    project: &Path,
    pubspec: &Pubspec,
    flutter_constraint: Option<String>,
    dart_constraint: Option<String>,
    flutter_package_root: Option<&Path>,
) -> AppAnalysis {
    let android = project.join("android");
    let mut info = ProjectInfo {
        name: pubspec.name.clone(),
        path: project.display().to_string(),
        flutter_constraint,
        flutter_version: installed_flutter_version(project, flutter_package_root),
        dart_constraint,
        agp_version: agp_version(&android),
        gradle_version: gradle_wrapper_version(&android),
        kgp_version: kgp_version(&android),
        pinned_dependencies: pubspec.pinned.iter().cloned().collect(),
        ..Default::default()
    };
    if let Some(props) = read_small(&android.join("gradle.properties")) {
        info.builtin_kotlin = gradle_property(&props, "android.builtInKotlin");
        info.new_dsl = gradle_property(&props, "android.newDsl");
    }
    let pbx = read_small(&project.join("ios/Runner.xcodeproj/project.pbxproj"));
    let ios_target = pbx
        .as_deref()
        .and_then(|p| pbx_setting(p, "IPHONEOS_DEPLOYMENT_TARGET"))
        .or_else(|| read_small(&project.join("ios/Podfile")).and_then(|p| podfile_platform(&p, "ios")));
    let macos_target = read_small(&project.join("macos/Runner.xcodeproj/project.pbxproj"))
        .and_then(|p| pbx_setting(&p, "MACOSX_DEPLOYMENT_TARGET"))
        .or_else(|| read_small(&project.join("macos/Podfile")).and_then(|p| podfile_platform(&p, "osx")));
    info.ios_deployment_target = ios_target.map(|v| v.to_string());
    if let Some(p) = &pbx {
        info.swift_pm_integrated = Some(p.contains("FlutterGeneratedPluginSwiftPackage"));
    }
    info.swift_pm_disabled_in_pubspec = Some(pubspec.swift_pm_disabled);

    let mut findings = Vec::new();

    // App Gradle file: KGP applied in the app module.
    for f in ["android/app/build.gradle.kts", "android/app/build.gradle"] {
        let Some(text) = read_small(&project.join(f)) else { continue };
        let script = Script::parse(&text);
        let (uncond, _cond) = agp9::kgp_applications(&script);
        if !uncond.is_empty() {
            findings.push(app_finding(
                "APP-KGP-APPLIED",
                Migration::Agp9,
                Status::Blocker,
                "The app module applies kotlin-android".into(),
                "Remove it and move kotlinOptions to kotlin { compilerOptions { ... } } before setting \
                 android.builtInKotlin=true (Flutter 3.47+)."
                    .into(),
                uncond.iter().map(|&o| Evidence::at(f, script.line_of(o), script.line_text(o))).collect(),
            ));
        }
        break;
    }
    if let Some(v) = info.agp_version.as_deref().and_then(Ver::parse)
        && v < Ver(8, 5, 1)
    {
        findings.push(app_finding(
            "APP-AGP-BELOW-8-5-1",
            Migration::PageSize16k,
            Status::Blocker,
            format!("AGP {v} does not 16 KB-align uncompressed native libraries"),
            "Upgrade com.android.application to 8.5.1 or later.".into(),
            vec![Evidence::file("android/settings.gradle")],
        ));
    }
    findings.extend(toolchain::check(&info));
    findings.extend(uiscene::check(project, pubspec));
    if pubspec.swift_pm_disabled {
        findings.push(app_finding(
            "APP-SPM-DISABLED",
            Migration::SwiftPm,
            Status::Warning,
            "Swift Package Manager is turned off in pubspec.yaml".into(),
            "flutter: config: enable-swift-package-manager: false keeps the app on CocoaPods.".into(),
            vec![Evidence::file("pubspec.yaml")],
        ));
    }
    if let Ok(files) = DirFiles::open(project)
        && files.paths().iter().any(|p| p.starts_with("lib/"))
    {
        findings.extend(material::check(&files, pubspec));
    }

    crate::rules::cap_evidence(&mut findings);
    let summary = summarize(&findings);
    let report = PackageReport {
        name: pubspec.name.clone(),
        version: pubspec.version.clone().unwrap_or_default(),
        source: SourceKind::App,
        dependency: DependencyKind::Root,
        is_plugin: false,
        native_platforms: vec![],
        root: Some(project.display().to_string()),
        summary,
        findings,
        latest: None,
        error: None,
        via: vec![],
    };
    AppAnalysis {
        info,
        report,
        ctx: RuleContext { ios_deployment_target: ios_target, macos_deployment_target: macos_target },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xcode_and_podfile() {
        let pbx = "\t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = 12.0;\n\t\t\t\tIPHONEOS_DEPLOYMENT_TARGET = 13.0;\n";
        assert_eq!(pbx_setting(pbx, "IPHONEOS_DEPLOYMENT_TARGET"), Some(Ver(13, 0, 0)));
        assert_eq!(podfile_platform("# platform :ios, '9.0'\nplatform :ios, '14.0'\n", "ios"), Some(Ver(14, 0, 0)));
        assert_eq!(
            gradle_property("android.builtInKotlin=false\n#android.newDsl=true\n", "android.builtInKotlin"),
            Some(false)
        );
        assert_eq!(gradle_property("#android.newDsl=true\n", "android.newDsl"), None);
    }
}
