#!/usr/bin/env python3
"""Generates the default "Vexed" block set as SVG, plus blank tiles for the intro letters.

Usage: make_vexed_blocks.py <repo>/data/blocksets/vexed
"""
import math
import sys
from pathlib import Path

# (base colour, light colour, dark colour, glyph colour)
COLOURS = [
    ("#e01b24", "#f66151", "#a51d2d", "#ffffff"),
    ("#ff7800", "#ffa348", "#c64600", "#ffffff"),
    ("#f6d32d", "#f9f06b", "#e5a50a", "#7a5a00"),
    ("#33d17a", "#8ff0a4", "#26a269", "#ffffff"),
    ("#3584e4", "#99c1f1", "#1a5fb4", "#ffffff"),
    ("#9141ac", "#c061cb", "#613583", "#ffffff"),
    ("#e66ba3", "#f5a9cb", "#b5376d", "#ffffff"),
    ("#2190a4", "#5bc8d8", "#0e5d6b", "#ffffff"),
]


def star(cx, cy, r_out, r_in, points=5, rot=-90):
    pts = []
    for i in range(points * 2):
        r = r_out if i % 2 == 0 else r_in
        a = math.radians(rot + i * 180 / points)
        pts.append(f"{cx + r * math.cos(a):.2f},{cy + r * math.sin(a):.2f}")
    return f'<polygon points="{" ".join(pts)}"/>'


def polygon(cx, cy, r, sides, rot=-90):
    pts = []
    for i in range(sides):
        a = math.radians(rot + i * 360 / sides)
        pts.append(f"{cx + r * math.cos(a):.2f},{cy + r * math.sin(a):.2f}")
    return f'<polygon points="{" ".join(pts)}"/>'


GLYPHS = [
    '<circle cx="32" cy="32" r="12"/>',
    polygon(32, 34.5, 14, 3),
    star(32, 33, 14.5, 6.5),
    '<rect x="21" y="21" width="22" height="22" rx="3"/>',
    polygon(32, 32, 14, 4),
    '<path d="M32 45 C20 37 17 30 20 25 C23 20 29 20 32 25 C35 20 41 20 44 25 C47 30 44 37 32 45 Z"/>',
    '<path d="M27 19h10v8h8v10h-8v8H27v-8h-8V27h8z"/>',
    polygon(32, 32, 13.5, 6, 0),
]

BLOCK = """<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
  <defs>
    <linearGradient id="face" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="{light}"/>
      <stop offset="0.55" stop-color="{base}"/>
      <stop offset="1" stop-color="{base}"/>
    </linearGradient>
  </defs>
  <rect x="3" y="4" width="58" height="58" rx="13" fill="{dark}"/>
  <rect x="3" y="2" width="58" height="56" rx="13" fill="url(#face)"/>
  <rect x="7" y="5" width="50" height="16" rx="8" fill="#ffffff" opacity="0.18"/>
  <g fill="{dark}" opacity="0.35" transform="translate(0 1.5)">{glyph}</g>
  <g fill="{glyph_colour}">{glyph}</g>
</svg>
"""

def main():
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    for i, ((base, light, dark, glyph_colour), glyph) in enumerate(zip(COLOURS, GLYPHS), 1):
        (out / f"block{i}.svg").write_text(BLOCK.format(
            base=base, light=light, dark=dark, glyph_colour=glyph_colour, glyph=glyph))
        (out / f"tile{i}.svg").write_text(BLOCK.format(
            base=base, light=light, dark=dark, glyph_colour=glyph_colour, glyph=""))


if __name__ == "__main__":
    main()
