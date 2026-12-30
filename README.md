# <img src="docs/assets/logo.svg" alt="" width="44" align="center"> FlutterReady

**Is your Flutter app ready for 2027? One command tells you, plugin by plugin, and gives you the plan to fix it.**

From **1 February 2027**, Google Play blocks app updates without 16 KB page support. One plugin is enough to block yours.

<p align="center"><img src="docs/assets/ready-scan.gif" alt="ready scan on a sample app: a summary per migration, the plugins table, then the blockers with their file and line" width="820"></p>

[![CI](https://github.com/ababacarcisse/flutterready/actions/workflows/ci.yml/badge.svg)](https://github.com/ababacarcisse/flutterready/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ababacarcisse/flutterready)](https://github.com/ababacarcisse/flutterready/releases)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![MCP](https://img.shields.io/badge/MCP-server-purple.svg)

English · [Français](#français)

FlutterReady reads your `pubspec.lock`, opens every dependency (transitive ones too), and tells you which plugin blocks which of the five Flutter migrations of 2026-2027. You get the exact file and line, a link to the official guide, and an ordered plan with the commands to run. It works offline, takes under a second, and never changes your project.

**[See a real before/after](docs/en/before-after.md)**: a real app with real pub.dev plugins, from 14 blockers to 4, with every diff.

**Help us test:** run it on your own app in 5 minutes and tell us what was wrong or unclear, with the [test guide](docs/testing.md) and the [test report form](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml).

**How do I…?** Every common task (install, update, scan, fix a blocker, CI, JSON, badge, MCP…) in one line with a link: [for developers](docs/en/guide.md#how-do-i) · [for AI agents](docs/agents.md#how-do-i-task-index).

**Why now?** Five changes land at the same time:

- Google Play blocks app updates without 16 KB page support from **1 February 2027**.
- AGP 9 compiles Kotlin itself, and one plugin that still applies `kotlin-android` breaks the whole Android build once built-in Kotlin is on. Flutter 3.50 also refuses to build below AGP 9.1.1 and Gradle 9.3.1.
- Swift Package Manager is the default since Flutter 3.44, and the CocoaPods registry is read-only since 2 December 2026.
- Apps built with Xcode 27 (iOS 27 SDK) must use the UIScene lifecycle, or they fail to launch. Plugins that only listen to app-delegate events stop receiving them.
- Material and Cupertino in the SDK are deprecated since Flutter 3.50.

Your own code is quick to migrate. Checking every plugin by hand is not.

## Install

One command. It downloads a ready-made binary named `ready` and checks its SHA-256 checksum. No Rust needed.

**macOS and Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

**From source** (any system with Rust 1.88 or later)

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

**Manual download:** ready-made binaries for Linux (x86_64 and aarch64, static), macOS (x86_64 and aarch64) and Windows (x86_64), with a `SHA256SUMS` file, are on the [releases page](https://github.com/ababacarcisse/flutterready/releases).

Then check that it works. On Windows, open a new terminal first, so the new `PATH` is used.

```sh
ready --version
```

The script installs `ready` into `~/.local/bin` on macOS and Linux, and into `%LOCALAPPDATA%\Programs\flutterready\bin` on Windows. A pinned version, another folder, proxies, updates and uninstall: see **[the install page](docs/install.md)**.

### Update FlutterReady

Run the same install command again: it replaces `ready` with the latest release. Then check the version.

```sh
ready --version
```

To compare with the latest release, open [the latest release page](https://github.com/ababacarcisse/flutterready/releases/latest), or print its tag:

```sh
curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
```

- **Windows:** run the PowerShell command again, then open a new terminal.
- **Installed with cargo:** `cargo install --git https://github.com/ababacarcisse/flutterready --locked --force`. Check that only one `ready` is on your `PATH`: `command -v ready` (`Get-Command ready -All` on Windows).
- **MCP users:** restart your AI client after the update, so it runs the new binary.

Pinning a version, going back, and the PowerShell commands: [Update FlutterReady](docs/install.md#update-flutterready).

## First scan in 3 steps

**1. Prepare your app.** FlutterReady reads `pubspec.lock` and the packages in your pub cache, so download them first:

```sh
cd ~/apps/shop_app
flutter pub get
```

**2. Scan it.** `--online` also asks pub.dev whether a newer version of each plugin fixes the problem:

```sh
ready scan --online
```

```
 FlutterReady 0.5.0 · rules 2026.12.6

 shop_app 1.4.0+12
 ~/apps/shop_app
 Flutter >=3.35.0 (pubspec) · AGP 8.3.2 · Gradle 8.4 · iOS 12.0 · SwiftPM in Xcode: no

 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ?  UIScene lifecycle        2 unknown
  ▲  material_ui              app + 1 package use SDK Material (deprecated)
  →  Next step: Check that Flutter is 3.50.2 or later

 Plugins with native code
  Package             Version   16KB       AGP9       SwiftPM    UIScene    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ? unknown  ·            → 0.11.2 ready
  scanner_sdk         2.1.0     ✖ blocker  ● ready    ✖ blocker  ? unknown  ·            up to date
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready    ● ready

 Plan  12 steps
   1  [Flutter]      Check that Flutter is 3.50.2 or later
   2  [Packages]     Upgrade 1 package to versions that fix their findings
                     $ flutter pub upgrade --major-versions --dry-run camera_legacy
                     $ flutter pub upgrade --major-versions camera_legacy
                     camera_legacy  0.10.5+9 → 0.11.2  fixes AGP9, SwiftPM
   3  [AGP9]         Move the app to AGP 9.3.1, Gradle 9.5.0, Kotlin Gradle Plugin 2.4.20 (required
                     by Flutter 3.50)
                     $ flutter build apk --debug
   4  [16KB]         1 package bundling native libraries not aligned to 16 KB has no ready version
                     yet
   ...
```

This is a shortened run on the sample app in [`tests/fixtures/legacy_app`](tests/fixtures/legacy_app). The statuses are:

| Symbol | Status | Meaning |
|---|---|---|
| ● | ready | Nothing to do. |
| ▲ | warning | Works today, with a caveat or a deprecation. Plan it. |
| ✖ | blocker | Fix it before you switch the migration on. |
| ? | unknown | FlutterReady could not decide. Check with a real build. |
| · | not concerned | The migration does not apply to this package. |

**3. Follow the plan, top to bottom.** Each step says what to do and gives the commands. After each step, run `ready scan` again. When the plan is done, prove it with a real build:

```sh
ready verify-build --platform android
```

The **[step-by-step guide](docs/en/guide.md)** explains every section of the output and every step of the plan.

## Use it with your AI agent

AI coding agents were trained before these migrations, so they guess. FlutterReady gives them facts. `ready mcp` is an MCP server with six tools: `ready_scan`, `ready_plan`, `ready_explain`, `ready_check_package`, `ready_verify_build` and `ready_report` (prepares a feedback issue for you to submit; it never posts anything).

| Agent | How to connect it |
|---|---|
| Claude Code | run `claude mcp add flutterready -- ready mcp` |
| Cursor | add the JSON below to `.cursor/mcp.json` |
| VS Code (GitHub Copilot) | add it to `.vscode/mcp.json`, with `"servers"` instead of `"mcpServers"` and `"type": "stdio"` |
| Codex CLI | add `[mcp_servers.flutterready]` to `~/.codex/config.toml` |
| Gemini CLI | add the JSON below to `~/.gemini/settings.json` |
| Windsurf | add the JSON below to `~/.codeium/windsurf/mcp_config.json` |
| Claude Desktop | add the JSON below to `claude_desktop_config.json` |

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Then ask: *"Migrate this app with FlutterReady."* With the skill or the snippet below, the agent scans, follows the plan in order, asks you before it forks or replaces a plugin, and stops only when a real build passes.

- Exact snippets for each agent, Windows notes and the full tool reference: **[docs/agents.md](docs/agents.md)**.
- Claude Code skill: copy [`skills/flutter-ready`](skills/flutter-ready/SKILL.md) into `~/.claude/skills/`.
- Any other agent: paste [`docs/ai/AGENTS-snippet.md`](docs/ai/AGENTS-snippet.md) into your app's `AGENTS.md`, `CLAUDE.md`, `.cursorrules` or `.github/copilot-instructions.md`.
- For LLMs: [llms.txt](llms.txt) (overview) and [llms-full.txt](llms-full.txt) (all the docs in one file).

## What it checks

| Migration | Why it matters | What FlutterReady checks |
|---|---|---|
| **Android 16 KB pages** | Google Play blocks app updates without 16 KB support from **1 February 2027**. | Every 64-bit `.so` shipped by a plugin (also inside `.aar` files) is aligned to 16 KB; NDK older than r28; app AGP 8.5.1 or later. |
| **AGP 9 and built-in Kotlin** | One plugin that still applies `kotlin-android` breaks the whole Android build once built-in Kotlin is on. Flutter 3.50 needs AGP 9.1.1 and Gradle 9.3.1 at least. | Kotlin Gradle Plugin applied (always, under a condition, or only when built-in Kotlin is off), `kotlinOptions`, `kotlin-android-extensions`, missing `namespace`, legacy variant API, the app's own module, and the app's AGP, Gradle and Kotlin Gradle Plugin versions against Flutter 3.50's minimums. |
| **Swift Package Manager** | SwiftPM is the default since Flutter 3.44; the CocoaPods registry is read-only since 2 December 2026. | `Package.swift` at the right path, the plugin's minimum iOS version against your app's, CocoaPods pods still pulled. The optional `FlutterFramework` dependency is reported for plugin authors only. |
| **UIScene lifecycle (iOS)** | Apps built with Xcode 27 (iOS 27 SDK) without UIScene fail to launch. | Your `Info.plist` and `AppDelegate` (does Flutter 3.41+ migrate it for you, or must you do it by hand?), and every plugin's iOS code: app-delegate events with no scene delegate, the app delegate's `window`, setup that must run before launch ends. |
| **material_ui / cupertino_ui** | Material and Cupertino in the SDK are deprecated since Flutter 3.50. | Imports and re-exports of `package:flutter/material.dart` and `cupertino.dart`, in your app and in every dependency. |

Every rule, what it means and how to fix it: [docs/rules.md](docs/rules.md), or `ready explain <RULE>`.

## What the ecosystem looks like today

We ran FlutterReady on 359 popular plugins from pub.dev on 24 December 2026 ([data/index-snapshot.json](data/index-snapshot.json)):

- **20** still apply the Kotlin Gradle Plugin unconditionally and will block built-in Kotlin, and 14 more apply it under a condition that needs checking.
- **11** have no `Package.swift` and stay on CocoaPods; **45** more have a `Package.swift` without the `FlutterFramework` dependency of the current template, which is optional for apps (Flutter only warns plugin authors).
- **57** still import Material or Cupertino from the SDK.
- None ships a bundled native library misaligned for 16 KB (libraries pulled from Maven are only visible in a real build).

## Use it in CI

```sh
ready scan --fail-on blocker        # exit code 1 while a blocker remains
```

In GitHub Actions, the same scan can write its report to the job summary:

```yaml
- run: flutter pub get
- run: curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
- run: echo "$HOME/.local/bin" >> "$GITHUB_PATH"
- run: ready scan --fail-on blocker --format markdown >> "$GITHUB_STEP_SUMMARY"
```

The complete workflow file is in [the guide](docs/en/guide.md#6-put-it-in-ci).

## All commands

```sh
ready scan                     # summary, table, details and plan for the app in this folder
ready scan --online            # also find the newer version that fixes each blocker
ready plan --online            # the ordered plan only
ready explain AGP9-KGP-APPLIED # what a rule means, how to fix it, official source
ready check camera_android     # check a pub.dev package before you add it
ready verify-build --platform android   # prove it with a real build
ready badge your_plugin        # README badge for a plugin you maintain
ready report --kind false-positive --rule AGP9-KGP-APPLIED --package some_plugin --package-version 1.2.3 --summary "..."
                               # prepare a GitHub issue about a wrong result or an idea; you submit it
ready mcp                      # MCP server for AI agents
```

`ready <command> --help` lists every option. The [guide](docs/en/guide.md#8-reference) has the full reference.

## Docs

- **[User guide](docs/en/guide.md)** ([français](docs/fr/guide.md)): install, first scan, reading the plan, fixing a blocker, CI, FAQ.
- [Install](docs/install.md): every way to install, update and uninstall.
- [For AI agents](docs/agents.md): MCP setup per client, tools, JSON fields, workflow.
- [Rules reference](docs/rules.md): every rule id with its official source.
- [Architecture](docs/architecture.md) and [Contributing](CONTRIBUTING.md): for people who work on FlutterReady.

## Built to be trusted

- **Fast:** 359 real plugins (1.5 GB of sources) scanned in 0.07 s.
- **Consistent:** the local scan and the pub.dev archive analysis give the same result on all 359 plugins ([scripts/real_world_check.py](scripts/real_world_check.py)).
- **Tested:** unit and end-to-end tests on realistic fixtures, plus a CI job that scans a real Flutter app on Linux, macOS and Windows.
- **Safe on untrusted packages:** no `unsafe` code, archives read in memory with size caps, SHA-256 checked, no symlink following, YAML alias bombs refused, terminal and HTML output escaped. See [the security model](docs/architecture.md#security-model).
- **Sourced:** every rule links the official Flutter or Android guide it follows.
- **Private:** `ready scan` works offline and sends nothing anywhere.

## Public index and badges

Every night, [a GitHub Actions workflow](.github/workflows/index.yml) analyses about 1,000 of the most popular plugins on pub.dev (by downloads, likes and pub points) and publishes the results at [ababacarcisse.github.io/flutterready](https://ababacarcisse.github.io/flutterready/): a searchable table, one report page and one badge per plugin, and `index.json` for tools (`ready scan --index <url>/index.json`).

### Add the badge to your plugin

```sh
ready badge your_plugin
```

It prints the Markdown to paste at the top of your README (it works on GitHub and on pub.dev), plus an HTML version. For `url_launcher`:

```md
[![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)
```

The badge links to your plugin's report page, which lists what to fix, rule by rule.

| Badge | Meaning |
|---|---|
| `flutter ready` · **ready** (green) | No blocker and no warning for AGP 9 / built-in Kotlin, Swift Package Manager, UIScene, material_ui and 16 KB pages. |
| `flutter ready` · **N warnings** (orange) | Works today, with a deprecation or caveat on N migrations. |
| `flutter ready` · **N blockers** (red) | N migrations are blocked: apps that use the plugin cannot finish them. |
| `flutter ready` · **N unknown** (purple) | The analysis could not decide for N migrations. |

The badge follows your latest version on pub.dev and updates the night after you publish. Hover it to see which migrations are behind the number.

**Plugin not in the index?** Add its name to [`data/extra-packages.txt`](data/extra-packages.txt) in a pull request: the next nightly run builds its badge. You can also build your own index (`ready index build --packages your_plugin --out site`) and serve it anywhere; then pass `--index-url` to `ready badge` and `--site-url` to `index build`.

## Open source, and what comes next

FlutterReady's CLI, rules, MCP server, skill and index data are free and open source, under the [Apache License 2.0](LICENSE) (index data under CC BY 4.0).

On the roadmap:

- **Real build farm:** every popular plugin built on Flutter stable and beta, AGP 8 and 9, SwiftPM on and off, with results merged into the index.
- **Community fixes:** verified patches for abandoned plugins, offered upstream.

Want your plugin verified continuously? Open an issue and tell us about it.

## Contributing

Wrong result? That is the most useful report you can send. `ready report` prepares it: it prints the issue and a link that fills GitHub's form, and sends nothing until you submit it there. Your AI agent can do the same with the `ready_report` tool, and shows you the report first. Or [open an issue](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) by hand with the package, the version and what a real build does. See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

**Help us test:** run FlutterReady on your own app in 5 minutes and tell us how it went, with the [test guide](docs/testing.md) and the [test report form](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml).

---

## Français

**Ton app Flutter est-elle prête pour 2027 ? Une commande te le dit, plugin par plugin, avec le plan pour corriger.**

À partir du **1er février 2027**, Google Play bloque les mises à jour d'apps sans support des pages de 16 Ko. Un seul plugin suffit à bloquer la tienne.

FlutterReady lit ton `pubspec.lock`, ouvre chaque dépendance (les transitives aussi) et te dit quel plugin bloque laquelle des cinq migrations Flutter de 2026-2027. Tu obtiens le fichier et la ligne exacts, le lien vers le guide officiel et un plan ordonné avec les commandes à lancer. Ça marche hors ligne, ça prend moins d'une seconde, et ça ne touche jamais à ton projet.

**[Voir un vrai avant/après](docs/fr/before-after.md)** : une vraie app avec de vrais plugins pub.dev, de 14 blocages à 4, avec chaque diff.

**Aide-nous à tester :** lance-le sur ta propre app en 5 minutes et dis-nous ce qui était faux ou pas clair, avec le [guide de test](docs/testing.md#tester-flutterready-français) et le [formulaire Test report](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml).

**Comment faire… ?** Chaque tâche courante (installer, mettre à jour, scanner, corriger un blocage, CI, JSON, badge, MCP…) en une ligne avec un lien : [pour les développeurs](docs/fr/guide.md#comment-faire-) · [pour les agents IA](docs/agents.md#how-do-i-task-index) (en anglais).

**Pourquoi maintenant ?** Cinq changements arrivent en même temps :

- Google Play bloque les mises à jour sans support des pages de 16 Ko à partir du **1er février 2027**.
- AGP 9 compile Kotlin lui-même, et un seul plugin qui applique encore `kotlin-android` casse tout le build Android dès que le Kotlin intégré est activé. En plus, Flutter 3.50 refuse de compiler en dessous d'AGP 9.1.1 et de Gradle 9.3.1.
- Swift Package Manager est le mode par défaut depuis Flutter 3.44, et le registre CocoaPods est en lecture seule depuis le 2 décembre 2026.
- Une app compilée avec Xcode 27 (SDK iOS 27) doit utiliser le cycle de vie UIScene, sinon elle ne démarre pas. Les plugins qui n'écoutent que les événements de l'app delegate ne les reçoivent plus.
- Material et Cupertino du SDK sont dépréciés depuis Flutter 3.50.

Ton propre code se migre vite. Vérifier chaque plugin à la main, beaucoup moins.

### Installation

Une seule commande. Elle télécharge un binaire tout prêt, `ready`, et vérifie sa somme SHA-256. Pas besoin de Rust.

**macOS et Linux**

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

**Windows (PowerShell)**

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

**Téléchargement manuel :** les binaires pour Linux (x86_64 et aarch64, statiques), macOS (x86_64 et aarch64) et Windows (x86_64), avec un fichier `SHA256SUMS`, sont sur la [page des releases](https://github.com/ababacarcisse/flutterready/releases).

**Depuis les sources** (tout système avec Rust 1.88 ou plus récent)

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

Vérifie ensuite que ça marche. Sous Windows, ouvre d'abord un nouveau terminal pour qu'il prenne le nouveau `PATH`.

```sh
ready --version
```

Le script installe `ready` dans `~/.local/bin` sous macOS et Linux, et dans `%LOCALAPPDATA%\Programs\flutterready\bin` sous Windows. Version précise, autre dossier, proxy, mise à jour et désinstallation : voir **[la page d'installation](docs/install.md)**.

#### Mettre à jour FlutterReady

Relance la même commande d'installation : elle remplace `ready` par la dernière release. Vérifie ensuite la version.

```sh
ready --version
```

Pour comparer avec la dernière release, ouvre [la page de la dernière release](https://github.com/ababacarcisse/flutterready/releases/latest), ou affiche son tag :

```sh
curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
```

- **Windows :** relance la commande PowerShell, puis ouvre un nouveau terminal.
- **Installé avec cargo :** `cargo install --git https://github.com/ababacarcisse/flutterready --locked --force`. Vérifie qu'un seul `ready` est dans ton `PATH` : `command -v ready` (`Get-Command ready -All` sous Windows).
- **Avec le serveur MCP :** redémarre ton client IA après la mise à jour, pour qu'il lance le nouveau binaire.

Fixer une version, revenir en arrière, et les commandes PowerShell : [Mettre à jour FlutterReady](docs/install.md#mettre-à-jour-flutterready).

### Premier scan en 3 étapes

1. **Prépare ton app.** FlutterReady lit `pubspec.lock` et les paquets de ton cache pub, alors télécharge-les d'abord : `cd ~/apps/shop_app && flutter pub get`.
2. **Scanne-la** avec `ready scan --online`. Le résumé en haut donne une ligne par migration et la prochaine étape. Le tableau donne un statut par plugin : ● prêt, ▲ avertissement (ça marche, à planifier), ✖ blocage (à corriger avant d'activer la migration), ? inconnu, · non concerné.
3. **Suis le plan dans l'ordre.** Chaque étape dit quoi faire et donne les commandes. Relance `ready scan` après chaque étape, puis prouve le résultat avec `ready verify-build --platform android`.

Dans PowerShell ou un terminal sans couleurs, `--ascii` et `--no-color` gardent une sortie lisible.

**Le guide complet, pas à pas, en français : [docs/fr/guide.md](docs/fr/guide.md).**

### Avec ton agent IA

`ready mcp` est un serveur MCP avec six outils, dont `ready_report`, qui prépare un ticket de retour pour toi : l'agent te le montre et c'est toi qui le publies, jamais lui. Pour le brancher :

| Agent | Comment faire |
|---|---|
| Claude Code | lance `claude mcp add flutterready -- ready mcp` |
| Cursor | ajoute le JSON ci-dessous dans `.cursor/mcp.json` |
| VS Code (GitHub Copilot) | ajoute-le dans `.vscode/mcp.json`, avec `"servers"` au lieu de `"mcpServers"` et `"type": "stdio"` |
| Codex CLI | ajoute `[mcp_servers.flutterready]` dans `~/.codex/config.toml` |
| Gemini CLI | ajoute le JSON ci-dessous dans `~/.gemini/settings.json` |
| Windsurf | ajoute le JSON ci-dessous dans `~/.codeium/windsurf/mcp_config.json` |
| Claude Desktop | ajoute le JSON ci-dessous dans `claude_desktop_config.json` |

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Demande ensuite : *« Migre cette app avec FlutterReady. »* Avec le skill ou le bloc à coller, l'agent scanne, suit le plan dans l'ordre, te demande avant de forker ou de remplacer un plugin, et ne s'arrête qu'avec un vrai build vert. Les configurations exactes sont dans [docs/agents.md](docs/agents.md). Pour n'importe quel agent, colle [`docs/ai/AGENTS-snippet.md`](docs/ai/AGENTS-snippet.md) dans le `AGENTS.md`, le `CLAUDE.md`, le `.cursorrules` ou le `.github/copilot-instructions.md` de ton app.

### Dans la CI

`ready scan --fail-on blocker` sort avec le code 1 tant qu'il reste un blocage. Un workflow GitHub Actions complet est dans [le guide](docs/fr/guide.md#6-lintégrer-à-la-ci).

### L'état de l'écosystème

Sur 359 plugins populaires analysés le 24 décembre 2026 : 20 bloquent le Kotlin intégré, 11 n'ont pas de `Package.swift`, 45 ont un `Package.swift` sans `FlutterFramework` (facultatif pour une app), et 57 importent encore Material du SDK.

### Le badge pour ton plugin

Tu maintiens un plugin ? Une seule commande :

```sh
ready badge ton_plugin
```

Elle affiche le Markdown à coller en haut de ton README (il marche sur GitHub et sur pub.dev). Par exemple pour `url_launcher` :

```md
[![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)
```

Le badge mène à la page de ton plugin, qui liste ce qu'il reste à corriger. Vert **ready** : aucun blocage ni avertissement. Orange **N warnings** : ça marche aujourd'hui, avec une dépréciation sur N migrations. Rouge **N blockers** : N migrations sont bloquées pour les apps qui utilisent le plugin. Violet **N unknown** : l'analyse n'a pas pu trancher. L'index est reconstruit chaque nuit sur environ 1 000 plugins populaires de pub.dev, et le badge suit ta dernière version publiée. Ton plugin n'y est pas ? Ajoute son nom dans [`data/extra-packages.txt`](data/extra-packages.txt) avec une pull request.

### Open source et suite

Le CLI, les règles, le serveur MCP, le skill et les données de l'index sont gratuits et open source, sous [licence Apache 2.0](LICENSE) (données de l'index sous CC BY 4.0).

Les contributions en français sont les bienvenues : voir [CONTRIBUTING.md](CONTRIBUTING.md).

**Un résultat faux ?** C'est le retour le plus utile. `ready report` le prépare : la commande affiche le ticket et un lien qui remplit le formulaire GitHub, et rien n'est envoyé tant que tu ne le valides pas là-bas. Par exemple :

```sh
ready report --kind false-positive --rule AGP9-KGP-APPLIED --package un_plugin --package-version 1.2.3 --summary "..."
```

**Aide-nous à tester :** lance FlutterReady sur ta propre app en 5 minutes et dis-nous comment ça s'est passé, avec le [guide de test](docs/testing.md#tester-flutterready-français) et le [formulaire Test report](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml).
