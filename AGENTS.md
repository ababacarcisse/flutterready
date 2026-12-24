# Instructions for AI agents working on this repository

FlutterReady is a Rust CLI (`ready`) that checks Flutter apps for four 2026-2027 migrations: 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager and material_ui. Read `docs/architecture.md` first.

If you are migrating a Flutter **app** (not working on this code), use the MCP server and `skills/flutter-ready/SKILL.md` instead; see `docs/agents.md`.

## Commands

```sh
cargo build
cargo test                                   # unit + end-to-end tests, must stay green
cargo clippy --all-targets -- -D warnings    # no warnings allowed
cargo fmt                                    # rustfmt.toml: max_width 120
cargo run -- explain --markdown > docs/rules.md   # after any change to src/rules/catalog.rs
```

## Rules

- Keep `#![forbid(unsafe_code)]`. Keep every size limit in `src/files.rs`, `src/yaml.rs` and `src/mcp.rs`.
- Every new rule needs: a stable id, a realistic unit test, a catalog entry with the official source URL, a regenerated `docs/rules.md`, and a bumped `RULES_VERSION` in `src/lib.rs`.
- Do not claim a build breaks unless the official guide says so; use `warning` otherwise.
- Do not add network access outside `src/pubdev.rs`, and only over HTTPS.
- Text from packages must go through `render::sanitize` before reaching a terminal, and `index::html_escape` before HTML.
- Tests use the fixtures in `tests/fixtures/`; add a fixture package rather than mocking when you test a new layout.
- Commit messages: imperative, one subject line, a short body explaining why.
