//! The app's own UIScene migration: ios/Runner/Info.plist and AppDelegate.
//!
//! Source: docs.flutter.dev/release/breaking-changes/uiscenedelegate. Apps
//! built with Xcode 27 must adopt the UIScene lifecycle or fail to launch.
//! From Flutter 3.41, `flutter run` / `flutter build ios` migrate an
//! unmodified AppDelegate by themselves; a customized one needs the manual
//! steps (FlutterImplicitEngineDelegate, didInitializeImplicitFlutterEngine,
//! UIApplicationSceneManifest in Info.plist).
//!
//! Limits: "unmodified" means every code line of the AppDelegate is a line of
//! one of the Flutter templates listed below, whitespace and comments aside.
//! The Info.plist is searched as text, not parsed. Every file is read through
//! `read_small`, which skips files over 16 MB.

use super::read_small;
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;
use crate::source::strip_comments;
use std::path::Path;

/// Lines of the Swift AppDelegate templates: before Flutter 3.41
/// (GeneratedPluginRegistrant in didFinishLaunching, `@main` or the older
/// `@UIApplicationMain`, one-line or split signature) and from 3.41
/// (FlutterImplicitEngineDelegate).
const SWIFT_TEMPLATE: &[&str] = &[
    "import Flutter",
    "import UIKit",
    "@main",
    "@UIApplicationMain",
    "@objc class AppDelegate: FlutterAppDelegate {",
    "@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {",
    "override func application(",
    "_ application: UIApplication,",
    "didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?",
    "didFinishLaunchingWithOptions launchOptions: [UIApplicationLaunchOptionsKey: Any]?",
    ") -> Bool {",
    "override func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?) -> Bool {",
    "override func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplicationLaunchOptionsKey: Any]?) -> Bool {",
    "GeneratedPluginRegistrant.register(with: self)",
    "return super.application(application, didFinishLaunchingWithOptions: launchOptions)",
    "func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {",
    "GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)",
    "}",
];

/// Lines of the Objective-C templates (AppDelegate.m and AppDelegate.h).
const OBJC_TEMPLATE: &[&str] = &[
    "#import \"AppDelegate.h\"",
    "#import \"GeneratedPluginRegistrant.h\"",
    "#import <Flutter/Flutter.h>",
    "#import <UIKit/UIKit.h>",
    "@interface AppDelegate : FlutterAppDelegate",
    "@interface AppDelegate : FlutterAppDelegate <FlutterImplicitEngineDelegate>",
    "@implementation AppDelegate",
    "- (BOOL)application:(UIApplication *)application",
    "didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {",
    "[GeneratedPluginRegistrant registerWithRegistry:self];",
    "return [super application:application didFinishLaunchingWithOptions:launchOptions];",
    "- (void)didInitializeImplicitFlutterEngine:(NSObject<FlutterImplicitEngineBridge>*)engineBridge {",
    "[GeneratedPluginRegistrant registerWithRegistry:engineBridge.pluginRegistry];",
    "}",
    "@end",
];

/// Reads of the root view controller from the app window.
const ROOT_VIEW_CONTROLLER: &[&str] = &[
    "window?.rootViewController",
    "window!.rootViewController",
    "window.rootViewController",
    "window rootViewController]",
    "window] rootViewController]",
];

const DOCS_HINT: &str = "See https://docs.flutter.dev/release/breaking-changes/uiscenedelegate.";

/// What ios/Runner/Info.plist says about the scene manifest.
#[derive(Debug, PartialEq, Eq)]
enum Manifest {
    Present,
    /// `_UIApplicationSceneManifest`: UIScene turned off for now.
    Disabled,
    Missing,
}

fn manifest(plist: &str) -> Manifest {
    if plist.contains("<key>_UIApplicationSceneManifest</key>") {
        Manifest::Disabled
    } else if plist.contains("<key>UIApplicationSceneManifest</key>") {
        Manifest::Present
    } else {
        Manifest::Missing
    }
}

/// The app delegate file, Swift first: (relative path, text).
fn app_delegate_files(project: &Path) -> Vec<(&'static str, String)> {
    let swift = "ios/Runner/AppDelegate.swift";
    if let Some(t) = read_small(&project.join(swift)) {
        return vec![(swift, t)];
    }
    ["ios/Runner/AppDelegate.m", "ios/Runner/AppDelegate.h"]
        .into_iter()
        .filter_map(|p| read_small(&project.join(p)).map(|t| (p, t)))
        .collect()
}

fn squash(line: &str) -> String {
    line.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Code lines of the AppDelegate that no template has: (line number, text).
fn customized_lines(path: &str, text: &str) -> Vec<(u32, String)> {
    let template = if path.ends_with(".swift") { SWIFT_TEMPLATE } else { OBJC_TEMPLATE };
    let known: Vec<String> = template.iter().map(|l| squash(l)).collect();
    strip_comments(text)
        .lines()
        .enumerate()
        .filter_map(|(i, l)| {
            let s = squash(l);
            (!s.is_empty() && !known.contains(&s)).then(|| (i as u32 + 1, l.trim().to_string()))
        })
        .collect()
}

/// `window?.rootViewController` and the like, outside comments.
fn root_view_controller_reads(path: &str, text: &str) -> Vec<Evidence> {
    strip_comments(text)
        .lines()
        .enumerate()
        .filter(|(_, l)| ROOT_VIEW_CONTROLLER.iter().any(|n| l.contains(n)))
        .map(|(i, l)| Evidence::at(path, i as u32 + 1, l.trim()))
        .collect()
}

fn finding(rule: &str, status: Status, title: &str, detail: String, evidence: Vec<Evidence>) -> Finding {
    Finding { rule: rule.into(), migration: Migration::UiScene, status, title: title.into(), detail, evidence }
}

/// UIScene findings for the app itself. Nothing without ios/Runner.
pub(super) fn check(project: &Path, pubspec: &Pubspec) -> Vec<Finding> {
    if !project.join("ios/Runner").is_dir() {
        return vec![];
    }
    let plist_path = "ios/Runner/Info.plist";
    let state = read_small(&project.join(plist_path)).map(|p| manifest(&p));
    let delegates = app_delegate_files(project);
    let mut out = Vec::new();

    let mut disabled = Vec::new();
    if state == Some(Manifest::Disabled) {
        disabled.push(Evidence::file(plist_path));
    }
    if pubspec.uiscene_migration_disabled {
        disabled.push(Evidence::file("pubspec.yaml"));
    }
    if !disabled.is_empty() {
        out.push(finding(
            "APP-UISCENE-DISABLED",
            Status::Warning,
            "UIScene is turned off or its migration warning is hidden",
            "`_UIApplicationSceneManifest` in Info.plist disables UIScene for now, and \
             `enable-uiscene-migration: false` in pubspec.yaml only hides the Flutter warning. Apps built \
             with Xcode 27 must adopt UIScene: remove the underscore and the setting once the app is migrated."
                .into(),
            disabled,
        ));
    }

    if state == Some(Manifest::Missing) && !delegates.is_empty() {
        let changed: Vec<Evidence> = delegates
            .iter()
            .flat_map(|(p, t)| customized_lines(p, t).into_iter().map(move |(n, l)| Evidence::at(*p, n, l)))
            .collect();
        if changed.is_empty() {
            out.push(finding(
                "APP-UISCENE-AUTO",
                Status::Warning,
                "Not on UIScene yet; Flutter 3.41+ migrates this unmodified AppDelegate",
                format!(
                    "Info.plist has no UIApplicationSceneManifest. The next `flutter build ios` (or `flutter run`) \
                     with Flutter 3.41+ migrates the app and prints \"Finished migration to UIScene lifecycle\". \
                     Apps built with Xcode 27 that are not migrated fail to launch. {DOCS_HINT}"
                ),
                vec![Evidence::file(plist_path)],
            ));
        } else {
            out.push(finding(
                "APP-UISCENE-MANUAL",
                Status::Blocker,
                "Not on UIScene yet, and the AppDelegate is customized: migrate it by hand",
                format!(
                    "Flutter only migrates an unmodified AppDelegate. Conform AppDelegate to \
                     FlutterImplicitEngineDelegate, move GeneratedPluginRegistrant, method channels and platform \
                     views into didInitializeImplicitFlutterEngine, and add UIApplicationSceneManifest with \
                     UISceneDelegateClassName FlutterSceneDelegate to ios/Runner/Info.plist. Apps built with \
                     Xcode 27 that are not migrated fail to launch. {DOCS_HINT}"
                ),
                changed,
            ));
        }
    }

    let root_reads: Vec<Evidence> = delegates.iter().flat_map(|(p, t)| root_view_controller_reads(p, t)).collect();
    if !root_reads.is_empty() {
        out.push(finding(
            "APP-UISCENE-ROOT-VIEW-CONTROLLER",
            Status::Blocker,
            "AppDelegate reads window.rootViewController, which can crash under UIScene",
            "Under UIScene the window does not exist yet in didFinishLaunchingWithOptions, so \
             `window?.rootViewController as! FlutterViewController` can crash. Set up method channels and \
             platform views in didInitializeImplicitFlutterEngine, with \
             `engineBridge.applicationRegistrar.messenger()` as the messenger."
                .into(),
            root_reads,
        ));
    } else if state == Some(Manifest::Present) {
        out.push(finding(
            "APP-UISCENE-READY",
            Status::Ready,
            "The app uses the UIScene lifecycle",
            String::new(),
            vec![Evidence::file(plist_path)],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWIFT_OLD: &str = "import Flutter\nimport UIKit\n\n@main\n@objc class AppDelegate: FlutterAppDelegate {\n  override func application(\n    _ application: UIApplication,\n    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?\n  ) -> Bool {\n    GeneratedPluginRegistrant.register(with: self)\n    return super.application(application, didFinishLaunchingWithOptions: launchOptions)\n  }\n}\n";
    const SWIFT_NEW: &str = "import Flutter\nimport UIKit\n\n@main\n@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {\n  override func application(\n    _ application: UIApplication,\n    didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?\n  ) -> Bool {\n    return super.application(application, didFinishLaunchingWithOptions: launchOptions)\n  }\n\n  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {\n    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)\n  }\n}\n";
    const OBJC_M: &str = "#import \"AppDelegate.h\"\n#import \"GeneratedPluginRegistrant.h\"\n\n@implementation AppDelegate\n\n- (BOOL)application:(UIApplication *)application\n    didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {\n  [GeneratedPluginRegistrant registerWithRegistry:self];\n  // Override point for customization after application launch.\n  return [super application:application didFinishLaunchingWithOptions:launchOptions];\n}\n\n@end\n";
    const OBJC_H: &str =
        "#import <Flutter/Flutter.h>\n#import <UIKit/UIKit.h>\n\n@interface AppDelegate : FlutterAppDelegate\n\n@end\n";
    const PLIST_NONE: &str = "<plist><dict>\n<key>CFBundleName</key>\n<string>x</string>\n</dict></plist>\n";
    const PLIST_SCENE: &str = "<plist><dict>\n<key>UIApplicationSceneManifest</key>\n<dict>\n<key>UISceneDelegateClassName</key>\n<string>FlutterSceneDelegate</string>\n</dict>\n</dict></plist>\n";

    fn app(files: &[(&str, &str)], pubspec: &str) -> Vec<Finding> {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("ios/Runner")).unwrap();
        for (p, t) in files {
            std::fs::write(dir.path().join(p), t).unwrap();
        }
        check(dir.path(), &Pubspec::parse(pubspec).unwrap())
    }

    fn rules(f: &[Finding]) -> Vec<&str> {
        f.iter().map(|f| f.rule.as_str()).collect()
    }

    #[test]
    fn unmodified_templates_migrate_automatically() {
        for delegate in [SWIFT_OLD, SWIFT_NEW, &SWIFT_OLD.replace("@main", "@UIApplicationMain")] {
            let f =
                app(&[("ios/Runner/AppDelegate.swift", delegate), ("ios/Runner/Info.plist", PLIST_NONE)], "name: a");
            assert_eq!(rules(&f), vec!["APP-UISCENE-AUTO"], "{delegate}");
            assert_eq!(f[0].status, Status::Warning);
        }
        let f = app(
            &[
                ("ios/Runner/AppDelegate.m", OBJC_M),
                ("ios/Runner/AppDelegate.h", OBJC_H),
                ("ios/Runner/Info.plist", PLIST_NONE),
            ],
            "name: a",
        );
        assert_eq!(rules(&f), vec!["APP-UISCENE-AUTO"]);
    }

    #[test]
    fn customized_app_delegate_needs_manual_migration() {
        let custom = SWIFT_OLD.replace(
            "    GeneratedPluginRegistrant.register(with: self)\n",
            "    GeneratedPluginRegistrant.register(with: self)\n    // a comment is fine\n    let controller = window?.rootViewController as! FlutterViewController\n    FlutterMethodChannel(name: \"x\", binaryMessenger: controller.binaryMessenger)\n",
        );
        let f = app(&[("ios/Runner/AppDelegate.swift", &custom), ("ios/Runner/Info.plist", PLIST_NONE)], "name: a");
        assert_eq!(rules(&f), vec!["APP-UISCENE-MANUAL", "APP-UISCENE-ROOT-VIEW-CONTROLLER"]);
        assert_eq!(f[0].status, Status::Blocker);
        assert_eq!(f[0].evidence.len(), 2);
        assert_eq!(f[0].evidence[0].line, Some(12));
        assert!(f[1].evidence[0].snippet.as_deref().unwrap_or("").contains("rootViewController"));
    }

    #[test]
    fn scene_manifest_present() {
        let f = app(&[("ios/Runner/AppDelegate.swift", SWIFT_NEW), ("ios/Runner/Info.plist", PLIST_SCENE)], "name: a");
        assert_eq!(rules(&f), vec!["APP-UISCENE-READY"]);
        let objc = OBJC_M.replace(
            "{\n  [Gen",
            "{\n  FlutterViewController *c = (FlutterViewController *)self.window.rootViewController;\n  [Gen",
        );
        let f = app(&[("ios/Runner/AppDelegate.m", &objc), ("ios/Runner/Info.plist", PLIST_SCENE)], "name: a");
        assert_eq!(rules(&f), vec!["APP-UISCENE-ROOT-VIEW-CONTROLLER"]);
    }

    #[test]
    fn disabled_by_underscore_or_pubspec() {
        let plist = PLIST_SCENE.replace("<key>UIApplicationSceneManifest", "<key>_UIApplicationSceneManifest");
        let f = app(
            &[("ios/Runner/AppDelegate.swift", SWIFT_NEW), ("ios/Runner/Info.plist", &plist)],
            "name: a\nflutter:\n  config:\n    enable-uiscene-migration: false\n",
        );
        assert_eq!(rules(&f), vec!["APP-UISCENE-DISABLED"]);
        assert_eq!(f[0].evidence.len(), 2);
        let f = app(
            &[("ios/Runner/AppDelegate.swift", SWIFT_OLD), ("ios/Runner/Info.plist", PLIST_NONE)],
            "name: a\nflutter:\n  config:\n    enable-uiscene-migration: false\n",
        );
        assert_eq!(rules(&f), vec!["APP-UISCENE-DISABLED", "APP-UISCENE-AUTO"]);
    }

    #[test]
    fn missing_info_plist_reports_only_what_the_delegate_shows() {
        assert!(app(&[("ios/Runner/AppDelegate.swift", SWIFT_OLD)], "name: a").is_empty());
        let custom = SWIFT_OLD.replace(
            "    GeneratedPluginRegistrant.register(with: self)\n",
            "    let c = window?.rootViewController as! FlutterViewController\n",
        );
        let f = app(&[("ios/Runner/AppDelegate.swift", &custom)], "name: a");
        assert_eq!(rules(&f), vec!["APP-UISCENE-ROOT-VIEW-CONTROLLER"]);
    }

    #[test]
    fn objc_message_send_root_view_controller() {
        let objc = OBJC_M.replace(
            "{\n  [Gen",
            "{\n  FlutterViewController *c = (FlutterViewController *)[self.window rootViewController];\n  [Gen",
        );
        let f = app(
            &[
                ("ios/Runner/AppDelegate.m", &objc),
                ("ios/Runner/AppDelegate.h", OBJC_H),
                ("ios/Runner/Info.plist", PLIST_SCENE),
            ],
            "name: a",
        );
        assert_eq!(rules(&f), vec!["APP-UISCENE-ROOT-VIEW-CONTROLLER"]);
        assert_eq!(f[0].evidence[0].file, "ios/Runner/AppDelegate.m");
        assert_eq!(f[0].evidence[0].line, Some(8));
    }

    #[test]
    fn customized_objc_app_delegate_needs_manual_migration() {
        let objc = OBJC_M.replace(
            "  [GeneratedPluginRegistrant registerWithRegistry:self];\n",
            "  [GeneratedPluginRegistrant registerWithRegistry:self];\n  [FIRApp configure];\n",
        );
        let header = OBJC_H.replace(
            "@interface AppDelegate : FlutterAppDelegate\n",
            "@interface AppDelegate : FlutterAppDelegate\n@property(nonatomic) int x;\n",
        );
        let f = app(
            &[
                ("ios/Runner/AppDelegate.m", &objc),
                ("ios/Runner/AppDelegate.h", &header),
                ("ios/Runner/Info.plist", PLIST_NONE),
            ],
            "name: a",
        );
        assert_eq!(rules(&f), vec!["APP-UISCENE-MANUAL"]);
        let lines: Vec<_> = f[0].evidence.iter().map(|e| (e.file.as_str(), e.line)).collect();
        assert_eq!(lines, vec![("ios/Runner/AppDelegate.m", Some(9)), ("ios/Runner/AppDelegate.h", Some(5))]);
    }

    #[test]
    fn no_ios_runner_no_findings() {
        let dir = tempfile::tempdir().unwrap();
        assert!(check(dir.path(), &Pubspec::parse("name: a").unwrap()).is_empty());
    }
}
