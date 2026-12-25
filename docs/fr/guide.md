# <img src="../assets/logo.svg" alt="" width="40" align="center"> Guide d'utilisation de FlutterReady

Ce guide t'emmène de zéro à une app migrée, une étape à la fois. Pas besoin de connaître Rust, Gradle, CocoaPods ou Swift Package Manager. Chaque commande ci-dessous se copie telle quelle.

FlutterReady est un programme qui s'appelle `ready`. Il lit le `pubspec.lock` de ton app, ouvre chaque plugin qu'elle utilise (ceux que tu as ajoutés et ceux qu'ils tirent avec eux) et te dit quel plugin bloque quelle migration, avec le fichier et la ligne. Ensuite, il te donne un plan dans l'ordre. Il ne modifie jamais ton projet.

- [Comment faire… ?](#comment-faire-)
- [0. Installer](#0-installer)
  - [Mettre à jour FlutterReady](#mettre-à-jour-flutterready)
- [1. Préparer ton app](#1-préparer-ton-app)
- [2. Ton premier scan](#2-ton-premier-scan)
- [3. Lire le plan étape par étape](#3-lire-le-plan-étape-par-étape)
  - [Les minimums Android de Flutter 3.50, pas à pas](#les-minimums-android-de-flutter-350-pas-à-pas)
  - [UIScene (iOS), pas à pas](#uiscene-ios-pas-à-pas)
- [4. Corriger un blocage](#4-corriger-un-blocage)
- [5. Vérifier avec un vrai build](#5-vérifier-avec-un-vrai-build)
- [6. L'intégrer à la CI](#6-lintégrer-à-la-ci)
- [7. Questions fréquentes et dépannage](#7-questions-fréquentes-et-dépannage)
- [8. Référence](#8-référence)
  - [Scanner une app d'un monorepo ou d'un workspace pub](#scanner-une-app-dun-monorepo-ou-dun-workspace-pub)
  - [Obtenir le résultat en JSON](#obtenir-le-résultat-en-json)
  - [Réseau, hors ligne et proxy](#réseau-hors-ligne-et-proxy)
  - [Vérifier ton propre plugin (auteurs de plugins)](#vérifier-ton-propre-plugin-auteurs-de-plugins)
  - [Signaler un résultat faux, ou nous aider à tester](#signaler-un-résultat-faux-ou-nous-aider-à-tester)

**Les cinq migrations en une minute.** En 2026, l'écosystème Flutter a changé cinq choses en même temps :

1. **Les pages mémoire de 16 Ko sur Android.** Google Play bloque les mises à jour d'apps sans support 16 Ko à partir du 1er février 2027.
2. **Android Gradle Plugin (AGP) 9 et le Kotlin intégré.** Un seul plugin qui applique encore l'ancien plugin Gradle Kotlin arrête tout le build Android dès que le Kotlin intégré est activé. En plus, Flutter 3.50 refuse de compiler en dessous d'AGP 9.1.1 et de Gradle 9.3.1.
3. **Swift Package Manager (SwiftPM) sur iOS et macOS.** C'est le mode par défaut depuis Flutter 3.44, et le registre CocoaPods est en lecture seule depuis le 2 décembre 2026.
4. **Le cycle de vie UIScene sur iOS.** UIScene, c'est la façon dont iOS lance une app et lui transmet des événements, comme un lien ouvert. Une app compilée avec Xcode 27 (SDK iOS 27) doit l'utiliser, sinon elle ne démarre pas.
5. **Material et Cupertino sortent du SDK** vers les paquets `material_ui` et `cupertino_ui`. Les versions du SDK sont dépréciées depuis Flutter 3.50.

Le code de ton app se migre en général vite. Ce qui prend du temps, c'est de vérifier chaque plugin. C'est exactement ce que fait FlutterReady.

## Comment faire… ?

Une ligne par tâche. Chaque lien ouvre la section qui donne les étapes.

- **Installer FlutterReady :** [0. Installer](#0-installer)
- **Mettre à jour FlutterReady :** [Mettre à jour FlutterReady](#mettre-à-jour-flutterready)
- **Le désinstaller :** [Désinstaller](../install.md#désinstaller), sur la page d'installation
- **Scanner mon app :** [1. Préparer ton app](#1-préparer-ton-app), puis [2. Ton premier scan](#2-ton-premier-scan)
- **Scanner une app d'un monorepo ou d'un workspace pub :** [Scanner une app d'un monorepo ou d'un workspace pub](#scanner-une-app-dun-monorepo-ou-dun-workspace-pub)
- **Lire le plan :** [3. Lire le plan étape par étape](#3-lire-le-plan-étape-par-étape)
- **Comprendre une règle (`ready explain`) :** [Les blocages](#les-blocages), et toutes les règles dans [la référence des règles](../rules.md) (en anglais)
- **Vérifier un paquet pub.dev avant de l'ajouter :** [Vérifier un paquet avant de l'ajouter](#vérifier-un-paquet-avant-de-lajouter)
- **Corriger un blocage, ou utiliser un fork avec `dependency_overrides` :** [4. Corriger un blocage](#4-corriger-un-blocage)
- **Prouver le résultat avec un vrai build :** [5. Vérifier avec un vrai build](#5-vérifier-avec-un-vrai-build)
- **Faire échouer la CI tant qu'il reste un blocage (`--fail-on`) :** [6. L'intégrer à la CI](#6-lintégrer-à-la-ci)
- **Obtenir le résultat en JSON :** [Obtenir le résultat en JSON](#obtenir-le-résultat-en-json)
- **Travailler hors ligne, ou derrière un proxy :** [Réseau, hors ligne et proxy](#réseau-hors-ligne-et-proxy)
- **Ajouter le badge à mon plugin :** [Ajouter le badge à ton plugin](#ajouter-le-badge-à-ton-plugin)
- **Vérifier mon propre plugin, en tant qu'auteur :** [Vérifier ton propre plugin (auteurs de plugins)](#vérifier-ton-propre-plugin-auteurs-de-plugins)
- **Brancher un agent IA (MCP) :** [Connect your agent](../agents.md#connect-your-agent), sur la page des agents (en anglais)
- **Migrer une app iOS vers UIScene :** [UIScene (iOS), pas à pas](#uiscene-ios-pas-à-pas)
- **Respecter les minimums Android de Flutter 3.50 (AGP, Gradle, Kotlin) :** [Les minimums Android de Flutter 3.50, pas à pas](#les-minimums-android-de-flutter-350-pas-à-pas)
- **Signaler un résultat faux, un plantage ou une idée (`ready report`) :** [Signaler un résultat faux, ou nous aider à tester](#signaler-un-résultat-faux-ou-nous-aider-à-tester)
- **Aider à tester FlutterReady :** [Le test en 5 minutes](../testing.md#le-test-en-5-minutes)

## 0. Installer

Lance une seule commande. Elle télécharge le binaire `ready` pour ton système et vérifie sa somme SHA-256.

**macOS et Linux :**

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

**Windows (PowerShell) :**

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

**Avec Rust 1.88 ou plus récent, sur n'importe quel système :**

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

**Téléchargement manuel :** les binaires pour Linux (x86_64, aarch64), macOS (x86_64, aarch64) et Windows (x86_64), avec un fichier `SHA256SUMS`, sont sur la [page des releases](https://github.com/ababacarcisse/flutterready/releases). Mets `ready` (`ready.exe` sous Windows) dans un dossier de ton `PATH`.

Vérifie que ça marche. Sous Windows, ouvre d'abord un **nouveau** terminal, pour qu'il prenne le `PATH` mis à jour.

```sh
ready --version
```

Tu dois voir `ready 0.5.0` ou une version plus récente. Si la commande est introuvable, ou pour un téléchargement manuel, une version précise, un proxy, une mise à jour ou une désinstallation, lis [la page d'installation](../install.md).

### Mettre à jour FlutterReady

Chaque nouvelle version ajoute des règles et corrige des résultats faux. Pour mettre à jour :

1. Regarde ta version :

   ```sh
   ready --version
   ```

2. Regarde la dernière version sur [la page de la dernière release](https://github.com/ababacarcisse/flutterready/releases/latest), ou affiche-la dans un terminal :

   ```sh
   curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
   ```

3. Relance la commande d'installation. Elle remplace l'ancien binaire par la dernière release.

   ```sh
   curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
   ```

   ```powershell
   irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
   ```

   Sous Windows, ouvre ensuite un nouveau terminal.
4. Vérifie de nouveau avec `ready --version`.

Bon à savoir :

- **Installé avec `cargo install` ?** Mets à jour avec `cargo install --git https://github.com/ababacarcisse/flutterready --locked --force`. Si tu as aussi lancé le script, tu as deux binaires `ready`, et l'ancien peut passer en premier. `command -v ready` (ou `Get-Command ready -All` sous Windows) montre lequel se lance.
- **Tu utilises le serveur MCP ?** Redémarre ton client IA, ou le serveur `flutterready` dans ses réglages MCP, pour qu'il lance le nouveau binaire.
- **Rien à vider.** Les analyses en cache des paquets pub.dev sont rangées par version des règles : avec de nouvelles règles, ils sont analysés de nouveau.

Fixer une version, revenir à une version plus ancienne, la version PowerShell de l'étape 2 et la solution aux deux binaires : [Mettre à jour FlutterReady](../install.md#mettre-à-jour-flutterready), sur la page d'installation.

## 1. Préparer ton app

Va dans ton app Flutter, le dossier qui contient `pubspec.yaml`, et télécharge ses dépendances :

```sh
cd ~/apps/shop_app
flutter pub get
```

Pourquoi c'est important :

- `flutter pub get` écrit `pubspec.lock`, la liste exacte de chaque paquet et de sa version. FlutterReady la lit.
- Il télécharge aussi chaque paquet dans ton cache pub (`~/.pub-cache` sous macOS et Linux, `%LOCALAPPDATA%\Pub\Cache` sous Windows). FlutterReady lit les fichiers des paquets à cet endroit.
- Il écrit `.dart_tool/package_config.json`, qui dit à FlutterReady où se trouve ton SDK Flutter, pour qu'il puisse lire ta version de Flutter.

Relance-le chaque fois que tu modifies `pubspec.yaml`. FlutterReady, lui, n'écrit jamais rien dans ton projet.

## 2. Ton premier scan

```sh
ready scan --online
```

`--online` demande à pub.dev la dernière version de chaque paquet qui n'est pas prêt, et l'analyse. C'est comme ça que le rapport peut te dire « passe en 0.11.2 et c'est réglé ». Sans `--online`, le scan est entièrement hors ligne et n'envoie rien nulle part.

La sortie se lit en quelques sections courtes, la plus importante d'abord. Les extraits ci-dessous viennent de l'app d'exemple [`tests/fixtures/legacy_app`](../../tests/fixtures/legacy_app), une app qui n'a encore rien migré. Les messages de l'outil sont en anglais. Tu peux lancer le même scan depuis un clone du dépôt, hors ligne, avec `ready scan tests/fixtures/legacy_app --pub-cache tests/fixtures/pub_cache --index tests/fixtures/index.json` (l'index d'exemple remplace `--online`).

### L'en-tête

```
 FlutterReady 0.5.0 · rules 2026.12.6

 shop_app 1.4.0+12
 ~/apps/shop_app
 Flutter >=3.35.0 (pubspec) · AGP 8.3.2 · Gradle 8.4 · iOS 12.0 · SwiftPM in Xcode: no
```

Les faits sur ton app : sa version de Flutter (celle qui est installée quand FlutterReady arrive à la lire, sinon la contrainte de `pubspec.yaml`), ses versions d'AGP et de Gradle, sa version iOS minimale, et si le projet Xcode utilise déjà Swift Package Manager.

### Le résumé

```
 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ?  UIScene lifecycle        2 unknown
  ▲  material_ui              app + 1 package use SDK Material (deprecated)
  →  Next step: Check that Flutter is 3.50.2 or later
```

Une ligne par migration, avec son pire statut et les nombres. « 1 fixed by upgrading » veut dire qu'une version plus récente d'un paquet enlève un blocage. La dernière ligne est la première étape du plan : commence par là.

### Le tableau

```
 Plugins with native code
  Package             Version   16KB       AGP9       SwiftPM    UIScene    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ? unknown  ·            → 0.11.2 ready
  forked_plugin       0.3.0     ● ready    ▲ warning  ·          ·          ·
  local_tools         0.0.1     ▲ warning  ● ready    ·          ·          ·
  old_vibration       1.7.7     ● ready    ✖ blocker  ✖ blocker  ● ready    ·
  scanner_sdk         2.1.0     ✖ blocker  ● ready    ✖ blocker  ? unknown  ·            up to date
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready    ● ready
  url_opener_android  6.3.14    ● ready    ● ready    ·          ·          ·
  ● ready  ▲ warning  ✖ blocker  ? unknown  · not concerned
  3 packages with nothing native to report are hidden (--all shows them)
```

Une ligne par plugin qui contient du code natif, plus tout paquet qui pose problème. Une colonne par migration. La **première ligne, c'est ton app elle-même** : son `android/app/build.gradle`, sa version iOS minimale, ses propres imports.

| Symbole | Statut | Ce que ça veut dire |
|---|---|---|
| ● | ready (prêt) | Rien à faire pour cette migration. |
| ▲ | warning (avertissement) | Ça marche aujourd'hui, avec une réserve ou une dépréciation. À planifier. |
| ✖ | blocker (blocage) | Casse le build ou garde ton app sur l'ancien chemin. À corriger avant d'activer la migration. |
| ? | unknown (inconnu) | FlutterReady n'a pas pu trancher (fichiers manquants, organisation inhabituelle). À vérifier à la main ou par un vrai build. |
| · | non concerné | La migration ne s'applique pas (par exemple, un paquet 100 % Dart n'a pas de code Android). |

La colonne **Latest** dit ce que changerait la dernière version : `→ 0.11.2 ready` (mets à jour et c'est réglé), `up to date` (tu as déjà la dernière version), ou rien quand le paquet est prêt ou n'a pas été vérifié. Dans un terminal étroit, le tableau n'affiche que les symboles.

### Les blocages

```
 Blockers
  shop_app 1.4.0+12
    ✖ APP-KGP-APPLIED  The app module applies kotlin-android
      android/app/build.gradle:3  id "kotlin-android"
    ✖ APP-AGP-BELOW-8-5-1  AGP 8.3.2 does not 16 KB-align uncompressed native libraries
      android/settings.gradle
    ✖ APP-AGP-BELOW-FLUTTER-MIN  AGP 8.3.2 is below Flutter 3.50's minimum (9.1.1)
      android/settings.gradle(.kts)
    ✖ APP-GRADLE-BELOW-FLUTTER-MIN  Gradle 8.4 is below Flutter 3.50's minimum (9.3.1)
      android/gradle/wrapper/gradle-wrapper.properties
  camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
      android/build.gradle:24  apply plugin: 'kotlin-android'
      android/build.gradle:37  kotlinOptions {
    ✖ SPM-MISSING  ios: no Package.swift (CocoaPods only)
      ios/camera_legacy.podspec
  scanner_sdk 2.1.0  → no ready version yet
    ✖ 16K-UNALIGNED-SO  Bundles 64-bit native libraries not aligned to 16 KB
      android/src/main/jniLibs/arm64-v8a/libscanner.so  LOAD align 0x1000
```

Les blocages de ton app arrivent en premier. Ensuite, chaque paquet bloqué, ce que donnerait une mise à jour, et chaque blocage : l'**identifiant de la règle** (`AGP9-KGP-APPLIED`), un titre et la preuve (fichier et ligne dans le paquet). Pour savoir ce que veut dire une règle et comment la corriger :

```sh
ready explain AGP9-KGP-APPLIED
```

La commande affiche ce que signifie la règle, le correctif et le lien vers le guide officiel. Toutes les règles sont dans [docs/rules.md](../rules.md) (en anglais).

### Avertissements et inconnus, material_ui, problèmes

```
 Warnings and unknowns
  ▲ shop_app 1.4.0+12       AGP9     Kotlin Gradle Plugin 1.9.22 is below Flutter 3.50's minimum
                                     (2.4.10)
  ? camera_legacy 0.10.5+9  UIScene  iOS: native code declared but no readable Swift or Objective-C
                                     source
  ▲ forked_plugin 0.3.0     AGP9     Applies kotlin-android only under a condition

 material_ui  (deprecated since Flutter 3.50, still builds)
  Your app   1 import in 1 file
  Packages   not checked: fancy_widgets (--online checks them)

 Problems
  ? vanished_pkg 0.1.0  not found locally: run `flutter pub get` first
```

- Les **avertissements et inconnus** tiennent sur une ligne chacun. Un avertissement (`▲`) ne casse pas le build aujourd'hui. Un inconnu (`?`), c'est quelque chose que FlutterReady n'a pas pu trancher, ici un plugin iOS qui ne livre aucune source lisible : vérifie-le avec un vrai build.
- **material_ui** résume en une ligne les imports de ton app et liste les paquets qui importent encore Material depuis le SDK, avec la version qui corrige quand il y en a une.
- **Problems** liste les paquets que FlutterReady n'a pas pu lire. En général, `flutter pub get` règle ça.

### Les notes

```
 Notes
  · 1 package used only by dev dependencies (tests, tooling) was skipped; --include-dev shows it.
  · Static analysis only: native libraries from Maven/CocoaPods dependencies and runtime behaviour
    are not checked. Confirm with `ready verify-build`.
```

Les paquets utilisés seulement par tes tests ne partent pas dans ton app, donc ils sont mis de côté. Pareil pour les paquets qui viennent avec le SDK Flutter à une version fixée. `--include-dev` montre les deux. La [FAQ](#7-questions-fréquentes-et-dépannage) explique ces notes.

### Options d'affichage

- `ready scan --all` montre aussi les paquets 100 % Dart qui n'ont rien à signaler.
- `ready scan --verbose` montre tous les résultats, « prêt » compris, avec jusqu'à dix lignes de preuve.
- `--no-color` ou `NO_COLOR=1` coupe les couleurs. Une sortie écrite dans un fichier ou envoyée dans un pipe n'a jamais de couleurs.
- `--ascii` remplace les symboles par `[OK] [!!] [XX] [?] -`, pour les terminaux qui ne savent pas les afficher.

## 3. Lire le plan étape par étape

Le plan est à la fin de `ready scan`. Pour n'afficher que le plan :

```sh
ready plan --online
```

Les étapes arrivent toujours dans cet ordre :

1. **Flutter** : avoir un Flutter assez récent.
2. **Packages** : une seule étape qui met à jour tous les paquets dont une version plus récente corrige quelque chose.
3. **Outils de build Android** (avec l'étiquette `[AGP9]`) : passer l'app aux versions d'AGP, de Gradle et du plugin Gradle Kotlin dont Flutter 3.50 a besoin. Elle passe avant les autres étapes Android, parce que Flutter 3.50 refuse de compiler en dessous de ces versions, et ces étapes finissent par un build.
4. **16KB** : les pages de 16 Ko, la première migration à cause de l'échéance Google Play.
5. **AGP9** : le Kotlin intégré.
6. **SwiftPM** : Swift Package Manager.
7. **UIScene** : le cycle de vie des apps iOS qu'exige Xcode 27.
8. **material_ui** : en dernier, parce que les bibliothèques du SDK compilent encore.

Une étape n'apparaît que quand elle sert : par exemple, une app qui respecte déjà les minimums Android de Flutter 3.50 n'a pas d'étape pour les outils de build Android.

Une étape est **bloquante** quand elle doit être faite avant d'activer la migration. Fais les étapes dans l'ordre. Après chaque étape, relance `ready scan` : le plan se met à jour tout seul.

### Étape « Flutter »

```
   1  [Flutter]      Check that Flutter is 3.50.2 or later
                     $ flutter --version
                     The installed Flutter version could not be read (run `flutter pub get` so
                     .dart_tool/package_config.json points at the SDK). Releases this plan relies
                     on: 3.44 (AGP 9 with android.builtInKotlin=false, Swift Package Manager by
                     default); 3.47 (android.builtInKotlin=true, material_ui / cupertino_ui 1.0);
                     3.50 (needs AGP 9.1.1+ and Gradle 9.3.1+, in-SDK Material/Cupertino
                     deprecated); 3.50.2 (flutter gen-l10n generates material_ui / cupertino_ui
                     delegates; 3.50.0 and 3.50.1 still use the deprecated ones).
```

Quand FlutterReady arrive à lire ta version de Flutter installée et qu'elle est plus ancienne que 3.50.2, l'étape dit « Upgrade Flutter to 3.50.2 or later » et donne `flutter upgrade`. Quand il n'arrive pas à la lire (ici, l'app d'exemple n'a pas de dossier `.dart_tool`), il te demande de vérifier avec `flutter --version`. Si ton Flutter est déjà en 3.50.2 ou plus, il n'y a pas d'étape Flutter. Le détail dit de quelle version de Flutter chaque étape suivante a besoin.

### Étape « Packages »

```
   2  [Packages]     Upgrade 1 package to versions that fix their findings
                     $ flutter pub upgrade --major-versions --dry-run camera_legacy
                     $ flutter pub upgrade --major-versions camera_legacy
                     camera_legacy  0.10.5+9 → 0.11.2  fixes AGP9, SwiftPM
                     A new major version can change APIs: read the changelogs and run your tests.
                     Run the dry run first: it changes nothing and names any constraint that blocks
                     the upgrade.
```

Une ligne par paquet : sa version actuelle, la version qui corrige, et les migrations corrigées. Un paquet transitif affiche aussi `via`, la dépendance directe de ton app qui l'amène.

Fais-le dans cet ordre :

1. **Lance d'abord la commande `--dry-run`.** Elle ne change rien. Elle montre si pub trouve des versions compatibles entre elles. Un vrai lancement qui échoue peut laisser `pubspec.yaml` réécrit : le dry run est donc le premier essai sans risque.
2. **Si le dry run échoue**, pub nomme le paquet qui gêne. Le plan liste les paquets que ton `pubspec.yaml` fixe à une version exacte (par exemple `pdf: 3.12.0`), la cause la plus courante. Ajoute le paquet nommé par pub aux deux commandes, puis réessaie.
3. **Lance la vraie commande** (la même sans `--dry-run`).
4. **Les paquets transitifs** ont droit à un simple `flutter pub upgrade <nom>`. Ils ne peuvent bouger que dans la plage autorisée par leur parent. Si l'un d'eux n'atteint pas la version, mets à jour son parent `via`.
5. **Lis les changelogs** des nouvelles versions majeures, puis lance `flutter analyze` et tes tests.

### Étape « Outils de build Android »

```
   3  [AGP9]         Move the app to AGP 9.3.1, Gradle 9.5.0, Kotlin Gradle Plugin 2.4.20 (required
                     by Flutter 3.50)
                     $ flutter build apk --debug
                     Flutter 3.50 refuses to build below AGP 9.1.1 and Gradle 9.3.1. AGP 9.3.1 needs
                     Gradle 9.5 or later. Below Kotlin Gradle Plugin 2.4.10, Gradle raises the
                     version to 2.4.10 and Flutter logs a warning; only a strict constraint fails.
                     These are the versions of Flutter 3.50's template. Set in
                     android/settings.gradle.kts, id("com.android.application") version "9.3.1"
                     apply false; in android/gradle/wrapper/gradle-wrapper.properties, a
                     distributionUrl ending in gradle-9.5.0-all.zip; in android/settings.gradle.kts,
                     id("org.jetbrains.kotlin.android") version "2.4.20" apply false (in a Groovy
                     settings.gradle, the same line without parentheses). Keep
                     android.builtInKotlin=false and android.newDsl=false in
                     android/gradle.properties (the Flutter tool adds them) while plugins migrate.
```

Cette étape vient juste après la mise à jour des paquets, et avant toutes les étapes 16KB. Flutter 3.50 arrête le build en dessous d'AGP 9.1.1 et de Gradle 9.3.1 : sans elle, les builds de vérification des étapes suivantes ne pourraient pas tourner. Elle fait aussi passer l'app bien au-delà d'AGP 8.5.1, la version dont les pages de 16 Ko ont besoin.

Le titre ne nomme que les outils à changer, et le détail donne une raison pour chacun :

- **AGP** en dessous de 9.1.1 (ou AGP 10, que Flutter 3.50 ne supporte pas encore) : Flutter 3.50 refuse de compiler.
- **Gradle** en dessous de 9.3.1 : Flutter 3.50 refuse de compiler. Gradle monte aussi quand AGP passe en 9.3.1, qui a besoin de Gradle 9.5 ou plus.
- **Plugin Gradle Kotlin** en dessous de 2.4.10 : Gradle le remonte en 2.4.10 et Flutter affiche un avertissement ; seule une contrainte de version stricte en dessous de 2.4.10 échoue.

Les versions cibles sont celles du modèle de Flutter 3.50 : AGP 9.3.1, Gradle 9.5.0 et plugin Gradle Kotlin 2.4.20. Le détail donne les lignes en Kotlin DSL (`settings.gradle.kts`) ; dans un `settings.gradle` en Groovy, écris la même ligne sans les parenthèses. Quand seul le plugin Gradle Kotlin est trop ancien, le titre dit « recommended by Flutter 3.50 » au lieu de « required », et l'étape n'est pas bloquante. Une fois `android.builtInKotlin=true` en place, FlutterReady ne signale plus la version du plugin Gradle Kotlin.

### Les minimums Android de Flutter 3.50, pas à pas

Flutter 3.50 vérifie tes outils de build Android avant de compiler. En dessous de ces versions, le build s'arrête avec une erreur. `flutter upgrade` et `flutter build` ne modifient pas ces fichiers à ta place.

| Outil | Le build échoue en dessous de | Modèle de Flutter 3.50 | Règle FlutterReady |
|---|---|---|---|
| Android Gradle Plugin (AGP) | 9.1.1 | 9.3.1 | `APP-AGP-BELOW-FLUTTER-MIN` (blocage) |
| Gradle | 9.3.1 | 9.5.0 | `APP-GRADLE-BELOW-FLUTTER-MIN` (blocage) |
| Kotlin Gradle Plugin (KGP), quand ton app l'applique | 2.4.10 | 2.4.20 | `APP-KGP-BELOW-FLUTTER-MIN` (avertissement : Gradle remonte tout seul une version plus basse, seule une contrainte de version stricte échoue ; plus signalé une fois `android.builtInKotlin=true`) |
| AGP 10 ou plus | pas supporté | | `APP-AGP-10-UNSUPPORTED` (blocage) |

1. Ouvre `android/settings.gradle.kts` (ou `android/settings.gradle`). Dans le bloc `plugins { }`, mets la ligne d'AGP à :

   ```kotlin
   id("com.android.application") version "9.3.1" apply false
   ```

   Dans un `settings.gradle` en Groovy, la même ligne s'écrit `id "com.android.application" version "9.3.1" apply false`.
2. Dans le même bloc, s'il y a une ligne Kotlin, mets-la à :

   ```kotlin
   id("org.jetbrains.kotlin.android") version "2.4.20" apply false
   ```

   Quand le Kotlin intégré est activé et qu'aucun module n'applique `kotlin-android`, tu peux supprimer cette ligne.
3. Ouvre `android/gradle/wrapper/gradle-wrapper.properties` et mets :

   ```properties
   distributionUrl=https\://services.gradle.org/distributions/gradle-9.5.0-all.zip
   ```

   Garde le `\:` tel quel. AGP 9.3.1 demande Gradle 9.5.0 ou plus.
4. Laisse `android.builtInKotlin=false` et `android.newDsl=false` dans `android/gradle.properties` jusqu'à ce que tous les plugins soient prêts.
5. Vérifie ton Java : Gradle 9 demande Java 17 ou plus. `flutter doctor -v` affiche le Java qu'utilise Flutter.
6. Compile, puis relance le scan :

   ```sh
   flutter build apk --debug
   ready scan
   ```

Si ton app est en AGP 10, reviens en 9.3.1 : Flutter 3.50 ne le supporte pas encore. Page officielle (en anglais) : <https://docs.flutter.dev/release/breaking-changes/android-build-tool-minimum-versions>.

### Étapes « 16KB »

```
   4  [16KB]         1 package bundling native libraries not aligned to 16 KB has no ready version
                     yet
                     scanner_sdk
   5  [16KB]         Check the release build for 16 KB alignment
                     $ flutter build apk --release
                     $ zipalign -c -P 16 -v 4 build/app/outputs/flutter-apk/app-release.apk
```

Les nouveaux appareils Android peuvent utiliser des pages mémoire de 16 Ko. Les bibliothèques natives (fichiers `.so`) doivent être compilées pour ça. FlutterReady ouvre chaque bibliothèque 64 bits livrée par un plugin, y compris dans les fichiers `.aar`, et vérifie son alignement. Il signale aussi le code natif compilé avec un NDK plus ancien que r28, et les apps sur un AGP plus ancien que 8.5.1. Quand l'app est aussi sous le minimum d'AGP de Flutter 3.50, comme ici, l'étape des outils de build Android (l'étape 3) la fait déjà passer bien au-delà de 8.5.1 : le plan n'a donc pas d'étape 16KB à part pour AGP. Les bibliothèques que Gradle télécharge depuis Maven pendant le build sont invisibles pour un scan statique : la dernière étape vérifie donc le vrai APK de release avec `zipalign`.

### Étapes « AGP9 »

```
   6  [AGP9]         1 package blocking built-in Kotlin (kotlin-android, missing namespace or
                     removed plugins): check for a newer version
                     old_vibration
   7  [AGP9]         Turn on built-in Kotlin and remove kotlin-android from the app
                     $ flutter build apk --debug
```

AGP 9 compile Kotlin lui-même (le « Kotlin intégré »). Les plugins doivent arrêter d'appliquer le plugin Gradle Kotlin séparé (`kotlin-android`). Le chemin se fait en deux temps :

- **D'abord, les versions qu'exige Flutter 3.50** (étape 3, avant les étapes 16KB) : AGP 9.3.1 et Gradle 9.5.0, avec le Kotlin intégré encore désactivé. L'outil Flutter ajoute `android.builtInKotlin=false` dans `gradle.properties` pour toi. Garde-le pendant que les plugins migrent. Les lignes exactes à changer sont dans [Les minimums Android de Flutter 3.50, pas à pas](#les-minimums-android-de-flutter-350-pas-à-pas).
- **Ensuite, avec Flutter 3.47 et plus :** mets `android.builtInKotlin=true` dans `android/gradle.properties`, mais seulement quand il ne reste aucun blocage dans les plugins. Un seul plugin non migré casse tout le build.

Le module de ton app compte aussi, mais il passe en dernier. L'étape 7 enlève `kotlin-android` de `android/app/build.gradle(.kts)` et remplace `android { kotlinOptions { ... } }` par `kotlin { compilerOptions { ... } }`, dans le même changement que `android.builtInKotlin=true`. Tant que le Kotlin intégré est désactivé, le code Kotlin de l'app (`MainActivity.kt`) a encore besoin du plugin Gradle Kotlin : si tu enlèves `kotlin-android` plus tôt, ce code ne compile plus. Les plugins qui appliquent le plugin Gradle Kotlin seulement quand le Kotlin intégré est désactivé suivent la configuration recommandée : ils sont signalés comme prêts.

### Étapes « SwiftPM »

```
   8  [SwiftPM]      Raise the iOS deployment target to 14.0
                     old_vibration, share_modern
   9  [SwiftPM]      1 package not ready for Swift Package Manager has no ready version yet
                     scanner_sdk
  10  [SwiftPM]      Build iOS with Swift Package Manager
                     $ flutter config --enable-swift-package-manager
                     $ flutter build ios --no-codesign --debug
```

Un plugin supporte SwiftPM quand il a un `Package.swift` dans `ios/<nom_du_plugin>/`, `macos/<nom_du_plugin>/` ou `darwin/<nom_du_plugin>/`. Sans lui, le plugin ne marche que par CocoaPods. Avec SwiftPM, un plugin qui demande iOS 14 ne compile pas dans une app qui vise iOS 12 : le plan te dit donc quand relever ta version iOS minimale.

### Étapes « UIScene »

L'app d'exemple n'a pas de dossier `ios/Runner`, donc son plan n'a pas d'étape UIScene. Sur une app dont le `AppDelegate.swift` crée un method channel à partir de `window?.rootViewController`, comme l'app de test de la branche `test-app`, les étapes UIScene ressemblent à ceci (les étapes 11 et 14 du plan de l'app de test, sans ses étapes de plugins ; les numéros dépendent de l'app) :

```
  11  [UIScene]      Migrate the AppDelegate to UIScene by hand
                     Flutter does not migrate a customized AppDelegate. Conform it to
                     FlutterImplicitEngineDelegate, move GeneratedPluginRegistrant.register into
                     didInitializeImplicitFlutterEngine(_ engineBridge:) with
                     engineBridge.pluginRegistry, create method channels and platform views there
                     with engineBridge.applicationRegistrar.messenger(), and add
                     UIApplicationSceneManifest (UISceneDelegateClassName FlutterSceneDelegate) to
                     ios/Runner/Info.plist. Required by Xcode 27. Remove the
                     window?.rootViewController reads: they crash under UIScene.
  ...
  14  [UIScene]      Test the iOS app with UIScene
                     $ flutter run -d ios
                     Check deep links, home-screen shortcuts, notifications and background tasks:
                     static analysis cannot see every lifecycle use.
```

### UIScene (iOS), pas à pas

**Ce que c'est.** UIScene, c'est la façon dont iOS lance une app et lui envoie des événements : un lien ouvert, un raccourci de l'écran d'accueil, l'app qui revient au premier plan. Il remplace l'ancien cycle de vie « app delegate », où tout passait par `AppDelegate`.

**Pourquoi maintenant.** À partir de Xcode 27 (SDK iOS 27), Apple impose UIScene aux apps UIKit. Une app Flutter compilée avec Xcode 27 qui n'est pas passée à UIScene ne démarre pas. Flutter supporte UIScene depuis 3.38 et l'active par défaut depuis 3.41.

**Comment lire les résultats.** La première ligne du tableau, c'est ton app :

- `APP-UISCENE-AUTO` (avertissement) : ton `AppDelegate` est le modèle Flutter sans modification. Flutter le migre pour toi.
- `APP-UISCENE-MANUAL` (blocage) : ton `AppDelegate` contient ton propre code (un method channel, l'initialisation d'un SDK). Flutter n'y touche pas, donc tu le migres à la main.
- `APP-UISCENE-ROOT-VIEW-CONTROLLER` (blocage) : ton `AppDelegate` lit `window?.rootViewController`. Avec UIScene, il n'existe pas encore au lancement, donc `as! FlutterViewController` peut faire planter l'app au lancement.
- `APP-UISCENE-DISABLED` (avertissement) : UIScene est désactivé exprès. Ça passe un moment, pas avec Xcode 27.
- `APP-UISCENE-READY` : rien à faire.

Les autres lignes sont les plugins :

- `UISCENE-APP-DELEGATE-ONLY` (blocage) : le plugin écoute les événements de l'app delegate (liens, raccourcis, retour au premier plan), ou lit les options de lancement dans `didFinishLaunchingWithOptions`, et n'ajoute pas de scene delegate. Avec UIScene, ces événements ne lui arrivent jamais, et les options de lancement sont vides (nil).
- `UISCENE-DELEGATE-WINDOW` (blocage) : le plugin lit la `window` de l'app delegate, qui est vide (nil) avec UIScene.
- `UISCENE-LAUNCH-API` (avertissement) : le plugin prépare dans son propre code de lancement quelque chose qui doit être prêt avant la fin du lancement (tâches en arrière-plan, notifications, livraison HealthKit en arrière-plan), et avec UIScene ce code passe trop tard. Appelle son initialisation depuis ton `AppDelegate`.
- `UISCENE-DEPRECATED-WINDOW-API` (avertissement) : d'anciennes API à fenêtre unique. Rien ne casse aujourd'hui.
- `UISCENE-NO-SOURCES` (inconnu) : aucune source Swift ou Objective-C lisible, par exemple un framework binaire. Teste le plugin à la main.
- `UISCENE-SCENE-DELEGATE` et `UISCENE-READY` : prêt.

**Si ton AppDelegate n'est pas modifié (`APP-UISCENE-AUTO`).**

1. Utilise Flutter 3.41 ou plus (`flutter --version`).
2. Lance `flutter build ios --no-codesign` (ou `flutter run`).
3. Cherche `Finished migration to UIScene lifecycle` dans la sortie.
4. Commite les fichiers modifiés `ios/Runner/AppDelegate.swift` et `ios/Runner/Info.plist`.
5. Relance `ready scan` : l'app affiche `APP-UISCENE-READY`.

**Si ton AppDelegate est personnalisé (`APP-UISCENE-MANUAL`).**

1. Ouvre `ios/Runner/AppDelegate.swift` et ajoute `FlutterImplicitEngineDelegate` à la classe :

   ```swift
   @objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
   ```

2. Déplace `GeneratedPluginRegistrant.register(...)` hors de `application(_:didFinishLaunchingWithOptions:)`, dans cette nouvelle méthode. Crée aussi tes method channels ici, avec `engineBridge.applicationRegistrar.messenger()` :

   ```swift
   func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
     GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
   
     let batteryChannel = FlutterMethodChannel(
       name: "samples.flutter.dev/battery",
       binaryMessenger: engineBridge.applicationRegistrar.messenger()
     )
   }
   ```

3. Supprime toutes les lectures de `window?.rootViewController` dans `didFinishLaunchingWithOptions`. `APP-UISCENE-ROOT-VIEW-CONTROLLER` donne le fichier et la ligne.
4. Ouvre `ios/Runner/Info.plist` et ajoute le manifeste de scènes dans le `<dict>` principal :

   ```xml
   <key>UIApplicationSceneManifest</key>
   <dict>
     <key>UIApplicationSupportsMultipleScenes</key>
     <false/>
     <key>UISceneConfigurations</key>
     <dict>
       <key>UIWindowSceneSessionRoleApplication</key>
       <array>
         <dict>
           <key>UISceneClassName</key>
           <string>UIWindowScene</string>
           <key>UISceneDelegateClassName</key>
           <string>FlutterSceneDelegate</string>
           <key>UISceneConfigurationName</key>
           <string>flutter</string>
           <key>UISceneStoryboardFile</key>
           <string>Main</string>
         </dict>
       </array>
     </dict>
   </dict>
   ```

5. Lance l'app avec `flutter run -d ios` et teste les liens profonds, les raccourcis de l'écran d'accueil, les notifications et les tâches en arrière-plan.
6. Relance `ready scan` : l'app affiche `APP-UISCENE-READY`.

La version Objective-C et les événements de scène sont sur [la page officielle](https://docs.flutter.dev/release/breaking-changes/uiscenedelegate) (en anglais).

**Si un plugin ne connaît que l'app delegate (`UISCENE-APP-DELEGATE-ONLY` ou `UISCENE-DELEGATE-WINDOW`).**

1. Lance `ready scan --online`. Si une version plus récente ajoute un scene delegate, l'étape Packages la met à jour.
2. S'il n'y en a pas, ouvre un ticket sur le plugin avec le lien du guide qu'affiche `ready explain UISCENE-APP-DELEGATE-ONLY`.
3. Ou remplace-le par un plugin prêt. Vérifie-le d'abord avec `ready check <nom>`.
4. En dernier recours, forke-le (voir [Corriger un blocage](#4-corriger-un-blocage)) : fais adopter `FlutterSceneLifeCycleDelegate` au plugin, appelle `registrar.addSceneDelegate(instance)` à côté de `addApplicationDelegate`, et implémente les méthodes de scène que liste `ready explain`.

Pour `UISCENE-LAUNCH-API`, appelle l'initialisation du plugin depuis `application(_:didFinishLaunchingWithOptions:)` dans ton `AppDelegate`, avant le `return`, comme l'explique le README du plugin. Par exemple, workmanager_apple demande `WorkmanagerPlugin.registerLaunchHandlers()`.

**Pour désactiver UIScene un moment,** mets un tiret bas devant la clé du manifeste de scènes dans `Info.plist` (`_UIApplicationSceneManifest`). Pour masquer l'avertissement de migration de Flutter, ajoute `enable-uiscene-migration: false` sous `flutter: config:` dans `pubspec.yaml`. FlutterReady signale alors `APP-UISCENE-DISABLED`. Annule les deux avant de compiler avec Xcode 27.

### Étapes « material_ui »

```
  11  [material_ui]  1 package still importing the in-SDK Material/Cupertino libraries: check for a
                     newer version
                     fancy_widgets
  12  [material_ui]  Migrate the app's imports to material_ui / cupertino_ui
                     $ flutter pub add material_ui
                     $ flutter pub add cupertino_ui   # if you use Cupertino
                     $ dart fix --apply --code=migrate_design_widgets
                     $ flutter analyze
```

`package:flutter/material.dart` et `package:flutter/cupertino.dart` sont dépréciés au profit de `package:material_ui/material_ui.dart` et `package:cupertino_ui/cupertino_ui.dart`. Ils compilent encore, donc ce sont des avertissements. Trois choses à savoir :

- `dart fix` réécrit tes lignes `import`, mais pas tes lignes `export`. Change celles-là à la main.
- Si `flutter analyze` signale ensuite `ambiguous_import` pour `GlobalMaterialLocalizations`, importe `flutter_localizations` avec `show GlobalWidgetsLocalizations` et prends les deux autres dans material_ui / cupertino_ui.
- Si une dépendance n'a pas encore migré, le plan te dit d'envelopper l'app dans `MaterialUiCompatibilityBridge` (et `CupertinoUiCompatibilityBridge`) en attendant.

## 4. Corriger un blocage

Pour un plugin qui bloque une migration, tu as quatre options, de la meilleure à la moins bonne.

**1. Le mettre à jour.** `ready scan --online` te dit quand une version plus récente est prête, et l'étape Packages donne les commandes (voir [l'étape « Packages »](#étape--packages-)). Lis le changelog du plugin : une version majeure peut changer son API.

**2. Attendre, ou demander au mainteneur.** Ouvre un ticket sur le dépôt du plugin avec le lien du guide officiel de la règle. `ready explain <RÈGLE>` affiche ce lien.

**3. Le remplacer** par un autre plugin qui est prêt. Avant de l'ajouter, vérifie-le :

```sh
ready check camera_android            # dernière version sur pub.dev
ready check camera_android@0.6.10     # une version précise
```

**4. Le forker.** C'est le dernier recours, pour un plugin dont tu as besoin tout de suite.

1. Forke le dépôt du plugin sur GitHub.
2. Applique le correctif décrit par `ready explain <RÈGLE>`. Pour `AGP9-KGP-APPLIED`, ça veut dire enlever `kotlin-android` et remplacer `android { kotlinOptions { ... } }` par un bloc `kotlin { compilerOptions { ... } }` au premier niveau. Suis le guide officiel dont la règle donne le lien.
3. Fais pointer ton app vers le fork avec `dependency_overrides` dans `pubspec.yaml` :

   ```yaml
   dependency_overrides:
     old_vibration:
       git:
         url: https://github.com/ton-compte/old_vibration.git
         ref: built-in-kotlin    # la branche ou le tag avec ton correctif
   ```

   Si le plugin est dans un sous-dossier d'un dépôt plus grand, ajoute `path: packages/old_vibration` sous `git:`.
4. Lance `flutter pub get`, puis `ready scan`. Le paquet apparaît maintenant comme `direct_overridden` dans le rapport JSON, et son blocage doit avoir disparu.
5. Propose le correctif en pull request à l'auteur, pour pouvoir abandonner le fork plus tard.

**Ne modifie jamais les fichiers du cache pub.** Ils sont partagés par tous tes projets, écrasés par `flutter pub get`, et invisibles pour tes collègues.

## 5. Vérifier avec un vrai build

Un scan statique ne voit pas tout, par exemple les bibliothèques natives que Gradle télécharge depuis Maven. Une fois le plan terminé, lance un vrai build :

```sh
ready verify-build --platform android
ready verify-build --platform ios      # seulement sur macOS avec Xcode
```

FlutterReady lance `flutter build apk --debug` (ou `flutter build ios --no-codesign --debug`) dans ton app, affiche les dernières lignes de sortie et termine par une ligne de verdict, par exemple :

```
 ● BUILD OK  flutter build apk --debug · 94 s
```

Si le build échoue, le verdict est `✖ BUILD FAILED` avec le code de sortie, et une section **Matched rules** nomme la règle FlutterReady qui correspond à l'erreur (par exemple `AGP9-NAMESPACE-MISSING` pour « Namespace not specified »). Lance `ready explain` dessus, corrige la cause, puis relance le build.

- Le code de sortie vaut `0` quand le build passe et `1` quand il échoue.
- Le build s'arrête après 30 minutes par défaut. Change ça avec `--timeout-mins 60`.
- Il utilise le `flutter` de ton `PATH`, ou celui de la variable d'environnement `FLUTTER_BIN`.
- `--format json` donne le résultat en JSON, pour des scripts.
- Il n'écrit que les sorties de build, dans le dossier `build/` de ton app.

## 6. L'intégrer à la CI

Ajoute ce fichier dans le dépôt de ton app, sous `.github/workflows/flutterready.yml` :

```yaml
name: FlutterReady
on:
  pull_request:
  push:
    branches: [main]

jobs:
  flutterready:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v5
      - uses: subosito/flutter-action@v2
        with:
          channel: stable
      - run: flutter pub get
      - name: Install FlutterReady
        run: |
          curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - name: Check the 2026-2027 migrations
        run: ready scan --fail-on blocker --format markdown >> "$GITHUB_STEP_SUMMARY"
```

Ce que ça fait :

- `flutter pub get` remplit `pubspec.lock` et le cache pub, dont le scan a besoin.
- La ligne d'installation met `ready` dans `~/.local/bin`, et la ligne `GITHUB_PATH` le rend disponible pour les étapes suivantes.
- Le scan écrit un rapport Markdown dans la page de résumé du job et fait échouer le job tant qu'il reste un blocage.

Conseils :

- **Commence par un simple rapport.** La plupart des apps ont des blocages aujourd'hui. Mets `--fail-on never` au début, puis passe à `--fail-on blocker` une fois ton app propre, pour qu'aucun nouveau blocage ne revienne.
- **Fixe la version** pour des builds reproductibles : `curl -fsSL .../install.sh | FLUTTERREADY_VERSION=v0.5.0 sh`.
- **Ajoute `--online`** pour savoir aussi quelle mise à jour corrige chaque blocage. Ça contacte pub.dev.
- Autres formats : `--format json -o report.json` pour des scripts, `--format markdown -o report.md` pour un commentaire de pull request.

| Code de sortie | Ce que ça veut dire |
|---|---|
| `0` | Succès. |
| `1` | Le niveau de `--fail-on` est atteint (`warning` ou `blocker`), en comptant ton app et chaque paquet. |
| `2` | Erreur, par exemple pas de `pubspec.lock`. |

## 7. Questions fréquentes et dépannage

**`` error: no pubspec.lock found: run `flutter pub get` first ``** Lance `flutter pub get` dans le dossier de l'app. Lance aussi le scan dans le dossier de l'app, pas à la racine d'un monorepo (ou donne le chemin : `ready scan apps/mon_app`). Les workspaces pub sont supportés : le fichier est cherché jusqu'à quatre dossiers au-dessus de l'app. Voir [Scanner une app d'un monorepo ou d'un workspace pub](#scanner-une-app-dun-monorepo-ou-dun-workspace-pub).

**`` not found locally: run `flutter pub get` first `` sous Problems.** Le paquet est dans `pubspec.lock` mais pas dans ton cache pub. Lance `flutter pub get`. Si tu utilises un cache personnalisé, définis `PUB_CACHE` ou passe `--pub-cache <dossier>`.

**`ready: command not found` (ou « n'est pas reconnu » sous Windows).** Ouvre un nouveau terminal. Si ça ne marche toujours pas, le dossier d'installation n'est pas dans ton `PATH` : voir [la page d'installation](../install.md).

**Derrière un proxy d'entreprise.** Seuls `--online`, `--index <URL https>`, `check` et `index build` utilisent le réseau. Définis `HTTPS_PROXY` (par exemple `HTTPS_PROXY=http://proxy.example.com:8080`). Si ton proxy re-signe le TLS, fais pointer `FLUTTERREADY_CA_FILE` (ou `SSL_CERT_FILE`) vers le certificat de l'autorité de ton entreprise, au format PEM. L'installation derrière un proxy est expliquée sur [la page d'installation](../install.md).

**Des caractères bizarres ou pas de couleurs dans Windows PowerShell.** Windows Terminal affiche les symboles et les couleurs. Dans une console plus ancienne, ou si les symboles s'affichent mal, ajoute `--ascii` : la sortie utilise alors `[OK] [!!] [XX] [?] -`. `--no-color` ou `NO_COLOR=1` coupe les couleurs.

**C'est quoi `NO_COLOR` ?** Une convention répandue : quand la variable d'environnement `NO_COLOR` est définie, les programmes n'affichent pas de couleurs. FlutterReady la respecte. Une sortie écrite dans un fichier avec `-o`, ou envoyée à un autre programme, n'a jamais de couleurs.

**Une note dit que des paquets « come with the Flutter SDK and were left out ».** Certains paquets n'arrivent que par les paquets de Flutter lui-même, par exemple `leak_tracker_flutter_testing` par `flutter_test`. Le SDK Flutter fixe leurs versions : tu ne peux pas les mettre à jour toi-même, et la mise à jour de Flutter le fait pour toi. En JSON, leur type de dépendance est `with_flutter`. La note nomme ceux qui ont des alertes. `--include-dev` les liste.

**Une note dit que des paquets sont « used only by dev dependencies ».** Ils ne servent qu'à tes tests ou à tes outils, donc ils ne partent pas dans ton app (type de dépendance `dev_only`). `--include-dev` les scanne.

**Un plugin affiche `SPM-NO-FLUTTERFRAMEWORK`.** C'est une information, avec le statut prêt. Le modèle actuel des plugins déclare une dépendance `FlutterFramework` dans `Package.swift`, mais une app compile sans. Flutter ne prévient que l'auteur du plugin. Ne mets pas à jour et ne forke pas un plugin juste pour ça.

**Un plugin affiche `?` dans la colonne UIScene (`UISCENE-NO-SOURCES`).** Il déclare du code iOS mais ne livre aucune source Swift ou Objective-C lisible, souvent un framework binaire. FlutterReady ne peut pas le lire. Regarde dans le README du plugin s'il supporte UIScene, puis teste ses fonctions avec `flutter run -d ios`.

**Un plugin est bloquant, mais mon build marche.** C'est normal pour AGP 9 aujourd'hui : Flutter laisse le Kotlin intégré désactivé pendant la migration. Le blocage veut dire que le build cassera quand le Kotlin intégré sera activé. Si tu penses qu'un résultat est faux, prépare un ticket avec `ready report` (voir [Signaler un résultat faux](#signaler-un-résultat-faux-ou-nous-aider-à-tester)).

**FlutterReady envoie-t-il mon code quelque part ?** Non. `ready scan` lit les fichiers sur ta machine. Seuls `--online`, `--index <URL https>`, `check` et `index build` utilisent le réseau, et ils ne téléchargent que des paquets publics et des fichiers d'index.

**Est-ce rapide sur une grosse app ?** Oui. Scanner 359 vrais plugins (1,5 Go de sources) prend environ 0,07 seconde, car FlutterReady ne lit que les dossiers utiles et utilise tous les cœurs du processeur.

**Mon agent IA peut-il faire tout ça ?** Oui. Branche le serveur MCP (`claude mcp add flutterready -- ready mcp` pour Claude Code) et demande *« Migre cette app avec FlutterReady. »* La configuration pour chaque agent est dans [docs/agents.md](../agents.md) (en anglais).

## 8. Référence

### Commandes

| Commande | Ce qu'elle fait |
|---|---|
| `ready scan [DOSSIER]` | Scanne une app. Options : `--online`, `--index <fichier ou URL https>`, `--include-dev`, `--all`, `--verbose`, `--format text\|json\|markdown`, `--fail-on never\|warning\|blocker`, `--pub-cache <dossier>`, `-o <fichier>`. |
| `ready plan [DOSSIER]` | Affiche seulement le plan ordonné. Mêmes options que `scan`. Avec `--format json`, donne la liste des étapes. |
| `ready explain [RÈGLE]` | Explique une règle, ou liste toutes les règles. `--markdown` affiche la référence complète. |
| `ready check NOM[@VERSION]` | Analyse un paquet publié sur pub.dev. `--format json` pour des scripts. |
| `ready verify-build [DOSSIER]` | Lance un vrai build. Options : `--platform android\|ios`, `--timeout-mins N`, `--format json`. |
| `ready badge NOM` | Affiche le badge README d'un plugin, prêt à coller. Options : `--format text\|markdown\|html\|json`, `--index-url <URL https>` (pour un fork qui publie son propre index). |
| `ready report` | Prépare un ticket GitHub sur un résultat faux, un plantage, un problème manqué ou une idée, avec un lien qui remplit le formulaire. N'envoie rien. Options : `--kind bug\|false-positive\|missed\|suggestion` (obligatoire), `--summary` (obligatoire), `--rule`, `--package`, `--package-version`, `--details`, `--expected`, `--actual`, `--by agent\|person`, `--format text\|markdown\|json\|url`. |
| `ready index build` | Construit l'index statique. Options : `--top N`, `--packages a,b,c`, `--extra-packages FICHIER`, `--site-url <URL https>`, `--out DOSSIER`, `--jobs N`. |
| `ready mcp` | Lance le serveur MCP sur stdio, pour les agents IA. |

`--no-color` et `--ascii` marchent avec toutes les commandes. `DOSSIER` vaut par défaut le dossier courant.

### Variables d'environnement

| Variable | Ce qu'elle fait |
|---|---|
| `PUB_CACHE` | Emplacement du cache pub (comme `--pub-cache`). |
| `FLUTTERREADY_CACHE` | Où sont gardées les analyses des paquets pub.dev. |
| `FLUTTER_BIN` | Exécutable Flutter pour `verify-build`. |
| `FLUTTER_ROOT` | Dossier du SDK Flutter, pour lire la version installée quand ni `.dart_tool/package_config.json` ni `android/local.properties` ne l'indiquent. |
| `HTTPS_PROXY` | Proxy pour l'accès réseau. |
| `FLUTTERREADY_CA_FILE`, `SSL_CERT_FILE` | Autorité de certification en plus (PEM), pour les proxys qui re-signent le TLS. |
| `NO_COLOR` | Coupe les couleurs. |

### Vérifier un paquet avant de l'ajouter

`ready check <nom>` télécharge l'archive du paquet depuis pub.dev, vérifie son empreinte SHA-256 et l'analyse en mémoire. Rien n'est écrit dans ton projet.

```sh
ready check camera_android                 # dernière version sur pub.dev
ready check camera_android@0.6.10          # une version précise
ready check camera_android --format json   # pour des scripts
```

Il faut un accès réseau à pub.dev. L'analyse est gardée en cache : la même version n'est pas téléchargée deux fois.

### Scanner une app d'un monorepo ou d'un workspace pub

Scanne le dossier de l'app elle-même, celui qui contient son `pubspec.yaml`, pas la racine du dépôt :

```sh
cd ~/code/mon_monorepo/apps/mon_app
flutter pub get
cd ~/code/mon_monorepo
ready scan apps/mon_app --online
```

- Le chemin est facultatif : `ready scan` tout seul scanne le dossier courant.
- FlutterReady cherche `pubspec.lock` et `.dart_tool/package_config.json` dans le dossier de l'app et jusqu'à quatre dossiers au-dessus. Dans un workspace pub, ces deux fichiers sont à la racine du workspace, et ils sont trouvés.
- Plusieurs apps ? Scanne-les une par une : `ready scan apps/boutique`, puis `ready scan apps/admin`. Chacune a son propre plan.

### Obtenir le résultat en JSON

Chaque commande qui affiche un résultat accepte `--format json` :

```sh
ready scan --online --format json -o report.json   # le rapport complet, dans un fichier
ready plan --online --format json                  # seulement la liste des étapes du plan
ready check camera_android --format json           # un paquet pub.dev
ready verify-build --platform android --format json
ready badge ton_plugin --format json               # toutes les URL du badge
```

- `-o <fichier>` écrit le rapport dans un fichier (`scan` et `plan`). Sans lui, le rapport va sur la sortie standard et les erreurs sur la sortie d'erreur.
- `--format markdown` donne un rapport pour un commentaire de pull request ou le résumé d'un job GitHub.
- Les codes de sortie sont dans [6. L'intégrer à la CI](#6-lintégrer-à-la-ci). Les champs JSON sont décrits dans [JSON fields an agent can rely on](../agents.md#json-fields-an-agent-can-rely-on) (en anglais).

### Réseau, hors ligne et proxy

Par défaut, `ready scan` et `ready plan` marchent entièrement hors ligne. Ils lisent ton app et ton cache pub, et n'envoient rien nulle part. Seuls ceux-ci utilisent le réseau :

| Quoi | Usage du réseau |
|---|---|
| `--online` | demande à pub.dev les versions plus récentes des paquets qui ne sont pas prêts |
| `--index <URL https>` | télécharge un fichier d'index |
| `ready check` | télécharge l'archive d'un paquet depuis pub.dev |
| `ready index build` | télécharge beaucoup d'archives depuis pub.dev |

`ready verify-build` lance `flutter build`, qui utilise le réseau comme Flutter et Gradle le font toujours.

Pour savoir quelle mise à jour corrige un blocage sans aller en ligne pendant le scan, télécharge l'index public une fois, puis donne le fichier :

```sh
curl -fsSL -o index.json https://ababacarcisse.github.io/flutterready/index.json
ready scan --index index.json
```

Derrière un proxy d'entreprise, définis `HTTPS_PROXY` (par exemple `HTTPS_PROXY=http://proxy.example.com:8080`). Si le proxy re-signe le TLS, fais pointer `FLUTTERREADY_CA_FILE` vers le fichier de l'autorité de ton entreprise (PEM). Les réglages proxy de Windows ne sont pas lus : définis `HTTPS_PROXY` sous Windows aussi. Les détails, et l'installation derrière un proxy, sont dans [le dépannage de la page d'installation](../install.md#dépannage).

### L'index public

L'index, c'est la même analyse appliquée aux plugins populaires, publiée sous forme de site avec des badges et un fichier JSON :

```sh
ready index build --top 1000 --out site
```

Cela écrit `site/index.json`, `site/index.html` et, pour chaque paquet, `site/packages/<nom>.json`, une page de rapport `site/packages/<nom>.html` et un badge `site/badges/<nom>.svg`. `--extra-packages FICHIER` ajoute aux plugins les plus populaires ceux listés dans un fichier (un nom par ligne, `#` pour les commentaires). `--site-url` est l'adresse où le site sera servi : elle sert au badge proposé sur chaque page de rapport. Tu peux scanner avec un index au lieu de `--online` :

```sh
ready scan --index site/index.json
```

Le projet publie son propre index chaque nuit sur <https://ababacarcisse.github.io/flutterready/>. [Le workflow nocturne](../../.github/workflows/index.yml) le construit à partir d'environ 1 000 des plugins les plus populaires de pub.dev (téléchargements, likes et points pub), plus ceux listés dans [`data/extra-packages.txt`](../../data/extra-packages.txt). Chaque ligne du tableau a une ancre : `index.html#camera` t'amène directement sur `camera`.

### Ajouter le badge à ton plugin

Si tu maintiens un plugin, affiche son état en haut de son README. Ça se fait en trois étapes :

1. Affiche le code à coller :

   ```sh
   ready badge ton_plugin
   ```

2. Colle la ligne Markdown en haut de ton README. Elle s'affiche sur GitHub et sur pub.dev. Pour `url_launcher`, ça donne :

   ```md
   [![FlutterReady](https://ababacarcisse.github.io/flutterready/badges/url_launcher.svg)](https://ababacarcisse.github.io/flutterready/packages/url_launcher.html)
   ```

   `ready badge ton_plugin --format markdown` n'affiche que cette ligne, et `--format html` que la version HTML, pratique pour les scripts et les agents. `--format json` donne toutes les URL.

3. Si ton plugin n'est pas encore dans l'index, ouvre une pull request qui ajoute son nom pub.dev dans [`data/extra-packages.txt`](../../data/extra-packages.txt). Le badge apparaît après le passage nocturne suivant.

Ce que dit le badge :

| Badge | Signification |
|---|---|
| **ready** (vert) | Aucun blocage ni avertissement pour les migrations que FlutterReady vérifie : pages de 16 Ko, AGP 9 / Kotlin intégré, Swift Package Manager, UIScene et material_ui. Un paquet pur Dart est prêt aussi. |
| **N warnings** (orange) | Ça marche aujourd'hui, avec une dépréciation ou une réserve sur N migrations. |
| **N blockers** (rouge) | N migrations sont bloquées : les apps qui utilisent cette version ne peuvent pas les terminer. |
| **N unknown** (violet) | L'analyse n'a pas pu trancher pour N migrations. Vérifie avec `ready verify-build`. |

N compte des migrations, pas des règles. L'info-bulle du badge les nomme, et la page de rapport vers laquelle il pointe liste chaque règle avec un lien vers le guide officiel. Le badge montre toujours la dernière version publiée sur pub.dev, et se met à jour la nuit qui suit ta publication. `ready badge` vérifie le nom selon les règles de pub.dev (lettres minuscules, chiffres et `_`, en commençant par une lettre, 64 caractères au plus) et fonctionne hors ligne : il ne vérifie pas que le paquet est dans l'index.

Tu publies ton propre index, par exemple sur un fork ? Construis-le avec `ready index build --site-url https://toi.github.io/flutterready --out site`, sers le dossier `site`, et passe la même adresse à `ready badge ton_plugin --index-url https://toi.github.io/flutterready`.

### Vérifier ton propre plugin (auteurs de plugins)

Tu maintiens un plugin et tu veux savoir quoi corriger avant de publier :

1. Scanne l'app d'exemple de ton plugin. Elle dépend de ton plugin par un chemin local, donc le scan lit ta copie de travail, pas la version sur pub.dev :

   ```sh
   cd ton_plugin/example
   flutter pub get
   ready scan
   ```

   Ton plugin a sa propre ligne dans le tableau, et chaque alerte donne un fichier et une ligne dans le dossier de ton plugin. La première ligne, c'est l'app d'exemple elle-même : ses alertes concernent l'exemple, pas ton plugin.
2. Lance `ready explain <RÈGLE>` sur chaque alerte. La commande donne la correction et le guide officiel pour les auteurs de plugins.
3. Vérifie la version déjà publiée sur pub.dev, celle que reçoivent tes utilisateurs :

   ```sh
   ready check ton_plugin
   ```

4. Dans la CI de ton plugin, après `flutter pub get` dans `example`, lance `ready scan example --fail-on blocker`. Elle échoue tant qu'il reste un blocage, dans ton plugin ou dans l'app d'exemple.
5. Quand tout est propre, [ajoute le badge](#ajouter-le-badge-à-ton-plugin).

`SPM-NO-FLUTTERFRAMEWORK` (statut prêt) est pour toi : une app compile sans la dépendance `FlutterFramework`, mais le modèle actuel des plugins la déclare. Voir [la référence des règles](../rules.md).

### Signaler un résultat faux, ou nous aider à tester

**Un résultat te semble faux ?** Laisse `ready report` préparer le ticket. Pour un blocage qui build très bien :

```sh
ready report --kind false-positive --rule UISCENE-APP-DELEGATE-ONLY \
  --package uni_links --package-version 0.5.1 \
  --summary "Reported as app-delegate-only but it adds a scene delegate" \
  --details "<the plugin file and line that show it, or the build output>"
```

La commande affiche le titre, les labels, le corps du ticket et deux liens, et n'envoie rien :

1. Le premier lien cherche les tickets existants sur la même règle ou le même paquet. Si l'un d'eux correspond, complète-le plutôt que d'en ouvrir un nouveau.
2. Relis le rapport. Le second lien ouvre le formulaire GitHub déjà rempli ; rien n'est public tant que tu ne l'as pas validé là-bas. Si la commande te dit que le lien a laissé de côté les champs trop longs, colle-les depuis le corps du ticket.

`--kind` vaut `false-positive` (un statut faux), `missed` (un vrai problème non signalé), `bug` (un plantage, une erreur ou un JSON invalide) ou `suggestion` (une idée). `--summary` tient sur une ligne, 120 caractères au plus ; `--details` (2000 au plus), `--expected` et `--actual` (500 chacun au plus) sont facultatifs. `--rule` doit être une règle de `ready explain`, et `--package` un nom pub.dev, avec sa version dans `--package-version`. `--format markdown` n'affiche que le corps, `--format url` que le lien, `--format json` tout. Écris le texte en anglais si tu peux : le ticket est public et lu par tous.

Le rapport ne contient que les versions de FlutterReady et des règles, ton système et ton architecture, le type, la règle, le paquet et le texte que tu as écrit. Ce qui ressemble à une donnée privée dans ton texte (chemins absolus comme `/Users/...` ou `C:\...`, e-mails, URL avec mot de passe ou paramètres, jetons et clés) devient `[removed]`, et la commande te dit ce qu'elle a changé. Ton agent IA peut préparer le même rapport avec l'outil `ready_report` : il te le montre, et c'est toi qui décides.

Tu peux aussi [ouvrir un ticket « Wrong result »](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) à la main, avec ce qu'affiche `ready --version`, le nom et la version du paquet, l'identifiant de la règle, et ce que fait un vrai build (`ready verify-build`, ou ton propre `flutter build`).

Un faux blocage, ou un blocage manqué, c'est le retour le plus utile que tu puisses envoyer.

**Tu veux aider ?** Lance FlutterReady sur ta propre app en 5 minutes avec [le guide de test](../testing.md#tester-flutterready-français), puis envoie le [formulaire Test report](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml). « Tout a marché », ça aide aussi.
