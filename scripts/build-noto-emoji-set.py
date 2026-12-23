#!/usr/bin/env python3
"""Build `emoji-set-noto.zip`, the downloadable Noto pack.

    python scripts/build-noto-emoji-set.py <noto-emoji checkout> <out.zip>

The checkout is googlefonts/noto-emoji at e20cbc2b; only `2D/png/72`,
`2D/svg/LICENSE`, `LICENSE` and `third_party/region-flags` are read. Prints
the size and SHA-256 that `src/emoji_sets_style/catalog.rs` pins. Needs Pillow;
another libwebp version may give another hash. Format:
docs/decisions/emoji-set-style.md.
"""
import hashlib
import io
import json
import sys
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

CELL, COLUMNS, ROWS = 72, 16, 16
# Flags keep their shape inside this box, so square and wide ones look even.
FLAG_BOX = (72, 54)
TABLE = Path(__file__).resolve().parent.parent / "assets/emoji/emoji-17.tsv"
NOTICE = """\
Noto Emoji, Copyright Google LLC, https://github.com/googlefonts/noto-emoji
Image resources licensed under the Apache License 2.0; the project's fonts under
the SIL Open Font License 1.1 (both full texts below). Flags come from
region-flags and are in the public domain or otherwise exempt from copyright
(notice below).
Changes: Qiro resized the flags, recompressed all images as lossless WebP and
packed them into 16x16 sprite sheets. No artwork was redrawn.
"""


def emoji_list():
    for line in TABLE.read_text(encoding="utf-8").splitlines():
        parts = line.split("\t")
        if not line.startswith("#") and len(parts) >= 3 and parts[1] != "emoji":
            yield parts[1].replace("\ufe0f", "")


def open_png(path):
    # A few flags are links to another (BV is NO); Windows checkouts and raw
    # downloads hold those as a text file with the target's name.
    if path.stat().st_size < 64:
        path = path.with_name(path.read_text().strip())
    return Image.open(path).convert("RGBA")


def picture(src, emoji):
    points = [ord(c) for c in emoji]
    path = src / "2D/png/72" / ("emoji_u" + "_".join(f"{p:04x}" for p in points) + ".png")
    if path.is_file():
        image = open_png(path)
        image.thumbnail((CELL, CELL), Image.LANCZOS)
        return image
    if 0x1F1E6 <= points[0] <= 0x1F1FF:
        region = "".join(chr(p - 0x1F1E6 + ord("A")) for p in points)
    else:  # England, Scotland, Wales: a black flag spelled out in tag characters
        tags = "".join(chr(p - 0xE0000) for p in points[1:-1]).upper()
        region = f"{tags[:2]}-{tags[2:]}"
    image = open_png(src / f"third_party/region-flags/png/{region}.png")
    scale = min(FLAG_BOX[0] / image.width, FLAG_BOX[1] / image.height)
    size = (round(image.width * scale), round(image.height * scale))
    return image.resize(size, Image.LANCZOS)


def main(src, out):
    emoji = list(emoji_list())
    per_sheet = COLUMNS * ROWS
    index = {key: [i // per_sheet, i % per_sheet] for i, key in enumerate(emoji)}

    def sheet(start):
        image = Image.new("RGBA", (COLUMNS * CELL, ROWS * CELL))
        for cell, key in enumerate(emoji[start : start + per_sheet]):
            art = picture(src, key)
            x = cell % COLUMNS * CELL + (CELL - art.width) // 2
            y = cell // COLUMNS * CELL + (CELL - art.height) // 2
            image.paste(art, (x, y))
        data = io.BytesIO()
        image.save(data, "WEBP", lossless=True, quality=100, method=6)
        return data.getvalue()

    with ThreadPoolExecutor(4) as pool:
        sheets = list(pool.map(sheet, range(0, len(emoji), per_sheet)))
    files = {f"emoji_{n}.webp": data for n, data in enumerate(sheets, 1)}
    assert len(index) == len(emoji), "an emoji is listed twice"
    config = {
        "version": 1, "cell": CELL, "columns": COLUMNS, "rows": ROWS,
        "sheets": len(files), "unicode": "17.0", "index": index,
    }
    licenses = [("Apache License 2.0", "2D/svg/LICENSE"), ("SIL Open Font License 1.1", "LICENSE"),
                ("region-flags", "third_party/region-flags/LICENSE")]
    text = NOTICE + "".join(
        f"\n===== {name} =====\n\n{(src / path).read_text(encoding='utf-8')}" for name, path in licenses
    )
    files = {
        "config.json": json.dumps(config, ensure_ascii=False, separators=(",", ":")).encode(),
        "LICENSE.txt": text.encode(),
        **files,
    }
    with zipfile.ZipFile(out, "w", zipfile.ZIP_STORED) as pack:
        for name, data in files.items():
            pack.writestr(zipfile.ZipInfo(name), data)
    data = Path(out).read_bytes()
    print(f"{len(emoji)} emoji, {len(data)} bytes, sha256 {hashlib.sha256(data).hexdigest()}")


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
