"""Gera atlas_rgba_nude.png: troca roupa/botas/top/choker por pele preservando sombreamento."""

import json
import os
from PIL import Image, ImageDraw, ImageFilter, ImageChops

BASE = r"D:\aether_engine\target"
SRC = os.path.join(BASE, "textures", "atlas_rgba.png")
UVS = os.path.join(BASE, "demon_preview", "uvs.json")
DST = os.path.join(BASE, "textures", "atlas_rgba_nude.png")
PREVIEW = os.path.join(BASE, "demon_preview", "atlas_nude_preview.png")

SKIN = (254, 227, 209)  # pele clara amostrada do abdome no atlas original
GARMENTS = ["PSX_Calca_Bolsos", "PSX_Calca_Pernas", "PSX_Calca_Quadril", "PSX_Coturnos"]


def polygon_mask(faces, size=1024):
    m = Image.new("L", (size, size), 0)
    d = ImageDraw.Draw(m)
    for face in faces:
        if len(face) >= 3:
            pts = [(int(round(x)), int(round(y))) for x, y in face]
            d.polygon(pts, fill=255)
    return m.filter(ImageFilter.MaxFilter(3))


def tinted_from_factor(factor, skin=SKIN):
    """factor: imagem L onde 255 = luz cheia. Devolve RGB tingido de pele."""
    channels = []
    for c in skin:
        channels.append(factor.point(lambda v, c=c: min(255, int(c * v / 255))))
    return Image.merge("RGB", channels)


def main():
    im = Image.open(SRC).convert("RGB")
    uvs = json.load(open(UVS, encoding="utf-8"))
    w, h = im.size

    # --- 1) calca + botas: pele com sombreamento suave das dobras ---
    garment_mask = Image.new("L", (w, h), 0)
    for name in GARMENTS:
        if name in uvs:
            garment_mask = ImageChops.lighter(garment_mask, polygon_mask(uvs[name], w))

    lum = im.convert("L")
    # suaviza bolso/costura/ziper; mantem so o relevo geral das dobras
    soft_lum = lum.filter(ImageFilter.GaussianBlur(6))
    factor = soft_lum.point(lambda v: int(255 * (0.80 + 0.20 * min(v, 200) / 200.0)))
    tinted = tinted_from_factor(factor)
    result = Image.composite(tinted, im, garment_mask)

    # --- 2) top preto do tronco: pele lisa com leve sombreamento ---
    dark = lum.point(lambda v: 255 if v < 135 else 0)
    # Area do tronco: inclui lateral das alcas, mas para antes das tatuagens
    limit = Image.new("L", (w, h), 0)
    ImageDraw.Draw(limit).rectangle((138, 282, 380, 500), fill=255)
    top_mask = ImageChops.multiply(limit, dark).filter(ImageFilter.MaxFilter(5))

    smooth = lum.filter(ImageFilter.GaussianBlur(22))
    soft_factor = smooth.point(lambda v: int(255 * (0.92 + 0.08 * min(v, 180) / 180.0)))
    result = Image.composite(tinted_from_factor(soft_factor), result, top_mask)

    # --- 3) choker do pescoco ---
    neck_mask = polygon_mask(uvs.get("PSX_Pescoco", []), w)
    neck_dark = ImageChops.multiply(neck_mask, dark).filter(ImageFilter.MaxFilter(3))
    result = Image.composite(tinted_from_factor(soft_factor), result, neck_dark)

    result.save(DST)
    result.resize((512, 512)).save(PREVIEW)
    print("ATLAS_NUDE:", DST)
    print("PREVIEW:", PREVIEW)


if __name__ == "__main__":
    main()
