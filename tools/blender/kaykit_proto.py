"""Barracks + worker prototype with checks (called by kaykit.py `proto`).

Writes to OUT: building_barracks.png, worker_<dir>.png (beauty, ready for the
game), *_mask.png (team parts, white) and report.txt with the checks:
height in workers vs the scale table, ground contact, team-colour leakage.
"""

import math
import os

TILE_PX = 128


def mark_team_faces(k, blue_meshes, other_meshes):
    """The pack colours a building by pointing its UVs at another patch of one
    shared palette texture. Face corners whose palette colour differs between the
    coloured variant and another variant (red) are the team parts (roof, banners):
    they get the corner attribute "team" = 1, which style.py paints in team blue."""
    img = k.bpy.data.images["hexagons_medieval"] if "hexagons_medieval" in k.bpy.data.images else None
    w, h = img.size
    pix = k.np.array(img.pixels[:]).reshape(h, w, 4)[..., :3]
    total = marked = 0
    for mb, mo in zip(blue_meshes, other_meshes):
        a, b = mb.data, mo.data
        assert len(a.loops) == len(b.loops), "variants must share one topology"
        ua = k.np.zeros(len(a.loops) * 2)
        ub = k.np.zeros(len(b.loops) * 2)
        a.uv_layers[0].data.foreach_get("uv", ua)
        b.uv_layers[0].data.foreach_get("uv", ub)
        def sample(uv):
            uv = uv.reshape(-1, 2)
            x = k.np.clip((uv[:, 0] * w).astype(int), 0, w - 1)
            y = k.np.clip((uv[:, 1] * h).astype(int), 0, h - 1)
            return pix[y, x]
        ca, cb = sample(ua), sample(ub)
        team = (abs(ca - cb).max(axis=1) > 0.06).astype(float)
        attr = a.attributes.new("team", "FLOAT", "CORNER")
        attr.data.foreach_set("value", team)
        total += len(team)
        marked += int(team.sum())
    print(f"  team corners: {marked} of {total} ({100 * marked / total:.1f}%)")


def mesh_points(k, meshes):
    pts = []
    dg = k.bpy.context.evaluated_depsgraph_get()
    for o in meshes:
        ev = o.evaluated_get(dg)
        me = ev.to_mesh()
        pts += [tuple(ev.matrix_world @ v.co) for v in me.vertices]
        ev.to_mesh_clear()
    return k.np.array(pts)


def barracks(k, c, spec, out, work):
    bpy, SC, S, ST = k.bpy, k.SC, k.S, k.ST
    SC.reset()
    _, other = k.gltf(k.path("hexagon", "buildings/red/building_barracks_red.gltf"))
    _, meshes = k.gltf(k.path("hexagon", f"buildings/{spec['variant']}/building_barracks_{spec['variant']}.gltf"))
    mark_team_faces(k, meshes, other)
    for o in other:
        bpy.data.objects.remove(o)
    passes = ST.toonify(meshes, team_attr="team")
    root = SC.make_root(meshes)
    bpy.context.view_layer.update()
    lo, hi = SC.bbox(meshes)
    size = spec["size"]
    tile_m = max(hi.x - lo.x, hi.y - lo.y) / (size * spec.get("fill", 0.92))
    # scale table: the real height of the building, in workers
    h_tiles = spec["height_workers"] * c["scale"]["worker_px"] / TILE_PX
    zs = h_tiles * tile_m / (hi.z - lo.z)
    root.scale = (1, 1, zs)
    root.location = ((-(lo.x + hi.x) / 2), (-(lo.y + hi.y) / 2), -lo.z * zs)
    bpy.context.view_layer.update()
    lo, hi = SC.bbox(meshes)
    pts = mesh_points(k, meshes)
    ELEV = math.radians(spec.get("elev", 50.0))
    top_v = (pts[:, 1] + pts[:, 2] / math.tan(ELEV)).max()
    SS = 2
    p = TILE_PX * SS / tile_m
    canvas = int((size + 6) * TILE_PX * SS)
    S.CELL, S.SS = canvas, 1
    cam = S.setup_scene(6, canvas / p)
    cam.rotation_euler = k.Euler((math.radians(90) - ELEV, 0, 0))
    cam.location = k.Vector((0, -20 * math.cos(ELEV), 20 * math.sin(ELEV)))
    sc = bpy.context.scene
    sc.view_settings.exposure = 0.0
    shots = []
    for which, name in ((0, "b"), (1, "m")):
        ST.set_pass(passes, which)
        sc.render.filepath = os.path.join(work, f"bld_{name}.png")
        bpy.ops.render.render(write_still=True)
        shots.append(k.Image.open(sc.render.filepath).convert("RGBA"))
    south_v = -size * tile_m / 2
    w_final = size * TILE_PX
    res = []
    for im in shots:
        W = im.width
        sh = int(round(im.height / math.sin(ELEV)))
        im = im.resize((W, sh), k.Image.LANCZOS)
        r_top = sh / 2 - top_v * p
        r_bot = sh / 2 - south_v * p
        c0 = W / 2 - size * tile_m * p / 2
        h_final = max(w_final, int(math.ceil((r_bot - r_top) / SS / 2.0)) * 2)
        img = im.crop((int(round(c0)), int(round(r_bot - h_final * SS)), int(round(c0 + size * tile_m * p)), int(round(r_bot))))
        res.append(img.resize((w_final * 2, h_final * 2), k.Image.LANCZOS))
    beauty, mask = ST.outline(res[0], 2), res[1]
    beauty = beauty.resize((w_final, beauty.height // 2), k.Image.LANCZOS)
    mask = mask.resize(beauty.size, k.Image.LANCZOS)
    # stand on the footprint edge: drop empty rows below the walls
    a = beauty.getchannel("A").point(lambda v: 255 if v > 15 else 0)
    trim = max(0, (beauty.height - a.getbbox()[3] - 3) // 2 * 2)
    trim = min(trim, beauty.height - w_final)
    if trim:
        beauty, mask = beauty.crop((0, 0, w_final, beauty.height - trim)), mask.crop((0, 0, w_final, beauty.height - trim))
    beauty.save(os.path.join(out, "building_barracks.png"))
    mask.save(os.path.join(out, "building_barracks_mask.png"))
    return beauty, mask, {"tile_m": tile_m, "height_workers": spec["height_workers"], "zscale": zs}


def run(k, out):
    c = k.cfg()
    os.makedirs(out, exist_ok=True)
    work = os.path.join(k.CACHE, "work")
    os.makedirs(work, exist_ok=True)
    lines = []
    wsp = c["worker"]
    b_img, b_mask, info = barracks(k, c, c["building"]["barracks"], out, work)
    sprites = {"building_barracks": (b_img, b_mask, c["building"]["barracks"]["height_workers"])}
    w_beauty, w_mask = k.worker_sprite(c, out, 45)
    w_beauty.save(os.path.join(out, "worker_se.png"))
    w_mask.save(os.path.join(out, "worker_se_mask.png"))
    sprites["worker_se"] = (w_beauty, w_mask, 1.0)
    for name, (img, mask, expect) in sprites.items():
        ST = k.ST
        got = ST.height_in_workers(img, c["scale"]["worker_px"])
        ok, gap = ST.ground_contact(img, name)
        team, band, leaked = ST.team_check(img, mask)
        lines.append(
            f"{name}: {img.width}x{img.height}px, "
            + (f"opaque height {got:.2f} workers (expected ~1.0); " if name.startswith("worker") else f"3D height {expect} workers (scale table); ")
            +
            f"ground gap {gap}px {'OK' if ok else 'FAIL'}; team px {team}, recolourable px {band}, "
            f"leaked {leaked} ({'OK' if leaked <= 0.02 * max(band, 1) else 'FAIL'})"
        )
    with open(os.path.join(out, "report.txt"), "w") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines))
    print(info)
