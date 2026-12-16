"""Pack the renders of tools/blender/soldier.py into game-style sprite sheets.

    python -I tools/blender/pack.py RENDER_DIR OUT_DIR [--compare SHEET.png]

For every `<anim>_<dir>_<NN>.png` it adds a thin dark outline (the style bible
asks for a ~1 px warm dark outline on units), downsamples 2x with a proper
filter and writes one horizontal strip per animation and direction,
`<anim>_<dir>.png`, in the same 160 px cell layout as assets/units/*.png.
It also writes `contact_<anim>.png`, a grid of all 8 directions, and, with
--compare, a side-by-side against the current painted sheet.
"""

import glob
import os
import sys
from collections import defaultdict

from PIL import Image, ImageFilter

CELL = 160
OUTLINE = (38, 24, 20)


def outline(im):
    """Dark outline drawn outside the silhouette, 2 px at 2x = 1 px final."""
    a = im.getchannel("A").point(lambda v: 255 if v > 40 else 0)
    grown = a.filter(ImageFilter.MaxFilter(5))
    base = Image.new("RGBA", im.size, OUTLINE + (0,))
    base.putalpha(grown)
    base.alpha_composite(im)
    return base


def contact(out_dir, name, views, cell, dst):
    """One image with the 5 game strips of a unit, one row per view."""
    rows = [Image.open(os.path.join(out_dir, f"{name}_{v}.png")) for v in views]
    sheet = Image.new("RGBA", (rows[0].width, cell * len(rows)), (96, 120, 70, 255))
    for i, r in enumerate(rows):
        sheet.alpha_composite(r, (0, i * cell))
    sheet.save(dst)


def main():
    src, dst = sys.argv[1], sys.argv[2]
    os.makedirs(dst, exist_ok=True)
    groups = defaultdict(list)
    for f in sorted(glob.glob(os.path.join(src, "*_*_*.png"))):
        anim, d, _ = os.path.basename(f)[:-4].split("_")
        groups[(anim, d)].append(f)
    cells = {}
    for (anim, d), files in groups.items():
        frames = []
        for f in files:
            im = Image.open(f).convert("RGBA")
            im = outline(im).resize((CELL, CELL), Image.LANCZOS)
            frames.append(im)
        strip = Image.new("RGBA", (CELL * len(frames), CELL))
        for i, fr in enumerate(frames):
            strip.paste(fr, (i * CELL, 0))
        strip.save(os.path.join(dst, f"{anim}_{d}.png"))
        cells[(anim, d)] = frames
    order = ["nw", "n", "ne", "w", "s", "e", "sw", "se"]  # screen-like 3x3 grid
    for anim in sorted({a for a, _ in cells}):
        n = len(cells.get((anim, "s"), cells.get((anim, "se"), [])))
        if not n:
            continue
        sheet = Image.new("RGBA", (CELL * n, CELL * 8), (96, 120, 70, 255))
        for r, d in enumerate(["s", "sw", "w", "nw", "n", "ne", "e", "se"]):
            for i, fr in enumerate(cells.get((anim, d), [])):
                sheet.alpha_composite(fr, (i * CELL, r * CELL))
        sheet.save(os.path.join(dst, f"contact_{anim}.png"))
    if "--compare" in sys.argv:
        ref = Image.open(sys.argv[sys.argv.index("--compare") + 1]).convert("RGBA")
        mine = cells[("walk", "se")]
        w = max(ref.width, CELL * len(mine))
        out = Image.new("RGBA", (w, CELL * 2), (96, 120, 70, 255))
        out.alpha_composite(ref, (0, 0))
        for i, fr in enumerate(mine):
            out.alpha_composite(fr, (i * CELL, CELL))
        out.save(os.path.join(dst, "compare_se.png"))


if __name__ == "__main__":
    main()
