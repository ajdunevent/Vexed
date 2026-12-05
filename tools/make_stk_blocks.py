#!/usr/bin/env python3
"""Builds the SuperTuxKart block set from the character icons in tools/stk-icons.

Usage: make_stk_blocks.py <repo>/tools/stk-icons <repo>/data/blocksets/supertuxkart
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter

SIZE = 128
SS = 4

# (icon, tile top colour, tile bottom colour, shadow colour)
BLOCKS = [
    ("tux_icon.png", (153, 193, 241), (98, 160, 234), (28, 113, 216)),
    ("gnuicon.png", (255, 190, 111), (255, 163, 72), (198, 70, 0)),
    ("nolokicon.png", (143, 240, 164), (87, 227, 137), (38, 162, 105)),
    ("pidginicon.png", (220, 138, 221), (192, 97, 203), (129, 61, 156)),
    ("puffy-icon.png", (91, 200, 216), (33, 144, 164), (14, 93, 107)),
    ("adiumyicon.png", (249, 240, 107), (246, 211, 45), (229, 165, 10)),
    ("amanda_icon.png", (246, 97, 81), (224, 27, 36), (165, 29, 45)),
    ("kiki_icon.png", (245, 169, 203), (230, 107, 163), (181, 55, 109)),
]


def tile(top, bottom, shadow):
    s = SIZE * SS
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    r = 26 * SS
    d = ImageDraw.Draw(img)
    d.rounded_rectangle((6 * SS, 8 * SS, s - 6 * SS, s - 4 * SS), r, fill=shadow + (255,))
    face = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    grad = Image.new("RGBA", (1, s))
    for y in range(s):
        t = min(1.0, y / (s * 0.6))
        grad.putpixel((0, y), tuple(int(top[i] + (bottom[i] - top[i]) * t) for i in range(3)) + (255,))
    grad = grad.resize((s, s))
    mask = Image.new("L", (s, s), 0)
    ImageDraw.Draw(mask).rounded_rectangle((6 * SS, 4 * SS, s - 6 * SS, s - 8 * SS), r, fill=255)
    face.paste(grad, (0, 0), mask)
    img.alpha_composite(face)
    return img


def main():
    src, out = Path(sys.argv[1]), Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for i, (icon, top, bottom, shadow) in enumerate(BLOCKS, 1):
        img = tile(top, bottom, shadow)
        s = SIZE * SS
        face = Image.open(src / icon).convert("RGBA")
        fs = int(s * 0.84)
        face = face.resize((fs, fs), Image.LANCZOS)
        drop = Image.new("RGBA", face.size, (0, 0, 0, 0))
        drop.putalpha(face.getchannel("A").point(lambda a: a * 0.35))
        drop = drop.filter(ImageFilter.GaussianBlur(3 * SS))
        off = ((s - fs) // 2, (s - fs) // 2 - 2 * SS)
        img.alpha_composite(drop, (off[0], off[1] + 3 * SS))
        img.alpha_composite(face, off)
        img.resize((SIZE, SIZE), Image.LANCZOS).save(out / f"block{i}.png")


if __name__ == "__main__":
    main()
