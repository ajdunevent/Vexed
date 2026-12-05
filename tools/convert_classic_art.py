#!/usr/bin/env python3
"""Converts the Vexed 2.2 hi-res bitmaps into transparent PNGs.

Usage: convert_classic_art.py <vexed-2.2-source>/game <repo>/data/blocksets
"""
import sys
from pathlib import Path
from PIL import Image

WHITE = (255, 255, 255)
PINK = (227, 35, 173)

SETS = {
    "original": (["original/hires/block%d.bmp" % i for i in range(1, 9)], WHITE),
    "pills": (["pills/hires/pill%d.bmp" % i for i in range(1, 9)], WHITE),
    "greek": (["greek/hires/gkh%d.bmp" % i for i in range(1, 9)], PINK),
    "flags": ([f"flags/hires/{n}.bmp" for n in
               ["vanatu", "tonga", "sweden", "germany", "GB", "france", "czech", "US"]], PINK),
    "jewels": (["jewels/hires/jewel%d.bmp" % i for i in range(1, 9)], WHITE),
    "symbols": (["symbols/hires/int%d.bmp" % i for i in range(1, 9)], PINK),
}


def key_out(im, key, flood):
    im = im.convert("RGBA")
    px = im.load()
    w, h = im.size
    if not flood:
        for y in range(h):
            for x in range(w):
                if px[x, y][:3] == key:
                    px[x, y] = (0, 0, 0, 0)
        return im
    # White also appears as highlights inside blocks, so only edge-connected white is cleared.
    stack = [(x, y) for x in range(w) for y in (0, h - 1)] + [(x, y) for y in range(h) for x in (0, w - 1)]
    seen = set()
    while stack:
        x, y = stack.pop()
        if (x, y) in seen or not (0 <= x < w and 0 <= y < h):
            continue
        seen.add((x, y))
        if px[x, y][:3] != key:
            continue
        px[x, y] = (0, 0, 0, 0)
        stack += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
    return im


def main():
    src, dst = Path(sys.argv[1]), Path(sys.argv[2])
    for name, (files, key) in SETS.items():
        out = dst / name
        out.mkdir(parents=True, exist_ok=True)
        for i, f in enumerate(files, 1):
            key_out(Image.open(src / "blockset" / f), key, key == WHITE).save(out / f"block{i}.png")
    key_out(Image.open(src / "blockset/wall/hires/wall.bmp"), WHITE, True).save(dst / "wall-classic.png")


if __name__ == "__main__":
    main()
