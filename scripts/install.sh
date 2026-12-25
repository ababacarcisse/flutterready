#!/bin/sh
# FlutterReady installer for macOS and Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
#
# What it does, in order:
#   1. Picks the release archive for this system (Linux or macOS, x86_64 or arm64).
#   2. Finds the version: FLUTTERREADY_VERSION, or the latest GitHub release.
#   3. Downloads the archive and SHA256SUMS from the GitHub release into a
#      temporary directory, over https only.
#   4. Checks the archive's SHA-256 against SHA256SUMS and stops on a mismatch.
#   5. Copies the `ready` binary to FLUTTERREADY_INSTALL_DIR or ~/.local/bin.
#   6. Prints the installed version, and how to add the directory to PATH if
#      it is not there yet.
# It never uses sudo and writes nothing outside the install directory, apart
# from the temporary directory, which it removes.
#
# Run `sh install.sh --help` for the settings.
#
# The whole script is inside main(), called on the last line, so a download
# cut short cannot run half a script.

set -eu

REPO_URL="https://github.com/ababacarcisse/flutterready"

usage() {
    cat <<'EOF'
Install FlutterReady (the `ready` command) on macOS or Linux.

Usage:
  curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh | sh
  sh install.sh [--help]

Settings (environment variables):
  FLUTTERREADY_VERSION      Version to install, for example 0.2.0 or v0.2.0.
                            Default: the latest release.
  FLUTTERREADY_INSTALL_DIR  Directory for the `ready` binary.
                            Default: $HOME/.local/bin (created if missing).
  FLUTTERREADY_NO_VERIFY=1  Skip the SHA-256 check. Not recommended: only for
                            systems with neither sha256sum nor shasum.
  FLUTTERREADY_DOWNLOAD_URL For testing the installer only: base URL that
                            holds the archives and SHA256SUMS instead of the
                            GitHub release. Needs FLUTTERREADY_VERSION.

Example, pinned version in a custom directory:
  curl -fsSL https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.sh \
    | FLUTTERREADY_VERSION=0.2.0 FLUTTERREADY_INSTALL_DIR="$HOME/bin" sh
EOF
}

say() {
    echo "flutterready: $*"
}

warn() {
    echo "flutterready: warning: $*" >&2
}

die() {
    echo "flutterready: error: $*" >&2
    exit 1
}

has() {
    command -v "$1" >/dev/null 2>&1
}

# Set in main(): "https" for real downloads, "http,https" in test mode.
ALLOWED_PROTOCOLS="https"

# download <url> <file>
download() {
    if has curl; then
        curl --proto "=$ALLOWED_PROTOCOLS" --tlsv1.2 -fsSL --retry 3 -o "$2" "$1" ||
            die "download failed: $1"
    elif has wget; then
        # GNU wget can refuse plain http, redirects included; BusyBox wget
        # (Alpine) has no such option, but every URL here starts with https.
        if [ "$ALLOWED_PROTOCOLS" = https ] && wget --help 2>&1 | grep -q -- '--https-only'; then
            wget -q --https-only -O "$2" "$1" || die "download failed: $1"
        else
            wget -q -O "$2" "$1" || die "download failed: $1"
        fi
    else
        die "need curl or wget to download FlutterReady"
    fi
}

# Print the tag of the latest release (for example v0.2.0).
# https://github.com/<repo>/releases/latest redirects to .../releases/tag/<tag>:
# follow the redirect and read the tag from the final URL. No API call, so no
# rate limit and no JSON parsing.
latest_tag() {
    url="$REPO_URL/releases/latest"
    if has curl; then
        final=$(curl --proto '=https' --tlsv1.2 -fsSLI -o /dev/null -w '%{url_effective}' "$url") ||
            die "could not reach $url"
    elif has wget; then
        # wget has no "final URL" output: take the last Location header
        # (GNU wget prints "Location: <url> [following]").
        final=$(wget -S --spider "$url" 2>&1 | sed -n 's/^ *[Ll]ocation: *\([^ ]*\).*/\1/p' | tail -n 1 | tr -d '\r')
        [ -n "$final" ] || die "could not reach $url"
    else
        die "need curl or wget to download FlutterReady"
    fi
    case "$final" in
        */releases/tag/*) echo "${final##*/releases/tag/}" ;;
        *) die "no FlutterReady release found at $REPO_URL/releases" ;;
    esac
}

# Print the Rust target triple of the release build for this system.
detect_target() {
    os=$(uname -s)
    arch=$(uname -m)
    case "$arch" in
        x86_64 | amd64) arch=x86_64 ;;
        aarch64 | arm64) arch=aarch64 ;;
        *) die "unsupported CPU '$arch'. Build from source: cargo install --git $REPO_URL --locked" ;;
    esac
    case "$os" in
        Linux)
            # Static musl builds: they run on any distribution, Alpine included.
            echo "$arch-unknown-linux-musl"
            ;;
        Darwin)
            # A shell running under Rosetta reports x86_64 on Apple silicon:
            # install the native arm64 build anyway.
            if [ "$arch" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || true)" = 1 ]; then
                arch=aarch64
            fi
            echo "$arch-apple-darwin"
            ;;
        MINGW* | MSYS* | CYGWIN*)
            die "on Windows, use PowerShell: irm https://raw.githubusercontent.com/ababacarcisse/flutterready/main/scripts/install.ps1 | iex"
            ;;
        *) die "unsupported system '$os'. Build from source: cargo install --git $REPO_URL --locked" ;;
    esac
}

# Print the SHA-256 of a file, or nothing if no tool is available.
sha256_of() {
    if has sha256sum; then
        sha256sum "$1" | awk '{ print $1 }'
    elif has shasum; then
        shasum -a 256 "$1" | awk '{ print $1 }'
    fi
}

# verify <archive path> <archive name> <SHA256SUMS path>
verify() {
    # Lines are "<hash>  <name>" (or "<hash> *<name>" in binary mode).
    expected=$(awk -v f="$2" '$2 == f || $2 == "*" f { print $1; exit }' "$3")
    [ -n "$expected" ] || die "$2 is not listed in SHA256SUMS"
    expected=$(echo "$expected" | tr 'A-F' 'a-f')
    case "$expected" in
        *[!0-9a-f]*) die "SHA256SUMS has an invalid hash for $2: $expected" ;;
    esac
    [ ${#expected} -eq 64 ] || die "SHA256SUMS has an invalid hash for $2: $expected"
    actual=$(sha256_of "$1")
    if [ -z "$actual" ]; then
        die "need sha256sum or shasum to check the download (or set FLUTTERREADY_NO_VERIFY=1 to skip the check, at your own risk)"
    fi
    if [ "$expected" != "$actual" ]; then
        die "checksum mismatch for $2: expected $expected, got $actual. Nothing was installed."
    fi
    say "checksum OK ($actual)"
}

# Print how to put <dir> on PATH, unless it is there already.
path_hint() {
    case ":${PATH:-}:" in
        *":$1:"*) return 0 ;;
    esac
    # The line to add, with $PATH left for the shell to expand later.
    line="export PATH=\"$1:\$PATH\""
    echo
    say "$1 is not on your PATH yet."
    echo
    echo "  To use 'ready' in this terminal now:"
    echo "    $line"
    echo
    echo "  To keep it for new terminals, run the line for your shell, then open a new terminal:"
    # Start with the user's login shell, the most likely one.
    case "${SHELL:-}" in
        */zsh) rc=.zshrc ;;
        */bash) rc=.bashrc ;;
        */fish) rc="" ;;
        *) rc=.profile ;;
    esac
    if [ -n "$rc" ]; then
        echo "    echo '$line' >> ~/$rc"
    else
        echo "    fish_add_path \"$1\""
    fi
    echo
    echo "  Other shells:"
    echo "    zsh:      echo '$line' >> ~/.zshrc"
    echo "    bash:     echo '$line' >> ~/.bashrc   (macOS: ~/.bash_profile)"
    echo "    sh, dash: echo '$line' >> ~/.profile"
    echo "    fish:     fish_add_path \"$1\""
    echo
}

main() {
    case "${1:-}" in
        -h | --help)
            usage
            return 0
            ;;
        '') ;;
        *)
            usage >&2
            die "unknown argument: $1"
            ;;
    esac

    target=$(detect_target)

    # Version and tag. The archive name carries the version without the "v".
    if [ -n "${FLUTTERREADY_VERSION:-}" ]; then
        version=${FLUTTERREADY_VERSION#v}
    elif [ -n "${FLUTTERREADY_DOWNLOAD_URL:-}" ]; then
        die "FLUTTERREADY_DOWNLOAD_URL needs FLUTTERREADY_VERSION"
    else
        tag=$(latest_tag)
        version=${tag#v}
    fi
    # The version goes into file names and URLs: plain characters only.
    case "$version" in
        '' | *[!0-9A-Za-z.-]*) die "invalid version '$version'" ;;
    esac
    tag="v$version"

    if [ -n "${FLUTTERREADY_DOWNLOAD_URL:-}" ]; then
        # Test mode: a local server may use plain http.
        base=${FLUTTERREADY_DOWNLOAD_URL%/}
        ALLOWED_PROTOCOLS="http,https"
        warn "test mode: downloading from $base instead of the GitHub release"
    else
        base="$REPO_URL/releases/download/$tag"
    fi

    if [ -n "${FLUTTERREADY_INSTALL_DIR:-}" ]; then
        install_dir=$FLUTTERREADY_INSTALL_DIR
    else
        [ -n "${HOME:-}" ] || die "HOME is not set; set FLUTTERREADY_INSTALL_DIR"
        install_dir="$HOME/.local/bin"
    fi

    archive="ready-$version-$target.tar.gz"
    say "installing FlutterReady $version ($target) into $install_dir"

    tmp=$(mktemp -d 2>/dev/null || mktemp -d -t flutterready)
    # Remove the temporary directory however the script ends. The signal
    # traps call exit, which runs the EXIT trap (some shells skip it when a
    # signal kills them).
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 141' PIPE
    trap 'exit 143' TERM

    say "downloading $base/$archive"
    if ! (download "$base/$archive" "$tmp/$archive"); then
        die "is $version a published release? See $REPO_URL/releases"
    fi

    if [ "${FLUTTERREADY_NO_VERIFY:-}" = 1 ]; then
        warn "**************************************************************"
        warn "FLUTTERREADY_NO_VERIFY=1: the download is NOT checked."
        warn "You are installing a binary whose integrity is unknown."
        warn "**************************************************************"
    else
        download "$base/SHA256SUMS" "$tmp/SHA256SUMS"
        verify "$tmp/$archive" "$archive" "$tmp/SHA256SUMS"
    fi

    tar -xzf "$tmp/$archive" -C "$tmp" || die "could not extract $archive"
    binary="$tmp/ready-$version-$target/ready"
    [ -f "$binary" ] || die "$archive does not contain ready-$version-$target/ready"

    mkdir -p "$install_dir" || die "could not create $install_dir"
    # Absolute path, so the messages and the PATH line below are exact.
    install_dir=$(CDPATH='' cd -- "$install_dir" && pwd)
    # Copy next to the destination, then rename: the switch is atomic, and it
    # works even while an old `ready` is running.
    cp "$binary" "$install_dir/.ready.tmp.$$" || die "could not write to $install_dir"
    chmod 755 "$install_dir/.ready.tmp.$$"
    mv -f "$install_dir/.ready.tmp.$$" "$install_dir/ready"

    # Files downloaded by a browser get a quarantine flag on macOS; curl does
    # not set it, but clear it in case the archive was fetched another way.
    if [ "$(uname -s)" = Darwin ] && has xattr; then
        xattr -d com.apple.quarantine "$install_dir/ready" 2>/dev/null || true
    fi

    if installed=$("$install_dir/ready" --version 2>&1); then
        say "installed $installed at $install_dir/ready"
    else
        die "$install_dir/ready was installed but does not run: $installed"
    fi

    # Warn when another `ready` comes first on PATH.
    found=$(command -v ready 2>/dev/null || true)
    if [ -n "$found" ] && [ "$found" != "$install_dir/ready" ]; then
        warn "another 'ready' comes first on your PATH: $found"
    fi
    path_hint "$install_dir"
    say "next: cd into a Flutter app and run 'ready scan'"
}

main "$@"
