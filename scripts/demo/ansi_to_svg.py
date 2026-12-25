#!/usr/bin/env python3
"""Turn terminal output with ANSI colors into an SVG terminal window.

Used by make_demo.sh to draw the README screenshots from real `ready`
output, so they can be regenerated after any change to the renderer.
Standard library only; run it with `python3 -I`.

    python3 -I ansi_to_svg.py --title "ready scan" -o demo.svg scan.txt
    python3 -I ansi_to_svg.py --self-test

It understands the SGR codes `ready` emits (reset, bold, dim, the eight
basic colors) plus their bright variants and the "reset one attribute"
codes; 256-color and RGB codes fall back to the default color. Other
escape sequences (cursor moves, OSC hyperlinks) are dropped. Every style
run is placed at its own column, so the alignment does not depend on the
font the viewer has.
"""

from __future__ import annotations

import argparse
import re
import sys
import unicodedata
from dataclasses import dataclass, replace

FONT_FAMILY = 'SFMono-Regular, Menlo, Consolas, "Liberation Mono", monospace'
FONT_SIZE = 14.0
CHAR_W = FONT_SIZE * 0.6  # advance of one cell in the usual monospace fonts
LINE_H = round(FONT_SIZE * 1.35, 1)
PAD_X = 20.0
BAR_H = 36.0  # title bar with the three dots
PAD_TOP = 14.0
PAD_BOTTOM = 18.0
RADIUS = 10.0
DEFAULT_MAX_COLS = 110
TAB = 8

# A dark palette in the spirit of GitHub Dark: soft on the eye, high enough
# contrast on the background for every color, dim included.
BACKGROUND = "#0d1117"
BAR = "#161b22"
BORDER = "#30363d"
TITLE = "#8b949e"
DOTS = ("#ff5f57", "#febc2e", "#28c840")
FOREGROUND = "#c9d1d9"
BOLD_FOREGROUND = "#f0f6fc"
DIM_FOREGROUND = "#8b949e"
DIM_OPACITY = 0.7  # for dimmed colors; opacity on <tspan> is not drawn everywhere, fill-opacity is
COLORS = {
    # name: (normal, bright)
    "k": ("#6e7681", "#8b949e"),  # black: shown as gray, black is invisible here
    "r": ("#ff7b72", "#ffa198"),
    "g": ("#7ee787", "#aff5b4"),
    "y": ("#e3b341", "#f2cc60"),
    "b": ("#79c0ff", "#a5d6ff"),
    "m": ("#d2a8ff", "#e2c5ff"),
    "c": ("#56d4dd", "#7ee8ef"),
    "w": ("#c9d1d9", "#f0f6fc"),
}
COLOR_ORDER = "krgybmcw"  # SGR 30..37

# CSI (ESC [ ... final byte), OSC (ESC ] ... BEL or ESC \), other ESC pairs.
ESCAPE = re.compile(r"\x1b\[([0-9;:?]*)([@-~])|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)?|\x1b[@-Z\\-_]?")


@dataclass(frozen=True)
class Style:
    bold: bool = False
    dim: bool = False
    underline: bool = False
    fg: str | None = None  # key of COLORS, None for the default color
    bright: bool = False

    def classes(self) -> str:
        out = []
        if self.fg is not None:
            out.append(self.fg + ("2" if self.bright else ""))
            if self.dim:
                out.append("fd")  # a dimmed color: same hue, faded
        elif self.dim:
            out.append("dm")  # dimmed default text: gray
        elif self.bold:
            out.append("hi")
        if self.bold:
            out.append("bd")
        if self.underline:
            out.append("ul")
        return " ".join(out)


PLAIN = Style()


def apply_sgr(style: Style, params: str) -> Style:
    """The style after one SGR sequence (`ESC [ params m`)."""
    codes = [int(p) if p.isdigit() else 0 for p in re.split("[;:]", params)] if params else [0]
    i = 0
    while i < len(codes):
        c = codes[i]
        if c == 0:
            style = PLAIN
        elif c == 1:
            style = replace(style, bold=True)
        elif c == 2:
            style = replace(style, dim=True)
        elif c == 22:
            style = replace(style, bold=False, dim=False)
        elif c == 4:
            style = replace(style, underline=True)
        elif c == 24:
            style = replace(style, underline=False)
        elif 30 <= c <= 37:
            style = replace(style, fg=COLOR_ORDER[c - 30], bright=False)
        elif 90 <= c <= 97:
            style = replace(style, fg=COLOR_ORDER[c - 90], bright=True)
        elif c == 39:
            style = replace(style, fg=None, bright=False)
        elif c in (38, 48):
            # 38;5;n or 38;2;r;g;b: not used by `ready`, shown in the default color.
            if c == 38:
                style = replace(style, fg=None, bright=False)
            if i + 1 < len(codes) and codes[i + 1] == 5:
                i += 2
            elif i + 1 < len(codes) and codes[i + 1] == 2:
                i += 4
        # Anything else (italic, blink, backgrounds) is ignored.
        i += 1
    return style


def char_width(ch: str) -> int:
    """Terminal cells taken by one character."""
    if unicodedata.combining(ch) or unicodedata.category(ch) in ("Mn", "Me", "Cf"):
        return 0
    return 2 if unicodedata.east_asian_width(ch) in ("W", "F") else 1


@dataclass
class Run:
    col: int
    text: str
    style: Style


def parse(text: str, max_cols: int) -> list[list[Run]]:
    """Split ANSI text into lines of style runs, each with its start column.

    A run ends at every style change and around every non-ASCII character,
    so a glyph drawn wider by a fallback font cannot push the next column.
    Lines longer than `max_cols` are cut and end with a dim ellipsis.
    """
    lines: list[list[Run]] = []
    style = PLAIN
    for raw in text.replace("\r\n", "\n").split("\n"):
        runs: list[Run] = []
        col = 0
        pos = 0

        def add(ch: str, st: Style) -> None:
            nonlocal col
            last = runs[-1] if runs else None
            if last and last.style == st and ord(ch) < 128 and ord(last.text[-1]) < 128:
                last.text += ch
            else:
                runs.append(Run(col, ch, st))
            col += char_width(ch)

        while pos < len(raw):
            m = ESCAPE.match(raw, pos)
            if m:
                if m.group(2) == "m":
                    style = apply_sgr(style, m.group(1) or "")
                pos = m.end()
                continue
            ch = raw[pos]
            pos += 1
            if ch == "\t":
                for _ in range(TAB - col % TAB):
                    add(" ", style)
            elif ch == "\b":
                continue
            elif unicodedata.category(ch) == "Cc":
                continue
            else:
                add(ch, style)
        lines.append(cut(runs, max_cols))
    while lines and not any(r.text.strip() for r in lines[-1]):
        lines.pop()
    return lines


def cut(runs: list[Run], max_cols: int) -> list[Run]:
    """Cut a line wider than `max_cols` cells, ending it with a dim ellipsis."""
    if line_width(runs) <= max_cols:
        return runs
    out: list[Run] = []
    for run in runs:
        if run.col >= max_cols - 1:
            break
        text, col = "", run.col
        for ch in run.text:
            if col + char_width(ch) > max_cols - 1:
                break
            text += ch
            col += char_width(ch)
        if text:
            out.append(Run(run.col, text, run.style))
    end = line_width(out) if out else 0
    out.append(Run(end, "…", replace(out[-1].style if out else PLAIN, dim=True)))
    return out


def line_width(runs: list[Run]) -> int:
    if not runs:
        return 0
    last = runs[-1]
    return last.col + sum(char_width(c) for c in last.text)


def xml_escape(s: str) -> str:
    s = "".join(c for c in s if c in "\t\n" or ord(c) >= 32)
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def fmt(v: float) -> str:
    s = f"{v:.1f}"
    return s[:-2] if s.endswith(".0") else s


def render(lines: list[list[Run]], title: str, min_cols: int = 60) -> str:
    # One spare column on the right balances the leading space `ready` prints.
    cols = max([min_cols] + [line_width(r) + 1 for r in lines])
    width = PAD_X * 2 + cols * CHAR_W
    height = BAR_H + PAD_TOP + max(len(lines), 1) * LINE_H + PAD_BOTTOM
    css = [
        f"text{{font-family:{FONT_FAMILY};font-size:{fmt(FONT_SIZE)}px;fill:{FOREGROUND};white-space:pre}}",
        f".t{{fill:{TITLE};font-size:13px}}",
        f".hi{{fill:{BOLD_FOREGROUND}}}",
        ".bd{font-weight:700}",
        f".dm{{fill:{DIM_FOREGROUND}}}.fd{{fill-opacity:{DIM_OPACITY}}}",
        ".ul{text-decoration:underline}",
    ]
    for key, (normal, bright) in COLORS.items():
        css.append(f".{key}{{fill:{normal}}}.{key}2{{fill:{bright}}}")
    out = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{fmt(width)}" height="{fmt(height)}" '
        f'viewBox="0 0 {fmt(width)} {fmt(height)}" role="img" aria-label="{xml_escape(title)}">',
        f"<title>{xml_escape(title)}</title>",
        "<style>" + "".join(css) + "</style>",
        f'<rect x="0.5" y="0.5" width="{fmt(width - 1)}" height="{fmt(height - 1)}" rx="{fmt(RADIUS)}" '
        f'fill="{BACKGROUND}" stroke="{BORDER}"/>',
        f'<path d="M0.5 {fmt(BAR_H)}V{fmt(RADIUS + 0.5)}A{fmt(RADIUS)} {fmt(RADIUS)} 0 0 1 {fmt(RADIUS + 0.5)} 0.5'
        f"H{fmt(width - RADIUS - 0.5)}A{fmt(RADIUS)} {fmt(RADIUS)} 0 0 1 {fmt(width - 0.5)} {fmt(RADIUS + 0.5)}"
        f'V{fmt(BAR_H)}Z" fill="{BAR}"/>',
        f'<path d="M0.5 {fmt(BAR_H)}H{fmt(width - 0.5)}" stroke="{BORDER}"/>',
    ]
    for i, color in enumerate(DOTS):
        out.append(f'<circle cx="{fmt(PAD_X + 6 + i * 20)}" cy="{fmt(BAR_H / 2)}" r="6" fill="{color}"/>')
    out.append(
        f'<text class="t" x="{fmt(width / 2)}" y="{fmt(BAR_H / 2 + 4.5)}" text-anchor="middle">{xml_escape(title)}</text>'
    )
    baseline = BAR_H + PAD_TOP + FONT_SIZE
    for n, runs in enumerate(lines):
        parts = []
        for run in runs:
            if run.style == PLAIN and not run.text.strip():
                continue  # the next run has its own x
            cls = run.style.classes()
            attr = f' class="{cls}"' if cls else ""
            parts.append(f'<tspan x="{fmt(PAD_X + run.col * CHAR_W)}"{attr}>{xml_escape(run.text)}</tspan>')
        if parts:
            out.append(f'<text y="{fmt(baseline + n * LINE_H)}" xml:space="preserve">{"".join(parts)}</text>')
    out.append("</svg>")
    return "\n".join(out) + "\n"


def convert(text: str, title: str, max_lines: int | None, max_cols: int) -> str:
    lines = parse(text, max_cols)
    if max_lines is not None and len(lines) > max_lines:
        lines = lines[:max_lines]
        while lines and not any(r.text.strip() for r in lines[-1]):
            lines.pop()
        lines.append([Run(2, "…", Style(dim=True))])
    return render(lines, title)


def self_test() -> None:
    import xml.etree.ElementTree as ET

    def texts(svg: str) -> list[str]:
        root = ET.fromstring(svg)
        ns = "{http://www.w3.org/2000/svg}"
        return ["".join(t.itertext()) for t in root.iter(ns + "text") if t.get("class") != "t"]

    # SGR parsing.
    s = apply_sgr(PLAIN, "1;31")
    assert s.bold and s.fg == "r", s
    assert apply_sgr(s, "0") == PLAIN
    assert apply_sgr(s, "22") == Style(fg="r")
    assert apply_sgr(s, "39") == Style(bold=True)
    assert apply_sgr(PLAIN, "92").bright
    assert apply_sgr(PLAIN, "38;5;196;1") == Style(bold=True), "256-color arguments are skipped"
    assert apply_sgr(PLAIN, "38;2;1;2;3;2") == Style(dim=True), "RGB arguments are skipped"
    assert apply_sgr(Style(bold=True), "") == PLAIN

    # Runs, columns and glyph widths.
    lines = parse("  \x1b[31m✖ blocker\x1b[0m  x\n", 110)
    assert len(lines) == 1, lines
    cols = [(r.col, r.text, r.style.fg) for r in lines[0]]
    assert cols == [(0, "  ", None), (2, "✖", "r"), (3, " blocker", "r"), (11, "  x", None)], cols
    assert line_width(lines[0]) == 14
    assert [r.col for r in parse("●▲→·x", 110)[0]] == [0, 1, 2, 3, 4], "glyphs are one cell"
    assert [r.col for r in parse("界x", 110)[0]] == [0, 2], "wide characters take two cells"
    assert parse("a\tb", 110)[0][0].text == "a" + " " * 7 + "b", "tabs expand to 8 columns"
    assert parse("\x1b]8;;https://e.x\x1b\\link\x1b]8;;\x1b\\", 110)[0][0].text == "link"
    assert parse("a\x1b[2Kb", 110)[0][0].text == "ab", "non-SGR CSI is dropped"
    assert parse("x\n\n\n", 110) == [[Run(0, "x", PLAIN)]], "trailing blank lines are dropped"
    # Style carries over a line break, like in a terminal.
    two = parse("\x1b[32mone\ntwo\x1b[0m", 110)
    assert two[1][0].style.fg == "g"

    # Long lines are cut with an ellipsis; a line that fits exactly is kept.
    cut = parse("x" * 200, 20)[0]
    assert line_width(cut) == 20 and cut[-1].text == "…", cut
    assert "".join(r.text for r in parse("y" * 20, 20)[0]) == "y" * 20

    # XML escaping and preserved spaces.
    svg = convert('a <b> & "c"  \x1b[1md\x1b[0m\x07', "ready & <scan>", None, 110)
    ET.fromstring(svg)  # well-formed
    assert texts(svg) == ['a <b> & "c"  d'], texts(svg)
    assert 'xml:space="preserve"' in svg and "&lt;scan&gt;" in svg
    assert ' class="hi bd"' in svg
    assert Style(dim=True).classes() == "dm" and Style(dim=True, fg="r").classes() == "r fd"

    # --max-lines keeps N lines and adds a dim ellipsis line.
    svg = convert("\n".join(f"line {i}" for i in range(50)), "t", 10, 110)
    t = texts(svg)
    assert len(t) == 11 and t[-1] == "…" and t[9] == "line 9", t
    assert 'class="dm">…' in svg

    # The width follows the longest line (plus one column), at least 60 columns.
    narrow = ET.fromstring(convert("x", "t", None, 110)).get("width")
    wide = ET.fromstring(convert("x" * 100, "t", None, 110)).get("width")
    assert float(narrow) == round(PAD_X * 2 + 60 * CHAR_W, 1), narrow
    assert float(wide) == round(PAD_X * 2 + 101 * CHAR_W, 1), wide
    print("ansi_to_svg: self-test passed")


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("input", nargs="?", help="file with ANSI text (default: standard input)")
    ap.add_argument("-o", "--output", help="SVG file to write (default: standard output)")
    ap.add_argument("--title", default="", help="window title, e.g. the command that was run")
    ap.add_argument("--max-lines", type=int, help="keep the first N lines and end with a dim …")
    ap.add_argument("--max-cols", type=int, default=DEFAULT_MAX_COLS, help="cut longer lines (default 110)")
    ap.add_argument(
        "--replace",
        nargs=2,
        action="append",
        default=[],
        metavar=("FROM", "TO"),
        help="replace a string before drawing, e.g. an absolute path; fails if FROM is absent",
    )
    ap.add_argument("--self-test", action="store_true", help="run the built-in checks and exit")
    args = ap.parse_args()

    if args.self_test:
        self_test()
        return 0
    if args.max_lines is not None and args.max_lines < 1:
        ap.error("--max-lines must be at least 1")
    if args.max_cols < 20:
        ap.error("--max-cols must be at least 20")

    if args.input:
        with open(args.input, encoding="utf-8") as f:
            text = f.read()
    else:
        text = sys.stdin.read()
    for old, new in args.replace:
        if old not in text:
            print(f"ansi_to_svg: {old!r} is not in the input", file=sys.stderr)
            return 1
        text = text.replace(old, new)

    svg = convert(text, args.title, args.max_lines, args.max_cols)
    if args.output:
        with open(args.output, "w", encoding="utf-8", newline="\n") as f:
            f.write(svg)
    else:
        sys.stdout.write(svg)
    return 0


if __name__ == "__main__":
    sys.exit(main())
