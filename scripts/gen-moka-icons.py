# Builds assets/icons/moka/<lucide>.svg from mokaGram's stock tdesktop masks
# (icon-themes/map.tsv: stock PNG -> Lucide), and src/moka_icons.rs.
# Needs Pillow.
import base64, io, os, sys
from PIL import Image
# Usage: python3 scripts/gen-moka-icons.py <mokagram checkout>/Telegram
if len(sys.argv) != 2:
    sys.exit("usage: gen-moka-icons.py <mokagram>/Telegram")
MOKA = sys.argv[1]
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "assets", "icons", "moka")
RS = os.path.join(ROOT, "src", "moka_icons.rs")
rows = []
for line in open(MOKA + "/Resources/icon-themes/map.tsv", encoding="utf-8"):
    if line.startswith("#") or not line.strip():
        continue
    stock, _sharp, lucide = line.rstrip("\n").split("\t")
    rows.append((stock, lucide.split("/")[-1][:-4]))

def resolve(stock):
    rel = stock[len("stock/"):]
    base = MOKA + "/" + rel  # Resources/icons/.. or lib_ui/icons/..
    stem = base[:-4]
    for scale in (3, 2, 1):
        p = stem + (f"@{scale}x" if scale > 1 else "") + ".png"
        if os.path.exists(p):
            return p, scale
    return None, 0

# The stock mask a Lucide name takes when map.tsv lists several; "check" maps
# to the double read ticks, wrong for a checkbox, so it stays Lucide.
PREFER = {
    "arrow-left": "stock/Resources/icons/info/info_back.png",
    "send": "stock/Resources/icons/chat/input_send.png",
    "mic": "stock/Resources/icons/chat/input_record.png",
    "paperclip": "stock/Resources/icons/chat/input_attach.png",
    "phone": "stock/Resources/icons/top_bar_call.png",
    "video": "stock/Resources/icons/info/info_media_video.png",
}
# map.tsv is many stock masks to one Lucide name, so the first row is often
# another meaning (globe -> up/down arrows). These keep their Lucide icon.
SKIP = {
    "check", "audio-lines", "ban", "banknote", "bell-off", "blocks", "camera",
    "chevron-down", "chevron-up", "circle-check", "circle-plus", "eye", "eye-off",
    "external-link", "film", "folder-plus", "gem", "globe", "hash", "key-round",
    "link-off", "puzzle", "share-2", "shield-check", "shopping-bag",
    "sliders-horizontal", "terminal", "type", "upload", "x",
}
chosen = {}
for name, stock in PREFER.items():
    p, scale = resolve(stock)
    if p:
        chosen[name] = (p, scale, stock)
for stock, name in rows:
    if name in chosen or name in SKIP:
        continue
    p, scale = resolve(stock)
    if p:
        chosen[name] = (p, scale, stock)

for name, (p, scale, stock) in sorted(chosen.items()):
    im = Image.open(p).convert("L")
    # A canvas bigger than the 24 px menu grid (composer, title bar) is cut
    # to 24 around the glyph, at tdesktop's own scale, so strokes match.
    w, h = im.size
    grid = 24 * scale
    bb = im.point(lambda v: 255 if v > 8 else 0).getbbox()
    if bb and (w > grid or h > grid):
        side = max(grid, bb[2] - bb[0], bb[3] - bb[1])
        cx, cy = (bb[0] + bb[2]) / 2, (bb[1] + bb[3]) / 2
        left, top = round(cx - side / 2), round(cy - side / 2)
        canvas = Image.new("L", (side, side), 0)
        canvas.paste(im, (-left, -top))
        im = canvas
    w, h = im.size
    rgba = Image.new("RGBA", (w, h), (255, 255, 255, 0))
    rgba.putalpha(im)
    buf = io.BytesIO()
    rgba.save(buf, "PNG", optimize=True)
    b64 = base64.b64encode(buf.getvalue()).decode()
    vw, vh = w / scale, h / scale
    svg = (f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
           f'viewBox="0 0 {vw:g} {vh:g}" width="{vw:g}" height="{vh:g}">'
           f'<!-- {stock} (Telegram Desktop, GPL-3.0, via mokaGram) -->'
           f'<image width="{vw:g}" height="{vh:g}" xlink:href="data:image/png;base64,{b64}"/></svg>\n')
    open(os.path.join(OUT, name + ".svg"), "w", encoding="utf-8").write(svg)

with open(RS, "w", encoding="utf-8", newline="\n") as f:
    f.write("//! mokaGram's default icons (stock Telegram Desktop masks, GPL-3.0), served\n")
    f.write("//! in place of the Lucide icon of the same name. Generated from mokaGram's\n")
    f.write("//! `icon-themes/map.tsv`; credit in THIRD_PARTY.md.\n\n")
    f.write("/// The mokaGram icon for an asset path such as `icons/search.svg`.\n")
    f.write("pub(crate) fn get(path: &str) -> Option<&'static [u8]> {\n")
    f.write("    let bytes: &'static [u8] = match path {\n")
    for name in sorted(chosen):
        f.write(f'        "icons/{name}.svg" => include_bytes!("../assets/icons/moka/{name}.svg"),\n')
    f.write("        _ => return None,\n    };\n    Some(bytes)\n}\n")
print(len(chosen), "icons;", "missing:", sorted(set(n for _, n in rows) - set(chosen)))
