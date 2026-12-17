"""Villager prototype: realistic CC0 body + our own clothes and tools + free mocap.

Run with the bpy venv (see docs/sprite-villager.md):

    python tools/blender/villager.py fetch                # Quaternius UAL1/UAL2 (CC0) -> cache
    python tools/blender/villager.py render [--out DIR] [--dirs s,se,...] [--anims idle,walk,...]
                                            [--samples N] [--frames-scale]

What is made here and what is borrowed:

- body + skeleton: the Quaternius "Universal Animation Library 2" mannequin (CC0);
- clothes: NOT separate meshes. The body's own faces are coloured by region
  (tunic, trousers, boots, skin, hair) with vertex colours, so the clothes
  deform exactly like the body. Hat, belt, axe and log bundle are built here
  from primitives (this file) and follow a bone each frame;
- motion: free CC0 clips from the same two Quaternius libraries (same skeleton,
  so no retargeting): Idle_Loop, Walk_Loop (UAL1), Walk_Carry_Loop and
  TreeChopping_Loop (UAL2);
- look: the common style layer of docs/sprite-style.md (cel bands, outline).
"""

import glob
import math
import os
import sys
import urllib.request
import zipfile

CACHE = os.environ.get("FERRUM_SPRITE_CACHE", os.path.expanduser("~/.cache/ferrum-sprites"))
SOURCES = {
    "ual1": "https://opengameart.org/sites/default/files/universal_animation_librarystandard.zip",
    "ual2": "https://opengameart.org/sites/default/files/universal_animation_library_2standard.zip",
}

CELL, SS, ELEV, FOOT_ROW = 160, 2, 25, 148
FIG_PX, FIG_M = 104, 1.8  # a standing villager is 104 px tall in a 160 px cell
DIRS = {"s": 0, "se": 45, "e": 90, "ne": 135, "n": 180, "nw": 225, "w": 270, "sw": 315}
# animation -> (source action, frames to sample)
# The game's walk sheets hold 4 poses: 0 and 2 are the passing poses (feet together),
# 1 and 3 the contact poses (`anim.rs`), so walking clips start at the passing pose.
ANIMS = {
    "idle": ("Rig|Rig|Idle_Loop", 4, False, {}),
    "walk": ("Rig|Rig|Walk_Formal_Loop", 4, True, {}),
    "carry": ("Walk_Carry_Loop", 4, True, {}),
    "carry_food": ("Walk_Carry_Loop", 4, True, {}),
    "carry_gold": ("Walk_Carry_Loop", 4, True, {}),
    "carry_stone": ("Walk_Carry_Loop", 4, True, {}),
    "chop": ("TreeChopping_Loop", 8, False, {}),
    "mine": ("TreeChopping_Loop", 8, False, {}),  # same overhead swing, pickaxe in hand
    # Work loops from the free clips (no prop except the hammer). `opts`: range = part of the clip
    # to use, pingpong = go there and back so the loop has no seam.
    # build: the kneeling pose is frozen on one frame; the mallet swing is authored (HAMMER_SWING)
    "build": ("Rig|Rig|Fixing_Kneeling", 8, False, {"range": (0.45, 0.45)}),
    "forage": ("Farm_Harvest", 8, False, {}),
    "farm": ("Farm_PlantSeed", 8, False, {}),
}

# Palette (sRGB). Tunic is the team part (the game recolours the blue band).
SKIN = (0.87, 0.64, 0.48)
HAIR = (0.28, 0.18, 0.11)
TEAM = (0.188, 0.439, 0.847)
TROUSER = (0.52, 0.42, 0.30)
BOOT = (0.22, 0.15, 0.10)
BELT = (0.30, 0.19, 0.10)
STRAW = (0.86, 0.72, 0.38)
WOOD = (0.58, 0.38, 0.19)
STEEL = (0.74, 0.77, 0.82)
EDGE = (0.88, 0.90, 0.94)
BARK = (0.42, 0.28, 0.15)
CUT = (0.82, 0.64, 0.40)

# Axe grip, tuned by eye on the chop clip (sign flips head side, roll turns the blade).
POSTURE = {"deg": -12.0}  # extra backward bend of the spine for idle/walk (the clips are hunched)
# Two-handed grip. Handle runs from z=-0.10 (butt) to 0.64 (head at 0.58) in tool units; the right
# hand (the clip's own) holds high under the head, the left hand is brought to the butt end by IK.
AXE = {"sign": 1.0, "roll": 0.0, "grip_along": 0.40, "scale": 1.2, "left_z": 0.08, "pole_r": -105.0, "pole_l": -105.0}
HAMMER = {"scale": 1.5, "pole": -45.0}
HAT_FOLLOW = 0.3  # how much of the head tilt the hat follows (1 = glued to the skull)


def fetch():
    os.makedirs(CACHE, exist_ok=True)
    for name, url in SOURCES.items():
        d = os.path.join(CACHE, name)
        if os.path.isdir(d):
            continue
        z = os.path.join(CACHE, name + ".zip")
        print("download", url)
        urllib.request.urlretrieve(url, z)
        zipfile.ZipFile(z).extractall(d)
        lic = glob.glob(os.path.join(d, "*", "License.txt"))
        assert lic and "CC0" in open(lic[0]).read(), f"{name}: licence is not CC0"
    print("ok:", CACHE)


# ---------------------------------------------------------------- scene (bpy)


def _bpy():
    import bpy

    return bpy


def load_rig(female=False, extra=()):
    """UAL2 mannequin + skeleton, plus the UAL1 clips copied over (same bones).
    `extra`: more UAL1 clip names to keep (the footman uses Sword_Attack, Death01...)."""
    bpy = _bpy()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=glob.glob(os.path.join(CACHE, "ual1", "*", "Unreal Engine", "AL_Standard.fbx"))[0])
    for n in ("Rig|Rig|Idle_Loop", "Rig|Rig|Walk_Formal_Loop", "Rig|Rig|Fixing_Kneeling", "Rig|Rig|PickUp_Table", "Rig|Rig|Interact", *extra):
        act = bpy.data.actions[n]
        act.use_fake_user = True
        # the FBX clips also animate the armature *object* (yaw, scale): keep bone channels only
        for cb in act.layers[0].strips[0].channelbags:
            for fc in [f for f in cb.fcurves if not f.data_path.startswith("pose.bones")]:
                cb.fcurves.remove(fc)
    for o in list(bpy.data.objects):
        bpy.data.objects.remove(o)
    bpy.ops.import_scene.gltf(filepath=glob.glob(os.path.join(CACHE, "ual2", "*", "Unreal-Godot", "UAL2_Standard.glb"))[0])
    for o in list(bpy.data.objects):
        if o.name.startswith("Icosphere"):
            bpy.data.objects.remove(o)
    if female:
        # same skeleton, so the male clips drive the female body unchanged
        for a in bpy.data.actions:
            a.use_fake_user = True
        for o in list(bpy.data.objects):
            bpy.data.objects.remove(o)
        bpy.ops.import_scene.gltf(filepath=glob.glob(os.path.join(CACHE, "ual2", "*", "Female Mannequin", "Unreal-Godot", "Mannequin_F.glb"))[0])
        for o in list(bpy.data.objects):
            if o.name.startswith("Icosphere"):
                bpy.data.objects.remove(o)
    arm = next(o for o in bpy.data.objects if o.type == "ARMATURE")
    body = bpy.data.objects["Mannequin_F" if female else "Mannequin"]
    arm.animation_data_create()
    return arm, body


def srgb(c):
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c)


def colour_body(body, arm, female=False):
    """Clothes = vertex colours by region. Sharp edges: one colour per face."""
    from mathutils import Vector

    bpy = _bpy()
    me = body.data
    names = [g.name for g in body.vertex_groups]
    dom = []
    for v in me.vertices:
        best = max(v.groups, key=lambda g: g.weight)
        dom.append(names[best.group])
    z = [v.co.z for v in me.vertices]
    head_ids = [i for i, d in enumerate(dom) if d == "Head"]
    htop = max(z[i] for i in head_ids)
    hy = sum(me.vertices[i].co.y for i in head_ids) / len(head_ids)

    def region(i):
        d, co = dom[i], me.vertices[i].co
        if female and d.startswith(("thigh", "calf", "pelvis", "spine", "clavicle", "upperarm", "root")):
            # dress: team colour down to mid-calf; bare shins, boots below
            if co.z > 0.50:
                return "tunic"
            return "boot" if co.z < 0.28 else "skin"
        if d == "Head":
            return "hair" if (co.z > htop - 0.07 or (co.y > hy + 0.03 and co.z > htop - 0.14)) else "skin"
        if d == "neck_01":
            return "skin"
        if d.startswith(("hand", "index", "middle", "ring", "pinky", "thumb", "lowerarm")):
            return "skin"
        if d.startswith(("foot", "ball")):
            return "boot"
        if d.startswith("calf"):
            return "boot" if co.z < 0.32 else "trouser"
        if d.startswith("thigh"):
            return "tunic" if co.z > 0.74 else "trouser"
        if d.startswith(("pelvis", "spine", "clavicle", "upperarm", "root")):
            return "tunic" if co.z > 0.70 else "trouser"
        return "trouser"

    reg = [region(i) for i in range(len(dom))]
    if female:
        # flare the skirt: push dress vertices outwards, more towards the hem
        cy = arm.data.bones["pelvis"].head_local.y
        for i, v in enumerate(me.vertices):
            if reg[i] == "tunic" and dom[i].startswith(("thigh", "calf", "pelvis")) and v.co.z < 0.95:
                k = min(1.0, (0.95 - v.co.z) / 0.45)
                k = k * k * (3 - 2 * k)
                d = Vector((v.co.x, v.co.y - cy, 0))
                if d.length > 1e-4:
                    v.co += d.normalized() * 0.07 * k
    pal = {"skin": SKIN, "hair": HAIR, "tunic": TEAM, "trouser": TROUSER, "boot": BOOT}
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    data = []
    for p in me.polygons:
        rs = [reg[v] for v in p.vertices]
        r = max(set(rs), key=rs.count)
        c = (*srgb(pal[r]), 1.0 if r == "tunic" else 0.0)
        data += list(c) * p.loop_total
    col.data.foreach_set("color", data)
    return htop, hy


def mesh_from(name, parts):
    """parts: list of (verts, faces, colour, team). Returns an object with a
    face-corner colour attribute 'Col' (alpha = team mask)."""
    bpy = _bpy()
    verts, faces, cols = [], [], []
    for pv, pf, c, team in parts:
        base = len(verts)
        verts += pv
        for f in pf:
            faces.append([base + i for i in f])
            cols.append((*srgb(c), 1.0 if team else 0.0))
    me = bpy.data.meshes.new(name)
    me.from_pydata(verts, [], faces)
    me.update()
    att = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    flat = []
    for p, c in zip(me.polygons, cols):
        flat += list(c) * p.loop_total
    att.data.foreach_set("color", flat)
    for p in me.polygons:
        p.use_smooth = False
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    return o


def cyl(c, axis, r, length, segs=10, side=BARK, cap=CUT, r2=None):
    """Cylinder as a part. `axis` is a unit vector; returns [(verts, faces, colour, team)]."""
    from mathutils import Vector

    a = Vector(axis).normalized()
    t = Vector((0, 0, 1)) if abs(a.z) < 0.9 else Vector((1, 0, 0))
    u = a.cross(t).normalized()
    w = a.cross(u)
    c = Vector(c)
    r2 = r if r2 is None else r2
    v = []
    for k, rr in ((-0.5, r), (0.5, r2)):
        for i in range(segs):
            ang = 2 * math.pi * i / segs
            v.append(tuple(c + a * (k * length) + (u * math.cos(ang) + w * math.sin(ang)) * rr))
    f_side = [[i, (i + 1) % segs, segs + (i + 1) % segs, segs + i] for i in range(segs)]
    bot = list(reversed(range(segs)))
    top = [segs + i for i in range(segs)]
    return [(v, f_side, side, False), (v, [bot, top], cap, False)]


def ellipsoid(c, rad, segs=12, rings=6, col=STRAW, top_only=False):
    v, f = [], []
    r0 = rings // 2 if top_only else 0
    for j in range(r0, rings + 1):
        phi = math.pi * j / rings  # 0 at the pole
        phi = phi / 1 if not top_only else (math.pi / 2) * (rings - j) / (rings - r0) if False else phi
    # simple UV sphere (full), optionally clipped to the upper half
    rows = []
    for j in range(rings + 1):
        phi = math.pi * j / rings
        if top_only and phi > math.pi / 2:
            break
        rows.append(phi)
    for phi in rows:
        for i in range(segs):
            th = 2 * math.pi * i / segs
            v.append((c[0] + rad[0] * math.sin(phi) * math.cos(th), c[1] + rad[1] * math.sin(phi) * math.sin(th), c[2] + rad[2] * math.cos(phi)))
    for j in range(len(rows) - 1):
        for i in range(segs):
            a, b = j * segs + i, j * segs + (i + 1) % segs
            f.append([a, (j + 1) * segs + i, (j + 1) * segs + (i + 1) % segs, b][::-1])
    return [(v, f, col, False)]


def make_kerchief(htop, hy, hx):
    """Women's headwear: cream kerchief with a knot, and a ponytail down the back."""
    CREAM = (0.93, 0.88, 0.74)
    p = ellipsoid((hx, hy, htop - 0.05), (0.104, 0.116, 0.090), col=CREAM, top_only=True)
    p += ellipsoid((hx, hy + 0.115, htop - 0.07), (0.04, 0.035, 0.035), col=CREAM)
    p += ellipsoid((hx, hy + 0.10, htop - 0.19), (0.05, 0.055, 0.15), col=HAIR)
    return mesh_from("hat", p)


def make_hat(htop, hy, hx):
    dome = ellipsoid((hx, hy, htop - 0.045), (0.100, 0.112, 0.085), col=STRAW, top_only=True)
    brim = cyl((hx, hy, htop - 0.046), (0, 0, 1), 0.20, 0.012, segs=16, side=STRAW, cap=STRAW)
    band = cyl((hx, hy, htop - 0.052), (0, 0, 1), 0.106, 0.026, segs=16, side=BELT, cap=BELT)
    return mesh_from("hat", dome + brim + band)


def make_belt(arm, body):
    # belt ring at the waist, sized from the body's own cross-section
    zs = 0.95
    pts = [v.co for v in body.data.vertices if abs(v.co.z - zs) < 0.02]
    xs, ys = [p.x for p in pts], [p.y for p in pts]
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    rx, ry = (max(xs) - min(xs)) / 2, (max(ys) - min(ys)) / 2
    # an elliptical tube made of short boxes
    parts = []
    n = 20
    for i in range(n):
        a0, a1 = 2 * math.pi * i / n, 2 * math.pi * (i + 1) / n
        pA = (cx + (rx + 0.012) * math.cos(a0), cy + (ry + 0.012) * math.sin(a0))
        pB = (cx + (rx + 0.012) * math.cos(a1), cy + (ry + 0.012) * math.sin(a1))
        v = []
        for (x, y) in (pA, pB):
            v += [(x, y, zs - 0.03), (x, y, zs + 0.03)]
        parts.append((v, [[0, 2, 3, 1]], BELT, False))
    # outer wall only is visible; add inner wall + caps so it is a closed band
    return mesh_from("belt", parts)


def make_axe():
    """Hatchet in local coords: handle along +Z from -0.10 to 0.62, blade toward +X."""
    handle = cyl((0, 0, 0.27), (0, 0, 1), 0.024, 0.74, segs=8, side=WOOD, cap=WOOD)
    zc = 0.58
    prof = [(-0.050, zc - 0.090), (-0.050, zc + 0.090), (0.035, zc + 0.085), (0.150, zc + 0.140), (0.158, zc - 0.140), (0.035, zc - 0.085)]
    ty = [0.024, 0.024, 0.021, 0.005, 0.005, 0.021]
    v = [(x, ty[i], z) for i, (x, z) in enumerate(prof)] + [(x, -ty[i], z) for i, (x, z) in enumerate(prof)]
    n = len(prof)
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))]
    for i in range(n):
        j = (i + 1) % n
        faces.append([i, n + i, n + j, j])
    head = [(v, faces, STEEL, False)]
    # bright cutting edge: the thin quad between points 3 and 4
    edge = [([v[3], v[4], v[n + 4], v[n + 3]], [[0, 1, 2, 3], [3, 2, 1, 0]], EDGE, False)]
    return mesh_from("axe", handle + head + edge)


def make_bundle():
    """Five logs (3 + 2) lying front-to-back, so the round cut ends show from the
    front. Local frame: X = from the right hand to the left hand, Y = back."""
    parts = []
    r, L, cy = 0.075, 0.50, -0.07
    tones = [BARK, (0.55, 0.37, 0.20), (0.34, 0.22, 0.12), (0.50, 0.33, 0.18), (0.40, 0.27, 0.15)]
    for k in range(3):
        parts += cyl(((k - 1) * 2 * r * 0.98, cy, -r * 0.8), (0, 1, 0), r, L, segs=8, side=tones[k])
    for k in range(2):
        parts += cyl(((k - 0.5) * 2 * r * 0.98, cy, r * 1.05), (0, 1, 0), r, L, segs=8, side=tones[3 + k])
    return mesh_from("bundle", parts)


def box(c, size, col):
    x, y, z = (size[0] / 2, size[1] / 2, size[2] / 2)
    v = [(c[0] + sx * x, c[1] + sy * y, c[2] + sz * z) for sz in (-1, 1) for sy in (-1, 1) for sx in (-1, 1)]
    f = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]]
    return [(v, f, col, False)]


def make_loads():
    """Other things a villager carries in front of the chest (same frame as the log bundle)."""
    GOLD, GOLD2 = (0.96, 0.78, 0.22), (0.80, 0.62, 0.14)
    ROCK, ROCK2 = (0.58, 0.60, 0.64), (0.44, 0.46, 0.50)
    WICKER, WICKER2 = (0.80, 0.60, 0.32), (0.62, 0.45, 0.22)
    # food: wicker basket full of red berries
    basket = cyl((0, -0.07, -0.02), (0, 0, 1), 0.17, 0.18, segs=12, side=WICKER, cap=WICKER2, r2=0.21)
    basket += cyl((0, -0.07, 0.10), (0, 0, 1), 0.20, 0.07, segs=12, side=(0.78, 0.14, 0.20), cap=(0.86, 0.22, 0.28))
    basket += ellipsoid((0, -0.07, 0.11), (0.18, 0.18, 0.10), col=(0.84, 0.18, 0.24), top_only=True)
    # gold: three stacked ingots on a tray
    gold = box((0, -0.07, -0.05), (0.34, 0.24, 0.06), WICKER2)
    gold += box((-0.07, -0.07, 0.01), (0.22, 0.12, 0.07), GOLD)
    gold += box((0.07, -0.07, 0.01), (0.22, 0.12, 0.07), GOLD2)
    gold += box((0.0, -0.07, 0.08), (0.22, 0.12, 0.07), GOLD)
    # stone: two rough grey blocks
    stone = box((-0.07, -0.07, -0.04), (0.24, 0.26, 0.20), ROCK)
    stone += box((0.09, -0.06, 0.02), (0.20, 0.22, 0.18), ROCK2)
    stone += box((0.0, -0.08, 0.14), (0.16, 0.16, 0.10), ROCK)
    return {
        "carry_food": mesh_from("load_food", basket),
        "carry_gold": mesh_from("load_gold", gold),
        "carry_stone": mesh_from("load_stone", stone),
    }


def make_hammer():
    """Builder's mallet in tool-local coords: handle along +Z (grip near z=0.10), striking faces along X."""
    handle = cyl((0, 0, 0.14), (0, 0, 1), 0.026, 0.44, segs=8, side=WOOD, cap=WOOD)
    head = box((0, 0, 0.38), (0.26, 0.12, 0.12), (0.52, 0.54, 0.60))
    head += box((0.125, 0, 0.38), (0.04, 0.13, 0.13), STEEL)   # lighter striking faces
    head += box((-0.125, 0, 0.38), (0.04, 0.13, 0.13), STEEL)
    return mesh_from("hammer", handle + head)


def make_pick():
    """Pickaxe in the same local frame as the hatchet: a pointed double bar."""
    handle = cyl((0, 0, 0.27), (0, 0, 1), 0.024, 0.74, segs=8, side=WOOD, cap=WOOD)
    zc = 0.60
    prof = [(-0.30, zc), (-0.10, zc + 0.045), (0.10, zc + 0.045), (0.30, zc), (0.10, zc - 0.040), (-0.10, zc - 0.040)]
    ty = [0.004, 0.022, 0.022, 0.004, 0.022, 0.022]
    v = [(z, ty[i], x) for i, (z, x) in enumerate(prof)] + [(z, -ty[i], x) for i, (z, x) in enumerate(prof)]
    n = len(prof)
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))]
    for i in range(n):
        j = (i + 1) % n
        faces.append([i, n + i, n + j, j])
    return mesh_from("pick", handle + [(v, faces, STEEL, False)])


# ------------------------------------------------------------ style + render


def make_materials(objs):
    bpy = _bpy()
    from mathutils import Vector

    light = Vector((-0.45, -0.55, 0.70)).normalized()
    bands = [(0.0, (0.58, 0.62, 0.86)), (0.40, (0.82, 0.84, 0.95)), (0.62, (1.05, 1.0, 0.92))]

    def build(name, mask):
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        nt = m.node_tree
        nt.nodes.clear()
        n = nt.nodes
        at = n.new("ShaderNodeAttribute")
        at.attribute_name = "Col"
        out = n.new("ShaderNodeOutputMaterial")
        em = n.new("ShaderNodeEmission")
        nt.links.new(em.outputs["Emission"], out.inputs["Surface"])
        if mask:
            nt.links.new(at.outputs["Alpha"], em.inputs["Color"])
            return m
        hs = n.new("ShaderNodeHueSaturation")
        hs.inputs["Saturation"].default_value = 1.15
        nt.links.new(at.outputs["Color"], hs.inputs["Color"])
        geo = n.new("ShaderNodeNewGeometry")
        dot = n.new("ShaderNodeVectorMath")
        dot.operation = "DOT_PRODUCT"
        dot.inputs[1].default_value = light
        nt.links.new(geo.outputs["Normal"], dot.inputs[0])
        half = n.new("ShaderNodeMath")
        half.operation = "MULTIPLY_ADD"
        half.inputs[1].default_value = 0.5
        half.inputs[2].default_value = 0.5
        nt.links.new(dot.outputs["Value"], half.inputs[0])
        ramp = n.new("ShaderNodeValToRGB")
        ramp.color_ramp.interpolation = "CONSTANT"
        e = ramp.color_ramp.elements
        e[0].position, e[0].color = bands[0][0], (*bands[0][1], 1)
        e[1].position, e[1].color = bands[1][0], (*bands[1][1], 1)
        e2 = e.new(bands[2][0])
        e2.color = (*bands[2][1], 1)
        nt.links.new(half.outputs["Value"], ramp.inputs["Fac"])
        mix = n.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        nt.links.new(hs.outputs["Color"], mix.inputs["A"])
        nt.links.new(ramp.outputs["Color"], mix.inputs["B"])
        nt.links.new(mix.outputs["Result"], em.inputs["Color"])
        return m

    toon, mask = build("toon", False), build("mask", True)
    for o in objs:
        o.data.materials.clear()
        o.data.materials.append(toon)
    return toon, mask


def set_mask(objs, which, toon, mask):
    for o in objs:
        o.data.materials[0] = mask if which else toon


def setup_scene(samples):
    bpy = _bpy()
    from mathutils import Euler, Vector

    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = samples
    sc.cycles.use_denoising = False
    sc.render.film_transparent = True
    sc.render.resolution_x = sc.render.resolution_y = CELL * SS
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA"
    ortho = CELL / (FIG_PX / FIG_M)
    cam = bpy.data.cameras.new("cam")
    cam.type, cam.ortho_scale = "ORTHO", ortho
    co = bpy.data.objects.new("cam", cam)
    bpy.context.collection.objects.link(co)
    el = math.radians(ELEV)
    target_z = (FOOT_ROW - CELL / 2) / CELL * ortho / math.cos(el)
    co.location = Vector((0, -10 * math.cos(el), 10 * math.sin(el) + target_z - 0.0))
    co.rotation_euler = Euler((math.radians(90) - el, 0, 0))
    sc.camera = co
    return sc


def main(argv):
    out = "/tmp/villager"
    dirs = list(DIRS)
    anims = list(ANIMS)
    samples = 12
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    if "--dirs" in argv:
        dirs = argv[argv.index("--dirs") + 1].split(",")
    if "--anims" in argv:
        anims = argv[argv.index("--anims") + 1].split(",")
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])
    if "--posture" in argv:
        POSTURE["deg"] = float(argv[argv.index("--posture") + 1])
    if "--hammer-pole" in argv:
        HAMMER["pole"] = float(argv[argv.index("--hammer-pole") + 1])
    for sd in ("r", "l"):
        if f"--pole-{sd}" in argv:
            AXE["pole_" + sd] = float(argv[argv.index(f"--pole-{sd}") + 1])
    for k in ("sign", "roll"):
        if f"--axe-{k}" in argv:
            AXE[k] = float(argv[argv.index(f"--axe-{k}") + 1])

    bpy = _bpy()
    from mathutils import Euler, Matrix, Quaternion, Vector
    from PIL import Image

    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    import style

    female = "--female" in argv
    arm, body = load_rig(female)
    htop, hy = colour_body(body, arm, female)
    hx = sum(v.co.x for v in body.data.vertices if v.co.z > htop - 0.1) / max(1, sum(1 for v in body.data.vertices if v.co.z > htop - 0.1))
    arm.rotation_mode = "XYZ"
    hat, belt, axe, bundle = (make_kerchief if female else make_hat)(htop, hy, hx), make_belt(arm, body), make_axe(), make_bundle()
    hat_pivot = Vector((hx, hy, htop - 0.05))
    pick = make_pick()
    loads = make_loads()
    hammer = make_hammer()
    objs = [body, hat, belt, axe, bundle, pick, hammer, *loads.values()]
    toon, mask = make_materials(objs)
    sc = setup_scene(samples)
    bones = arm.data.bones

    # Rest-pose attachments: world matrix at rest -> offset in the bone's frame.
    def rest_offset(bone, world):
        return bones[bone].matrix_local.inverted() @ world

    head_off = rest_offset("Head", Matrix.Identity(4))
    belt_off = rest_offset("pelvis", Matrix.Identity(4))
    # Two-handed tool. The mocap clip is one-handed (the left arm swings free), so the
    # swing is authored here: the tool follows key poses (hands position `g`, handle direction `d`)
    # in the chest's frame, and both arms are solved by IK onto the handle.
    # Key poses are in rest-pose world coordinates (x right of the body = -x, front = -y), u = clip phase.
    SWING = [
        (0.00, (-0.10, 0.05, 1.72), (0.0, 0.50, 0.87)),   # raised behind the head
        (0.27, (-0.05, -0.40, 1.22), (0.0, -0.78, -0.62)),  # impact, head forward and low
        (0.40, (-0.05, -0.38, 1.16), (0.0, -0.80, -0.60)),  # held in the cut
        (0.68, (-0.08, -0.28, 1.45), (0.0, -0.55, 0.83)),   # lifted back up
        (1.00, (-0.10, 0.05, 1.72), (0.0, 0.50, 0.87)),
    ]

    def swing_pose(u):
        for (u0, g0, d0), (u1, g1, d1) in zip(SWING, SWING[1:]):
            if u0 <= u <= u1:
                t = (u - u0) / (u1 - u0)
                t = t * t if u0 == 0.0 else t * t * (3 - 2 * t)  # fast fall, eased rest
                g = Vector(g0).lerp(Vector(g1), t)
                d = Vector(d0).normalized().slerp(Vector(d1).normalized(), t)
                return g, d
        return Vector(SWING[0][1]), Vector(SWING[0][2]).normalized()

    def tool_rest(g, d):
        """Tool matrix in rest-world coordinates: z = handle, x = direction the edge travels."""
        z = d.normalized()
        x = Vector((0, -z.z, z.y)).normalized()  # swing plane is YZ: tangent of the forward-over arc
        y = z.cross(x)
        basis = Matrix((x, y, z)).transposed().to_4x4()
        return Matrix.Translation(g) @ basis @ Matrix.Scale(AXE["scale"], 4) @ Matrix.Translation((0, 0, -AXE["grip_along"]))

    # Mallet swing (armature space, kneeling pose frozen): u -> (hand position, handle direction).
    HAMMER_SWING = [
        (0.00, (-0.28, -0.50, 1.05), (0.0, 0.10, 1.00)),    # raised above the head
        (0.25, (-0.18, -0.58, 0.50), (0.0, -0.50, -0.87)),  # strike, head low in front
        (0.35, (-0.20, -0.55, 0.58), (0.0, -0.42, -0.91)),  # rebound
        (0.65, (-0.26, -0.52, 0.80), (0.0, -0.30, 0.95)),   # lifted again
        (1.00, (-0.28, -0.50, 1.05), (0.0, 0.10, 1.00)),
    ]

    def hammer_pose(u):
        for (u0, g0, d0), (u1, g1, d1) in zip(HAMMER_SWING, HAMMER_SWING[1:]):
            if u0 <= u <= u1:
                t = (u - u0) / (u1 - u0)
                t = t * t if u0 == 0.0 else t * t * (3 - 2 * t)
                return Vector(g0).lerp(Vector(g1), t), Vector(d0).normalized().slerp(Vector(d1).normalized(), t)
        return Vector(HAMMER_SWING[0][1]), Vector(HAMMER_SWING[0][2]).normalized()

    def hammer_matrix(g, d):
        z = d.normalized()
        x = Vector((0, -z.z, z.y)).normalized()
        basis = Matrix((x, z.cross(x), z)).transposed().to_4x4()
        return Matrix.Translation(g) @ basis @ Matrix.Scale(HAMMER["scale"], 4) @ Matrix.Translation((0, 0, -0.10))

    # Both hands by IK; targets and elbow poles are empties.
    mk = lambda n, par=None: (lambda o: (bpy.context.collection.objects.link(o), setattr(o, "parent", par), o)[2])(bpy.data.objects.new(n, None))
    iks = {}
    for side, hand, up, sx in (("r", "hand_r", "upperarm_r", -1.0), ("l", "hand_l", "upperarm_l", 1.0)):
        tgt, pole = mk(f"ik_t_{side}"), mk(f"ik_p_{side}", arm)
        pole.location = bones[up].head_local + Vector((0.25 * sx, 0.10, -0.60))
        c = arm.pose.bones[hand].constraints.new("IK")
        c.target, c.pole_target = tgt, pole
        c.pole_angle = math.radians(AXE["pole_" + side])
        c.chain_count = 3
        c.use_tail = True
        c.use_stretch = False
        iks[side] = (c, tgt)

    def pb_world(name):
        return arm.matrix_world @ arm.pose.bones[name].matrix

    def place(anim, u=0.0):
        for o in (hat, belt, axe, bundle, pick, hammer, *loads.values()):
            o.hide_render = True
        hat.hide_render = belt.hide_render = False
        full = pb_world("Head") @ head_off
        q = arm.matrix_world.to_quaternion().slerp(full.to_quaternion(), HAT_FOLLOW)
        hat.matrix_world = Matrix.Translation(full @ hat_pivot) @ q.to_matrix().to_4x4() @ Matrix.Translation(-hat_pivot)
        belt.matrix_world = pb_world("pelvis") @ belt_off
        if anim in ("chop", "mine"):
            tool = axe if anim == "chop" else pick
            tool.hide_render = False
            g, d = swing_pose(u)
            sp = pb_world("spine_03") @ rest_offset("spine_03", tool_rest(g, d))
            tool.matrix_world = sp
            iks["r"][1].matrix_world = Matrix.Translation(sp @ Vector((0, 0, AXE["grip_along"])))
            iks["l"][1].matrix_world = Matrix.Translation(sp @ Vector((0, 0, AXE["left_z"])))
            for c, _ in iks.values():
                c.influence = 1.0
            iks["r"][0].pole_angle = math.radians(AXE["pole_r"])
            bpy.context.view_layer.update()
            ev = arm.evaluated_get(bpy.context.evaluated_depsgraph_get())
            for side, hand in (("r", "hand_r"), ("l", "hand_l")):
                tip = ev.matrix_world @ ev.pose.bones[hand].tail
                ik_err.append((tip - iks[side][1].matrix_world.translation).length)
                elb = ev.matrix_world @ ev.pose.bones["lowerarm_" + side].head
                sho = ev.matrix_world @ ev.pose.bones["upperarm_" + side].head
                elbow_drop.append(((sho.z + tip.z) / 2 - elb.z))
        else:
            for c, _ in iks.values():
                c.influence = 0.0
        if anim == "build":
            hammer.hide_render = False
            g, d = hammer_pose(u)
            hm = arm.matrix_world @ hammer_matrix(g, d)
            hammer.matrix_world = hm
            iks["r"][1].matrix_world = Matrix.Translation(hm @ Vector((0, 0, 0.10)))
            iks["r"][0].influence = 1.0
            iks["l"][0].influence = 0.0
            iks["r"][0].pole_angle = math.radians(HAMMER["pole"])
            bpy.context.view_layer.update()
            ev = arm.evaluated_get(bpy.context.evaluated_depsgraph_get())
            tip = ev.matrix_world @ ev.pose.bones["hand_r"].tail
            build_err.append((tip - iks["r"][1].matrix_world.translation).length)
            build_out.append((ev.pose.bones["lowerarm_r"].head - ev.pose.bones["upperarm_r"].head).x)
        if anim.startswith("carry"):
            load = bundle if anim == "carry" else loads[anim]
            load.hide_render = False
            R, L = arm.pose.bones["hand_r"].head, arm.pose.bones["hand_l"].head
            xv = Vector((L.x - R.x, L.y - R.y, 0)).normalized()
            zv = Vector((0, 0, 1))
            yv = zv.cross(xv)
            m = Matrix((xv, yv, zv)).transposed().to_4x4()
            m.translation = (R + L) / 2 + Vector((0, 0, -0.01))
            load.matrix_world = arm.matrix_world @ m

    os.makedirs(out, exist_ok=True)
    report = []
    ik_err, elbow_drop, build_err, build_out = [], [], [], []
    for anim in anims:
        aname, nfr, aligned, opts = ANIMS[anim]
        act = bpy.data.actions[aname]
        arm.animation_data.action = act
        if act.slots:
            arm.animation_data.action_slot = act.slots[0]
        f0, f1 = act.frame_range
        if "range" in opts:
            f0, f1 = f0 + (f1 - f0) * opts["range"][0], f0 + (f1 - f0) * opts["range"][1]
        span = f1 - f0
        if aligned:
            # start on the passing pose: feet closest together along the walking axis
            def sep(f):
                sc.frame_set(int(f), subframe=f - int(f))
                bpy.context.view_layer.update()
                pbs = arm.pose.bones
                return abs(pbs["foot_l"].head.y - pbs["foot_r"].head.y)

            fs = [f0 + span * i / 48 for i in range(24)]
            f0 = min(fs, key=sep)
            ys = []
            for i in range(48):
                sc.frame_set(int(f0 + span * i / 48), subframe=(f0 + span * i / 48) % 1)
                bpy.context.view_layer.update()
                ys.append(arm.pose.bones["foot_l"].head.y)
            stride_m = max(ys) - min(ys)
            report.append(f"{anim}: starts at frame {f0:.1f}, cycle travel {2 * stride_m:.2f} m = {2 * stride_m * 0.451:.2f} tiles")
        for d in dirs:
            arm.rotation_euler = Euler((0, 0, math.radians(DIRS[d])))
            for i in range(nfr):
                tt = i / nfr
                if opts.get("pingpong"):
                    tt = 1 - abs(2 * tt - 1)
                f = f0 + span * tt
                sc.frame_set(int(f), subframe=f - int(f))
                if anim in ("idle", "walk") and POSTURE["deg"]:
                    for bn in ("spine_01", "spine_02", "spine_03"):
                        pbn = arm.pose.bones[bn]
                        pbn.rotation_mode = "QUATERNION"
                        pbn.rotation_quaternion = pbn.rotation_quaternion @ Quaternion((1, 0, 0), math.radians(POSTURE["deg"] / 3))
                    bpy.context.view_layer.update()
                place(anim, i / nfr)
                bpy.context.view_layer.update()
                set_mask(objs, 0, toon, mask)
                sc.render.filepath = f"{out}/_raw.png"
                bpy.ops.render.render(write_still=True)
                im = Image.open(f"{out}/_raw.png").convert("RGBA")
                final = style.downscale(style.outline(im, 2), SS)
                final.save(f"{out}/{anim}_{d}_{i:02d}.png")
                if i == 0 and d == "se":
                    set_mask(objs, 1, toon, mask)
                    sc.render.filepath = f"{out}/_mask.png"
                    bpy.ops.render.render(write_still=True)
                    mk = style.downscale(Image.open(f"{out}/_mask.png").convert("RGB"), SS)
                    team, band, leaked = style.team_check(final, mk)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team} band_px={band} leaked={leaked} ground_gap={gap} height_workers={style.height_in_workers(final, FIG_PX):.2f}")
                    set_mask(objs, 0, toon, mask)
    if ik_err:
        report.append(f"hands to handle: mean {sum(ik_err) / len(ik_err) * 100:.1f} cm, max {max(ik_err) * 100:.1f} cm; elbow below shoulder-hand line: mean {sum(elbow_drop) / len(elbow_drop) * 100:.1f} cm")
    if build_err:
        report.append(f"mallet hand to handle: mean {sum(build_err) / len(build_err) * 100:.1f} cm, max {max(build_err) * 100:.1f} cm; elbow x offset from shoulder {sum(build_out) / len(build_out) * 100:.1f} cm")
    for fn in ("_raw.png", "_mask.png"):
        p = f"{out}/{fn}"
        if os.path.exists(p):
            os.remove(p)
    open(f"{out}/report.txt", "w").write("\n".join(report) + "\n")
    print("\n".join(report))


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    if args and args[0] == "fetch":
        fetch()
    elif args and args[0] == "render":
        main(args[1:])
    else:
        print(__doc__)
