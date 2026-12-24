# FlutterReady for AI agents

This page is written for two readers: people who set up an AI coding agent, and the agents themselves. It describes the MCP server, every tool, the JSON it returns, and the workflow that leads to a migration that actually builds.

## Why an agent needs FlutterReady

AGP 9, built-in Kotlin, Swift Package Manager by default, the read-only CocoaPods registry and `material_ui` all arrived in 2026. Most models were trained before that, so they guess version matrices and file layouts. FlutterReady replaces guesses with facts read from the real files, each with a file, a line and a link to the official guide.

## Setup

The server is the `ready` binary itself, speaking MCP over stdio:

```sh
cargo install --path .                      # from a clone of this repository
claude mcp add flutterready -- ready mcp    # Claude Code
```

Cursor (`.cursor/mcp.json`), Windsurf, Antigravity and other MCP clients use the same command:

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Then install the skill: copy `skills/flutter-ready/` into `~/.claude/skills/` or `<project>/.claude/skills/`. The skill gives the agent the workflow and the rules below.

## Protocol support

- Revision **2026-07-28** (stateless): `server/discover`, per-request `_meta["io.modelcontextprotocol/protocolVersion"]`, `resultType` on every result, `ttlMs` and `cacheScope` on `tools/list`. Unknown versions get error `-32022` with the supported list.
- Revisions **2024-11-05 to 2025-11-25**: the `initialize` / `notifications/initialized` handshake and `ping`.
- Newline-delimited JSON-RPC on stdin/stdout. Messages over 4 MB are refused. Logs never go to stdout.

## Tools

All tools return a human-readable `content` text and, when useful, `structuredContent` with the same data as JSON. Tool failures come back as results with `isError: true` and an explanation, never as crashes.

### `ready_scan`

Scans an app. Read-only.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `project_path` | string, required | | Absolute path of the app folder (with `pubspec.yaml` and `pubspec.lock`). |
| `online` | boolean | `false` | Ask pub.dev for the latest version of each package that is not ready, and analyse it. |
| `include_dev` | boolean | `false` | Also report packages that do not ship in the app (dev dependencies) and packages pinned by the Flutter SDK (dependency `with_flutter`). |

`structuredContent`:

```json
{
  "schema_version": 2,
  "project": {"name": "shop_app", "flutter_version": "3.41.2", "pinned_dependencies": {"pdf": "3.12.0"}, "agp_version": "8.3.2", "ios_deployment_target": "12.0", "...": "..."},
  "app": {"name": "shop_app", "summary": {"agp9": "blocker"}, "findings": [{"rule": "APP-KGP-APPLIED", "status": "blocker", "title": "...", "evidence": [{"file": "android/app/build.gradle", "line": 3, "snippet": "id \"kotlin-android\""}]}]},
  "packages": [
    {
      "name": "camera_legacy",
      "version": "0.10.5+9",
      "dependency": "direct_main",
      "summary": {"page_size_16k": "ready", "agp9": "blocker", "swift_pm": "blocker"},
      "findings": [{"rule": "AGP9-KGP-APPLIED", "status": "blocker", "title": "...", "evidence": [{"file": "android/build.gradle", "line": 24}]}],
      "latest": {"version": "0.11.2", "summary": {"agp9": "ready"}},
      "error": null,
      "root": "/home/me/.pub-cache/hosted/pub.dev/camera_legacy-0.10.5+9"
    }
  ],
  "totals": {"packages": 11, "plugins": 7, "per_migration": {"agp9": {"blocker": 2, "ready": 5}}},
  "next_step": {"order": 1, "kind": "flutter", "title": "Upgrade Flutter to 3.50.2 or later", "commands": ["flutter upgrade"], "blocking": true},
  "plan": [
    {"order": 1, "kind": "flutter", "title": "Upgrade Flutter to 3.50.2 or later", "commands": ["flutter upgrade"], "detail": "...", "blocking": true},
    {"order": 2, "kind": "upgrade", "title": "Upgrade 2 packages to versions that fix their findings",
     "packages": ["camera_legacy", "url_launcher_android"],
     "commands": ["flutter pub upgrade --major-versions --dry-run camera_legacy", "flutter pub upgrade --major-versions camera_legacy", "flutter pub upgrade url_launcher_android"],
     "upgrades": [
       {"package": "camera_legacy", "from": "0.10.5+9", "to": "0.11.2", "direct": true, "fixes": ["agp9", "swift_pm"]},
       {"package": "url_launcher_android", "from": "6.3.30", "to": "6.3.35", "direct": false, "fixes": ["agp9"], "via": ["url_launcher"]}
     ],
     "detail": "...", "blocking": true},
    {"order": 3, "kind": "migration", "migration": "agp9", "title": "...", "packages": [], "commands": [], "detail": "...", "blocking": true}
  ],
  "notes": ["..."]
}
```

Only packages with native code, with a non-ready status, or with an error are listed. `summary` leaves out migrations that do not concern the package. Statuses are `ready`, `warning`, `blocker` and `unknown`. Migration ids are `page_size_16k`, `agp9`, `swift_pm` and `material_ui`.

Fields an agent can rely on:

- `schema_version` changes only when a field is removed, renamed or changes meaning. New fields can appear at any time, so ignore the ones you do not know.
- `dependency` is `direct_main`, `direct_dev`, `direct_overridden`, `transitive`, `dev_only` (reached only through dev dependencies, does not ship) or `with_flutter` (reached only through Flutter SDK packages such as flutter_test, which pin its version: upgrading Flutter is the only way to change it). `dev_only` and `with_flutter` packages are left out unless `include_dev` is true; a note counts them and names those with findings.
- `via` (transitive packages) lists the app's direct dependencies that pull the package in: upgrade one of them when the package cannot move on its own.
- `project.pinned_dependencies` lists dependencies that pubspec.yaml pins to one exact version. They are the usual reason `flutter pub upgrade` fails to resolve.
- Plan steps have a `kind`: `flutter` (upgrade the SDK), `upgrade` (packages whose newer version fixes something, listed in `upgrades` with `fixes`, `still_open` and `via`) or `migration` (one step of `migration`). Each package appears in one upgrade step only; a package whose newer version still leaves a migration open (`still_open`) also appears in that migration's "no ready version yet" step.

### `ready_plan`

The ordered plan only. Same arguments as `ready_scan`, but `online` defaults to `true` so the plan can say which upgrades fix which blockers. Each step has `order`, `kind`, `migration` (for `kind: migration`), `title`, `packages`, `commands`, `detail`, `blocking` (true when the step must be done before the migration is switched on) and, for `kind: upgrade`, `upgrades`.

### `ready_explain`

| Argument | Type | Meaning |
|---|---|---|
| `rule_id` | string, optional | For example `AGP9-KGP-APPLIED` (case-insensitive). Without it, the tool lists every rule. |

Returns what the rule means, how to fix it, and the official guide. The same content is in [rules.md](rules.md).

### `ready_check_package`

| Argument | Type | Meaning |
|---|---|---|
| `name` | string, required | A pub.dev package name. |
| `version` | string, optional | An exact version. Omit for the latest. |

Downloads the archive from pub.dev (SHA-256 verified, analysed in memory) and returns the full report for that package. Use it before adding a dependency, or to compare versions.

### `ready_verify_build`

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `project_path` | string, required | | The app folder. |
| `platform` | `"android"` or `"ios"` | | `ios` works only on macOS with Xcode. |
| `timeout_minutes` | integer 1-120 | `30` | The build is stopped after this time. |

Runs `flutter build apk --debug` or `flutter build ios --no-codesign --debug` in the project, with no shell and no extra arguments. `structuredContent` has `success`, `exit_code`, `timed_out`, `duration_secs`, `diagnoses` (rule ids matching known error lines) and `tail` (last 300 output lines). This tool writes build outputs in the project's `build/` folder; it changes nothing else.

## Workflow for agents

1. Run `flutter pub get` in the app.
2. Call `ready_scan` with `online: true`.
3. Call `ready_plan` and follow it **in order**: Flutter, the package upgrades, then 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui.
4. For the `upgrade` step, run the `--dry-run` command first. It changes nothing; a failed real run can leave pubspec.yaml rewritten. If pub reports a conflict with a package in `project.pinned_dependencies`, add that package to both commands, or ask the user when the pin has a comment explaining it. Read the changelogs of new major versions, then run `flutter analyze`: fix errors, report deprecations.
5. For a package with no ready version, call `ready_explain` on the rule and present the options (wait, alternative, fork) to the user. **Ask before** forking, adding `dependency_overrides` or replacing a package.
6. Change the app's own files as the rule's fix says (for example remove `kotlin-android` from `android/app/build.gradle.kts`, or run `dart fix --apply --code=migrate_design_widgets`). `dart fix` does not rewrite `export` directives: change those by hand. After the material_ui step, `flutter analyze` can report `ambiguous_import` for GlobalMaterialLocalizations: import flutter_localizations with `show GlobalWidgetsLocalizations`.
7. Switch a migration on only when its blockers are gone (for example `android.builtInKotlin=true` in `android/gradle.properties`, which needs Flutter 3.47+).
8. Call `ready_verify_build` for `android`, and for `ios` on macOS. If it fails, read `diagnoses` and `tail`, fix the cause, build again.
9. Call `ready_scan` again. Stop when no fixable blocker remains and both builds pass. Report what changed, what still waits on a maintainer, and the build results.

## Rules for agents

- Never disable tests, lints, checks or migration flags to get a green build.
- Never edit files in the pub cache.
- Keep each migration in its own commit.
- A green static scan is not proof. Only `ready_verify_build` is.
