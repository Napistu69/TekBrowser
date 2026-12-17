#!/usr/bin/env python3
"""Draw assets/icon.png (1024 px) with Pillow only: a gold-and-ember globe inside TekTribe's dark glass square.

Then: npx tauri icon assets/icon.png -o src-tauri/icons   (makes the .ico, .icns and PNG sizes)
"""
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
S = 4
N = 1024 * S
GOLD, EMBER = (0xD9, 0xA4, 0x41), (0xE5, 0x57, 0x3B)


def lerp(a, b, t):
    return tuple(round(a[i] + (b[i] - a[i]) * t) for i in range(3))


def main():
    a, b = (0x1A, 0x0C, 0x08), (0x4A, 0x1F, 0x12)
    small = Image.new("RGBA", (256, 256))
    px = small.load()
    for y in range(256):
        for x in range(256):
            px[x, y] = lerp(a, b, (x + y) / 510) + (255,)
    bg = small.resize((N, N), Image.BILINEAR)
    mask = Image.new("L", (N, N), 0)
    ImageDraw.Draw(mask).rounded_rectangle([32 * S, 32 * S, 992 * S, 992 * S], radius=200 * S, fill=255)
    img = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    img.paste(bg, (0, 0), mask)
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([36 * S, 36 * S, 988 * S, 988 * S], radius=196 * S, outline=GOLD + (90,), width=8 * S)
    c, r, w = 512, 330, 44
    box = lambda rx, ry: [(c - rx) * S, (c - ry) * S, (c + rx) * S, (c + ry) * S]
    d.ellipse(box(r, r), outline=GOLD, width=w * S)                 # globe outline
    d.ellipse(box(r * 0.45, r), outline=EMBER, width=int(w * 0.8) * S)  # meridian
    d.line([((c - r) * S, c * S), ((c + r) * S, c * S)], fill=EMBER, width=int(w * 0.8) * S)  # equator
    for dy in (-0.55, 0.55):                                          # two latitude lines
        y = c + r * dy
        half = (r * r - (r * dy) ** 2) ** 0.5 - w * 0.4
        d.line([((c - half) * S, y * S), ((c + half) * S, y * S)], fill=GOLD, width=int(w * 0.6) * S)
    d.line([(c * S, (c - r) * S), (c * S, (c + r) * S)], fill=EMBER, width=int(w * 0.8) * S)
    out = img.resize((1024, 1024), Image.LANCZOS)
    (ROOT / "assets").mkdir(exist_ok=True)
    (ROOT / "public").mkdir(exist_ok=True)
    out.save(ROOT / "assets" / "icon.png")
    out.resize((256, 256), Image.LANCZOS).save(ROOT / "public" / "icon.png")
    print("wrote assets/icon.png and public/icon.png")


if __name__ == "__main__":
    main()
