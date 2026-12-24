# Changelog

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
