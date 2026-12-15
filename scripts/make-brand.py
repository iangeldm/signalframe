#!/usr/bin/env python3
"""Genera todos los formatos del logo de SignalFrame a partir de assets/brand/signalframe.png.

Salidas (todas se versionan; este script es la única fuente de verdad):
  resources/windows/signalframe.ico   icono de la app (ventana, barra de tareas, Explorador)
  docs/icon.png                       icono del README
  web/img/                            favicon, apple-touch-icon, iconos del manifiesto, tarjeta og
  assets/brand/                       logo con fondo transparente, icono de app, avatar y banners

Requiere Pillow.  Uso: python scripts/make-brand.py
"""
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
BRAND = ROOT / "assets" / "brand"
SOURCE = BRAND / "signalframe.png"

# Zona del dibujo dentro del PNG original (el resto es fondo negro).
GLYPH_BOX = (273, 415, 981, 836)
INK_WHITE = (240, 239, 238)
FONTS = ["consolab.ttf", "DejaVuSansMono-Bold.ttf", "Menlo.ttc", "arialbd.ttf"]


def glyph() -> Image.Image:
    """El dibujo con fondo transparente: la opacidad sale de la luminosidad sobre el negro."""
    rgb = np.asarray(Image.open(SOURCE).convert("RGB").crop(GLYPH_BOX)).astype(float)
    peak = rgb.max(axis=2)
    alpha = np.clip(peak / 235.0, 0, 1)
    color = np.where(alpha[..., None] > 0, rgb / np.maximum(alpha[..., None], 1e-3), 0)
    out = np.dstack([np.clip(color, 0, 255), alpha * 255]).astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def font(size: int) -> ImageFont.FreeTypeFont:
    for name in FONTS:
        try:
            return ImageFont.truetype(name, size)
        except OSError:
            continue
    return ImageFont.load_default(size)


def place(canvas: Image.Image, mark: Image.Image, width: int, center: tuple[int, int]) -> None:
    height = round(mark.height * width / mark.width)
    scaled = mark.resize((width, height), Image.LANCZOS)
    canvas.alpha_composite(scaled, (center[0] - width // 2, center[1] - height // 2))


def tile(size: int, mark: Image.Image, fill: float = 0.78, rounded: bool = True) -> Image.Image:
    """Icono de app: cuadrado negro (con esquinas redondeadas) y el dibujo centrado."""
    ss = 4
    s = size * ss
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    if rounded:
        m = round(s * 0.02)
        d.rounded_rectangle((m, m, s - 1 - m, s - 1 - m), radius=round(s * 0.2), fill=(0, 0, 0, 255), outline=(41, 41, 41, 255), width=max(1, s // 170))
    else:
        d.rectangle((0, 0, s, s), fill=(0, 0, 0, 255))
    place(img, mark, round(s * fill), (s // 2, s // 2))
    return img.resize((size, size), Image.LANCZOS)


def card(width: int, height: int, mark: Image.Image, mark_w: float, text: bool = True, left: bool = False) -> Image.Image:
    """Tarjeta de marca: fondo negro, dibujo y (opcional) el nombre con su lema."""
    img = Image.new("RGBA", (width, height), (0, 0, 0, 255))
    d = ImageDraw.Draw(img)
    mw = round(width * mark_w)
    mh = round(mark.height * mw / mark.width)
    if not text:
        place(img, mark, mw, (width // 2, height // 2))
        return img
    title, tagline = font(round(height * 0.11)), font(round(height * 0.045))
    if left:
        cy = height // 2
        gap = round(width * 0.04)
        text_w = max(d.textlength("SignalFrame", font=title), d.textlength("Go live everywhere at once", font=tagline))
        start = round((width - (mw + gap + text_w)) / 2)
        place(img, mark, mw, (start + mw // 2, cy))
        x = start + mw + gap
        d.text((x, cy - round(height * 0.05)), "SignalFrame", font=title, fill=INK_WHITE, anchor="lm")
        d.text((x, cy + round(height * 0.1)), "Go live everywhere at once", font=tagline, fill=(163, 163, 168), anchor="lm")
    else:
        top = round(height * 0.5) - (mh + round(height * 0.26)) // 2
        place(img, mark, mw, (width // 2, top + mh // 2))
        y = top + mh + round(height * 0.1)
        d.text((width // 2, y), "SignalFrame", font=title, fill=INK_WHITE, anchor="mm")
        d.text((width // 2, y + round(height * 0.11)), "Go live everywhere at once", font=tagline, fill=(163, 163, 168), anchor="mm")
    return img


def save(img: Image.Image, path: Path, **kw) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    img.save(path, **kw)
    print(f"  {path.relative_to(ROOT)}  {img.width}x{img.height}")


def main() -> None:
    mark = glyph()
    save(mark, BRAND / "signalframe-transparent.png")

    # App (Windows): varios tamaños dentro de un único .ico.
    master = tile(256, mark, 0.8)
    sizes = (16, 20, 24, 32, 40, 48, 64, 96, 128, 256)
    master.save(ROOT / "resources" / "windows" / "signalframe.ico", format="ICO", sizes=[(s, s) for s in sizes])
    print("  resources/windows/signalframe.ico  " + ",".join(map(str, sizes)))
    save(tile(1024, mark, 0.78), BRAND / "app-icon-1024.png")
    save(tile(512, mark, 0.78), ROOT / "docs" / "icon.png")

    # Web.
    web = ROOT / "web" / "img"
    save(tile(256, mark, 0.8), web / "icon.png")
    save(tile(64, mark, 0.84), web / "favicon.png")
    tile(48, mark, 0.84).save(web / "favicon.ico", format="ICO", sizes=[(16, 16), (32, 32), (48, 48)])
    print("  web/img/favicon.ico  16,32,48")
    save(tile(180, mark, 0.72, rounded=False), web / "apple-touch-icon.png")
    save(tile(192, mark, 0.78), web / "icon-192.png")
    save(tile(512, mark, 0.78), web / "icon-512.png")
    save(card(1200, 630, mark, 0.26), web / "og.png")

    # Redes: avatar cuadrado, tarjeta de enlaces y portadas.
    save(card(800, 800, mark, 0.6, text=False), BRAND / "social-avatar-800.png")
    save(card(1200, 630, mark, 0.26), BRAND / "social-card-1200x630.png")
    save(card(1280, 640, mark, 0.26), BRAND / "social-github-1280x640.png")
    save(card(1500, 500, mark, 0.2, left=True), BRAND / "social-banner-x-1500x500.png")
    save(card(2560, 1440, mark, 0.2, left=True), BRAND / "social-banner-youtube-2560x1440.png")


if __name__ == "__main__":
    main()
