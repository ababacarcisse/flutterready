#!/usr/bin/env bash
# Runs FlutterReady against a real Flutter app made with `flutter create`.
#
# Usage: scripts/real_world_flutter.sh [path/to/ready] [work-dir]
#
# Needs `flutter` on PATH, python3 (or python), and network access to pub.dev.
# The default binary is target/release/ready (or $CARGO_TARGET_DIR/release/ready);
# build it first with `cargo build --release --locked`. The default work dir is
# a new temporary directory, kept at the end so you can look at the reports.
# This is the same flow as .github/workflows/real-world.yml.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
repo="$(dirname "$here")"
target="${CARGO_TARGET_DIR:-$repo/target}"
ready="${1:-$target/release/ready}"
work="${2:-$(mktemp -d "${TMPDIR:-/tmp}/flutterready-real.XXXXXX")}"
PY="${PY:-$(command -v python3 >/dev/null 2>&1 && echo python3 || echo python)}"

# Dependencies modeled on a production app.
DEPS=(flutter_riverpod go_router flutter_tts package_info_plus share_plus shared_preferences url_launcher
      printing pdf sentry_flutter supabase_flutter path_provider intl)

[ -x "$ready" ] || [ -x "$ready.exe" ] || { echo "ready binary not found at $ready" >&2; exit 2; }
ready="$(cd "$(dirname "$ready")" && pwd)/$(basename "$ready")"
command -v flutter >/dev/null || { echo "flutter is not on PATH" >&2; exit 2; }
mkdir -p "$work"
cd "$work"
echo "work dir: $work"

step() { printf '\n==> %s\n' "$*"; }

step "Create the app"
rm -rf realapp
flutter create --platforms=android,ios,macos,web,linux,windows realapp
cd realapp

step "Add dependencies"
# One `pub add` first; if pub cannot resolve them together, add them one by
# one and drop those that do not resolve with this Flutter (no odd pins).
if ! flutter pub add "${DEPS[@]}"; then
  for d in "${DEPS[@]}"; do
    flutter pub add "$d" || echo "dropped $d: it does not resolve with this Flutter" >&2
  done
fi
flutter pub get
cd "$work"

step "Scan (JSON, text, ASCII)"
"$ready" scan --online --format json realapp > report.json
"$ready" scan --online realapp
"$ready" --ascii scan realapp | tee report-ascii.txt

step "Check the report"
flutter_version="$(flutter --version --machine 2>/dev/null |
  "$PY" -I -c 'import json, sys; t = sys.stdin.read(); print(json.JSONDecoder().raw_decode(t[t.index("{"):])[0]["frameworkVersion"])')"
"$PY" -I "$repo/scripts/check_real_report.py" report.json "$flutter_version" --ascii-text report-ascii.txt

step "MCP smoke test"
"$PY" -I "$repo/scripts/check_mcp.py" "$ready" realapp --timeout 300

printf '\nAll real-world checks passed (reports in %s).\n' "$work"
