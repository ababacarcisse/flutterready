# Installing FlutterReady

FlutterReady is one program, `ready`. It has no runtime dependency: no Rust, no Dart, no Java. You only need Flutter for the commands that build your app (`ready verify-build`).

[Version française plus bas](#installation-français).

- [Quick install](#quick-install)
- [What the installers do](#what-the-installers-do)
- [Settings](#settings)
- [Supported systems](#supported-systems)
- [Install from a script, CI or an AI agent](#install-from-a-script-ci-or-an-ai-agent)
- [Manual download](#manual-download)
- [Build from source](#build-from-source)
- [Update FlutterReady](#update-flutterready)
- [Uninstall](#uninstall)
- [Troubleshooting](#troubleshooting)

## Quick install

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

Windows (PowerShell 5.1 or 7, no administrator rights needed):

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Then open a new terminal and check:

```sh
ready --version
```

It prints `ready` and the version, for example `ready 0.4.0`. Next step: go to a Flutter app and run `ready scan`. The [user guide](en/guide.md) explains the results.

## What the installers do

Both scripts are short and commented. Read them before you run them if you like: [install.sh](../scripts/install.sh), [install.ps1](../scripts/install.ps1). To read the exact file you will run:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh -o install.sh
less install.sh
sh install.sh
```

Step by step, `install.sh` (macOS and Linux):

1. Picks the archive for your system and CPU (see [Supported systems](#supported-systems)).
2. Finds the version: `FLUTTERREADY_VERSION`, or the latest release. The latest release is read from the redirect of `https://github.com/ababacarcisse/flutterready/releases/latest`. There is no GitHub API call, so there is no rate limit.
3. Downloads the archive and `SHA256SUMS` from the GitHub release, over HTTPS only, into a temporary directory.
4. Checks the archive's SHA-256 against `SHA256SUMS` with `sha256sum` or `shasum -a 256`. On a mismatch it stops and installs nothing.
5. Copies `ready` to `~/.local/bin` (or `FLUTTERREADY_INSTALL_DIR`). It creates the directory if needed. The old binary is replaced in one atomic rename.
6. On macOS, removes the quarantine flag if one is set.
7. Runs `ready --version` and prints it. If the directory is not on your `PATH`, it prints the line to add for your shell (sh, bash, zsh or fish).

It never uses `sudo`, never edits your shell files, and removes its temporary directory, even on failure. It works with curl or wget, in any POSIX shell (bash, dash, zsh, BusyBox).

`install.ps1` (Windows) does the same steps with `Invoke-WebRequest` and `Get-FileHash`, over TLS 1.2 or later. It installs `ready.exe` to `%LOCALAPPDATA%\Programs\flutterready\bin`. It adds that directory to your **user** `PATH` (never the system `PATH`), only if it is missing, and to the current session. It runs everything in its own scope, so it leaves no variable behind in your PowerShell session, and it reports errors without closing your window.

## Settings

The installers read environment variables. All are optional.

| Variable | install.sh | install.ps1 | Meaning |
|---|---|---|---|
| `FLUTTERREADY_VERSION` | yes | yes | Version to install, `0.4.0` or `v0.4.0`. Default: the latest release. |
| `FLUTTERREADY_INSTALL_DIR` | yes | yes | Where to put the binary. Default: `~/.local/bin` or `%LOCALAPPDATA%\Programs\flutterready\bin`. |
| `FLUTTERREADY_NO_VERIFY=1` | yes | no | Skips the SHA-256 check, with a loud warning. Only for systems with neither `sha256sum` nor `shasum`. Avoid it. |
| `FLUTTERREADY_DOWNLOAD_URL` | yes | yes | For testing the installers only: a base URL that holds the archives and `SHA256SUMS`. Needs `FLUTTERREADY_VERSION`. |

Pin a version on macOS or Linux. The variables go after the `|`, on the `sh` side:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
```

Install somewhere else:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_INSTALL_DIR="$HOME/bin" sh
```

On Windows, set the variables first, in the same window:

```powershell
$env:FLUTTERREADY_VERSION = 'v0.4.0'
$env:FLUTTERREADY_INSTALL_DIR = 'C:\tools\flutterready'
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

`sh install.sh --help` lists the settings too.

## Supported systems

| System | CPU | Archive |
|---|---|---|
| Linux (any distribution, Alpine included; static binary) | x86_64 | `ready-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux | arm64 (aarch64) | `ready-<version>-aarch64-unknown-linux-musl.tar.gz` |
| macOS 11 or later | Apple silicon | `ready-<version>-aarch64-apple-darwin.tar.gz` |
| macOS 11 or later | Intel | `ready-<version>-x86_64-apple-darwin.tar.gz` |
| Windows 10 or later | x86_64 | `ready-<version>-x86_64-pc-windows-msvc.zip` |

Windows on ARM gets the x86_64 build, which runs under Windows' built-in emulation. The installer says so. Other systems: [build from source](#build-from-source).

## Install from a script, CI or an AI agent

The installers never ask a question. They exit with a non-zero code on any failure. Every line they print starts with `flutterready:`.

For repeatable results, pin the version and call the binary by its full path. You do not need to wait for a new shell.

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
"$HOME/.local/bin/ready" --version
```

In GitHub Actions, also add the directory to `PATH` for the next steps:

```yaml
- name: Install FlutterReady
  run: |
    curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
    echo "$HOME/.local/bin" >> "$GITHUB_PATH"
- run: ready scan --fail-on blocker
```

On a Windows runner, use `shell: pwsh` and add `%LOCALAPPDATA%\Programs\flutterready\bin` to `$env:GITHUB_PATH`.

## Manual download

1. Open [the releases page](https://github.com/ababacarcisse/flutterready/releases) and pick a version.
2. Download the archive for your system (see [Supported systems](#supported-systems)) and `SHA256SUMS`, into the same folder.
3. Check the archive against `SHA256SUMS` (commands below). On macOS and Linux the check prints `OK`.
4. Extract it and move `ready` (or `ready.exe`) to a folder on your `PATH`.

Linux (replace the version and the target with yours):

```sh
grep ' ready-0.4.0-x86_64-unknown-linux-musl.tar.gz$' SHA256SUMS | sha256sum -c -
tar -xzf ready-0.4.0-x86_64-unknown-linux-musl.tar.gz
mkdir -p ~/.local/bin && mv ready-0.4.0-x86_64-unknown-linux-musl/ready ~/.local/bin/
```

macOS:

```sh
grep ' ready-0.4.0-aarch64-apple-darwin.tar.gz$' SHA256SUMS | shasum -a 256 -c -
tar -xzf ready-0.4.0-aarch64-apple-darwin.tar.gz
mkdir -p ~/.local/bin && mv ready-0.4.0-aarch64-apple-darwin/ready ~/.local/bin/
xattr -d com.apple.quarantine ~/.local/bin/ready 2>/dev/null || true
```

Windows (PowerShell):

```powershell
$zip = 'ready-0.4.0-x86_64-pc-windows-msvc.zip'
$expected = (Select-String -Path SHA256SUMS -Pattern $zip -SimpleMatch).Line.Split(' ')[0]
(Get-FileHash $zip -Algorithm SHA256).Hash -eq $expected
Expand-Archive $zip -DestinationPath .
```

The check prints `True` when the file is intact. Then move `ready-0.4.0-x86_64-pc-windows-msvc\ready.exe` to a folder on your `PATH`.

Each archive holds one folder with the binary, `LICENSE`, `NOTICE` and `README.md`.

Homebrew: each release also carries a formula, `flutterready.rb`. Once the tap is published, `brew install ababacarcisse/tap/flutterready` will work. Until then, use the installer.

## Build from source

You need Rust 1.88 or later ([rustup.rs](https://rustup.rs)).

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

Add `--tag v0.4.0` for a given release. The binary goes to `~/.cargo/bin`. From a clone: `cargo install --path . --locked`.

## Update FlutterReady

New releases add rules and fix wrong results, so update from time to time. It takes one command. There is nothing to migrate and nothing to clean up.

### 1. Compare your version with the latest one

```sh
ready --version
```

It prints `ready` and the version, for example `ready 0.4.0`. The latest release is at the top of [the latest release page](https://github.com/ababacarcisse/flutterready/releases/latest).

To print the latest version in a terminal (no `jq`, no GitHub API call):

```sh
curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
```

It prints the tag, for example `v0.4.0`. It reads the redirect of the latest release page, the same way the installer does. If it prints nothing, GitHub could not be reached or has no release.

Windows (PowerShell):

```powershell
$r = (Invoke-WebRequest https://github.com/ababacarcisse/flutterready/releases/latest -Method Head -UseBasicParsing).BaseResponse
if ($r.PSObject.Properties['ResponseUri']) { $r.ResponseUri.Segments[-1] } else { $r.RequestMessage.RequestUri.Segments[-1] }
```

It prints the tag too. The `if` is there because Windows PowerShell 5.1 and PowerShell 7 store the final address in different places.

### 2. Run the install command again

macOS and Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

Windows (PowerShell), then open a new terminal:

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

The installer downloads the latest release, checks its SHA-256 and replaces the old binary in place, even while an old `ready` is running. If you installed into another folder with `FLUTTERREADY_INSTALL_DIR`, set it again: without it, the new binary goes to the default folder.

### 3. Check

```sh
ready --version
```

Still the old version? Another `ready` comes first on your `PATH`: see [Updating a cargo install](#updating-a-cargo-install).

### Pin a version, or go back

Pin the version you want, with or without the `v`. For example, to go back to 0.3.0:

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.3.0 sh
```

```powershell
$env:FLUTTERREADY_VERSION = 'v0.3.0'
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
Remove-Item Env:FLUTTERREADY_VERSION
```

On Windows, the last line clears the setting, so the next update takes the latest release again. In CI, change the pinned `FLUTTERREADY_VERSION` in your workflow file when you update.

### Updating a cargo install

If you installed with `cargo install`, update the same way:

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked --force
```

`--force` replaces the installed binary. Add `--tag v0.4.0` for a given release.

**Watch out if you have two `ready` binaries.** If you once used `cargo install` and later the installer, you have `~/.cargo/bin/ready` and `~/.local/bin/ready` (on Windows, `%USERPROFILE%\.cargo\bin\ready.exe` and `%LOCALAPPDATA%\Programs\flutterready\bin\ready.exe`). Your shell runs the one that comes first on `PATH`, often the old cargo one. Check which one runs:

```sh
command -v ready
```

```powershell
Get-Command ready -All
```

`Get-Command -All` lists every `ready` in `PATH` order: the first one runs. Keep one and remove the other. To remove the cargo one:

```sh
cargo uninstall flutterready
```

Then open a new terminal (or run `hash -r` in bash and zsh) and check `ready --version` again.

### After an update

- **AI agents (MCP):** a running MCP server keeps the old binary in memory. Restart your AI client, or restart the `flutterready` server from its MCP settings, so it starts the new `ready`.
- **Skill and snippet:** a copied [skill](../skills/flutter-ready/SKILL.md) or [`AGENTS-snippet.md`](ai/AGENTS-snippet.md) does not update itself. Copy the new version if it changed.
- **Rules version:** the first line of `ready scan` shows both versions, for example `FlutterReady 0.4.0 · rules 2026.12.6`. The rules version changes when a release adds or changes rules.
- **Cache:** FlutterReady stores its analyses of pub.dev packages per rules version. After an update with new rules, packages are analysed again with the new rules. You have nothing to clear.

## Uninstall

macOS and Linux:

```sh
rm -f ~/.local/bin/ready
```

Remove the `PATH` line from your shell file if you added one for FlutterReady only.

Windows (PowerShell):

```powershell
$dir = Join-Path $env:LOCALAPPDATA 'Programs\flutterready'
Remove-Item -Recurse -Force $dir
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$kept = ($userPath -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ne "$dir\bin" }) -join ';'
[Environment]::SetEnvironmentVariable('Path', $kept, 'User')
```

If you used `FLUTTERREADY_INSTALL_DIR`, remove that folder instead.

FlutterReady also keeps a download cache for `--online`, `ready check` and `ready index`. Delete it if you want: `~/.cache/flutterready` on Linux (or `$XDG_CACHE_HOME/flutterready`), `~/Library/Caches/flutterready` on macOS, `%LOCALAPPDATA%\flutterready\cache` on Windows, or `FLUTTERREADY_CACHE` if you set it.

## Troubleshooting

**`ready: command not found` (or "not recognized" on Windows).** The install directory is not on your `PATH` yet. On macOS and Linux, the installer printed the line to add. Run it, then open a new terminal. Or call `~/.local/bin/ready` directly. On Windows, open a new terminal: windows opened before the install keep the old `PATH`.

**Another `ready` runs instead.** The installer warns when another `ready` comes first on your `PATH`. Check with `command -v ready` (macOS, Linux) or `Get-Command ready` (Windows), then remove the other one or put the install directory first. The usual case is an old `cargo install`: see [Updating a cargo install](#updating-a-cargo-install).

**macOS says the developer cannot be verified.** The binaries are not notarized. This happens only when a browser downloaded the file. The installer clears the flag for you. After a manual download, run `xattr -d com.apple.quarantine ~/.local/bin/ready`.

**`checksum mismatch`.** The download is corrupt or was changed on the way. Nothing was installed. Try again. If it keeps failing, report it (see [SECURITY.md](../SECURITY.md)). Do not use `FLUTTERREADY_NO_VERIFY=1` to get around it.

**`unsupported CPU` or `unsupported system`.** There is no prebuilt binary for your machine. [Build from source](#build-from-source).

**`no FlutterReady release found` or a 404.** Check the version on [the releases page](https://github.com/ababacarcisse/flutterready/releases). Before the first release, build from source.

**PowerShell blocks the script.** `irm ... | iex` runs the script as text, so the execution policy does not apply. If your company blocks it anyway, use the [manual download](#manual-download).

**Behind a proxy, installing.** curl and wget use `HTTPS_PROXY` (or `https_proxy`) and `NO_PROXY`. For a company CA, point curl at it with `CURL_CA_BUNDLE=/path/to/ca.pem`, and wget with `ca_certificate = /path/to/ca.pem` in `~/.wgetrc`. Windows PowerShell uses the Windows proxy settings. PowerShell 7 also reads `HTTPS_PROXY`.

**Behind a proxy, running `ready`.** Only `ready scan --online`, `ready scan --index https://...`, `ready check` and `ready index` use the network. `ready` reads `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY` (lowercase names too), and `NO_PROXY`. It does not read the Windows proxy settings, so set `HTTPS_PROXY` on Windows too. If your proxy re-signs TLS, set `FLUTTERREADY_CA_FILE` (or `SSL_CERT_FILE`) to a PEM file. That file replaces the built-in root certificates, so it must hold every CA you need: your company CA, plus the public ones if some traffic bypasses the proxy.

---

## Installation (français)

FlutterReady, c'est un seul programme : `ready`. Il ne dépend de rien : ni Rust, ni Dart, ni Java. Flutter n'est utile que pour les commandes qui compilent ton app (`ready verify-build`).

### Installation rapide

macOS et Linux :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

Windows (PowerShell 5.1 ou 7, pas besoin des droits administrateur) :

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Ouvre ensuite un nouveau terminal et vérifie :

```sh
ready --version
```

La commande affiche `ready` et la version, par exemple `ready 0.4.0`. Ensuite, va dans une app Flutter et lance `ready scan`. Le [guide](fr/guide.md) explique comment lire les résultats.

### Ce que font les scripts

Les deux scripts sont courts et commentés. Tu peux les lire avant de les lancer : [install.sh](../scripts/install.sh), [install.ps1](../scripts/install.ps1). Pour lire exactement le fichier que tu vas exécuter :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh -o install.sh
less install.sh
sh install.sh
```

Étape par étape, `install.sh` (macOS et Linux) :

1. Choisit l'archive qui correspond à ton système et à ton processeur.
2. Trouve la version : `FLUTTERREADY_VERSION`, sinon la dernière release. Il la lit dans la redirection de `https://github.com/ababacarcisse/flutterready/releases/latest`. Pas d'appel à l'API GitHub, donc pas de limite de requêtes.
3. Télécharge l'archive et `SHA256SUMS` depuis la release GitHub, uniquement en HTTPS, dans un dossier temporaire.
4. Vérifie le SHA-256 de l'archive avec `sha256sum` ou `shasum -a 256`. Si l'empreinte ne correspond pas, il s'arrête et n'installe rien.
5. Copie `ready` dans `~/.local/bin` (ou `FLUTTERREADY_INSTALL_DIR`). Il crée le dossier si besoin. L'ancien binaire est remplacé d'un coup, par un renommage atomique.
6. Sur macOS, retire l'attribut de quarantaine s'il y en a un.
7. Lance `ready --version` et affiche le résultat. Si le dossier n'est pas dans ton `PATH`, il t'affiche la ligne à ajouter pour ton shell (sh, bash, zsh ou fish).

Il n'utilise jamais `sudo`, ne modifie jamais tes fichiers de shell, et supprime son dossier temporaire, même en cas d'erreur. Il marche avec curl ou wget, dans n'importe quel shell POSIX (bash, dash, zsh, BusyBox).

`install.ps1` (Windows) fait les mêmes étapes avec `Invoke-WebRequest` et `Get-FileHash`, en TLS 1.2 minimum. Il installe `ready.exe` dans `%LOCALAPPDATA%\Programs\flutterready\bin`. Il ajoute ce dossier à ton `PATH` **utilisateur** (jamais au `PATH` système), seulement s'il n'y est pas déjà, ainsi qu'à la session en cours. Il tourne dans sa propre portée : il ne laisse aucune variable dans ta session PowerShell, et une erreur ne ferme pas ta fenêtre.

### Réglages

Les scripts lisent des variables d'environnement, toutes facultatives.

| Variable | install.sh | install.ps1 | Rôle |
|---|---|---|---|
| `FLUTTERREADY_VERSION` | oui | oui | Version à installer, `0.4.0` ou `v0.4.0`. Par défaut : la dernière release. |
| `FLUTTERREADY_INSTALL_DIR` | oui | oui | Dossier du binaire. Par défaut : `~/.local/bin` ou `%LOCALAPPDATA%\Programs\flutterready\bin`. |
| `FLUTTERREADY_NO_VERIFY=1` | oui | non | Saute la vérification SHA-256, avec un gros avertissement. Seulement pour un système sans `sha256sum` ni `shasum`. À éviter. |
| `FLUTTERREADY_DOWNLOAD_URL` | oui | oui | Pour tester les scripts uniquement : une URL qui contient les archives et `SHA256SUMS`. Demande `FLUTTERREADY_VERSION`. |

Fixer une version sur macOS ou Linux. Les variables se placent après le `|`, du côté de `sh` :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
```

Installer ailleurs :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_INSTALL_DIR="$HOME/bin" sh
```

Sur Windows, définis les variables d'abord, dans la même fenêtre :

```powershell
$env:FLUTTERREADY_VERSION = 'v0.4.0'
$env:FLUTTERREADY_INSTALL_DIR = 'C:\tools\flutterready'
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

`sh install.sh --help` affiche aussi les réglages.

### Systèmes pris en charge

| Système | Processeur | Archive |
|---|---|---|
| Linux (toutes les distributions, Alpine compris ; binaire statique) | x86_64 | `ready-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux | arm64 (aarch64) | `ready-<version>-aarch64-unknown-linux-musl.tar.gz` |
| macOS 11 ou plus récent | Apple silicon | `ready-<version>-aarch64-apple-darwin.tar.gz` |
| macOS 11 ou plus récent | Intel | `ready-<version>-x86_64-apple-darwin.tar.gz` |
| Windows 10 ou plus récent | x86_64 | `ready-<version>-x86_64-pc-windows-msvc.zip` |

Windows sur ARM reçoit la version x86_64, qui tourne grâce à l'émulation intégrée de Windows. Le script te le signale. Pour les autres systèmes, [compile depuis les sources](#depuis-les-sources).

### Depuis un script, une CI ou un agent IA

Les scripts ne posent jamais de question. Ils sortent avec un code non nul à la moindre erreur. Chaque ligne qu'ils affichent commence par `flutterready:`.

Pour un résultat reproductible, fixe la version et appelle le binaire par son chemin complet. Pas besoin d'attendre un nouveau shell.

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
"$HOME/.local/bin/ready" --version
```

Dans GitHub Actions, ajoute aussi le dossier au `PATH` pour les étapes suivantes :

```yaml
- name: Installer FlutterReady
  run: |
    curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.4.0 sh
    echo "$HOME/.local/bin" >> "$GITHUB_PATH"
- run: ready scan --fail-on blocker
```

Sur un runner Windows, utilise `shell: pwsh` et ajoute `%LOCALAPPDATA%\Programs\flutterready\bin` à `$env:GITHUB_PATH`.

### Téléchargement manuel

1. Ouvre [la page des releases](https://github.com/ababacarcisse/flutterready/releases) et choisis une version.
2. Télécharge l'archive de ton système et `SHA256SUMS`, dans le même dossier.
3. Vérifie l'archive avec `SHA256SUMS` (commandes ci-dessous). Sur macOS et Linux, la vérification affiche `OK`.
4. Décompresse-la et déplace `ready` (ou `ready.exe`) dans un dossier de ton `PATH`.

Linux (remplace la version et la cible par les tiennes) :

```sh
grep ' ready-0.4.0-x86_64-unknown-linux-musl.tar.gz$' SHA256SUMS | sha256sum -c -
tar -xzf ready-0.4.0-x86_64-unknown-linux-musl.tar.gz
mkdir -p ~/.local/bin && mv ready-0.4.0-x86_64-unknown-linux-musl/ready ~/.local/bin/
```

macOS :

```sh
grep ' ready-0.4.0-aarch64-apple-darwin.tar.gz$' SHA256SUMS | shasum -a 256 -c -
tar -xzf ready-0.4.0-aarch64-apple-darwin.tar.gz
mkdir -p ~/.local/bin && mv ready-0.4.0-aarch64-apple-darwin/ready ~/.local/bin/
xattr -d com.apple.quarantine ~/.local/bin/ready 2>/dev/null || true
```

Windows (PowerShell) :

```powershell
$zip = 'ready-0.4.0-x86_64-pc-windows-msvc.zip'
$expected = (Select-String -Path SHA256SUMS -Pattern $zip -SimpleMatch).Line.Split(' ')[0]
(Get-FileHash $zip -Algorithm SHA256).Hash -eq $expected
Expand-Archive $zip -DestinationPath .
```

La vérification affiche `True` si le fichier est intact. Déplace ensuite `ready-0.4.0-x86_64-pc-windows-msvc\ready.exe` dans un dossier de ton `PATH`.

Chaque archive contient un seul dossier avec le binaire, `LICENSE`, `NOTICE` et `README.md`.

Homebrew : chaque release contient aussi une formule, `flutterready.rb`. Quand le tap sera publié, `brew install ababacarcisse/tap/flutterready` marchera. En attendant, utilise le script.

### Depuis les sources

Il te faut Rust 1.88 ou plus récent ([rustup.rs](https://rustup.rs)).

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked
```

Ajoute `--tag v0.4.0` pour une release précise. Le binaire va dans `~/.cargo/bin`. Depuis un clone : `cargo install --path . --locked`.

### Mettre à jour FlutterReady

Chaque nouvelle version ajoute des règles et corrige des résultats faux : mets à jour de temps en temps. Une seule commande suffit. Il n'y a rien à migrer ni à nettoyer.

**1. Compare ta version avec la dernière.**

```sh
ready --version
```

La commande affiche `ready` et la version, par exemple `ready 0.4.0`. La dernière version est en haut de [la page de la dernière release](https://github.com/ababacarcisse/flutterready/releases/latest).

Pour afficher la dernière version dans un terminal (sans `jq`, sans appel à l'API GitHub) :

```sh
curl -fsSI https://github.com/ababacarcisse/flutterready/releases/latest | sed -n 's|^[Ll]ocation: .*/releases/tag/||p' | tr -d '\r'
```

Elle affiche le tag, par exemple `v0.4.0`. Elle lit la redirection de la page de la dernière release, comme le script d'installation. Si rien ne s'affiche, GitHub est injoignable ou n'a pas de release.

Windows (PowerShell) :

```powershell
$r = (Invoke-WebRequest https://github.com/ababacarcisse/flutterready/releases/latest -Method Head -UseBasicParsing).BaseResponse
if ($r.PSObject.Properties['ResponseUri']) { $r.ResponseUri.Segments[-1] } else { $r.RequestMessage.RequestUri.Segments[-1] }
```

Elle affiche aussi le tag. Le `if` est là parce que Windows PowerShell 5.1 et PowerShell 7 rangent l'adresse finale à deux endroits différents.

**2. Relance la commande d'installation.**

macOS et Linux :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
```

Windows (PowerShell), puis ouvre un nouveau terminal :

```powershell
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
```

Le script télécharge la dernière release, vérifie son SHA-256 et remplace l'ancien binaire sur place, même si un ancien `ready` tourne encore. Si tu avais installé ailleurs avec `FLUTTERREADY_INSTALL_DIR`, redéfinis-la : sans elle, le nouveau binaire va dans le dossier par défaut.

**3. Vérifie.**

```sh
ready --version
```

Toujours l'ancienne version ? Un autre `ready` passe avant dans ton `PATH` : voir plus bas, « Si tu avais installé avec cargo ».

**Fixer une version, ou revenir en arrière.** Indique la version voulue, avec ou sans `v`. Par exemple, pour revenir à la 0.3.0 :

```sh
curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | FLUTTERREADY_VERSION=v0.3.0 sh
```

```powershell
$env:FLUTTERREADY_VERSION = 'v0.3.0'
irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex
Remove-Item Env:FLUTTERREADY_VERSION
```

Sous Windows, la dernière ligne efface le réglage : la prochaine mise à jour reprendra la dernière release. Dans une CI, change le `FLUTTERREADY_VERSION` fixé dans ton workflow quand tu mets à jour.

**Si tu avais installé avec cargo.** Mets à jour de la même façon :

```sh
cargo install --git https://github.com/ababacarcisse/flutterready --locked --force
```

`--force` remplace le binaire déjà installé. Ajoute `--tag v0.4.0` pour une release précise.

Attention si tu as deux binaires `ready`. Si tu as d'abord utilisé `cargo install`, puis le script, tu as `~/.cargo/bin/ready` et `~/.local/bin/ready` (sous Windows, `%USERPROFILE%\.cargo\bin\ready.exe` et `%LOCALAPPDATA%\Programs\flutterready\bin\ready.exe`). Ton shell lance celui qui vient en premier dans le `PATH`, souvent l'ancien, celui de cargo. Vérifie lequel se lance :

```sh
command -v ready
```

```powershell
Get-Command ready -All
```

`Get-Command -All` liste chaque `ready` dans l'ordre du `PATH` : le premier est celui qui se lance. Garde-en un seul et supprime l'autre. Pour supprimer celui de cargo :

```sh
cargo uninstall flutterready
```

Ouvre ensuite un nouveau terminal (ou lance `hash -r` dans bash et zsh) et vérifie de nouveau `ready --version`.

**Après une mise à jour.**

- **Agents IA (MCP) :** un serveur MCP déjà lancé garde l'ancien binaire en mémoire. Redémarre ton client IA, ou redémarre le serveur `flutterready` depuis ses réglages MCP, pour qu'il lance le nouveau `ready`.
- **Skill et bloc à coller :** un [skill](../skills/flutter-ready/SKILL.md) ou un [`AGENTS-snippet.md`](ai/AGENTS-snippet.md) que tu as copié ne se met pas à jour tout seul. Recopie la nouvelle version s'il a changé.
- **Version des règles :** la première ligne de `ready scan` affiche les deux versions, par exemple `FlutterReady 0.4.0 · rules 2026.12.6`. La version des règles change quand une release ajoute ou modifie des règles.
- **Cache :** FlutterReady range ses analyses des paquets pub.dev par version des règles. Après une mise à jour avec de nouvelles règles, les paquets sont analysés de nouveau avec ces règles. Tu n'as rien à vider.

### Désinstaller

macOS et Linux :

```sh
rm -f ~/.local/bin/ready
```

Retire la ligne `PATH` de ton fichier de shell si tu l'avais ajoutée seulement pour FlutterReady.

Windows (PowerShell) :

```powershell
$dir = Join-Path $env:LOCALAPPDATA 'Programs\flutterready'
Remove-Item -Recurse -Force $dir
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$kept = ($userPath -split ';' | Where-Object { $_ -and $_.TrimEnd('\') -ne "$dir\bin" }) -join ';'
[Environment]::SetEnvironmentVariable('Path', $kept, 'User')
```

Si tu as utilisé `FLUTTERREADY_INSTALL_DIR`, supprime plutôt ce dossier-là.

FlutterReady garde aussi un cache de téléchargements pour `--online`, `ready check` et `ready index`. Tu peux le supprimer : `~/.cache/flutterready` sur Linux (ou `$XDG_CACHE_HOME/flutterready`), `~/Library/Caches/flutterready` sur macOS, `%LOCALAPPDATA%\flutterready\cache` sur Windows, ou `FLUTTERREADY_CACHE` si tu l'as défini.

### Dépannage

**`ready: command not found` (ou « n'est pas reconnu » sur Windows).** Le dossier d'installation n'est pas encore dans ton `PATH`. Sur macOS et Linux, le script t'a affiché la ligne à ajouter. Lance-la, puis ouvre un nouveau terminal. Tu peux aussi appeler `~/.local/bin/ready` directement. Sur Windows, ouvre un nouveau terminal : les fenêtres ouvertes avant l'installation gardent l'ancien `PATH`.

**Un autre `ready` se lance à la place.** Le script te prévient quand un autre `ready` passe avant dans ton `PATH`. Vérifie avec `command -v ready` (macOS, Linux) ou `Get-Command ready` (Windows). Supprime l'autre, ou place le dossier d'installation en premier. Le cas le plus courant, c'est un ancien `cargo install` : voir [Mettre à jour FlutterReady](#mettre-à-jour-flutterready).

**macOS dit que le développeur ne peut pas être vérifié.** Les binaires ne sont pas notarisés. Ça n'arrive que si un navigateur a téléchargé le fichier. Le script retire l'attribut pour toi. Après un téléchargement manuel, lance `xattr -d com.apple.quarantine ~/.local/bin/ready`.

**`checksum mismatch`.** Le fichier est abîmé ou a été modifié en route. Rien n'a été installé. Réessaie. Si ça continue, signale-le (voir [SECURITY.md](../SECURITY.md)). N'utilise pas `FLUTTERREADY_NO_VERIFY=1` pour passer outre.

**`unsupported CPU` ou `unsupported system`.** Il n'y a pas de binaire prêt pour ta machine. [Compile depuis les sources](#depuis-les-sources).

**`no FlutterReady release found` ou une erreur 404.** Vérifie la version sur [la page des releases](https://github.com/ababacarcisse/flutterready/releases). Avant la première release, compile depuis les sources.

**PowerShell bloque le script.** `irm ... | iex` exécute le script comme du texte, donc la politique d'exécution ne s'applique pas. Si ton entreprise le bloque quand même, passe par le [téléchargement manuel](#téléchargement-manuel).

**Derrière un proxy, pendant l'installation.** curl et wget utilisent `HTTPS_PROXY` (ou `https_proxy`) et `NO_PROXY`. Pour une autorité de certification d'entreprise, indique-la à curl avec `CURL_CA_BUNDLE=/chemin/ca.pem`, et à wget avec `ca_certificate = /chemin/ca.pem` dans `~/.wgetrc`. Windows PowerShell utilise les réglages proxy de Windows. PowerShell 7 lit aussi `HTTPS_PROXY`.

**Derrière un proxy, quand tu lances `ready`.** Seuls `ready scan --online`, `ready scan --index https://...`, `ready check` et `ready index` utilisent le réseau. `ready` lit `ALL_PROXY`, `HTTPS_PROXY` et `HTTP_PROXY` (aussi en minuscules), et `NO_PROXY`. Il ne lit pas les réglages proxy de Windows : définis `HTTPS_PROXY` sur Windows aussi. Si ton proxy re-signe le TLS, définis `FLUTTERREADY_CA_FILE` (ou `SSL_CERT_FILE`) vers un fichier PEM. Ce fichier remplace les certificats racine intégrés : il doit contenir toutes les autorités dont tu as besoin, celle de ton entreprise et les publiques si une partie du trafic contourne le proxy.
