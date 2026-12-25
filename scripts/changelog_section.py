#!/usr/bin/env python3
"""Print the CHANGELOG.md section of one version, for the GitHub release notes.

Usage: python3 -I scripts/changelog_section.py <version> [CHANGELOG.md]

<version> is 0.2.0 or v0.2.0. A section starts at a heading such as
"## 0.2.0" or "## 0.2.0 (2026-12-28)" and ends at the next "## " heading.
The heading itself is left out.

When the version has no section, a generic line pointing to CHANGELOG.md is
printed and a warning goes to stderr, so a release is never blocked by its
notes. A heading that still says "unreleased" also gives a warning. Inside
GitHub Actions the warnings are workflow annotations, so they show on the run.

Python 3.10 or later, standard library only. Self-test: python3 -I -m doctest scripts/changelog_section.py
"""

import os
import re
import sys

REPO_URL = "https://github.com/ababacarcisse/flutterready"


def warn(message: str) -> None:
    """Print a warning on stderr, as an annotation inside GitHub Actions."""
    prefix = "::warning::" if os.environ.get("GITHUB_ACTIONS") == "true" else "warning: "
    print(prefix + message, file=sys.stderr)


def find_section(text: str, version: str) -> tuple[str, str] | None:
    """Return (heading, body) of the section for `version`, or None.

    >>> log = "# Changelog\\n\\n## 0.2.0 (2026-12-28)\\n\\n- New\\n\\n## 0.1.0\\n\\n- First\\n"
    >>> find_section(log, "v0.2.0")
    ('## 0.2.0 (2026-12-28)', '- New')
    >>> find_section(log, "0.1.0")
    ('## 0.1.0', '- First')
    >>> find_section(log, "0.1") is None
    True
    >>> find_section("## 1.0.0-rc.1\\nnotes", "1.0.0") is None
    True
    """
    version = version.removeprefix("v")
    heading = re.compile(r"^##\s+v?" + re.escape(version) + r"(\s|\(|$)")
    lines = text.splitlines()
    for start, line in enumerate(lines):
        if heading.match(line):
            body = []
            for following in lines[start + 1 :]:
                if following.startswith("## "):
                    break
                body.append(following)
            return line.strip(), "\n".join(body).strip()
    return None


def release_notes(text: str, version: str, path: str = "CHANGELOG.md") -> str:
    """Return the release notes for `version`, warning when they are missing.

    >>> release_notes("## 0.3.0\\n\\n- Fix\\n", "v0.3.0")
    '- Fix'
    """
    found = find_section(text, version)
    if found and "unreleased" in found[0].lower():
        warn(f"the {path} heading still says unreleased: {found[0]}")
    if not found or not found[1]:
        warn(f"no '## {version.removeprefix('v')}' section in {path}; the release notes use a generic line")
        return f"FlutterReady {version.removeprefix('v')}. See {REPO_URL}/blob/main/CHANGELOG.md for the changes."
    return found[1]


def main(argv: list[str]) -> int:
    if len(argv) not in (2, 3):
        print("usage: python3 -I scripts/changelog_section.py <version> [CHANGELOG.md]", file=sys.stderr)
        return 2
    version = argv[1]
    path = argv[2] if len(argv) == 3 else "CHANGELOG.md"
    try:
        with open(path, encoding="utf-8") as f:
            text = f.read()
    except FileNotFoundError:
        warn(f"{path} not found")
        text = ""
    print(release_notes(text, version, path))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
