# Architecture

This page explains how FlutterReady is built, for contributors and for AI agents working on the code.

## One rule engine, three ways in

```
                 ┌────────────── PackageFiles ──────────────┐
pub cache dir ──▶│ DirFiles  (src/files.rs)                 │
pub.dev .tar.gz ▶│ MemFiles  (in memory, size-capped)       │──▶ rules::analyze ──▶ PackageReport
test fixtures ──▶│ MemFiles::from_map                       │      (src/rules/)
                 └──────────────────────────────────────────┘
```

Every rule reads a package through the `PackageFiles` trait, so the CLI scan (local pub cache), `ready check` and the index (pub.dev archives) produce identical results. `scripts/real_world_check.py` verifies that on hundreds of real plugins.

## Modules

| File | Role |
|---|---|
| `src/main.rs` | Command line (`clap`), exit codes, output selection. |
| `src/scan.rs` | `ready scan` in two phases. Phase 1 reads `pubspec.lock`, locates every package (SDK packages through `package_config.json`) and parses its pubspec, which gives the dependency graph from the app's `dependencies`: a package reachable only from `dev_dependencies` is marked dev-only and skipped unless `--include-dev` (if the graph is incomplete, the package is kept). Phase 2 runs the rules in parallel (`rayon`), adds `latest` info and builds the plan. Paths go through `dunce`, so Windows never shows `\\?\` prefixes. |
| `src/lockfile.rs` | `pubspec.lock` reader. Validates package names and versions before they are used in paths or URLs. |
| `src/locate.rs` | Finds package roots: `.dart_tool/package_config.json` first, then the pub cache layout (hosted, git, path). |
| `src/pubspec.rs` | The parts of `pubspec.yaml` that matter: plugin platforms, `pluginClass`, `ffiPlugin`, `sharedDarwinSource`, dependencies. |
| `src/project.rs` | Facts about the app itself: AGP and Gradle versions, `gradle.properties`, iOS/macOS deployment targets, SwiftPM integration, the app module's Kotlin plugin, the app's own imports. |
| `src/rules/agp9.rs` | AGP 9 / built-in Kotlin rules. |
| `src/rules/swiftpm.rs` | Swift Package Manager rules. |
| `src/rules/material.rs` | material_ui / cupertino_ui rules. |
| `src/rules/pagesize.rs` | 16 KB page rules (ELF and AAR inspection, NDK version). |
| `src/rules/catalog.rs` | Documentation of every rule id; source of `docs/rules.md` and `ready explain`. |
| `src/gradle.rs` | Lightweight Gradle reader: strips comments, keeps strings, tracks `{}` blocks to know whether a line is inside `if`, `android { }`, and so on. Not a full parser, on purpose. |
| `src/elf.rs` | Minimal bounds-checked ELF program-header reader. |
| `src/yaml.rs` | YAML loading with a size cap and alias refusal. |
| `src/plan.rs` | Turns a report into ordered steps. |
| `src/render/` | Text and Markdown output as pure functions over one buffer: `facts.rs` (what each section says), `layout.rs` (display width, wrapping), `style.rs` (glyphs, colors, ASCII fallback), `text.rs`, `markdown.rs`. `sanitize` strips control characters from package-provided text. |
| `src/pubdev.rs` | pub.dev client (rustls, proxy and custom CA support), archive download with SHA-256 check, analysis cache. |
| `src/index.rs` | Index builder: collects popular plugins, writes JSON, badges and a static HTML page. |
| `src/verify.rs` | Runs a real `flutter build` with a timeout and maps known errors to rule ids. |
| `src/mcp.rs` | MCP server over stdio. |

## Data model

`src/model.rs` defines everything that is serialised:

- `Status`: `not_applicable < ready < unknown < warning < blocker`. The ordering lets `max()` give a package's worst status.
- `Migration`: `page_size_16k`, `agp9`, `swift_pm`, `material_ui`.
- `Finding`: a rule id, a migration, a status, a title, a detail and `Evidence` (file, line, snippet).
- `PackageReport`: one package with its findings, a per-migration `summary`, an optional `latest` (analysis of a newer version) and an optional `error`.
- `ScanReport`: the project facts, the app's own report, all package reports, totals, the plan and notes. This is the `--format json` output.

## Adding or changing a rule

1. Write the rule in the right `src/rules/*.rs` file and give it a stable id with the migration prefix (`AGP9-`, `SPM-`, `MUI-`, `16K-`, `APP-`).
2. Add a unit test next to it with a realistic snippet (copy the shape of a real plugin, not a toy).
3. Document it in `src/rules/catalog.rs`. A test fails if an emitted id is missing from the catalog.
4. Regenerate the reference: `cargo run -- explain --markdown > docs/rules.md`. A test fails if the file is stale.
5. Bump `RULES_VERSION` in `src/lib.rs`, so cached analyses of pub.dev packages are recomputed.
6. Run `python3 -I scripts/real_world_check.py target/release/ready --top 300` and look at the new findings on real plugins before you open a pull request.

Each rule must cite the official guide it follows. Migration details change quickly: link the source, quote versions exactly, and prefer a warning over a blocker when the official guide does not say the build breaks.

## Security model

FlutterReady reads untrusted input: archives from pub.dev and packages in the pub cache. The design rules are:

- No `unsafe` code (`#![forbid(unsafe_code)]`).
- Every size is capped: YAML 4 MB, a file 64 MB, an archive 128 MB compressed and 512 MB decompressed, 20,000 files per package, MCP messages 4 MB.
- Archives are read in memory; entries with absolute paths, `..`, links or devices are skipped. The SHA-256 published by pub.dev is checked.
- YAML aliases are refused before parsing (they allow exponential memory use with the YAML library).
- Directory walks never follow symbolic links.
- Package names and versions are validated before they are used in a URL, a cache path or an output file name.
- Text from packages is stripped of control characters before it reaches a terminal; HTML output is escaped and ships no external script.
- `verify-build` runs a fixed command line without a shell.
- Network access only with `--online`, `--index <https URL>`, `check` and `index build`, over HTTPS only.
