"""Derives web-size brand images from the source logos in src/assets.

Run from the project root:  python scripts/make-brand-assets.py
Sources (kept untouched): src/assets/Netra_Icon.png, src/assets/Netra_logo.png
Outputs: src/assets/brand/netra-icon-128.png, netra-icon-32.png, netra-logo.png
The wordmark source has a white background; it is made transparent so it can
sit on the light glass theme.
"""
from pathlib import Path

from PIL import Image

ASSETS = Path(__file__).resolve().parent.parent / "src" / "assets"
OUT = ASSETS / "brand"
OUT.mkdir(exist_ok=True)

icon = Image.open(ASSETS / "Netra_Icon.png").convert("RGBA")
for size in (128, 32):
    icon.resize((size, size), Image.LANCZOS).save(OUT / f"netra-icon-{size}.png", optimize=True)

logo = Image.open(ASSETS / "Netra_logo.png").convert("RGBA")
px = logo.load()
w, h = logo.size
for y in range(h):
    for x in range(w):
        r, g, b, _ = px[x, y]
        # Distance from white -> alpha; anti-aliased edges keep partial alpha.
        d = 255 - min(r, g, b)
        if d < 12:
            px[x, y] = (r, g, b, 0)
        elif d < 60:
            a = round((d - 12) / 48 * 255)
            px[x, y] = (r, g, b, a)
logo = logo.crop(logo.getbbox())
logo.thumbnail((640, 640), Image.LANCZOS)
logo.save(OUT / "netra-logo.png", optimize=True)
for p in sorted(OUT.iterdir()):
    print(p.name, Image.open(p).size, p.stat().st_size, "bytes")
