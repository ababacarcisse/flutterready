# FlutterReady

**FR** · [EN](#english)

FlutterReady dit, plugin par plugin, si ton app Flutter est prête pour les migrations de 2026-2027, puis te donne un plan ordonné :

| Migration | Ce qui est vérifié |
|---|---|
| **Pages de 16 Ko** (Android) | Bibliothèques natives `arm64-v8a` / `x86_64` livrées dans le plugin (jniLibs, AAR) : chaque segment LOAD doit être aligné sur 2^14. NDK épinglé avant r28. AGP de l'app ≥ 8.5.1. Google Play bloque les mises à jour sans 16 Ko à partir du 1er février 2027. |
| **AGP 9 et Kotlin intégré** | Plugin `kotlin-android` / `org.jetbrains.kotlin.android` appliqué (sans condition, sous condition, ou seulement quand `android.builtInKotlin` est désactivé), `kotlinOptions`, `kotlin-android-extensions`, `namespace` manquant, ancienne API des variantes. Même contrôle sur le module `android/app` de l'app. |
| **Swift Package Manager** (iOS, macOS) | `ios|macos|darwin/<plugin>/Package.swift`, dépendance `FlutterFramework`, version iOS minimale du plugin comparée à celle de l'app, pods CocoaPods tirés par les plugins sans Package.swift. |
| **material_ui / cupertino_ui** | Imports et réexports de `package:flutter/material.dart` et `cupertino.dart` (dépréciés depuis Flutter 3.50), dans l'app et dans chaque dépendance. |

Les règles ont été vérifiées le 24 décembre 2026 contre les guides officiels : [Kotlin intégré](https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin), [SwiftPM pour les auteurs de plugins](https://docs.flutter.dev/packages-and-plugins/swift-package-manager/for-plugin-authors), [material_ui](https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui) et [pages de 16 Ko](https://developer.android.com/guide/practices/page-sizes). `ready explain` donne chaque règle, son correctif et sa source.

### Installation

Il faut Rust 1.88 ou plus récent.

```sh
cargo install --path .        # installe la commande `ready`
```

### Utilisation

```sh
cd mon_app && flutter pub get
ready scan                     # tableau par plugin et par migration, détails, plan
ready scan --online            # cherche sur pub.dev une version plus récente qui corrige chaque blocage
ready plan --online            # seulement le plan ordonné
ready scan --format json       # pour la CI ou un agent ; aussi --format markdown
ready scan --fail-on blocker   # code de sortie 1 s'il reste un blocage (CI)
ready check camera_android     # analyse un paquet publié (dernière version ou nom@version)
ready explain AGP9-KGP-APPLIED
ready verify-build --platform android   # vrai build, erreurs connues reliées aux règles
```

Le scan lit `pubspec.lock` (dépendances transitives comprises), retrouve chaque paquet avec `.dart_tool/package_config.json` ou le cache pub (`$PUB_CACHE`, `~/.pub-cache`, dépôts hébergés, Git et chemins locaux), puis analyse les fichiers. Les dépendances `direct dev` sont ignorées sauf avec `--include-dev`, car elles ne partent pas dans l'app.

Extrait sur l'app témoin du dépôt (`tests/fixtures/legacy_app`) :

```
Package             Version       16KB         AGP9         SwiftPM      material_ui
shop_app (app)      1.4.0+12      ✖ blocker    ✖ blocker    ·            ▲ warning
camera_legacy       0.10.5+9      ● ready      ✖ blocker    ✖ blocker    ·
scanner_sdk         2.1.0         ✖ blocker    ● ready      ✖ blocker    ·
share_modern        11.0.0        ● ready      ● ready      ✖ blocker    ● ready
...
Plan
   1. [16KB] Upgrade the Android Gradle Plugin to 8.5.1 or later
   ...
   7. [AGP9] Turn on built-in Kotlin
   8. [SwiftPM] Raise the iOS deployment target to 14.0
```

### Pour les agents IA (serveur MCP et skill)

`ready mcp` lance un serveur MCP sur stdio avec cinq outils : `ready_scan`, `ready_plan`, `ready_explain`, `ready_check_package` et `ready_verify_build`. Il parle la révision sans état 2026-07-28 (`server/discover`) et l'ancienne poignée de main `initialize` (2024-11-05 à 2025-11-25).

```sh
claude mcp add flutterready -- ready mcp            # Claude Code
```

Cursor, dans `.cursor/mcp.json` :

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Le skill `skills/flutter-ready/SKILL.md` décrit la méthode à l'agent : scanner, suivre le plan dans l'ordre, demander avant un fork ou un changement de paquet, et ne s'arrêter qu'avec un build Android (et iOS sur macOS) vert. Pour Claude Code, copie le dossier dans `~/.claude/skills/` ou `.claude/skills/` du projet.

### Index public

```sh
ready index build --top 1000 --out site   # index.json, packages/*.json, badges/*.svg, index.html
ready scan --index site/index.json        # utilise l'index au lieu de télécharger
```

L'index applique les mêmes règles aux archives publiées sur pub.dev, en mémoire, sans rien écrire sur disque. pub.dev ne renvoie que 100 résultats par recherche, donc l'outil fusionne plusieurs recherches (par plateforme, téléchargements, likes, points). Un instantané du 24 décembre 2026 est dans `data/index-snapshot.json` : 359 plugins populaires, dont 20 bloquent le Kotlin intégré, 11 n'ont pas de Package.swift, 45 ont un Package.swift sans `FlutterFramework` et 57 importent encore Material du SDK. Aucun n'embarque de bibliothèque mal alignée sur 16 Ko.

Le workflow `.github/workflows/index.yml` régénère le site chaque nuit et le publie sur GitHub Pages, une fois le dépôt en ligne.

### Fiabilité et sécurité

- 67 tests : règles, analyse des fichiers Gradle, ELF, YAML, cache pub, rendu, serveur MCP, et tests de bout en bout du binaire sur une app témoin réaliste (dépôts hébergés, Git, chemin local, paquet manquant).
- `scripts/real_world_check.py` compare l'analyse du cache local à celle des archives pub.dev : sur 359 plugins réels (1,5 Go), 0 différence, et le scan prend 0,07 s.
- Aucun code `unsafe`. Les archives sont décompressées en mémoire avec des plafonds (taille, nombre de fichiers), les chemins `..`, absolus et les liens sont ignorés, l'empreinte SHA-256 publiée par pub.dev est vérifiée.
- Le YAML est refusé s'il contient des alias (attaque « billion laughs ») ou dépasse 4 Mo. Les noms et versions de paquets sont validés avant de servir dans un chemin ou une URL.
- Le parcours des dossiers ne suit pas les liens symboliques et ne lit que `pubspec.yaml`, `lib/`, `android/`, `ios/`, `macos/` et `darwin/`.
- Le texte venant des paquets est nettoyé des caractères de contrôle avant affichage, et la page HTML de l'index est échappée, sans script externe.
- `verify-build` lance une commande fixe (`flutter build apk --debug` ou `flutter build ios --no-codesign --debug`), sans shell, avec un délai maximal.
- Proxy et certificats : `HTTPS_PROXY` est respecté, et `FLUTTERREADY_CA_FILE` ou `SSL_CERT_FILE` permet d'ajouter un certificat d'entreprise.

### Limites connues

- C'est une analyse statique. Les bibliothèques natives tirées par Maven ou CocoaPods et le comportement à l'exécution ne sont pas vus : seul `ready verify-build` le prouve.
- La ferme de builds réels (matrice Flutter stable/beta × AGP 8/9 × SwiftPM) et l'app GitHub payante ne sont pas encore faites.
- Les messages de l'outil sont en anglais pour toucher tout l'écosystème.

---

## English

FlutterReady tells you, plugin by plugin, whether your Flutter app is ready for the 2026-2027 migrations, then gives you an ordered plan:

| Migration | What is checked |
|---|---|
| **16 KB pages** (Android) | `arm64-v8a` / `x86_64` native libraries shipped in the plugin (jniLibs, AARs): every LOAD segment must be aligned to 2^14. NDK pinned below r28. App AGP ≥ 8.5.1. Google Play blocks updates without 16 KB support from 1 February 2027. |
| **AGP 9 and built-in Kotlin** | `kotlin-android` / `org.jetbrains.kotlin.android` applied (unconditionally, conditionally, or only when `android.builtInKotlin` is off), `kotlinOptions`, `kotlin-android-extensions`, missing `namespace`, legacy variant API. The same check runs on the app's `android/app` module. |
| **Swift Package Manager** (iOS, macOS) | `ios|macos|darwin/<plugin>/Package.swift`, the `FlutterFramework` dependency, the plugin's minimum iOS version against the app's, CocoaPods pods pulled by plugins without Package.swift. |
| **material_ui / cupertino_ui** | Imports and re-exports of `package:flutter/material.dart` and `cupertino.dart` (deprecated since Flutter 3.50), in the app and in every dependency. |

The rules were checked on 24 December 2026 against the official guides: [built-in Kotlin](https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin), [SwiftPM for plugin authors](https://docs.flutter.dev/packages-and-plugins/swift-package-manager/for-plugin-authors), [material_ui](https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui) and [16 KB page sizes](https://developer.android.com/guide/practices/page-sizes). `ready explain` prints every rule, its fix and its source.

### Install

Requires Rust 1.88 or later.

```sh
cargo install --path .        # installs the `ready` command
```

### Usage

```sh
cd my_app && flutter pub get
ready scan                     # table per plugin and migration, details, plan
ready scan --online            # looks on pub.dev for a newer version that fixes each blocker
ready plan --online            # the ordered plan only
ready scan --format json       # for CI or agents; also --format markdown
ready scan --fail-on blocker   # exit code 1 while a blocker remains (CI)
ready check camera_android     # analyse a published package (latest or name@version)
ready explain AGP9-KGP-APPLIED
ready verify-build --platform android   # real build, known errors mapped to rules
```

The scan reads `pubspec.lock` (transitive dependencies included), finds each package through `.dart_tool/package_config.json` or the pub cache (`$PUB_CACHE`, `~/.pub-cache`; hosted, Git and path sources), and analyses its files. `direct dev` dependencies are skipped unless you pass `--include-dev`, since they do not ship in the app.

### For AI agents (MCP server and skill)

`ready mcp` runs an MCP server on stdio with five tools: `ready_scan`, `ready_plan`, `ready_explain`, `ready_check_package` and `ready_verify_build`. It speaks the stateless 2026-07-28 revision (`server/discover`) and the older `initialize` handshake (2024-11-05 to 2025-11-25).

```sh
claude mcp add flutterready -- ready mcp            # Claude Code
```

Cursor, in `.cursor/mcp.json`:

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

The skill in `skills/flutter-ready/SKILL.md` tells the agent how to work: scan, follow the plan in order, ask before forking or swapping a package, and stop only when an Android (and iOS on macOS) build passes. For Claude Code, copy the folder into `~/.claude/skills/` or the project's `.claude/skills/`.

### Public index

```sh
ready index build --top 1000 --out site   # index.json, packages/*.json, badges/*.svg, index.html
ready scan --index site/index.json        # use the index instead of downloading
```

The index runs the same rules on archives published on pub.dev, in memory, without writing them to disk. pub.dev returns at most 100 results per search, so the tool merges several searches (per platform, by downloads, likes and points). A snapshot from 24 December 2026 is in `data/index-snapshot.json`: of 359 popular plugins, 20 block built-in Kotlin, 11 have no Package.swift, 45 have a Package.swift without `FlutterFramework` and 57 still import the SDK's Material. None ships a native library misaligned for 16 KB.

The `.github/workflows/index.yml` workflow rebuilds the site every night and publishes it to GitHub Pages once the repository is online.

### Reliability and security

- 67 tests: rules, Gradle parsing, ELF, YAML, pub cache, rendering, MCP server, and end-to-end tests of the binary on a realistic fixture app (hosted, Git, path and missing packages).
- `scripts/real_world_check.py` compares the local-cache analysis with the pub.dev archive analysis: on 359 real plugins (1.5 GB), 0 differences, and the scan takes 0.07 s.
- No `unsafe` code. Archives are decompressed in memory with caps (size, file count); `..`, absolute paths and links are ignored; the SHA-256 published by pub.dev is verified.
- YAML with aliases ("billion laughs") or over 4 MB is refused. Package names and versions are validated before they are used in a path or URL.
- Directory walks never follow symlinks and only read `pubspec.yaml`, `lib/`, `android/`, `ios/`, `macos/` and `darwin/`.
- Text coming from packages is stripped of control characters before display, and the index HTML page is escaped, with no external scripts.
- `verify-build` runs a fixed command (`flutter build apk --debug` or `flutter build ios --no-codesign --debug`), without a shell, with a timeout.
- Proxies and certificates: `HTTPS_PROXY` is honoured, and `FLUTTERREADY_CA_FILE` or `SSL_CERT_FILE` adds a corporate CA.

### Known limits

- This is static analysis. Native libraries pulled through Maven or CocoaPods, and runtime behaviour, are not seen: only `ready verify-build` proves a build.
- The real build farm (Flutter stable/beta × AGP 8/9 × SwiftPM matrix) and the paid GitHub App are not built yet.
- Tool messages are in English to reach the whole ecosystem.

### Development

```sh
cargo test                      # unit + end-to-end tests
cargo clippy --all-targets -- -D warnings
python3 -I scripts/real_world_check.py target/release/ready --top 300   # needs network
```
