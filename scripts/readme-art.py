#!/usr/bin/env python3
"""Draws the README's cards into docs/readme/ (a dark and a light SVG each).

Usage: python scripts/readme-art.py path/to/Inter-Variable.ttf
Needs fonttools and pillow. Text becomes outlines, so no font is shipped.
"""
import base64
import io
import math
import re
import sys
from pathlib import Path
from xml.sax.saxutils import escape

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "docs/readme"
THEMES = {
    "dark": dict(card="#1c1c1c", row="#282828", chip="#323232", shape="#323232", hero="#212121",
                 blob="#303030", text="#f2f2f2", muted="#a8a8a8", solid="#f2f2f2", on_solid="#1c1c1c"),
    "light": dict(card="#f1f1f2", row="#ffffff", chip="#e3e3e5", shape="#dcdcdf", hero="#ebebed",
                  blob="#dcdcdf", text="#1c1c1c", muted="#5c5c60", solid="#1c1c1c", on_solid="#ffffff"),
}
STYLE = """<style>.pop{transform-box:fill-box;transform-origin:center;animation:pop .5s cubic-bezier(.2,.9,.3,1.2) both}
.up{animation:up .6s cubic-bezier(.2,.8,.2,1) both}
.spin{transform-box:fill-box;transform-origin:center;animation:spin 48s linear infinite}
.back{animation-direction:reverse}
.wave{animation:wave 3s linear infinite}
.say{opacity:0;animation:say 12s ease infinite}.say.first{opacity:1}
@keyframes pop{from{opacity:0;transform:scale(.7)}}
@keyframes up{from{opacity:0;transform:translateY(12px)}}
@keyframes spin{to{transform:rotate(360deg)}}
@keyframes wave{to{transform:translateX(-48px)}}
@keyframes say{0%{opacity:0;transform:translateY(8px)}4%,30%{opacity:1;transform:none}34%,100%{opacity:0;transform:translateY(-8px)}}
@media (prefers-reduced-motion:reduce){*{animation:none!important}}</style>"""

fonts = {}


def font(weight):
    if weight not in fonts:
        face = TTFont(sys.argv[1])
        axes = {a.axisTag: a.defaultValue for a in face["fvar"].axes}
        face = instantiateVariableFont(face, {**axes, "wght": weight})
        fonts[weight] = (face.getGlyphSet(), face.getBestCmap(), face["head"].unitsPerEm)
    return fonts[weight]


def text(x, y, s, size, fill, weight=500, anchor="start"):
    """One line of text as a path; returns it and its width."""
    glyphs, cmap, em = font(weight)
    k = size / em
    names = [cmap[ord(c)] for c in s]
    width = sum(glyphs[n].width for n in names) * k
    x -= {"start": 0, "middle": width / 2, "end": width}[anchor]
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    at = x
    for n in names:
        glyphs[n].draw(TransformPen(pen, (k, 0, 0, -k, at, y)))
        at += glyphs[n].width * k
    return f'<path fill="{fill}" d="{pen.getCommands()}"/>', width


def label(*args, **kw):
    return text(*args, **kw)[0]


def png_uri(image, kind="PNG", **kw):
    buf = io.BytesIO()
    image.save(buf, kind, **kw)
    return f"data:image/{kind.lower()};base64," + base64.b64encode(buf.getvalue()).decode()


def icon(name, cx, cy, size, fill):
    """An app icon (assets/icons/moka, an alpha mask) in one colour."""
    source = (ROOT / f"assets/icons/moka/{name}.svg").read_text(encoding="utf8")
    raw = re.search(r"base64,([A-Za-z0-9+/=]+)", source)
    if not raw:
        sys.exit(f"{name}.svg holds no picture")
    alpha = Image.open(io.BytesIO(base64.b64decode(raw[1]))).convert("RGBA").getchannel("A")
    tinted = Image.new("RGBA", alpha.size, fill)
    tinted.putalpha(alpha)
    tinted.thumbnail((72, 72), Image.LANCZOS)
    return (f'<image x="{cx - size / 2}" y="{cy - size / 2}" width="{size}" height="{size}" '
            f'href="{png_uri(tinted)}"/>')


def flower(cx, cy, r, petals, depth, fill, cls="", delay=0.0):
    points = []
    for i in range(petals * 16):
        a = 2 * math.pi * i / (petals * 16)
        d = r * (1 - depth + depth * math.cos(petals * a))
        points.append(f"{cx + d * math.cos(a):.1f} {cy + d * math.sin(a):.1f}")
    attrs = f' class="{cls}" style="animation-delay:{delay:.2f}s"' if cls else ""
    return f'<path{attrs} fill="{fill}" d="M{"L".join(points)}Z"/>'


def rect(x, y, w, h, r, fill):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"/>'


def group(cls, delay, *parts):
    return f'<g class="{cls}" style="animation-delay:{delay:.2f}s">{"".join(parts)}</g>'


def save(name, w, h, title, draw):
    for theme, c in THEMES.items():
        body = "".join(draw(c))
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w:g}" height="{h:g}" viewBox="0 0 {w:g} {h:g}" '
               f'role="img" aria-label="{escape(title)}"><title>{escape(title)}</title>{STYLE}{body}</svg>\n')
        (OUT / f"{name}-{theme}.svg").write_text(svg, encoding="utf8", newline="\n")


def badge(c, name, cx=48, cy=42, r=20):
    return group("pop", 0.05, flower(cx, cy, r, 10, 0.06, c["shape"]), icon(name, cx, cy, 20, c["text"]))


def hero(c):
    logo = Image.open(ROOT / "assets/icons/qiro-1024-macos.png").convert("RGBA")
    logo = logo.crop(logo.getbbox()).resize((400, 400), Image.LANCZOS)
    says = ["Written in Rust, drawn on the GPU", "Windows, macOS and Linux", "No browser engine inside"]
    yield '<clipPath id="c"><rect width="840" height="300" rx="32"/></clipPath><g clip-path="url(#c)">'
    yield rect(0, 0, 840, 300, 0, c["hero"])
    yield flower(790, 40, 130, 8, 0.12, c["blob"], "spin")
    yield flower(700, 288, 62, 5, 0.14, c["blob"], "spin back")
    yield flower(812, 236, 34, 10, 0.07, c["blob"], "spin")
    yield flower(156, 150, 122, 12, 0.05, c["chip"], "spin")
    yield group("pop", 0.1, f'<image x="66" y="60" width="180" height="180" href="{png_uri(logo.quantize(255))}"/>')
    yield group("up", 0.1, label(312, 104, "Telegram client · GPL-3.0", 19, c["muted"]))
    yield group("up", 0.2, label(308, 176, "Qiro", 76, c["text"], 700))
    for i, say in enumerate(says):
        yield (f'<g class="say{" first" if i == 0 else ""}" style="animation-delay:{i * 4}s">'
               f'{label(312, 220, say, 20, c["text"])}</g>')
    yield "</g>"


def rows_card(title, name, rows):
    """A wide card: a heading and filled rows of (icon, bold, plain)."""
    def draw(c):
        yield rect(0, 0, 840, h, 32, c["card"])
        yield badge(c, name)
        yield group("up", 0.1, label(82, 50, title, 23, c["text"], 650))
        for i, (ico, bold, plain) in enumerate(rows):
            y = 84 + i * 56
            head, w = text(82, y + 29, bold, 15.5, c["text"], 650)
            yield group("up", 0.15 + i * 0.08, rect(28, y, 784, 46, 16, c["row"]),
                        f'<circle cx="54" cy="{y + 23}" r="15" fill="{c["chip"]}"/>', icon(ico, 54, y + 23, 18, c["text"]),
                        head, label(82 + w + 12, y + 29, plain, 14.5, c["muted"]))
    h = 84 + len(rows) * 56 + 18
    return 840, h, title, draw


def header(title, name, chip):
    def draw(c):
        yield rect(0, 0, 840, 84, 32, c["card"])
        yield badge(c, name)
        yield group("up", 0.1, label(82, 50, title, 23, c["text"], 650))
        words, w = text(788, 46.5, chip, 12.5, c["muted"], 600, "end")
        yield group("pop", 0.2, rect(776 - w, 28, w + 24, 28, 14, c["row"]), words)
    return 840, 84, title, draw


def feature(title, name, petals, lines):
    def draw(c):
        yield rect(0, 0, 412, 236, 32, c["card"])
        yield group("pop", 0.05, flower(52, 52, 28, petals, 0.1, c["shape"]), icon(name, 52, 52, 24, c["text"]))
        yield group("up", 0.12, label(24, 116, title, 21, c["text"], 650))
        for i, line in enumerate(lines):
            y = 148 + i * 27
            yield group("up", 0.18 + i * 0.07, f'<circle cx="29" cy="{y - 5}" r="3" fill="{c["muted"]}"/>',
                        label(42, y, line, 14.5, c["muted"]))
    return 412, 236, title, draw


def arrow(c, cx, cy):
    return (f'<circle cx="{cx}" cy="{cy}" r="18" fill="{c["chip"]}"/><path d="M{cx - 5} {cy + 5}l10-10m-8 0h8v8" '
            f'fill="none" stroke="{c["text"]}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>')


def shot(file, title, note):
    image = Image.open(ROOT / f"docs/screenshots/{file}.webp").convert("RGB")
    ih = round(384 * image.height / image.width)
    uri = png_uri(image.resize((960, round(960 * image.height / image.width)), Image.LANCZOS), "WEBP", quality=82)

    def draw(c):
        yield rect(0, 0, 412, 312, 32, c["card"])
        yield f'<clipPath id="s"><rect x="14" y="14" width="384" height="{min(ih, 235)}" rx="20"/></clipPath>'
        yield f'<image x="14" y="14" width="384" height="{ih}" clip-path="url(#s)" href="{uri}"/>'
        yield label(24, 273, title, 17, c["text"], 650)
        yield label(24, 295, note, 13, c["muted"])
        yield arrow(c, 376, 278)
    return 412, 312, title, draw


def credit(title, name, note):
    def draw(c):
        yield rect(0, 0, 412, 124, 32, c["card"])
        yield group("pop", 0.05, flower(48, 46, 24, 12, 0.06, c["solid"]), icon(name, 48, 46, 20, c["on_solid"]))
        yield label(86, 53, title, 19, c["text"], 650)
        yield arrow(c, 376, 46)
        yield label(24, 98, note, 14, c["muted"])
    return 412, 124, title, draw


def button(title, name, solid=False):
    w = text(0, 0, title, 16, "", 600)[1] + 76

    def draw(c):
        back, front = (c["solid"], c["on_solid"]) if solid else (c["row"] if c["row"] != "#ffffff" else c["chip"], c["text"])
        yield rect(0, 0, f"{w:.1f}", 54, 27, back)
        yield icon(name, 34, 27, 20, front)
        yield label(52, 32.8, title, 16, front, 600)
    return w, 54, title, draw


def bar(prefix, items):
    """One long pill cut into linked pieces; prints each piece's share of the width."""
    widths = [text(0, 0, t, 15.5, "", 600)[1] + 74 for t, _ in items]
    side = (840 - sum(widths)) / 2
    for end in "lr":
        def draw(c, end=end):
            x = 0 if end == "l" else -40
            yield rect(x, 0, side + 40, 88, 32, c["card"])
        save(f"{prefix}-{end}", side, 88, "", draw)
    for i, ((title, name), w) in enumerate(zip(items, widths), 1):
        def draw(c, title=title, name=name, w=w):
            yield rect(-1, 0, w + 2, 88, 0, c["card"])
            yield group("pop", i * 0.06, rect(5, 21, w - 10, 46, 23, c["chip"]),
                        icon(name, 30, 44, 18, c["text"]), label(47, 49.6, title, 15.5, c["text"], 600))
        save(f"{prefix}-{i}", w, 88, title, draw)
    print(prefix, [f"{v / 8.4:.3f}%" for v in [side, *widths, side]])


def wave(c):
    d = "M0 14" + "q12-10 24 0t24 0" * 19
    yield f'<path class="wave" d="{d}" fill="none" stroke="{c["muted"]}" stroke-width="4" stroke-linecap="round"/>'


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    save("hero", 840, 300, "Qiro, a fast, good-looking Telegram client", hero)
    save("wave", 840, 28, "", wave)
    bar("bar", [("Releases", "download"), ("mokaGram", "heart"), ("GPL-3.0", "file-text"), ("Build", "settings")])
    cards = {
        "about": rows_card("Why Qiro", "star", [
            ("zap", "Native and light", "TDLib underneath, every pixel drawn on the GPU"),
            ("palette", "Designed with care", "one set of rules for every screen, gentle motion"),
            ("message-circle", "Your real Telegram", "chats, channels, bots, mini apps and calls"),
            ("lock", "Private by default", "encrypted on your computer, no analytics"),
        ]),
        "install": rows_card("Install Qiro", "download", [
            ("monitor-smartphone", "Windows", "10 or later, x64"),
            ("monitor-smartphone", "macOS", "14 or later, Apple Silicon"),
            ("monitor-smartphone", "Linux", "x86_64 or arm64, glibc"),
        ]),
        "hdr-screens": header("Screenshots", "image", "click to enlarge"),
        "hdr-features": header("Features", "list-checks", "the full list is in STATUS.md"),
        "hdr-privacy": header("Privacy", "shield-check", "no servers of its own"),
        "hdr-build": header("Build from source", "settings", "Rust · GPUI · TDLib"),
        "hdr-faq": header("Questions", "circle-question-mark", "FAQ"),
        "hdr-credits": header("Credits and license", "heart", "GPL-3.0-or-later"),
        "shot-1": shot("qiro-chat-wallpaper", "Chats over wallpapers", "The floating layout"),
        "shot-2": shot("qiro-reactions", "Reactions", "The strip above a message's menu"),
        "shot-3": shot("qiro-code", "Code", "Coloured like VS Code"),
        "shot-4": shot("qiro-voice", "Voice messages", "With speed and transcription"),
        "shot-5": shot("qiro-profile", "Profiles", "A card over the chat"),
        "shot-6": shot("qiro-add-members", "Pickers", "With avatars and last seen"),
        "shot-7": shot("qiro-privacy", "Privacy and security", "Settings as filled cards"),
        "shot-8": shot("qiro-appearance", "Appearance", "Themes, night mode, wallpapers"),
        "feat-1": feature("Messages", "message-circle", 6, ["Formatting, spoilers, quotes and links", "Scheduled and silent messages, drafts", "Reactions, polls and search in a chat"]),
        "feat-2": feature("Media", "image", 8, ["Photos, videos, albums, GIFs, stickers", "Fullscreen viewer and link previews", "HDR photos on HDR screens"]),
        "feat-3": feature("Voice and music", "mic", 5, ["Voice and video messages", "Transcription and playback speed", "A music island on top of the chat"]),
        "feat-4": feature("Calls", "phone", 10, ["One-to-one audio and video calls", "Screen sharing", "Group voice chats"]),
        "feat-5": feature("Groups and channels", "users-round", 7, ["Admin tools, invite links, join requests", "Forum topics and comments", "Statistics"]),
        "feat-6": feature("Bots and mini apps", "bot", 9, ["Keyboards and inline results", "Games", "Mini apps in their own window"]),
        "feat-7": feature("Privacy", "lock", 12, ["Secret chats and a passcode lock", "Active sessions, two-step verification", "Several accounts at once"]),
        "feat-8": feature("Your look", "palette", 4, ["Light and dark themes, night mode", "Accent colours, wallpapers, text size", "Bubble or plain layouts"]),
        "cred-1": credit("mokaGram", "heart", "The look, icons and code Qiro is based on"),
        "cred-2": credit("Telegram Desktop", "send", "Ported code and assets, GPL-3.0"),
        "cred-3": credit("TDLib", "database", "Telegram's own client library"),
        "cred-4": credit("GPUI", "zap", "The GPU framework from the Zed editor"),
        "btn-download": button("Download Qiro", "download", solid=True),
        "btn-releases": button("All releases", "tag"),
        "btn-license": button("GNU GPL-3.0", "file-text", solid=True),
        "btn-bug": button("Report a bug", "flag"),
        "btn-author": button("github.com/kotikdetka", "user-round"),
    }
    for name, card in cards.items():
        save(name, *card)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main()
