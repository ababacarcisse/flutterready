---
name: flutter-ready
description: Migrate a Flutter app to the 2026-2027 stack (16 KB pages, AGP 9 / built-in Kotlin and Flutter 3.50's Android build tool minimums, Swift Package Manager, the iOS UIScene lifecycle, material_ui / cupertino_ui) with FlutterReady, plugin by plugin, and stop only when a real Android (and iOS on macOS) build passes. Use when the user asks to upgrade Flutter, fix AGP 9 / Gradle / Kotlin / CocoaPods / SwiftPM / UIScene / Xcode 27 launch / Material deprecation errors, or check whether their plugins are ready.
---

# Flutter migration with FlutterReady

Your knowledge of these migrations is probably older than they are. Trust the
FlutterReady tools and the official guides they link, not memory.

## 1. Check that FlutterReady is installed

Run `ready --version`. If it prints a version (0.5.0 or later), go on. An older
version does not check UIScene or Flutter 3.50's Android minimums: tell the user
and suggest updating with the same install command.

To check for an update, compare that version with the latest release tag:
`curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'`.
Update only with the user's yes (it installs software): rerun the install
command below, check with `"$HOME/.local/bin/ready" --version`, then ask the
user to restart the MCP server so it runs the new binary.

If the command is missing, do not install it on your own: it changes the user's
machine. Tell the user, give them the command for their system, and wait for
their yes:

- macOS and Linux (installs into `~/.local/bin`):
  `curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh`
- Windows PowerShell (installs into `%LOCALAPPDATA%\Programs\flutterready\bin`
  and adds it to the user `PATH`; open a new terminal after):
  `irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex`
- With Rust 1.88 or later:
  `cargo install --git https://github.com/ababacarcisse/flutterready --locked`

To connect the MCP server in Claude Code: `claude mcp add flutterready -- ready mcp`.

## 2. Tools

Use the `flutterready` MCP server (`ready mcp`). If it is not connected, run the
same steps with the `ready` CLI in the app folder.

| Step | MCP tool | CLI |
|---|---|---|
| Scan | `ready_scan` | `ready scan --online --format json` |
| Plan | `ready_plan` | `ready plan --online --format json` |
| Explain a rule | `ready_explain` | `ready explain AGP9-KGP-APPLIED` |
| Check one package | `ready_check_package` | `ready check camera_android@0.6.10` |
| Prove it builds | `ready_verify_build` | `ready verify-build --platform android` |
| README badge for a plugin the user maintains | none | `ready badge my_plugin --format markdown` |
| Report a wrong result or an idea (user submits) | `ready_report` | `ready report --kind false-positive --rule ID --package p --package-version v --summary "..." --by agent` |

The CLI JSON has no `next_step`: use the first plan step. Exit code `2` means an
error (for example no `pubspec.lock`); the message is on stderr.

## 3. Workflow

1. Run `flutter pub get` in the app, then `ready_scan` with `online: true`.
   `next_step` says where to start.
2. Read the plan from `ready_plan` and follow it in order, one step at a time.
   Each step has a `kind`: `flutter` (upgrade or check the SDK), `upgrade`
   (packages whose newer version fixes something), then `migration` steps:
   Flutter 3.50's Android build tools (AGP, Gradle, Kotlin Gradle Plugin) when
   the app is below them, 16 KB pages, built-in Kotlin, Swift Package Manager,
   UIScene, material_ui.
3. The `upgrade` step:
   - Run its `--dry-run` command first: it changes nothing, while a failed real
     run can leave `pubspec.yaml` rewritten.
   - If pub names a conflict with a package in `project.pinned_dependencies`,
     add that package to both commands. Ask the user first when a comment in
     `pubspec.yaml` explains the pin.
   - A transitive package (`direct: false`) only moves within its parent's
     constraint: upgrade a package from its `via` list if it does not move.
   - Read the changelogs of new major versions, run `flutter analyze`, fix the
     errors, and report the deprecations.
4. For a package with no ready version, call `ready_explain` on its rule and
   tell the user the options: wait, another package (check it with
   `ready_check_package`), or a fork. Do not fork, add `dependency_overrides`,
   or replace a package without the user's yes.
5. Change the app's own files as the rule's fix says, for example:
   - `APP-AGP-BELOW-FLUTTER-MIN`, `APP-GRADLE-BELOW-FLUTTER-MIN`: set
     `id("com.android.application") version "9.3.1" apply false` in
     `android/settings.gradle(.kts)` and `distributionUrl` to
     `gradle-9.5.0-all.zip` in `android/gradle/wrapper/gradle-wrapper.properties`
     (Flutter 3.50 needs AGP 9.1.1+ and Gradle 9.3.1+; AGP 10 is not supported).
   - `APP-KGP-APPLIED`: wait for the plan's last AGP 9 step. Remove
     `kotlin-android` from `android/app/build.gradle(.kts)` only in the same
     change that sets `android.builtInKotlin=true`: while built-in Kotlin is
     off, the app's own Kotlin code still needs it.
   - `APP-UISCENE-AUTO`: with Flutter 3.41+, run `flutter build ios --no-codesign`;
     it migrates the unmodified AppDelegate and Info.plist. Commit both files.
   - `APP-UISCENE-MANUAL`, `APP-UISCENE-ROOT-VIEW-CONTROLLER`: conform
     AppDelegate to `FlutterImplicitEngineDelegate`, move
     `GeneratedPluginRegistrant.register` and method channels into
     `didInitializeImplicitFlutterEngine(_ engineBridge:)` (with
     `engineBridge.pluginRegistry` and
     `engineBridge.applicationRegistrar.messenger()`), stop reading
     `window?.rootViewController`, and add `UIApplicationSceneManifest` with
     `FlutterSceneDelegate` to `ios/Runner/Info.plist`.
   - `UISCENE-LAUNCH-API`: call the plugin's setup from
     `application(_:didFinishLaunchingWithOptions:)`, as its README says.
   - material_ui: run `dart fix --apply --code=migrate_design_widgets`. `dart fix` does not rewrite
   `export` directives: change those by hand. If `flutter analyze` then reports
   `ambiguous_import` for GlobalMaterialLocalizations, import
   `flutter_localizations` with `show GlobalWidgetsLocalizations`.
6. Turn a migration on only when its blockers are gone (for example
   `android.builtInKotlin=true` in `android/gradle.properties`, Flutter 3.47+).
7. Rescan after each step: the plan updates itself.
8. Run `ready_verify_build` for `android`, and for `ios` on macOS. When it fails,
   read `diagnoses` and `tail`, run `ready_explain` on each matched rule, fix
   the cause, and run it again.
9. You are done when the scan has no blocker you can fix and the builds pass.
   Report what changed, what still waits on a plugin maintainer, and the build
   results.

## 4. Rules

- Run the dry run before the real upgrade.
- Ask before forking a plugin, adding `dependency_overrides`, or replacing a
  package.
- Never disable tests, lints, checks or a migration flag just to get a green build.
- Never edit files inside the pub cache; changes there are lost and invisible.
- Keep each migration in its own commit so the user can review and revert.
- A static scan can miss native libraries pulled from Maven or CocoaPods; only
  the real build is proof.
- Packages with `dependency: with_flutter` (for example
  leak_tracker_flutter_testing through flutter_test) come pinned with the
  Flutter SDK: there is nothing to upgrade except Flutter itself.
- `SPM-NO-FLUTTERFRAMEWORK` is informational (status ready): apps build without
  it. Do not upgrade or fork a plugin only for it.
- Do not turn UIScene off (`_UIApplicationSceneManifest`,
  `enable-uiscene-migration: false`) to get a green build: Xcode 27 requires
  UIScene. After the UIScene steps, ask the user to test deep links, shortcuts,
  notifications and background tasks: a scan cannot see every lifecycle use.
- When FlutterReady is wrong (a status that a real build or the official guide
  contradicts), crashes, or misses a rule, prepare a report with `ready_report`
  and show it. Never open or submit it without the user's yes. Search existing
  issues first (`search_url`), one problem per report, give the rule id and the
  package version, and put no private data in it (no paths, app names, secrets).

Full reference: `docs/agents.md` in the FlutterReady repository
(https://github.com/ababacarcisse/flutterready/blob/main/docs/agents.md).
