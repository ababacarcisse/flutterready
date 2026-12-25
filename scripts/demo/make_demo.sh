#!/bin/sh
# Regenerates the README screenshots from real `ready` output:
#   docs/assets/demo.svg       `ready scan` on the legacy_app fixture
#   docs/assets/demo-plan.svg  `ready plan` on the same fixture
#
# Usage: scripts/demo/make_demo.sh   (from anywhere; needs cargo and python3)
#
# The fixture is offline and self-contained (its own pub cache and index), so
# the pictures only change when the rules or the renderer change. Run this
# after such a change and commit the SVGs with it.
set -eu

root=$(cd "$(dirname "$0")/../.." && pwd -P)
cd "$root"

cargo build --quiet --locked
target=${CARGO_TARGET_DIR:-target}
ready="$target/debug/ready"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT INT TERM

fixtures="$root/tests/fixtures"
app="$fixtures/legacy_app"
# Shown instead of the checkout's absolute path. The tilde is meant literally.
# shellcheck disable=SC2088
shown_path="~/apps/shop_app"

# Same look for everyone: colors forced on (anstream honours CLICOLOR_FORCE),
# 100 columns, Unicode glyphs, no Flutter SDK, an empty analysis cache.
unset NO_COLOR FLUTTER_ROOT PUB_CACHE
run_ready() {
    CLICOLOR_FORCE=1 COLUMNS=100 TERM=xterm-256color FLUTTERREADY_CACHE="$work/cache" \
        "$ready" "$1" --pub-cache "$fixtures/pub_cache" --index "$fixtures/index.json" "$app"
}

run_ready scan > "$work/scan.txt"
run_ready plan > "$work/plan.txt"

to_svg() {
    python3 -I "$root/scripts/demo/ansi_to_svg.py" "$@"
}

mkdir -p docs/assets
# Header, summary, package table and the first blockers.
to_svg --title "ready scan" --max-lines 38 --replace "$app" "$shown_path" \
    -o docs/assets/demo.svg "$work/scan.txt"
# The first steps of the plan: Flutter, the package upgrade, 16 KB pages.
to_svg --title "ready plan" --max-lines 29 -o docs/assets/demo-plan.svg "$work/plan.txt"

for f in docs/assets/demo.svg docs/assets/demo-plan.svg; do
    echo "wrote $f ($(wc -c < "$f" | tr -d ' ') bytes)"
done
