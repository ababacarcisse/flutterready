# <img src="../assets/logo.svg" alt="" width="40" align="center"> FlutterReady user guide

This guide takes you from zero to a migrated app, one step at a time. You do not need to know Rust, Gradle, CocoaPods or Swift Package Manager. Every command below can be copied as it is.

FlutterReady is a program called `ready`. It reads your app's `pubspec.lock`, opens every plugin your app uses (the ones you added and the ones they pull in), and tells you which plugin blocks which migration, with the file and the line. Then it gives you an ordered plan. It never changes your project.

- [0. Install](#0-install)
- [1. Prepare your app](#1-prepare-your-app)
- [2. Your first scan](#2-your-first-scan)
- [3. Read the plan step by step](#3-read-the-plan-step-by-step)
- [4. Fix a blocker](#4-fix-a-blocker)
- [5. Verify with a real build](#5-verify-with-a-real-build)
- [6. Put it in CI](#6-put-it-in-ci)
- [7. FAQ and troubleshooting](#7-faq-and-troubleshooting)
- [8. Reference](#8-reference)

**The four migrations in one minute.** In 2026 the Flutter ecosystem changed four things at the same time:

1. **Android 16 KB memory pages.** Google Play blocks app updates without 16 KB support from 1 February 2027.
2. **Android Gradle Plugin (AGP) 9 and built-in Kotlin.** One plugin that still applies the old Kotlin Gradle Plugin stops the whole Android build once built-in Kotlin is on.
3. **Swift Package Manager (SwiftPM) on iOS and macOS.** It is the default since Flutter 3.44, and the CocoaPods registry became read-only on 2 December 2026.
4. **Material and Cupertino move out of the SDK** into the `material_ui` and `cupertino_ui` packages. The SDK versions are deprecated since Flutter 3.50.

Your own code is usually quick to migrate. The slow part is checking every plugin. That is what FlutterReady does.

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

You should see `ready 0.2.0` or a later version. If the command is not found, or for a manual download, a pinned version, proxies, updates and uninstall, read [the install page](../install.md).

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
 FlutterReady 0.2.0 · rules 2026.12.4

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
  ▲  material_ui              app + 1 package use SDK Material (deprecated)
  →  Next step: Check that Flutter is 3.50.2 or later
```

One line per migration with its worst status and the counts. "1 fixed by upgrading" means a newer version of one package removes a blocker. The last line is the first step of the plan: start there.

### The table

```
 Plugins with native code
  Package             Version   16KB       AGP9       SwiftPM    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ·            → 0.11.2 ready
  forked_plugin       0.3.0     ● ready    ▲ warning  ·          ·
  local_tools         0.0.1     ▲ warning  ● ready    ·          ·
  old_vibration       1.7.7     ● ready    ✖ blocker  ✖ blocker  ·
  scanner_sdk         2.1.0     ✖ blocker  ● ready    ✖ blocker  ·            up to date
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready
  url_opener_android  6.3.14    ● ready    ● ready    ·          ·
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

Each blocked package, what upgrading would do, then each blocker: its **rule id** (`AGP9-KGP-APPLIED`), a title, and the evidence (file and line inside the package). To learn what a rule means and how to fix it:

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

### Warnings, material_ui, Problems

```
 Warnings
  ▲ shop_app 1.4.0+12    AGP9  The app uses AGP 8.3.2
  ▲ forked_plugin 0.3.0  AGP9  Applies kotlin-android only under a condition

 material_ui  (deprecated since Flutter 3.50, still builds)
  Your app   1 import in 1 file
  Packages   not checked: fancy_widgets (--online checks them)

 Problems
  ? vanished_pkg 0.1.0  not found locally: run `flutter pub get` first
```

- **Warnings** come one per line. They do not break the build today.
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
3. **16KB**: 16 KB pages, first because of the Google Play deadline.
4. **AGP9**: AGP 9 and built-in Kotlin.
5. **SwiftPM**: Swift Package Manager.
6. **material_ui**: last, because the SDK libraries still build.

A step is **blocking** when it must be done before you switch that migration on. Do the steps in order. After each step, run `ready scan` again: the plan updates itself.

### Step "Flutter"

```
   1  [Flutter]      Check that Flutter is 3.50.2 or later
                     $ flutter --version
                     The installed Flutter version could not be read (...). Releases this plan relies
                     on: 3.44 (AGP 9 with android.builtInKotlin=false, Swift Package Manager by
                     default); 3.47 (android.builtInKotlin=true, material_ui / cupertino_ui 1.0);
                     3.50 (in-SDK Material/Cupertino deprecated); 3.50.2 (flutter gen-l10n generates
                     material_ui / cupertino_ui delegates; 3.50.0 and 3.50.1 still use the
                     deprecated ones).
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

### Steps "16KB"

```
   3  [16KB]         Upgrade the Android Gradle Plugin to 8.5.1 or later
   4  [16KB]         1 package bundling native libraries not aligned to 16 KB has no ready version
                     yet
                     scanner_sdk
   5  [16KB]         Check the release build for 16 KB alignment
                     $ flutter build apk --release
                     $ zipalign -c -P 16 -v 4 build/app/outputs/flutter-apk/app-release.apk
```

New Android devices can use 16 KB memory pages. Native libraries (`.so` files) must be built for that. FlutterReady opens every 64-bit library a plugin ships, also inside `.aar` files, and checks its alignment. It also flags native code built with an NDK older than r28, and apps on AGP older than 8.5.1. Libraries downloaded from Maven during the build are invisible to a static scan, so the last step checks the real release APK with `zipalign`.

### Steps "AGP9"

```
   6  [AGP9]         Move the app to AGP 9 with built-in Kotlin still off
   7  [AGP9]         Remove kotlin-android from android/app/build.gradle(.kts)
   8  [AGP9]         1 package blocking built-in Kotlin (kotlin-android, missing namespace or
                     removed plugins): check for a newer version
                     old_vibration
   9  [AGP9]         Turn on built-in Kotlin
                     $ flutter build apk --debug
```

AGP 9 compiles Kotlin itself ("built-in Kotlin"). Plugins must stop applying the separate Kotlin Gradle Plugin (`kotlin-android`). The path has two stages:

- **Flutter 3.44 and later:** move to AGP 9 with built-in Kotlin still off. The Flutter tool adds `android.builtInKotlin=false` to `gradle.properties` for you. Keep it while plugins migrate.
- **Flutter 3.47 and later:** set `android.builtInKotlin=true` in `android/gradle.properties`, but only when no blocker is left. One unmigrated plugin breaks the whole build.

Your app's own module counts too: step 7 removes `kotlin-android` from `android/app/build.gradle(.kts)`. Plugins that apply the Kotlin Gradle Plugin only when built-in Kotlin is off use the recommended dual setup: they are reported as ready.

### Steps "SwiftPM"

```
  10  [SwiftPM]      Raise the iOS deployment target to 14.0
                     old_vibration, share_modern
  11  [SwiftPM]      1 package not ready for Swift Package Manager has no ready version yet
                     scanner_sdk
  12  [SwiftPM]      Build iOS with Swift Package Manager
                     $ flutter config --enable-swift-package-manager
                     $ flutter build ios --no-codesign --debug
```

A plugin supports SwiftPM when it has a `Package.swift` in `ios/<plugin_name>/`, `macos/<plugin_name>/` or `darwin/<plugin_name>/`. Without it, the plugin only works through CocoaPods. With SwiftPM, a plugin that needs iOS 14 does not build in an app that targets iOS 12, so the plan tells you when to raise your deployment target.

### Steps "material_ui"

```
  13  [material_ui]  1 package still importing the in-SDK Material/Cupertino libraries: check for a
                     newer version
                     fancy_widgets
  14  [material_ui]  Migrate the app's imports to material_ui / cupertino_ui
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

**1. Upgrade it.** `ready scan --online` tells you when a newer version is ready, and the Packages step gives the commands (see [step 3](#step-packages)). Read the plugin's changelog: a major version can change its API.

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
- **Pin the version** for repeatable builds: `curl -fsSL .../install.sh | FLUTTERREADY_VERSION=v0.2.0 sh`.
- **Add `--online`** to also learn which upgrade fixes each blocker. It contacts pub.dev.
- Other formats: `--format json -o report.json` for scripts, `--format markdown -o report.md` for a pull request comment.

| Exit code | Meaning |
|---|---|
| `0` | Success. |
| `1` | The `--fail-on` level was reached (`warning` or `blocker`), counting your app and every package. |
| `2` | Error, for example no `pubspec.lock`. |

## 7. FAQ and troubleshooting

**`` error: no pubspec.lock found: run `flutter pub get` first ``** Run `flutter pub get` in the app folder. Run the scan in the app folder too, not at the root of a monorepo (or give the path: `ready scan apps/my_app`). Pub workspaces are supported: the lockfile is searched up to four folders above the app.

**`` not found locally: run `flutter pub get` first `` under Problems.** The package is in `pubspec.lock` but not in your pub cache. Run `flutter pub get`. If you use a custom cache, set `PUB_CACHE` or pass `--pub-cache <folder>`.

**`ready: command not found` (or "not recognized" on Windows).** Open a new terminal. If it still fails, the install folder is not on your `PATH`: see [the install page](../install.md).

**Behind a company proxy.** Only `--online`, `--index <https URL>`, `check` and `index build` use the network. Set `HTTPS_PROXY` (for example `HTTPS_PROXY=http://proxy.example.com:8080`). If your proxy re-signs TLS, point `FLUTTERREADY_CA_FILE` (or `SSL_CERT_FILE`) at your company's CA certificate file in PEM format. Installing through a proxy is covered on [the install page](../install.md).

**Strange characters or no colors in Windows PowerShell.** Windows Terminal shows the symbols and colors. In an older console, or when the symbols look broken, add `--ascii`: the output uses `[OK] [!!] [XX] [?] -` instead. `--no-color` or `NO_COLOR=1` turns colors off.

**What is `NO_COLOR`?** A common convention: when the `NO_COLOR` environment variable is set, programs print no colors. FlutterReady follows it. Output written to a file with `-o`, or piped to another program, never has colors.

**A note says some packages "come with the Flutter SDK and were left out".** Some packages arrive only through Flutter's own packages, for example `leak_tracker_flutter_testing` through `flutter_test`. The Flutter SDK pins their versions: you cannot upgrade them yourself, and upgrading Flutter updates them. In JSON they have the dependency kind `with_flutter`. The note names those with findings. `--include-dev` lists them.

**A note says some packages are "used only by dev dependencies".** They are only used by your tests or tools, so they do not ship in your app (dependency kind `dev_only`). `--include-dev` scans them.

**A plugin shows `SPM-NO-FLUTTERFRAMEWORK`.** This is information, with status ready. The current plugin template declares a `FlutterFramework` dependency in `Package.swift`, but apps build without it. Flutter only warns the plugin's author. Do not upgrade or fork a plugin just for this.

**A plugin is a blocker, but my build works.** That is expected for AGP 9 today: Flutter keeps built-in Kotlin off during the migration. The blocker means the build will break when built-in Kotlin is turned on. If you think a finding is wrong, [open an issue](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) with the package name and version.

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
| `ready index build` | Builds the static index. Options: `--top N`, `--packages a,b,c`, `--out DIR`, `--jobs N`. |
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

### The public index

The index is the same analysis run on popular plugins, published as a website with badges and a JSON file:

```sh
ready index build --top 1000 --out site
```

This writes `site/index.json`, `site/packages/<name>.json`, `site/badges/<name>.svg` and `site/index.html`. Plugin authors can put the badge in their README. You can scan against an index instead of `--online`:

```sh
ready scan --index site/index.json
```
