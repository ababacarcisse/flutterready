# Architecture

This page explains how FlutterReady is built, for contributors and for AI agents working on the code. Read it before your first change. The one-line code map is also in [AGENTS.md](../AGENTS.md) and [CONTRIBUTING.md](../CONTRIBUTING.md).

## The big picture

FlutterReady is one Rust crate with a library (`src/lib.rs`) and a thin binary (`src/main.rs`, the `ready` command). The library does all the work. The binary parses arguments, picks the output look and writes the result.

```
pubspec.lock, pub cache, app files ──▶ scan ──▶ ScanReport (with plan) ──▶ text, Markdown, JSON, MCP
                                         │
                                         ├──▶ rules::analyze  (one call per package)
                                         └──▶ pubdev          (only with --online)
```

The same report feeds every output: the terminal view, Markdown, JSON and the MCP tools. A renderer never computes anything new about a package; it only reads the report.

## One rule engine, three ways in

```
                 ┌────────────── PackageFiles ──────────────┐
pub cache dir ──▶│ DirFiles  (src/files.rs)                 │
pub.dev .tar.gz ▶│ MemFiles  (in memory, size-capped)       │──▶ rules::analyze ──▶ Vec<Finding>
test fixtures ──▶│ MemFiles::from_map                       │      (src/rules/)
                 └──────────────────────────────────────────┘
```

Every rule reads a package through the `PackageFiles` trait. So the local scan (pub cache), `ready check` and the index (pub.dev archives) give identical results. `scripts/real_world_check.py` checks that on hundreds of real plugins. No rule touches the network or the disk directly.

## A scan, step by step

`scan::scan` (in `src/scan/mod.rs`) turns an app folder into a `ScanReport`. It reads files and, with `--online`, pub.dev. It never writes into the project or the pub cache.

1. **Read the app.** Parse `pubspec.yaml`, then find `pubspec.lock` and `.dart_tool/package_config.json` in the app folder or up to four folders above it (pub workspaces). `project::analyze` reads the app's own facts: AGP, Gradle and Kotlin Gradle Plugin versions, `gradle.properties`, deployment targets, SwiftPM integration, the app module's Kotlin plugin, the app's own imports, and its `ios/Runner/Info.plist` and `AppDelegate` for UIScene. `project/toolchain.rs` compares the build tool versions with Flutter 3.50's minimums, and `project/uiscene.rs` decides whether Flutter can migrate the `AppDelegate` by itself. `project/sdk.rs` finds the Flutter SDK and reads its version from files, without running `flutter`.
2. **Phase 1, in parallel: locate.** For every locked package, SDK packages included, `locate` finds its root (from `package_config.json` first, then the pub cache layout for hosted, git and path packages) and its pubspec is parsed once. This gives the dependency graph.
3. **Walk the graph** (`src/scan/graph.rs`, pure functions, no file reads):
   - Everything reachable from the app's `dependencies` (never `dev_dependencies`) ships. A package that does not is `dev_only`. If a reachable package has no readable pubspec, the graph is incomplete, nothing is marked `dev_only`, and a note says so.
   - A transitive package that ships only because a Flutter SDK package (such as `flutter_test`) depends on it is `with_flutter`: the SDK pins its version.
   - For each transitive package, `via` lists the app's direct dependencies that pull it in.
4. **Phase 2, in parallel: analyse.** The rules run on every package that ships (all packages with `--include-dev`), with `rayon`. Dev and `with_flutter` packages are left out of the report unless `--include-dev`, and a note counts them.
5. **Newer versions.** With `--index`, `latest` comes from an index file. With `--online`, `pubdev` downloads and analyses the newest version of each hosted package that has a warning or a blocker.
6. **Plan.** `plan::build` turns the report into ordered steps (below), and the report gets its totals and notes.

Paths go through `dunce`, so Windows paths never show the `\\?\` prefix.

## The plan

`src/plan/` reads only the report: no file, network or Flutter call happens there. The steps come in a fixed order, each with a `kind`:

| Order | `kind` | File | What it holds |
|---|---|---|---|
| 1 | `flutter` | `plan/flutter.rs` | Upgrade Flutter to 3.50.2 or later, or check the version when it could not be read. No step when Flutter is recent enough. |
| 2 | `upgrade` | `plan/upgrade.rs` | One step for every package whose newer version fixes at least one migration, with one `upgrades` entry per package (`package`, `from`, `to`, `direct`, `fixes`, `still_open`, `via`). Dry-run command first. |
| 3 | `migration` (`agp9`) | `plan/migrations.rs` (`android_tools_step`) | Flutter 3.50's Android build tools, when the app is below them: one step that moves AGP, Gradle and the Kotlin Gradle Plugin to the Flutter 3.50 template versions. It comes before every other Android step, because Flutter 3.50 refuses to build below these versions. Blocking unless only the Kotlin Gradle Plugin is too old ("recommended"). |
| 4+ | `migration` | `plan/migrations.rs` | One group of steps per migration, in this order: 16 KB pages (Google Play deadline first), AGP 9 / built-in Kotlin, Swift Package Manager, UIScene, material_ui (last, because the SDK libraries still build). Each group has the app's own changes, the plugins with no ready version, and a check build. |

A package appears in one upgrade step only. A package whose newer version still leaves a migration open (`still_open`) also appears in that migration's "has no ready version yet" step. The Flutter versions quoted in the plan come from docs.flutter.dev and are listed at the top of `src/plan/mod.rs`.

## Rendering

`src/render/` holds every output. Each renderer is a pure function from a report to a `String`, so it is fast (one buffer) and easy to test. The caller chooses the options (width, color, ASCII) and writes through `anstream`, which strips or translates styles for pipes, files, `NO_COLOR` and old Windows consoles.

- `render/facts.rs` decides **what** each section says (counts, which packages to list, the next step). Text and Markdown both use it, so they never disagree.
- `render/layout.rs` does column arithmetic, wrapping and the output buffer.
- `render/style.rs` holds glyphs, colors and their ASCII fallbacks. A color never carries meaning alone: every status keeps a glyph and, where there is room, a word.
- `render/text/` is the terminal view, one file per section: `summary.rs` (header and summary), `table.rs` (package table), `findings.rs` (blockers, warnings, material_ui, problems, notes), `plan.rs` (the plan), `check.rs` (`ready check`) and `verify.rs` (`ready verify-build`). `text/mod.rs` holds the entry points and the shared pieces.
- `render/markdown.rs` is the GitHub Markdown report, for pull request comments and CI job summaries. Every package-provided string is escaped.
- JSON is `serde_json` on the model types, in `src/main.rs`.
- `render::sanitize` strips control characters from text that comes from packages.

## MCP server

`src/mcp/mod.rs` handles JSON-RPC over stdio: framing, version negotiation and the read loop. `src/mcp/tools.rs` defines the six tools (`tools/list`) and what each call runs, including `compact`, the smaller scan view returned by `ready_scan`. The tools call the same library functions as the CLI. See [agents.md](agents.md) for the protocol and the tool reference.

## Code map

| Path | Role |
|---|---|
| `src/main.rs` | The `ready` command line (`clap`): parses arguments, picks width, color and ASCII, writes output, sets exit codes. |
| `src/lib.rs` | Crate root: module list, `TOOL_VERSION`, `RULES_VERSION`, `#![forbid(unsafe_code)]`. |
| `src/model.rs` | Serialisable data model shared by everything: `Status`, `Migration`, `Finding`, `PackageReport`, `PlanStep`, `ScanReport`. Field names are a public format. No I/O. |
| `src/scan/mod.rs` | `ready scan`: lockfile and local packages to `ScanReport`, in two parallel phases. |
| `src/scan/graph.rs` | Dependency graph walks: what ships, what comes with the Flutter SDK, and `via`. Pure functions. |
| `src/project/mod.rs` | Facts about the app itself: AGP, Gradle, `gradle.properties`, deployment targets, SwiftPM, the app's own findings. |
| `src/project/toolchain.rs` | The app's AGP, Gradle and Kotlin Gradle Plugin versions against the minimums of Flutter 3.50 (constants at the top, with the source). |
| `src/project/uiscene.rs` | The app's own UIScene migration: scene manifest in `Info.plist`, `AppDelegate` compared line by line with the Flutter templates, root view controller reads. |
| `src/project/sdk.rs` | Finds the Flutter SDK a project uses and reads its version from files, size-capped and validated. |
| `src/lockfile.rs` | `pubspec.lock` reader. Validates package names and versions before they reach a path or a URL. |
| `src/locate.rs` | Finds where each locked package lives: `package_config.json` first, then the pub cache layout. Only computes paths. |
| `src/pubspec.rs` | The parts of a package's `pubspec.yaml` that matter for native code. |
| `src/files.rs` | `PackageFiles`: a read-only, size-capped view of a package, from a folder (`DirFiles`) or an archive in memory (`MemFiles`). |
| `src/gradle.rs` | Lightweight Gradle reader (Groovy and Kotlin DSL): strips comments, keeps strings, tracks `{}` blocks. Not a full parser, on purpose. |
| `src/elf.rs` | Minimal, bounds-checked ELF reader for the 16 KB alignment check. |
| `src/yaml.rs` | Safe YAML loading: size cap, aliases refused. |
| `src/rules/mod.rs` | `rules::analyze`: runs every rule on one package through `PackageFiles`. |
| `src/rules/pagesize.rs` | 16 KB pages: ELF alignment of bundled `.so` files (also inside `.aar`), NDK version. |
| `src/rules/agp9.rs` | AGP 9 and built-in Kotlin: reads the plugin's Android Gradle script. |
| `src/rules/swiftpm.rs` | Swift Package Manager: `Package.swift` location, minimum platform, CocoaPods. |
| `src/rules/uiscene.rs` | UIScene lifecycle: reads the plugin's Swift and Objective-C sources for app-delegate events, scene delegates and window APIs. |
| `src/rules/material.rs` | material_ui / cupertino_ui: imports and re-exports of the in-SDK libraries. |
| `src/rules/catalog.rs` | Documentation of every rule id: the source of `ready explain` and `docs/rules.md`. |
| `src/plan/mod.rs` | Step builder and step order. |
| `src/plan/flutter.rs` | The Flutter step. |
| `src/plan/upgrade.rs` | The package upgrade step. |
| `src/plan/migrations.rs` | The steps of each migration. |
| `src/plan/tests.rs` | Plan tests on reports built by hand. |
| `src/render/mod.rs` | Output entry points, `TextOptions`, `sanitize`. |
| `src/render/facts.rs` | What each section says, shared by text and Markdown. |
| `src/render/layout.rs` | Widths, wrapping, the output buffer. |
| `src/render/style.rs` | Glyphs, colors, ASCII fallbacks. |
| `src/render/text/` | Terminal views, one file per section (`summary`, `table`, `findings`, `plan`, `check`, `verify`). |
| `src/render/markdown.rs` | GitHub Markdown report, with escaping. |
| `src/render/render_tests.rs` | Renderer tests: widths, ASCII, color, escaping. |
| `src/mcp/mod.rs` | MCP over stdio: JSON-RPC framing, versions, read loop, message size cap. |
| `src/mcp/tools.rs` | The MCP tools and the compact scan view. |
| `src/pubdev.rs` | pub.dev client (rustls, proxy, custom CA), archive download with SHA-256 check, analysis cache. |
| `src/index.rs` | Public index: JSON, per-package JSON and report pages, a static HTML table, package list files. |
| `src/badge.rs` | Shields-style SVG badges, the `ready badge` snippets and index URL checks. |
| `src/report.rs` | `ready report` and the `ready_report` tool: feedback issues with a redaction pass and a pre-filled GitHub form URL. No I/O. |
| `src/verify.rs` | `ready verify-build`: runs a fixed `flutter build`, with a timeout, and maps known errors to rule ids. |
| `tests/cli.rs` | End-to-end tests of the binary on the fixtures. |
| `tests/fixtures/` | Sample apps, pub caches, an SDK and index files (see [CONTRIBUTING.md](../CONTRIBUTING.md#add-a-fixture)). |

## Data model

`src/model.rs` defines everything that is serialised. The JSON field names are a public format: renaming one is a breaking change and needs a new `SCHEMA_VERSION`.

- `Status`: `not_applicable < ready < unknown < warning < blocker`. The order lets `max()` give a package's worst status.
- `Migration`: `page_size_16k`, `agp9`, `swift_pm`, `uiscene`, `material_ui`.
- `Finding`: a rule id, a migration, a status, a title, a detail and `Evidence` (file, line, snippet).
- `DependencyKind`: `direct_main`, `direct_dev`, `direct_overridden`, `transitive`, `dev_only`, `with_flutter`, and `root` for the app.
- `PackageReport`: one package with its findings, a per-migration `summary`, and optional `latest` (analysis of a newer version), `error` and `via`.
- `ProjectInfo`: the app's facts, including `agp_version`, `gradle_version`, `kgp_version` and `pinned_dependencies`.
- `PlanStep`: `order`, `kind` (`flutter`, `upgrade`, `migration`), `migration`, `title`, `packages`, `commands`, `detail`, `blocking`, and `upgrades` (a list of `PackageUpgrade`).
- `ScanReport`: `schema_version` (2), the tool and rules versions, the project facts, the app's own report, all package reports, totals, the plan and notes. This is the `--format json` output.

## Adding or changing a rule

1. Write the rule in the right `src/rules/*.rs` file. Give it a stable id with the migration prefix (`16K-`, `AGP9-`, `SPM-`, `UISCENE-`, `MUI-`, or `APP-` for the app's own files). Never reuse or rename an id: users and agents search for them.
2. Add a unit test next to it with a realistic snippet (copy the shape of a real plugin, not a toy).
3. Document it in `src/rules/catalog.rs`, with the URL of the official guide it follows. A test fails if an emitted id is missing from the catalog.
4. Regenerate the reference: `cargo run -- explain --markdown > docs/rules.md`. A test fails if the file is stale.
5. Bump `RULES_VERSION` in `src/lib.rs`, so cached analyses of pub.dev packages are recomputed.
6. Run `python3 -I scripts/real_world_check.py target/release/ready --top 300` and look at the new findings on real plugins before you open a pull request.
7. Add a case to the testbed app on the `test-app` branch (`testbed/`), so CI proves the rule fires on a real package. The step-by-step version is in [CONTRIBUTING.md](../CONTRIBUTING.md#add-or-change-a-rule).

Migration details change quickly: link the source, quote versions exactly, and use a warning rather than a blocker when the official guide does not say the build breaks.

## Security model

FlutterReady reads untrusted input: archives from pub.dev and packages in the pub cache. The design rules are:

- No `unsafe` code (`#![forbid(unsafe_code)]`).
- Every size is capped: YAML 4 MB, a file 64 MB, an archive 128 MB compressed and 512 MB decompressed, 20,000 files per package, pub.dev JSON 32 MB, MCP messages 4 MB.
- Archives are read in memory; entries with absolute paths, `..`, links or devices are skipped. The SHA-256 published by pub.dev is checked.
- YAML aliases are refused before parsing (they allow exponential memory use with the YAML library).
- Directory walks never follow symbolic links.
- Package names and versions are validated before they are used in a URL, a cache path or an output file name.
- Text from packages is stripped of control characters before it reaches a terminal (`render::sanitize`), escaped in Markdown, and escaped in HTML (`index::html_escape`); the HTML ships no external script.
- `verify-build` runs a fixed command line without a shell.
- Network access only with `--online`, `--index <https URL>`, `check` and `index build`, over HTTPS only.
- `ready report` and `ready_report` never send anything: they print an issue and a link for the user to open. The report holds only versions, the OS and architecture, the rule, the package and the given text, after a redaction pass (absolute paths, emails, URLs with credentials or a query, tokens).
