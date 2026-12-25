# Changelog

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
