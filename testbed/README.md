# ready_testbed

A Flutter app (Android and iOS) that is **not ready on purpose**. Its settings and its dependencies are chosen so that most FlutterReady rules fire, and a few report ready. Every maintenance round scans it in CI, next to a fresh `flutter create` app (`.github/workflows/real-world.yml`), to prove that each rule still fires on real pub.dev packages.

Do not "fix" this app: every old setting is a test case. It is a scan target, not an app to build (the Xcode project is reduced to the settings FlutterReady reads).

## Run it locally

You need Flutter 3.50 or later, Python 3 and the `ready` binary.

```sh
cargo build --release --locked          # from the repository root
cd testbed
flutter pub get
../target/release/ready scan .          # or `ready scan .` if ready is on your PATH
../target/release/ready scan --format json . > ../report.json
python3 -I expect.py ../report.json     # checks the report against expected-rules.json
```

`expect.py` fails when an expected rule is missing, when a project fact differs (AGP, Gradle, iOS target) or when a "ready" package has a blocker. It prints blockers that nobody listed as warnings (`--strict` makes them fail) and reports the pending rules without failing on them.

In CI: `.github/workflows/testbed.yml`, on every push to the `test-app` branch, on Linux and macOS, with Flutter 3.50.4. It uploads `report.json` and the resolved `pubspec.lock`.

## What the app itself triggers

| Setting | File | Rules |
|---|---|---|
| AGP 8.3.2 | `android/settings.gradle.kts` | `APP-AGP-BELOW-8-5-1`, `APP-AGP-BELOW-9`, pending `APP-AGP-BELOW-FLUTTER-MIN` |
| Gradle 8.14 | `android/gradle/wrapper/gradle-wrapper.properties` | pending `APP-GRADLE-BELOW-FLUTTER-MIN` |
| Kotlin Gradle Plugin 2.1.0 | `android/settings.gradle.kts` | none yet (Flutter 3.50 wants 2.4.10) |
| `kotlin-android` and `kotlinOptions` in the app module | `android/app/build.gradle.kts` | `APP-KGP-APPLIED` |
| `enable-swift-package-manager: false` | `pubspec.yaml` | `APP-SPM-DISABLED` |
| iOS 13.0 | `ios/Runner.xcodeproj/project.pbxproj`, `ios/Podfile` | `SPM-MIN-ABOVE-APP` on plugins that need more |
| No `UIApplicationSceneManifest`, an AppDelegate that reads `window` and sets up a method channel | `ios/Runner/Info.plist`, `ios/Runner/AppDelegate.swift` | pending `APP-UISCENE-*` |
| Imports of `material.dart` and `cupertino.dart`, one re-export | `lib/main.dart`, `lib/src/ui.dart` | `MUI-LEGACY-IMPORT`, `MUI-LEGACY-EXPORT` |

## What each dependency triggers

Checked by reading the package sources from pub.dev (the versions in brackets) and by running `ready` on them.

| Dependency | Rules |
|---|---|
| `flutter_tts` (4.2.5) | `AGP9-KGP-APPLIED`, `SPM-MISSING` |
| `in_app_review` (2.0.12) | `AGP9-KGP-APPLIED`, `SPM-PACKAGE-SWIFT`, `SPM-NO-FLUTTERFRAMEWORK` |
| `uni_links` (0.5.1, discontinued) | `AGP9-NAMESPACE-MISSING`, `SPM-MISSING`, pending `UISCENE-*` (app-delegate callbacks only) |
| `isar_flutter_libs` (3.1.0+1) | `16K-UNALIGNED-SO` (libisar.so aligned to 4 KB), `AGP9-NAMESPACE-MISSING`, `SPM-MISSING` |
| `flutter_inappwebview` (6.1.5) | `MUI-LEGACY-IMPORT`; `flutter_inappwebview_ios` and `_macos`: `SPM-MISSING`; `_ios`: pending `UISCENE-*` (reads `UIApplication.shared.delegate?.window`) |
| `workmanager` (0.10.11) | `workmanager_apple`: `SPM-MIN-ABOVE-APP` (iOS 14.0), pending `UISCENE-*` (apps must call `registerLaunchHandlers()`) |
| `firebase_core` (5.3.0) | `SPM-MIN-ABOVE-APP` (iOS 15.0) |
| `flutter_screenutil` (5.9.3) | `MUI-LEGACY-IMPORT` |
| `flutter_neumorphic_plus` (3.5.0) | `MUI-LEGACY-EXPORT` |
| `wakelock_plus` (1.8.2) | `AGP9-KGP-CONDITIONAL` (an AGP version check, not `android.builtInKotlin`) |
| `whisper_flutter_new` (1.0.1) | `16K-OLD-NDK` (pinned NDK 27), `SPM-MISSING` |
| `fluttertoast` (10.0.3) | ready: `MUI-MIGRATED`, `AGP9-READY` |
| `mobile_scanner` (7.5.1) | ready: `AGP9-KGP-GUARDED` |
| `url_launcher`, `shared_preferences`, `path_provider` | ready: `16K-READY`, `AGP9-READY`, `SPM-PACKAGE-SWIFT`, `SPM-NO-FLUTTERFRAMEWORK`; `jni` (through path_provider and shared_preferences): `16K-SOURCE-BUILD` |

Not covered yet, because no popular package triggers them: `AGP9-KOTLIN-OPTIONS`, `AGP9-KOTLIN-EXTENSIONS`, `AGP9-OLD-VARIANT-API`, `AGP9-NO-GRADLE`, `SPM-UNEXPECTED-PATH`, `SPM-UNKNOWN`, `16K-UNREADABLE`. The unit tests in `src/rules/` cover them.

## Add a case when a new rule ships

1. Find a real package on pub.dev that triggers the rule, or a setting of the app that does. Read its sources (`https://pub.dev/api/packages/<name>` gives the archive URL) and check the files the rule reads.
2. Add the package to `pubspec.yaml` with a caret constraint (`^1.2.3`) and a comment that says what it triggers. Or change the app file, with a comment.
3. Add the rule id and the package (or `"app"`) to `"expected"` in `expected-rules.json`. If the rule is still being written, put it under `"pending"`; a trailing `*` matches any id with that prefix.
4. Run the steps of "Run it locally", then update the tables above.
5. Push to `test-app`: the workflow must pass on Linux and macOS.

When a pending rule ships, `expect.py` prints `found ..., move it to "expected"`: move the entry with its final id.

---

## En français

Une application Flutter (Android et iOS) **volontairement pas prête**. Ses réglages et ses dépendances sont choisis pour que la plupart des règles de FlutterReady se déclenchent, et que quelques-unes répondent « prêt ». À chaque tour de maintenance, la CI l'analyse, à côté d'une application `flutter create` neuve (`.github/workflows/real-world.yml`), pour prouver que chaque règle se déclenche toujours sur de vrais paquets pub.dev.

Ne « corrigez » pas cette application : chaque vieux réglage est un cas de test. C'est une cible d'analyse, pas une application à compiler (le projet Xcode est réduit aux réglages que FlutterReady lit).

### Lancer en local

Il faut Flutter 3.50 ou plus récent, Python 3 et le binaire `ready`.

```sh
cargo build --release --locked          # depuis la racine du dépôt
cd testbed
flutter pub get
../target/release/ready scan .
../target/release/ready scan --format json . > ../report.json
python3 -I expect.py ../report.json     # compare le rapport à expected-rules.json
```

`expect.py` échoue si une règle attendue manque, si un fait du projet diffère (AGP, Gradle, cible iOS) ou si un paquet « prêt » a un bloquant. Il affiche en avertissement les bloquants que personne n'a listés (`--strict` les fait échouer) et signale les règles en attente sans échouer.

En CI : `.github/workflows/testbed.yml`, à chaque push sur la branche `test-app`, sous Linux et macOS, avec Flutter 3.50.4. Le workflow publie `report.json` et le `pubspec.lock` résolu.

Les deux tableaux ci-dessus disent ce que déclenchent l'application et chaque dépendance.

### Ajouter un cas quand une nouvelle règle sort

1. Trouvez un vrai paquet pub.dev qui déclenche la règle, ou un réglage de l'application qui le fait. Lisez ses sources (`https://pub.dev/api/packages/<nom>` donne l'URL de l'archive) et vérifiez les fichiers que la règle lit.
2. Ajoutez le paquet dans `pubspec.yaml` avec une contrainte caret (`^1.2.3`) et un commentaire qui dit ce qu'il déclenche. Ou modifiez le fichier de l'application, avec un commentaire.
3. Ajoutez l'identifiant de la règle et le paquet (ou `"app"`) dans `"expected"` de `expected-rules.json`. Si la règle est encore en cours d'écriture, mettez-la dans `"pending"` ; un `*` final accepte tout identifiant qui commence ainsi.
4. Suivez « Lancer en local », puis mettez les tableaux à jour.
5. Poussez sur `test-app` : le workflow doit passer sous Linux et macOS.

Quand une règle en attente sort, `expect.py` affiche `found ..., move it to "expected"` : déplacez l'entrée avec son identifiant final.
