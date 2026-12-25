# <img src="../assets/logo.svg" alt="" width="40" align="center"> FlutterReady user guide

This guide takes you from zero to a migrated app, one step at a time. You do not need to know Rust, Gradle, CocoaPods or Swift Package Manager. Every command below can be copied as it is.

FlutterReady is a program called `ready`. It reads your app's `pubspec.lock`, opens every plugin your app uses (the ones you added and the ones they pull in), and tells you which plugin blocks which migration, with the file and the line. Then it gives you an ordered plan. It never changes your project.

- [How do I…?](#how-do-i)
- [0. Install](#0-install)
  - [Update FlutterReady](#update-flutterready)
- [1. Prepare your app](#1-prepare-your-app)
- [2. Your first scan](#2-your-first-scan)
- [3. Read the plan step by step](#3-read-the-plan-step-by-step)
  - [Flutter 3.50 Android minimums, step by step](#flutter-350-android-minimums-step-by-step)
  - [UIScene (iOS), step by step](#uiscene-ios-step-by-step)
- [4. Fix a blocker](#4-fix-a-blocker)
- [5. Verify with a real build](#5-verify-with-a-real-build)
- [6. Put it in CI](#6-put-it-in-ci)
- [7. FAQ and troubleshooting](#7-faq-and-troubleshooting)
- [8. Reference](#8-reference)
  - [Scan an app in a monorepo or a pub workspace](#scan-an-app-in-a-monorepo-or-a-pub-workspace)
  - [Get the result as JSON](#get-the-result-as-json)
  - [Network, offline and proxies](#network-offline-and-proxies)
  - [Check your own plugin (plugin authors)](#check-your-own-plugin-plugin-authors)
  - [Report a wrong result, or help us test](#report-a-wrong-result-or-help-us-test)

**The five migrations in one minute.** In 2026 the Flutter ecosystem changed five things at the same time:

1. **Android 16 KB memory pages.** Google Play blocks app updates without 16 KB support from 1 February 2027.
2. **Android Gradle Plugin (AGP) 9 and built-in Kotlin.** One plugin that still applies the old Kotlin Gradle Plugin stops the whole Android build once built-in Kotlin is on. Flutter 3.50 also refuses to build below AGP 9.1.1 and Gradle 9.3.1.
3. **Swift Package Manager (SwiftPM) on iOS and macOS.** It is the default since Flutter 3.44, and the CocoaPods registry became read-only on 2 December 2026.
4. **The UIScene lifecycle on iOS.** UIScene is the way iOS starts an app and tells it about events such as an opened link. Apps built with Xcode 27 (iOS 27 SDK) must use it, or they fail to launch.
5. **Material and Cupertino move out of the SDK** into the `material_ui` and `cupertino_ui` packages. The SDK versions are deprecated since Flutter 3.50.

Your own code is usually quick to migrate. The slow part is checking every plugin. That is what FlutterReady does.

## How do I…?

One line per task. Each link opens the section with the steps.

- **Install FlutterReady:** [0. Install](#0-install)
- **Update FlutterReady:** [Update FlutterReady](#update-flutterready)
- **Uninstall it:** [Uninstall](../install.md#uninstall), on the install page
- **Scan my app:** [1. Prepare your app](#1-prepare-your-app), then [2. Your first scan](#2-your-first-scan)
- **Scan one app of a monorepo or a pub workspace:** [Scan an app in a monorepo or a pub workspace](#scan-an-app-in-a-monorepo-or-a-pub-workspace)
- **Read the plan:** [3. Read the plan step by step](#3-read-the-plan-step-by-step)
- **Understand a rule (`ready explain`):** [Blockers](#blockers), and every rule in [the rules reference](../rules.md)
- **Check one pub.dev package before I add it:** [Checking a package before you add it](#checking-a-package-before-you-add-it)
- **Fix a blocker, or use a fork with `dependency_overrides`:** [4. Fix a blocker](#4-fix-a-blocker)
- **Prove it with a real build:** [5. Verify with a real build](#5-verify-with-a-real-build)
- **Fail CI while a blocker remains (`--fail-on`):** [6. Put it in CI](#6-put-it-in-ci)
- **Get the result as JSON:** [Get the result as JSON](#get-the-result-as-json)
- **Work offline, or behind a proxy:** [Network, offline and proxies](#network-offline-and-proxies)
- **Add the badge to my plugin:** [Add the badge to your plugin](#add-the-badge-to-your-plugin)
- **Check my own plugin, as its author:** [Check your own plugin (plugin authors)](#check-your-own-plugin-plugin-authors)
- **Connect an AI agent (MCP):** [Connect your agent](../agents.md#connect-your-agent), on the agents page
- **Migrate an iOS app to UIScene:** [UIScene (iOS), step by step](#uiscene-ios-step-by-step)
- **Meet Flutter 3.50's Android minimums (AGP, Gradle, Kotlin):** [Flutter 3.50 Android minimums, step by step](#flutter-350-android-minimums-step-by-step)
- **Report a wrong result, a crash or an idea (`ready report`):** [Report a wrong result, or help us test](#report-a-wrong-result-or-help-us-test)
- **Help test FlutterReady:** [The 5-minute test](../testing.md#the-5-minute-test)

## 0. Install

Run one command. It downloads the `ready` binary for your system and checks its SHA-256 checksum.

**macOS and Linux:**

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

**With Rust 1.88 or later, on any system:**

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

**Manual download:** binaries for Linux (x86_64, aarch64), macOS (x86_64, aarch64) and Windows (x86_64), with a `SHA256SUMS` file, are on the [releases page](https://github.com/ababacarcisse/flutterready/releases). Put `ready` (`ready.exe` on Windows) in a folder on your `PATH`.

Check that it works. On Windows, open a **new** terminal first, so it sees the updated `PATH`.

```sh
ready --version
```

You should see `ready 0.5.0` or a later version. If the command is not found, or for a manual download, a pinned version, proxies, updates and uninstall, read [the install page](../install.md).

### Update FlutterReady

New releases add rules and fix wrong results. To update:

1. Check your version:

   ```sh
   ready --version
   ```

2. Look at the latest version on [the latest release page](https://github.com/ababacarcisse/flutterready/releases/latest), or print it in a terminal:

   ```sh
   curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
   ```

3. Run the install command again. It replaces the old binary with the latest release.

   ```sh
   curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
   ```

   ```powershell
   irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
   ```

   On Windows, open a new terminal after it.
4. Check again with `ready --version`.

Good to know:

- **Installed with `cargo install`?** Update with `cargo install --git https://github.com/ababacarcisse/flutterready --locked --force`. If you also ran the installer, you have two `ready` binaries and the old one may run first. `command -v ready` (or `Get-Command ready -All` on Windows) shows which one runs.
- **Using the MCP server?** Restart your AI client, or the `flutterready` server in its MCP settings, so it runs the new binary.
- **Nothing to clear.** Cached analyses of pub.dev packages are kept per rules version, so new rules analyse them again.

A pinned version, going back to an older one, the PowerShell version of step 2 and the two-binaries fix: [Update FlutterReady](../install.md#update-flutterready) on the install page.

## 1. Prepare your app

Go to your Flutter app, the folder that contains `pubspec.yaml`, and download its dependencies:

```sh
cd ~/apps/shop_app
flutter pub get
```

Why this matters:

- `flutter pub get` writes `pubspec.lock`, the exact list of every package and version your app uses. FlutterReady reads it.
- It also downloads each package into your pub cache (`~/.pub-cache` on macOS and Linux, `%LOCALAPPDATA%\Pub\Cache` on Windows). FlutterReady reads the package files there.
- It writes `.dart_tool/package_config.json`, which tells FlutterReady where your Flutter SDK is, so it can read your Flutter version.

Run it again whenever you change `pubspec.yaml`. FlutterReady itself never writes anything in your project.

## 2. Your first scan

```sh
ready scan --online
```

`--online` asks pub.dev for the latest version of each package that is not ready, and analyses it. That is how the report can say "upgrade to 0.11.2 and this is fixed". Without `--online`, the scan is fully offline and sends nothing anywhere.

The output has a few short sections, most important first. The excerpts below come from the sample app in [`tests/fixtures/legacy_app`](../../tests/fixtures/legacy_app), an app that has not migrated anything yet. You can run the same scan from a clone of the repository, offline, with `ready scan tests/fixtures/legacy_app --pub-cache tests/fixtures/pub_cache --index tests/fixtures/index.json` (the sample index stands in for `--online`).

### The header

```
 FlutterReady 0.5.0 · rules 2026.12.6

 shop_app 1.4.0+12
 ~/apps/shop_app
 Flutter >=3.35.0 (pubspec) · AGP 8.3.2 · Gradle 8.4 · iOS 12.0 · SwiftPM in Xcode: no
```

The facts about your app: its Flutter version (the installed one when FlutterReady can read it, otherwise the constraint from `pubspec.yaml`), its AGP and Gradle versions, its iOS deployment target, and whether the Xcode project already uses Swift Package Manager.

### The summary

```
 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ?  UIScene lifecycle        2 unknown
  ▲  material_ui              app + 1 package use SDK Material (deprecated)
  →  Next step: Check that Flutter is 3.50.2 or later
```

One line per migration with its worst status and the counts. "1 fixed by upgrading" means a newer version of one package removes a blocker. The last line is the first step of the plan: start there.

### The table

```
 Plugins with native code
  Package             Version   16KB       AGP9       SwiftPM    UIScene    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ? unknown  ·            → 0.11.2 ready
  forked_plugin       0.3.0     ● ready    ▲ warning  ·          ·          ·
  local_tools         0.0.1     ▲ warning  ● ready    ·          ·          ·
  old_vibration       1.7.7     ● ready    ✖ blocker  ✖ blocker  ● ready    ·
  scanner_sdk         2.1.0     ✖ blocker  ● ready    ✖ blocker  ? unknown  ·            up to date
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready    ● ready
  url_opener_android  6.3.14    ● ready    ● ready    ·          ·          ·
  ● ready  ▲ warning  ✖ blocker  ? unknown  · not concerned
  3 packages with nothing native to report are hidden (--all shows them)
```

One row per plugin with native code, plus any package with a problem. One column per migration. The **first row is your app itself**: its own `android/app/build.gradle`, its iOS deployment target, its own imports.

| Symbol | Status | Meaning |
|---|---|---|
| ● | ready | Nothing to do for this migration. |
| ▲ | warning | Works today, with a caveat or a deprecation. Plan it. |
| ✖ | blocker | Breaks the build, or keeps your app on the old path. Fix it before you switch the migration on. |
| ? | unknown | FlutterReady could not decide (missing files, unusual layout). Check by hand or with a real build. |
| · | not concerned | The migration does not apply (for example, a pure Dart package has no Android code). |

The **Latest** column says what the newest version would change: `→ 0.11.2 ready` (upgrade and it is fixed), `up to date` (you already have the newest version), or nothing when the package is ready or was not checked. On a narrow terminal the table shows symbols only.

### Blockers

```
 Blockers
  shop_app 1.4.0+12
    ✖ APP-KGP-APPLIED  The app module applies kotlin-android
      android/app/build.gradle:3  id "kotlin-android"
    ✖ APP-AGP-BELOW-8-5-1  AGP 8.3.2 does not 16 KB-align uncompressed native libraries
      android/settings.gradle
    ✖ APP-AGP-BELOW-FLUTTER-MIN  AGP 8.3.2 is below Flutter 3.50's minimum (9.1.1)
      android/settings.gradle(.kts)
    ✖ APP-GRADLE-BELOW-FLUTTER-MIN  Gradle 8.4 is below Flutter 3.50's minimum (9.3.1)
      android/gradle/wrapper/gradle-wrapper.properties
  camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
      android/build.gradle:24  apply plugin: 'kotlin-android'
      android/build.gradle:37  kotlinOptions {
    ✖ SPM-MISSING  ios: no Package.swift (CocoaPods only)
      ios/camera_legacy.podspec
  scanner_sdk 2.1.0  → no ready version yet
    ✖ 16K-UNALIGNED-SO  Bundles 64-bit native libraries not aligned to 16 KB
      android/src/main/jniLibs/arm64-v8a/libscanner.so  LOAD align 0x1000
```

Your app's own blockers come first. Then each blocked package, what upgrading would do, and each blocker: its **rule id** (`AGP9-KGP-APPLIED`), a title, and the evidence (file and line inside the package). To learn what a rule means and how to fix it:

```sh
ready explain AGP9-KGP-APPLIED
```

```
AGP9-KGP-APPLIED · AGP 9 / built-in Kotlin · blocker

The plugin applies the Kotlin Gradle Plugin (kotlin-android). It builds on AGP 9 only with android.builtInKotlin=false and blocks built-in Kotlin for the whole app.

Fix: Upgrade to a plugin version that removed kotlin-android. If none exists: fork it, remove `kotlin-android`/`org.jetbrains.kotlin.android`, replace `android { kotlinOptions { jvmTarget = ... } }` with a top-level `kotlin { compilerOptions { jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17 } }`, then point dependency_overrides at the fork and send the change upstream.

Guide: https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin/for-plugin-authors
```

Every rule is listed in [docs/rules.md](../rules.md).

### Warnings and unknowns, material_ui, Problems

```
 Warnings and unknowns
  ▲ shop_app 1.4.0+12       AGP9     Kotlin Gradle Plugin 1.9.22 is below Flutter 3.50's minimum
                                     (2.4.10)
  ? camera_legacy 0.10.5+9  UIScene  iOS: native code declared but no readable Swift or Objective-C
                                     source
  ▲ forked_plugin 0.3.0     AGP9     Applies kotlin-android only under a condition

 material_ui  (deprecated since Flutter 3.50, still builds)
  Your app   1 import in 1 file
  Packages   not checked: fancy_widgets (--online checks them)

 Problems
  ? vanished_pkg 0.1.0  not found locally: run `flutter pub get` first
```

- **Warnings and unknowns** come one per line. A warning (`▲`) does not break the build today. An unknown (`?`) is something FlutterReady could not decide, here an iOS plugin that ships no readable source: check it with a real build.
- **material_ui** sums up your app's imports in one line and lists the packages that still import Material from the SDK, with the version that fixes them when there is one.
- **Problems** lists packages FlutterReady could not read. The usual fix is `flutter pub get`.

### Notes

```
 Notes
  · 1 package used only by dev dependencies (tests, tooling) was skipped; --include-dev shows it.
  · Static analysis only: native libraries from Maven/CocoaPods dependencies and runtime behaviour
    are not checked. Confirm with `ready verify-build`.
```

Packages that only your tests use do not ship in your app, so they are left out. The same goes for packages that come pinned with the Flutter SDK. `--include-dev` shows both. See [the FAQ](#7-faq-and-troubleshooting) for what these notes mean.

### Display options

- `ready scan --all` also shows pure Dart packages with nothing to report.
- `ready scan --verbose` shows every finding, ready ones included, with up to ten lines of evidence.
- `--no-color` or `NO_COLOR=1` turns colors off. Output sent to a file or a pipe never has colors.
- `--ascii` replaces the symbols with `[OK] [!!] [XX] [?] -`, for terminals that cannot show them.

## 3. Read the plan step by step

The plan is at the end of `ready scan`. To see only the plan:

```sh
ready plan --online
```

The steps always come in this order:

1. **Flutter**: get a recent enough Flutter.
2. **Packages**: one step that upgrades every package whose newer version fixes something.
3. **Android build tools** (shown as `[AGP9]`): move the app to the AGP, Gradle and Kotlin Gradle Plugin versions that Flutter 3.50 needs. It comes before the other Android steps, because Flutter 3.50 refuses to build below these versions, and those steps end with a build.
4. **16KB**: 16 KB pages, the first migration because of the Google Play deadline.
5. **AGP9**: built-in Kotlin.
6. **SwiftPM**: Swift Package Manager.
7. **UIScene**: the iOS app lifecycle that Xcode 27 requires.
8. **material_ui**: last, because the SDK libraries still build.

A step appears only when it is needed: for example, an app that already meets Flutter 3.50's Android minimums has no Android build tools step.

A step is **blocking** when it must be done before you switch that migration on. Do the steps in order. After each step, run `ready scan` again: the plan updates itself.

### Step "Flutter"

```
   1  [Flutter]      Check that Flutter is 3.50.2 or later
                     $ flutter --version
                     The installed Flutter version could not be read (run `flutter pub get` so
                     .dart_tool/package_config.json points at the SDK). Releases this plan relies
                     on: 3.44 (AGP 9 with android.builtInKotlin=false, Swift Package Manager by
                     default); 3.47 (android.builtInKotlin=true, material_ui / cupertino_ui 1.0);
                     3.50 (needs AGP 9.1.1+ and Gradle 9.3.1+, in-SDK Material/Cupertino
                     deprecated); 3.50.2 (flutter gen-l10n generates material_ui / cupertino_ui
                     delegates; 3.50.0 and 3.50.1 still use the deprecated ones).
```

When FlutterReady can read your installed Flutter version and it is older than 3.50.2, the step says "Upgrade Flutter to 3.50.2 or later" and gives `flutter upgrade`. When it cannot read the version (here, the sample app has no `.dart_tool` folder), it asks you to check with `flutter --version`. When your Flutter is already 3.50.2 or later, there is no Flutter step. The detail lists which Flutter release each later step needs.

### Step "Packages"

```
   2  [Packages]     Upgrade 1 package to versions that fix their findings
                     $ flutter pub upgrade --major-versions --dry-run camera_legacy
                     $ flutter pub upgrade --major-versions camera_legacy
                     camera_legacy  0.10.5+9 → 0.11.2  fixes AGP9, SwiftPM
                     A new major version can change APIs: read the changelogs and run your tests.
                     Run the dry run first: it changes nothing and names any constraint that blocks
                     the upgrade.
```

One line per package: its current version, the version that fixes it, and which migrations it fixes. A transitive package also shows `via`, the direct dependency of your app that brings it in.

Do it in this order:

1. **Run the `--dry-run` command first.** It changes nothing. It shows whether pub can find versions that fit together. A failed real run can leave `pubspec.yaml` rewritten, so the dry run is the safe first try.
2. **If the dry run fails**, pub names the package in the way. The plan lists the packages your `pubspec.yaml` pins to one exact version (for example `pdf: 3.12.0`), the most common cause. Add the package pub names to both commands and try again.
3. **Run the real command** (the same one without `--dry-run`).
4. **Transitive packages** get a plain `flutter pub upgrade <name>`. They can only move inside the range their parent allows. If one does not reach the version, upgrade its `via` parent instead.
5. **Read the changelogs** of new major versions, then run `flutter analyze` and your tests.

### Step "Android build tools"

```
   3  [AGP9]         Move the app to AGP 9.3.1, Gradle 9.5.0, Kotlin Gradle Plugin 2.4.20 (required
                     by Flutter 3.50)
                     $ flutter build apk --debug
                     Flutter 3.50 refuses to build below AGP 9.1.1 and Gradle 9.3.1. AGP 9.3.1 needs
                     Gradle 9.5 or later. Below Kotlin Gradle Plugin 2.4.10, Gradle raises the
                     version to 2.4.10 and Flutter logs a warning; only a strict constraint fails.
                     These are the versions of Flutter 3.50's template. Set in
                     android/settings.gradle.kts, id("com.android.application") version "9.3.1"
                     apply false; in android/gradle/wrapper/gradle-wrapper.properties, a
                     distributionUrl ending in gradle-9.5.0-all.zip; in android/settings.gradle.kts,
                     id("org.jetbrains.kotlin.android") version "2.4.20" apply false (in a Groovy
                     settings.gradle, the same line without parentheses). Keep
                     android.builtInKotlin=false and android.newDsl=false in
                     android/gradle.properties (the Flutter tool adds them) while plugins migrate.
```

This step comes right after the package upgrades and before every 16KB step. Flutter 3.50 stops the build below AGP 9.1.1 and Gradle 9.3.1, so the check builds of the next steps could not run before it. It also takes the app well past AGP 8.5.1, the version that 16 KB pages need.

The title names only the tools to change, and the detail gives one reason for each:

- **AGP** below 9.1.1 (or AGP 10, which Flutter 3.50 does not support yet): Flutter 3.50 refuses to build.
- **Gradle** below 9.3.1: Flutter 3.50 refuses to build. Gradle is also raised when AGP moves to 9.3.1, which needs Gradle 9.5 or later.
- **Kotlin Gradle Plugin** below 2.4.10: Gradle raises it to 2.4.10 and Flutter logs a warning; only a strict version constraint below 2.4.10 fails.

The target versions are the ones in Flutter 3.50's template: AGP 9.3.1, Gradle 9.5.0 and Kotlin Gradle Plugin 2.4.20. The detail shows the Kotlin DSL lines (`settings.gradle.kts`); in a Groovy `settings.gradle`, write the same line without parentheses. When only the Kotlin Gradle Plugin is too old, the title says "recommended by Flutter 3.50" instead of "required", and the step is not blocking. Once `android.builtInKotlin=true` is set, FlutterReady no longer reports the Kotlin Gradle Plugin version.

### Flutter 3.50 Android minimums, step by step

Flutter 3.50 checks your Android build tools before it builds. Below these versions, the build stops with an error. `flutter upgrade` and `flutter build` do not change these files for you.

| Tool | Build fails below | Flutter 3.50 template | FlutterReady rule |
|---|---|---|---|
| Android Gradle Plugin (AGP) | 9.1.1 | 9.3.1 | `APP-AGP-BELOW-FLUTTER-MIN` (blocker) |
| Gradle | 9.3.1 | 9.5.0 | `APP-GRADLE-BELOW-FLUTTER-MIN` (blocker) |
| Kotlin Gradle Plugin (KGP), when your app applies it | 2.4.10 | 2.4.20 | `APP-KGP-BELOW-FLUTTER-MIN` (warning: Gradle raises a lower version by itself, only a strict version constraint fails; not reported once `android.builtInKotlin=true`) |
| AGP 10 or later | not supported | | `APP-AGP-10-UNSUPPORTED` (blocker) |

1. Open `android/settings.gradle.kts` (or `android/settings.gradle`). In the `plugins { }` block, set the AGP line to:

   ```kotlin
   id("com.android.application") version "9.3.1" apply false
   ```

   In a Groovy `settings.gradle`, the same line is `id "com.android.application" version "9.3.1" apply false`.
2. In the same block, if there is a Kotlin line, set it to:

   ```kotlin
   id("org.jetbrains.kotlin.android") version "2.4.20" apply false
   ```

   Once built-in Kotlin is on and no module applies `kotlin-android`, you can delete this line.
3. Open `android/gradle/wrapper/gradle-wrapper.properties` and set:

   ```properties
   distributionUrl=https\://services.gradle.org/distributions/gradle-9.5.0-all.zip
   ```

   Keep the `\:` as it is. AGP 9.3.1 needs Gradle 9.5.0 or later.
4. Leave `android.builtInKotlin=false` and `android.newDsl=false` in `android/gradle.properties` until every plugin is ready.
5. Check your Java: Gradle 9 needs Java 17 or later. `flutter doctor -v` shows the Java that Flutter uses.
6. Build, then scan again:

   ```sh
   flutter build apk --debug
   ready scan
   ```

If your app is on AGP 10, go back to 9.3.1: Flutter 3.50 does not support it yet. Official page: <https://docs.flutter.dev/release/breaking-changes/android-build-tool-minimum-versions>.

### Steps "16KB"

```
   4  [16KB]         1 package bundling native libraries not aligned to 16 KB has no ready version
                     yet
                     scanner_sdk
   5  [16KB]         Check the release build for 16 KB alignment
                     $ flutter build apk --release
                     $ zipalign -c -P 16 -v 4 build/app/outputs/flutter-apk/app-release.apk
```

New Android devices can use 16 KB memory pages. Native libraries (`.so` files) must be built for that. FlutterReady opens every 64-bit library a plugin ships, also inside `.aar` files, and checks its alignment. It also flags native code built with an NDK older than r28, and apps on AGP older than 8.5.1. When the app is also below Flutter 3.50's AGP minimum, as here, the Android build tools step (step 3) already moves it well past 8.5.1, so the plan has no separate 16KB step for AGP. Libraries downloaded from Maven during the build are invisible to a static scan, so the last step checks the real release APK with `zipalign`.

### Steps "AGP9"

```
   6  [AGP9]         1 package blocking built-in Kotlin (kotlin-android, missing namespace or
                     removed plugins): check for a newer version
                     old_vibration
   7  [AGP9]         Turn on built-in Kotlin and remove kotlin-android from the app
                     $ flutter build apk --debug
```

AGP 9 compiles Kotlin itself ("built-in Kotlin"). Plugins must stop applying the separate Kotlin Gradle Plugin (`kotlin-android`). The path has two stages:

- **First, the versions Flutter 3.50 requires** (step 3, before the 16KB steps): AGP 9.3.1 and Gradle 9.5.0, with built-in Kotlin still off. The Flutter tool adds `android.builtInKotlin=false` to `gradle.properties` for you. Keep it while plugins migrate. The exact lines to change are in [Flutter 3.50 Android minimums, step by step](#flutter-350-android-minimums-step-by-step).
- **Then, with Flutter 3.47 and later:** set `android.builtInKotlin=true` in `android/gradle.properties`, but only when no plugin blocker is left. One unmigrated plugin breaks the whole build.

Your app's own module counts too, but it moves last. Step 7 removes `kotlin-android` from `android/app/build.gradle(.kts)`, and replaces `android { kotlinOptions { ... } }` with `kotlin { compilerOptions { ... } }`, in the same change that sets `android.builtInKotlin=true`. While built-in Kotlin is off, the app's own Kotlin code (`MainActivity.kt`) still needs the Kotlin Gradle Plugin: remove `kotlin-android` earlier and that code no longer compiles. Plugins that apply the Kotlin Gradle Plugin only when built-in Kotlin is off use the recommended dual setup: they are reported as ready.

### Steps "SwiftPM"

```
   8  [SwiftPM]      Raise the iOS deployment target to 14.0
                     old_vibration, share_modern
   9  [SwiftPM]      1 package not ready for Swift Package Manager has no ready version yet
                     scanner_sdk
  10  [SwiftPM]      Build iOS with Swift Package Manager
                     $ flutter config --enable-swift-package-manager
                     $ flutter build ios --no-codesign --debug
```

A plugin supports SwiftPM when it has a `Package.swift` in `ios/<plugin_name>/`, `macos/<plugin_name>/` or `darwin/<plugin_name>/`. Without it, the plugin only works through CocoaPods. With SwiftPM, a plugin that needs iOS 14 does not build in an app that targets iOS 12, so the plan tells you when to raise your deployment target.

### Steps "UIScene"

The sample app has no `ios/Runner` folder, so its plan has no UIScene step. On an app whose `AppDelegate.swift` creates a method channel from `window?.rootViewController`, like the testbed app on the `test-app` branch, the UIScene steps look like this (steps 11 and 14 of the testbed's plan, with its plugin steps cut; the numbers depend on the app):

```
  11  [UIScene]      Migrate the AppDelegate to UIScene by hand
                     Flutter does not migrate a customized AppDelegate. Conform it to
                     FlutterImplicitEngineDelegate, move GeneratedPluginRegistrant.register into
                     didInitializeImplicitFlutterEngine(_ engineBridge:) with
                     engineBridge.pluginRegistry, create method channels and platform views there
                     with engineBridge.applicationRegistrar.messenger(), and add
                     UIApplicationSceneManifest (UISceneDelegateClassName FlutterSceneDelegate) to
                     ios/Runner/Info.plist. Required by Xcode 27. Remove the
                     window?.rootViewController reads: they crash under UIScene.
  ...
  14  [UIScene]      Test the iOS app with UIScene
                     $ flutter run -d ios
                     Check deep links, home-screen shortcuts, notifications and background tasks:
                     static analysis cannot see every lifecycle use.
```

### UIScene (iOS), step by step

**What it is.** UIScene is the way iOS starts an app and sends it events: a link opened, a home-screen shortcut, the app coming to the front. It replaces the older "app delegate" lifecycle, where all of this went to `AppDelegate`.

**Why now.** From Xcode 27 (iOS 27 SDK), Apple requires UIScene for UIKit apps. A Flutter app built with Xcode 27 that has not adopted UIScene fails to launch. Flutter supports UIScene since 3.38 and turns it on by default since 3.41.

**How to read the findings.** The first row of the table is your app:

- `APP-UISCENE-AUTO` (warning): your `AppDelegate` is the unmodified Flutter template. Flutter migrates it for you.
- `APP-UISCENE-MANUAL` (blocker): your `AppDelegate` has code of your own (a method channel, an SDK setup). Flutter leaves it alone, so you migrate it by hand.
- `APP-UISCENE-ROOT-VIEW-CONTROLLER` (blocker): your `AppDelegate` reads `window?.rootViewController`. Under UIScene it is not set yet at launch, so `as! FlutterViewController` can crash the app at launch.
- `APP-UISCENE-DISABLED` (warning): UIScene is turned off on purpose. Fine for a while, not with Xcode 27.
- `APP-UISCENE-READY`: nothing to do.

The other rows are plugins:

- `UISCENE-APP-DELEGATE-ONLY` (blocker): the plugin listens to app-delegate events (links, shortcuts, becoming active), or reads the launch options in `didFinishLaunchingWithOptions`, and adds no scene delegate. Under UIScene these events never reach it, and the launch options are empty (nil).
- `UISCENE-DELEGATE-WINDOW` (blocker): the plugin reads the app delegate's `window`, which is empty (nil) under UIScene.
- `UISCENE-LAUNCH-API` (warning): the plugin sets up something that must be ready before launch ends (background tasks, notifications, HealthKit background delivery) in its own launch code, which runs too late under UIScene. Call its setup from your `AppDelegate`.
- `UISCENE-DEPRECATED-WINDOW-API` (warning): old single-window APIs. Nothing breaks today.
- `UISCENE-NO-SOURCES` (unknown): no readable Swift or Objective-C source, for example a binary framework. Test the plugin by hand.
- `UISCENE-SCENE-DELEGATE` and `UISCENE-READY`: ready.

**If your AppDelegate is unmodified (`APP-UISCENE-AUTO`).**

1. Use Flutter 3.41 or later (`flutter --version`).
2. Run `flutter build ios --no-codesign` (or `flutter run`).
3. Look for `Finished migration to UIScene lifecycle` in the output.
4. Commit the changed `ios/Runner/AppDelegate.swift` and `ios/Runner/Info.plist`.
5. Run `ready scan` again: the app shows `APP-UISCENE-READY`.

**If your AppDelegate is customized (`APP-UISCENE-MANUAL`).**

1. Open `ios/Runner/AppDelegate.swift` and add `FlutterImplicitEngineDelegate` to the class:

   ```swift
   @objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
   ```

2. Move `GeneratedPluginRegistrant.register(...)` out of `application(_:didFinishLaunchingWithOptions:)` into this new method. Create your method channels there too, with `engineBridge.applicationRegistrar.messenger()`:

   ```swift
   func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
     GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
   
     let batteryChannel = FlutterMethodChannel(
       name: "samples.flutter.dev/battery",
       binaryMessenger: engineBridge.applicationRegistrar.messenger()
     )
   }
   ```

3. Delete every `window?.rootViewController` read in `didFinishLaunchingWithOptions`. `APP-UISCENE-ROOT-VIEW-CONTROLLER` gives the file and line.
4. Open `ios/Runner/Info.plist` and add the scene manifest inside the top `<dict>`:

   ```xml
   <key>UIApplicationSceneManifest</key>
   <dict>
     <key>UIApplicationSupportsMultipleScenes</key>
     <false/>
     <key>UISceneConfigurations</key>
     <dict>
       <key>UIWindowSceneSessionRoleApplication</key>
       <array>
         <dict>
           <key>UISceneClassName</key>
           <string>UIWindowScene</string>
           <key>UISceneDelegateClassName</key>
           <string>FlutterSceneDelegate</string>
           <key>UISceneConfigurationName</key>
           <string>flutter</string>
           <key>UISceneStoryboardFile</key>
           <string>Main</string>
         </dict>
       </array>
     </dict>
   </dict>
   ```

5. Run the app with `flutter run -d ios` and test deep links, home-screen shortcuts, notifications and background tasks.
6. Run `ready scan` again: the app shows `APP-UISCENE-READY`.

The Objective-C version and the scene events are on [the official page](https://docs.flutter.dev/release/breaking-changes/uiscenedelegate).

**If a plugin is app-delegate only (`UISCENE-APP-DELEGATE-ONLY` or `UISCENE-DELEGATE-WINDOW`).**

1. Run `ready scan --online`. If a newer version adds a scene delegate, the Packages step upgrades it.
2. If there is none, open an issue on the plugin and link the guide that `ready explain UISCENE-APP-DELEGATE-ONLY` prints.
3. Or replace it with a plugin that is ready. Check it first with `ready check <name>`.
4. Last resort, fork it (see [Fix a blocker](#4-fix-a-blocker)): make the plugin conform to `FlutterSceneLifeCycleDelegate`, call `registrar.addSceneDelegate(instance)` next to `addApplicationDelegate`, and implement the scene methods that `ready explain` lists.

For `UISCENE-LAUNCH-API`, call the plugin's setup from your `AppDelegate`'s `application(_:didFinishLaunchingWithOptions:)`, before it returns, as the plugin's README says. For example, workmanager_apple needs `WorkmanagerPlugin.registerLaunchHandlers()`.

**To turn UIScene off for a while,** put an underscore in front of the scene manifest key in `Info.plist` (`_UIApplicationSceneManifest`). To hide Flutter's migration warning, add `enable-uiscene-migration: false` under `flutter: config:` in `pubspec.yaml`. FlutterReady then reports `APP-UISCENE-DISABLED`. Undo both before you build with Xcode 27.

### Steps "material_ui"

```
  11  [material_ui]  1 package still importing the in-SDK Material/Cupertino libraries: check for a
                     newer version
                     fancy_widgets
  12  [material_ui]  Migrate the app's imports to material_ui / cupertino_ui
                     $ flutter pub add material_ui
                     $ flutter pub add cupertino_ui   # if you use Cupertino
                     $ dart fix --apply --code=migrate_design_widgets
                     $ flutter analyze
```

`package:flutter/material.dart` and `package:flutter/cupertino.dart` are deprecated in favour of `package:material_ui/material_ui.dart` and `package:cupertino_ui/cupertino_ui.dart`. They still build, so these are warnings. Three things to know:

- `dart fix` rewrites your `import` lines but not your `export` lines. Change those by hand.
- If `flutter analyze` then reports `ambiguous_import` for `GlobalMaterialLocalizations`, import `flutter_localizations` with `show GlobalWidgetsLocalizations` and take the other two from material_ui / cupertino_ui.
- If a dependency has not migrated yet, the plan tells you to wrap the app in `MaterialUiCompatibilityBridge` (and `CupertinoUiCompatibilityBridge`) until it does.

## 4. Fix a blocker

For a plugin that blocks a migration you have four options, from best to worst.

**1. Upgrade it.** `ready scan --online` tells you when a newer version is ready, and the Packages step gives the commands (see [Step "Packages"](#step-packages)). Read the plugin's changelog: a major version can change its API.

**2. Wait, or ask the maintainer.** Open an issue on the plugin's repository and link the official guide of the rule. `ready explain <RULE>` prints the link.

**3. Replace it** with another plugin that is ready. Before you add it, check it:

```sh
ready check camera_android            # latest version on pub.dev
ready check camera_android@0.6.10     # a specific version
```

**4. Fork it.** This is the last resort, for a plugin you need now.

1. Fork the plugin's repository on GitHub.
2. Apply the fix that `ready explain <RULE>` describes. For `AGP9-KGP-APPLIED`, that means removing `kotlin-android` and replacing `android { kotlinOptions { ... } }` with a top-level `kotlin { compilerOptions { ... } }` block. Follow the official guide the rule links.
3. Point your app at the fork with `dependency_overrides` in `pubspec.yaml`:

   ```yaml
   dependency_overrides:
     old_vibration:
       git:
         url: https://github.com/your-name/old_vibration.git
         ref: built-in-kotlin    # the branch or tag with your fix
   ```

   If the plugin lives in a folder of a bigger repository, add `path: packages/old_vibration` under `git:`.
4. Run `flutter pub get`, then `ready scan`. The package now shows as `direct_overridden` in the JSON report, and its blocker should be gone.
5. Send the fix upstream as a pull request, so you can drop the fork later.

**Never edit files inside the pub cache.** They are shared by all your projects, overwritten by `flutter pub get`, and invisible to your teammates.

## 5. Verify with a real build

A static scan cannot see everything, for example native libraries that Gradle downloads from Maven. When the plan is done, run a real build:

```sh
ready verify-build --platform android
ready verify-build --platform ios      # macOS with Xcode only
```

FlutterReady runs `flutter build apk --debug` (or `flutter build ios --no-codesign --debug`) in your app, prints the last lines of output, and ends with one verdict line, for example:

```
 ● BUILD OK  flutter build apk --debug · 94 s
```

When the build fails, the verdict is `✖ BUILD FAILED` with the exit code, and a **Matched rules** section names the FlutterReady rule that matches the error (for example `AGP9-NAMESPACE-MISSING` for "Namespace not specified"). Run `ready explain` on it, fix the cause, and build again.

- The exit code is `0` when the build passes and `1` when it fails.
- The build stops after 30 minutes by default. Change it with `--timeout-mins 60`.
- It uses the `flutter` on your `PATH`, or the one in the `FLUTTER_BIN` environment variable.
- `--format json` prints the result as JSON, for scripts.
- It only writes build outputs in your app's `build/` folder.

## 6. Put it in CI

Add this file to your app's repository as `.github/workflows/flutterready.yml`:

```yaml
name: FlutterReady
on:
  pull_request:
  push:
    branches: [main]

jobs:
  flutterready:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: subosito/flutter-action@v2
        with:
          channel: stable
      - run: flutter pub get
      - name: Install FlutterReady
        run: |
          curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - name: Check the 2026-2027 migrations
        run: ready scan --fail-on blocker --format markdown >> "$GITHUB_STEP_SUMMARY"
```

What it does:

- `flutter pub get` fills `pubspec.lock` and the pub cache, which the scan needs.
- The install line puts `ready` in `~/.local/bin`, and the `GITHUB_PATH` line makes it available to the next steps.
- The scan writes a Markdown report to the job summary page and fails the job while a blocker remains.

Tips:

- **Start with a report only.** Most apps have blockers today. Use `--fail-on never` at first, then switch to `--fail-on blocker` once your app is clean, so no new blocker comes back.
- **Pin the version** for repeatable builds: `curl -fsSL .../install.sh | FLUTTERREADY_VERSION=v0.5.0 sh`.
- **Add `--online`** to also learn which upgrade fixes each blocker. It contacts pub.dev.
- Other formats: `--format json -o report.json` for scripts, `--format markdown -o report.md` for a pull request comment.

| Exit code | Meaning |
|---|---|
| `0` | Success. |
| `1` | The `--fail-on` level was reached (`warning` or `blocker`), counting your app and every package. |
| `2` | Error, for example no `pubspec.lock`. |

## 7. FAQ and troubleshooting

**`` error: no pubspec.lock found: run `flutter pub get` first ``** Run `flutter pub get` in the app folder. Run the scan in the app folder too, not at the root of a monorepo (or give the path: `ready scan apps/my_app`). Pub workspaces are supported: the lockfile is searched up to four folders above the app. See [Scan an app in a monorepo or a pub workspace](#scan-an-app-in-a-monorepo-or-a-pub-workspace).

**`` not found locally: run `flutter pub get` first `` under Problems.** The package is in `pubspec.lock` but not in your pub cache. Run `flutter pub get`. If you use a custom cache, set `PUB_CACHE` or pass `--pub-cache <folder>`.

**`ready: command not found` (or "not recognized" on Windows).** Open a new terminal. If it still fails, the install folder is not on your `PATH`: see [the install page](../install.md).

**Behind a company proxy.** Only `--online`, `--index <https URL>`, `check` and `index build` use the network. Set `HTTPS_PROXY` (for example `HTTPS_PROXY=http://proxy.example.com:8080`). If your proxy re-signs TLS, point `FLUTTERREADY_CA_FILE` (or `SSL_CERT_FILE`) at your company's CA certificate file in PEM format. Installing through a proxy is covered on [the install page](../install.md).

**Strange characters or no colors in Windows PowerShell.** Windows Terminal shows the symbols and colors. In an older console, or when the symbols look broken, add `--ascii`: the output uses `[OK] [!!] [XX] [?] -` instead. `--no-color` or `NO_COLOR=1` turns colors off.

**What is `NO_COLOR`?** A common convention: when the `NO_COLOR` environment variable is set, programs print no colors. FlutterReady follows it. Output written to a file with `-o`, or piped to another program, never has colors.

**A note says some packages "come with the Flutter SDK and were left out".** Some packages arrive only through Flutter's own packages, for example `leak_tracker_flutter_testing` through `flutter_test`. The Flutter SDK pins their versions: you cannot upgrade them yourself, and upgrading Flutter updates them. In JSON they have the dependency kind `with_flutter`. The note names those with findings. `--include-dev` lists them.

**A note says some packages are "used only by dev dependencies".** They are only used by your tests or tools, so they do not ship in your app (dependency kind `dev_only`). `--include-dev` scans them.

**A plugin shows `SPM-NO-FLUTTERFRAMEWORK`.** This is information, with status ready. The current plugin template declares a `FlutterFramework` dependency in `Package.swift`, but apps build without it. Flutter only warns the plugin's author. Do not upgrade or fork a plugin just for this.

**A plugin shows `?` in the UIScene column (`UISCENE-NO-SOURCES`).** It declares iOS code but ships no readable Swift or Objective-C source, often a binary framework. FlutterReady cannot read it. Check the plugin's README for UIScene support, then test its features with `flutter run -d ios`.

**A plugin is a blocker, but my build works.** That is expected for AGP 9 today: Flutter keeps built-in Kotlin off during the migration. The blocker means the build will break when built-in Kotlin is turned on. If you think a finding is wrong, prepare an issue with `ready report` (see [Report a wrong result](#report-a-wrong-result-or-help-us-test)).

**Does FlutterReady send my code anywhere?** No. `ready scan` reads files on your machine. Only `--online`, `--index <https URL>`, `check` and `index build` use the network, and they only download public packages and index files.

**Is it fast on big apps?** Yes. Scanning 359 real plugins (1.5 GB of sources) takes about 0.07 seconds, because FlutterReady only reads the folders that matter and uses all CPU cores.

**Can my AI agent do all this?** Yes. Connect the MCP server (`claude mcp add flutterready -- ready mcp` for Claude Code) and ask *"Migrate this app with FlutterReady."* Setup for every agent: [docs/agents.md](../agents.md).

## 8. Reference

### Commands

| Command | What it does |
|---|---|
| `ready scan [PATH]` | Scans an app. Options: `--online`, `--index <file or https URL>`, `--include-dev`, `--all`, `--verbose`, `--format text\|json\|markdown`, `--fail-on never\|warning\|blocker`, `--pub-cache <dir>`, `-o <file>`. |
| `ready plan [PATH]` | Prints only the ordered plan. Same options as `scan`. With `--format json`, prints the list of steps. |
| `ready explain [RULE]` | Explains a rule, or lists all rules. `--markdown` prints the full reference. |
| `ready check NAME[@VERSION]` | Analyses a package published on pub.dev. `--format json` for scripts. |
| `ready verify-build [PATH]` | Runs a real build. Options: `--platform android\|ios`, `--timeout-mins N`, `--format json`. |
| `ready badge NAME` | Prints the README badge of a plugin, ready to paste. Options: `--format text\|markdown\|html\|json`, `--index-url <https URL>` (for a fork that publishes its own index). |
| `ready report` | Prepares a GitHub issue about a wrong result, a crash, a missed problem or an idea, and a link that fills the form. Sends nothing. Options: `--kind bug\|false-positive\|missed\|suggestion` (required), `--summary` (required), `--rule`, `--package`, `--package-version`, `--details`, `--expected`, `--actual`, `--by agent\|person`, `--format text\|markdown\|json\|url`. |
| `ready index build` | Builds the static index. Options: `--top N`, `--packages a,b,c`, `--extra-packages FILE`, `--site-url <https URL>`, `--out DIR`, `--jobs N`. |
| `ready mcp` | Runs the MCP server on stdio, for AI agents. |

`--no-color` and `--ascii` work with every command. `PATH` defaults to the current folder.

### Environment variables

| Variable | What it does |
|---|---|
| `PUB_CACHE` | Pub cache location (same as `--pub-cache`). |
| `FLUTTERREADY_CACHE` | Where analyses of pub.dev packages are cached. |
| `FLUTTER_BIN` | Flutter executable for `verify-build`. |
| `FLUTTER_ROOT` | Flutter SDK folder, used to read the installed Flutter version when neither `.dart_tool/package_config.json` nor `android/local.properties` points to it. |
| `HTTPS_PROXY` | Proxy for network access. |
| `FLUTTERREADY_CA_FILE`, `SSL_CERT_FILE` | Extra certificate authority (PEM), for proxies that re-sign TLS. |
| `NO_COLOR` | Turns colors off. |

### Checking a package before you add it

`ready check <name>` downloads the package archive from pub.dev, checks its SHA-256, and analyses it in memory. Nothing is written to your project.

```sh
ready check camera_android                 # latest version on pub.dev
ready check camera_android@0.6.10          # a specific version
ready check camera_android --format json   # for scripts
```

It needs network access to pub.dev. The result is cached, so the same version is not downloaded twice.

### Scan an app in a monorepo or a pub workspace

Scan the app's own folder, the one with its `pubspec.yaml`, not the root of the repository:

```sh
cd ~/code/my_monorepo/apps/my_app
flutter pub get
cd ~/code/my_monorepo
ready scan apps/my_app --online
```

- The path is optional: `ready scan` alone scans the current folder.
- FlutterReady looks for `pubspec.lock` and `.dart_tool/package_config.json` in the app folder and up to four folders above it. In a pub workspace, both files sit at the workspace root, and they are found.
- Several apps? Scan each one on its own: `ready scan apps/shop`, then `ready scan apps/admin`. Each gets its own plan.

### Get the result as JSON

Every command that reports something takes `--format json`:

```sh
ready scan --online --format json -o report.json   # the full report, in a file
ready plan --online --format json                  # only the list of plan steps
ready check camera_android --format json           # one pub.dev package
ready verify-build --platform android --format json
ready badge your_plugin --format json              # every badge URL
```

- `-o <file>` writes the report to a file (`scan` and `plan`). Without it, the report goes to stdout and errors go to stderr.
- `--format markdown` gives a report for a pull request comment or a GitHub job summary.
- The exit codes are in [6. Put it in CI](#6-put-it-in-ci). The JSON fields are described in [JSON fields an agent can rely on](../agents.md#json-fields-an-agent-can-rely-on).

### Network, offline and proxies

`ready scan` and `ready plan` are fully offline by default. They read your app and your pub cache, and send nothing anywhere. Only these use the network:

| What | Network use |
|---|---|
| `--online` | asks pub.dev for newer versions of the packages that are not ready |
| `--index <https URL>` | downloads an index file |
| `ready check` | downloads one package archive from pub.dev |
| `ready index build` | downloads many package archives from pub.dev |

`ready verify-build` runs `flutter build`, which uses the network the way Flutter and Gradle always do.

To know which upgrade fixes a blocker without going online during the scan, download the public index once, then pass the file:

```sh
curl -fsSL -o index.json https://ababacarcisse.github.io/flutterready/index.json
ready scan --index index.json
```

Behind a company proxy, set `HTTPS_PROXY` (for example `HTTPS_PROXY=http://proxy.example.com:8080`). If the proxy re-signs TLS, point `FLUTTERREADY_CA_FILE` at your company's CA file (PEM). Windows proxy settings are not read: set `HTTPS_PROXY` on Windows too. The details, and installing behind a proxy, are in [the install page's troubleshooting](../install.md#troubleshooting).

### The public index

The index is the same analysis run on popular plugins, published as a website with badges and a JSON file:

```sh
ready index build --top 1000 --out site
```

This writes `site/index.json`, `site/index.html`, and for each package `site/packages/<name>.json`, a report page `site/packages/<name>.html` and a badge `site/badges/<name>.svg`. `--extra-packages FILE` adds the packages listed in a file (one name per line, `#` for comments) to the top ones. `--site-url` is the address the site will be served from, used in the badge snippet of each report page. You can scan against an index instead of `--online`:

```sh
ready scan --index site/index.json
```

The project publishes its own index every night at <https://ababacarcisse.github.io/flutterready/>, built by [the nightly workflow](../../.github/workflows/index.yml) from about 1,000 of the most popular plugins on pub.dev (by downloads, likes and pub points) plus the plugins listed in [`data/extra-packages.txt`](../../data/extra-packages.txt). Each row of the table has an anchor, so `index.html#camera` lands on `camera`.

### Add the badge to your plugin

If you maintain a plugin, show its readiness at the top of its README. It takes three steps:

1. Print the snippet:

   ```sh
   ready badge your_plugin
   ```

2. Paste the Markdown line at the top of your README. It renders on GitHub and on pub.dev. For `url_launcher` it is:

   ```md
   [![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)
   ```

   `ready badge your_plugin --format markdown` prints only that line, and `--format html` only the HTML version, for scripts and agents. `--format json` gives every URL.

3. If your plugin is not in the index yet, open a pull request that adds its pub.dev name to [`data/extra-packages.txt`](../../data/extra-packages.txt). The badge appears after the next nightly run.

What the badge says:

| Badge | Meaning |
|---|---|
| **ready** (green) | No blocker and no warning for any migration FlutterReady checks: 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, UIScene and material_ui. A pure Dart package is ready too. |
| **N warnings** (orange) | Works today, with a deprecation or caveat on N migrations. |
| **N blockers** (red) | N migrations are blocked: apps that use this version cannot finish them. |
| **N unknown** (purple) | The analysis could not decide for N migrations. Confirm with `ready verify-build`. |

N counts migrations, not rules. The badge's tooltip names them, and the report page it links to lists each rule with a link to the official guide. The badge always shows the latest version on pub.dev, and updates the night after you publish a new one. `ready badge` validates the name with pub.dev's rules (lowercase letters, digits and `_`, starting with a letter, at most 64 characters) and works offline: it does not check that the package is in the index.

Running your own index, for example on a fork? Build it with `ready index build --site-url https://you.github.io/flutterready --out site`, serve the `site` folder, and pass the same address to `ready badge your_plugin --index-url https://you.github.io/flutterready`.

### Check your own plugin (plugin authors)

You maintain a plugin and want to know what to fix before you publish:

1. Scan your plugin's example app. It depends on your plugin by path, so the scan reads your working copy, not the version on pub.dev:

   ```sh
   cd your_plugin/example
   flutter pub get
   ready scan
   ```

   Your plugin has its own row in the table, and each finding gives a file and line in your plugin's folder. The first row is the example app itself: its own findings are about the example, not about your plugin.
2. Run `ready explain <RULE>` on each finding. It gives the fix and the official guide for plugin authors.
3. Check the version already on pub.dev, as your users get it:

   ```sh
   ready check your_plugin
   ```

4. In your plugin's CI, after `flutter pub get` in `example`, run `ready scan example --fail-on blocker`. It fails while a blocker remains, in your plugin or in the example app.
5. Once it is clean, [add the badge](#add-the-badge-to-your-plugin).

`SPM-NO-FLUTTERFRAMEWORK` (status ready) is for you: apps build without the `FlutterFramework` dependency, but the current plugin template declares it. See [the rules reference](../rules.md).

### Report a wrong result, or help us test

**A result looks wrong?** Let `ready report` prepare the issue. For a blocker that builds fine:

```sh
ready report --kind false-positive --rule UISCENE-APP-DELEGATE-ONLY \
  --package uni_links --package-version 0.5.1 \
  --summary "Reported as app-delegate-only but it adds a scene delegate" \
  --details "<the plugin file and line that show it, or the build output>"
```

It prints the title, the labels, the body and two links, and sends nothing:

1. The first link searches the existing issues about the same rule or package. If one matches, add to it instead.
2. Read the report. The second link opens GitHub's form already filled in; nothing is public until you submit it there. If the link says it left out long fields, paste them from the body.

`--kind` is `false-positive` (a status that is wrong), `missed` (a real problem it did not report), `bug` (a crash, an error or invalid JSON) or `suggestion` (an idea). `--summary` is one line, at most 120 characters; `--details` (at most 2000), `--expected` and `--actual` (at most 500 each) are optional. `--rule` must be a rule from `ready explain`, and `--package` a pub.dev name, with its version in `--package-version`. `--format markdown` prints only the body, `--format url` only the link, `--format json` everything.

The report holds only the FlutterReady and rules versions, your OS and CPU architecture, the kind, the rule, the package and the text you wrote. Words that look private in your text (absolute paths such as `/Users/...` or `C:\...`, emails, URLs with a password or a query string, tokens and keys) become `[removed]`, and the output lists what changed. Your AI agent can prepare the same report with the `ready_report` tool: it shows it to you, and you decide.

You can also [open a "Wrong result" issue](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) by hand with the output of `ready --version`, the package name and version, the rule id, and what a real build does (`ready verify-build`, or your own `flutter build`).

A false blocker or a missed one is the most useful report you can send.

**Want to help?** Run FlutterReady on your own app in 5 minutes with [the test guide](../testing.md), then send the [test report form](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml). "It all worked" helps too.
