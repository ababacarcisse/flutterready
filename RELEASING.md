# Releasing FlutterReady

A release is a `vX.Y.Z` tag. Pushing the tag runs [.github/workflows/release.yml](.github/workflows/release.yml), which builds the binaries, publishes the GitHub release and checks the one-line installers against it. You only prepare the version and push the tag.

## What a release contains

| File | For |
|---|---|
| `ready-X.Y.Z-x86_64-unknown-linux-musl.tar.gz` | Linux x86_64 (static, any distribution) |
| `ready-X.Y.Z-aarch64-unknown-linux-musl.tar.gz` | Linux arm64 (static) |
| `ready-X.Y.Z-x86_64-apple-darwin.tar.gz` | macOS Intel |
| `ready-X.Y.Z-aarch64-apple-darwin.tar.gz` | macOS Apple silicon |
| `ready-X.Y.Z-x86_64-pc-windows-msvc.zip` | Windows x86_64 (and Windows on ARM, under emulation) |
| `SHA256SUMS` | SHA-256 of every archive, read by the installers |
| `flutterready.rb` | Homebrew formula for the tap |

Each archive holds one directory, `ready-X.Y.Z-<target>/`, with the binary, `LICENSE`, `NOTICE` and `README.md`.

[scripts/package.sh](scripts/package.sh) is the only place that decides these names. The release workflow and the CI installer tests call it. [scripts/install.sh](scripts/install.sh), [scripts/install.ps1](scripts/install.ps1) and [scripts/homebrew_formula.py](scripts/homebrew_formula.py) rebuild the same names on the user's side. If you change a name, change all of them in the same commit; the `install scripts` CI job catches a mismatch.

## Before the first release

Merge the branch that adds the installers into `main`. The verify job runs the real one-liners, which download the scripts from `main`.

## Step by step

Replace `0.3.0` with the new version. Work on an up-to-date `main`.

1. **Bump the version** in `Cargo.toml` (`version = "0.3.0"` in `[package]`), then refresh `Cargo.lock`:

   ```sh
   cargo update -p flutterready
   git diff Cargo.toml Cargo.lock   # only the flutterready version changes
   ```

2. **Write the changelog.** In `CHANGELOG.md`, make sure there is a `## 0.3.0 (YYYY-MM-DD)` section with today's date, not `(unreleased)`. Its body becomes the release notes. Preview them:

   ```sh
   python3 -I scripts/changelog_section.py 0.3.0
   ```

   A missing section or an `unreleased` heading only gives a warning (the notes then point to `CHANGELOG.md`), so check the preview.

3. **Run the checks**, the same as CI:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test --locked
   ```

4. **Commit and push** to `main`:

   ```sh
   git commit -am "Release 0.3.0"
   git push origin main
   ```

   That push is enough. The release workflow sees that `Cargo.toml` has a version with no tag yet, runs the tests, builds the binaries, then creates the tag `v0.3.0` on that commit and publishes the release. You can do this from the GitHub web or mobile app too: edit `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`, and commit to `main`.

   A push to `main` whose version is already tagged releases nothing: the workflow stops after its first job.

5. **Or tag by hand**, if you prefer to choose the commit yourself. The tag must be `v` plus the exact `Cargo.toml` version, or the workflow stops at once.

   ```sh
   git tag -a v0.3.0 -m "FlutterReady 0.3.0"
   git push origin v0.3.0
   ```

   A version with a suffix, such as `0.3.0-rc.1` and tag `v0.3.0-rc.1`, becomes a pre-release. It is never marked "latest", so the installers keep installing the previous release unless `FLUTTERREADY_VERSION` asks for it.

## What the workflow does

1. **decide what to release** (`prepare`): on a push to `main`, the tag is `v` plus the `Cargo.toml` version, and the run stops here if that tag exists. On a tag push or a manual run, the tag must look like `vX.Y.Z` and match `Cargo.toml`. It also previews the release notes and shows a warning on the run if the changelog section is missing.
2. **test** (`test`): `cargo test --locked`, so nothing is released from code that fails its tests.
3. **build** (five jobs in parallel): `cargo build --release --locked --target <target>` on

   | Target | Runner |
   |---|---|
   | `x86_64-unknown-linux-musl` | `ubuntu-latest`, with `musl-tools` |
   | `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm`, with `musl-tools` |
   | `x86_64-apple-darwin` | `macos-latest` (cross-compiled from Apple silicon) |
   | `aarch64-apple-darwin` | `macos-latest` |
   | `x86_64-pc-windows-msvc` | `windows-latest` |

   Each job runs `ready --version` and `ready explain AGP9-KGP-APPLIED` on the binary it built (the x86_64 macOS binary only if Rosetta is there), checks that Linux binaries are static, and packages the archive with `scripts/package.sh`.
4. **publish the GitHub release** (`publish`, the only job allowed to write): checks that the five archives are there, writes `SHA256SUMS`, the Homebrew formula and the notes (changelog section plus install commands), then runs `gh release create`. On a push to `main` this also creates the tag on the tested commit; a tag made by the workflow starts no other run. The release is marked latest unless it is a pre-release. If the release already exists (a re-run), it replaces the files and the notes instead.
5. **verify** (after publishing): on `ubuntu-latest`, `ubuntu-24.04-arm`, `macos-latest`, `macos-15-intel` and `windows-latest`, runs the real one-line installers from `main`, pinned to the tag, and checks that `ready --version` prints the new version. It also installs the latest release without a pin, installs on Alpine (BusyBox, no curl), and on Windows runs both PowerShell 7 and Windows PowerShell 5.1.

## Check the release

- The run: **Actions** tab, workflow **Release**. The summary page lists `SHA256SUMS`.
- The release: <https://github.com/ababacarcisse/flutterready/releases>. It should have the seven files above.
- From your own machine:

  ```sh
  curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
  ready --version
  ```

## When something fails

- **check the tag fails**: the tag and `Cargo.toml` disagree. Delete the tag, fix, then tag again:

  ```sh
  git push --delete origin v0.3.0
  git tag -d v0.3.0
  ```

- **A build fails before publishing**: nothing was published. Fix the problem on `main`, then move the tag to the fixed commit (delete it as above, tag again, push) or release a new patch version.
- **A flaky failure** (network, runner): open the run and use **Re-run failed jobs**.
- **Run it again for an existing tag**: **Actions**, **Release**, **Run workflow**, and type the tag (for example `v0.3.0`). It rebuilds from the tag and replaces the files of the existing release. With the GitHub CLI: `gh workflow run release.yml -f tag=v0.3.0`.
- **verify fails after publishing**: the release is out but an installer does not work with it. Fix the installer on `main` and re-run the verify jobs. If the binaries themselves are broken, delete the release (or mark it as a pre-release so that "latest" goes back to the previous one) and publish a patch version.
- **Immutable releases**: if the repository has GitHub's immutable releases setting on, a published release cannot get new files. A re-run then fails at the upload: release a new patch version instead.

## Homebrew tap

The formula is generated for each release (`flutterready.rb`, from [packaging/homebrew/flutterready.rb.template](packaging/homebrew/flutterready.rb.template)). It installs the macOS and Linux archives for Intel and ARM and tests `ready --version`. Homebrew needs it in a tap repository.

Once, create the tap:

1. On GitHub, create a public repository named **`homebrew-tap`** under `ababacarcisse` (the `homebrew-` prefix is required). Add a short README.
2. Clone it and create a `Formula` directory.

For each release:

```sh
cd homebrew-tap
gh release download v0.3.0 --repo ababacarcisse/flutterready --pattern flutterready.rb --dir Formula --clobber
git add Formula/flutterready.rb
git commit -m "flutterready 0.3.0"
git push
```

Or generate it locally from the release's `SHA256SUMS`:

```sh
gh release download v0.3.0 --repo ababacarcisse/flutterready --pattern SHA256SUMS
python3 -I scripts/homebrew_formula.py v0.3.0 SHA256SUMS -o ../homebrew-tap/Formula/flutterready.rb
```

Check it on a Mac (or Linux with Homebrew):

```sh
brew install --build-from-source ./Formula/flutterready.rb   # or: brew install ababacarcisse/tap/flutterready
brew test flutterready
brew audit --strict --online flutterready
```

Users then install with:

```sh
brew install ababacarcisse/tap/flutterready
```

and upgrade with `brew upgrade flutterready`. Once the tap is live, add this command to [docs/install.md](docs/install.md).
