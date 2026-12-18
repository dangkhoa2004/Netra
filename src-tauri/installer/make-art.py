"""Draws Netra's installer artwork from the app icon.

Run from apps/desktop:  python src-tauri/installer/make-art.py
Writes 24-bit BMPs next to this script; NSIS and WiX need BMP at these exact sizes.
"""
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).parent
ICON = Image.open(HERE.parent / "icons" / "icon.png").convert("RGBA")
FONTS = Path("C:/Windows/Fonts")
S = 4  # draw at 4x, then downscale for smooth edges

TOP = (9, 11, 15)        # --color-bg
BOTTOM = (24, 30, 38)    # --color-elevated
ACCENT = (110, 168, 254) # --color-primary
TEXT = (242, 245, 249)
MUTED = (168, 178, 193)


def font(name: str, size: int) -> ImageFont.FreeTypeFont:
    return ImageFont.truetype(str(FONTS / name), size * S)


def base(w: int, h: int) -> Image.Image:
    img = Image.new("RGB", (w * S, h * S))
    d = ImageDraw.Draw(img)
    for y in range(h * S):
        t = y / max(h * S - 1, 1)
        d.line([(0, y), (w * S, y)], fill=tuple(round(a + (b - a) * t) for a, b in zip(TOP, BOTTOM)))
    glow = Image.new("RGBA", img.size, (0, 0, 0, 0))
    r = min(w, h) * 0.9
    ImageDraw.Draw(glow).ellipse([(w * 0.8 - r) * S, (-r * 0.4) * S, (w * 0.8 + r) * S, (r * 1.2) * S], fill=(*ACCENT, 38))
    glow = glow.filter(ImageFilter.GaussianBlur(r * S * 0.5))
    img.paste(glow, (0, 0), glow)
    return img


def icon(img: Image.Image, x: float, y: float, size: int) -> None:
    ic = ICON.resize((size * S, size * S), Image.LANCZOS)
    img.paste(ic, (round(x * S), round(y * S)), ic)


def text(img, x, y, s, f, fill):
    ImageDraw.Draw(img).text((x * S, y * S), s, font=f, fill=fill)


def save(img: Image.Image, w: int, h: int, name: str) -> None:
    img.resize((w, h), Image.LANCZOS).convert("RGB").save(HERE / name, "BMP")
    print("wrote", name, f"{w}x{h}")


# NSIS sidebar (welcome/finish pages) 164x314
w, h = 164, 314
img = base(w, h)
icon(img, (w - 72) / 2, 56, 72)
d = ImageDraw.Draw(img)
for s, f, y, fill in [("Netra", font("segoeuib.ttf", 22), 142, TEXT), ("See what your", font("segoeui.ttf", 11), 176, MUTED), ("apps are doing.", font("segoeui.ttf", 11), 191, MUTED)]:
    tw = d.textlength(s, font=f) / S
    text(img, (w - tw) / 2, y, s, f, fill)
text(img, 14, h - 26, "Local only · no cloud", font("segoeui.ttf", 9), MUTED)
save(img, w, h, "nsis-sidebar.bmp")

# NSIS header 150x57
w, h = 150, 57
img = base(w, h)
icon(img, w - 46, 10, 36)
save(img, w, h, "nsis-header.bmp")

# WiX draws black text on the banner (left) and on the dialog's right part,
# so those areas stay light; only the dialog's left 164 px column is dark.
LIGHT = (255, 255, 255)

# WiX banner 493x58
w, h = 493, 58
img = Image.new("RGB", (w * S, h * S), LIGHT)
icon(img, w - 50, 9, 40)
save(img, w, h, "wix-banner.bmp")

# WiX dialog 493x312 (left 164 px is the art area)
w, h = 493, 312
img = Image.new("RGB", (w * S, h * S), LIGHT)
img.paste(base(164, h), (0, 0))
icon(img, 46, 60, 72)
text(img, 30, 146, "Netra", font("segoeuib.ttf", 22), TEXT)
text(img, 30, 180, "See what your apps", font("segoeui.ttf", 11), MUTED)
text(img, 30, 195, "are doing.", font("segoeui.ttf", 11), MUTED)
save(img, w, h, "wix-dialog.bmp")
