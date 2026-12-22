#!/usr/bin/env python3
"""Everything that is filled or highlighted is rounded (DESIGN.md).

A hover, press or selection fill, or the background of something you can
click, drawn on an element with no `rounded*` call, paints a square
corner: the bug the mokaGram sweeps kept finding (square hover in menus
and rows, square cards in the Stars and statistics boxes).

The check reads each rustfmt'd builder chain (the run of `.method(...)`
lines at one indent) and flags a chain that
- has `.hover(`/`.active(` with a `bg(` in it, or
- has `.bg(` and is clickable (`.on_click(` / `.on_mouse_down(`),
and has no `.rounded` call and no `.overflow_hidden()` (whose parent is
expected to clip it) anywhere in the chain.

The sites in the tree when the check was added are in
scripts/square-fills-baseline.txt, as `<file> <count>`. That list is
debt: it only shrinks. A new site fails. A chain that really must be
square (a full-bleed strip touching the window edge) gets a
`// square: <why>` comment on its first line.

Run from the repository root:

    python3 scripts/check-square-fills.py [--update]
"""

import os
import re
import sys

BASELINE = "scripts/square-fills-baseline.txt"
FILL_STATE = re.compile(r"\.(?:hover|active)\s*\(.*\bbg\s*\(")
RECEIVER = re.compile(r"^(?:(?:this|row|el|s|style|col)\.\w+\(|(\w+) = \1$)")
BG = re.compile(r"\.bg\s*\(")
CLICK = re.compile(r"\.on_(?:click|mouse_down)\s*\(")
ROUND = re.compile(r"\.rounded|\.overflow_hidden\s*\(|corner_radi|\.round\(")


def indent(line):
    return len(line) - len(line.lstrip(" "))


def chains(lines):
    """Yield (start_line, text) for each builder chain."""
    i = 0
    n = len(lines)
    while i < n:
        s = lines[i].lstrip()
        if not s.startswith("."):
            i += 1
            continue
        ind = indent(lines[i])
        head = i - 1
        while head >= 0 and not lines[head].strip():
            head -= 1
        prev = lines[head].lstrip() if head >= 0 else ""
        if head >= 0 and indent(lines[head]) == ind and prev.startswith((".", ")", "}", "//")):
            # Inside a chain already read; nested chains start deeper.
            i += 1
            continue
        j = i
        body = []
        in_child = False
        # The chain: lines at this indent starting with '.', and anything
        # deeper in between (closure bodies, wrapped arguments).
        while j < n:
            t = lines[j]
            st = t.lstrip()
            if not st:
                j += 1
                continue
            # Closing `})` / `)` of a multi-line call and comments stay in
            # the chain they sit in.
            if indent(t) == ind and st.startswith((".", ")", "}", "//")):
                if st.startswith("."):
                    # A child's own chain is its own element: skip it.
                    in_child = st.startswith((".child(", ".children("))
                if not in_child:
                    body.append(t)
            elif indent(t) > ind:
                if not in_child:
                    body.append(t)
            else:
                break
            j += 1
        start = max(head, 0)
        yield start, (lines[start] if head >= 0 else "") + "\n" + "\n".join(body)
        i += 1


def scan(path):
    try:
        with open(path, encoding="utf-8") as f:
            lines = f.read().splitlines()
    except (OSError, UnicodeDecodeError):
        return []
    hits = []
    for start, text in chains(lines):
        if "// square:" in text:
            continue
        # `this.hover(..)` inside a `.when(..)` closure styles the outer
        # element, whose own chain (closure included) is read as a whole.
        if RECEIVER.match(text.split("\n", 1)[0].strip()):
            continue
        top = [l for l in text.split("\n")]
        filled = FILL_STATE.search(text) or (BG.search(text) and CLICK.search(text))
        if filled and not ROUND.search(text):
            hits.append(start + 1)
    return hits


def tree():
    out = {}
    for root, _dirs, files in os.walk("src"):
        for name in files:
            if not name.endswith(".rs") or "demo" in name or "tests" in name:
                continue
            path = os.path.join(root, name).replace(os.sep, "/")
            if "/tests/" in path:
                continue
            hits = scan(path)
            if hits:
                out[path] = hits
    return out


def read_baseline():
    base = {}
    if not os.path.exists(BASELINE):
        return base
    with open(BASELINE, encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            path, _, count = line.rpartition(" ")
            if count.isdigit():
                base[path] = int(count)
    return base


def main():
    found = tree()
    if "--update" in sys.argv:
        with open(BASELINE, "w", encoding="utf-8", newline="\n") as f:
            f.write("# Square fills (scripts/check-square-fills.py).\n")
            f.write("# <file> <count>. Only remove lines or lower counts.\n")
            for path in sorted(found):
                f.write(f"{path} {len(found[path])}\n")
        print(f"check-square-fills: baseline written ({sum(map(len, found.values()))} sites)")
        return 0
    base = read_baseline()
    bad = []
    for path, hits in sorted(found.items()):
        if len(hits) > base.get(path, 0):
            bad.append((path, hits, base.get(path, 0)))
    if bad:
        print("A fill or highlight with square corners. Round it per DESIGN.md")
        print("(menu item min(h/2,16), list row 18, card 22, pill h/2):")
        for path, hits, allowed in bad:
            lines = ", ".join(str(h) for h in hits)
            print(f"  {path}: {len(hits)} sites (baseline {allowed}) at lines {lines}")
        return 1
    total = sum(map(len, found.values()))
    print(f"check-square-fills: ok ({total} baseline sites)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
