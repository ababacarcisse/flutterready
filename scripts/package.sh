#!/bin/sh
# Packaging for FlutterReady release archives.
#
# This script is the one place that decides what a release archive is called
# and what it contains. Both .github/workflows/release.yml and the installer
# tests in .github/workflows/ci.yml call it, so they always agree.
#
# The installers (scripts/install.sh, scripts/install.ps1) and
# scripts/homebrew_formula.py rebuild the same names on the user's side:
#
#   ready-<version>-<target>.tar.gz   Linux and macOS
#   ready-<version>-<target>.zip      Windows
#
# Each archive holds one directory, ready-<version>-<target>/, with the
# binary (ready or ready.exe), LICENSE, NOTICE and README.md.
#
# Usage:
#   scripts/package.sh version
#       Print the package version from Cargo.toml (for example 0.2.0).
#   scripts/package.sh name <version> <target>
#       Print the archive file name.
#   scripts/package.sh archive <version> <target> <binary> <out-dir>
#       Build the archive in <out-dir> and print its path.
#   scripts/package.sh sums <dir>
#       Write <dir>/SHA256SUMS for every archive in <dir>.
#
# Run it from the repository root. POSIX sh; also runs in Git Bash on Windows.
set -eu

die() {
    echo "package.sh: $*" >&2
    exit 1
}

# Versions and targets end up in file names and URLs: allow only plain
# characters so nothing can escape the output directory.
check_word() {
    case "$2" in
        '' | *[!0-9A-Za-z._-]*) die "invalid $1: '$2'" ;;
    esac
}

is_windows_target() {
    case "$1" in
        *-windows-*) return 0 ;;
        *) return 1 ;;
    esac
}

archive_name() {
    if is_windows_target "$2"; then
        echo "ready-$1-$2.zip"
    else
        echo "ready-$1-$2.tar.gz"
    fi
}

cmd_version() {
    [ -f Cargo.toml ] || die "Cargo.toml not found; run from the repository root"
    # The first `version = "..."` line inside the [package] table.
    v=$(awk -F'"' '
        /^\[/ { section = $0 }
        section == "[package]" && /^version[ \t]*=/ { print $2; exit }
    ' Cargo.toml)
    [ -n "$v" ] || die "no version in the [package] table of Cargo.toml"
    echo "$v"
}

cmd_archive() {
    version=$1 target=$2 binary=$3 out=$4
    check_word version "$version"
    check_word target "$target"
    [ -f "$binary" ] || die "binary not found: $binary"
    for f in LICENSE NOTICE README.md; do
        [ -f "$f" ] || die "$f not found; run from the repository root"
    done

    name=$(archive_name "$version" "$target")
    dir="ready-$version-$target"
    exe=ready
    if is_windows_target "$target"; then exe=ready.exe; fi

    mkdir -p "$out"
    out_abs=$(cd "$out" && pwd)
    stage=$(mktemp -d)
    # Remove the staging directory however the script ends.
    trap 'rm -rf "$stage"' EXIT

    mkdir "$stage/$dir"
    cp "$binary" "$stage/$dir/$exe"
    chmod 755 "$stage/$dir/$exe"
    cp LICENSE NOTICE README.md "$stage/$dir/"
    rm -f "$out_abs/$name"

    # Archive from inside the staging directory with relative names, so the
    # archive holds exactly one top-level directory and no build paths.
    if is_windows_target "$target"; then
        if command -v 7z >/dev/null 2>&1; then
            (cd "$stage" && 7z a -tzip -bso0 -bsp0 "$name" "$dir") || die "7z failed"
        elif command -v pwsh >/dev/null 2>&1; then
            (cd "$stage" && pwsh -NoProfile -NonInteractive -Command \
                "Compress-Archive -Path '$dir' -DestinationPath '$name'") || die "Compress-Archive failed"
        else
            die "need 7z or pwsh to build a zip archive"
        fi
    else
        (cd "$stage" && tar -czf "$name" "$dir") || die "tar failed"
    fi
    mv "$stage/$name" "$out_abs/$name"
    echo "$out/$name"
}

cmd_sums() {
    dir=$1
    [ -d "$dir" ] || die "not a directory: $dir"
    if command -v sha256sum >/dev/null 2>&1; then
        hash_cmd="sha256sum"
    elif command -v shasum >/dev/null 2>&1; then
        hash_cmd="shasum -a 256"
    else
        die "need sha256sum or shasum"
    fi
    # Hash from inside the directory so each line is "<hash>  <file name>",
    # the format `sha256sum -c` and the installers read.
    (
        cd "$dir"
        found=0
        for f in ready-*.tar.gz ready-*.zip; do
            [ -f "$f" ] || continue
            found=1
            $hash_cmd "$f"
        done
        [ "$found" = 1 ] || die "no ready-* archives in $dir"
    ) >"$dir/SHA256SUMS.tmp"
    mv "$dir/SHA256SUMS.tmp" "$dir/SHA256SUMS"
    cat "$dir/SHA256SUMS"
}

[ $# -ge 1 ] || die "usage: package.sh version | name <version> <target> | archive <version> <target> <binary> <out-dir> | sums <dir>"
command=$1
shift
case "$command" in
    version)
        [ $# -eq 0 ] || die "usage: package.sh version"
        cmd_version
        ;;
    name)
        [ $# -eq 2 ] || die "usage: package.sh name <version> <target>"
        check_word version "$1"
        check_word target "$2"
        archive_name "$1" "$2"
        ;;
    archive)
        [ $# -eq 4 ] || die "usage: package.sh archive <version> <target> <binary> <out-dir>"
        cmd_archive "$1" "$2" "$3" "$4"
        ;;
    sums)
        [ $# -eq 1 ] || die "usage: package.sh sums <dir>"
        cmd_sums "$1"
        ;;
    *) die "unknown command: $command" ;;
esac
