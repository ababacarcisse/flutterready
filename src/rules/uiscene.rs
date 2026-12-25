//! UIScene lifecycle readiness of a plugin's iOS code.
//!
//! Source: docs.flutter.dev/release/breaking-changes/uiscenedelegate. Apps
//! built with Xcode 27 (iOS 27 SDK) must adopt the UIScene lifecycle. Under it,
//! the UI app-delegate events (openURL, continueUserActivity, shortcut items,
//! become active and so on) are no longer sent to plugins, and
//! `UIApplicationDelegate.window` is nil. `didFinishLaunchingWithOptions` and
//! `willFinishLaunchingWithOptions` are still called, but later (during
//! `scene:willConnectToSession:options:`) and with nil launch options.
//! Plugins adopt `FlutterSceneLifeCycleDelegate` and call
//! `registrar.addSceneDelegate(...)` (Flutter 3.38+).
//!
//! Limits: this reads the Swift and Objective-C sources under `ios/` and
//! `darwin/` as text, with comments removed and test folders and Pigeon
//! files skipped. It does not evaluate `#if`, `#available` or which class an
//! extension belongs to, and it does not compile anything. Rules were tuned on
//! 36 real plugins; they prefer fewer findings with clear evidence. Method
//! extraction lives in [`methods`].

mod methods;

use crate::files::PackageFiles;
use crate::model::{Evidence, Finding, Migration, Status};
use crate::pubspec::Pubspec;
use crate::source::Script;
use methods::{Method, find_word, is_ident, objc_param, swift_param};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Largest source file read; bigger files are generated code in practice.
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;

fn finding(rule: &str, status: Status, title: String, detail: String, evidence: Vec<Evidence>) -> Finding {
    Finding { rule: rule.into(), migration: Migration::UiScene, status, title, detail, evidence }
}

/// One iOS source file: comments blanked out, methods extracted once.
struct Source {
    path: String,
    script: Script,
    /// `.h` files only declare methods; they never count as implementations.
    header: bool,
    swift: bool,
    methods: Vec<Method>,
}

impl Source {
    fn new(path: &str, text: &str) -> Source {
        let script = Script::parse(text);
        let swift = path.ends_with(".swift");
        let methods = methods::methods(&script.code, swift);
        Source { path: path.to_string(), script, header: path.ends_with(".h"), swift, methods }
    }

    /// The text of a method body; empty for a declaration.
    fn body(&self, m: &Method) -> &str {
        m.body.clone().and_then(|b| self.script.code.get(b)).unwrap_or_default()
    }
}

/// Test targets carry mock registrars that implement `addSceneDelegate`:
/// a folder named `test`, `tests` or `...tests` (any case), or a file whose
/// stem ends in `Tests` (`FooTests.swift`; not `SpeedTest.swift`).
fn is_test_path(path: &str) -> bool {
    let (dirs, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.rsplit_once('.').map_or(file, |(s, _)| s);
    stem.ends_with("Tests")
        || dirs.split('/').any(|d| {
            let d = d.to_ascii_lowercase();
            d == "test" || d.ends_with("tests")
        })
}

/// iOS sources of the plugin: `.swift`, `.m`, `.mm`, `.h` under `ios/` and
/// `darwin/`, without tests and Pigeon output (`*.g.swift`, `*.g.m`).
fn sources(files: &dyn PackageFiles) -> Vec<Source> {
    let mut out = Vec::new();
    for prefix in ["ios/", "darwin/"] {
        for path in files.under(prefix) {
            let name = path.rsplit('/').next().unwrap_or(path);
            let Some((_, ext)) = name.rsplit_once('.') else { continue };
            if !matches!(ext, "swift" | "m" | "mm" | "h") || name.contains(".g.") || is_test_path(path) {
                continue;
            }
            let Some(bytes) = files.read(path, MAX_SOURCE_BYTES) else { continue };
            out.push(Source::new(path, &String::from_utf8_lossy(&bytes)));
        }
    }
    out
}

/// The four UI events that move to the scene delegate under their own name.
const LIFECYCLE_METHODS: &[&str] = &[
    "applicationDidBecomeActive",
    "applicationWillResignActive",
    "applicationWillEnterForeground",
    "applicationDidEnterBackground",
];

/// An `application(...)` callback that changes under UIScene.
struct AppCallback {
    /// Swift argument label, any internal name: `open` matches `open url:`.
    label: &'static str,
    /// Objective-C selector part, without its colon.
    selector: &'static str,
    /// Name shown to the user.
    shown: &'static str,
    /// Still called under UIScene, but late and with nil launch options.
    launch: bool,
}

const APPLICATION_CALLBACKS: &[AppCallback] = &[
    AppCallback { label: "open", selector: "openURL", shown: "application(_:open:options:)", launch: false },
    AppCallback { label: "handleOpen", selector: "handleOpenURL", shown: "application(_:handleOpen:)", launch: false },
    AppCallback {
        label: "continue",
        selector: "continueUserActivity",
        shown: "application(_:continue:restorationHandler:)",
        launch: false,
    },
    AppCallback {
        label: "performActionFor",
        selector: "performActionForShortcutItem",
        shown: "application(_:performActionFor:)",
        launch: false,
    },
    AppCallback {
        label: "didFinishLaunchingWithOptions",
        selector: "didFinishLaunchingWithOptions",
        shown: "application(_:didFinishLaunchingWithOptions:)",
        launch: true,
    },
    AppCallback {
        label: "willFinishLaunchingWithOptions",
        selector: "willFinishLaunchingWithOptions",
        shown: "application(_:willFinishLaunchingWithOptions:)",
        launch: true,
    },
];

/// The `application(...)` callback a method implements, with the internal
/// name of its distinguishing parameter. Calls such as
/// `UIApplication.shared.openURL(` never reach here: only declarations with
/// a body do, and scene look-alikes (`windowScene(_:performActionFor:)`,
/// `scene(_:continue:)`) have other names.
fn app_callback(m: &Method, swift: bool) -> Option<(&'static AppCallback, String)> {
    if m.body.is_none() || m.name != "application" {
        return None;
    }
    APPLICATION_CALLBACKS.iter().find_map(|cb| {
        let param = if swift { swift_param(&m.sig, cb.label) } else { objc_param(&m.sig, cb.selector) };
        param.map(|p| (cb, p))
    })
}

/// Whether a body reads the parameter `name`. Forwarding it unchanged to
/// `super` (`didFinishLaunchingWithOptions: launchOptions`) and argument
/// labels (`setup(launchOptions: nil)`) are not reads.
fn reads_param(body: &str, name: &str) -> bool {
    if name.is_empty() || name == "_" {
        return false;
    }
    find_word(body, name).into_iter().any(|i| {
        let forwarded = body[..i].trim_end().ends_with("WithOptions:");
        let rest = &body[i + name.len()..];
        let label = rest.starts_with(':') && !rest.starts_with("::");
        !forwarded && !label
    })
}

/// The UI app-delegate callback a method implements, as shown to the user:
/// the lifecycle events, the `application(...)` events UIScene no longer
/// sends, and the launch callbacks only when they read their launch options.
fn ui_callback(src: &Source, m: &Method) -> Option<String> {
    m.body.as_ref()?;
    if let Some(name) = LIFECYCLE_METHODS.iter().find(|n| **n == m.name) {
        return Some(name.to_string());
    }
    let (cb, param) = app_callback(m, src.swift)?;
    if !cb.launch {
        return Some(cb.shown.to_string());
    }
    reads_param(src.body(m), &param).then(|| format!("{} reads launch options (nil under UIScene)", cb.shown))
}

/// Where a match sits: file, line, trimmed line text.
fn evidence_at(src: &Source, offset: usize) -> Evidence {
    Evidence::at(&src.path, src.script.line_of(offset), src.script.line_text(offset))
}

fn any_token(srcs: &[Source], token: &str) -> bool {
    srcs.iter().any(|s| !find_word(&s.script.code, token).is_empty())
}

/// UI callbacks implemented by the plugin, first evidence per callback.
fn implemented_callbacks(srcs: &[Source]) -> Vec<(String, Evidence)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for src in srcs.iter().filter(|s| !s.header) {
        for m in &src.methods {
            if let Some(cb) = ui_callback(src, m)
                && seen.insert(cb.clone())
            {
                out.push((cb, evidence_at(src, m.at)));
            }
        }
    }
    out
}

/// Reads of the app delegate's window: `UIApplication.shared.delegate?.window`,
/// `[[UIApplication sharedApplication] delegate].window` and the like.
const DELEGATE_WINDOW: &[&str] =
    &["delegate?.window", "delegate!.window", "delegate.window", "delegate].window", "delegate] window]"];

/// `delegate.window` reads with no scene fallback in the same file.
///
/// A file that also looks up `connectedScenes` is not reported: in the corpus
/// (flutter_facebook_auth, facebook_auth) that is the
/// `delegate?.window ?? nil` then `connectedScenes` fallback, which works
/// under UIScene, so even a warning would be noise.
fn delegate_window_reads(srcs: &[Source]) -> Vec<Evidence> {
    let mut out = Vec::new();
    for src in srcs.iter().filter(|s| !s.header) {
        let code = &src.script.code;
        if code.contains("connectedScenes") {
            continue;
        }
        for needle in DELEGATE_WINDOW {
            for i in find_word(code, needle) {
                let line = src.script.line_text(i);
                if line.contains("UIApplication") || line.contains("application") {
                    out.push(evidence_at(src, i));
                }
            }
        }
    }
    out.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    out.dedup_by(|a, b| a.file == b.file && a.line == b.line);
    out
}

/// Deprecated window and screen APIs used as the primary path: (what is
/// shown, needles). `windows` of a `UIWindowScene` is fine and not matched.
const DEPRECATED_APIS: &[(&str, &[&str])] = &[
    (
        "UIApplication keyWindow",
        &[
            "UIApplication.shared.keyWindow",
            "UIApplication.sharedApplication.keyWindow",
            "sharedApplication].keyWindow",
            "sharedApplication] keyWindow",
        ],
    ),
    (
        "UIApplication windows",
        &[
            "UIApplication.shared.windows",
            "UIApplication.sharedApplication.windows",
            "sharedApplication].windows",
            "sharedApplication] windows",
        ],
    ),
    ("UIScreen main", &["UIScreen.main", "UIScreen.mainScreen", "[UIScreen mainScreen]"]),
];

/// Deprecated APIs, skipping fallbacks: a `?? UIScreen.main` on the line, or
/// any file that also has a scene path (`connectedScenes`, `windowScene`),
/// where the old API is in practice the pre-iOS 13 `else` branch.
fn deprecated_api_uses(srcs: &[Source]) -> (Vec<&'static str>, Vec<Evidence>) {
    let mut kinds = Vec::new();
    let mut evidence = Vec::new();
    for src in srcs.iter().filter(|s| !s.header) {
        let code = &src.script.code;
        if code.contains("connectedScenes") || code.contains("windowScene") {
            continue;
        }
        for (k, (kind, needles)) in DEPRECATED_APIS.iter().enumerate() {
            for needle in *needles {
                for i in find_word(code, needle) {
                    let line_start = src.script.line_range(i).start;
                    if code.get(line_start..i).is_some_and(|before| before.contains("??")) {
                        continue;
                    }
                    if !kinds.contains(kind) {
                        kinds.push(*kind);
                    }
                    evidence.push((k, evidence_at(src, i)));
                }
            }
        }
    }
    kinds.sort_by_key(|k| DEPRECATED_APIS.iter().position(|(n, _)| n == k));
    evidence.sort_by(|a, b| (a.0, &a.1.file, a.1.line).cmp(&(b.0, &b.1.file, b.1.line)));
    evidence.dedup_by(|a, b| a.1.file == b.1.file && a.1.line == b.1.line);
    // One example of each API first, so the capped evidence shows every kind.
    let (mut first, mut rest) = (Vec::new(), Vec::new());
    for (k, e) in evidence {
        if first.iter().any(|(fk, _): &(usize, Evidence)| *fk == k) { rest.push(e) } else { first.push((k, e)) }
    }
    (kinds, first.into_iter().map(|(_, e)| e).chain(rest).collect())
}

/// An API that must be set up before launch finishes, recognised on one
/// line of code (one statement in practice).
struct LaunchApi {
    shown: &'static str,
    /// Where the evidence points on the line.
    token: &'static str,
    on_line: fn(&str) -> bool,
}

/// `x.delegate = ...` (not `==`) or `[x setDelegate:...]` on the line.
fn sets_delegate(line: &str) -> bool {
    line.contains("setDelegate:")
        || line.match_indices(".delegate").any(|(i, _)| {
            let rest = &line[i + ".delegate".len()..];
            let rest_t = rest.trim_start();
            !rest.bytes().next().is_some_and(is_ident) && rest_t.starts_with('=') && !rest_t.starts_with("==")
        })
}

const LAUNCH_APIS: &[LaunchApi] = &[
    LaunchApi {
        shown: "BGTaskScheduler.register",
        token: "BGTaskScheduler",
        on_line: |l| {
            l.contains("BGTaskScheduler") && (l.contains(".register(") || l.contains("registerForTaskWithIdentifier"))
        },
    },
    LaunchApi {
        shown: "the UNUserNotificationCenter delegate",
        token: "UNUserNotificationCenter",
        on_line: |l| l.contains("UNUserNotificationCenter") && sets_delegate(l),
    },
    LaunchApi {
        shown: "HKHealthStore.enableBackgroundDelivery",
        token: "enableBackgroundDelivery",
        on_line: |l| l.contains("enableBackgroundDelivery"),
    },
];

/// The first launch API set up on a line of `text`, with its offset.
fn launch_api_in(text: &str) -> Option<(&'static LaunchApi, usize)> {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if let Some(api) = LAUNCH_APIS.iter().find(|api| (api.on_line)(line)) {
            return Some((api, start + line.find(api.token).unwrap_or(0)));
        }
        start += line.len();
    }
    None
}

/// Every method body of the plugin by name, to follow calls.
type Bodies<'a> = BTreeMap<&'a str, Vec<(&'a Source, Range<usize>)>>;

/// How far calls are followed from didFinishLaunching: workmanager_apple goes
/// didFinishLaunching -> registerLaunchHandlers -> registerLaunchHandlerOnce.
const CALL_DEPTH: usize = 2;

/// Most body text read while following calls from one callback. Unclosed
/// braces make bodies run to the end of the file; this keeps it linear.
const MAX_FOLLOWED_BYTES: usize = 4 * 1024 * 1024;

/// The launch API reached from a didFinishLaunching body, with the chain of
/// plugin functions called on the way (empty when it sits in the body).
fn reach_launch_api<'a>(
    bodies: &Bodies<'a>,
    src: &'a Source,
    body: Range<usize>,
) -> Option<(&'static str, Vec<String>, Evidence)> {
    let mut frontier = vec![(src, body, Vec::<String>::new())];
    let mut visited = BTreeSet::new();
    let mut budget = MAX_FOLLOWED_BYTES;
    for depth in 0..=CALL_DEPTH {
        let mut next = Vec::new();
        for (s, range, chain) in frontier {
            let text = s.script.code.get(range.clone()).unwrap_or_default();
            budget = budget.checked_sub(text.len())?;
            if let Some((api, at)) = launch_api_in(text) {
                return Some((api.shown, chain, evidence_at(s, range.start + at)));
            }
            if depth == CALL_DEPTH {
                continue;
            }
            for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_') {
                if word == "application" || !visited.insert(word) {
                    continue;
                }
                for (callee_src, callee_body) in bodies.get(word).into_iter().flatten() {
                    let mut c = chain.clone();
                    c.push(word.to_string());
                    next.push((*callee_src, callee_body.clone(), c));
                }
            }
        }
        frontier = next;
    }
    None
}

/// A launch API set up from the plugin's own didFinishLaunchingWithOptions.
fn launch_api_finding(srcs: &[Source]) -> Option<Finding> {
    let impls: Vec<&Source> = srcs.iter().filter(|s| !s.header).collect();
    let mut bodies: Bodies = BTreeMap::new();
    for s in &impls {
        for m in &s.methods {
            if let Some(b) = &m.body {
                bodies.entry(m.name.as_str()).or_default().push((*s, b.clone()));
            }
        }
    }
    for s in &impls {
        for m in &s.methods {
            let Some((cb, _)) = app_callback(m, s.swift).filter(|(cb, _)| cb.launch) else { continue };
            let Some(body) = m.body.clone() else { continue };
            let Some((api, chain, hit)) = reach_launch_api(&bodies, s, body) else { continue };
            let setup = match chain.first() {
                Some(f) => format!(
                    " The plugin's didFinishLaunchingWithOptions calls {f}(): call the plugin's public equivalent \
                     from your AppDelegate's application(_:didFinishLaunchingWithOptions:) before it returns."
                ),
                None => {
                    " Call the plugin's setup from your AppDelegate's application(_:didFinishLaunchingWithOptions:) \
                         if it offers one."
                        .into()
                }
            };
            let mut evidence = vec![evidence_at(s, m.at)];
            if hit.file != evidence[0].file || hit.line != evidence[0].line {
                evidence.push(hit);
            }
            return Some(finding(
                "UISCENE-LAUNCH-API",
                Status::Warning,
                format!("iOS: sets up {api} in {}, too late under UIScene", cb.shown),
                format!(
                    "Under UIScene, Flutter registers plugins after launch has finished, so the plugin's \
                     didFinishLaunchingWithOptions does not run in time for {api}.{setup} Read the plugin's README \
                     for its UIScene instructions."
                ),
                evidence,
            ));
        }
    }
    None
}

/// UIScene findings for the iOS code of a plugin. Packages without an iOS
/// `pluginClass` get none: no native iOS code, or an FFI-only plugin
/// (`ffiPlugin: true`) whose C code has no app or scene delegate.
pub fn check(files: &dyn PackageFiles, pubspec: &Pubspec) -> Vec<Finding> {
    if pubspec.native("ios").and_then(|e| e.plugin_class.as_ref()).is_none() {
        return vec![];
    }
    let srcs = sources(files);
    if srcs.iter().all(|s| s.header) {
        return vec![finding(
            "UISCENE-NO-SOURCES",
            Status::Unknown,
            "iOS: native code declared but no readable Swift or Objective-C source".into(),
            "The plugin may ship a binary framework. Check its README or test the app with UIScene enabled.".into(),
            vec![],
        )];
    }
    let mut out = Vec::new();
    let has_scene_delegate = any_token(&srcs, "addSceneDelegate");
    // Callbacks only reach a plugin registered with addApplicationDelegate;
    // without it they never fired, UIScene or not.
    let has_app_delegate = any_token(&srcs, "addApplicationDelegate");
    let callbacks = implemented_callbacks(&srcs);
    if !callbacks.is_empty() && has_app_delegate && !has_scene_delegate {
        let names: Vec<&str> = callbacks.iter().map(|(n, _)| n.as_str()).collect();
        out.push(finding(
            "UISCENE-APP-DELEGATE-ONLY",
            Status::Blocker,
            format!("iOS: relies on app-delegate callbacks UIScene no longer sends: {}", names.join(", ")),
            "The plugin adds no scene delegate (registrar.addSceneDelegate), so under UIScene these events \
             never reach it and launch options are nil. Upgrade to a version that adopts \
             FlutterSceneLifeCycleDelegate, or replace the plugin."
                .into(),
            callbacks.into_iter().map(|(_, e)| e).collect(),
        ));
    }
    let window_reads = delegate_window_reads(&srcs);
    if !window_reads.is_empty() {
        out.push(finding(
            "UISCENE-DELEGATE-WINDOW",
            Status::Blocker,
            "iOS: reads the app delegate's window, which is nil under UIScene".into(),
            "UIApplicationDelegate.window is nil once the app adopts UIScene, and this file has no scene \
             fallback (connectedScenes). Views shown from it will not appear."
                .into(),
            window_reads,
        ));
    }
    let (kinds, evidence) = deprecated_api_uses(&srcs);
    if !kinds.is_empty() {
        out.push(finding(
            "UISCENE-DEPRECATED-WINDOW-API",
            Status::Warning,
            format!("iOS: uses window APIs deprecated with UIScene: {}", kinds.join(", ")),
            "These APIs assume a single window; with UIScene, take the window or screen from the view's \
             windowScene (or UIApplication.connectedScenes) instead."
                .into(),
            evidence,
        ));
    }
    // The plugin's didFinishLaunching only runs when it is an app delegate.
    if has_app_delegate {
        out.extend(launch_api_finding(&srcs));
    }
    if has_scene_delegate {
        let at =
            srcs.iter().find_map(|s| find_word(&s.script.code, "addSceneDelegate").first().map(|&i| evidence_at(s, i)));
        out.push(finding(
            "UISCENE-SCENE-DELEGATE",
            Status::Ready,
            "iOS: adds a scene delegate (UIScene lifecycle supported)".into(),
            String::new(),
            at.into_iter().collect(),
        ));
    }
    if out.is_empty() {
        out.push(finding(
            "UISCENE-READY",
            Status::Ready,
            "iOS: no app-delegate lifecycle or window API use found".into(),
            String::new(),
            vec![],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::MemFiles;

    fn run(platforms: &str, entries: &[(&str, &str)]) -> Vec<Finding> {
        let pubspec = Pubspec::parse(&format!("name: p\nflutter:\n  plugin:\n    platforms:\n{platforms}")).unwrap();
        let files = MemFiles::from_map(entries.iter().map(|(k, v)| (k.to_string(), v.as_bytes().to_vec())).collect());
        check(&files, &pubspec)
    }

    fn ios(entries: &[(&str, &str)]) -> Vec<Finding> {
        run("      ios:\n        pluginClass: P\n", entries)
    }

    fn rules(f: &[Finding]) -> Vec<&str> {
        f.iter().map(|f| f.rule.as_str()).collect()
    }

    const SWIFT_LINKS: &str = r#"
import Flutter
public class P: NSObject, FlutterPlugin {
  public static func register(with registrar: FlutterPluginRegistrar) {
    // registrar.addSceneDelegate(instance) once we support it
    registrar.addApplicationDelegate(instance)
  }
  public func application(
    _ application: UIApplication,
    continue userActivity: NSUserActivity,
    restorationHandler: @escaping ([Any]) -> Void
  ) -> Bool {
    UIApplication.shared.openURL(url)
    return true
  }
  public func application( _ app: UIApplication, open url: URL, options: [UIApplication.OpenURLOptionsKey : Any] = [:] ) -> Bool { return true }
  public func applicationDidBecomeActive(_ application: UIApplication) {}
}
"#;

    #[test]
    fn app_delegate_only_swift_multiline_and_comment_mention() {
        let f = ios(&[("ios/Classes/P.swift", SWIFT_LINKS)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        assert!(f[0].title.contains("application(_:continue:restorationHandler:)"), "{}", f[0].title);
        assert!(f[0].title.contains("application(_:open:options:)"));
        assert!(f[0].title.contains("applicationDidBecomeActive"));
        assert_eq!(f[0].evidence[0].line, Some(8));
    }

    #[test]
    fn scene_delegate_makes_dual_plugin_ready() {
        let src = SWIFT_LINKS.replace("// registrar.addSceneDelegate", "registrar.addSceneDelegate");
        let f = ios(&[("ios/p/Sources/p/P.swift", &src)]);
        assert_eq!(rules(&f), vec!["UISCENE-SCENE-DELEGATE"]);
        assert_eq!(f[0].status, Status::Ready);
    }

    #[test]
    fn selector_registration_counts() {
        let src = SWIFT_LINKS.replace(
            "// registrar.addSceneDelegate(instance) once we support it",
            "registrar.perform(NSSelectorFromString(\"addSceneDelegate:\"), with: instance)",
        );
        assert_eq!(rules(&ios(&[("ios/P.swift", &src)])), vec!["UISCENE-SCENE-DELEGATE"]);
    }

    #[test]
    fn mock_registrar_in_tests_does_not_count() {
        let mock = "class MockRegistrar { func addSceneDelegate(_ d: Any) {} }";
        let f = ios(&[
            ("ios/P.swift", SWIFT_LINKS),
            ("ios/p/Tests/pTests/MockRegistrar.swift", mock),
            ("darwin/RunnerTests/Mock.swift", mock),
            ("ios/PluginTests.swift", mock),
        ]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
    }

    #[test]
    fn objc_selector_on_next_line_and_header_declarations() {
        let m = "[registrar addApplicationDelegate:instance];\n\
                 - (BOOL)application:(UIApplication *)application\n            openURL:(NSURL *)url\n            options:(NSDictionary *)options {\n  return YES;\n}\n\
                 - (void)open { [[UIApplication sharedApplication] openURL:url]; }\n\
                 - (BOOL)application:(UIApplication *)application\n    didReceiveRemoteNotification:(NSDictionary *)info {\n  return YES;\n}\n";
        let h = "- (BOOL)application:(UIApplication *)application\n    continueUserActivity:(NSUserActivity *)a\n    restorationHandler:(void (^)(NSArray *))h;\n";
        let f = ios(&[("ios/Classes/P.m", m), ("ios/Classes/P.h", h)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        assert!(f[0].title.ends_with("application(_:open:options:)"), "{}", f[0].title);
        assert_eq!(f[0].evidence[0].line, Some(2));
    }

    #[test]
    fn scene_look_alikes_and_calls_are_not_callbacks() {
        let src = "registrar.addApplicationDelegate(self)\n\
                   public func windowScene(\n  _ windowScene: UIWindowScene,\n  performActionFor shortcutItem: UIApplicationShortcutItem,\n  completionHandler: @escaping (Bool) -> Void\n) {}\n\
                   public func scene(_ scene: UIScene, continue userActivity: NSUserActivity) {}\n\
                   public func sceneDidBecomeActive(_ scene: UIScene) {}\n\
                   func go() { UIApplication.shared.open(url) ; application.openURL(url) }\n\
                   public func applicationWillTerminate(_ application: UIApplication) {}\n";
        assert_eq!(rules(&ios(&[("ios/P.swift", src)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn callbacks_without_app_delegate_registration_never_fired() {
        let src = SWIFT_LINKS.replace("registrar.addApplicationDelegate(instance)", "");
        assert_eq!(rules(&ios(&[("ios/P.swift", &src)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn delegate_window_without_and_with_scene_fallback() {
        let bad = "deinit {\n  UIApplication.shared.delegate?.window??.makeKeyAndVisible()\n}\n";
        let f = ios(&[("ios/Classes/Nav.swift", bad)]);
        assert_eq!(rules(&f), vec!["UISCENE-DELEGATE-WINDOW"]);
        assert_eq!(f[0].evidence[0].line, Some(2));
        let objc = "UIWindow *w = [[UIApplication sharedApplication] delegate].window;\n";
        assert_eq!(rules(&ios(&[("ios/W.m", objc)])), vec!["UISCENE-DELEGATE-WINDOW"]);
        let guarded = "if let w = UIApplication.shared.delegate?.window ?? nil { return w }\n\
                       if let s = UIApplication.shared.connectedScenes.first { return s }\n";
        assert_eq!(rules(&ios(&[("ios/G.swift", guarded)])), vec!["UISCENE-READY"]);
        let other = "self.sceneDelegate.window = w\nlet d = myDelegate.windowCount\n";
        assert_eq!(rules(&ios(&[("ios/O.swift", other)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn deprecated_window_apis_and_fallbacks() {
        let bad = "if let k = UIApplication.shared.keyWindow { }\nlet w = UIScreen.main.bounds.width\n\
                   let f = UIApplication.shared.windows.first { $0.isKeyWindow }\n";
        let f = ios(&[("ios/H.swift", bad)]);
        assert_eq!(rules(&f), vec!["UISCENE-DEPRECATED-WINDOW-API"]);
        assert_eq!(f[0].status, Status::Warning);
        assert!(f[0].title.contains("UIApplication keyWindow, UIApplication windows, UIScreen main"), "{}", f[0].title);
        let objc = "CGRect r = [UIScreen mainScreen].bounds;\n";
        assert_eq!(rules(&ios(&[("ios/S.m", objc)])), vec!["UISCENE-DEPRECATED-WINDOW-API"]);
        let fallback = "return current?.brightness ?? UIScreen.main.brightness\n// let s = UIScreen.main.scale\n";
        assert_eq!(rules(&ios(&[("ios/B.swift", fallback)])), vec!["UISCENE-READY"]);
        let available = "if #available(iOS 13.0, *) {\n  let s = UIApplication.shared.connectedScenes\n} else {\n  return UIApplication.shared.keyWindow?.rootViewController\n}\n";
        assert_eq!(rules(&ios(&[("ios/A.swift", available)])), vec!["UISCENE-READY"]);
        let scene_windows = "NSArray *windows = ((UIWindowScene *)scene).windows;\n";
        assert_eq!(rules(&ios(&[("ios/W.m", scene_windows)])), vec!["UISCENE-READY"]);
    }

    const WORKMANAGER: &str = r#"
public class WorkmanagerPlugin: FlutterPluginAppLifeCycleDelegate, FlutterPlugin {
  static func registerLaunchHandlerOnce(forTaskWithIdentifier identifier: String) {
    BGTaskScheduler.shared.register(
      forTaskWithIdentifier: identifier,
      using: nil
    ) { task in
      if let task = task as? BGAppRefreshTask { handle(task) }
    }
  }
  @objc public static func registerLaunchHandlers() {
    for id in ids { WorkmanagerPlugin.registerLaunchHandlerOnce(forTaskWithIdentifier: id) }
  }
  public static func register(with registrar: FlutterPluginRegistrar) {
    registrar.addApplicationDelegate(instance)
    registrar.addSceneDelegate(instance)
  }
}
extension WorkmanagerPlugin: FlutterSceneLifeCycleDelegate {
  // no methods
}
extension WorkmanagerPlugin {
  override public func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions launchOptions: [AnyHashable: Any]? = nil
  ) -> Bool {
    WorkmanagerPlugin.registerLaunchHandlers()
    return true
  }
}
"#;

    #[test]
    fn launch_api_followed_through_calls() {
        let f = ios(&[("ios/w/Sources/w/WorkmanagerPlugin.swift", WORKMANAGER), ("ios/w/pigeon/Api.g.swift", "")]);
        assert_eq!(rules(&f), vec!["UISCENE-LAUNCH-API", "UISCENE-SCENE-DELEGATE"]);
        assert!(f[0].title.contains("BGTaskScheduler.register"), "{}", f[0].title);
        assert!(f[0].detail.contains("registerLaunchHandlers()"), "{}", f[0].detail);
        assert_eq!(f[0].evidence[0].line, Some(23));
        assert_eq!(f[0].evidence[1].line, Some(4));
    }

    #[test]
    fn launch_api_directly_in_objc_did_finish_launching() {
        let m = "[registrar addApplicationDelegate:self];\n[registrar addSceneDelegate:self];\n\
                 - (BOOL)application:(UIApplication *)application\n    didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {\n\
                 [UNUserNotificationCenter currentNotificationCenter].delegate = self;\n  return YES;\n}\n";
        let f = ios(&[("ios/N.m", m)]);
        assert_eq!(rules(&f), vec!["UISCENE-LAUNCH-API", "UISCENE-SCENE-DELEGATE"]);
        assert!(f[0].title.contains("UNUserNotificationCenter"));
    }

    #[test]
    fn no_sources_and_not_applicable() {
        let f = ios(&[("ios/P.xcframework/Headers/P.h", "@interface P\n@end\n"), ("ios/p.podspec", "")]);
        assert_eq!(rules(&f), vec!["UISCENE-NO-SOURCES"]);
        assert_eq!(f[0].status, Status::Unknown);
        assert!(
            run("      android:\n        package: a\n        pluginClass: A\n", &[("ios/P.swift", SWIFT_LINKS)])
                .is_empty()
        );
        assert!(run("      ios:\n        dartPluginClass: D\n", &[]).is_empty());
        // macOS-only darwin plugin: not concerned.
        assert!(run("      macos:\n        pluginClass: P\n", &[("darwin/P.swift", SWIFT_LINKS)]).is_empty());
    }

    #[test]
    fn shared_darwin_sources_are_read() {
        let f = run(
            "      ios:\n        pluginClass: P\n        sharedDarwinSource: true\n",
            &[("darwin/p/Sources/p/P.swift", SWIFT_LINKS)],
        );
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
    }

    #[test]
    fn untrusted_text_does_not_panic() {
        // A multi-byte character at every offset around the signature window.
        for pad in 1180..1220 {
            let x = "x".repeat(pad);
            let swift = format!("registrar.addApplicationDelegate(i)\nfunc application(_ a: A, open {x}é: URL) {{}}\n");
            let objc = format!("[r addApplicationDelegate:i];\n- (BOOL)application:(id)a openURL:(NSURL *){x}é {{}}\n");
            let _ = ios(&[("ios/P.swift", &swift), ("ios/P.m", &objc)]);
        }
        let long = "n".repeat(1300);
        let swift =
            format!("func {long}() {{}}\nfunc application(_ a: A, open url: URL) {{}}\naddApplicationDelegate\n");
        assert_eq!(rules(&ios(&[("ios/P.swift", &swift)])), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        let objc = format!("- (void){long}:(id)x {{}}\n");
        assert_eq!(rules(&ios(&[("ios/P.m", &objc)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn launch_callbacks_count_only_when_they_read_launch_options() {
        let reg = "registrar.addApplicationDelegate(instance)\n";
        let quiet = format!(
            "{reg}public func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [AnyHashable: Any] = [:]) -> Bool {{\n  setUp(launchOptions: nil)\n  return super.application(application, didFinishLaunchingWithOptions: launchOptions)\n}}\n"
        );
        assert_eq!(rules(&ios(&[("ios/P.swift", &quiet)])), vec!["UISCENE-READY"]);
        let unnamed = format!(
            "{reg}public func application(_ application: UIApplication, didFinishLaunchingWithOptions _: [AnyHashable: Any]?) -> Bool {{ launchOptions() ; return true }}\n"
        );
        assert_eq!(rules(&ios(&[("ios/P.swift", &unnamed)])), vec!["UISCENE-READY"]);
        let reads = format!(
            "{reg}public func application(\n  _ application: UIApplication,\n  willFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil\n) -> Bool {{\n  if let url = options?[.url] as? URL {{ handle(url) }}\n  return true\n}}\n"
        );
        let f = ios(&[("ios/P.swift", &reads)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        assert_eq!(
            f[0].title,
            "iOS: relies on app-delegate callbacks UIScene no longer sends: \
             application(_:willFinishLaunchingWithOptions:) reads launch options (nil under UIScene)"
        );
        assert_eq!(f[0].evidence[0].line, Some(2));
        let objc_reads = "[registrar addApplicationDelegate:instance];\n\
                          - (BOOL)application:(UIApplication *)application\n    didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {\n\
                          NSURL *url = launchOptions[UIApplicationLaunchOptionsURLKey];\n  return YES;\n}\n";
        let f = ios(&[("ios/P.m", objc_reads)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        assert!(f[0].title.contains("didFinishLaunchingWithOptions:) reads launch options"), "{}", f[0].title);
        let objc_forward = objc_reads.replace(
            "NSURL *url = launchOptions[UIApplicationLaunchOptionsURLKey];\n  return YES;",
            "return [super application:application didFinishLaunchingWithOptions:launchOptions];",
        );
        assert_eq!(rules(&ios(&[("ios/P.m", &objc_forward)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn any_internal_parameter_name_matches() {
        let src = "registrar.addApplicationDelegate(self)\n\
                   func application(_ app: UIApplication, open incoming: URL, options: [K: Any]) -> Bool { true }\n\
                   func application(_ a: UIApplication, continue activity: NSUserActivity, restorationHandler h: @escaping ([Any]) -> Void) -> Bool { true }\n\
                   func application(_ a: UIApplication, performActionFor item: UIApplicationShortcutItem, completionHandler done: @escaping (Bool) -> Void) {}\n\
                   func application(_ a: UIApplication, handleOpen u: URL) -> Bool { true }\n";
        let f = ios(&[("ios/P.swift", src)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
        for shown in [
            "application(_:open:options:)",
            "application(_:continue:restorationHandler:)",
            "application(_:performActionFor:)",
            "application(_:handleOpen:)",
        ] {
            assert!(f[0].title.contains(shown), "{shown} in {}", f[0].title);
        }
        // A type or a default value named like a label is not a callback.
        let other =
            "registrar.addApplicationDelegate(self)\nfunc application(_ a: UIApplication, x: open = .continue) {}\n";
        assert_eq!(rules(&ios(&[("ios/P.swift", other)])), vec!["UISCENE-READY"]);
    }

    #[test]
    fn ffi_plugin_without_plugin_class_is_not_concerned() {
        let files = [("ios/Classes/native.c", "int f(void) { return 1; }"), ("ios/Classes/native.h", "int f(void);")];
        assert!(run("      ios:\n        ffiPlugin: true\n", &files).is_empty());
        // An FFI plugin that also has a plugin class is scanned.
        let f = run("      ios:\n        ffiPlugin: true\n        pluginClass: P\n", &[("ios/P.swift", SWIFT_LINKS)]);
        assert_eq!(rules(&f), vec!["UISCENE-APP-DELEGATE-ONLY"]);
    }

    #[test]
    fn unbalanced_braces_stay_fast() {
        // 50k unclosed bodies, each running to EOF, and a launch callback that
        // calls them: the brace table and the follow budget keep this linear.
        let src = format!(
            "registrar.addApplicationDelegate(self)\n\
             func application(_ a: UIApplication, didFinishLaunchingWithOptions o: X) -> Bool {{ a() a() \n{}",
            "func a(){\n".repeat(50_000)
        );
        let start = std::time::Instant::now();
        assert_eq!(rules(&ios(&[("ios/P.swift", &src)])), vec!["UISCENE-READY"]);
        assert!(start.elapsed().as_secs() < 10, "took {:?}", start.elapsed());
    }

    #[test]
    fn launch_api_needs_the_call_on_one_line_and_an_app_delegate() {
        let body = |line: &str| {
            format!(
                "registrar.addApplicationDelegate(self)\n\
                 func application(_ a: UIApplication, didFinishLaunchingWithOptions o: X) -> Bool {{\n\
                 UNUserNotificationCenter.current().requestAuthorization(options: [.alert]) {{ _, _ in }}\n\
                 {line}\n  return true\n}}\n"
            )
        };
        let f = ios(&[("ios/P.swift", &body("UNUserNotificationCenter.current().delegate = self"))]);
        assert_eq!(rules(&f), vec!["UISCENE-LAUNCH-API"]);
        assert_eq!(f[0].evidence[1].line, Some(4));
        for negative in ["locationManager.delegate = self", "if UNUserNotificationCenter.current().delegate == nil {}"]
        {
            assert_eq!(rules(&ios(&[("ios/P.swift", &body(negative))])), vec!["UISCENE-READY"], "{negative}");
        }
        let objc = "[registrar addApplicationDelegate:self];\n\
                    - (BOOL)application:(UIApplication *)a didFinishLaunchingWithOptions:(NSDictionary *)o {\n\
                    [[UNUserNotificationCenter currentNotificationCenter] setDelegate:self];\n  return YES;\n}\n";
        assert_eq!(rules(&ios(&[("ios/P.m", objc)])), vec!["UISCENE-LAUNCH-API"]);
        // Without addApplicationDelegate the plugin's didFinishLaunching never runs.
        let unregistered = WORKMANAGER.replace("registrar.addApplicationDelegate(instance)", "");
        assert_eq!(rules(&ios(&[("ios/W.swift", &unregistered)])), vec!["UISCENE-SCENE-DELEGATE"]);
    }

    #[test]
    fn test_paths() {
        for p in [
            "darwin/Tests/X.swift",
            "ios/p/Tests/A.swift",
            "darwin/RunnerTests/A.m",
            "ios/Classes/FooTests.m",
            "ios/p/tests/A.swift",
            "ios/p/test/A.swift",
            "ios/p/UITESTS/A.swift",
            "ios/p/integration_tests/A.swift",
        ] {
            assert!(is_test_path(p), "{p}");
        }
        for p in [
            "ios/Classes/Testable.swift",
            "ios/Classes/SpeedTest.swift",
            "ios/Classes/FooTest.m",
            "ios/Classes/Testing/A.swift",
            "ios/speed_test/Sources/A.swift",
        ] {
            assert!(!is_test_path(p), "{p}");
        }
    }
}
