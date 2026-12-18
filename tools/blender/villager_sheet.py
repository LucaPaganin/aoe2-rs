"""Contact sheets for the villager prototype (Pillow only).

    python tools/blender/villager_sheet.py DIR OUT.png rows...   row = anim:dir  (frames) or anim:* (directions, frame 0)
    python tools/blender/villager_sheet.py DIR OUT.png --game ZOOM  (in-game scale composite)
    python tools/blender/villager_sheet.py --export DIR ASSETS_DIR   [PREFIX]  (strips for the game; PREFIX workerf for the woman)
    python tools/blender/villager_sheet.py --export-footman DIR ASSETS_DIR     (soldier walk, attack, death strips)
    python tools/blender/villager_sheet.py --export-pikeman DIR ASSETS_DIR     (pikeman walk, attack, death strips)
    python tools/blender/villager_sheet.py --export-archer DIR ASSETS_DIR      (archer walk, shot, death strips)
    python tools/blender/villager_sheet.py --export-ram DIR ASSETS_DIR          (ram walk, attack, idle, death strips, 320 px cells)
    python tools/blender/villager_sheet.py --export-rider DIR ASSETS_DIR [UNIT] (knight or scout walk, attack, idle, death strips, 256 px cells)
"""

import glob
import os
import sys

from PIL import Image

GRASS = (96, 140, 70, 255)


def row(d, spec):
    anim, which = spec.split(":")
    if which == "*":
        order = ["s", "se", "e", "ne", "n", "nw", "w", "sw"]
        files = [f"{d}/{anim}_{k}_00.png" for k in order]
    else:
        files = sorted(glob.glob(f"{d}/{anim}_{which}_*.png"))
    return [Image.open(f) for f in files if os.path.exists(f)]


def sheet(d, out, specs):
    rows = [row(d, s) for s in specs]
    w = max(len(r) for r in rows) * 160
    im = Image.new("RGBA", (w, 160 * len(rows)), GRASS)
    for y, r in enumerate(rows):
        for x, t in enumerate(r):
            im.alpha_composite(t, (x * 160, y * 160))
    im.convert("RGB").save(out)


def game(d, out, zoom):
    """Game scale: the client draws the 160 px cell at zoom/4 (TILE 32 = 128/4);
    result is shown magnified (nearest) to about 1280 px wide so it can be inspected."""
    k = zoom / 4
    specs = ["idle:s", "walk:e", "carry:e", "chop:e", "chop:se"]
    rows = [row(d, s)[:8] for s in specs]
    cw = int(160 * k)
    im = Image.new("RGBA", (8 * cw, len(rows) * cw), GRASS)
    for y, r in enumerate(rows):
        for x, t in enumerate(r):
            im.alpha_composite(t.resize((cw, cw), Image.LANCZOS), (x * cw, y * cw))
    mag = max(1, int(1280 / im.width))
    im = im.resize((im.width * mag, im.height * mag), Image.NEAREST)
    im.convert("RGB").save(out)


NAMES = {"build": "worker_build_{v}", "forage": "worker_forage_{v}", "farm": "worker_farm_{v}", "walk": "worker_{v}", "chop": "worker_chop_{v}", "mine": "worker_mine_{v}", "carry": "worker_carry_{v}",
         "carry_food": "worker_carry_food_{v}", "carry_gold": "worker_carry_gold_{v}", "carry_stone": "worker_carry_stone_{v}"}


# the footman (tools/blender/footman.py): walk replaces the old soldier sheet; the death strip has
# only the east view (corpses are drawn from the side and mirrored)
FOOTMAN_NAMES = {"walk": ("soldier_{v}", ("s", "se", "e", "ne", "n")), "attack": ("soldier_attack_{v}", ("s", "se", "e", "ne", "n")), "death": ("soldier_death_{v}", ("e",))}


PIKEMAN_NAMES = {"walk": ("pikeman_{v}", ("s", "se", "e", "ne", "n")), "attack": ("pikeman_attack_{v}", ("s", "se", "e", "ne", "n")), "death": ("pikeman_death_{v}", ("e",))}


ARCHER_NAMES = {"walk": ("archer_{v}", ("s", "se", "e", "ne", "n")), "shoot": ("archer_attack_{v}", ("s", "se", "e", "ne", "n")), "death": ("archer_death_{v}", ("e",))}


RAM_NAMES = {"walk": ("ram_{v}", ("s", "se", "e", "ne", "n")), "attack": ("ram_attack_{v}", ("s", "se", "e", "ne", "n")), "death": ("ram_death_{v}", ("e",))}
RIDER_NAMES = {"walk": ("{unit}_{v}", ("s", "se", "e", "ne", "n")), "attack": ("{unit}_attack_{v}", ("s", "se", "e", "ne", "n")), "idle": ("{unit}_idle_{v}", ("s", "se", "e", "ne", "n")), "death": ("{unit}_death_{v}", ("e",))}


def export_footman(d, outdir, names=FOOTMAN_NAMES, cell=160, unit=""):
    for anim, (name, views) in names.items():
        for v in views:
            fr = row(d, f"{anim}:{v}")
            strip = Image.new("RGBA", (cell * len(fr), cell), (0, 0, 0, 0))
            for i, t in enumerate(fr):
                strip.paste(t, (i * cell, 0))
            strip.save(os.path.join(outdir, name.format(v=v, unit=unit) + ".png"), optimize=True)


def export(d, outdir, prefix="worker"):
    """Strips for the game: one row of frames per animation and view (5 views,
    the three west views are mirrors in the client)."""
    for anim, name in NAMES.items():
        for v in ("s", "se", "e", "ne", "n"):
            fr = row(d, f"{anim}:{v}")
            if not fr:
                continue
            strip = Image.new("RGBA", (160 * len(fr), 160), (0, 0, 0, 0))
            for i, t in enumerate(fr):
                strip.paste(t, (i * 160, 0))
            strip.save(os.path.join(outdir, name.format(v=v).replace("worker", prefix, 1) + ".png"), optimize=True)


if __name__ == "__main__":
    d, out = sys.argv[1], sys.argv[2]
    if d == "--export-footman":
        export_footman(out, sys.argv[3])
    elif d == "--export-pikeman":
        export_footman(out, sys.argv[3], PIKEMAN_NAMES)
    elif d == "--export-archer":
        export_footman(out, sys.argv[3], ARCHER_NAMES)
    elif d == "--export-ram":
        export_footman(out, sys.argv[3], RAM_NAMES, 320)
    elif d == "--export-rider":
        export_footman(out, sys.argv[3], RIDER_NAMES, 256, sys.argv[4] if len(sys.argv) > 4 else "rider")
    elif d == "--export":
        export(out, sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else "worker")
    elif sys.argv[3] == "--game":
        game(d, out, float(sys.argv[4]))
    else:
        sheet(d, out, sys.argv[3:])
