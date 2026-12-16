"""Team-colour key for a pack texture: recolour the pack's red cloth to the
game's keyed royal blue #3070D8 (the client then recolours it per player).

    python -I tools/blender/keytex.py IN.png OUT.png
"""

import sys

import numpy as np
from PIL import Image

BASE = np.array([0x30, 0x70, 0xD8]) / 255.0


def key(a):
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    mx, mn = a[..., :3].max(-1), a[..., :3].min(-1)
    sat = (mx - mn) / np.maximum(mx, 1e-4)
    # red hue (within about +-25 degrees) with real saturation: skin and
    # leather are orange/low-saturation, so they stay untouched
    hue = np.zeros_like(mx)
    d = np.maximum(mx - mn, 1e-4)
    hue = np.where(mx == r, ((g - b) / d) % 6, hue)
    hue = hue / 6.0
    red = ((hue < 0.045) | (hue > 0.94)) & (sat > 0.5) & (mx > 0.2) & (mx == r)
    out = a.copy()
    if red.any():
        # keep the cloth's own shading: scale the blue by relative brightness
        f = np.clip(mx[red] / mx[red].mean(), 0.35, 1.5)
        out[red, :3] = np.clip(BASE[None, :] * (0.55 + 0.45 * f)[:, None], 0, 1)
    return out, red


if __name__ == "__main__":
    im = Image.open(sys.argv[1]).convert("RGBA")
    a = np.asarray(im).astype(float) / 255
    out, red = key(a)
    print("keyed %.2f%% of the texture" % (red.mean() * 100))
    Image.fromarray((out * 255).astype("uint8")).save(sys.argv[2])
