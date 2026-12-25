# Avant / après : une vraie migration

[English](../en/before-after.md)

**`quote_app` passe de 14 blocages à 4 en six changements, sur 8 fichiers. Les 4 qui restent viennent tous d'un seul plugin qui n'a pas encore de version prête, et FlutterReady le dit.**

| | Avant | Après |
|---|---|---|
| Blocages | 14 (dans l'app et 3 plugins) | 4 (tous dus à `flutter_tts`) |
| Avertissements | 5 | 2 |
| Plan | 13 étapes | 7 étapes |

## 1. L'app

`quote_app` lit une citation à voix haute (`flutter_tts`), s'ouvre depuis des liens `quoteapp://` (`uni_links`) et affiche des toasts (`fluttertoast`). Ses fichiers Android et iOS sont encore proches de ce qu'écrivait un ancien `flutter create` : AGP 8.3.2, Gradle 8.14, `kotlin-android` dans le module app, un AppDelegate avec un method channel et sans UIScene, et Swift Package Manager désactivé dans `pubspec.yaml`.

**Ce qui est réel, ce qui ne l'est pas.** Chaque plugin est la vraie archive de pub.dev, à la version indiquée. Chaque scan ci-dessous est la vraie sortie de FlutterReady 0.3.0 (règles 2026.12.5), lancé le 25 décembre 2026. Flutter, lui, n'a pas été lancé : il n'y avait pas de SDK Flutter sur la machine, donc le cache pub et le `pubspec.lock` ont été assemblés à la main depuis pub.dev, et aucun build n'a été fait (voir [Ce que seul un vrai build peut confirmer](#5-ce-que-seul-un-vrai-build-peut-confirmer)).

## 2. Avant

```text
$ ready scan --online
 quote_app 2.3.0+41
 ~/apps/quote_app
 Flutter >=1.22.0 (pubspec) · AGP 8.3.2 · Gradle 8.14 · iOS 13.0 · SwiftPM in Xcode: no ·
 SwiftPM disabled in pubspec

 Summary
  ✖  16 KB pages              1 blocker
  ✖  AGP 9 / built-in Kotlin  4 blockers · 1 fixed by upgrading
  ✖  Swift Package Manager    3 blockers · 1 warning · 1 fixed by upgrading
  ✖  UIScene lifecycle        2 blockers · 1 warning
  ▲  material_ui              app + 1 package use SDK Material (deprecated) · 1 fixed by upgrading

 Plugins with native code
  Package          Version   16KB AGP9 SPM UIS MUI  Latest
  quote_app (app)  2.3.0+41  ✖    ✖    ▲   ✖   ▲
  flutter_tts      4.2.5     ●    ✖    ✖   ●   ·    up to date
  fluttertoast     8.2.12    ●    ✖    ✖   ▲   ▲    → 10.0.3 ▲
  uni_links        0.5.1     ●    ✖    ✖   ✖   ·    up to date
```

Les 14 blocages : 6 dans les fichiers de l'app, 3 dans `flutter_tts`, 2 dans `fluttertoast`, 3 dans `uni_links`. Le rapport complet donne le fichier et la ligne de chacun.

## 3. Les changements

Chaque changement est une étape du plan affichée par FlutterReady, appliquée à la main. Les diffs sont exacts.

**1. Android : AGP 9.3.1, Gradle 9.5.0, plugin Gradle Kotlin 2.4.20.** Corrige `APP-AGP-BELOW-8-5-1` (en dessous d'AGP 8.5.1, les bibliothèques natives ne sont pas alignées sur 16 Ko), `APP-AGP-BELOW-FLUTTER-MIN` et `APP-GRADLE-BELOW-FLUTTER-MIN` (Flutter 3.50 refuse de compiler en dessous d'AGP 9.1.1 et de Gradle 9.3.1), et l'avertissement sur le plugin Gradle Kotlin. Ce sont les versions du modèle de Flutter 3.50.

```diff
--- a/android/settings.gradle.kts
+++ b/android/settings.gradle.kts
-    id("com.android.application") version "8.3.2" apply false
-    id("org.jetbrains.kotlin.android") version "2.1.0" apply false
+    id("com.android.application") version "9.3.1" apply false
+    id("org.jetbrains.kotlin.android") version "2.4.20" apply false
--- a/android/gradle/wrapper/gradle-wrapper.properties
+++ b/android/gradle/wrapper/gradle-wrapper.properties
-distributionUrl=https\://services.gradle.org/distributions/gradle-8.14-all.zip
+distributionUrl=https\://services.gradle.org/distributions/gradle-9.5.0-all.zip
--- a/android/gradle.properties
+++ b/android/gradle.properties
+android.builtInKotlin=false
+android.newDsl=false
```

L'outil Flutter ajoute lui-même les deux lignes de `gradle.properties`. Vérifie qu'elles sont là : le Kotlin intégré doit rester désactivé tant qu'un plugin applique encore le plugin Gradle Kotlin.

**2. Module app : `kotlinOptions` devient `kotlin { compilerOptions }`.** C'est une partie de la dernière étape AGP 9 du plan pour `APP-KGP-APPLIED`, écrite exactement comme dans le [guide officiel](https://docs.flutter.dev/release/breaking-changes/migrate-to-built-in-kotlin/for-app-developers). On peut la faire dès maintenant : tant que `kotlin-android` est appliqué, le plugin Gradle Kotlin lit aussi le bloc `kotlin { compilerOptions }`.

```diff
--- a/android/app/build.gradle.kts
+++ b/android/app/build.gradle.kts
@@ android {
-    kotlinOptions {
-        jvmTarget = JavaVersion.VERSION_17.toString()
-    }
@@
+kotlin {
+    compilerOptions {
+        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
+    }
+}
```

On a gardé `id("kotlin-android")`, et le plan aussi : il garde sa suppression pour la bascule finale, l'étape « Turn on built-in Kotlin and remove kotlin-android from the app ». Le guide dit de n'activer le Kotlin intégré qu'une fois tous les plugins migrés, et `flutter_tts` ne l'est pas. Tant que le Kotlin intégré est désactivé, c'est `kotlin-android` qui compile le `MainActivity.kt` de l'app. Il partira le jour où `flutter_tts` migrera.

**3. iOS : l'AppDelegate passe à UIScene.** Corrige `APP-UISCENE-MANUAL` (Flutter ne migre pas un AppDelegate personnalisé, et une app compilée avec Xcode 27 sans UIScene ne démarre pas) et `APP-UISCENE-ROOT-VIEW-CONTROLLER` (sous UIScene, `window` n'est pas encore défini, donc le cast `as!` peut planter au lancement). Le code suit le [guide officiel UIScene](https://docs.flutter.dev/release/breaking-changes/uiscenedelegate).

```diff
--- a/ios/Runner/AppDelegate.swift
+++ b/ios/Runner/AppDelegate.swift
-@objc class AppDelegate: FlutterAppDelegate {
+@objc class AppDelegate: FlutterAppDelegate, FlutterImplicitEngineDelegate {
   override func application(
     _ application: UIApplication,
     didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
   ) -> Bool {
-    GeneratedPluginRegistrant.register(with: self)
+    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
+  }
+
+  func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
+    GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
 
-    let controller = window?.rootViewController as! FlutterViewController
     let channel = FlutterMethodChannel(
       name: "quote_app/haptics",
-      binaryMessenger: controller.binaryMessenger
+      binaryMessenger: engineBridge.applicationRegistrar.messenger()
     )
     ...
-
-    return super.application(application, didFinishLaunchingWithOptions: launchOptions)
   }
```

`ios/Runner/Info.plist` reçoit l'entrée `UIApplicationSceneManifest` du guide, copiée en entier : `UIApplicationSupportsMultipleScenes` à false, et une configuration `UIWindowSceneSessionRoleApplication` avec `UISceneClassName` `UIWindowScene`, `UISceneDelegateClassName` `FlutterSceneDelegate`, `UISceneConfigurationName` `flutter` et `UISceneStoryboardFile` `Main` (21 lignes).

**4. `uni_links` est remplacé par `app_links`.** Corrige les 3 blocages de `uni_links` : `AGP9-NAMESPACE-MISSING`, `SPM-MISSING` et `UISCENE-APP-DELEGATE-ONLY` (il n'écoute que les événements de lien de l'app delegate, qu'UIScene n'envoie plus). Le scan dit « no ready version yet », car la 0.5.1 est la dernière. pub.dev marque `uni_links` comme abandonné et désigne `app_links` comme remplaçant, et `ready check app_links` montre la 7.2.2 prête pour les cinq migrations.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
-  uni_links: ^0.5.1
+  app_links: ^7.2.2
--- a/lib/main.dart
+++ b/lib/main.dart
-import 'package:uni_links/uni_links.dart';
+import 'package:app_links/app_links.dart';
@@
-  StreamSubscription<Uri?>? _links;
+  StreamSubscription<Uri>? _links;
@@
-    _links = uriLinkStream.listen(_open);
-    getInitialUri().then(_open);
+    // app_links also sends the link that opened the app.
+    _links = AppLinks().uriLinkStream.listen(_open);
```

**5. `fluttertoast` passe de 8.2.12 à 10.0.3.** Corrige `AGP9-KGP-APPLIED`, `SPM-MISSING` et le `MUI-LEGACY-IMPORT` du paquet. Le scan `--online` a trouvé cette version (`→ 10.0.3` dans le tableau), et le plan a donné la commande : `flutter pub upgrade --major-versions fluttertoast`.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
-  fluttertoast: ^8.2.12
+  fluttertoast: ^10.0.3
```

**6. L'app importe `material_ui`.** Corrige le `MUI-LEGACY-IMPORT` de l'app (le Material du SDK est déprécié depuis Flutter 3.50). Le plan dit `flutter pub add material_ui`, puis `dart fix --apply --code=migrate_design_widgets`. Sur cette app, ça fait une dépendance et une ligne d'import.

```diff
--- a/pubspec.yaml
+++ b/pubspec.yaml
+  material_ui: ^1.14.0
--- a/lib/main.dart
+++ b/lib/main.dart
-import 'package:flutter/material.dart';
+import 'package:material_ui/material_ui.dart';
```

Au total : 8 fichiers, environ 70 lignes changées, dont 21 pour l'entrée de l'`Info.plist`. Dans le code Dart, seuls les imports et l'écoute des liens ont changé.

## 4. Après

```text
$ ready scan --online
 quote_app 2.3.0+41
 ~/apps/quote_app
 Flutter >=3.47.0 (pubspec) · AGP 9.3.1 · Gradle 9.5.0 · built-in Kotlin: off · iOS 13.0 ·
 SwiftPM in Xcode: no · SwiftPM disabled in pubspec

 Summary
  ●  16 KB pages              ready
  ✖  AGP 9 / built-in Kotlin  2 blockers
  ✖  Swift Package Manager    1 blocker · 1 warning
  ▲  UIScene lifecycle        1 warning
  ●  material_ui              ready

 Plugins with native code
  Package          Version   16KB       AGP9       SwiftPM    UIScene    material_ui  Latest
  quote_app (app)  2.3.0+41  ·          ✖ blocker  ▲ warning  ● ready    ● ready
  app_links        7.2.2     ● ready    ● ready    ● ready    ● ready    ·
  flutter_tts      4.2.5     ● ready    ✖ blocker  ✖ blocker  ● ready    ·            up to date
  fluttertoast     10.0.3    ● ready    ● ready    ● ready    ▲ warning  ● ready      up to date

 Blockers
  quote_app 2.3.0+41
    ✖ APP-KGP-APPLIED  The app module applies kotlin-android
  flutter_tts 4.2.5  → no ready version yet
    ✖ AGP9-KGP-APPLIED  Applies the Kotlin Gradle Plugin (kotlin-android)
    ✖ SPM-MISSING  ios: no Package.swift (CocoaPods only)
    ✖ SPM-MISSING  macos: no Package.swift (CocoaPods only)
```

**Ce qui reste, honnêtement :**

- **`flutter_tts` 4.2.5** est la dernière version, et elle applique encore `kotlin-android` et n'a pas de `Package.swift`. Elle compile aujourd'hui avec le Kotlin intégré désactivé et via CocoaPods. Pour aller plus loin : demande aux mainteneurs, utilise un fork (`ready explain AGP9-KGP-APPLIED` donne le changement exact) ou remplace le plugin. Relance `ready check flutter_tts` de temps en temps.
- **Le `kotlin-android` de l'app** et **`enable-swift-package-manager: false`** restent tant que `flutter_tts` ne bouge pas. Le plan garde ces étapes pour plus tard : activer le Kotlin intégré et retirer `kotlin-android` en un seul changement, puis Swift Package Manager.
- **`fluttertoast` 10.0.3** utilise des API iOS mono-fenêtre qu'UIScene déprécie (`UISCENE-DEPRECATED-WINDOW-API`). C'est un avertissement : rien ne casse aujourd'hui.
- **« Next step: Check that Flutter is 3.50.2 or later »** reste en tête des deux plans, parce qu'aucun SDK Flutter n'était installé ici. Sur ta machine, après `flutter pub get`, le scan lit ta version.

## 5. Ce que seul un vrai build peut confirmer

FlutterReady lit des fichiers. Il ne lance ni Gradle ni Xcode. Avec Flutter 3.50.2 ou plus récent, lance `ready verify-build` (ou `flutter build apk --debug` et `flutter build ios --no-codesign --debug`) pour prouver que la config Android ci-dessus compile, avec le Kotlin intégré désactivé et `flutter_tts` encore sur le plugin Gradle Kotlin. Ensuite, lance l'app sur un iPhone et ouvre un lien `quoteapp://`, app fermée puis app ouverte, pour vérifier `app_links` et le method channel sous UIScene. Pour les pages de 16 Ko, vérifie l'APK de release avec `zipalign -c -P 16 -v 4`.

## 6. Le reproduire

Vérifie toi-même chaque affirmation sur les paquets, en ligne, en quelques secondes chacune :

```sh
ready check uni_links            # 3 blocages, dont UISCENE-APP-DELEGATE-ONLY
ready check app_links            # prêt pour les cinq migrations
ready check fluttertoast@8.2.12  # blocages AGP9 et SwiftPM
ready check fluttertoast         # 10.0.3 : un avertissement UIScene
ready check flutter_tts          # 4.2.5 : bloque encore AGP 9 et SwiftPM
```

Pour scanner l'app toi-même, crée une app Flutter avec les fichiers montrés dans les diffs, lance `flutter pub get`, puis `ready scan --online`. Les versions des paquets tirés par ces plugins peuvent un peu différer des nôtres, selon le jour où tu les résous.

Sans Flutter, voici ce qu'on a fait :

1. Écrit les fichiers de l'app : `pubspec.yaml`, `lib/main.dart`, les fichiers Gradle Android, `AppDelegate.swift`, `Info.plist` et un `project.pbxproj` réduit avec `IPHONEOS_DEPLOYMENT_TARGET = 13.0`.
2. Choisi la version la plus récente de chaque paquet transitif qui respecte toutes les contraintes, comme le fait pub. Avant : `flutter_tts` 4.2.5, `uni_links` 0.5.1 (`uni_links_platform_interface` 1.0.0, `uni_links_web` 0.1.0), `fluttertoast` 8.2.12, `plugin_platform_interface` 2.1.8, `meta` 1.19.0, `web` 1.1.2. Après : `flutter_tts` 4.2.5, `app_links` 7.2.2 (`app_links_linux` 1.0.5, `app_links_platform_interface` 2.0.4, `app_links_web` 1.0.5), `fluttertoast` 10.0.3, `material_ui` 1.14.0 (`cupertino_ui` 1.1.8, `collection` 1.19.1, `intl` 0.20.3, `clock` 1.1.3, `path` 1.9.1, `material_color_utilities` 0.13.1, `vector_math` 2.4.4), et les mêmes `plugin_platform_interface`, `meta` et `web`.
3. Téléchargé ces archives depuis pub.dev dans un dossier organisé comme un cache pub (`hosted/pub.dev/<nom>-<version>/`), écrit le `pubspec.lock` correspondant, et lancé :

   ```sh
   COLUMNS=100 ready scan --no-color --online --pub-cache <ce dossier> quote_app
   ```
