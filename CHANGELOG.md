# Changelog

## 0.2.0 (unreleased)

Feedback from a first real app (Flutter 3.38, AGP 8.11, 470 Material imports) on Windows.

- New terminal output: a summary at the top (one line per migration and the next step), a compact table, blockers then warnings, a material_ui section that sums up the app's imports in one line, then the plan. Colors with `NO_COLOR` and `--no-color` respected, plain text when piped or written with `-o`, `--ascii` for terminals without Unicode symbols, width adapted to the terminal (60 to 140 columns).
- The plan starts with a Flutter step: upgrade to 3.50.2 or later when the installed version is older (read from the SDK the project uses), or check the version when it is unknown.
- Packages used only by `dev_dependencies` (test and tooling packages) are skipped and counted in a note; `--include-dev` scans them.
- The "latest version" shown in the table and the plan now agree: a migration a package does not concern counts as ready.
- material_ui findings are summarized (counts of imports and files, three evidence lines at most) and come after AGP 9 and SwiftPM, since the in-SDK libraries still build.
- The plan mentions `MaterialUiCompatibilityBridge` and `CupertinoUiCompatibilityBridge` for dependencies that have not migrated, and Flutter 3.50.2 for `flutter gen-l10n`.
- Windows paths no longer show the `\\?\` prefix.
- Rules version 2026.12.3.

## 0.1.0 (unreleased)

First public version.

- `ready scan`: reads `pubspec.lock` (transitive dependencies included) and checks every package for 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager and material_ui, with file-and-line evidence and an ordered plan. Text, Markdown and JSON output, `--fail-on` for CI.
- `ready scan --online` and `--index`: finds newer versions that fix each blocker.
- `ready check`: analyses any package published on pub.dev.
- `ready index build`: static index of popular plugins (JSON, badges, HTML).
- `ready verify-build`: real Flutter build with known errors mapped to rules.
- `ready mcp`: MCP server with five tools, for protocol revisions 2024-11-05 to 2026-07-28.
- Agent skill in `skills/flutter-ready/`.
- Rules checked against the official guides on 24 December 2026.
