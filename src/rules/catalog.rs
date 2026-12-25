//! Human documentation for every rule id (`ready explain <RULE>`). Detection
//! lives in the rule files; a test checks every emitted id is documented here.

use crate::model::{Migration, Status};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct RuleDoc {
    pub id: &'static str,
    pub migration: Migration,
    pub status: Status,
    pub summary: &'static str,
    pub fix: &'static str,
    pub docs: &'static str,
}

const KOTLIN_DOC: &str = "https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin";
const KOTLIN_AUTHORS: &str =
    "https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin/for-plugin-authors";
const SPM_DOC: &str = "https://docs.flutter.dev/packages-and-plugins/swift-package-manager/for-plugin-authors";
const SPM_APP_DOC: &str = "https://docs.flutter.dev/packages-and-plugins/swift-package-manager/for-app-developers";
const MUI_DOC: &str = "https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui";
const TOOLS_DOC: &str = "https://docs.flutter.dev/release/breaking-changes/android-build-tool-minimum-versions";
const PAGE_DOC: &str = "https://developer.android.com/guide/practices/page-sizes";
const UISCENE_DOC: &str = "https://docs.flutter.dev/release/breaking-changes/uiscenedelegate";
const UISCENE_PLUGIN_DOC: &str =
    "https://docs.flutter.dev/release/breaking-changes/uiscenedelegate#migrate-a-flutter-plugin";

pub const RULES: &[RuleDoc] = &[
    RuleDoc {
        id: "AGP9-KGP-APPLIED",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The plugin applies the Kotlin Gradle Plugin (kotlin-android). It builds on AGP 9 only with android.builtInKotlin=false and blocks built-in Kotlin for the whole app.",
        fix: "Upgrade to a plugin version that removed kotlin-android. If none exists: fork it, remove `kotlin-android`/`org.jetbrains.kotlin.android`, replace `android { kotlinOptions { jvmTarget = ... } }` with a top-level `kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }`, then point dependency_overrides at the fork and send the change upstream.",
        docs: KOTLIN_AUTHORS,
    },
    RuleDoc {
        id: "AGP9-KGP-CONDITIONAL",
        migration: Migration::Agp9,
        status: Status::Warning,
        summary: "kotlin-android is applied inside an if/else or similar condition.",
        fix: "Read the condition: it must skip KGP when the app runs AGP 9 with android.builtInKotlin=true. Confirm with a real build (ready verify-build).",
        docs: KOTLIN_AUTHORS,
    },
    RuleDoc {
        id: "AGP9-KGP-GUARDED",
        migration: Migration::Agp9,
        status: Status::Ready,
        summary: "kotlin-android is applied only when android.builtInKotlin is off (or on AGP 8): the dual setup that works before and after the migration.",
        fix: "Nothing to do.",
        docs: KOTLIN_AUTHORS,
    },
    RuleDoc {
        id: "AGP9-KOTLIN-OPTIONS",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "android.kotlinOptions is used without the Kotlin Gradle Plugin; it does not exist with built-in Kotlin.",
        fix: "Replace it with `kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }`.",
        docs: KOTLIN_AUTHORS,
    },
    RuleDoc {
        id: "AGP9-KOTLIN-EXTENSIONS",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The plugin applies kotlin-android-extensions, removed from Kotlin 1.8.",
        fix: "Upgrade or replace the plugin; in a fork, move to View Binding and kotlin-parcelize.",
        docs: KOTLIN_AUTHORS,
    },
    RuleDoc {
        id: "AGP9-NAMESPACE-MISSING",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "android { namespace } is missing. AGP 8 and later refuse to build such a library.",
        fix: "Upgrade the plugin. In a fork, add `namespace 'the.package.name'` to android { } (the package from AndroidManifest.xml).",
        docs: "https://developer.android.com/build/configure-app-module#set-namespace",
    },
    RuleDoc {
        id: "AGP9-OLD-VARIANT-API",
        migration: Migration::Agp9,
        status: Status::Warning,
        summary: "The build script uses the legacy variant API (libraryVariants, applicationVariants, variantFilter), kept by AGP 9 only while android.newDsl=false and scheduled for removal in AGP 10, or the Transform API (registerTransform), already removed in AGP 8.0.",
        fix: "Move to androidComponents { onVariants { ... } } in the plugin, or upgrade it.",
        docs: "https://docs.flutter.dev/release/breaking-changes/flutter-gradle-plugin-variant-api",
    },
    RuleDoc {
        id: "AGP9-NO-GRADLE",
        migration: Migration::Agp9,
        status: Status::Unknown,
        summary: "The package declares native Android code but has no readable android/build.gradle(.kts).",
        fix: "Check the package manually or run a real build.",
        docs: KOTLIN_DOC,
    },
    RuleDoc {
        id: "AGP9-READY",
        migration: Migration::Agp9,
        status: Status::Ready,
        summary: "No Kotlin Gradle Plugin applied unconditionally and a namespace is declared.",
        fix: "Nothing to do.",
        docs: KOTLIN_DOC,
    },
    RuleDoc {
        id: "APP-KGP-APPLIED",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The app's android/app/build.gradle(.kts) applies kotlin-android.",
        fix: "Remove `id(\"kotlin-android\")` (or `apply plugin: 'kotlin-android'`), replace kotlinOptions with kotlin { compilerOptions { jvmTarget = JvmTarget.JVM_17 } }, then set android.builtInKotlin=true in android/gradle.properties once every plugin is ready (Flutter 3.47+).",
        docs: "https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin/for-app-developers",
    },
    RuleDoc {
        id: "APP-AGP-BELOW-FLUTTER-MIN",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The app's Android Gradle Plugin is below 9.1.1, the minimum of Flutter 3.50: the Android build fails dependency validation.",
        fix: "In android/settings.gradle(.kts), set `id(\"com.android.application\") version \"9.3.1\" apply false` (the Flutter 3.50 template; AGP 9.3 needs Gradle 9.5.0 or later). The Flutter tool keeps android.builtInKotlin=false and android.newDsl=false in gradle.properties while plugins migrate.",
        docs: TOOLS_DOC,
    },
    RuleDoc {
        id: "APP-AGP-10-UNSUPPORTED",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The app uses Android Gradle Plugin 10 or later, which Flutter 3.50 does not support.",
        fix: "Go back to AGP 9.3.1 until a Flutter release supports AGP 10.",
        docs: TOOLS_DOC,
    },
    RuleDoc {
        id: "APP-GRADLE-BELOW-FLUTTER-MIN",
        migration: Migration::Agp9,
        status: Status::Blocker,
        summary: "The Gradle wrapper is below 9.3.1, the minimum of Flutter 3.50.",
        fix: "In android/gradle/wrapper/gradle-wrapper.properties, set distributionUrl to `https\\://services.gradle.org/distributions/gradle-9.5.0-all.zip` (the Flutter 3.50 template).",
        docs: TOOLS_DOC,
    },
    RuleDoc {
        id: "APP-KGP-BELOW-FLUTTER-MIN",
        migration: Migration::Agp9,
        status: Status::Warning,
        summary: "The app declares a Kotlin Gradle Plugin below 2.4.10, the minimum of Flutter 3.50. Gradle raises it to 2.4.10 and Flutter logs a warning; only a strict version constraint below 2.4.10 fails the build.",
        fix: "Set org.jetbrains.kotlin.android to 2.4.20 in android/settings.gradle(.kts), or remove it once built-in Kotlin is on.",
        docs: TOOLS_DOC,
    },
    RuleDoc {
        id: "APP-AGP-BELOW-8-5-1",
        migration: Migration::PageSize16k,
        status: Status::Blocker,
        summary: "AGP older than 8.5.1 does not 16 KB-align uncompressed native libraries in the APK/AAB.",
        fix: "Upgrade the com.android.application plugin to 8.5.1 or later (or use jniLibs.useLegacyPackaging = true).",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "16K-UNALIGNED-SO",
        migration: Migration::PageSize16k,
        status: Status::Blocker,
        summary: "The package bundles arm64-v8a or x86_64 libraries whose LOAD segments are aligned below 16 KB. Google Play blocks app updates without 16 KB support from 1 February 2027.",
        fix: "Upgrade to a version rebuilt with NDK r28+, or ask the maintainer to relink with -Wl,-z,max-page-size=16384 and -Wl,-z,common-page-size=16384. Check with `llvm-objdump -p lib.so | grep LOAD` (align must be 2**14 or more).",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "16K-OLD-NDK",
        migration: Migration::PageSize16k,
        status: Status::Warning,
        summary: "Native code is compiled with a pinned NDK older than r28 and no 16 KB linker flag.",
        fix: "Use NDK r28+ or add -Wl,-z,max-page-size=16384 and -Wl,-z,common-page-size=16384 (CMake: target_link_options).",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "16K-SOURCE-BUILD",
        migration: Migration::PageSize16k,
        status: Status::Ready,
        summary: "Native code is compiled from source with the app's NDK (aligned with NDK r28+).",
        fix: "Keep the app on NDK r28 or later.",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "16K-UNREADABLE",
        migration: Migration::PageSize16k,
        status: Status::Unknown,
        summary: "Some native libraries could not be read.",
        fix: "Build the app and check the APK with check_elf_alignment.sh or Android Studio's APK Analyzer.",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "16K-READY",
        migration: Migration::PageSize16k,
        status: Status::Ready,
        summary: "No unaligned bundled native library. Libraries from Maven dependencies are not inspected statically.",
        fix: "Nothing to do; a real build confirms Maven dependencies.",
        docs: PAGE_DOC,
    },
    RuleDoc {
        id: "SPM-MISSING",
        migration: Migration::SwiftPm,
        status: Status::Blocker,
        summary: "The plugin has native iOS/macOS code but no Package.swift, so it only works through CocoaPods (trunk read-only since 2 December 2026).",
        fix: "Upgrade to a version with <platform>/<plugin_name>/Package.swift. Otherwise the app keeps a mixed CocoaPods setup; consider an alternative plugin.",
        docs: SPM_DOC,
    },
    RuleDoc {
        id: "SPM-NO-FLUTTERFRAMEWORK",
        migration: Migration::SwiftPm,
        status: Status::Ready,
        summary: "Package.swift does not declare FlutterFramework. Informational: apps build without it (seen on a real app with Flutter 3.50.4, where only the plugin's own example app gets a warning; the official guide lists it as a step for plugin authors). The current plugin template adds it, and it needs Flutter 3.41+, so plugins that support older Flutter versions leave it out.",
        fix: "Nothing to do in an app. Plugin authors whose minimum Flutter is 3.41+ can add .package(name: \"FlutterFramework\", path: \"../FlutterFramework\") and .product(name: \"FlutterFramework\", package: \"FlutterFramework\") to the target.",
        docs: SPM_DOC,
    },
    RuleDoc {
        id: "SPM-MIN-ABOVE-APP",
        migration: Migration::SwiftPm,
        status: Status::Blocker,
        summary: "The plugin's Package.swift requires a higher iOS/macOS version than the app's deployment target.",
        fix: "Raise IPHONEOS_DEPLOYMENT_TARGET (and the Podfile platform) to the plugin's minimum, or pin an older plugin version.",
        docs: SPM_APP_DOC,
    },
    RuleDoc {
        id: "SPM-UNEXPECTED-PATH",
        migration: Migration::SwiftPm,
        status: Status::Warning,
        summary: "A Package.swift exists but not in the folder named after the plugin.",
        fix: "Flutter expects <ios|macos|darwin>/<plugin_name>/Package.swift.",
        docs: SPM_DOC,
    },
    RuleDoc {
        id: "SPM-UNKNOWN",
        migration: Migration::SwiftPm,
        status: Status::Unknown,
        summary: "Native iOS/macOS code is declared but neither Package.swift nor a podspec was found.",
        fix: "Check the package manually.",
        docs: SPM_DOC,
    },
    RuleDoc {
        id: "SPM-PACKAGE-SWIFT",
        migration: Migration::SwiftPm,
        status: Status::Ready,
        summary: "The plugin ships a Package.swift.",
        fix: "Nothing to do.",
        docs: SPM_DOC,
    },
    RuleDoc {
        id: "APP-SPM-DISABLED",
        migration: Migration::SwiftPm,
        status: Status::Warning,
        summary: "The app turns Swift Package Manager off in pubspec.yaml (flutter: config: enable-swift-package-manager: false).",
        fix: "Remove the setting once every plugin has a Package.swift.",
        docs: SPM_APP_DOC,
    },
    RuleDoc {
        id: "UISCENE-APP-DELEGATE-ONLY",
        migration: Migration::UiScene,
        status: Status::Blocker,
        summary: "The plugin handles app-delegate UI events (openURL, continueUserActivity, shortcut items, didBecomeActive) or reads launch options in didFinishLaunchingWithOptions (still called under UIScene, but with nil options), and adds no scene delegate, so under UIScene, which Xcode 27 makes mandatory, these events never reach it.",
        fix: "Upgrade to a version that adopts FlutterSceneLifeCycleDelegate. Otherwise replace the plugin, or fork it: conform to FlutterSceneLifeCycleDelegate, call `registrar.addSceneDelegate(instance)` next to addApplicationDelegate, and implement the scene methods (scene:openURLContexts:, scene:continueUserActivity:, windowScene:performActionForShortcutItem:, sceneDidBecomeActive, scene:willConnectToSession:options: for launch options).",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-DELEGATE-WINDOW",
        migration: Migration::UiScene,
        status: Status::Blocker,
        summary: "The plugin reads the app delegate's window (UIApplication.shared.delegate?.window), which is nil under UIScene, with no scene fallback in the same file.",
        fix: "Upgrade the plugin. In a fork, take the window from the registrar's view controller (`registrar.viewController?.view.window`) or from `UIApplication.shared.connectedScenes`.",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-DEPRECATED-WINDOW-API",
        migration: Migration::UiScene,
        status: Status::Warning,
        summary: "The plugin uses UIApplication keyWindow or windows, or UIScreen main, as its main path; these single-window APIs are deprecated with UIScene.",
        fix: "Nothing breaks today. Upgrade when a version uses the view's windowScene; in a fork, read the window or screen from `view.window?.windowScene` or `UIApplication.shared.connectedScenes`.",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-LAUNCH-API",
        migration: Migration::UiScene,
        status: Status::Warning,
        summary: "The plugin, registered as an app delegate, sets up an API that must be ready before launch finishes (BGTaskScheduler register, the UNUserNotificationCenter delegate, HealthKit background delivery) in its own didFinishLaunchingWithOptions, which runs too late under UIScene.",
        fix: "Call the plugin's setup from your AppDelegate's application(_:didFinishLaunchingWithOptions:) before it returns, as its README says (workmanager_apple: `WorkmanagerPlugin.registerLaunchHandlers()`).",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-SCENE-DELEGATE",
        migration: Migration::UiScene,
        status: Status::Ready,
        summary: "The plugin adds a scene delegate (registrar.addSceneDelegate), so it supports the UIScene lifecycle.",
        fix: "Nothing to do.",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-READY",
        migration: Migration::UiScene,
        status: Status::Ready,
        summary: "The plugin's iOS code uses no app-delegate lifecycle event and no window API that UIScene changes.",
        fix: "Nothing to do.",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "UISCENE-NO-SOURCES",
        migration: Migration::UiScene,
        status: Status::Unknown,
        summary: "The plugin declares native iOS code but ships no readable Swift or Objective-C source (for example a binary framework).",
        fix: "Check the plugin's README for UIScene support, or run the app with UIScene enabled and test the plugin's features.",
        docs: UISCENE_PLUGIN_DOC,
    },
    RuleDoc {
        id: "APP-UISCENE-AUTO",
        migration: Migration::UiScene,
        status: Status::Warning,
        summary: "The app is not on UIScene yet (no UIApplicationSceneManifest in Info.plist), and its AppDelegate is the unmodified Flutter template, so Flutter 3.41+ migrates it.",
        fix: "With Flutter 3.41+, run `flutter build ios --no-codesign` (or `flutter run`); it prints \"Finished migration to UIScene lifecycle\". Commit the changed AppDelegate and Info.plist.",
        docs: UISCENE_DOC,
    },
    RuleDoc {
        id: "APP-UISCENE-MANUAL",
        migration: Migration::UiScene,
        status: Status::Blocker,
        summary: "The app is not on UIScene yet and its AppDelegate is customized, so Flutter does not migrate it; apps built with Xcode 27 without UIScene fail to launch.",
        fix: "Conform AppDelegate to FlutterImplicitEngineDelegate, move GeneratedPluginRegistrant, method channels and platform views into `didInitializeImplicitFlutterEngine(_ engineBridge:)` (`GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)`), and copy the whole UIApplicationSceneManifest entry from the guide into ios/Runner/Info.plist (UISceneConfigurations with UISceneDelegateClassName FlutterSceneDelegate, UISceneConfigurationName flutter, storyboard Main).",
        docs: UISCENE_DOC,
    },
    RuleDoc {
        id: "APP-UISCENE-DISABLED",
        migration: Migration::UiScene,
        status: Status::Warning,
        summary: "UIScene is turned off (`_UIApplicationSceneManifest` in Info.plist) or its migration warning is hidden (`enable-uiscene-migration: false` in pubspec.yaml).",
        fix: "Temporary only: Xcode 27 requires UIScene. Remove the underscore and the pubspec setting once the app and its plugins are migrated.",
        docs: UISCENE_DOC,
    },
    RuleDoc {
        id: "APP-UISCENE-ROOT-VIEW-CONTROLLER",
        migration: Migration::UiScene,
        status: Status::Blocker,
        summary: "The AppDelegate reads window.rootViewController, which is not set yet under UIScene, so `as! FlutterViewController` can crash the app at launch.",
        fix: "Create method channels and platform views in didInitializeImplicitFlutterEngine, with `engineBridge.applicationRegistrar.messenger()` as the binary messenger, instead of the root view controller.",
        docs: UISCENE_DOC,
    },
    RuleDoc {
        id: "APP-UISCENE-READY",
        migration: Migration::UiScene,
        status: Status::Ready,
        summary: "The app declares UIApplicationSceneManifest and its AppDelegate does not read the root view controller.",
        fix: "Nothing to do.",
        docs: UISCENE_DOC,
    },
    RuleDoc {
        id: "MUI-LEGACY-IMPORT",
        migration: Migration::MaterialUi,
        status: Status::Warning,
        summary: "Imports package:flutter/material.dart or cupertino.dart, deprecated since Flutter 3.50.",
        fix: "For the app: `flutter pub add material_ui` (and/or cupertino_ui), then `dart fix --apply --code=migrate_design_widgets`. For a dependency: upgrade it, or wrap the app in MaterialUiCompatibilityBridge (MaterialApp.builder) until it migrates.",
        docs: MUI_DOC,
    },
    RuleDoc {
        id: "MUI-LEGACY-EXPORT",
        migration: Migration::MaterialUi,
        status: Status::Warning,
        summary: "Re-exports the in-SDK Material/Cupertino library, so its public API carries SDK Material types.",
        fix: "In the app: dart fix does not rewrite re-exports, so change `export 'package:flutter/material.dart'` to `export 'package:material_ui/material_ui.dart'` by hand (cupertino likewise). In a dependency: upgrade it; such packages must migrate before the app can pass material_ui types to them.",
        docs: MUI_DOC,
    },
    RuleDoc {
        id: "MUI-MIGRATED",
        migration: Migration::MaterialUi,
        status: Status::Ready,
        summary: "Depends on material_ui/cupertino_ui and no longer imports the in-SDK libraries.",
        fix: "Nothing to do.",
        docs: MUI_DOC,
    },
];

/// All rules as a Markdown reference (the source of docs/rules.md).
pub fn markdown() -> String {
    use crate::model::Migration;
    let mut o = String::from(
        "# FlutterReady rules\n\n\
         <!-- Generated by `ready explain --markdown`. Do not edit by hand: a test checks that this file is up to date. -->\n\n\
         Every finding has a stable rule id. Statuses: **blocker** (breaks the build or keeps the app on the legacy path), \
         **warning** (works today, with a caveat or a deprecation), **unknown** (the tool could not decide), **ready**.\n",
    );
    for m in Migration::ALL {
        o.push_str(&format!("\n## {}\n", m.title()));
        for r in RULES.iter().filter(|r| r.migration == m) {
            o.push_str(&format!(
                "\n### `{}`\n\n- **Status:** {}\n- **What it means:** {}\n- **How to fix:** {}\n- **Official guide:** <{}>\n",
                r.id, r.status, r.summary, r.fix, r.docs
            ));
        }
    }
    o
}

/// The documentation of a rule id, in any case.
pub fn find(id: &str) -> Option<&'static RuleDoc> {
    let id = id.trim().to_ascii_uppercase();
    RULES.iter().find(|r| r.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_findable() {
        let mut ids: Vec<_> = RULES.iter().map(|r| r.id).collect();
        ids.sort();
        let n = ids.len();
        ids.dedup();
        assert_eq!(n, ids.len());
        assert!(find("agp9-kgp-applied").is_some());
    }
}

#[cfg(test)]
mod coverage {
    /// docs/rules.md must match the catalog (regenerate with `ready explain --markdown > docs/rules.md`).
    #[test]
    fn rules_doc_is_up_to_date() {
        let doc = include_str!("../../docs/rules.md").replace("\r\n", "\n");
        assert_eq!(doc, super::markdown(), "docs/rules.md is stale: run `ready explain --markdown > docs/rules.md`");
    }

    /// Every rule id emitted anywhere in the sources must be documented.
    #[test]
    fn every_emitted_rule_is_documented() {
        let sources = [
            include_str!("agp9.rs"),
            include_str!("swiftpm.rs"),
            include_str!("material.rs"),
            include_str!("pagesize.rs"),
            include_str!("uiscene.rs"),
            include_str!("../project/uiscene.rs"),
            include_str!("uiscene/methods.rs"),
            include_str!("../project/mod.rs"),
            include_str!("../project/toolchain.rs"),
            include_str!("../plan/migrations.rs"),
        ];
        for src in sources {
            for piece in src.split('"').skip(1).step_by(2) {
                let is_rule =
                    ["AGP9-", "SPM-", "MUI-", "16K-", "APP-", "UISCENE-"].iter().any(|p| piece.starts_with(p))
                        && piece.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
                if is_rule {
                    assert!(super::find(piece).is_some(), "rule {piece} is not in the catalog");
                }
            }
        }
    }
}
