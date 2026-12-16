"""Team-colour key for a pack texture: recolour one cloth colour of the pack to
the game's keyed royal blue #3070D8 (the client then recolours it per player).

    python -I tools/blender/keytex.py IN.png OUT.png [HUE_LO HUE_HI SAT_MIN]

The cloth is picked by hue (0..1, wrapping through red) and a minimum
saturation, so skin and leather (orange, low saturation) are left alone.
The default is the red tabard of the Quaternius RPG warrior.
"""

import sys

import numpy as np
from PIL import Image

BASE = np.array([0x30, 0x70, 0xD8]) / 255.0


def hue_of(a):
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    mx, mn = a[..., :3].max(-1), a[..., :3].min(-1)
    d = np.maximum(mx - mn, 1e-4)
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4))
    return h / 6.0, (mx - mn) / np.maximum(mx, 1e-4), mx


def key(a, hue=(0.94, 0.045), sat_min=0.5, val_min=0.2):
    h, sat, mx = hue_of(a)
    lo, hi = hue
    inside = ((h >= lo) | (h <= hi)) if lo > hi else ((h >= lo) & (h <= hi))
    mask = inside & (sat > sat_min) & (mx > val_min)
    out = a.copy()
    if mask.any():
        # keep the cloth's own shading: scale the blue by relative brightness
        f = np.clip(mx[mask] / mx[mask].mean(), 0.35, 1.5)
        out[mask, :3] = np.clip(BASE[None, :] * (0.55 + 0.45 * f)[:, None], 0, 1)
    return out, mask


def key_file(src, dst, hue=(0.94, 0.045), sat_min=0.5, val_min=0.2):
    im = Image.open(src).convert("RGBA")
    a = np.asarray(im).astype(float) / 255
    out, mask = key(a, hue, sat_min, val_min)
    Image.fromarray((out * 255).astype("uint8")).save(dst)
    return float(mask.mean())


if __name__ == "__main__":
    args = [float(x) for x in sys.argv[3:]]
    kw = {}
    if len(args) >= 2:
        kw["hue"] = (args[0], args[1])
    if len(args) >= 3:
        kw["sat_min"] = args[2]
    print("keyed %.2f%% of the texture" % (key_file(sys.argv[1], sys.argv[2], **kw) * 100))
