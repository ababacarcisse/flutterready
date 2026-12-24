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

## Pull requests

- One topic per pull request, with tests.
- Explain the user-visible change first ("Before: ... After: ...").
- Keep `docs/rules.md` in sync (`cargo run -- explain --markdown > docs/rules.md`).

By contributing, you agree that your contribution is licensed under the Apache License 2.0.
