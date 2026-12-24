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
| `include_dev` | boolean | `false` | Also scan `direct dev` dependencies. |

`structuredContent`:

```json
{
  "project": {"name": "shop_app", "agp_version": "8.3.2", "ios_deployment_target": "12.0", "...": "..."},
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
  "plan": [{"order": 1, "migration": "page_size_16k", "title": "...", "packages": [], "commands": [], "detail": "...", "blocking": true}],
  "notes": ["..."]
}
```

Only packages with native code, with a non-ready status, or with an error are listed. `summary` leaves out migrations that do not concern the package. Statuses are `ready`, `warning`, `blocker` and `unknown`. Migration ids are `page_size_16k`, `agp9`, `swift_pm` and `material_ui`.

### `ready_plan`

The ordered plan only. Same arguments as `ready_scan`, but `online` defaults to `true` so the plan can say which upgrades fix which blockers. Each step has `order`, `migration`, `title`, `packages`, `commands`, `detail` and `blocking` (true when the step must be done before the migration is switched on).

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
3. Call `ready_plan` and follow it **in order**: 16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui.
4. For each blocking package:
   - If `latest` is ready, upgrade it (`flutter pub upgrade --major-versions <name>`) and read its changelog before changing app code.
   - Otherwise call `ready_explain` on the rule and present the options (wait, alternative, fork) to the user. **Ask before** forking, adding `dependency_overrides` or replacing a package.
5. Change the app's own files as the rule's fix says (for example remove `kotlin-android` from `android/app/build.gradle.kts`, or run `dart fix --apply --code=migrate_design_widgets`).
6. Switch a migration on only when its blockers are gone (for example `android.builtInKotlin=true` in `android/gradle.properties`, which needs Flutter 3.47+).
7. Call `ready_verify_build` for `android`, and for `ios` on macOS. If it fails, read `diagnoses` and `tail`, fix the cause, build again.
8. Call `ready_scan` again. Stop when no fixable blocker remains and both builds pass. Report what changed, what still waits on a maintainer, and the build results.

## Rules for agents

- Never disable tests, lints, checks or migration flags to get a green build.
- Never edit files in the pub cache.
- Keep each migration in its own commit.
- A green static scan is not proof. Only `ready_verify_build` is.
