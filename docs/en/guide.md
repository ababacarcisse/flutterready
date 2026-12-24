# FlutterReady user guide

This guide explains, step by step, how to check a Flutter app with FlutterReady, how to read the results, and how to fix what it finds. No prior knowledge of Gradle, CocoaPods or Swift Package Manager is needed.

- [1. What problem does FlutterReady solve?](#1-what-problem-does-flutterready-solve)
- [2. Install](#2-install)
- [3. Your first scan](#3-your-first-scan)
- [4. Reading the results](#4-reading-the-results)
- [5. The four migrations, in plain words](#5-the-four-migrations-in-plain-words)
- [6. Fixing a blocker](#6-fixing-a-blocker)
- [7. Proving it with a real build](#7-proving-it-with-a-real-build)
- [8. Using FlutterReady in CI](#8-using-flutterready-in-ci)
- [9. Using FlutterReady with an AI agent](#9-using-flutterready-with-an-ai-agent)
- [10. Checking a package before you add it](#10-checking-a-package-before-you-add-it)
- [11. The public index](#11-the-public-index)
- [12. Command reference](#12-command-reference)
- [13. FAQ and troubleshooting](#13-faq-and-troubleshooting)

## 1. What problem does FlutterReady solve?

In 2026 the Flutter ecosystem changed four things at the same time:

1. **Android 16 KB memory pages.** Google Play blocks app updates without 16 KB support from 1 February 2027.
2. **Android Gradle Plugin (AGP) 9 and built-in Kotlin.** A single plugin that still applies the old Kotlin Gradle Plugin stops the whole Android build once built-in Kotlin is on.
3. **Swift Package Manager (SwiftPM) on iOS and macOS.** It is the default since Flutter 3.44, and the CocoaPods registry became read-only on 2 December 2026.
4. **Material and Cupertino moved out of the SDK** into the `material_ui` and `cupertino_ui` packages, deprecated in the SDK since Flutter 3.50.

Your own code is usually quick to migrate. The slow part is checking **every plugin you depend on, including the ones you never added yourself** (transitive dependencies). FlutterReady does that check in well under a second, tells you which plugin blocks which migration, shows the exact file and line, and gives you an ordered plan.

## 2. Install

FlutterReady is a single program called `ready`. You need [Rust](https://rustup.rs) 1.88 or later to build it:

```sh
git clone https://github.com/ababacarcisse/flutterready
cd flutterready
cargo install --path .
ready --version
```

## 3. Your first scan

Go to your Flutter app (the folder that contains `pubspec.yaml`) and make sure dependencies are downloaded:

```sh
cd path/to/my_app
flutter pub get
ready scan
```

`flutter pub get` matters: FlutterReady reads `pubspec.lock` and the package sources in your pub cache. It never changes your project.

To also learn whether a newer version of a blocking plugin fixes the problem, add `--online`. FlutterReady then asks pub.dev for the latest version of each package that is not ready and analyses it:

```sh
ready scan --online
```

## 4. Reading the results

The scan prints a few short sections, most important first.

**The summary.** One line per migration with its worst status and counts, then the next step of the plan:

```
 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ▲  material_ui              app + 1 package still import SDK Material (deprecated, still builds)
  →  Next step: Upgrade the Android Gradle Plugin to 8.5.1 or later
```

**The table.** Your app and every plugin with native code (plus any package with a blocker), one column per migration, and what the newest version would change:

```
  Package             Version   16KB       AGP9       SwiftPM    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ·            → 0.11.2 ready
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready
```

| Symbol | Status | Meaning |
|---|---|---|
| ● | ready | Nothing to do for this migration. |
| ▲ | warning | Works today, but with a caveat or a deprecation. Plan it. |
| ✖ | blocker | Breaks the build, or keeps your app on the old path. Fix it before you switch the migration on. |
| ? | unknown | FlutterReady could not decide (missing files, unusual layout). Check by hand or with a real build. |
| · | not concerned | The migration does not apply (for example a pure Dart package has no Android code). |

The first row is **your app itself** (its own `android/app/build.gradle`, its iOS deployment target, its own imports). On a narrow terminal the table shows symbols only.

**Blockers.** Each blocked package with what upgrading would do, then each blocker with its rule id and the first lines of evidence:

```
  camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
      android/build.gradle:24  apply plugin: 'kotlin-android'
```

Run `ready explain AGP9-KGP-APPLIED` to read what the rule means, how to fix it and the official guide it comes from. The full list is in [docs/rules.md](../rules.md).

**Warnings**, one line each, and **material_ui**, which sums up your app's imports in one line and lists the packages that still import Material from the SDK (with the version that fixes them, when there is one). Packages that could not be read are listed under **Problems**.

**The plan.** An ordered list of steps with the commands to run. The order is: upgrade Flutter if yours is older than 3.50.2, then one step that upgrades every package whose newer version fixes something (one line per package: versions, what it fixes, and for a transitive package the direct dependency it comes through), then 16 KB pages (because of the Google Play deadline), AGP 9 and built-in Kotlin, Swift Package Manager, and material_ui. Steps marked as blocking must be done before you turn the migration on.

The upgrade step starts with a `--dry-run` command: it changes nothing and shows whether pub can resolve. If it fails, pub names the constraint in the way; the plan lists the packages your `pubspec.yaml` pins to an exact version, the usual cause. Add the one pub names to both commands.

**The notes.** Packages used only by your tests, and packages that come pinned with the Flutter SDK (for example `leak_tracker_flutter_testing`, which arrives through `flutter_test` when a package such as flutter_riverpod depends on it), are left out of the report: you cannot change them, and upgrading Flutter updates the second kind. A note counts them and names those with findings; `--include-dev` shows them.

Packages that are pure Dart and have nothing to report are hidden. `ready scan --all` shows them; `ready scan --verbose` shows every finding, ready ones included, with up to ten lines of evidence. Colors follow your terminal (`NO_COLOR=1` or `--no-color` turns them off); `--ascii` replaces the symbols with `[OK] [!!] [XX] [?] -` for terminals that cannot show them.

## 5. The four migrations, in plain words

### 16 KB pages (Android)

New Android devices can use 16 KB memory pages instead of 4 KB. Native libraries (`.so` files) must be built for that. FlutterReady opens every 64-bit library (`arm64-v8a`, `x86_64`) that a plugin ships, including those inside `.aar` files, and checks that each loadable segment is aligned to 16 KB. It also flags plugins that compile native code with an NDK older than r28, and apps on AGP older than 8.5.1. Libraries downloaded from Maven during the build are not visible to a static scan: check your release build too (the plan gives the `zipalign` command).

### AGP 9 and built-in Kotlin (Android)

AGP 9 compiles Kotlin itself ("built-in Kotlin"). Plugins must stop applying the separate Kotlin Gradle Plugin (`kotlin-android` or `org.jetbrains.kotlin.android`). Flutter 3.44 lets you build on AGP 9 with built-in Kotlin turned off (`android.builtInKotlin=false`); Flutter 3.47 lets you turn it on. One unmigrated plugin is enough to break the build once it is on. FlutterReady also checks the `namespace` (required since AGP 8), `kotlinOptions`, the removed `kotlin-android-extensions` and the old variant API. Plugins that apply the Kotlin Gradle Plugin only when built-in Kotlin is off use the recommended dual setup and are reported as ready.

### Swift Package Manager (iOS and macOS)

A plugin supports SwiftPM when it has a `Package.swift` file in `ios/<plugin_name>/`, `macos/<plugin_name>/` or `darwin/<plugin_name>/`. Plugins without it only work through CocoaPods. FlutterReady also notes when `Package.swift` does not declare `FlutterFramework` (the current plugin template adds it, but apps build without it, so this is information for plugin authors, not a warning), and compares the minimum iOS version the plugin needs with your app's deployment target: with SwiftPM, a plugin that needs iOS 14 will not build in an app that targets iOS 12.

### material_ui and cupertino_ui

`package:flutter/material.dart` and `package:flutter/cupertino.dart` are deprecated in favour of `package:material_ui/material_ui.dart` and `package:cupertino_ui/cupertino_ui.dart`. They still build, so these are warnings. For your app, `dart fix --apply --code=migrate_design_widgets` rewrites the imports. Packages that re-export Material are flagged separately, because they carry Material types in their public API and must migrate first.

## 6. Fixing a blocker

For a plugin that blocks a migration you have four options, from best to worst:

1. **Upgrade it.** `ready scan --online` tells you when a newer version is ready. The plan gives the commands, for example `flutter pub upgrade --major-versions --dry-run camera_legacy` and then the same without `--dry-run`. Read the plugin's changelog: a major version can change its API.
2. **Wait or ask.** Open an issue on the plugin's repository with the rule's official guide (`ready explain <RULE>` prints the link).
3. **Replace it** with an alternative plugin that is ready.
4. **Fork it.** Apply the fix from `ready explain <RULE>` in your fork, then use it with `dependency_overrides` and a Git URL in your `pubspec.yaml`. Send the fix upstream so you can drop the fork later.

Never edit files inside the pub cache: they are shared by all your projects and overwritten by `flutter pub get`.

## 7. Proving it with a real build

A static scan cannot see everything. Once the plan is done, run a real build:

```sh
ready verify-build --platform android
ready verify-build --platform ios      # macOS with Xcode only
```

FlutterReady runs `flutter build apk --debug` (or `flutter build ios --no-codesign --debug`), shows the last output lines and, when the build fails, names the rule that matches the error. It stops the build after 30 minutes by default (`--timeout-mins`). It uses the `flutter` on your PATH, or the one in the `FLUTTER_BIN` environment variable.

## 8. Using FlutterReady in CI

```sh
ready scan --fail-on blocker            # exit code 1 if any blocker remains
ready scan --format markdown -o report.md   # a report to post on a pull request
ready scan --format json -o report.json     # for scripts
```

Exit codes: `0` success, `1` the `--fail-on` level was reached, `2` error (for example no `pubspec.lock`). In GitHub Actions, run `flutter pub get` before the scan so the pub cache is populated.

## 9. Using FlutterReady with an AI agent

AI agents often get these migrations wrong, because they happened after their training. FlutterReady gives them facts instead of guesses.

Register the MCP server once:

```sh
claude mcp add flutterready -- ready mcp     # Claude Code
```

For Cursor, add this to `.cursor/mcp.json`:

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Then copy `skills/flutter-ready/` into `~/.claude/skills/` (or your project's `.claude/skills/`) and ask your agent: *"Migrate this app with FlutterReady."* The skill tells the agent to scan, follow the plan in order, ask you before forking or replacing a plugin, and stop only when the Android build (and iOS on macOS) passes. The tools are described in [docs/agents.md](../agents.md).

## 10. Checking a package before you add it

```sh
ready check camera_android            # latest version on pub.dev
ready check camera_android@0.6.10     # a specific version
```

The archive is downloaded from pub.dev, its SHA-256 is checked, and it is analysed in memory. Nothing is written to your project.

## 11. The public index

The index is the same analysis run on popular plugins, published as a website with badges and a JSON API:

```sh
ready index build --top 1000 --out site
```

This writes `site/index.json`, `site/packages/<name>.json`, `site/badges/<name>.svg` and `site/index.html`. Plugin authors can put the badge in their README. You can scan against an index instead of downloading each package:

```sh
ready scan --index site/index.json
ready scan --index https://example.org/flutterready/index.json
```

## 12. Command reference

| Command | What it does |
|---|---|
| `ready scan [PATH]` | Scans an app. Options: `--online`, `--index <file or https URL>`, `--include-dev`, `--all`, `--verbose`, `--format text\|json\|markdown`, `--fail-on never\|warning\|blocker`, `--pub-cache <dir>`, `-o <file>`, `--no-color`, `--ascii`. |
| `ready plan [PATH]` | Prints only the ordered plan. Same options as `scan`. |
| `ready explain [RULE]` | Explains a rule, or lists all rules. `--markdown` prints the full reference. |
| `ready check NAME[@VERSION]` | Analyses a package published on pub.dev. |
| `ready index build` | Builds the static index. Options: `--top N`, `--packages a,b,c`, `--out DIR`, `--jobs N`. |
| `ready verify-build [PATH]` | Runs a real build. Options: `--platform android\|ios`, `--timeout-mins N`, `--format json`. |
| `ready mcp` | Runs the MCP server on stdio. |

Environment variables: `PUB_CACHE` (pub cache location), `FLUTTERREADY_CACHE` (where analyses of pub.dev packages are cached), `FLUTTER_BIN` (Flutter executable for `verify-build`), `HTTPS_PROXY`, `FLUTTERREADY_CA_FILE` or `SSL_CERT_FILE` (extra certificate authority, for corporate proxies), `NO_COLOR`.

## 13. FAQ and troubleshooting

**"not found locally: run `flutter pub get` first".** The package is in `pubspec.lock` but not in your pub cache. Run `flutter pub get`. If you use a custom cache, pass `--pub-cache`.

**"no pubspec.lock found".** Run the scan in the app folder (not the repository root of a monorepo), after `flutter pub get`. Pub workspaces are supported: the lockfile is searched up to four folders above.

**A plugin is reported as a blocker but my build works.** That is expected for AGP 9 today: Flutter turns built-in Kotlin off for you during the migration. The blocker means the build will break when built-in Kotlin is turned on. If you think a finding is wrong, open an issue with the package name and version.

**Does FlutterReady send my code anywhere?** No. `ready scan` reads files locally. Only `--online`, `--index <https URL>`, `check` and `index build` contact the network, and they only download public packages and index files.

**Is it fast on big apps?** Yes. Scanning 359 real plugins (1.5 GB of sources) takes about 0.07 seconds, because FlutterReady only reads the folders that matter (`pubspec.yaml`, `lib/`, `android/`, `ios/`, `macos/`, `darwin/`) and uses all CPU cores.
