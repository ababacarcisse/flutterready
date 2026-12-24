# Contributing to FlutterReady

Thank you for helping Flutter developers get through the 2026-2027 migrations. Contributions in English or French are welcome.

## The most useful contributions

1. **Report a wrong result.** Open an issue with the package name and version, the rule id, and what a real build does. A false positive or a missed blocker is the most valuable feedback.
2. **Improve a rule** when an official guide changes. Link the guide in the pull request.
3. **Add a fixture** for a plugin layout FlutterReady does not handle yet.
4. **Improve the docs**, especially examples.

## Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt
```

See [docs/architecture.md](docs/architecture.md) for the module map and the checklist to add a rule. Before opening a pull request that changes a rule, run the real-world check and mention the result:

```sh
cargo build --release
python3 -I scripts/real_world_check.py target/release/ready --top 300
```

## Testing against a real Flutter app

`scripts/real_world_flutter.sh` creates an app with `flutter create`, adds the dependencies of a typical production app (Riverpod, go_router, flutter_tts, share_plus, printing, Sentry, Supabase and others), runs `flutter pub get`, then:

- runs `ready scan` in JSON, text and `--ascii` modes;
- checks the JSON report with `scripts/check_real_report.py` (expected keys, the installed Flutter version, no package errors, no `\\?\` Windows paths, a plan that starts with the Flutter step, pure ASCII output with `--ascii`);
- runs an MCP session against `ready mcp` with `scripts/check_mcp.py` (`initialize`, `tools/list`, then `ready_scan` on the app).

It needs `flutter` on `PATH`, Python 3 and network access to pub.dev:

```sh
cargo build --release --locked
scripts/real_world_flutter.sh                        # binary: target/release/ready, work dir: a new temp dir
scripts/real_world_flutter.sh path/to/ready /tmp/fr  # explicit binary and work dir
```

The reports (`report.json`, `report-ascii.txt`) stay in the work dir. The same flow runs on Linux, macOS and Windows in `.github/workflows/real-world.yml` (on every push to main and pull request, and weekly), with Flutter 3.41.2. If a package stops resolving on that Flutter version, it is dropped with a warning instead of being pinned.

## Pull requests

- One topic per pull request, with tests.
- Explain the user-visible change first ("Before: ... After: ...").
- Keep `docs/rules.md` in sync (`cargo run -- explain --markdown > docs/rules.md`).

By contributing, you agree that your contribution is licensed under the Apache License 2.0.
