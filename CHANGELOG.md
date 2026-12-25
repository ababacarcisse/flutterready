# Changelog

## 0.5.0 (2026-12-25)

Feedback from agents and people, prepared by the tool and submitted by the user:

- `ready report` prepares a GitHub issue about a wrong result (`--kind false-positive`), a missed problem (`missed`), a crash or invalid output (`bug`) or an idea (`suggestion`). It prints the title, the labels, the Markdown body, a link that searches the existing issues and a link that opens GitHub's form already filled in. It sends nothing. Options: `--rule` (checked against the catalog), `--package` and `--package-version` (checked against pub.dev's rules), `--summary` (one line, at most 120 characters), `--details`, `--expected`, `--actual`, `--by agent|person`, `--format text|markdown|json|url`.
- New MCP tool `ready_report`, with the same inputs. It returns `title`, `labels`, `body`, `url`, `search_url`, `removed` and `next_step`, and its description tells the agent never to submit without the user's yes, to search existing issues first, and to keep one problem per report.
- The report holds only the FlutterReady and rules versions, the OS and CPU architecture, the kind, the rule, the package and the given text. A redaction pass masks absolute paths, emails, URLs with credentials or a query string and token-like strings with `[removed]`, puts @mentions in backticks, and lists what changed.
- New issue forms `agent-bug.yml` (labels `agent-report`, `bug`) and `agent-suggestion.yml` (labels `agent-report`, `enhancement`), with a required "The user reviewed this report and it contains no private data" box.
- Docs: "Report a problem or a suggestion" in docs/agents.md, and the guides, the README, the skill and the agent snippet explain when and how to report.

## 0.4.0 (2026-12-25)

Badges for plugin maintainers, a real before/after, and corrections from a check of every date and requirement against the official pages (25 December 2026).

Badges for plugin maintainers:

- `ready badge <package>` prints the README badge of a plugin, ready to paste: Markdown (GitHub and pub.dev), HTML, and the badge and report URLs. `--format markdown|html|json` prints one form only; `--index-url` points to a fork's own index. Names are checked against pub.dev's rules.
- `ready index build` writes a report page per package (`packages/<name>.html`), where the badge links, and gives each row of `index.html` an anchor. New options: `--extra-packages FILE` and `--site-url`.
- The badge counts every migration, UIScene included, shows "N unknown" when the analysis could not decide, names the migrations in its tooltip, and uses colors with AA contrast.
- The nightly index also builds the plugins listed in `data/extra-packages.txt`: maintainers add their plugin with a pull request.

Plan:

- The app's own `kotlin-android` is no longer removed in an early step. The last AGP 9 step is now "Turn on built-in Kotlin and remove kotlin-android from the app", after the plugin steps: while `android.builtInKotlin=false`, the app's Kotlin code still needs the Kotlin Gradle Plugin to compile.

Corrections:

- `APP-KGP-BELOW-FLUTTER-MIN`: Gradle raises the version to 2.4.10 and Flutter logs the warning; only a strict constraint below 2.4.10 fails.
- 16 KB: the linker flags for NDK r27 and older are `-Wl,-z,max-page-size=16384` and `-Wl,-z,common-page-size=16384`.
- `AGP9-OLD-VARIANT-API`: the Transform API (`registerTransform`) was already removed in AGP 8.0.
- `SPM-NO-FLUTTERFRAMEWORK` says where its "apps build without it" comes from (a real Flutter 3.50.4 build), since the official guide lists FlutterFramework as a step for plugin authors.

Docs:

- docs/en/before-after.md and docs/fr/before-after.md: one app taken from 14 blockers to 4 with the plan, with the real scans and every change.
- docs/testing.md and a "Test report" issue form, for developers who try FlutterReady on their own app.

## 0.3.0 (2026-12-25)

A fifth migration, and Flutter 3.50's new Android build tool minimums. Rules checked against the official guides on 25 December 2026.

UIScene lifecycle (iOS):

- New migration: the UIScene lifecycle, which Xcode 27 (iOS 27 SDK) makes mandatory. Apps built with Xcode 27 that have not adopted UIScene fail to launch. JSON id `uiscene`; the table column is `UIScene` (`UIS` on a narrow terminal). See https://docs.flutter.dev/release/breaking-changes/uiscenedelegate.
- The app's own files: `APP-UISCENE-AUTO` (warning) when the AppDelegate is the unmodified Flutter template, which Flutter 3.41+ migrates by itself; `APP-UISCENE-MANUAL` (blocker) when it is customized and must be migrated by hand; `APP-UISCENE-ROOT-VIEW-CONTROLLER` (blocker) when it reads `window.rootViewController`, which crashes under UIScene; `APP-UISCENE-DISABLED` (warning) when UIScene is turned off (`_UIApplicationSceneManifest`, or `enable-uiscene-migration: false` in pubspec.yaml); `APP-UISCENE-READY` when it is done.
- Plugins: `UISCENE-APP-DELEGATE-ONLY` (blocker) for plugins that handle app-delegate events with no scene delegate, `UISCENE-DELEGATE-WINDOW` (blocker) for plugins that read the app delegate's window, `UISCENE-LAUNCH-API` (warning) for plugins whose setup must be called from the AppDelegate, `UISCENE-DEPRECATED-WINDOW-API` (warning), `UISCENE-NO-SOURCES` (unknown) for plugins with no readable iOS source, and `UISCENE-SCENE-DELEGATE` and `UISCENE-READY` (ready).
- The plan has UIScene steps between Swift Package Manager and material_ui: let Flutter migrate the app, or migrate the AppDelegate by hand, plugins that are not ready, launch setup calls, turning UIScene back on, then a test on iOS.

Flutter 3.50 Android minimums:

- New app rules from https://docs.flutter.dev/release/breaking-changes/android-build-tool-minimum-versions: `APP-AGP-BELOW-FLUTTER-MIN` (blocker, AGP below 9.1.1), `APP-AGP-10-UNSUPPORTED` (blocker, AGP 10 or later), `APP-GRADLE-BELOW-FLUTTER-MIN` (blocker, Gradle below 9.3.1) and `APP-KGP-BELOW-FLUTTER-MIN` (warning, Kotlin Gradle Plugin below 2.4.10).
- `APP-AGP-BELOW-9` is retired: `APP-AGP-BELOW-FLUTTER-MIN` replaces it, and is now a blocker.
- A new plan step, "Move the app to AGP 9.3.1, Gradle 9.5.0, … (required by Flutter 3.50)", comes right after the package upgrades and before every 16 KB step, because Flutter 3.50 refuses to build below these versions. Its detail gives the reason for each tool, says that these are the versions of Flutter 3.50's template, and shows the Kotlin DSL lines to set in `android/settings.gradle.kts` and `android/gradle/wrapper/gradle-wrapper.properties` (and the Groovy form). When only the Kotlin Gradle Plugin is too old, the step is "recommended" instead of "required". When that step is there, the separate "Upgrade the Android Gradle Plugin to 8.5.1 or later" step of the 16 KB section is left out.
- `APP-KGP-BELOW-FLUTTER-MIN` is not reported when `android.builtInKotlin=true`.
- The plan's Flutter step now says that Flutter 3.50 needs AGP 9.1.1+ and Gradle 9.3.1+.
- JSON: `project.kgp_version`, the Kotlin Gradle Plugin version the app declares.
- `AGP9-OLD-VARIANT-API` now links to the Flutter Gradle Plugin Variant API page and says the legacy API is scheduled for removal in AGP 10.

Tests and docs:

- A test app on the `test-app` branch (`testbed/`, CI workflow `testbed.yml`) uses real pub.dev packages chosen so that the rules fire, and checks the report against a list of expected rule ids on Linux and macOS.
- The user guides (English and French) have step-by-step sections for UIScene and for the Flutter 3.50 Android minimums. CONTRIBUTING.md has ground rules and the steps to add a rule.
- Rules version 2026.12.5.

## 0.2.0 (2026-12-25)

Feedback from a first real app (Flutter 3.38, AGP 8.11, 470 Material imports) on Windows.

- New terminal output: a summary at the top (one line per migration and the next step), a compact table, blockers then warnings, a material_ui section that sums up the app's imports in one line, then the plan. Colors with `NO_COLOR` and `--no-color` respected, plain text when piped or written with `-o`, `--ascii` for terminals without Unicode symbols, width adapted to the terminal (60 to 140 columns).
- The plan starts with a Flutter step: upgrade to 3.50.2 or later when the installed version is older (read from the SDK the project uses), or check the version when it is unknown.
- Packages used only by `dev_dependencies` (test and tooling packages) are skipped and counted in a note; `--include-dev` scans them.
- The "latest version" shown in the table and the plan now agree: a migration a package does not concern counts as ready.
- material_ui findings are summarized (counts of imports and files, three evidence lines at most) and come after AGP 9 and SwiftPM, since the in-SDK libraries still build.
- The plan mentions `MaterialUiCompatibilityBridge` and `CupertinoUiCompatibilityBridge` for dependencies that have not migrated, and Flutter 3.50.2 for `flutter gen-l10n`.
- Windows paths no longer show the `\\?\` prefix.

Then tested end to end on that real app with Flutter 3.41.2 and 3.50.4: the plan was applied on a copy (package upgrades, `dart fix`, re-exports, localizations) until `flutter analyze` reported no error.

- One upgrade step right after Flutter lists every package whose newer version fixes something, one line each (versions, what it fixes, what stays open, the direct dependency a transitive package comes through), instead of an upgrade step per migration that repeated packages. JSON: plan steps have a `kind` (`flutter`, `upgrade`, `migration`) and upgrade steps an `upgrades` list.
- The upgrade step starts with `flutter pub upgrade --major-versions --dry-run`, because a failed real run can leave pubspec.yaml rewritten, and names the dependencies pubspec.yaml pins to an exact version (`project.pinned_dependencies`), the usual reason resolution fails.
- Transitive packages carry `via`: the app's direct dependencies that pull them in.
- Packages reached only through Flutter SDK packages (for example leak_tracker_flutter_testing through flutter_test, which flutter_riverpod 3 depends on) get the dependency kind `with_flutter` and are left out, with a note naming those with findings.
- `SPM-NO-FLUTTERFRAMEWORK` is now informational (ready): Flutter 3.50 builds apps with such plugins and only warns the plugin's author in its example app.
- material_ui and cupertino_ui themselves are no longer reported as importing the in-SDK libraries (they do it on purpose, for the compatibility bridges).
- The material_ui step says that `dart fix` does not rewrite re-exports (with the files), how to fix `ambiguous_import` on GlobalMaterialLocalizations, and ends with `flutter analyze`.
- The table hides plugins with nothing checked (Linux-only or web-only), iOS and macOS warnings of one rule share a line, and the material_ui summary line is shorter.
- JSON reports carry `schema_version` (2); the MCP scan result adds `next_step`.
- A CI workflow scans a real Flutter app (created with real pub.dev plugins) on Linux, macOS and Windows, and checks the JSON report and the MCP server.
- Rules version 2026.12.4.

Install and docs:

- Ready-made binaries for Linux (x86_64, aarch64, static), macOS (x86_64, Apple silicon) and Windows (x86_64) on every GitHub release, with a SHA256SUMS file.
- Releases publish themselves: a push to main with a new version in Cargo.toml runs the tests, builds the binaries, creates the tag and publishes the release.
- One-line installers: `scripts/install.sh` for macOS and Linux, `scripts/install.ps1` for Windows. Both check the SHA-256 checksum and never need admin rights. See docs/install.md.
- Step-by-step guides in English and French, a setup page for eight AI clients (docs/agents.md), a snippet for an app's own agent instructions (docs/ai/AGENTS-snippet.md), and llms-full.txt.
- The code is split by concern (render/text, plan, scan/graph, mcp, project/sdk) with a header in every module. Output is unchanged.

## 0.1.0 (not published)

First public version.

- `ready scan`: reads `pubspec.lock` (transitive dependencies included) and checks every package for 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager and material_ui, with file-and-line evidence and an ordered plan. Text, Markdown and JSON output, `--fail-on` for CI.
- `ready scan --online` and `--index`: finds newer versions that fix each blocker.
- `ready check`: analyses any package published on pub.dev.
- `ready index build`: static index of popular plugins (JSON, badges, HTML).
- `ready verify-build`: real Flutter build with known errors mapped to rules.
- `ready mcp`: MCP server with five tools, for protocol revisions 2024-11-05 to 2026-07-28.
- Agent skill in `skills/flutter-ready/`.
- Rules checked against the official guides on 24 December 2026.
