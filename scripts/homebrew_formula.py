#!/usr/bin/env python3
"""Write the Homebrew formula of one release from its SHA256SUMS file.

Usage: python3 -I scripts/homebrew_formula.py <version> <SHA256SUMS> [-o FILE]

<version> is 0.2.0 or v0.2.0. The formula is
packaging/homebrew/flutterready.rb.template with @VERSION@ and the SHA-256 of
the four macOS and Linux archives filled in. It goes to stdout, or to FILE
with -o. The archive names follow scripts/package.sh:
ready-<version>-<target>.tar.gz.

Fails when an archive is missing from SHA256SUMS, when a hash is not 64 hex
digits, or when a placeholder is left in the formula, so a broken formula is
never published.

Python 3.10 or later, standard library only.
Self-test: python3 -I -m doctest scripts/homebrew_formula.py
"""

import argparse
import re
import sys
from pathlib import Path

TEMPLATE = Path(__file__).resolve().parent.parent / "packaging" / "homebrew" / "flutterready.rb.template"

# The targets the formula installs, in template placeholder order.
TARGETS = (
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "aarch64-unknown-linux-musl",
    "x86_64-unknown-linux-musl",
)

VERSION_RE = re.compile(r"^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$")
HASH_RE = re.compile(r"^[0-9a-f]{64}$")


def parse_sums(text: str) -> dict[str, str]:
    """Map file name to lowercase hash, from sha256sum output.

    Lines are "<hash>  <name>", or "<hash> *<name>" in binary mode.

    >>> parse_sums("ABC  a.tar.gz\\n\\ndef *b.zip\\n")
    {'a.tar.gz': 'abc', 'b.zip': 'def'}
    """
    sums = {}
    for line in text.splitlines():
        parts = line.strip().split(None, 1)
        if len(parts) == 2:
            sums[parts[1].lstrip("*")] = parts[0].lower()
    return sums


def placeholder(target: str) -> str:
    """Template placeholder of a target's hash.

    >>> placeholder("aarch64-apple-darwin")
    '@SHA256_AARCH64_APPLE_DARWIN@'
    """
    return "@SHA256_" + target.upper().replace("-", "_") + "@"


def render(template: str, version: str, sums: dict[str, str]) -> str:
    """Fill the template, or raise ValueError naming what is wrong.

    >>> t = "v @VERSION@ " + " ".join(placeholder(t) for t in TARGETS)
    >>> s = {f"ready-1.2.3-{t}.tar.gz": str(i) * 64 for i, t in enumerate(TARGETS)}
    >>> render(t, "v1.2.3", s).split()[:3]
    ['v', '1.2.3', '0000000000000000000000000000000000000000000000000000000000000000']
    >>> render(t, "1.2.3", {})
    Traceback (most recent call last):
    ...
    ValueError: ready-1.2.3-aarch64-apple-darwin.tar.gz is not listed in SHA256SUMS
    """
    version = version.removeprefix("v")
    if not VERSION_RE.match(version):
        raise ValueError(f"invalid version {version!r}")
    out = template.replace("@VERSION@", version)
    for target in TARGETS:
        name = f"ready-{version}-{target}.tar.gz"
        digest = sums.get(name)
        if digest is None:
            raise ValueError(f"{name} is not listed in SHA256SUMS")
        if not HASH_RE.match(digest):
            raise ValueError(f"invalid SHA-256 for {name}: {digest!r}")
        out = out.replace(placeholder(target), digest)
    left = sorted(set(re.findall(r"@[A-Z0-9_]+@", out)))
    if left:
        raise ValueError(f"placeholders left in the formula: {', '.join(left)}")
    return out


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Write the Homebrew formula of one release.")
    parser.add_argument("version", help="release version, for example 0.2.0 or v0.2.0")
    parser.add_argument("sums", type=Path, help="the release's SHA256SUMS file")
    parser.add_argument("-o", "--output", type=Path, help="write the formula here instead of stdout")
    parser.add_argument("--template", type=Path, default=TEMPLATE, help=argparse.SUPPRESS)
    args = parser.parse_args(argv[1:])
    try:
        formula = render(
            args.template.read_text(encoding="utf-8"),
            args.version,
            parse_sums(args.sums.read_text(encoding="utf-8")),
        )
    except (OSError, ValueError) as err:
        print(f"homebrew_formula.py: {err}", file=sys.stderr)
        return 1
    if args.output:
        args.output.write_text(formula, encoding="utf-8")
    else:
        sys.stdout.write(formula)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
