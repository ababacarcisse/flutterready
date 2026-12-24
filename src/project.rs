//! Facts about the app project itself (not its dependencies).

use crate::files::{DirFiles, PackageFiles};
use crate::gradle::{Script, version_after};
use crate::model::{
    DependencyKind, Evidence, Finding, Migration, PackageReport, ProjectInfo, SourceKind, Status, summarize,
};
use crate::pubspec::Pubspec;
use crate::rules::{RuleContext, Ver, agp9, material};
use std::path::{Path, PathBuf};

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

fn agp_version(android: &Path) -> Option<String> {
    for f in ["settings.gradle.kts", "settings.gradle", "build.gradle.kts", "build.gradle"] {
        let Some(text) = read_small(&android.join(f)) else { continue };
        let code = crate::gradle::strip_comments(&text);
        for line in code.lines() {
            if let Some(v) = version_after(line, "com.android.application") {
                return Some(v);
            }
            if let Some(idx) = line.find("com.android.tools.build:gradle:") {
                let rest = &line[idx + "com.android.tools.build:gradle:".len()..];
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

fn gradle_wrapper_version(android: &Path) -> Option<String> {
    let text = read_small(&android.join("gradle/wrapper/gradle-wrapper.properties"))?;
    let line = text.lines().find(|l| l.trim_start().starts_with("distributionUrl"))?;
    let idx = line.find("gradle-")?;
    let rest = &line[idx + "gradle-".len()..];
    let v: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let v = v.trim_end_matches('.').to_string();
    (!v.is_empty()).then_some(v)
}

/// Size cap for the small SDK and project files read to find the Flutter version.
const MAX_SDK_FILE_BYTES: u64 = 64 * 1024;

fn read_capped(path: &Path, max: u64) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// A Flutter version as the SDK writes it: `3.38.4`, `3.39.0-0.1.pre`,
/// `3.7.12+hotfix.1`. Anything else is refused, because the value ends up in
/// the report and in the plan.
pub fn is_valid_flutter_version(v: &str) -> bool {
    v.len() <= 64
        && v.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && v.bytes().all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b))
        && Ver::parse(v).is_some()
}

/// Reads the installed version of the Flutter SDK at `sdk`, without running it:
/// `bin/cache/flutter.version.json` (`frameworkVersion`, else `flutterVersion`),
/// else the first line of `version`.
pub fn sdk_version(sdk: &Path) -> Option<String> {
    let from_json = read_capped(&sdk.join("bin/cache/flutter.version.json"), MAX_SDK_FILE_BYTES).and_then(|text| {
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        ["frameworkVersion", "flutterVersion"]
            .iter()
            .filter_map(|k| v.get(*k).and_then(|x| x.as_str()))
            .map(str::trim)
            .find(|s| is_valid_flutter_version(s))
            .map(str::to_string)
    });
    from_json.or_else(|| {
        let text = read_capped(&sdk.join("version"), MAX_SDK_FILE_BYTES)?;
        let first = text.lines().next()?.trim();
        is_valid_flutter_version(first).then(|| first.to_string())
    })
}

/// Undoes Java properties escaping in a value: `C\:\\src\\flutter` -> `C:\src\flutter`.
fn unescape_properties(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('f') => out.push('\u{c}'),
            Some('u') => {
                let hex: String = chars.by_ref().take(4).collect();
                if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    out.push(ch);
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

/// The `flutter.sdk` entry of `android/local.properties`, unescaped.
fn local_properties_sdk(text: &str) -> Option<PathBuf> {
    text.lines().find_map(|l| {
        let t = l.trim_start();
        if t.starts_with('#') || t.starts_with('!') {
            return None;
        }
        let rest = t.strip_prefix("flutter.sdk")?;
        // The key ends at `=`, `:` or whitespace (`flutter.sdkVersion` is another key).
        if !rest.starts_with(['=', ':', ' ', '\t']) {
            return None;
        }
        let rest = rest.trim_start();
        let rest = rest.strip_prefix(['=', ':']).unwrap_or(rest).trim();
        let path = unescape_properties(rest);
        (!path.is_empty() && !path.contains('\0')).then(|| PathBuf::from(path))
    })
}

/// Candidate roots of the Flutter SDK used by the project, best first:
/// the `flutter` package of package_config.json (`<sdk>/packages/flutter`),
/// `flutter.sdk` in android/local.properties, then `$FLUTTER_ROOT`.
pub fn flutter_sdk_candidates(project: &Path, flutter_package_root: Option<&Path>) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(root) = flutter_package_root {
        let names: Vec<_> = root.components().rev().take(2).map(|c| c.as_os_str().to_owned()).collect();
        if names.len() == 2
            && names[0] == "flutter"
            && names[1] == "packages"
            && let Some(sdk) = root.parent().and_then(Path::parent)
        {
            out.push(sdk.to_path_buf());
        }
    }
    if let Some(sdk) = read_capped(&project.join("android/local.properties"), MAX_SDK_FILE_BYTES)
        .as_deref()
        .and_then(local_properties_sdk)
    {
        out.push(sdk);
    }
    if let Some(root) = std::env::var_os("FLUTTER_ROOT").filter(|r| !r.is_empty()) {
        out.push(PathBuf::from(root));
    }
    out
}

/// Installed Flutter version, from the first SDK candidate that has one.
pub fn installed_flutter_version(project: &Path, flutter_package_root: Option<&Path>) -> Option<String> {
    flutter_sdk_candidates(project, flutter_package_root).iter().find_map(|sdk| sdk_version(sdk))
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
    if let Some(v) = info.agp_version.as_deref().and_then(Ver::parse) {
        if v < Ver(8, 5, 1) {
            findings.push(app_finding(
                "APP-AGP-BELOW-8-5-1",
                Migration::PageSize16k,
                Status::Blocker,
                format!("AGP {v} does not 16 KB-align uncompressed native libraries"),
                "Upgrade com.android.application to 8.5.1 or later.".into(),
                vec![Evidence::file("android/settings.gradle")],
            ));
        }
        if v.0 < 9 {
            findings.push(app_finding(
                "APP-AGP-BELOW-9",
                Migration::Agp9,
                Status::Warning,
                format!("The app uses AGP {v}"),
                "AGP 9 is supported from Flutter 3.44 (with android.builtInKotlin=false until plugins are ready)."
                    .into(),
                vec![],
            ));
        }
    }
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

    #[test]
    fn local_properties_windows_escaping() {
        assert_eq!(
            local_properties_sdk("sdk.dir=C\\:\\\\Android\nflutter.sdk=C\\:\\\\src\\\\flutter\n"),
            Some(PathBuf::from("C:\\src\\flutter"))
        );
        assert_eq!(local_properties_sdk("flutter.sdk=C:\\\\src\\\\flutter"), Some(PathBuf::from("C:\\src\\flutter")));
        assert_eq!(local_properties_sdk("flutter.sdk = /home/me/flutter\n"), Some(PathBuf::from("/home/me/flutter")));
        assert_eq!(local_properties_sdk("# flutter.sdk=/x\n"), None);
        assert_eq!(local_properties_sdk("flutter.sdkVersion=1\n"), None);
        assert_eq!(unescape_properties("caf\\u00e9"), "café");
    }

    #[test]
    fn flutter_versions() {
        for ok in ["3.38.4", "3.39.0-0.1.pre", "3.7.12+hotfix.1"] {
            assert!(is_valid_flutter_version(ok), "{ok}");
        }
        for bad in ["", "v3.38.4", "3.38.4; rm -rf /", "3.38.4\u{1b}[31m", "main"] {
            assert!(!is_valid_flutter_version(bad), "{bad:?}");
        }
    }

    #[test]
    fn sdk_version_files() {
        let dir = tempfile::tempdir().unwrap();
        let sdk = dir.path();
        assert_eq!(sdk_version(sdk), None);
        std::fs::write(sdk.join("version"), "3.35.1\n").unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.35.1"));
        std::fs::create_dir_all(sdk.join("bin/cache")).unwrap();
        std::fs::write(sdk.join("bin/cache/flutter.version.json"), r#"{"flutterVersion":"3.38.3"}"#).unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.38.3"));
        std::fs::write(
            sdk.join("bin/cache/flutter.version.json"),
            r#"{"frameworkVersion":"3.38.4","flutterVersion":"3.38.3"}"#,
        )
        .unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.38.4"));
        // Hostile or oversized content is ignored.
        std::fs::write(sdk.join("bin/cache/flutter.version.json"), r#"{"frameworkVersion":"$(evil)"}"#).unwrap();
        assert_eq!(sdk_version(sdk).as_deref(), Some("3.35.1"));
        std::fs::write(sdk.join("version"), "9".repeat(70 * 1024)).unwrap();
        assert_eq!(sdk_version(sdk), None);
    }

    #[test]
    fn sdk_from_package_config_root() {
        let c = flutter_sdk_candidates(Path::new("/nonexistent"), Some(Path::new("/opt/flutter/packages/flutter/")));
        assert_eq!(c.first(), Some(&PathBuf::from("/opt/flutter")));
        let c = flutter_sdk_candidates(Path::new("/nonexistent"), Some(Path::new("/opt/elsewhere/flutter")));
        assert!(!c.contains(&PathBuf::from("/opt")));
    }
}
