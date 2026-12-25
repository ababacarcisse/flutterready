# Help us test FlutterReady

[Version française plus bas](#tester-flutterready-français).

- [Why outside testers matter](#why-outside-testers-matter)
- [The 5-minute test](#the-5-minute-test)
- [What to report](#what-to-report)
- [How to report](#how-to-report)
- [Privacy](#privacy)

## Why outside testers matter

FlutterReady is tested on sample apps, on a testbed app and on hundreds of pub.dev plugins. That is not the same as your app. Real apps have private plugins, git dependencies, old Gradle files, monorepos and Windows paths that no fixture covers.

One report from a real app tells us more than many fixtures:

- a **false positive** (a blocker that a real build does not show) can make a team fork a plugin for nothing;
- a **missing finding** (a build that breaks with no warning) is worse, because the report said "ready";
- an **unclear plan step** means people stop halfway.

You do not need to know Rust, and you do not need to fix anything. Running two commands and filling in one form is enough.

## The 5-minute test

**1. Install.** One command, no Rust needed ([all the ways to install](install.md)):

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

On Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Open a new terminal, then check that it works with `ready --version`.

**2. Scan your app.** Go to the folder that contains your app's `pubspec.yaml`. FlutterReady reads `pubspec.lock` and your pub cache, so get the packages first:

```sh
cd path/to/your_app
flutter pub get
ready scan
```

FlutterReady only reads files. It changes nothing in your project, and without `--online` it sends nothing anywhere. Add `--online` if you also want it to ask pub.dev whether a newer version of each plugin fixes a problem.

**3. Save the report.** The JSON report holds every finding with its file and line:

```sh
ready scan --format json > report.json
```

In Windows PowerShell 5.1, `>` writes the file in UTF-16. Use `ready scan --format json -o report.json` there; it works on every system.

**4. Read the plan.** The plan at the end of `ready scan` lists the steps in order. You do not have to apply them. We want to know whether you would know what to do. The [user guide](en/guide.md#3-read-the-plan-step-by-step) explains each step.

## What to report

The form asks for these. Short answers are fine.

- Your system, how you installed FlutterReady, `ready --version` and `flutter --version`.
- The size of your app: the number of packages in `pubspec.lock`.
- The command you ran, and whether the scan finished.
- **False positives:** the rule id (for example `AGP9-KGP-APPLIED`) and the package with its version. If you built the app, say what the build did.
- **Missing findings:** a problem that a real build showed and FlutterReady did not report.
- **Was the plan clear?** A score from 1 to 5, and the step that confused you, if any.
- **Time to first result:** from the install to the first scan, roughly.
- Anything else: what you expected, what you liked, what got in the way.

To check one result, `ready explain <RULE>` says what the rule means and links the official guide it follows. `ready verify-build` runs a real Flutter build, if you have a few more minutes.

## How to report

Open the **[Test report form](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml)** on GitHub. Attach `report.json` if you can: drag the file into the last text box.

One report per app is perfect. A report that says "it all worked" is useful too: it tells us which setups are safe.

For one precise wrong result, the [Wrong result form](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) is shorter. A security problem goes through [SECURITY.md](../SECURITY.md), not a public issue.

## Privacy

Issues on GitHub are public. Share only what you are happy to make public.

- The text and JSON reports contain **package names, versions and paths**. Paths are absolute, so they can show your user name and folder names (`/Users/you/work/client_app`). Replace them if you prefer: `~/apps/my_app` is enough for us.
- Evidence lines are quoted from build files and native sources (for example `apply plugin: 'kotlin-android'`). Read them before you paste: a build file can hold a private value. Folder and package names can be private too (a client's name, an internal plugin). Rename them in the report if you need to.
- Never paste tokens, passwords, signing keys, `key.properties`, `google-services.json` or private repository URLs.

The form has a checkbox for this: tick it only once you have checked.

---

## Tester FlutterReady (français)

- [Pourquoi des testeurs extérieurs](#pourquoi-des-testeurs-extérieurs)
- [Le test en 5 minutes](#le-test-en-5-minutes)
- [Quoi signaler](#quoi-signaler)
- [Comment signaler](#comment-signaler)
- [Vie privée](#vie-privée)

### Pourquoi des testeurs extérieurs

FlutterReady est testé sur des apps d'exemple, sur une app de test et sur des centaines de plugins pub.dev. Ce n'est pas ton app. Les vraies apps ont des plugins privés, des dépendances git, de vieux fichiers Gradle, des monorepos et des chemins Windows qu'aucune fixture ne couvre.

Un seul rapport sur une vraie app nous en apprend plus que beaucoup de fixtures :

- un **faux positif** (un blocage qu'un vrai build ne montre pas) peut pousser une équipe à forker un plugin pour rien ;
- un **problème manqué** (un build qui casse sans avertissement) est pire, parce que le rapport disait « prêt » ;
- une **étape du plan pas claire**, et les gens s'arrêtent à mi-chemin.

Tu n'as pas besoin de connaître Rust, ni de corriger quoi que ce soit. Deux commandes et un formulaire suffisent.

### Le test en 5 minutes

**1. Installe.** Une commande, sans Rust ([toutes les façons d'installer](install.md#installation-français)) :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

Sous Windows (PowerShell) :

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Ouvre un nouveau terminal, puis vérifie que ça marche avec `ready --version`.

**2. Scanne ton app.** Va dans le dossier qui contient le `pubspec.yaml` de ton app. FlutterReady lit `pubspec.lock` et ton cache pub, alors récupère d'abord les paquets :

```sh
cd chemin/vers/ton_app
flutter pub get
ready scan
```

FlutterReady ne fait que lire des fichiers. Il ne change rien dans ton projet, et sans `--online` il n'envoie rien nulle part. Ajoute `--online` si tu veux aussi qu'il demande à pub.dev si une version plus récente de chaque plugin corrige un problème.

**3. Garde le rapport.** Le rapport JSON contient chaque problème avec son fichier et sa ligne :

```sh
ready scan --format json > report.json
```

Dans Windows PowerShell 5.1, `>` écrit le fichier en UTF-16. Utilise plutôt `ready scan --format json -o report.json`, qui marche sur tous les systèmes.

**4. Lis le plan.** Le plan à la fin de `ready scan` donne les étapes dans l'ordre. Tu n'as pas besoin de les appliquer. On veut savoir si tu saurais quoi faire. Le [guide](fr/guide.md) explique chaque étape.

### Quoi signaler

Le formulaire demande ceci. Des réponses courtes suffisent.

- Ton système, comment tu as installé FlutterReady, `ready --version` et `flutter --version`.
- La taille de ton app : le nombre de paquets dans `pubspec.lock`.
- La commande lancée, et si le scan est allé au bout.
- **Faux positifs :** l'id de la règle (par exemple `AGP9-KGP-APPLIED`) et le paquet avec sa version. Si tu as compilé l'app, dis ce qu'a fait le build.
- **Problèmes manqués :** un problème qu'un vrai build a montré et que FlutterReady n'a pas signalé.
- **Le plan était-il clair ?** Une note de 1 à 5, et l'étape qui t'a perdu, s'il y en a une.
- **Temps jusqu'au premier résultat :** de l'installation au premier scan, à peu près.
- Le reste : ce que tu attendais, ce qui t'a plu, ce qui t'a gêné.

Pour vérifier un résultat, `ready explain <RÈGLE>` dit ce que la règle veut dire et donne le lien du guide officiel qu'elle suit. `ready verify-build` lance un vrai build Flutter, si tu as quelques minutes de plus.

### Comment signaler

Ouvre le **[formulaire Test report](https://github.com/ababacarcisse/flutterready/issues/new?template=test-report.yml)** sur GitHub. Le formulaire est en anglais, mais tu peux répondre en français. Joins `report.json` si tu peux : glisse le fichier dans la dernière zone de texte.

Un rapport par app, c'est parfait. Un rapport qui dit « tout a marché » est utile aussi : il nous dit quelles configurations sont sûres.

Pour un seul résultat faux et précis, le [formulaire Wrong result](https://github.com/ababacarcisse/flutterready/issues/new?template=wrong-result.yml) est plus court. Un problème de sécurité passe par [SECURITY.md](../SECURITY.md), pas par un ticket public.

### Vie privée

Les tickets GitHub sont publics. Ne partage que ce que tu acceptes de rendre public.

- Les rapports texte et JSON contiennent des **noms de paquets, des versions et des chemins**. Les chemins sont absolus : ils peuvent montrer ton nom d'utilisateur et le nom de tes dossiers (`/Users/toi/travail/app_client`). Remplace-les si tu préfères : `~/apps/mon_app` nous suffit.
- Les lignes de preuve sont citées depuis les fichiers de build et les sources natives (par exemple `apply plugin: 'kotlin-android'`). Relis-les avant de coller : un fichier de build peut contenir une valeur privée. Le nom de tes dossiers ou de tes paquets peut aussi être privé (le nom d'un client, un plugin interne). Renomme-les dans le rapport si besoin.
- Ne colle jamais de jetons, de mots de passe, de clés de signature, de `key.properties`, de `google-services.json` ni d'URL de dépôts privés.

Le formulaire a une case à cocher pour ça : coche-la seulement une fois que tu as vérifié.
