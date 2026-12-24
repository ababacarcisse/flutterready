---
name: flutter-ready
description: Migrate a Flutter app to the 2026-2027 stack (16 KB pages, AGP 9 / built-in Kotlin, Swift Package Manager, material_ui / cupertino_ui) with FlutterReady, plugin by plugin, and stop only when a real Android (and iOS on macOS) build passes. Use when the user asks to upgrade Flutter, fix AGP 9 / Kotlin / CocoaPods / SwiftPM / Material deprecation errors, or check whether their plugins are ready.
---

# Flutter migration with FlutterReady

Your knowledge of these migrations is probably older than they are. Trust the
FlutterReady tools and the official guides they link, not memory.

## Tools

Use the `flutterready` MCP server (`ready mcp`). If it is not configured, run the
same commands with the `ready` CLI.

| Step | MCP tool | CLI |
|---|---|---|
| Scan | `ready_scan` | `ready scan <app> --format json` |
| Plan | `ready_plan` | `ready plan <app> --online` |
| Explain a rule | `ready_explain` | `ready explain AGP9-KGP-APPLIED` |
| Check one package | `ready_check_package` | `ready check camera_android@0.6.10` |
| Prove it builds | `ready_verify_build` | `ready verify-build <app> --platform android` |

## Workflow

1. Run `flutter pub get` in the app, then `ready_scan` with `online: true`.
   `next_step` says where to start.
2. Read the plan from `ready_plan` and follow it in order. Each step has a
   `kind`: `flutter` (upgrade the SDK), `upgrade` (packages whose newer version
   fixes something), then `migration` steps: 16 KB pages, AGP 9 / built-in
   Kotlin, Swift Package Manager, material_ui.
3. The `upgrade` step:
   - Run its `--dry-run` command first: it changes nothing, while a failed real
     run can leave `pubspec.yaml` rewritten.
   - If pub names a conflict with a package in `project.pinned_dependencies`,
     add that package to both commands. Ask the user first when a comment in
     `pubspec.yaml` explains the pin.
   - A transitive package (`direct: false`) only moves within its parent's
     constraint: upgrade a package from its `via` list if it does not move.
   - Read the changelogs of new major versions, run `flutter analyze`, fix the
     errors, and report the deprecations.
4. For a package with no ready version, call `ready_explain` on its rule and
   tell the user the options (wait, alternative package, fork). Do not fork,
   add `dependency_overrides`, or switch packages without the user's yes.
5. Change the app's own files as the rule's fix says, for example remove
   `kotlin-android` from `android/app/build.gradle(.kts)`, or run
   `dart fix --apply --code=migrate_design_widgets`. `dart fix` does not rewrite
   `export` directives: change those by hand. If `flutter analyze` then reports
   `ambiguous_import` for GlobalMaterialLocalizations, import
   `flutter_localizations` with `show GlobalWidgetsLocalizations`.
6. Turn a migration on only when its blockers are gone (for example
   `android.builtInKotlin=true` in `android/gradle.properties`, Flutter 3.47+).
7. Run `ready_verify_build` for `android`, and for `ios` on macOS. When it fails,
   read `diagnoses` and the output tail, fix the cause, and run it again.
8. Rescan. You are done when the scan has no blocker you can fix and both builds
   pass. Report what changed, what still waits on a plugin maintainer, and the
   build results.

## Rules

- Never disable tests, lints, checks or a migration flag just to get a green build.
- Never edit files inside the pub cache; changes there are lost and invisible.
- Keep each migration in its own commit so the user can review and revert.
- A static scan can miss native libraries pulled from Maven or CocoaPods; only
  the real build is proof.
- Packages with `dependency: with_flutter` (for example
  leak_tracker_flutter_testing through flutter_test) come pinned with the
  Flutter SDK: there is nothing to upgrade except Flutter itself.
- `SPM-NO-FLUTTERFRAMEWORK` is informational (status ready): apps build without
  it. Do not upgrade or fork a plugin only for it.
