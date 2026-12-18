"""Buildings: manifest entry (one model or an assembly of pieces) -> one image
in the game's building format (`size * 128` px wide, overhang above the
footprint). Called by build.py inside the bpy Python.

The map is drawn top-down with square tiles, so a building image must show a
footprint that is `size` tiles deep as well as wide. The camera therefore looks
down at ELEV degrees and the render is stretched vertically by 1/sin(ELEV):
ground depth keeps its length and heights come out at height/tan(ELEV). See docs/sprite-pipeline.md.
"""

import math
import os
import sys

import bpy
from mathutils import Euler, Vector
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import pack  # noqa: E402
import scene as SC  # noqa: E402
import soldier as S  # noqa: E402

ELEV = 50.0
PPT = 128  # sprite px per tile (docs/sprites.md)
SS = 2


def place_parts(m, spec, srcdir_of):
    """Imports every piece of a building and returns (objects, meshes)."""
    objs, meshes, first = [], [], None
    if spec.get("recipe") == "scaffold":
        import recipes

        parts = recipes.build_scaffold(spec["size"], spec)
        spec["_first"] = [parts[0]]
        return parts, parts
    if spec.get("recipe") == "house":
        import recipes

        parts = recipes.build_house(spec["size"], spec)
        spec["_first"] = [parts[0]]
        return parts, parts
    if spec.get("recipe"):
        import bld_recipes

        parts = bld_recipes.RECIPES[spec["recipe"]](spec["size"], spec)
        spec["_first"] = [parts[0]]
        return parts, parts
    for p in spec.get("parts", []):
        sdir = srcdir_of(m, p["source"])
        tex = os.path.join(sdir, p["textures"]) if "textures" in p else None
        nx, ny, dx, dy = p.get("grid", (1, 1, 0, 0))
        for ix in range(nx):
            for iy in range(ny):
                rig, ms = SC.import_fbx(os.path.join(sdir, p["model"]), tex)
                top = [o for o in ms if o.parent is None]
                pivot = bpy.data.objects.new("part", None)
                bpy.context.collection.objects.link(pivot)
                for o in top:
                    o.parent = pivot
                sc = p.get("scale", 1.0)
                pivot.scale = (sc, sc, sc)
                # grids get a deterministic turn per cell so rows do not look cloned
                turn = (ix * 7 + iy * 13) % 4 * 90 if "grid" in p else 0
                rot = list(p.get("rot", (0, 0, 0)))
                rot[2] += turn
                pivot.rotation_euler = Euler([math.radians(a) for a in rot])
                loc = Vector(p.get("loc", (0, 0, 0)))
                loc += Vector(((ix - (nx - 1) / 2) * dx, (iy - (ny - 1) / 2) * dy, 0))
                pivot.location = loc
                bpy.context.view_layer.update()
                if first is None:
                    first = [o for o in ms if o.type == "MESH"]
                if p.get("hub_mesh"):
                    hubs = [o for o in ms if p["hub_mesh"] in o.name]
                    if hubs:
                        lo_h, hi_h = SC.bbox(hubs)
                        spec["_hub"] = (lo_h + hi_h) / 2
                SC.hide(ms, p.get("hide", []))
                # the pack's teal roofs and blue-grey stone sit inside the team-colour hue band
                # of the client's recolour; neutralise them (manifest [render.material_override])
                over = m["render"].get("material_override", {})
                for o in ms:
                    for slot in o.material_slots:
                        base = slot.material.name.split(".")[0]
                        if base in over:
                            SC.set_material_color(slot.material.name, over[base])
                objs.append(pivot)
                meshes += ms
    if "ground" in spec:
        g = spec["ground"]
        w, d = g["size"]
        soil = S.box("ground", (w, d, 0.06), (0, 0, 0.03), S.mat("soil", tuple(g["color"]), 0.95))
        meshes.append(soil)
        objs.append(soil)
        first = first or [soil]
    spec["_first"] = first
    return objs, meshes


def team_flag(height, at, k=1.0):
    """Pole and blue flag (the painted buildings fly one too); `k` scales them."""
    x, y = at
    pole = S.cyl("pole", 0.04 * k, height, (x, y, height / 2), S.mat("pole", (0.35, 0.25, 0.15), 0.8), verts=6)
    flag = S.box("flag", (0.6 * k, 0.03 * k, 0.38 * k), (x + 0.32 * k, y, height - 0.22 * k), S.mat("team", S.TEAM, 0.7))
    return [pole, flag]


def render_building(m, name, srcdir_of, cache, samples, out, report):
    spec = m["building"][name]
    size = spec["size"]
    SC.reset()
    objs, meshes = place_parts(m, spec, srcdir_of)
    root = bpy.data.objects.new("root", None)
    bpy.context.collection.objects.link(root)
    for o in objs:
        o.parent = root
    zs = spec.get("zscale", m["render"].get("building_zscale", 1.0))
    root.scale = (1, 1, zs)
    bpy.context.view_layer.update()
    # footprint: the pieces' x/y extent; model units per tile follows from it
    lo, hi = SC.bbox(meshes)
    flo, fhi = SC.bbox(spec["_first"])  # the main body sets the scale and centre
    if "ground" in spec:
        flo, fhi = lo, hi
    cx, cy = (flo.x + fhi.x) / 2, (flo.y + fhi.y) / 2
    tile_m = spec.get("tile_m") or max(fhi.x - flo.x, fhi.y - flo.y) / (size * spec.get("fill", 0.92))
    root.location = Vector((-cx, -cy, -lo.z))
    bpy.context.view_layer.update()
    lo, hi = SC.bbox(meshes)
    if "max_overhang" in spec:
        # squash the height so the image is at most `max_overhang` tiles taller
        # than the footprint (v' = y + z / tan(elev) is the stretched coordinate)
        hz = (hi.z - lo.z) / zs
        top_y = hi.y
        zs = ((spec["max_overhang"] + size / 2.0) * tile_m - top_y) * math.tan(math.radians(ELEV)) / hz
        zs = max(0.3, min(zs, 1.0))
        root.scale = (1, 1, zs)
        bpy.context.view_layer.update()
        lo0, _ = SC.bbox(meshes)
        root.location = Vector((-cx, -cy, root.location.z - lo0.z))
        bpy.context.view_layer.update()
        lo, hi = SC.bbox(meshes)
        print(f"  {name}: height squashed to {zs:.2f} for an overhang of {spec['max_overhang']} tiles")
    hub = spec.get("_hub")
    if hub is not None:
        hub = Vector((hub.x, hub.y, hub.z * root.scale.z)) + root.location
    flag_h = spec.get("flag", 0.0)
    if flag_h:
        # back-left corner by default, like the painted buildings' flags
        fx, fy = spec.get("flag_at", (lo.x + 0.25, hi.y - 0.25))
        flag_h = 0.3 * tile_m  # a pennant, not a mast: heights count towards the overhang
        for o in team_flag(hi.z + flag_h, (fx, fy), tile_m / 1.6):
            meshes.append(o)
        bpy.context.view_layer.update()
        lo, hi = SC.bbox(meshes)

    # camera: ortho, 45 degrees, canvas large enough for the tallest roof
    e = math.radians(ELEV)
    p = PPT * SS / tile_m  # render px per metre
    canvas = int((size + 6) * PPT * SS)
    S.CELL, S.SS = canvas, 1
    sc_ortho = canvas / p
    cam = S.setup_scene(samples, sc_ortho)
    cam.rotation_euler = Euler((math.radians(90) - e, 0, 0))
    tgt = Vector((0, 0, 0))
    cam.location = tgt + Vector((0, -20 * math.cos(e), 20 * math.sin(e)))
    sc = bpy.context.scene
    sc.view_settings.exposure = spec.get("exposure", m["render"].get("building_exposure", 0.3))
    sc.cycles.seed = 7
    path = os.path.join(cache, "work", "bld_" + name + ".png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    sc.render.filepath = path
    bpy.ops.render.render(write_still=True)

    # cabinet stretch, then crop to [footprint width] x [south edge up to the roof]
    im = Image.open(path).convert("RGBA")
    W = im.width
    sh = int(round(im.height / math.sin(e)))
    im = im.resize((W, sh), Image.LANCZOS)
    # stretched vertical coordinate v' = y + z/tan(e); image centre is v'=0
    top_v = max((hi.y), (hi.y + hi.z / math.tan(e)))  # tallest point, north side
    zs = [lo.z, hi.z]
    top_v = max(y + z / math.tan(e) for y in (lo.y, hi.y) for z in zs)
    south_v = -size * tile_m / 2
    r_top = sh / 2 - top_v * p
    r_bot = sh / 2 - south_v * p
    c0 = W / 2 - size * tile_m * p / 2
    c1 = c0 + size * tile_m * p
    w_final = size * PPT
    h_px = (r_bot - r_top) / SS
    h_final = max(w_final, int(math.ceil(h_px / 2.0)) * 2)
    img = im.crop((int(round(c0)), int(round(r_bot - h_final * SS)), int(round(c1)), int(round(r_bot))))
    img = img.resize((w_final, h_final), Image.LANCZOS)
    img = pack.outline(img.resize((w_final * 2, h_final * 2), Image.LANCZOS)).resize((w_final, h_final), Image.LANCZOS) if spec.get("outline", False) else img
    # Ground contact: the client draws the image with its bottom edge on the
    # footprint's south edge (and the contact shadow there). A model smaller than
    # its footprint leaves empty rows at the bottom, and the building then floats
    # above its shadow; cut those rows off (keeping the image at least as tall as
    # it is wide, and an even number of rows).
    alpha = img.getchannel("A").point(lambda v: 255 if v > 15 else 0)
    last = alpha.getbbox()[3]  # one past the lowest opaque row
    h_full = h_final
    trim = max(0, (h_final - last - 3) // 2 * 2)
    trim = min(trim, h_final - w_final)
    if trim:
        img = img.crop((0, 0, w_final, h_final - trim))
        print(f"  {name}: cut {trim}px of empty rows below the walls so it stands on its footprint edge")
        h_final -= trim
    os.makedirs(out, exist_ok=True)
    img.save(os.path.join(out, f"building_{name}.png"))
    if hub is not None:  # where a client-drawn part (the mill's sails) is centred
        col = (W / 2 + hub.x * p - c0) / SS
        row = (sh / 2 - (hub.y + hub.z / math.tan(e)) * p - (r_bot - h_full * SS)) / SS
        print(f"  hub of {name} in tiles from the sprite's top-left: ({col / PPT:.2f}, {row / PPT:.2f})")
    print(f"  {name}: {w_final}x{h_final}, overhang {(h_final - w_final) / PPT:.2f} tiles, {tile_m:.2f} m/tile")
    if report:
        os.makedirs(report, exist_ok=True)
        bg = Image.new("RGBA", img.size, (96, 120, 70, 255))
        bg.alpha_composite(img)
        bg.save(os.path.join(report, f"building_{name}.png"))
