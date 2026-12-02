"""Builds the DMG window background from the Figma export of node 26:99
("Installation instructions" in "Pray1st · macOS installer redesign", file axhJO9QcVzuU2BUS3d13oN).

Finder draws the real Pray1st.app icon, the Applications alias icon and both names on top of
the background, so this removes the design's two icons and their titles by painting the card
colour over them; everything else stays pixel-identical to Figma. It also fills the export's
rounded bottom corners (window chrome, not content) with the page colour.

Usage (Pillow in any venv):
  python make-background.py <figma-1x.png 960x636> <figma-2x.png 1920x1272>
Writes background.png and background@2x.png next to this script; bundle.sh joins them into a
HiDPI TIFF with `tiffutil -cathidpicheck`.
"""
import os
import sys

from PIL import Image

PAGE = (248, 248, 243)  # #F8F8F3
CARD = (237, 243, 233)  # #EDF3E9, drag-to-install card
CORNER = 24  # covers the export's ~20 px window corner radius
# Content-coordinate boxes (left, top, right, bottom) around each icon, its shadow and its
# title; they stop above the subtitles ("Your prayer companion", "Drop the app here", y 411).
ERASE = [(167, 230, 327, 406), (603, 230, 763, 406)]


def build(src, scale, dst):
    im = Image.open(src).convert("RGB")
    w, h = im.size
    assert (w, h) == (960 * scale, 636 * scale), f"{src}: {w}x{h}, want {scale}x of 960x636"
    c = CORNER * scale
    for x in (0, w - c):
        im.paste(PAGE, (x, h - c, x + c, h))
    for l, t, r, b in ERASE:
        box = (l * scale, t * scale, r * scale, b * scale)
        # Self-check: the box edge must be plain card colour, so nothing outside it is cut.
        edge = [(x, y) for x in range(box[0], box[2]) for y in (box[1], box[3] - 1)]
        edge += [(x, y) for y in range(box[1], box[3]) for x in (box[0], box[2] - 1)]
        bad = [p for p in edge if im.getpixel(p) != CARD]
        assert not bad, f"{src}: erase box {box} cuts content at {bad[:3]}"
        im.paste(CARD, box)
    im.save(dst, optimize=True)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    here = os.path.dirname(os.path.abspath(__file__))
    build(sys.argv[1], 1, os.path.join(here, "background.png"))
    build(sys.argv[2], 2, os.path.join(here, "background@2x.png"))
