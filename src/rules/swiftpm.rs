//! Swift Package Manager readiness (iOS and macOS): looks for the plugin's
//! Package.swift and what it declares. It does not run SwiftPM or Xcode.
//!
//! Source: docs.flutter.dev/packages-and-plugins/swift-package-manager/for-plugin-authors.
//! Since Flutter 3.44 SwiftPM is the default; a plugin supports it with
//! `<ios|macos|darwin>/<plugin_name>/Package.swift` depending on
//! `FlutterFramework` (Flutter 3.41+, optional: apps build without it). Plugins
//! without a Package.swift stay on CocoaPods,
//! whose trunk became read-only on 2 December 2026.

use super::{RuleContext, Ver};
use crate::files::PackageFiles;
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;

fn finding(rule: &str, status: Status, title: String, detail: String, evidence: Vec<Evidence>) -> Finding {
    Finding { rule: rule.into(), migration: Migration::SwiftPm, status, title, detail, evidence }
}

/// Minimum platform version declared in Package.swift: `.iOS("13.0")` or `.iOS(.v13)`.
pub fn min_platform(package_swift: &str, platform: &str) -> Option<Ver> {
    let marker = format!(".{platform}(");
    let idx = package_swift.find(&marker)?;
    let rest = &package_swift[idx + marker.len()..];
    let arg = rest.split(')').next()?.trim();
    if let Some(v) = arg.strip_prefix(".v") {
        return Ver::parse(&v.replace('_', "."));
    }
    Ver::parse(arg.trim_matches('"'))
}

/// `s.dependency 'Foo'` lines of a podspec, except the Flutter engine pods.
pub fn pod_dependencies(podspec: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in podspec.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        let Some(idx) = t.find(".dependency") else { continue };
        let rest = t[idx + ".dependency".len()..].trim_start_matches([' ', '(']);
        let Some(q) = rest.chars().next().filter(|c| *c == '\'' || *c == '"') else { continue };
        let Some(name) = rest[1..].split(q).next() else { continue };
        if name != "Flutter" && name != "FlutterMacOS" && !name.is_empty() {
            out.push(name.to_string());
        }
    }
    out
}

/// Swift Package Manager findings for the iOS and macOS code of a package.
pub fn check(files: &dyn PackageFiles, pubspec: &Pubspec, ctx: &RuleContext) -> Vec<Finding> {
    let mut out = Vec::new();
    for (platform, swift_name, app_target) in
        [("ios", "iOS", ctx.ios_deployment_target), ("macos", "macOS", ctx.macos_deployment_target)]
    {
        let Some(entry) = pubspec.native(platform) else { continue };
        let name = &pubspec.name;
        let dirs: Vec<&str> =
            if entry.shared_darwin_source { vec!["darwin", platform] } else { vec![platform, "darwin"] };
        let expected = format!("{}/{}/Package.swift", dirs[0], name);
        let found = dirs.iter().map(|d| format!("{d}/{name}/Package.swift")).find(|p| files.exists(p)).or_else(|| {
            // Package.swift one level below, under another folder name.
            dirs.iter().find_map(|d| {
                files
                    .under(&format!("{d}/"))
                    .find(|p| p.ends_with("/Package.swift") && p.matches('/').count() == 2)
                    .cloned()
            })
        });
        match found {
            Some(path) => {
                let text = files.read_text(&path).unwrap_or_default();
                let mut f = finding(
                    "SPM-PACKAGE-SWIFT",
                    Status::Ready,
                    format!("{platform}: supports Swift Package Manager"),
                    String::new(),
                    vec![Evidence::file(&path)],
                );
                if path != expected && !path.ends_with(&format!("/{name}/Package.swift")) {
                    f.status = Status::Warning;
                    f.rule = "SPM-UNEXPECTED-PATH".into();
                    f.title = format!("{platform}: Package.swift is not at {expected}");
                    f.detail = "Flutter looks for the package in a folder named after the plugin.".into();
                }
                out.push(f);
                if !text.contains("FlutterFramework") {
                    out.push(finding(
                        "SPM-NO-FLUTTERFRAMEWORK",
                        Status::Ready,
                        format!("{platform}: Package.swift does not declare FlutterFramework (optional for apps)"),
                        "Apps build with it as is: Flutter only warns the plugin's author, when building the plugin's \
                         own example app. The current plugin template adds FlutterFramework, which needs Flutter 3.41+, \
                         so plugins that still support older Flutter versions leave it out."
                            .into(),
                        vec![Evidence::file(&path)],
                    ));
                }
                if let (Some(min), Some(app)) = (min_platform(&text, swift_name), app_target)
                    && min > app
                {
                    out.push(finding(
                        "SPM-MIN-ABOVE-APP",
                        Status::Blocker,
                        format!("{platform}: needs {swift_name} {min}, the app targets {app}"),
                        format!(
                            "With Swift Package Manager the plugin's minimum ({swift_name} {min}) applies. \
                                 Raise the app's deployment target to at least {min}, or keep an older plugin version."
                        ),
                        vec![Evidence::file(&path)],
                    ));
                }
            }
            None => {
                let podspec =
                    dirs.iter().map(|d| format!("{d}/{name}.podspec")).find(|p| files.exists(p)).or_else(|| {
                        dirs.iter()
                            .find_map(|d| files.under(&format!("{d}/")).find(|p| p.ends_with(".podspec")).cloned())
                    });
                match podspec {
                    Some(pod) => {
                        let pods = pod_dependencies(&files.read_text(&pod).unwrap_or_default());
                        let mut detail = "Only CocoaPods is supported, so this plugin keeps the app on the CocoaPods \
                                          path (read-only trunk since 2 December 2026)."
                            .to_string();
                        if !pods.is_empty() {
                            detail.push_str(&format!(" It pulls pods: {}.", pods.join(", ")));
                        }
                        out.push(finding(
                            "SPM-MISSING",
                            Status::Blocker,
                            format!("{platform}: no Package.swift (CocoaPods only)"),
                            detail,
                            vec![Evidence::file(&pod)],
                        ));
                    }
                    None => out.push(finding(
                        "SPM-UNKNOWN",
                        Status::Unknown,
                        format!("{platform}: native code declared but no Package.swift or podspec found"),
                        String::new(),
                        vec![],
                    )),
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::MemFiles;

    fn pkg(name: &str, platforms: &str, entries: &[(&str, &str)]) -> (MemFiles, Pubspec) {
        let pubspec =
            Pubspec::parse(&format!("name: {name}\nflutter:\n  plugin:\n    platforms:\n{platforms}")).unwrap();
        let files = MemFiles::from_map(entries.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect());
        (files, pubspec)
    }

    const PACKAGE_SWIFT: &str = r#"
let package = Package(
    name: "camera_avfoundation",
    platforms: [.iOS("13.0")],
    dependencies: [.package(name: "FlutterFramework", path: "../FlutterFramework")],
)"#;

    #[test]
    fn ready_plugin() {
        let (f, p) = pkg(
            "camera_avfoundation",
            "      ios:\n        pluginClass: CameraPlugin\n",
            &[("ios/camera_avfoundation/Package.swift", PACKAGE_SWIFT), ("ios/camera_avfoundation.podspec", "")],
        );
        let ctx = RuleContext { ios_deployment_target: Ver::parse("13.0"), ..Default::default() };
        let r: Vec<_> = check(&f, &p, &ctx).into_iter().map(|f| (f.rule, f.status)).collect();
        assert_eq!(r, vec![("SPM-PACKAGE-SWIFT".to_string(), Status::Ready)]);
    }

    #[test]
    fn min_version_above_app() {
        let (f, p) = pkg(
            "camera_avfoundation",
            "      ios:\n        pluginClass: CameraPlugin\n",
            &[("ios/camera_avfoundation/Package.swift", &PACKAGE_SWIFT.replace("13.0", "15.0"))],
        );
        let ctx = RuleContext { ios_deployment_target: Ver::parse("13.0"), ..Default::default() };
        let rules: Vec<_> = check(&f, &p, &ctx).into_iter().map(|f| f.rule).collect();
        assert!(rules.contains(&"SPM-MIN-ABOVE-APP".to_string()), "{rules:?}");
    }

    #[test]
    fn cocoapods_only_lists_pods() {
        let pod = "Pod::Spec.new do |s|\n  s.dependency 'Flutter'\n  s.dependency 'GoogleMLKit/BarcodeScanning', '~> 7.0'\n  # s.dependency 'Old'\nend\n";
        let (f, p) =
            pkg("scanner", "      ios:\n        pluginClass: ScannerPlugin\n", &[("ios/scanner.podspec", pod)]);
        let out = check(&f, &p, &RuleContext::default());
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].rule, "SPM-MISSING");
        assert!(out[0].detail.contains("GoogleMLKit/BarcodeScanning"));
        assert!(!out[0].detail.contains("Old"));
    }

    #[test]
    fn shared_darwin_and_no_flutter_framework() {
        let (f, p) = pkg(
            "path_provider_foundation",
            "      ios:\n        pluginClass: P\n        sharedDarwinSource: true\n      macos:\n        pluginClass: P\n        sharedDarwinSource: true\n",
            &[("darwin/path_provider_foundation/Package.swift", "platforms: [.iOS(.v12), .macOS(.v10_14)]")],
        );
        let rules: Vec<_> = check(&f, &p, &RuleContext::default()).into_iter().map(|f| f.rule).collect();
        assert_eq!(
            rules,
            vec!["SPM-PACKAGE-SWIFT", "SPM-NO-FLUTTERFRAMEWORK", "SPM-PACKAGE-SWIFT", "SPM-NO-FLUTTERFRAMEWORK"]
        );
        assert_eq!(min_platform("[.iOS(.v12), .macOS(.v10_14)]", "macOS"), Some(Ver(10, 14, 0)));
    }

    #[test]
    fn dart_only_ios_is_ignored() {
        let (f, p) = pkg("x", "      ios:\n        dartPluginClass: X\n", &[]);
        assert!(check(&f, &p, &RuleContext::default()).is_empty());
    }
}
