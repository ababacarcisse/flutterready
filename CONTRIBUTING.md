# Contributing to FlutterReady

Thank you for helping Flutter developers get through the 2026-2027 migrations. Contributions in English or French are welcome.

- [Ground rules](#ground-rules)
- [The most useful contributions](#the-most-useful-contributions)
- [Your first contribution](#your-first-contribution)
- [Code map](#code-map)
- [Before you open a pull request](#before-you-open-a-pull-request)
- [Add or change a rule](#add-or-change-a-rule)
- [Add a fixture](#add-a-fixture)
- [Update the docs](#update-the-docs)
- [Test against a real Flutter app](#test-against-a-real-flutter-app)
- [Commits and pull requests](#commits-and-pull-requests)

## Ground rules

1. **FlutterReady stays in Rust.** It reads untrusted packages and must stay fast on big apps. Rust gives both: memory safety without `unsafe` (`#![forbid(unsafe_code)]`) and a scan of hundreds of plugins in well under a second. Do not add code in another language to the tool itself. Python is fine for scripts in `scripts/`.
2. **Every rule has unit tests and a catalog entry.** A rule without a test next to it, or without an entry in `src/rules/catalog.rs`, is not merged. `docs/rules.md` is generated from the catalog by `ready explain --markdown`: never edit it by hand.
3. **Every date and version comes from an official source.** Check it against the Flutter docs (docs.flutter.dev), the Android docs (developer.android.com) or Apple's docs (developer.apple.com) before you write it down. Quote it exactly, and cite the page in the header comment of the module (see `src/project/toolchain.rs` or `src/rules/uiscene.rs`), with the day you read it when the page changes often.
4. **A blocker means the build breaks or the app fails to launch,** as the official guide says. Everything else is a warning.

### Add a rule, step by step

1. **Write the detection** in the right file: `src/rules/<migration>.rs` for packages, `src/project/` for the app's own files. Give it a stable id with the migration prefix (see [Add or change a rule](#add-or-change-a-rule)).
2. **Test it** next to the code, with a snippet copied from the shape of a real plugin or app.
3. **Document it** in `src/rules/catalog.rs`: summary, fix, and the URL of the official guide.
4. **Add a plan step** in `src/plan/migrations.rs` when the user has something to do, with a test in `src/plan/tests.rs`.
5. **Regenerate the reference:** `cargo run -- explain --markdown > docs/rules.md`, then `llms-full.txt` (see [Update the docs](#update-the-docs)).
6. **Add a testbed case** on the `test-app` branch: a real pub.dev package (or an app setting) in `testbed/` that triggers the rule, and its id in `testbed/expected-rules.json`. `testbed/README.md` explains how.
7. **Bump `RULES_VERSION`** in `src/lib.rs`.
8. **Add a line to `CHANGELOG.md`** that says what users see: the new rule id, and the old one if it replaces another.

## The most useful contributions

1. **Report a wrong result.** Run `ready report --kind false-positive --rule <ID> --package <name> --package-version <v> --summary "..."`: it prints the issue and a link that fills the form, and sends nothing until you submit it on GitHub. AI agents do the same with the `ready_report` MCP tool, and show the user the report first. Or [open an issue](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) by hand with the package name and version, the rule id, and what a real build does. A false positive or a missed blocker is the most valuable feedback. Reports from `ready report` carry the `agent-report` label.
2. **Test it on your own app.** The 5-minute test in [docs/testing.md](docs/testing.md) ends with the [Test report form](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml). A report that says "it all worked" helps too.
3. **Improve a rule** when an official guide changes. Link the guide in the pull request.
4. **Add a fixture** for a plugin layout FlutterReady does not handle yet.
5. **Improve the docs**, especially examples.

## Your first contribution

You need Rust 1.88 or later (`rustup` installs it). You do not need Flutter for most changes.

1. Clone the repository and run the tests. They must pass before you change anything:

   ```sh
   git clone https://github.com/ababacarcisse/flutterready.git
   cd flutterready
   cargo test
   ```

2. Run the tool on the sample app, offline. The sample index stands in for pub.dev:

   ```sh
   cargo run -- scan --pub-cache tests/fixtures/pub_cache --index tests/fixtures/index.json tests/fixtures/legacy_app
   ```

   You see the same report as in the [user guide](docs/en/guide.md#2-your-first-scan). Add `--format json` to see the report as JSON.

3. Read [docs/architecture.md](docs/architecture.md). It explains the scan, the plan and the renderers in a few minutes.
4. Pick something small: a doc fix, a clearer message in `src/render/`, or a [wrong result](https://github.com/ababacarcisse/flutterready/issues) that you can reproduce with a fixture.
5. Make the change, add or update a test, run the checks in [Before you open a pull request](#before-you-open-a-pull-request), and open the pull request.

## Code map

| Path | Role |
|---|---|
| `src/main.rs` | The `ready` command line: arguments, output look, exit codes. |
| `src/lib.rs` | Crate root: modules, `TOOL_VERSION`, `RULES_VERSION`. |
| `src/model.rs` | Serialisable data model. JSON field names are a public format. |
| `src/scan/mod.rs` | `ready scan`: lockfile and packages to `ScanReport`, in two parallel phases. |
| `src/scan/graph.rs` | Dependency graph walks: what ships, `with_flutter`, `via`. |
| `src/project/mod.rs` | Facts about the app itself (AGP, Gradle, deployment targets, SwiftPM, own findings). |
| `src/project/toolchain.rs` | The app's AGP, Gradle and Kotlin Gradle Plugin versions against Flutter 3.50's minimums. |
| `src/project/uiscene.rs` | The app's own UIScene migration (`Info.plist`, `AppDelegate`). |
| `src/project/sdk.rs` | Finds the Flutter SDK and reads its version from files. |
| `src/lockfile.rs` | `pubspec.lock` reader, with name and version validation. |
| `src/locate.rs` | Finds each package's root on disk. |
| `src/pubspec.rs` | The parts of a package's `pubspec.yaml` that matter for native code. |
| `src/files.rs` | `PackageFiles`: size-capped view of a package, from a folder or an archive. |
| `src/gradle.rs` | Lightweight Gradle script reader. |
| `src/elf.rs` | Bounds-checked ELF reader for the 16 KB check. |
| `src/yaml.rs` | Safe YAML loading (size cap, no aliases). |
| `src/rules/` | Detection rules (`pagesize`, `agp9`, `swiftpm`, `uiscene`, `material`) and `catalog.rs`, the documentation of every rule id. |
| `src/plan/` | The ordered plan: `flutter.rs`, `upgrade.rs`, `migrations.rs`, the order in `mod.rs`, tests in `tests.rs`. |
| `src/render/` | Text and Markdown output: `facts.rs`, `layout.rs`, `style.rs`, `markdown.rs`, and `text/` with one file per section. |
| `src/mcp/` | MCP server: protocol in `mod.rs`, tools in `tools.rs`. |
| `src/pubdev.rs` | pub.dev client, archive download and analysis cache. |
| `src/index.rs` | Public index: JSON, report pages, HTML table, package lists. |
| `src/badge.rs` | SVG badges and the `ready badge` snippets. |
| `src/report.rs` | `ready report` and `ready_report`: feedback issues, the redaction pass and the pre-filled URL. Its field ids must match `.github/ISSUE_TEMPLATE/agent-bug.yml` and `agent-suggestion.yml` (a test checks it). |
| `src/verify.rs` | `ready verify-build`: runs a real Flutter build. |
| `tests/cli.rs` | End-to-end tests on the fixtures. |
| `tests/fixtures/` | Sample apps, pub caches, an SDK and index files. |

The longer version, with how the scan and the plan work, is in [docs/architecture.md](docs/architecture.md#code-map).

## Before you open a pull request

Run these from the repository root. CI runs the first three on Linux, macOS and Windows.

```sh
cargo fmt                                    # rustfmt.toml: max_width 120 (CI runs cargo fmt --check)
cargo clippy --all-targets -- -D warnings    # no warnings allowed
cargo test                                   # unit and end-to-end tests
```

If you changed a rule or `src/rules/catalog.rs`, regenerate the rules reference. A test fails if it is stale:

```sh
cargo run -- explain --markdown > docs/rules.md
```

If you changed `README.md`, `docs/install.md`, `docs/en/guide.md`, `docs/agents.md` or `docs/rules.md`, regenerate `llms-full.txt` (see [Update the docs](#update-the-docs)).

If you changed a rule, also run the real-world check and mention the result in the pull request:

```sh
cargo build --release
python3 -I scripts/real_world_check.py target/release/ready --top 300
```

## Add or change a rule

1. Write the detection in the right file of `src/rules/` (`pagesize.rs`, `agp9.rs`, `swiftpm.rs`, `uiscene.rs` or `material.rs`; the app's own checks are in `src/project/`: `mod.rs`, `toolchain.rs` and `uiscene.rs`).
2. Give it a **stable id** with the migration prefix: `16K-`, `AGP9-`, `SPM-`, `UISCENE-`, `MUI-`, or `APP-` for the app's own files. Never rename or reuse an id. When a rule is replaced, retire its id and name the old and the new id in `CHANGELOG.md`.
3. Add a **unit test** next to the rule, with a realistic snippet copied from the shape of a real plugin.
4. Add a **catalog entry** in `src/rules/catalog.rs`: summary, fix, and the URL of the **official guide** the rule follows. A test fails if an emitted id has no entry.
5. **Regenerate** `docs/rules.md`: `cargo run -- explain --markdown > docs/rules.md`.
6. **Bump `RULES_VERSION`** in `src/lib.rs`, so cached analyses of pub.dev packages are recomputed.
7. Run the real-world check above and read the new findings on real plugins.
8. Add a case to the testbed app on the `test-app` branch and a line to `CHANGELOG.md` (see [Add a rule, step by step](#add-a-rule-step-by-step)).

Use a warning, not a blocker, unless the official guide says the build breaks. Quote versions exactly as the guide does.

## Add a fixture

Fixtures are small, realistic copies of real layouts. Prefer a fixture over a mock when you test a new layout.

- **A package** goes in the sample pub cache, in the folder pub would use: `tests/fixtures/pub_cache/hosted/pub.dev/<name>-<version>/` for a hosted package, or under `tests/fixtures/pub_cache/git/` for a git package. Keep only the files the rules read: `pubspec.yaml`, and the parts of `lib/`, `android/`, `ios/`, `macos/` or `darwin/` that matter.
- **Add it to the sample app**: list it in `tests/fixtures/legacy_app/pubspec.yaml` (for a direct dependency) and add its entry to `tests/fixtures/legacy_app/pubspec.lock`, with the same name, version and source.
- **A newer version** that should fix something goes in `tests/fixtures/index.json`, with its `summary` per migration.
- **A new kind of app** (another Flutter version, another dependency graph) gets its own folder next to `legacy_app`, like `sama_like` with its `sama_like_cache` and `sama_like_sdk`.
- **Test it** in `tests/cli.rs`: the `scan_json` helper scans `legacy_app` with the sample pub cache and returns the JSON report; `pkg` and `finding` pick a package and a finding.

Adding a package to `legacy_app` changes the counts that other tests and the docs show. Run `cargo test`, then update the excerpts in the docs if the output changed.

## Update the docs

The docs are written for people who have never used FlutterReady, and for AI agents. Use plain words and short sentences. Every command in the docs must be one you ran. Example output comes from the sample app, so anyone can reproduce it; write `~/apps/shop_app` for the app path.

- `README.md` (English, then French), `docs/en/guide.md` and `docs/fr/guide.md`: users.
- `docs/agents.md`, `docs/ai/AGENTS-snippet.md`, `skills/flutter-ready/SKILL.md`, `llms.txt`: AI agents. Keep their workflow and rules consistent.
- `docs/architecture.md` and this file: contributors.
- `docs/testing.md` (English, then French): outside testers. Keep it in step with `.github/ISSUE_TEMPLATE/test-report.yml`.
- `docs/rules.md`: generated, never edited by hand.

`llms-full.txt` is all the main docs in one file, for LLMs: the English part of the README, the install page, the English guide, the agent reference and the rules reference, each after a `# File: <path>` header. Regenerate it from the repository root with:

```sh
{
  printf '# File: README.md\n\n'
  awk '/^## Français$/ {exit} {print}' README.md | sed '/^---$/d'
  for f in docs/install.md docs/en/guide.md docs/agents.md docs/rules.md; do
    printf '\n# File: %s\n\n' "$f"
    cat "$f"
  done
} > llms-full.txt
```

## Test against a real Flutter app

`scripts/real_world_flutter.sh` creates an app with `flutter create`, adds the dependencies of a typical production app (Riverpod, go_router, flutter_tts, share_plus, printing, Sentry, Supabase and others), runs `flutter pub get`, then:

- runs `ready scan` in JSON, text and `--ascii` modes;
- checks the JSON report with `scripts/check_real_report.py` (expected keys, the installed Flutter version, no package errors, no `\\?\` Windows paths, a plan that starts with the Flutter step, pure ASCII output with `--ascii`);
- runs an MCP session against `ready mcp` with `scripts/check_mcp.py` (`initialize`, `tools/list`, then `ready_scan` on the app).

It needs `flutter` on `PATH`, Python 3 and network access to pub.dev:

```sh
cargo build --release --locked
scripts/real_world_flutter.sh                        # binary: target/release/ready, work dir: a new temp dir
scripts/real_world_flutter.sh path/to/ready ~/fr-check   # explicit binary and work dir
```

The reports (`report.json`, `report-ascii.txt`) stay in the work dir. The same flow runs on Linux, macOS and Windows in `.github/workflows/real-world.yml` (on every push to main and pull request, and weekly), with Flutter 3.41.2. If a package stops resolving on that Flutter version, it is dropped with a warning instead of being pinned.

## Commits and pull requests

- **Commits:** one logical change per commit. The subject is a short imperative sentence in English ("Add the SPM-MIN-ABOVE-APP rule", not "Added rules"). The body, when needed, says why.
- **Pull requests:** one topic each, with tests. Start the description with the user-visible change ("Before: ... After: ..."), as the pull request template asks.
- Keep `docs/rules.md` and `llms-full.txt` in sync in the same pull request.
- Do not add network access outside `src/pubdev.rs`, and only over HTTPS. Keep `#![forbid(unsafe_code)]` and every size limit (see the [security model](docs/architecture.md#security-model)).

By contributing, you agree that your contribution is licensed under the Apache License 2.0.
