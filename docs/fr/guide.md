# Guide d'utilisation de FlutterReady

Ce guide explique pas à pas comment vérifier une app Flutter avec FlutterReady, comment lire les résultats et comment corriger ce qu'il trouve. Aucune connaissance préalable de Gradle, CocoaPods ou Swift Package Manager n'est nécessaire.

- [1. Quel problème FlutterReady résout-il ?](#1-quel-problème-flutterready-résout-il-)
- [2. Installation](#2-installation)
- [3. Ton premier scan](#3-ton-premier-scan)
- [4. Lire les résultats](#4-lire-les-résultats)
- [5. Les quatre migrations, en mots simples](#5-les-quatre-migrations-en-mots-simples)
- [6. Corriger un blocage](#6-corriger-un-blocage)
- [7. Le prouver avec un vrai build](#7-le-prouver-avec-un-vrai-build)
- [8. FlutterReady dans la CI](#8-flutterready-dans-la-ci)
- [9. FlutterReady avec un agent IA](#9-flutterready-avec-un-agent-ia)
- [10. Vérifier un paquet avant de l'ajouter](#10-vérifier-un-paquet-avant-de-lajouter)
- [11. L'index public](#11-lindex-public)
- [12. Référence des commandes](#12-référence-des-commandes)
- [13. Questions fréquentes et dépannage](#13-questions-fréquentes-et-dépannage)

## 1. Quel problème FlutterReady résout-il ?

En 2026, l'écosystème Flutter a changé quatre choses en même temps :

1. **Les pages mémoire de 16 Ko sur Android.** Google Play bloque les mises à jour d'apps sans support 16 Ko à partir du 1er février 2027.
2. **Android Gradle Plugin (AGP) 9 et le Kotlin intégré.** Un seul plugin qui applique encore l'ancien plugin Gradle Kotlin arrête tout le build Android dès que le Kotlin intégré est activé.
3. **Swift Package Manager (SwiftPM) sur iOS et macOS.** C'est le mode par défaut depuis Flutter 3.44, et le registre CocoaPods est en lecture seule depuis le 2 décembre 2026.
4. **Material et Cupertino sortent du SDK** vers les paquets `material_ui` et `cupertino_ui`. Les versions du SDK sont dépréciées depuis Flutter 3.50.

Le code de ton app se migre en général vite. Ce qui prend du temps, c'est de vérifier **chaque plugin dont tu dépends, y compris ceux que tu n'as jamais ajoutés toi-même** (les dépendances transitives). FlutterReady fait ce contrôle en moins d'une seconde, te dit quel plugin bloque quelle migration, montre le fichier et la ligne exacts, et te donne un plan ordonné.

## 2. Installation

FlutterReady est un seul programme appelé `ready`. Pour le compiler, il faut [Rust](https://rustup.rs) 1.88 ou plus récent :

```sh
git clone https://github.com/ababacarcisse/flutterready
cd flutterready
cargo install --path .
ready --version
```

## 3. Ton premier scan

Va dans ton app Flutter (le dossier qui contient `pubspec.yaml`) et vérifie que les dépendances sont téléchargées :

```sh
cd chemin/vers/mon_app
flutter pub get
ready scan
```

`flutter pub get` est important : FlutterReady lit `pubspec.lock` et les sources des paquets dans ton cache pub. Il ne modifie jamais ton projet.

Pour savoir aussi si une version plus récente d'un plugin bloquant règle le problème, ajoute `--online`. FlutterReady demande alors à pub.dev la dernière version de chaque paquet qui n'est pas prêt, et l'analyse :

```sh
ready scan --online
```

## 4. Lire les résultats

Le scan affiche quelques sections courtes, la plus importante d'abord.

**Le résumé.** Une ligne par migration avec son pire statut et les nombres, puis la prochaine étape du plan :

```
 Summary
  ✖  16 KB pages              2 blockers · 1 warning
  ✖  AGP 9 / built-in Kotlin  3 blockers · 1 warning · 1 fixed by upgrading
  ✖  Swift Package Manager    4 blockers · 1 fixed by upgrading
  ▲  material_ui              app + 1 package still import SDK Material (deprecated, still builds)
  →  Next step: Upgrade the Android Gradle Plugin to 8.5.1 or later
```

**Le tableau.** Ton app et chaque plugin qui contient du code natif (plus tout paquet qui a un blocage), une colonne par migration, et ce que changerait la dernière version :

```
  Package             Version   16KB       AGP9       SwiftPM    material_ui  Latest
  shop_app (app)      1.4.0+12  ✖ blocker  ✖ blocker  ·          ▲ warning
  camera_legacy       0.10.5+9  ● ready    ✖ blocker  ✖ blocker  ·            → 0.11.2 ready
  share_modern        11.0.0    ● ready    ● ready    ✖ blocker  ● ready
```

| Symbole | Statut | Ce que ça veut dire |
|---|---|---|
| ● | ready (prêt) | Rien à faire pour cette migration. |
| ▲ | warning (avertissement) | Ça marche aujourd'hui, avec une réserve ou une dépréciation. À planifier. |
| ✖ | blocker (blocage) | Casse le build ou garde ton app sur l'ancien chemin. À corriger avant d'activer la migration. |
| ? | unknown (inconnu) | FlutterReady n'a pas pu trancher (fichiers manquants, organisation inhabituelle). À vérifier à la main ou par un vrai build. |
| · | non concerné | La migration ne s'applique pas (par exemple, un paquet 100 % Dart n'a pas de code Android). |

La première ligne est **ton app elle-même** : son `android/app/build.gradle`, sa version iOS minimale, ses propres imports. Dans un terminal étroit, le tableau n'affiche que les symboles.

**Les blocages.** Chaque paquet bloqué avec ce que donnerait une mise à jour, puis chaque blocage avec l'identifiant de la règle et les premières lignes de preuve :

```
  camera_legacy 0.10.5+9  → upgrade to 0.11.2 (ready)
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
      android/build.gradle:24  apply plugin: 'kotlin-android'
```

Lance `ready explain AGP9-KGP-APPLIED` pour lire ce que la règle signifie, comment corriger, et le guide officiel dont elle vient. La liste complète est dans [docs/rules.md](../rules.md) (en anglais).

**Les avertissements**, une ligne chacun, et **material_ui**, qui résume en une ligne les imports de ton app et liste les paquets qui importent encore Material depuis le SDK (avec la version qui corrige, quand il y en a une). Les paquets illisibles sont listés sous **Problems**.

**Le plan.** Une liste d'étapes dans l'ordre, avec les commandes à lancer. L'ordre est : mettre Flutter à jour si ta version est plus ancienne que 3.50.2, puis une seule étape qui met à jour tous les paquets dont une version plus récente corrige quelque chose (une ligne par paquet : les versions, ce qu'elle corrige et, pour un paquet transitif, la dépendance directe par laquelle il arrive), puis les pages de 16 Ko (à cause de l'échéance Google Play), AGP 9 et le Kotlin intégré, Swift Package Manager et material_ui. Les étapes marquées comme bloquantes doivent être faites avant d'activer la migration.

L'étape de mise à jour commence par une commande `--dry-run` : elle ne change rien et montre si pub arrive à résoudre les versions. Si ça échoue, pub nomme la contrainte qui gêne ; le plan liste les paquets que ton `pubspec.yaml` fixe à une version exacte, la cause la plus courante. Ajoute celui que pub nomme aux deux commandes.

**Les notes.** Les paquets utilisés seulement par tes tests, et ceux qui viennent avec le SDK Flutter à une version fixée (par exemple `leak_tracker_flutter_testing`, qui arrive par `flutter_test` quand un paquet comme flutter_riverpod en dépend), sont mis de côté : tu ne peux pas les changer, et la mise à jour de Flutter met à jour les seconds. Une note les compte et nomme ceux qui ont des alertes ; `--include-dev` les montre.

Les paquets 100 % Dart qui n'ont rien à signaler sont masqués. `ready scan --all` les montre ; `ready scan --verbose` montre tous les résultats, « prêt » compris, avec jusqu'à dix lignes de preuve. Les couleurs suivent ton terminal (`NO_COLOR=1` ou `--no-color` les coupe) ; `--ascii` remplace les symboles par `[OK] [!!] [XX] [?] -` pour les terminaux qui ne savent pas les afficher.

## 5. Les quatre migrations, en mots simples

### Pages de 16 Ko (Android)

Les nouveaux appareils Android peuvent utiliser des pages mémoire de 16 Ko au lieu de 4 Ko. Les bibliothèques natives (fichiers `.so`) doivent être compilées pour ça. FlutterReady ouvre chaque bibliothèque 64 bits (`arm64-v8a`, `x86_64`) livrée par un plugin, y compris celles cachées dans les fichiers `.aar`, et vérifie que chaque segment chargeable est aligné sur 16 Ko. Il signale aussi les plugins qui compilent du code natif avec un NDK plus ancien que r28, et les apps sur un AGP plus ancien que 8.5.1. Les bibliothèques téléchargées depuis Maven pendant le build ne sont pas visibles par un scan statique : vérifie aussi ton build de release (le plan donne la commande `zipalign`).

### AGP 9 et Kotlin intégré (Android)

AGP 9 compile Kotlin lui-même (« Kotlin intégré »). Les plugins doivent arrêter d'appliquer le plugin Gradle Kotlin séparé (`kotlin-android` ou `org.jetbrains.kotlin.android`). Flutter 3.44 permet de compiler avec AGP 9 en laissant le Kotlin intégré désactivé (`android.builtInKotlin=false`) ; Flutter 3.47 permet de l'activer. Un seul plugin non migré suffit à casser le build une fois qu'il est activé. FlutterReady vérifie aussi le `namespace` (obligatoire depuis AGP 8), `kotlinOptions`, le plugin supprimé `kotlin-android-extensions` et l'ancienne API des variantes. Les plugins qui appliquent le plugin Gradle Kotlin seulement quand le Kotlin intégré est désactivé suivent la configuration recommandée : ils sont signalés comme prêts.

### Swift Package Manager (iOS et macOS)

Un plugin supporte SwiftPM quand il a un fichier `Package.swift` dans `ios/<nom_du_plugin>/`, `macos/<nom_du_plugin>/` ou `darwin/<nom_du_plugin>/`. Sans lui, le plugin ne marche que par CocoaPods. FlutterReady signale aussi quand `Package.swift` ne déclare pas `FlutterFramework` (le modèle actuel des plugins l'ajoute, mais une app compile sans, donc c'est une information pour les auteurs de plugins, pas un avertissement), et compare la version iOS minimale demandée par le plugin à celle de ton app : avec SwiftPM, un plugin qui demande iOS 14 ne compile pas dans une app qui vise iOS 12.

### material_ui et cupertino_ui

`package:flutter/material.dart` et `package:flutter/cupertino.dart` sont dépréciés au profit de `package:material_ui/material_ui.dart` et `package:cupertino_ui/cupertino_ui.dart`. Ils compilent encore, donc ce sont des avertissements. Pour ton app, `dart fix --apply --code=migrate_design_widgets` réécrit les imports. Les paquets qui réexportent Material sont signalés à part : leur API publique transporte des types Material, donc ils doivent migrer en premier.

## 6. Corriger un blocage

Pour un plugin qui bloque une migration, tu as quatre options, de la meilleure à la moins bonne :

1. **Le mettre à jour.** `ready scan --online` te dit quand une version plus récente est prête. Le plan donne les commandes, par exemple `flutter pub upgrade --major-versions --dry-run camera_legacy` puis la même sans `--dry-run`. Lis le changelog du plugin : une version majeure peut changer son API.
2. **Attendre ou demander.** Ouvre un ticket sur le dépôt du plugin avec le guide officiel de la règle (`ready explain <RÈGLE>` donne le lien).
3. **Le remplacer** par un autre plugin qui est prêt.
4. **Le forker.** Applique le correctif de `ready explain <RÈGLE>` dans ton fork, puis utilise-le avec `dependency_overrides` et une URL Git dans ton `pubspec.yaml`. Propose le correctif à l'auteur pour pouvoir abandonner le fork plus tard.

Ne modifie jamais les fichiers du cache pub : ils sont partagés par tous tes projets et écrasés par `flutter pub get`.

## 7. Le prouver avec un vrai build

Un scan statique ne voit pas tout. Une fois le plan terminé, lance un vrai build :

```sh
ready verify-build --platform android
ready verify-build --platform ios      # seulement sur macOS avec Xcode
```

FlutterReady lance `flutter build apk --debug` (ou `flutter build ios --no-codesign --debug`), affiche les dernières lignes de sortie et, si le build échoue, nomme la règle qui correspond à l'erreur. Il arrête le build après 30 minutes par défaut (`--timeout-mins`). Il utilise le `flutter` de ton PATH, ou celui de la variable d'environnement `FLUTTER_BIN`.

## 8. FlutterReady dans la CI

```sh
ready scan --fail-on blocker                # code de sortie 1 s'il reste un blocage
ready scan --format markdown -o report.md   # un rapport à poster sur une pull request
ready scan --format json -o report.json     # pour des scripts
```

Codes de sortie : `0` succès, `1` le niveau de `--fail-on` est atteint, `2` erreur (par exemple pas de `pubspec.lock`). Dans GitHub Actions, lance `flutter pub get` avant le scan pour remplir le cache pub.

## 9. FlutterReady avec un agent IA

Les agents IA se trompent souvent sur ces migrations, car elles datent d'après leur entraînement. FlutterReady leur donne des faits au lieu de suppositions.

Enregistre le serveur MCP une fois :

```sh
claude mcp add flutterready -- ready mcp     # Claude Code
```

Pour Cursor, ajoute ceci dans `.cursor/mcp.json` :

```json
{ "mcpServers": { "flutterready": { "command": "ready", "args": ["mcp"] } } }
```

Copie ensuite `skills/flutter-ready/` dans `~/.claude/skills/` (ou dans `.claude/skills/` de ton projet), puis demande à ton agent : *« Migre cette app avec FlutterReady. »* Le skill dit à l'agent de scanner, de suivre le plan dans l'ordre, de te demander avant de forker ou remplacer un plugin, et de ne s'arrêter que quand le build Android (et iOS sur macOS) passe. Les outils sont décrits dans [docs/agents.md](../agents.md) (en anglais).

## 10. Vérifier un paquet avant de l'ajouter

```sh
ready check camera_android            # dernière version sur pub.dev
ready check camera_android@0.6.10     # une version précise
```

L'archive est téléchargée depuis pub.dev, son empreinte SHA-256 est vérifiée, et elle est analysée en mémoire. Rien n'est écrit dans ton projet.

## 11. L'index public

L'index, c'est la même analyse appliquée aux plugins populaires, publiée sous forme de site avec des badges et une API JSON :

```sh
ready index build --top 1000 --out site
```

Cela écrit `site/index.json`, `site/packages/<nom>.json`, `site/badges/<nom>.svg` et `site/index.html`. Les auteurs de plugins peuvent mettre le badge dans leur README. Tu peux scanner en t'appuyant sur un index au lieu de télécharger chaque paquet :

```sh
ready scan --index site/index.json
ready scan --index https://example.org/flutterready/index.json
```

## 12. Référence des commandes

| Commande | Ce qu'elle fait |
|---|---|
| `ready scan [DOSSIER]` | Scanne une app. Options : `--online`, `--index <fichier ou URL https>`, `--include-dev`, `--all`, `--verbose`, `--format text\|json\|markdown`, `--fail-on never\|warning\|blocker`, `--pub-cache <dossier>`, `-o <fichier>`, `--no-color`, `--ascii`. |
| `ready plan [DOSSIER]` | Affiche seulement le plan ordonné. Mêmes options que `scan`. |
| `ready explain [RÈGLE]` | Explique une règle, ou liste toutes les règles. `--markdown` affiche la référence complète. |
| `ready check NOM[@VERSION]` | Analyse un paquet publié sur pub.dev. |
| `ready index build` | Construit l'index statique. Options : `--top N`, `--packages a,b,c`, `--out DOSSIER`, `--jobs N`. |
| `ready verify-build [DOSSIER]` | Lance un vrai build. Options : `--platform android\|ios`, `--timeout-mins N`, `--format json`. |
| `ready mcp` | Lance le serveur MCP sur stdio. |

Variables d'environnement : `PUB_CACHE` (emplacement du cache pub), `FLUTTERREADY_CACHE` (où sont gardées les analyses de paquets pub.dev), `FLUTTER_BIN` (exécutable Flutter pour `verify-build`), `HTTPS_PROXY`, `FLUTTERREADY_CA_FILE` ou `SSL_CERT_FILE` (autorité de certification en plus, pour les proxys d'entreprise), `NO_COLOR`.

## 13. Questions fréquentes et dépannage

**« not found locally: run `flutter pub get` first ».** Le paquet est dans `pubspec.lock` mais pas dans ton cache pub. Lance `flutter pub get`. Si tu utilises un cache personnalisé, passe `--pub-cache`.

**« no pubspec.lock found ».** Lance le scan dans le dossier de l'app (pas à la racine d'un monorepo), après `flutter pub get`. Les workspaces pub sont supportés : le fichier est cherché jusqu'à quatre dossiers au-dessus.

**Un plugin est signalé comme bloquant alors que mon build marche.** C'est normal pour AGP 9 aujourd'hui : Flutter désactive le Kotlin intégré pour toi pendant la migration. Le blocage veut dire que le build cassera quand le Kotlin intégré sera activé. Si tu penses qu'un résultat est faux, ouvre un ticket avec le nom et la version du paquet.

**FlutterReady envoie-t-il mon code quelque part ?** Non. `ready scan` lit les fichiers en local. Seuls `--online`, `--index <URL https>`, `check` et `index build` utilisent le réseau, et ils ne téléchargent que des paquets publics et des fichiers d'index.

**Est-ce rapide sur une grosse app ?** Oui. Scanner 359 vrais plugins (1,5 Go de sources) prend environ 0,07 seconde, car FlutterReady ne lit que les dossiers utiles (`pubspec.yaml`, `lib/`, `android/`, `ios/`, `macos/`, `darwin/`) et utilise tous les cœurs du processeur.
