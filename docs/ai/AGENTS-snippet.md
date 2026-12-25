# FlutterReady snippet for your app's agent instructions

Copy the block below into your Flutter app's instructions file for AI agents: `AGENTS.md`, `CLAUDE.md`, `.cursorrules` or `.github/copilot-instructions.md`. It tells the agent to use FlutterReady for the 2026-2027 migrations, and how.

The agent works best with the MCP server connected (see [docs/agents.md](../agents.md#connect-your-agent)). Without it, the block tells the agent to use the CLI.

````markdown
## Flutter migrations: use FlutterReady

For anything about Android 16 KB pages, AGP 9 or built-in Kotlin (and Flutter
3.50's AGP 9.1.1 / Gradle 9.3.1 minimums), Swift Package Manager or CocoaPods,
the iOS UIScene lifecycle (required by Xcode 27), or material_ui / cupertino_ui,
use FlutterReady instead of memory. These migrations are newer than most
training data.

Setup check: run `ready --version`. If it is missing, ask me before installing it.
- macOS / Linux: `curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh`
- Windows (PowerShell): `irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex`

Update: same command, and only with my yes. Compare `ready --version` with the
latest tag (`curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest`,
`Location` header), and after updating ask me to restart the MCP server.

Tools: the `flutterready` MCP server (`ready_scan`, `ready_plan`, `ready_explain`,
`ready_check_package`, `ready_verify_build`, `ready_report`). Without MCP, run the CLI in the app
folder: `ready scan --online --format json`, `ready plan --online --format json`,
`ready explain <RULE>`, `ready verify-build --platform android`.

Workflow:
1. Run `flutter pub get`, then scan with `online: true`. Start at `next_step`
   (or the first plan step).
2. Follow the plan in order, one step at a time: `flutter`, then `upgrade`, then
   the `migration` steps (Android build tools for Flutter 3.50, 16 KB pages,
   built-in Kotlin, SwiftPM, UIScene, material_ui).
3. For the upgrade step, run the `--dry-run` command first. If pub reports a
   conflict with a package in `project.pinned_dependencies`, add it to both
   commands. A transitive package moves only within its parent's constraint:
   upgrade a package from its `via` list.
4. For a package with no ready version, run `ready_explain` on its rule and give
   me the options: wait, another package, or a fork.
5. Rescan after each step. Finish with `ready_verify_build` for android (and ios
   on macOS). The real build is the proof, not a clean scan.

Rules:
- Ask me before forking a plugin, adding `dependency_overrides`, or replacing a
  package.
- Never disable tests, lints, checks or migration flags to get a green build.
- Never edit files in the pub cache.
- One migration per commit.
- Do not turn UIScene off (`_UIApplicationSceneManifest`) to get a green build:
  Xcode 27 requires it. After the UIScene steps, ask me to test deep links,
  shortcuts and notifications on a device.
- `dependency: with_flutter` packages are pinned by the Flutter SDK: only a
  Flutter upgrade changes them.
- If FlutterReady is wrong (confirmed by a real build or the official guide),
  crashes or misses a rule, prepare an issue with `ready_report` (or
  `ready report ... --by agent`) and show it to me. Never submit it yourself:
  I open the link if I agree. Search existing issues first, one problem per
  report, no private data.
````

Full reference for agents: [docs/agents.md](../agents.md).
