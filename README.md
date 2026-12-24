# FlutterReady

**Is your Flutter app ready for 2027? Find out in under a second, plugin by plugin.**

[![CI](https://github.com/ababacarcisse/flutterready/actions/workflows/ci.yml/badge.svg)](https://github.com/ababacarcisse/flutterready/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)
![MCP](https://img.shields.io/badge/MCP-server-purple.svg)

English · [Français](#français)

FlutterReady is a "Can I use" for Flutter plugins. It reads your `pubspec.lock`, opens every dependency (transitive ones included), and tells you which plugin blocks which of the four migrations of 2026-2027, with the exact file and line, a link to the official guide, and an ordered plan to fix it. An MCP server and an agent skill let Claude Code, Cursor and other AI agents run the migration and stop only when a real build passes.

| Migration | Why it matters | What FlutterReady checks |
|---|---|---|
| **Android 16 KB pages** | Google Play blocks app updates without 16 KB support from **1 February 2027**. | Every 64-bit `.so` shipped by a plugin (also inside `.aar` files) is aligned to 16 KB; NDK older than r28; app AGP ≥ 8.5.1. |
| **AGP 9 and built-in Kotlin** | One plugin that still applies `kotlin-android` breaks the whole Android build once built-in Kotlin is on. | Kotlin Gradle Plugin applied (always, under a condition, or only when built-in Kotlin is off), `kotlinOptions`, `kotlin-android-extensions`, missing `namespace`, legacy variant API, and the app's own module. |
| **Swift Package Manager** | SwiftPM is the default since Flutter 3.44; the CocoaPods registry is read-only since 2 December 2026. | `Package.swift` present at the right path, plugin minimum iOS version vs your app's, CocoaPods pods still pulled (the optional `FlutterFramework` dependency is reported for plugin authors only). |
| **material_ui / cupertino_ui** | Material and Cupertino in the SDK are deprecated since Flutter 3.50. | Imports and re-exports of `package:flutter/material.dart` and `cupertino.dart`, in your app and in every dependency. |

## 30-second tour

```sh
cd my_app && flutter pub get
ready scan --online
```

```
 shop_app 1.4.0+12
 Flutter >=3.35.0 (pubspec) · AGP 8.3.2 · Gradle 8.4 · iOS 12.0 · SwiftPM in Xcode: no

 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ▲  material_ui              app + 1 package still import SDK Material (deprecated, still builds)
  →  Next step: Check that Flutter is 3.50.2 or later

 Plugins with native code
  Package             Version   16KB       AGP9       SwiftPM    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ·            → 0.11.2 ready
  scanner_sdk         2.1.0     ✖ blocker  ● ready    ✖ blocker  ·            up to date
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready

 Blockers
  camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
      android/build.gradle:24  apply plugin: 'kotlin-android'

 Plan  15 steps
   1  [Flutter]      Check that Flutter is 3.50.2 or later
   2  [16KB]         Upgrade the Android Gradle Plugin to 8.5.1 or later
   ...
   7  [AGP9]         Upgrade 1 package whose latest version is ready for AGP 9 / built-in Kotlin
                     $ flutter pub upgrade --major-versions camera_legacy
   ...
```

(Shortened output on the fixture app in [`tests/fixtures/legacy_app`](tests/fixtures/legacy_app). In a terminal the statuses are in color; `NO_COLOR=1` or `--no-color` turns colors off, `--ascii` swaps the symbols for `[OK] [!!] [XX]`, and piped output is always plain.)

## What the ecosystem looks like today

We ran FlutterReady on 359 popular plugins from pub.dev on 24 December 2026 ([data/index-snapshot.json](data/index-snapshot.json)):

- **20** still apply the Kotlin Gradle Plugin unconditionally and will block built-in Kotlin, and 14 more apply it under a condition that needs checking.
- **11** have no `Package.swift` and stay on CocoaPods; **45** more have a `Package.swift` without the `FlutterFramework` dependency of the current template, which is optional for apps (Flutter only warns plugin authors).
- **57** still import Material or Cupertino from the SDK.
- None ships a bundled native library misaligned for 16 KB (libraries pulled from Maven are only visible in a real build).

## Install

FlutterReady is a single binary named `ready`. With [Rust](https://rustup.rs) 1.88 or later:

```sh
git clone https://github.com/ababacarcisse/flutterready
cd flutterready
cargo install --path .
```

## Use it

```sh
ready scan                     # table, details and plan for the app in the current folder
ready scan --online            # also find the newer version that fixes each blocker
ready plan --online            # the ordered plan only
ready explain AGP9-KGP-APPLIED # what a rule means, how to fix it, official source
ready check camera_android     # check a pub.dev package before you add it
ready verify-build --platform android   # prove it with a real build
ready scan --fail-on blocker   # for CI: exit code 1 while a blocker remains
```

Full walkthrough: **[User guide](docs/en/guide.md)** · [Rules reference](docs/rules.md) · [For AI agents](docs/agents.md) · [Architecture](docs/architecture.md)

## For AI agents

AI agents were trained before these migrations, so they guess. FlutterReady gives them facts.

```sh
claude mcp add flutterready -- ready mcp
```

Five tools: `ready_scan`, `ready_plan`, `ready_explain`, `ready_check_package`, `ready_verify_build`. Copy [`skills/flutter-ready`](skills/flutter-ready/SKILL.md) into your agent's skills folder and ask: *"Migrate this app with FlutterReady."* The agent scans, follows the plan in order, asks you before forking or replacing a plugin, and finishes only when the build is green. Details in [docs/agents.md](docs/agents.md). Machine-readable overview: [llms.txt](llms.txt).

## Public index and badges

```sh
ready index build --top 1000 --out site   # index.json, packages/*.json, badges/*.svg, index.html
```

Plugin authors can show readiness in their README with the generated badge. [A GitHub Actions workflow](.github/workflows/index.yml) rebuilds the index every night once GitHub Pages is turned on for the repository.

## Built to be trusted

- **Fast:** 359 real plugins (1.5 GB of sources) scanned in 0.07 s.
- **Consistent:** the local scan and the pub.dev archive analysis give the same result on all 359 plugins ([scripts/real_world_check.py](scripts/real_world_check.py)).
- **Tested:** 106 unit and end-to-end tests, plus a CI job that scans a real Flutter app on Linux, macOS and Windows on realistic fixtures (hosted, Git and path dependencies, missing packages).
- **Safe on untrusted packages:** no `unsafe` code, archives read in memory with size caps, SHA-256 checked, no symlink following, YAML alias bombs refused, terminal and HTML output escaped. See [the security model](docs/architecture.md#security-model).
- **Sourced:** every rule links the official Flutter or Android guide it follows.
- **Private:** `ready scan` works offline and sends nothing anywhere.

## Open source, and what comes next

FlutterReady's CLI, rules, MCP server, skill and index data are free and open source, under the [Apache License 2.0](LICENSE) (index data under CC BY 4.0).

On the roadmap:

- **Real build farm:** every popular plugin built on Flutter stable and beta, AGP 8 and 9, SwiftPM on and off, with results merged into the index.
- **FlutterReady for teams** (paid, in preparation): a GitHub App that opens a tested migration pull request at each Flutter stable release, for private repositories and for agencies that maintain many apps.
- **Community fixes:** verified patches for abandoned plugins, offered upstream.

Interested in the team version, or in continuous verification of your plugin? Open an issue and tell us about your setup.

## Contributing

Wrong result? That is the most useful report you can send: [open an issue](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) with the package, the version and what a real build does. See [CONTRIBUTING.md](CONTRIBUTING.md) and [SECURITY.md](SECURITY.md).

---

## Français

**Ton app Flutter est-elle prête pour 2027 ? Réponse en moins d'une seconde, plugin par plugin.**

FlutterReady est un « Can I use » pour les plugins Flutter. Il lit ton `pubspec.lock`, ouvre chaque dépendance (y compris les transitives) et te dit quel plugin bloque laquelle des quatre migrations de 2026-2027, avec le fichier et la ligne exacts, le lien vers le guide officiel, et un plan ordonné pour corriger. Un serveur MCP et un skill permettent à Claude Code, Cursor et aux autres agents IA de faire la migration et de ne s'arrêter qu'avec un vrai build vert.

| Migration | Pourquoi c'est important | Ce que FlutterReady vérifie |
|---|---|---|
| **Pages de 16 Ko (Android)** | Google Play bloque les mises à jour sans support 16 Ko à partir du **1er février 2027**. | Chaque `.so` 64 bits livré par un plugin (aussi dans les `.aar`) est aligné sur 16 Ko ; NDK plus ancien que r28 ; AGP de l'app ≥ 8.5.1. |
| **AGP 9 et Kotlin intégré** | Un seul plugin qui applique encore `kotlin-android` casse tout le build Android dès que le Kotlin intégré est activé. | Plugin Gradle Kotlin appliqué (toujours, sous condition, ou seulement quand le Kotlin intégré est désactivé), `kotlinOptions`, `kotlin-android-extensions`, `namespace` manquant, ancienne API des variantes, et le module de ton app. |
| **Swift Package Manager** | SwiftPM est le mode par défaut depuis Flutter 3.44 ; le registre CocoaPods est en lecture seule depuis le 2 décembre 2026. | `Package.swift` au bon endroit, version iOS minimale du plugin comparée à celle de ton app, pods CocoaPods encore tirés (la dépendance `FlutterFramework`, facultative pour une app, n'est signalée qu'aux auteurs de plugins). |
| **material_ui / cupertino_ui** | Material et Cupertino du SDK sont dépréciés depuis Flutter 3.50. | Imports et réexports de `package:flutter/material.dart` et `cupertino.dart`, dans ton app et dans chaque dépendance. |

### Démarrage rapide

```sh
git clone https://github.com/ababacarcisse/flutterready
cd flutterready && cargo install --path .     # il faut Rust 1.88 ou plus récent

cd mon_app && flutter pub get
ready scan --online
```

La sortie commence par un résumé : une ligne par migration et la prochaine étape à faire. Le tableau donne ensuite un statut par plugin et par migration : ● prêt, ▲ avertissement (ça marche, mais à planifier), ✖ blocage (à corriger avant d'activer la migration), ? inconnu. Viennent enfin les preuves (fichier et ligne) et le plan, étape par étape, avec les commandes. Les paquets utilisés seulement par les tests sont mis de côté (`--include-dev` les montre). Dans PowerShell ou un terminal sans couleurs, `--ascii` et `--no-color` gardent une sortie lisible.

**Guide complet en français : [docs/fr/guide.md](docs/fr/guide.md)**. Il explique chaque migration avec des mots simples, comment lire les résultats, comment corriger un blocage, la CI, les agents IA et les questions fréquentes.

### Avec un agent IA

```sh
claude mcp add flutterready -- ready mcp
```

Copie [`skills/flutter-ready`](skills/flutter-ready/SKILL.md) dans le dossier des skills de ton agent et demande : *« Migre cette app avec FlutterReady. »* L'agent scanne, suit le plan dans l'ordre, te demande avant de forker ou de remplacer un plugin, et ne s'arrête qu'avec un build vert.

### L'état de l'écosystème

Sur 359 plugins populaires analysés le 24 décembre 2026 : 20 bloquent le Kotlin intégré, 11 n'ont pas de `Package.swift`, 45 ont un `Package.swift` sans `FlutterFramework` (facultatif pour une app), et 57 importent encore Material du SDK.

### Open source et suite

Le CLI, les règles, le serveur MCP, le skill et les données de l'index sont gratuits et open source, sous [licence Apache 2.0](LICENSE) (données de l'index sous CC BY 4.0). Une version pour les équipes est en préparation : une app GitHub qui ouvre une pull request de migration testée à chaque version stable de Flutter, pour les dépôts privés et les agences qui gèrent beaucoup d'apps. Pour être prévenu, ouvre un ticket sur le dépôt.

Les contributions en français sont les bienvenues : voir [CONTRIBUTING.md](CONTRIBUTING.md).
