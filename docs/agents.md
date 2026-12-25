# FlutterReady for AI agents

This page is the reference for AI coding agents and for the people who set them up. It covers the MCP server, each tool, the JSON it returns, and the workflow that leads to a migration that really builds.

- [How do I…? (task index)](#how-do-i-task-index)
- [Quick start for agents](#quick-start-for-agents)
- [Why an agent needs FlutterReady](#why-an-agent-needs-flutterready)
- [Install the binary](#install-the-binary)
- [Update the binary](#update-the-binary)
- [Connect your agent](#connect-your-agent)
- [Tell the agent how to work](#tell-the-agent-how-to-work)
- [Workflow for agents](#workflow-for-agents)
- [Rules for agents](#rules-for-agents)
- [Report a problem or a suggestion](#report-a-problem-or-a-suggestion)
- [Tool reference](#tool-reference)
- [JSON fields an agent can rely on](#json-fields-an-agent-can-rely-on)
- [Using the CLI instead of MCP](#using-the-cli-instead-of-mcp)
- [Protocol support](#protocol-support)
- [Troubleshooting](#troubleshooting)

## How do I…? (task index)

One line per task. "Ask first" means: get the user's yes before you do it.

- **Install `ready`** (ask first): [Install the binary](#install-the-binary)
- **Update `ready`** (ask first): [Update the binary](#update-the-binary)
- **Uninstall `ready`** (ask first): [Uninstall](install.md#uninstall)
- **Connect the MCP server:** [Connect your agent](#connect-your-agent)
- **Scan an app:** [`ready_scan`](#ready_scan), or `ready scan --online --format json`
- **Scan one app of a monorepo or a pub workspace:** pass the app folder (with its `pubspec.yaml`) as `project_path`. See [the guide](en/guide.md#scan-an-app-in-a-monorepo-or-a-pub-workspace)
- **Read and follow the plan:** [`ready_plan`](#ready_plan) and [Workflow for agents](#workflow-for-agents)
- **Explain a rule:** [`ready_explain`](#ready_explain)
- **Check one pub.dev package:** [`ready_check_package`](#ready_check_package)
- **Fix a blocker, fork, or add `dependency_overrides`** (ask first): [Workflow for agents](#workflow-for-agents), step 5, and [Fix a blocker](en/guide.md#4-fix-a-blocker)
- **Prove it with a real build:** [`ready_verify_build`](#ready_verify_build)
- **Fail CI while a blocker remains:** `ready scan --fail-on blocker`. See [Put it in CI](en/guide.md#6-put-it-in-ci)
- **Get JSON:** [Using the CLI instead of MCP](#using-the-cli-instead-of-mcp) and [JSON fields an agent can rely on](#json-fields-an-agent-can-rely-on)
- **Work offline or behind a proxy:** [Pub cache and environment](#pub-cache-and-environment) and [Network, offline and proxies](en/guide.md#network-offline-and-proxies)
- **Add the badge to a plugin** (ask first): [Using the CLI instead of MCP](#using-the-cli-instead-of-mcp), `ready badge`
- **Check a plugin for its author:** scan its `example` app. See [Check your own plugin](en/guide.md#check-your-own-plugin-plugin-authors)
- **Migrate UIScene:** [Workflow for agents](#workflow-for-agents), step 6, and [UIScene (iOS), step by step](en/guide.md#uiscene-ios-step-by-step)
- **Meet Flutter 3.50's Android minimums:** [Workflow for agents](#workflow-for-agents), step 6, and [Flutter 3.50 Android minimums, step by step](en/guide.md#flutter-350-android-minimums-step-by-step)
- **Report a wrong result, a crash, a missing rule or an idea** (ask first): [`ready_report`](#ready_report), or `ready report`. See [Report a problem or a suggestion](#report-a-problem-or-a-suggestion)
- **Help test:** [the 5-minute test](testing.md#the-5-minute-test)

## Quick start for agents

If you are an agent and `ready` is installed, this is all you need:

1. Run `flutter pub get` in the app folder.
2. Call `ready_scan` with `project_path` (absolute path of the app) and `online: true`. Read `next_step`: it is the first thing to do.
3. Call `ready_plan` with the same `project_path`. Do the steps in `order`, one at a time.
4. Before you fork a plugin, add `dependency_overrides` or replace a package, ask the user.
5. After each step, call `ready_scan` again. The plan updates itself.
6. Finish with `ready_verify_build` for `android` (and `ios` on macOS). A passing build is the proof, not a clean scan.

No MCP server? Run the same steps with the CLI: `ready scan --online --format json` and `ready plan --online --format json` in the app folder. See [Using the CLI instead of MCP](#using-the-cli-instead-of-mcp).

## Why an agent needs FlutterReady

AGP 9, built-in Kotlin, Flutter 3.50's new Android build tool minimums, Swift Package Manager by default, the read-only CocoaPods registry, the UIScene lifecycle that Xcode 27 requires and `material_ui` all arrived in 2026. Most models were trained before that, so they guess version numbers and file layouts. FlutterReady replaces guesses with facts read from the real files. Each fact has a file, a line, a rule id and a link to the official guide.

## Install the binary

The MCP server is the `ready` binary itself. Install it once:

```sh
# macOS and Linux: installs into ~/.local/bin
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

```powershell
# Windows PowerShell: installs into %LOCALAPPDATA%\Programs\flutterready\bin and adds it to your user PATH
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Then open a new terminal and check it with `ready --version`. Other ways to install (manual download, a pinned version, from source) are on [the install page](install.md).

If you are an agent, do not install it without asking: it changes the user's machine. Give the user the command for their system and wait for their yes.

## Update the binary

New releases add rules and fix wrong results. An agent can check for one without changing anything, but the update itself installs software: **ask the user first**.

**1. Compare the installed version with the latest release.** This only reads. It needs no `jq` and makes no GitHub API call:

```sh
installed=$(ready --version 2>/dev/null | awk '{print $2}')
latest=$(curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/v||p' | tr -d '\r')
echo "installed=${installed:-none} latest=${latest:-unknown}"
```

- `ready --version` prints `ready X.Y.Z`: the second field is the version.
- `latest` comes from the redirect of the latest release page, as the installer reads it. When it is empty, GitHub could not be reached: say so, do not guess.
- Through MCP, the installed version is also `serverInfo.version` in the `initialize` result.
- On Windows, see [Update FlutterReady](install.md#update-flutterready) for the PowerShell version.

**2. If `installed` is older than `latest`, tell the user both versions and wait for their yes.**

**3. Update to that exact version, then check it with the full path.** You do not need a new shell:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION="v$latest" sh
"$HOME/.local/bin/ready" --version
```

```powershell
$env:FLUTTERREADY_VERSION = 'v0.5.0'   # the latest version from step 1
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
Remove-Item Env:FLUTTERREADY_VERSION
& "$env:LOCALAPPDATA\Programs\flutterready\bin\ready.exe" --version
```

**4. Check that the new binary is the one that runs.** `command -v ready` (or `Get-Command ready -All` on Windows) must show the path you just installed. If it shows `~/.cargo/bin/ready`, an old `cargo install` comes first on `PATH`. Tell the user. Remove it (`cargo uninstall flutterready`) only after their yes, or update it instead with `cargo install --git https://github.com/ababacarcisse/flutterready --locked --force`.

**5. Restart the MCP server.** A running server keeps the old binary in memory. Ask the user to restart the AI client, or to restart the `flutterready` server in its MCP settings. Then check `serverInfo.version` again.

Cached analyses of pub.dev packages are stored per rules version, so they are recomputed with the new rules. There is nothing to clear.

## Connect your agent

Every client runs the same command, `ready mcp`, over stdio. Only the file and its format change.

### Claude Code

```sh
claude mcp add flutterready -- ready mcp
```

To share the server with your team, put it in `.mcp.json` at the root of the app's repository instead:

```json
{
  "mcpServers": {
    "flutterready": { "command": "ready", "args": ["mcp"] }
  }
}
```

Claude Code can also use the skill in [`skills/flutter-ready`](../skills/flutter-ready/SKILL.md): copy that folder into `~/.claude/skills/` (for all your projects) or into `.claude/skills/` in the app's repository.

### Cursor

`.cursor/mcp.json` in the project, or `~/.cursor/mcp.json` for every project:

```json
{
  "mcpServers": {
    "flutterready": { "command": "ready", "args": ["mcp"] }
  }
}
```

### VS Code with GitHub Copilot

`.vscode/mcp.json` in the project. VS Code uses `"servers"`, not `"mcpServers"`, and wants the transport type:

```json
{
  "servers": {
    "flutterready": { "type": "stdio", "command": "ready", "args": ["mcp"] }
  }
}
```

### Codex CLI

`~/.codex/config.toml`:

```toml
[mcp_servers.flutterready]
command = "ready"
args = ["mcp"]
```

### Gemini CLI

`~/.gemini/settings.json`:

```json
{
  "mcpServers": {
    "flutterready": { "command": "ready", "args": ["mcp"] }
  }
}
```

### Claude Desktop

`claude_desktop_config.json`:

```json
{
  "mcpServers": {
    "flutterready": { "command": "ready", "args": ["mcp"] }
  }
}
```

Desktop apps do not always see the `PATH` of your terminal. If the server does not start, put the full path of the binary in `"command"`, for example `"/Users/you/.local/bin/ready"`.

### Windsurf

`~/.codeium/windsurf/mcp_config.json`:

```json
{
  "mcpServers": {
    "flutterready": { "command": "ready", "args": ["mcp"] }
  }
}
```

### Any other MCP client

Configure a **stdio** server with the command `ready` and the single argument `mcp`. The server reads newline-delimited JSON-RPC on stdin and writes responses on stdout. You can test it by hand:

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' | ready mcp
```

The second response lists six tools: `ready_check_package`, `ready_explain`, `ready_plan`, `ready_report`, `ready_scan` and `ready_verify_build`.

### Windows

The binary is `ready.exe`. Most clients find it as `ready` once `%LOCALAPPDATA%\Programs\flutterready\bin` is on your `PATH`. A client that was already open when you installed does not see the new `PATH`: restart it, or give the full path. In JSON, double each backslash:

```json
{ "command": "C:\\Users\\you\\AppData\\Local\\Programs\\flutterready\\bin\\ready.exe", "args": ["mcp"] }
```

### Pub cache and environment

The tools read packages from the default pub cache: `$PUB_CACHE` when it is set, otherwise `~/.pub-cache` (macOS, Linux) or `%LOCALAPPDATA%\Pub\Cache` (Windows). If your client starts the server without your shell environment and your pub cache is elsewhere, set `PUB_CACHE` in the server's environment. Proxy and certificate variables (`HTTPS_PROXY`, `FLUTTERREADY_CA_FILE`) work the same way. They are listed in [the guide](en/guide.md#environment-variables).

## Tell the agent how to work

The MCP server gives the tools. The workflow and the rules below tell the agent how to use them. Give them to your agent in one of two ways:

- **Claude Code:** install the [skill](../skills/flutter-ready/SKILL.md).
- **Any agent:** paste [`docs/ai/AGENTS-snippet.md`](ai/AGENTS-snippet.md) into your app's `AGENTS.md`, `CLAUDE.md`, `.cursorrules` or `.github/copilot-instructions.md`.

Then ask: *"Migrate this app with FlutterReady."*

## Workflow for agents

1. Run `flutter pub get` in the app. FlutterReady reads `pubspec.lock`, the pub cache and `.dart_tool/package_config.json`, which this command writes.
2. Call `ready_scan` with `online: true`. Read `next_step`.
3. Call `ready_plan` and follow it **in order**: the Flutter step (`kind: flutter`), the package upgrades (`kind: upgrade`), then the migration steps (`kind: migration`): Flutter 3.50's Android build tools (AGP, Gradle, Kotlin Gradle Plugin) when the app is below them, 16 KB pages, built-in Kotlin, Swift Package Manager, UIScene and material_ui.
4. For the `upgrade` step, run its `--dry-run` command first. It changes nothing, while a failed real run can leave `pubspec.yaml` rewritten. If pub reports a conflict with a package in `project.pinned_dependencies`, add that package to both commands. Ask the user first when a comment in `pubspec.yaml` explains the pin. A transitive package (`direct: false`) only moves inside its parent's constraint: if it does not move, upgrade a package from its `via` list. Read the changelogs of new major versions, run `flutter analyze`, fix the errors and report the deprecations.
5. For a package with no ready version, call `ready_explain` on its rule and present the options to the user: wait for the maintainer, use another package (check it first with `ready_check_package`), or fork it. **Ask before** you fork, add `dependency_overrides` or replace a package.
6. Change the app's own files as the rule's fix says. For example, set the AGP and Gradle versions the AGP 9 step gives (`APP-AGP-BELOW-FLUTTER-MIN`, `APP-GRADLE-BELOW-FLUTTER-MIN`), migrate a customized `AppDelegate` to UIScene (`APP-UISCENE-MANUAL`: `FlutterImplicitEngineDelegate`, `didInitializeImplicitFlutterEngine`, `UIApplicationSceneManifest` in `Info.plist`), or run `dart fix --apply --code=migrate_design_widgets`. For `APP-UISCENE-AUTO`, run `flutter build ios --no-codesign` with Flutter 3.41+ and commit the files it migrates. `dart fix` does not rewrite `export` directives: change those by hand. If `flutter analyze` then reports `ambiguous_import` for `GlobalMaterialLocalizations`, import `flutter_localizations` with `show GlobalWidgetsLocalizations`.
7. Switch a migration on only when its blockers are gone. For example, set `android.builtInKotlin=true` in `android/gradle.properties` (Flutter 3.47 or later) only after the AGP 9 plugin steps, and in the same change remove `kotlin-android` from `android/app/build.gradle(.kts)` (`APP-KGP-APPLIED`): the plan's last AGP 9 step, "Turn on built-in Kotlin and remove kotlin-android from the app", does both. Do not remove it earlier: while built-in Kotlin is off, the app's own Kotlin code still needs the Kotlin Gradle Plugin.
8. Call `ready_verify_build` for `android`, and for `ios` on macOS. If it fails, read `diagnoses` and `tail`, call `ready_explain` on each matched rule, fix the cause and build again.
9. Call `ready_scan` again. Stop when no blocker that you can fix remains and the builds pass. Report what changed, what still waits on a plugin maintainer, and the build results.

## Rules for agents

- **Install or update only with the user's yes.** Installing or updating `ready` downloads and installs software on their machine. Checking the versions is fine: it changes nothing.
- **Dry run first.** Run the `--dry-run` command of the upgrade step before the real one.
- **Ask before** you fork a plugin, add `dependency_overrides`, or replace a package with another one.
- **Never disable** tests, lints, checks or a migration flag to get a green build.
- **Never edit the pub cache.** Changes there are shared by every project, lost at the next `flutter pub get`, and invisible to the team.
- **One migration per commit,** so the user can review and revert each one.
- **The real build is the proof.** A static scan cannot see native libraries that Gradle or CocoaPods download during the build. Only `ready_verify_build` proves the result.
- Packages with `dependency: with_flutter` are pinned by the Flutter SDK. Upgrading Flutter is the only way to change them.
- `SPM-NO-FLUTTERFRAMEWORK` is information with status `ready`. Apps build without it. Do not upgrade or fork a plugin only for it.
- `APP-UISCENE-DISABLED` (`_UIApplicationSceneManifest` or `enable-uiscene-migration: false`) is a temporary opt-out. Do not add it to get a green build: Xcode 27 requires UIScene.
- Static analysis cannot see every lifecycle use. After the UIScene steps, ask the user to test deep links, shortcuts, notifications and background tasks on a device or simulator.
- **Report problems to FlutterReady, never behind the user's back.** When a result is wrong, FlutterReady crashes or a rule is missing, prepare a report with `ready_report`, show it, and let the user open the link. Never open or submit it yourself. One problem per report, and search the existing issues first. See [Report a problem or a suggestion](#report-a-problem-or-a-suggestion).

## Report a problem or a suggestion

FlutterReady gets better when the agents that use it say where it is wrong. `ready_report` (MCP) and `ready report` (CLI) prepare a GitHub issue for the project. They send nothing: they return the title, the labels, the Markdown body and a link that opens GitHub's form already filled in. The user reads it, decides, and creates the issue. It costs nothing and needs no account other than the user's own GitHub account.

**Report when:**

- A status is wrong, and a real build (`ready_verify_build`) or the official guide confirms it: a blocker that builds fine (`false-positive`), or a build error that no rule reported (`missed`).
- FlutterReady crashes, returns an error that makes no sense, or prints invalid JSON (`bug`).
- A popular plugin uses a layout FlutterReady does not handle, for example sources in an unusual folder (`missed` or `suggestion`).
- A rule is out of date: the official guide changed a version, a date or a step (`suggestion`, with the guide's URL in `details`).

**Do not report:**

- A real blocker that the plugin's owner must fix. That is FlutterReady working: tell the user, and offer to open an issue on the plugin instead, with their yes.
- A duplicate. Search first: `search_url` in the result lists the issues about the same rule or package. If one matches, the user adds to it.
- Anything the user did not agree to share. The issue is public.

**Steps:**

1. Call `ready_report` with `kind`, `summary` (one line), the `rule` id and the `package` and `package_version` when there are some, and `details`, `expected` and `actual` when they help. Or run `ready report --kind false-positive --rule <ID> --package <name> --package-version <v> --summary "..." --by agent`.
2. Show the user the title, the body and `removed` (what the redaction pass masked).
3. Wait for their yes. Without it, stop there.
4. The user opens `search_url`, then `url`, checks the form and creates the issue. If `url_complete` is `false`, the link leaves out the long fields: they paste them from `body`.

**What the report holds:** the FlutterReady version, the rules version, the OS and CPU architecture, the kind, the rule id, the package and its version, and the text you give. Never paths, app names, file contents, environment variables or host names. The free text goes through a redaction pass: absolute paths (`/Users/`, `/home/`, `C:\`, `~/`), emails, URLs with credentials or a query string, and token-like strings (`ghp_`, `sk-`, `AKIA`, long hex or base64) become `[removed]`, and `@mentions` are put in backticks so nobody is notified. `removed` says what changed, never the text itself. The pass is a safety net: still write no private data.

## Tool reference

Every tool returns a text block in `content` (Markdown or plain text, for people) and, on success, the same data as JSON in `structuredContent` (for you). A failure comes back as a normal result with `isError: true` and a message that says what to do, never as a crash.

| Tool | Reads | Network | Writes |
|---|---|---|---|
| `ready_scan` | the app and the pub cache | only with `online: true` | nothing in the project |
| `ready_plan` | the app and the pub cache | yes by default (`online: true`) | nothing in the project |
| `ready_explain` | the built-in rule catalog | no | nothing |
| `ready_check_package` | a pub.dev archive | yes | nothing in the project |
| `ready_verify_build` | the app | what `flutter build` does | the app's `build/` folder |
| `ready_report` | only its arguments | no | nothing (it prepares an issue; the user submits it) |

Online analyses of pub.dev packages are cached in FlutterReady's own cache folder (`FLUTTERREADY_CACHE` changes it), never in the project.

### `ready_scan`

Scans an app: one status per package and per migration, with evidence, and the plan.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `project_path` | string, required | | Absolute path of the app folder (with `pubspec.yaml` and `pubspec.lock`). |
| `online` | boolean | `false` | Ask pub.dev for the newest version of each package that is not ready, and analyse it. Fills `latest`. |
| `include_dev` | boolean | `false` | Also report packages that do not ship in the app (`dev_only`) and packages pinned by the Flutter SDK (`with_flutter`). |

`structuredContent` has these keys: `schema_version`, `project`, `app`, `packages`, `totals`, `next_step`, `plan`, `notes`. Here is an excerpt of a real result on the sample app in `tests/fixtures/legacy_app` (paths shortened, long strings cut with `...`):

```json
{
  "schema_version": 2,
  "project": {
    "name": "shop_app",
    "path": "/home/me/apps/shop_app",
    "flutter_constraint": ">=3.35.0",
    "dart_constraint": ">=3.9.0 <4.0.0",
    "agp_version": "8.3.2",
    "gradle_version": "8.4",
    "kgp_version": "1.9.22",
    "ios_deployment_target": "12.0",
    "swift_pm_integrated": false,
    "swift_pm_disabled_in_pubspec": false
  },
  "app": {
    "name": "shop_app",
    "version": "1.4.0+12",
    "dependency": "root",
    "summary": {"agp9": "blocker", "material_ui": "warning", "page_size_16k": "blocker"},
    "findings": [
      {
        "rule": "APP-KGP-APPLIED",
        "status": "blocker",
        "title": "The app module applies kotlin-android",
        "evidence": [{"file": "android/app/build.gradle", "line": 3, "snippet": "id \"kotlin-android\""}]
      },
      {
        "rule": "APP-AGP-BELOW-FLUTTER-MIN",
        "status": "blocker",
        "title": "AGP 8.3.2 is below Flutter 3.50's minimum (9.1.1)",
        "evidence": [{"file": "android/settings.gradle(.kts)"}]
      },
      "..."
    ],
    "latest": null,
    "error": null,
    "root": "/home/me/apps/shop_app"
  },
  "packages": [
    {
      "name": "camera_legacy",
      "version": "0.10.5+9",
      "dependency": "direct_main",
      "summary": {"agp9": "blocker", "page_size_16k": "ready", "swift_pm": "blocker", "uiscene": "unknown"},
      "findings": [
        {
          "rule": "AGP9-KGP-APPLIED",
          "status": "blocker",
          "title": "Applies the Kotlin Gradle Plugin (kotlin-android)",
          "evidence": [
            {"file": "android/build.gradle", "line": 24, "snippet": "apply plugin: 'kotlin-android'"},
            {"file": "android/build.gradle", "line": 37, "snippet": "kotlinOptions {"}
          ]
        },
        {
          "rule": "SPM-MISSING",
          "status": "blocker",
          "title": "ios: no Package.swift (CocoaPods only)",
          "evidence": [{"file": "ios/camera_legacy.podspec"}]
        },
        {
          "rule": "UISCENE-NO-SOURCES",
          "status": "unknown",
          "title": "iOS: native code declared but no readable Swift or Objective-C source"
        }
      ],
      "latest": null,
      "error": null,
      "root": "/home/me/.pub-cache/hosted/pub.dev/camera_legacy-0.10.5+9"
    },
    {
      "name": "url_opener_android",
      "version": "6.3.14",
      "dependency": "transitive",
      "summary": {"agp9": "ready", "page_size_16k": "ready"},
      "findings": [],
      "latest": null,
      "error": null,
      "root": "/home/me/.pub-cache/hosted/pub.dev/url_opener_android-6.3.14",
      "via": ["url_opener"]
    },
    {
      "name": "vanished_pkg",
      "version": "0.1.0",
      "dependency": "transitive",
      "summary": {},
      "findings": [],
      "latest": null,
      "error": "not found locally: run `flutter pub get` first",
      "root": null
    }
  ],
  "totals": {"packages": 11, "plugins": 8, "per_migration": {"agp9": {"not_applicable": 4, "ready": 4, "warning": 1, "blocker": 2}}},
  "next_step": {
    "order": 1,
    "kind": "flutter",
    "title": "Check that Flutter is 3.50.2 or later",
    "commands": ["flutter --version"],
    "detail": "The installed Flutter version could not be read (...)",
    "blocking": false
  },
  "plan": ["... every step, see ready_plan ..."],
  "notes": ["1 package was not found locally. Run `flutter pub get` and scan again.", "..."]
}
```

What the tool leaves out, to stay small:

- `packages` lists only packages with native code, a status other than ready, or an error. Pure Dart packages with nothing to report are left out.
- `summary` leaves out migrations that do not concern the package (`not_applicable`).
- `findings` keeps only findings that are not ready (`unknown`, `warning`, `blocker`), each with `rule`, `status`, `title` and at most three `evidence` entries.
- `via` appears only on transitive packages.

The CLI JSON (`ready scan --format json`) has every field. See [Using the CLI instead of MCP](#using-the-cli-instead-of-mcp).

### `ready_plan`

The ordered plan only.

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `project_path` | string, required | | Absolute path of the app folder. |
| `online` | boolean | **`true`** | Ask pub.dev for newer versions, so the plan can say which upgrade fixes which blocker. |

`structuredContent` is `{"plan": [...], "notes": [...]}`. Each plan step has:

| Field | Type | Meaning |
|---|---|---|
| `order` | integer | Position in the plan, from 1. Do the steps in this order. |
| `kind` | `flutter`, `upgrade` or `migration` | What the step is about. See below. |
| `migration` | migration id | Only for `kind: migration`: the migration this step belongs to. |
| `title` | string | What to do, in one line. |
| `packages` | list of names | The packages this step is about. Left out when empty. |
| `commands` | list of strings | Shell commands to run, in order. Left out when empty. |
| `detail` | string | Why, and what to watch for. Left out when empty. |
| `blocking` | boolean | `true` when the step must be done before the migration is switched on. |
| `upgrades` | list | Only for `kind: upgrade`: one entry per package. See below. |

The three step kinds:

- **`flutter`**: upgrade or check the Flutter SDK. When the installed Flutter is older than 3.50.2, the title is "Upgrade Flutter to 3.50.2 or later" and the command is `flutter upgrade`. When the version cannot be read, the title is "Check that Flutter is 3.50.2 or later" and the command is `flutter --version`. When Flutter is recent enough, there is no such step.
- **`upgrade`**: one step for every package whose newer version fixes at least one migration. Its `upgrades` list says what each upgrade fixes.
- **`migration`**: one step of one migration (`page_size_16k`, `agp9`, `swift_pm`, `uiscene`, then `material_ui`). When the app is below Flutter 3.50's Android minimums, the first `migration` step, right after the upgrade step and before every `page_size_16k` step, is an `agp9` step titled "Move the app to AGP 9.3.1, Gradle 9.5.0, ... (required by Flutter 3.50)". The title names only the tools to change. Its `detail` gives the reason for each, the Kotlin DSL lines to set in `android/settings.gradle.kts` and `android/gradle/wrapper/gradle-wrapper.properties` (a Groovy `settings.gradle` takes the same line without parentheses), and says to keep `android.builtInKotlin=false` while plugins migrate. It is `blocking`. When only the Kotlin Gradle Plugin is too old, the title ends with "(recommended by Flutter 3.50)" and `blocking` is `false`; once `android.builtInKotlin=true`, the Kotlin Gradle Plugin version is not checked.

The upgrade step from a real run (with the sample index standing in for pub.dev):

```json
{
  "order": 2,
  "kind": "upgrade",
  "title": "Upgrade 1 package to versions that fix their findings",
  "packages": ["camera_legacy"],
  "commands": [
    "flutter pub upgrade --major-versions --dry-run camera_legacy",
    "flutter pub upgrade --major-versions camera_legacy"
  ],
  "detail": "A new major version can change APIs: read the changelogs and run your tests. Run the dry run first: it changes nothing and names any constraint that blocks the upgrade.",
  "blocking": true,
  "upgrades": [
    {"package": "camera_legacy", "from": "0.10.5+9", "to": "0.11.2", "direct": true, "fixes": ["agp9", "swift_pm"]}
  ]
}
```

Each `upgrades` entry has:

| Field | Meaning |
|---|---|
| `package` | Package name. |
| `from` | Version in `pubspec.lock` today. |
| `to` | Newer version that FlutterReady analysed. |
| `direct` | `true` when the package is listed in the app's `pubspec.yaml`. Direct packages get `flutter pub upgrade --major-versions`; transitive ones get a plain `flutter pub upgrade <name>`. |
| `fixes` | Migrations that the newer version makes ready. |
| `still_open` | Migrations still not ready in the newer version. Left out when empty. Such a package also appears in that migration's "has no ready version yet" step. |
| `via` | For a transitive package: the app's direct dependencies that pull it in. Left out when empty. |

A package appears in one upgrade step only.

### `ready_explain`

| Argument | Type | Meaning |
|---|---|---|
| `rule_id` | string, optional | A rule id such as `AGP9-KGP-APPLIED`. Case does not matter. Without it, the tool lists every rule. |

With `rule_id`, `structuredContent` is the rule: `id`, `migration`, `status`, `summary`, `fix` and `docs` (the URL of the official guide). Without it, `structuredContent` is `{"rules": [...]}`, each with `id`, `migration`, `status` and `summary`. An unknown id returns `isError: true`. The same content is in [rules.md](rules.md).

### `ready_check_package`

| Argument | Type | Meaning |
|---|---|---|
| `name` | string, required | A pub.dev package name, for example `camera_android`. |
| `version` | string, optional | An exact version. Omit it for the latest. |

Downloads the archive from pub.dev, checks its SHA-256 and analyses it in memory. `structuredContent` is a full package report: `name`, `version`, `source`, `dependency`, `is_plugin`, `native_platforms`, `summary`, `findings` (ready ones included, with `migration` and `detail`), and `latest` and `error` when they apply. Use it before you add a dependency, or to compare two versions of a package.

### `ready_verify_build`

| Argument | Type | Default | Meaning |
|---|---|---|---|
| `project_path` | string, required | | Absolute path of the app folder. |
| `platform` | `"android"` or `"ios"`, required | | `ios` works only on macOS with Xcode. |
| `timeout_minutes` | integer, 1 to 120 | `30` | The build is stopped after this time. |

Runs `flutter build apk --debug` (android) or `flutter build ios --no-codesign --debug` (ios) in the app, with no shell and no extra arguments. It uses the `flutter` on the `PATH`, or the one in `FLUTTER_BIN`. It can take several minutes.

`structuredContent` has `platform`, `command`, `success`, `exit_code`, `timed_out`, `duration_secs`, `diagnoses` (a list of `{rule, line}`: known error lines and the rule that explains them) and `tail` (the last 300 lines of output). When the build fails, the result has `isError: true` and still carries `structuredContent`: read `diagnoses` first, then `tail`.

### `ready_report`

| Argument | Type | Meaning |
|---|---|---|
| `kind` | `"bug"`, `"false-positive"`, `"missed"` or `"suggestion"`, required | What the report is about. |
| `summary` | string, required, one line, at most 120 characters | What is wrong, or the idea. It is also the issue title. |
| `rule` | string, optional (required for `false-positive`) | A rule id from the catalog, for example `UISCENE-APP-DELEGATE-ONLY`. |
| `package` | string, optional | A pub.dev package name, without a version. |
| `package_version` | string, optional | Its version, for example `0.5.1`. Needs `package`. |
| `details` | string, optional, at most 2000 characters | What shows it: the plugin file and line, the build error, the guide's URL. |
| `expected` | string, optional, at most 500 characters | What the result should be. |
| `actual` | string, optional, at most 500 characters | What FlutterReady reported. |

`structuredContent` has `title`, `labels` (`agent-report` and `bug`, or `agent-report` and `enhancement` for a suggestion), `body` (Markdown), `url` (GitHub's new-issue form, filled in: [agent-bug.yml](../.github/ISSUE_TEMPLATE/agent-bug.yml), or [agent-suggestion.yml](../.github/ISSUE_TEMPLATE/agent-suggestion.yml) for a suggestion), `url_complete`, `search_url`, `removed` and `next_step`. Nothing is sent: show the report and follow `next_step`. An unknown rule, a bad package name or version, or a summary on two lines returns `isError: true` with what to fix.

## JSON fields an agent can rely on

These fields are the same in MCP results and in the CLI JSON.

**`schema_version`** is `2`. It changes only when a field is removed, renamed or changes meaning. New fields can appear at any time: ignore the ones you do not know.

**Statuses**, from best to worst: `not_applicable`, `ready`, `unknown`, `warning`, `blocker`.

**Migration ids:** `page_size_16k`, `agp9`, `swift_pm`, `uiscene`, `material_ui`. `uiscene` concerns iOS only: the app's `Info.plist` and `AppDelegate`, and plugins with iOS code.

**`dependency`** says how the package reaches the app, from `pubspec.lock`:

| Value | Meaning |
|---|---|
| `root` | The app itself (only in `app`). |
| `direct_main` | Listed under `dependencies` in the app's `pubspec.yaml`. |
| `direct_dev` | Listed under `dev_dependencies`. It does not ship, so it is left out unless `include_dev` is true. |
| `direct_overridden` | Listed under `dependency_overrides`, for example a fork. |
| `transitive` | Pulled in by another package. `via` names the app's direct dependencies that bring it. |
| `dev_only` | Reached only through dev dependencies: it does not ship in the app. Left out unless `include_dev` is true. |
| `with_flutter` | Reached only through Flutter SDK packages, for example `leak_tracker_flutter_testing` through `flutter_test`. The SDK pins its version, so upgrading Flutter is the only way to change it. Left out unless `include_dev` is true. |

A note counts the `dev_only` and `with_flutter` packages that were left out, and names those with findings.

**`via`** lists, for a transitive package, the app's direct dependencies that pull it in. When a transitive package cannot reach the fixed version on its own, upgrade one of them.

**`project`** carries the app's facts: `agp_version`, `gradle_version` and `kgp_version` (the Kotlin Gradle Plugin the app declares, if any) are compared with Flutter 3.50's minimums (AGP 9.1.1, Gradle 9.3.1, KGP 2.4.10). Each is left out when it cannot be read.

**`project.pinned_dependencies`** maps each dependency that `pubspec.yaml` pins to one exact version (for example `"pdf": "3.12.0"`) to that version. Pins are the usual reason `flutter pub upgrade` fails to resolve. Left out when there are none.

**`latest`** is the analysis of a newer version: `{"version": "0.11.2", "summary": {...}}`. It is filled only with `online: true` (or `--index` in the CLI), and only for packages from pub.dev that have a warning or a blocker.

**`next_step`** (MCP `ready_scan` only) is the first plan step, so you know where to start without reading the whole plan. It is `null` when the plan is empty.

**`error`** on a package means FlutterReady could not analyse it, for example `not found locally: run flutter pub get first`.

## Using the CLI instead of MCP

When your agent has a shell but no MCP client, use the CLI. Run it in the app folder, or pass the app folder as an argument:

```sh
ready scan --online --format json     # the full report
ready plan --online --format json     # only the list of plan steps
ready explain AGP9-KGP-APPLIED        # one rule, as text
ready check camera_android --format json
ready verify-build --platform android --format json
ready badge my_plugin --format markdown   # README badge line, for a plugin the user maintains
ready report --kind missed --package some_plugin --package-version 1.2.3 --summary "..." --by agent   # an issue to show the user
```

`ready badge` has no MCP tool: it is a one-off for plugin maintainers. When the user asks to add the FlutterReady badge to their plugin, run `ready badge <pub.dev name> --format markdown`, show them the line, and add it to the top of README.md only after their yes. It works offline and refuses names that break pub.dev's rules.

Differences from MCP:

- `ready scan --format json` prints the whole report: `schema_version`, `tool`, `tool_version`, `rules_version`, `project`, `app`, `packages`, `totals`, `plan` and `notes`. Every package that ships is listed, with `source`, `is_plugin`, `native_platforms` and every finding, ready ones included. There is no `next_step`: use `plan[0]`.
- `ready plan --format json` prints only the array of steps, with the same fields as `ready_plan`.
- `--online` is off by default for both commands. Add it to fill `latest` and the upgrade step.
- `--pub-cache <dir>` and `--index <file or https URL>` are available. The MCP tools do not take them.
- Empty fields are left out (for example `via`, `latest`, `error`, `evidence`), while MCP results show `latest`, `error` and `root` as `null`.
- Exit codes: `0` success, `1` when the `--fail-on` level is reached (or the build fails, for `verify-build`), `2` for an error such as a missing `pubspec.lock`. The error message goes to stderr.

A real excerpt of the CLI JSON on the sample app, with the sample index standing in for `--online` (paths shortened):

```sh
ready scan --pub-cache tests/fixtures/pub_cache --index tests/fixtures/index.json tests/fixtures/legacy_app --format json
```

```json
{
  "schema_version": 2,
  "tool": "flutterready",
  "tool_version": "0.5.0",
  "rules_version": "2026.12.6",
  "project": {"name": "shop_app", "path": "/home/me/apps/shop_app", "agp_version": "8.3.2", "...": "..."},
  "app": {"...": "..."},
  "packages": [
    {
      "name": "camera_legacy",
      "version": "0.10.5+9",
      "source": "hosted",
      "dependency": "direct_main",
      "is_plugin": true,
      "native_platforms": ["android", "ios"],
      "root": "/home/me/.pub-cache/hosted/pub.dev/camera_legacy-0.10.5+9",
      "summary": {"page_size_16k": "ready", "agp9": "blocker", "swift_pm": "blocker", "uiscene": "unknown", "material_ui": "not_applicable"},
      "findings": [
        {
          "rule": "16K-READY",
          "migration": "page_size_16k",
          "status": "ready",
          "title": "Ready for 16 KB pages",
          "detail": "No bundled native libraries. Libraries pulled from Maven dependencies are not inspected (only a real build shows them)."
        },
        {
          "rule": "AGP9-KGP-APPLIED",
          "migration": "agp9",
          "status": "blocker",
          "title": "Applies the Kotlin Gradle Plugin (kotlin-android)",
          "detail": "Builds on AGP 9 only with android.builtInKotlin=false (Flutter 3.44+). The app cannot turn on built-in Kotlin (Flutter 3.47+) until this plugin removes kotlin-android and moves kotlinOptions to kotlin { compilerOptions { ... } }. Flutter plans to drop KGP support.",
          "evidence": [
            {"file": "android/build.gradle", "line": 24, "snippet": "apply plugin: 'kotlin-android'"},
            {"file": "android/build.gradle", "line": 37, "snippet": "kotlinOptions {"}
          ]
        },
        {
          "rule": "SPM-MISSING",
          "migration": "swift_pm",
          "status": "blocker",
          "title": "ios: no Package.swift (CocoaPods only)",
          "detail": "Only CocoaPods is supported, so this plugin keeps the app on the CocoaPods path (read-only trunk since 2 December 2026).",
          "evidence": [{"file": "ios/camera_legacy.podspec"}]
        },
        {
          "rule": "UISCENE-NO-SOURCES",
          "migration": "uiscene",
          "status": "unknown",
          "title": "iOS: native code declared but no readable Swift or Objective-C source",
          "detail": "The plugin may ship a binary framework. Check its README or test the app with UIScene enabled."
        }
      ],
      "latest": {
        "version": "0.11.2",
        "summary": {"page_size_16k": "ready", "agp9": "ready", "swift_pm": "ready", "material_ui": "not_applicable"}
      }
    }
  ],
  "totals": {"...": "..."},
  "plan": [
    {"order": 1, "kind": "flutter", "title": "Check that Flutter is 3.50.2 or later", "commands": ["flutter --version"], "detail": "...", "blocking": false},
    {"order": 2, "kind": "upgrade", "title": "Upgrade 1 package to versions that fix their findings", "...": "..."},
    {"order": 3, "kind": "migration", "migration": "agp9", "title": "Move the app to AGP 9.3.1, Gradle 9.5.0, Kotlin Gradle Plugin 2.4.20 (required by Flutter 3.50)", "commands": ["flutter build apk --debug"], "detail": "Flutter 3.50 refuses to build below AGP 9.1.1 and Gradle 9.3.1. AGP 9.3.1 needs Gradle 9.5 or later. ...", "blocking": true},
    {"order": 4, "kind": "migration", "migration": "page_size_16k", "title": "1 package bundling native libraries not aligned to 16 KB has no ready version yet", "packages": ["scanner_sdk"], "detail": "Ask the maintainers for a build with NDK r28+, or replace the plugin. Google Play blocks app updates without 16 KB support from 1 February 2027.", "blocking": true},
    "..."
  ],
  "notes": ["..."]
}
```

## Protocol support

- Revision **2026-07-28** (stateless): `server/discover`, the protocol version in each request's `_meta["io.modelcontextprotocol/protocolVersion"]`, `resultType` on every result, `ttlMs` and `cacheScope` on `tools/list`. An unknown version gets error `-32022` with the supported list.
- Revisions **2024-11-05 to 2025-11-25**: the `initialize` and `notifications/initialized` handshake, and `ping`. An unknown version in `initialize` falls back to 2025-11-25.
- Newline-delimited JSON-RPC on stdin and stdout, batches included. Messages over 4 MB are refused. Logs never go to stdout.
- The `initialize` result carries short `instructions` for the agent: scan, follow the plan, explain rules, finish with a real build, and prepare a `ready_report` (for the user to submit) when a result is wrong.

## Troubleshooting

**The client says the server failed to start.** Run `ready --version` in a terminal. If it is not found, the install folder is not on the `PATH` the client sees: restart the client, or put the full path of the binary in `"command"`.

**`ready_scan` says `no pubspec.lock found: run flutter pub get first`.** Run `flutter pub get` in the app folder, and pass the app folder (the one with `pubspec.yaml`), not the root of a monorepo.

**Packages show `not found locally`.** The pub cache the server reads is not the one `flutter pub get` filled. Set `PUB_CACHE` in the server's environment.

**`ready_plan` is slow or fails behind a proxy.** It goes online by default. Set `HTTPS_PROXY` (and `FLUTTERREADY_CA_FILE` if your proxy re-signs TLS) in the server's environment, or call it with `online: false`.
