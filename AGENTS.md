# Instructions for AI agents working on this repository

FlutterReady is a Rust CLI (`ready`) and MCP server that checks Flutter apps for five 2026-2027 migrations: Android 16 KB pages, AGP 9 / built-in Kotlin (with Flutter 3.50's AGP, Gradle and Kotlin Gradle Plugin minimums), Swift Package Manager, the iOS UIScene lifecycle and material_ui / cupertino_ui. It prints an ordered plan. Read [docs/architecture.md](docs/architecture.md) before your first change.

If you are migrating a Flutter **app** (not working on this code), this is the wrong file: use the MCP server and [docs/agents.md](docs/agents.md), or the skill in [skills/flutter-ready/SKILL.md](skills/flutter-ready/SKILL.md).

## Code map

| Path | Role |
|---|---|
| `src/main.rs` | The `ready` command line (`clap`): arguments, output look, exit codes (0, 1 for `--fail-on`, 2 for errors). |
| `src/lib.rs` | Crate root: modules, `TOOL_VERSION`, `RULES_VERSION`, `#![forbid(unsafe_code)]`. |
| `src/model.rs` | Serialisable data model. JSON field names are a public format: renaming one is a breaking change. |
| `src/scan/mod.rs` | `ready scan`: lockfile and packages to `ScanReport`, in two parallel phases (locate, then analyse). |
| `src/scan/graph.rs` | Pure dependency graph walks: what ships, `with_flutter`, `via`. |
| `src/project/mod.rs` | Facts about the app itself and its own `APP-` findings. |
| `src/project/toolchain.rs` | The app's AGP, Gradle and Kotlin Gradle Plugin versions against Flutter 3.50's minimums. |
| `src/project/uiscene.rs` | The app's own UIScene migration: `Info.plist` and `AppDelegate`. |
| `src/project/sdk.rs` | Finds the Flutter SDK and reads its version from files, without running `flutter`. |
| `src/lockfile.rs` | `pubspec.lock` reader; validates names and versions. |
| `src/locate.rs` | Finds each package's root: `package_config.json`, then the pub cache layout. |
| `src/pubspec.rs` | The parts of `pubspec.yaml` that matter for native code. |
| `src/files.rs` | `PackageFiles` trait: size-capped view of a package (folder or in-memory archive). |
| `src/gradle.rs` | Lightweight Gradle reader, not a parser. |
| `src/elf.rs` | Bounds-checked ELF reader for 16 KB alignment. |
| `src/yaml.rs` | Safe YAML loading: size cap, aliases refused. |
| `src/rules/` | Detection rules (`pagesize.rs`, `agp9.rs`, `swiftpm.rs`, `uiscene.rs`, `material.rs`) and `catalog.rs` (docs of every rule id). |
| `src/plan/` | Ordered plan: `flutter.rs`, `upgrade.rs`, `migrations.rs`, order in `mod.rs`, tests in `tests.rs`. Reads only the report. |
| `src/render/` | Pure renderers: `facts.rs` (what to say), `layout.rs`, `style.rs`, `markdown.rs`, `text/` (one file per section). |
| `src/mcp/` | MCP over stdio: protocol in `mod.rs`, tools and the compact scan view in `tools.rs`. |
| `src/pubdev.rs` | The only network code: pub.dev client, SHA-256 checked downloads, analysis cache. |
| `src/index.rs` | Public index: JSON, report pages, HTML table, package lists. |
| `src/badge.rs` | SVG badges and the `ready badge` snippets; package name and URL checks. |
| `src/verify.rs` | `ready verify-build`: fixed `flutter build` command, timeout, error-to-rule mapping. |
| `tests/cli.rs` | End-to-end tests of the binary. |
| `tests/fixtures/` | Sample apps (`legacy_app`, `sama_like`), pub caches, an SDK and index files. |

## Commands before you finish

```sh
cargo fmt                                         # rustfmt.toml: max_width 120
cargo clippy --all-targets -- -D warnings         # no warnings allowed
cargo test                                        # unit and end-to-end tests, must stay green
cargo run -- explain --markdown > docs/rules.md   # after any change to src/rules/catalog.rs
```

After a change to `README.md`, `docs/install.md`, `docs/en/guide.md`, `docs/agents.md` or `docs/rules.md`, regenerate `llms-full.txt` with the command in [CONTRIBUTING.md](CONTRIBUTING.md#update-the-docs).

To see the tool work on the sample app, offline:

```sh
cargo run -- scan --pub-cache tests/fixtures/pub_cache --index tests/fixtures/index.json tests/fixtures/legacy_app
```

## Adding a rule

1. Stable id with the migration prefix (`16K-`, `AGP9-`, `SPM-`, `UISCENE-`, `MUI-`, `APP-`). Never rename or reuse one.
2. A realistic unit test next to the rule.
3. A catalog entry in `src/rules/catalog.rs` with the official guide's URL.
4. Regenerate `docs/rules.md`.
5. Bump `RULES_VERSION` in `src/lib.rs`.
6. Add a case to the testbed app on the `test-app` branch (`testbed/expected-rules.json`).
7. Add a line to `CHANGELOG.md`.

Details, and how to add a fixture: [CONTRIBUTING.md](CONTRIBUTING.md#add-or-change-a-rule).

## Rules

- Keep `#![forbid(unsafe_code)]`. Keep every size limit (the `MAX_` constants in `src/files.rs`, `src/yaml.rs`, `src/pubdev.rs`, `src/project/sdk.rs`, `src/rules/pagesize.rs`, `src/verify.rs` and `src/mcp/mod.rs`).
- Do not claim a build breaks unless the official guide says so; use `warning` otherwise.
- Do not add network access outside `src/pubdev.rs`, and only over HTTPS.
- Text from packages must go through `render::sanitize` before reaching a terminal, and `index::html_escape` before HTML.
- Renderers only read the report; put new facts in the scan or the plan, and shared wording in `render/facts.rs`.
- Do not rename a JSON field. Add new fields instead; `schema_version` changes only when a field is removed, renamed or changes meaning.
- Tests use the fixtures in `tests/fixtures/`; add a fixture package rather than mocking when you test a new layout.
- Every command in the docs must be one you ran. Example output comes from `tests/fixtures/legacy_app`.
- Commit messages: imperative, one short subject line in English, a short body explaining why. One logical change per commit.
