"""World objects (trees, ore, bushes): manifest `[node.*]` -> `<name>_<variant>[_<stage>].png`.

The camera and light are the units' (so a tree and a soldier standing next to
each other are lit the same). Each image is `size` tiles with the model's base
at `anchor` (tiles from the top-left), like the painted sprites it replaces.
Called by build.py inside the bpy Python. See docs/sprite-phase2.md.
"""

import os
import sys

import bpy
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import scene as SC  # noqa: E402
import soldier as S  # noqa: E402

PPT = 128  # px per tile, as everywhere in the game's sprites
SS = 2


def render_piece(spec, piece, srcdir_of, m, samples, tmp):
    """Renders one model of a node; returns the cropped, downsampled image."""
    SC.reset()
    sdir = srcdir_of(m, piece.get("source", spec["source"]))
    parts = piece.get("parts") or [piece]
    meshes = []
    for p in parts:
        _, ms = SC.import_fbx(os.path.join(sdir, p["model"]), None)
        top = [o for o in ms if o.parent is None]
        pivot = bpy.data.objects.new("part", None)
        bpy.context.collection.objects.link(pivot)
        for o in top:
            o.parent = pivot
        s = p.get("scale", 1.0)
        pivot.scale = (s, s, s)
        pivot.location = p.get("loc", (0, 0, 0))
        pivot.rotation_euler = [x * 3.14159265 / 180 for x in p.get("rot", (0, 0, 0))]
        for mat, rgb in p.get("colors", {}).items():  # recolour named materials (gold ore...)
            for o in ms:
                for slot in o.material_slots:
                    if slot.material.name.split(".")[0] == mat:
                        SC.set_material_color(slot.material.name, rgb)
        meshes += ms
        SC.hide(ms, p.get("hide", []))
    root = SC.make_root([o for o in bpy.data.objects if o.parent is None and o.type in ("MESH", "EMPTY")])
    h_tiles = piece.get("height_tiles", spec["height_tiles"])
    SC.fit(root, meshes, 1.0, [])
    cell = int(max(spec["size"]) * PPT * 2)
    SC.setup_render(cell, h_tiles * PPT, 1.0, samples, spec.get("exposure", m["render"].get("node_exposure", 0.4)))
    # the model's height above is 1 m; `figure_px` made it h_tiles tall in px
    path = os.path.join(tmp, "node.png")
    os.makedirs(tmp, exist_ok=True)
    bpy.context.scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
    im = Image.open(path).convert("RGBA")
    k = im.width / cell  # supersampling factor of the renderer
    w, h = (int(round(v * PPT / 2)) * 2 for v in spec["size"])  # even, the client halves them
    ax, ay = spec["anchor"]
    foot = S.FOOT_ROW  # the same planted row setup_render aimed the camera at
    x0 = cell / 2 - ax * PPT
    y0 = foot - ay * PPT
    im = im.crop((round(x0 * k), round(y0 * k), round((x0 + w) * k), round((y0 + h) * k)))
    return im.resize((w, h), Image.LANCZOS)


def render_node(m, name, srcdir_of, cache, samples, out, report):
    spec = m["node"][name]
    tmp = os.path.join(cache, "work", "node_" + name)
    os.makedirs(out, exist_ok=True)
    made = []
    for stage, pieces in spec["stages"].items():
        for i, piece in enumerate(pieces):
            im = render_piece(spec, piece, srcdir_of, m, samples, tmp)
            fn = f"{name}_{stage}_{i}.png"
            im.save(os.path.join(out, fn))
            made.append(im)
    print(f"  {name}: {len(made)} images, {made[0].size[0]}x{made[0].size[1]}")
    if report:
        os.makedirs(report, exist_ok=True)
        W = sum(i.width for i in made) + 8 * len(made)
        sheet = Image.new("RGBA", (W, max(i.height for i in made)), (90, 120, 70, 255))
        x = 0
        for im in made:
            sheet.alpha_composite(im, (x, 0))
            x += im.width + 8
        sheet.save(os.path.join(report, f"node_{name}.png"))
