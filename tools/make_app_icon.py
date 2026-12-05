#!/usr/bin/env python3
"""Generates the application icons from the Vexed block designs.

Usage: make_app_icon.py <repo>/data/icons/hicolor
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from make_vexed_blocks import BLOCK, COLOURS, GLYPHS  # noqa: E402


def block_group(index, x, y, size):
    base, light, dark, glyph_colour = COLOURS[index]
    svg = BLOCK.format(base=base, light=light, dark=dark, glyph_colour=glyph_colour, glyph=GLYPHS[index])
    body = re.search(r"<svg[^>]*>(.*)</svg>", svg, re.S).group(1)
    body = body.replace('id="face"', f'id="face{index}"').replace("url(#face)", f"url(#face{index})")
    return f'<g transform="translate({x} {y}) scale({size / 64})">{body}</g>'


def main():
    out = Path(sys.argv[1])
    blocks = "".join([
        block_group(0, 20, 22, 44),
        block_group(4, 64, 22, 44),
        block_group(3, 20, 64, 44),
        block_group(0, 64, 64, 44),
    ])
    icon = f"""<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">
  <defs>
    <linearGradient id="base" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#5e5c64"/>
      <stop offset="1" stop-color="#3d3846"/>
    </linearGradient>
  </defs>
  <rect x="8" y="14" width="112" height="108" rx="22" fill="#241f31"/>
  <rect x="8" y="8" width="112" height="108" rx="22" fill="url(#base)"/>
  {blocks}
</svg>
"""
    (out / "scalable/apps/net.dunevent.Vexed.svg").write_text(icon)
    symbolic = """<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">
  <g fill="#222222">
    <rect x="1" y="1" width="6.5" height="6.5" rx="1.5"/>
    <rect x="8.5" y="1" width="6.5" height="6.5" rx="1.5"/>
    <rect x="1" y="8.5" width="6.5" height="6.5" rx="1.5"/>
    <rect x="8.5" y="8.5" width="6.5" height="6.5" rx="1.5" opacity="0.5"/>
  </g>
</svg>
"""
    (out / "symbolic/apps/net.dunevent.Vexed-symbolic.svg").write_text(symbolic)


if __name__ == "__main__":
    main()
