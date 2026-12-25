# Before and after: one real migration

[Français](../fr/before-after.md)

**`quote_app` went from 14 blockers to 4 in six changes, across 8 files. The 4 that are left all come from one plugin that has no ready version yet, and FlutterReady says so.**

| | Before | After |
|---|---|---|
| Blockers | 14 (in the app and 3 plugins) | 4 (all caused by `flutter_tts`) |
| Warnings | 5 | 2 |
| Plan | 13 steps | 7 steps |

## 1. The app

`quote_app` reads a quote aloud (`flutter_tts`), opens from `quoteapp://` links (`uni_links`) and shows toasts (`fluttertoast`). Its Android and iOS files are still close to what an older `flutter create` wrote: AGP 8.3.2, Gradle 8.14, `kotlin-android` in the app module, an AppDelegate with a method channel and no UIScene, and Swift Package Manager turned off in `pubspec.yaml`.

**What is real, what is not.** Every plugin is the real archive from pub.dev, at the version shown. Every scan below is the real output of FlutterReady 0.3.0 (rules 2026.12.5), run on 25 December 2026. Flutter itself was not run: there was no Flutter SDK on the machine, so the pub cache and the `pubspec.lock` were assembled by hand from pub.dev, and no build was made (see [What only a real build can confirm](#5-what-only-a-real-build-can-confirm)).

## 2. Before

```text
$ ready scan --online
 quote_app 2.3.0+41
 ~/apps/quote_app
 Flutter >=1.22.0 (pubspec) · AGP 8.3.2 · Gradle 8.14 · iOS 13.0 · SwiftPM in Xcode: no ·
 SwiftPM disabled in pubspec

 Summary
  ✖  16 KB pages              1 blocker
  ✖  AGP 9 / built-in Kotlin  4 blockers · 1 fixed by upgrading
  ✖  Swift Package Manager    3 blockers · 1 warning · 1 fixed by upgrading
  ✖  UIScene lifecycle        2 blockers · 1 warning
  ▲  material_ui              app + 1 package use SDK Material (deprecated) · 1 fixed by upgrading

 Plugins with native code
  Package          Version   16KB AGP9 SPM UIS MUI  Latest
  quote_app (app)  2.3.0+41  ✖    ✖    ▲   ✖   ▲
  flutter_tts      4.2.5     ●    ✖    ✖   ●   ·    up to date
  fluttertoast     8.2.12    ●    ✖    ✖   ▲   ▲    → 10.0.3 ▲
  uni_links        0.5.1     ●    ✖    ✖   ✖   ·    up to date
```

The 14 blockers: 6 in the app's own files, 3 in `flutter_tts`, 2 in `fluttertoast`, 3 in `uni_links`. Each one comes with its file and line in the full report.

## 3. The changes

Each change is a plan step that FlutterReady printed, applied by hand. The diffs are exact.

**1. Android: AGP 9.3.1, Gradle 9.5.0, Kotlin Gradle Plugin 2.4.20.** Fixes `APP-AGP-BELOW-8-5-1` (AGP below 8.5.1 does not 16 KB-align native libraries), `APP-AGP-BELOW-FLUTTER-MIN` and `APP-GRADLE-BELOW-FLUTTER-MIN` (Flutter 3.50 refuses to build below AGP 9.1.1 and Gradle 9.3.1), and the Kotlin Gradle Plugin warning. These are the versions of Flutter 3.50's template.

```diff
--- a/android/settings.gradle.kts
+++ b/android/settings.gradle.kts
-    id("com.android.application") version "8.3.2" apply false
-    id("org.jetbrains.kotlin.android") version "2.1.0" apply false
+    id("com.android.application") version "9.3.1" apply false
+    id("org.jetbrains.kotlin.android") version "2.4.20" apply false
--- a/android/gradle/wrapper/gradle-wrapper.properties
+++ b/android/gradle/wrapper/gradle-wrapper.properties
-distributionUrl=https\://services.gradle.org/distributions/gradle-8.14-all.zip
+distributionUrl=https\://services.gradle.org/distributions/gradle-9.5.0-all.zip
--- a/android/gradle.properties
+++ b/android/gradle.properties
+android.builtInKotlin=false
+android.newDsl=false
```

The Flutter tool adds the two `gradle.properties` lines itself. Check that they are there: built-in Kotlin must stay off while a plugin still applies the Kotlin Gradle Plugin.

**2. App module: `kotlinOptions` becomes `kotlin { compilerOptions }`.** This is one part of the plan's last AGP 9 step for `APP-KGP-APPLIED`, written exactly as in the [official guide](https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin/for-app-developers). It is safe to do now: while `kotlin-android` is applied, the Kotlin Gradle Plugin reads the `kotlin { compilerOptions }` block too.

```diff
--- a/android/app/build.gradle.kts
+++ b/android/app/build.gradle.kts
@@ android {
-    kotlinOptions {
-        jvmTarget = JavaVersion.VERSION_17.toString()
-    }
@@
+kotlin {
+    compilerOptions {
+        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
+    }
+}
```

We kept `id("kotlin-android")`, and so does the plan: it keeps the removal for its final switch, the step "Turn on built-in Kotlin and remove kotlin-android from the app". The guide says to turn built-in Kotlin on only once every plugin has migrated, and `flutter_tts` has not. While built-in Kotlin is off, `kotlin-android` is what compiles the app's own `MainActivity.kt`. It goes the day `flutter_tts` migrates.

**3. iOS: the AppDelegate moves to UIScene.** Fixes `APP-UISCENE-MANUAL` (Flutter does not migrate a customized AppDelegate, and apps built with Xcode 27 without UIScene fail to launch) and `APP-UISCENE-ROOT-VIEW-CONTROLLER` (`window` is not set yet under UIScene, so the `as!` cast can crash at launch). The code follows the [official UIScene guide](https://docs.flutter.dev/release/breaking-changes/uiscenedelegate).

```diff
--- a/ios/Runner/AppDelegate.swift
+++ b/ios/Runner/AppDelegate.swift
-@objc class AppDelegate: FlutterAppDelegate {
+@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
   override func application(
     _ application: UIApplication,
     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
   ) -> Bool {
-    GeneratedPluginRegistrant.register(with: self)
+    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
+  }
+
+  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
+    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
 
-    let controller = window?.rootViewController as! FlutterViewController
     let channel = FlutterMethodChannel(
       name: "quote_app/haptics",
-      binaryMessenger: controller.binaryMessenger
+      binaryMessenger: engineBridge.applicationRegistrar.messenger()
     )
     ...
-
-    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
   }
```

`ios/Runner/Info.plist` gets the `UIApplicationSceneManifest` entry from the guide, copied whole: `UIApplicationSupportsMultipleScenes` false, and one `UIWindowSceneSessionRoleApplication` configuration with `UISceneClassName` `UIWindowScene`, `UISceneDelegateClassName` `FlutterSceneDelegate`, `UISceneConfigurationName` `flutter` and `UISceneStoryboardFile` `Main` (21 lines).

**4. `uni_links` is replaced by `app_links`.** Fixes the 3 `uni_links` blockers: `AGP9-NAMESPACE-MISSING`, `SPM-MISSING` and `UISCENE-APP-DELEGATE-ONLY` (it only listens to app-delegate link events, which UIScene no longer sends). The scan says "no ready version yet" because 0.5.1 is the last one. pub.dev marks `uni_links` as discontinued and names `app_links` as its replacement, and `ready check app_links` shows 7.2.2 ready for all five migrations.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
-  uni_links: ^0.5.1
+  app_links: ^7.2.2
--- a/lib/main.dart
+++ b/lib/main.dart
-import 'package:uni_links/uni_links.dart';
+import 'package:app_links/app_links.dart';
@@
-  StreamSubscription<Uri?>? _links;
+  StreamSubscription<Uri>? _links;
@@
-    _links = uriLinkStream.listen(_open);
-    getInitialUri().then(_open);
+    // app_links also sends the link that opened the app.
+    _links = AppLinks().uriLinkStream.listen(_open);
```

**5. `fluttertoast` 8.2.12 becomes 10.0.3.** Fixes `AGP9-KGP-APPLIED`, `SPM-MISSING` and the package's `MUI-LEGACY-IMPORT`. The `--online` scan found this version (`→ 10.0.3` in the table), and the plan gave the command: `flutter pub upgrade --major-versions fluttertoast`.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
-  fluttertoast: ^8.2.12
+  fluttertoast: ^10.0.3
```

**6. The app imports `material_ui`.** Fixes the app's `MUI-LEGACY-IMPORT` (in-SDK Material is deprecated since Flutter 3.50). The plan says `flutter pub add material_ui`, then `dart fix --apply --code=migrate_design_widgets`. On this app, that is one dependency and one import line.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
+  material_ui: ^1.14.0
--- a/lib/main.dart
+++ b/lib/main.dart
-import 'package:flutter/material.dart';
+import 'package:material_ui/material_ui.dart';
```

In all: 8 files, about 70 changed lines, 21 of them the `Info.plist` entry. In the Dart code, only the imports and the link listener changed.

## 4. After

```text
$ ready scan --online
 quote_app 2.3.0+41
 ~/apps/quote_app
 Flutter >=3.47.0 (pubspec) · AGP 9.3.1 · Gradle 9.5.0 · built-in Kotlin: off · iOS 13.0 ·
 SwiftPM in Xcode: no · SwiftPM disabled in pubspec

 Summary
  ●  16 KB pages              ready
  ✖  AGP 9 / built-in Kotlin  2 blockers
  ✖  Swift Package Manager    1 blocker · 1 warning
  ▲  UIScene lifecycle        1 warning
  ●  material_ui              ready

 Plugins with native code
  Package          Version   16KB       AGP9       SwiftPM    UIScene    material_ui  Latest
  quote_app (app)  2.3.0+41  ·          ✖ blocker  ▲ warning  ● ready    ● ready
  app_links        7.2.2     ● ready    ● ready    ● ready    ● ready    ·
  flutter_tts      4.2.5     ● ready    ✖ blocker  ✖ blocker  ● ready    ·            up to date
  fluttertoast     10.0.3    ● ready    ● ready    ● ready    ▲ warning  ● ready      up to date

 Blockers
  quote_app 2.3.0+41
    ✖ APP-KGP-APPLIED  The app module applies kotlin-android
  flutter_tts 4.2.5  → no ready version yet
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
    ✖ SPM-MISSING  ios: no Package.swift (CocoaPods only)
    ✖ SPM-MISSING  macos: no Package.swift (CocoaPods only)
```

**What is left, honestly:**

- **`flutter_tts` 4.2.5** is the latest version, and it still applies `kotlin-android` and has no `Package.swift`. It builds today with built-in Kotlin off and through CocoaPods. To go further: ask the maintainers, use a fork (`ready explain AGP9-KGP-APPLIED` gives the exact change), or replace the plugin. Run `ready check flutter_tts` from time to time.
- **The app's `kotlin-android`** and **`enable-swift-package-manager: false`** stay until `flutter_tts` moves. The plan keeps these steps for later: turn on built-in Kotlin and remove `kotlin-android` in one change, then Swift Package Manager.
- **`fluttertoast` 10.0.3** uses single-window iOS APIs that UIScene deprecates (`UISCENE-DEPRECATED-WINDOW-API`). A warning: nothing breaks today.
- **"Next step: Check that Flutter is 3.50.2 or later"** stays on top of both plans because no Flutter SDK was installed here. On your machine, after `flutter pub get`, the scan reads your version.

## 5. What only a real build can confirm

FlutterReady reads files. It does not run Gradle or Xcode. On Flutter 3.50.2 or later, run `ready verify-build` (or `flutter build apk --debug` and `flutter build ios --no-codesign --debug`) to prove that the Android setup above builds, with built-in Kotlin off and `flutter_tts` on the Kotlin Gradle Plugin. Then run the app on an iPhone and open a `quoteapp://` link, with the app closed and with it open, to check `app_links` and the method channel under UIScene. For 16 KB pages, check the release APK with `zipalign -c -P 16 -v 4`.

## 6. Reproduce it

Check every package claim yourself, online, in a few seconds each:

```sh
ready check uni_links            # 3 blockers, including UISCENE-APP-DELEGATE-ONLY
ready check app_links            # ready for all five migrations
ready check fluttertoast@8.2.12  # AGP9, SwiftPM blockers
ready check fluttertoast         # 10.0.3: one UIScene warning
ready check flutter_tts          # 4.2.5: still blocks AGP 9 and SwiftPM
```

To scan the app yourself, create a Flutter app with the files shown in the diffs, run `flutter pub get`, then `ready scan --online`. Versions of the packages pulled in by these plugins can differ slightly from ours, depending on the day you resolve them.

Without Flutter, we did this:

1. Wrote the app's files: `pubspec.yaml`, `lib/main.dart`, the Android Gradle files, `AppDelegate.swift`, `Info.plist`, and a reduced `project.pbxproj` with `IPHONEOS_DEPLOYMENT_TARGET = 13.0`.
2. Picked the newest version of each transitive package that fits every constraint, like pub does. Before: `flutter_tts` 4.2.5, `uni_links` 0.5.1 (`uni_links_platform_interface` 1.0.0, `uni_links_web` 0.1.0), `fluttertoast` 8.2.12, `plugin_platform_interface` 2.1.8, `meta` 1.19.0, `web` 1.1.2. After: `flutter_tts` 4.2.5, `app_links` 7.2.2 (`app_links_linux` 1.0.5, `app_links_platform_interface` 2.0.4, `app_links_web` 1.0.5), `fluttertoast` 10.0.3, `material_ui` 1.14.0 (`cupertino_ui` 1.1.8, `collection` 1.19.1, `intl` 0.20.3, `clock` 1.1.3, `path` 1.9.1, `material_color_utilities` 0.13.1, `vector_math` 2.4.4), and the same `plugin_platform_interface`, `meta` and `web`.
3. Downloaded those archives from pub.dev into a folder laid out like a pub cache (`hosted/pub.dev/<name>-<version>/`), wrote the matching `pubspec.lock`, and ran:

   ```sh
   COLUMNS=100 ready scan --no-color --online --pub-cache <that folder> quote_app
   ```
