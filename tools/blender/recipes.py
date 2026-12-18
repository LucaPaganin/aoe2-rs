"""Assembled assets: things no pack provides ready-made (rider on a horse, the
ram). A recipe builds the Blender scene and returns what `units.render_unit`
needs. See docs/sprite-pipeline.md.
"""

import math
import os

import bpy
from mathutils import Euler, Matrix, Vector

import scene as SC
import soldier as S


def parent_to_bone(obj, rig, bone):
    """Parents `obj` to a bone keeping its current world placement."""
    bpy.context.view_layer.update()
    basis = obj.matrix_world.copy()
    obj.parent = rig
    obj.parent_type = "BONE"
    obj.parent_bone = bone
    obj.matrix_parent_inverse = Matrix.Identity(4)
    obj.matrix_basis = basis
    bpy.context.view_layer.update()
    parentmat = obj.matrix_world @ obj.matrix_basis.inverted()
    obj.matrix_parent_inverse = parentmat.inverted()


def freeze_pose(rig, action_name, frame=1):
    """Evaluates an action at `frame`, copies the pose and drops the action,
    so bones can then be posed by hand and stay put."""
    rig.animation_data_create()
    rig.animation_data.action = SC.action(action_name)
    SC.set_frame(frame)
    snap = {b.name: (b.rotation_quaternion.copy(), b.location.copy()) for b in rig.pose.bones}
    rig.animation_data.action = None
    for b in rig.pose.bones:
        b.rotation_mode = "QUATERNION"
        b.rotation_quaternion, b.location = snap[b.name]
    bpy.context.view_layer.update()


def rotate_bone(rig, name, euler_deg):
    b = rig.pose.bones[name]
    b.rotation_mode = "XYZ"
    b.rotation_euler = Euler([math.radians(a) for a in euler_deg])
    bpy.context.view_layer.update()


def build_rider(m, spec, srcdir_of, work_tex):
    """A warrior seated on the pack's horse. Returns (rig_for_walk, action,
    meshes, root): the horse rig drives the gallop; the rider rides its back."""
    hdir = srcdir_of(m, spec["horse_source"])
    hrig, hmeshes = SC.import_fbx(os.path.join(hdir, spec["horse_model"]))
    rdir = srcdir_of(m, spec["source"])
    rrig, rmeshes = SC.import_fbx(os.path.join(rdir, spec["model"]), work_tex)
    SC.hide(rmeshes, spec.get("hide", []))
    freeze_pose(rrig, spec["idle"])
    # seated: thighs forward, shins down-back
    for side in ("L", "R"):
        rotate_bone(rrig, f"UpperLeg.{side}", spec.get("seat_thigh", (-75, 0, 0)))
        rotate_bone(rrig, f"LowerLeg.{side}", spec.get("seat_shin", (70, 0, 0)))
    # place the rider: scale, then hips on the horse's back
    k = spec.get("rider_scale", 1.35)
    rrig.scale = (k, k, k)
    bpy.context.view_layer.update()
    SC.set_frame(1)
    hrig.animation_data_create()
    hrig.animation_data.action = SC.action(spec["walk"])
    SC.set_frame(1)
    hlo, hhi = SC.bbox(hmeshes)
    hips = rrig.matrix_world @ rrig.pose.bones["Hips"].head
    target = Vector(((hlo.x + hhi.x) / 2, (hlo.y + hhi.y) / 2 + spec.get("rider_y", 0.0), hlo.z + (hhi.z - hlo.z) * spec.get("seat_height", 0.62)))
    rrig.location += target - hips
    # saddle cloth in team blue, under the rider (the horse has no cloth to key)
    sw, sl = spec.get("cloth_size", (1.9, 2.6))
    cloth = S.box("saddle_cloth", (sw, sl, 0.6), (target.x, target.y, target.z - 0.25), S.mat("team", S.TEAM, 0.6))
    parent_to_bone(cloth, hrig, spec.get("seat_bone", "Back"))
    parent_to_bone(rrig, hrig, spec.get("seat_bone", "Back"))
    return hrig, hmeshes + rmeshes + [cloth]


WOOD = (0.55, 0.38, 0.22)
DARK_WOOD = (0.33, 0.22, 0.13)
IRON = (0.45, 0.47, 0.52)


def build_ram(spec):
    """A covered battering ram built from primitives: log with an iron head
    slung under a team-colour hide roof, on four spoked wheels. Faces -Y.
    Returns (meshes, pose) where pose(i) turns the wheels for frame i of 4."""
    mw, mdw, mi, mt = S.mat("wood", WOOD, 0.8), S.mat("dwood", DARK_WOOD, 0.85), S.mat("iron", IRON, 0.4, 0.6), S.mat("team", S.TEAM, 0.7)
    parts = []
    L, W = 3.6, 1.7  # chassis length (Y) and width (X)
    # two long beams, cross beams
    for sx in (-W / 2, W / 2):
        parts.append(S.box("beam", (0.16, L, 0.2), (sx, 0, 0.62), mdw))
    for y in (-L / 2 + 0.2, 0, L / 2 - 0.2):
        parts.append(S.box("cross", (W + 0.2, 0.16, 0.16), (0, y, 0.62), mdw))
    # four posts and gabled roof of planks covered with team cloth
    for sx in (-W / 2, W / 2):
        for y in (-L / 2 + 0.3, L / 2 - 0.3):
            parts.append(S.box("post", (0.14, 0.14, 1.25), (sx, y, 1.3), mw))
    rise = 0.55
    for sx, rz in ((-1, -1), (1, 1)):
        roof = S.box("roof", (W * 0.62, L + 0.3, 0.1), (sx * W * 0.26, 0, 2.0 + rise * 0.2), mw, rot=(0, rz * math.radians(22), 0))
        parts.append(roof)
    for sx in (-1, 1):  # team cloth: a stripe down each slope and a hanging banner on each side
        parts.append(S.box("stripe", (W * 0.2, L * 0.5, 0.12), (sx * W * 0.3, 0, 2.0 + rise * 0.2 - 0.02 + 0.0), mt, rot=(0, sx * math.radians(22), 0)))
        parts.append(S.box("banner", (0.05, L * 0.55, 0.55), (sx * (W / 2 + 0.1), 0, 1.65), mt))
    parts.append(S.box("ridge", (0.14, L + 0.35, 0.14), (0, 0, 2.18), mdw))
    # the log on two ropes, iron head and bands
    log = S.cyl("log", 0.26, L + 0.9, (0, -0.1, 1.15), mw, rot=(math.pi / 2, 0, 0), verts=10)
    parts.append(log)
    parts.append(S.cyl("head", 0.30, 0.55, (0, -L / 2 - 0.55, 1.15), mi, rot=(math.pi / 2, 0, 0), verts=10, r2=0.18))
    parts.append(S.cyl("tip", 0.18, 0.3, (0, -L / 2 - 0.95, 1.15), mi, rot=(math.pi / 2, 0, 0), verts=8, r2=0.04))
    for y in (-0.6, 0.9):
        parts.append(S.cyl("band", 0.29, 0.12, (0, y - 0.1, 1.15), mi, rot=(math.pi / 2, 0, 0), verts=10))
        for sx in (-0.2, 0.2):
            parts.append(S.box("rope", (0.04, 0.04, 0.8), (sx, y - 0.1, 1.6), mdw))
    # wheels: rim, hub and spokes as one empty so the whole wheel can turn
    wheels = []
    for sx in (-W / 2 - 0.12, W / 2 + 0.12):
        for y in (-L / 2 + 0.55, L / 2 - 0.55):
            w = bpy.data.objects.new("wheel", None)
            bpy.context.collection.objects.link(w)
            w.location = (sx, y, 0.45)
            rim = S.cyl("rim", 0.45, 0.16, (sx, y, 0.45), mdw, rot=(0, math.pi / 2, 0), verts=14)
            hub = S.cyl("hub", 0.14, 0.26, (sx, y, 0.45), mi, rot=(0, math.pi / 2, 0), verts=8)
            spokes = [S.box("spoke", (0.1, 0.12, 0.84), (sx, y, 0.45), mw, rot=(a, 0, 0)) for a in (0, math.pi / 4, math.pi / 2, 3 * math.pi / 4)]
            for o in [rim, hub] + spokes:
                o.parent = w
                o.matrix_parent_inverse = w.matrix_world.inverted()
                parts.append(o)
            wheels.append(w)
    bpy.context.view_layer.update()

    tops = [o for o in parts + wheels if o.parent is None]
    # One pivot at ground level carries everything, so the whole ram can bob
    # and rock as one body (seen from the front or back the wheels are edge-on
    # and the body motion is the only thing that shows it is moving).
    pivot = bpy.data.objects.new("ram_pivot", None)
    bpy.context.scene.collection.objects.link(pivot)
    for o in tops:
        o.parent = pivot
    bpy.context.view_layer.update()

    def pose(i):
        # Rolling for real: a cycle of 4 frames is 90 degrees of wheel turn
        # (two spoke pitches of the 8-spoke wheel), i.e. 0.7 m of travel, which
        # is `cycle_len(Ram)` in the client (anim.rs). The body bobs twice per
        # cycle (every wheel step) and rocks left-right once, about 3 degrees.
        for w in wheels:
            w.rotation_euler = Euler((i * math.radians(22.5), 0, 0))
        pivot.location.z = (0.0, 0.10, 0.0, 0.10)[i % 4]
        pivot.rotation_euler = Euler((0, math.radians((-3.0, 0.0, 3.0, 0.0)[i % 4]), 0))
        bpy.context.view_layer.update()

    return parts, pose


def build_pickaxe():
    """A miner's pick from primitives: wooden haft along Z (z=0 butt .. z=1
    top) and an iron head across its top. Returns the objects."""
    wood = S.mat("pick_wood", (0.45, 0.30, 0.16), 0.8)
    iron = S.mat("pick_iron", (0.55, 0.57, 0.6), 0.4, 0.6)
    haft = S.box("pickaxe_haft", (0.05, 0.05, 1.0), (0, 0, 0.5), wood)
    head = S.box("pickaxe_head", (0.62, 0.07, 0.08), (0, 0, 0.96), iron)
    tipl = S.box("pickaxe_tipl", (0.14, 0.05, 0.05), (0.34, 0, 0.93), iron, rot=(0, 0.5, 0))
    tipr = S.box("pickaxe_tipr", (0.14, 0.05, 0.05), (-0.34, 0, 0.93), iron, rot=(0, -0.5, 0))
    return [haft, head, tipl, tipr]


def build_scaffold(size, spec):
    """Builder's scaffolding for a `size`-tile footprint, from primitives: a dirt
    foundation with a few stones, corner and mid poles, two rails and a deck on
    the front and the sides, a brace, a ladder and piles of planks. No team
    colour: it is the same for every player. Metres; 1 tile = TILE_M."""
    tile = spec.get("tile_m", 2.15)
    W = size * tile * 0.94
    H = spec.get("height_tiles", 1.5) * tile
    wood = S.mat("scaf_wood", (0.55, 0.38, 0.2), 0.85)
    dark = S.mat("scaf_dark", (0.38, 0.25, 0.13), 0.9)
    soil = S.mat("scaf_soil", (0.33, 0.24, 0.15), 0.95)
    stone = S.mat("scaf_stone", (0.5, 0.49, 0.46), 0.9)
    rope = S.mat("scaf_rope", (0.7, 0.6, 0.4), 0.9)
    ground = S.box("scaffold_soil", (W + 0.3, W + 0.3, 0.08), (0, 0, 0.04), soil)
    ground.hide_render = True  # only sizes the footprint: the client paints the soil itself
    parts = [ground]
    # stones scattered on the foundation (deterministic)
    for i, (x, y, s) in enumerate([(-0.9, -1.0, 0.28), (0.8, -1.1, 0.22)]):  # stones by the front poles
        parts.append(S.box(f"scaffold_stone{i}", (s, s * 0.8, s * 0.6), (x * W / 2.2, y * W / 2.2, 0.1 + s * 0.3), stone, rot=(0, 0, 0.4 * i)))
    half = W / 2
    xs = [-half, half] if size < 3 else [-half, 0, half]
    ys = [-half, half]
    for x in xs:
        for y in ys:
            parts.append(S.box("scaffold_pole", (0.11, 0.11, H), (x, y, H / 2 + 0.05), wood))
    levels = (0.38, 0.72)
    for z in levels:
        zz = z * H
        parts.append(S.box("scaffold_rail", (W + 0.15, 0.07, 0.13), (0, -half, zz), dark))  # front
        parts.append(S.box("scaffold_rail", (W + 0.15, 0.07, 0.13), (0, half, zz), dark))  # back
        for x in (-half, half):
            parts.append(S.box("scaffold_rail", (0.07, W + 0.15, 0.13), (x, 0, zz), dark))  # sides
    # a deck on the front at the upper level, planks across
    zd = levels[1] * H
    for i in range(6):
        parts.append(S.box("scaffold_plank", (W / 6 - 0.04, 0.55, 0.05), (-half + (i + 0.5) * W / 6, -half - 0.2, zd + 0.1), wood))
    # a diagonal brace across the front
    import math as _m

    ang = _m.atan2(levels[1] * H - levels[0] * H, W)
    parts.append(S.box("scaffold_brace", (_m.hypot(W, (levels[1] - levels[0]) * H), 0.06, 0.1), (0, -half - 0.05, (levels[0] + levels[1]) / 2 * H), dark, rot=(0, -ang, 0)))
    # a ladder on the east side
    lx = half + 0.25
    for dy in (-0.25, 0.25):
        parts.append(S.box("scaffold_rung", (0.06, 0.06, zd + 0.3), (lx, -half * 0.3 + dy, (zd + 0.3) / 2), wood, rot=(0.0, 0.18, 0)))
    for k in range(5):
        parts.append(S.box("scaffold_rung", (0.05, 0.55, 0.05), (lx + 0.03 * k, -half * 0.3, 0.3 + k * (zd - 0.2) / 5), wood))
    # planks and poles piled beside the foundation, a coil of rope
    for k in range(4):
        parts.append(S.box("scaffold_pile", (0.9, 0.16, 0.08), (-half - 0.45, half * 0.2, 0.12 + k * 0.1), wood, rot=(0, 0, 0.05 * k)))
    parts.append(S.cyl("scaffold_rope", 0.16, 0.12, (half * 0.4, -half - 0.55, 0.14), rope, verts=10))
    return parts


def _poly_prism(name, pts, y_lo, y_hi, material):
    """Extrudes the polygon `pts` (list of (x, z), counter-clockwise seen from -Y,
    the camera) along Y between `y_lo` and `y_hi`. Flat shaded, closed."""
    import bmesh

    me = bpy.data.meshes.new(name)
    bm = bmesh.new()
    lo = [bm.verts.new((x, y_lo, z)) for x, z in pts]
    hi = [bm.verts.new((x, y_hi, z)) for x, z in pts]
    bm.faces.new(lo)
    bm.faces.new(hi[::-1])
    n = len(pts)
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((lo[j], lo[i], hi[i], hi[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(o)
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    return S.finish(o, material, name)


def build_house(size, spec):
    """The house: a timber cottage from primitives, my own model (no pack).
    Gable end towards the camera (south) so the facade is a readable pentagon
    with door and windows; ridge runs north-south. Team-colour roof (the broad
    coloured surface) with shingle courses, stone footing, door and step, two
    shuttered windows, a loft window, a stone chimney, woodpile and sack.
    Metres; 1 tile = tile_m. See docs/sprite-house.md."""
    import math as _m

    tile = spec.get("tile_m", 2.15)
    W, D = spec.get("body", (3.0, 3.4))  # walls: x (gable width), y (depth, south-north)
    H = spec.get("wall_h", 1.7)
    rise = spec.get("rise", 1.2)
    eave = 0.34  # roof overhang beyond the walls (sides, front, back)
    plaster = S.mat("house_plaster", (0.86, 0.78, 0.60), 0.95)
    timber = S.mat("house_timber", (0.34, 0.21, 0.11), 0.85)
    stone = S.mat("house_stone", (0.52, 0.50, 0.46), 0.9)
    dark = S.mat("house_dark", (0.20, 0.12, 0.07), 0.9)
    glass = S.mat("house_glass", (0.30, 0.38, 0.45), 0.4)
    shut = S.mat("house_shutter", (0.45, 0.30, 0.15), 0.85)
    team = S.mat("team", S.TEAM, 0.75)
    team_d = S.mat("team_dark", (0.15, 0.34, 0.70), 0.75)
    wood = S.mat("house_log", (0.55, 0.38, 0.2), 0.85)
    sack = S.mat("house_sack", (0.72, 0.62, 0.42), 0.95)
    hw, hd = W / 2, D / 2

    soil = S.box("house_soil", (size * tile * 0.96, size * tile * 0.96, 0.08), (0, 0, 0.04), S.mat("house_soil", (0.33, 0.24, 0.15), 0.95))
    soil.hide_render = True  # sizes the footprint only: the client paints the ground
    parts = [soil]
    fh = 0.26
    parts.append(S.box("house_footing", (W + 0.16, D + 0.16, fh), (0, 0, fh / 2), stone))
    # walls and gable in one piece: a pentagon (x, z) extruded along y
    parts.append(_poly_prism("house_walls", [(-hw, fh), (hw, fh), (hw, H), (0, H + rise * 0.92), (-hw, H)], -hd, hd, plaster))
    f = -hd - 0.02  # facade plane
    # timber frame: corner posts, sill, tie beam, bargeboards following the gable
    for x in (-hw, hw):
        parts.append(S.box("house_post", (0.17, 0.17, H - fh + 0.04), (x, f, (H + fh) / 2), timber))
    parts.append(S.box("house_tie", (W + 0.1, 0.17, 0.15), (0, f, H - 0.05), timber))
    parts.append(S.box("house_sill", (W + 0.1, 0.17, 0.13), (0, f, fh + 0.06), timber))
    ga = _m.atan2(rise * 0.92, hw)
    gl = _m.hypot(hw, rise * 0.92)
    for sx in (-1, 1):
        parts.append(S.box("house_barge", (gl, 0.14, 0.13), (sx * hw / 2, f, H + rise * 0.92 / 2 + 0.02), timber, rot=(0, sx * ga, 0)))
    parts.append(S.box("house_kingpost", (0.12, 0.14, rise * 0.92 - 0.1), (0, f, H + rise * 0.92 / 2 - 0.05), timber))
    # door in the middle, lintel, step, knob
    dw, dh = 0.7, 1.12
    parts.append(S.box("house_door", (dw, 0.1, dh), (0, f - 0.01, fh + dh / 2), dark))
    parts.append(S.box("house_doorframe", (0.1, 0.13, dh + 0.1), (-dw / 2 - 0.05, f - 0.015, fh + dh / 2 + 0.05), timber))
    parts.append(S.box("house_doorframe", (0.1, 0.13, dh + 0.1), (dw / 2 + 0.05, f - 0.015, fh + dh / 2 + 0.05), timber))
    parts.append(S.box("house_lintel", (dw + 0.32, 0.16, 0.13), (0, f - 0.02, fh + dh + 0.1), timber))
    parts.append(S.box("house_step", (dw + 0.34, 0.38, 0.12), (0, f - 0.26, 0.07), stone))
    parts.append(S.cyl("house_knob", 0.04, 0.06, (dw * 0.3, f - 0.09, fh + dh * 0.48), S.mat("house_brass", (0.8, 0.65, 0.2), 0.4, 0.6), rot=(_m.pi / 2, 0, 0), verts=8))
    # a shuttered window each side of the door, a small loft window in the gable
    for sx in (-1, 1):
        wx = sx * hw * 0.64
        parts.append(S.box("house_window", (0.44, 0.09, 0.44), (wx, f, 0.98), glass))
        parts.append(S.box("house_winframe", (0.56, 0.11, 0.06), (wx, f - 0.015, 1.23), timber))
        parts.append(S.box("house_winframe", (0.56, 0.11, 0.06), (wx, f - 0.015, 0.73), timber))
        for s2 in (-1, 1):
            parts.append(S.box("house_shutter", (0.19, 0.06, 0.56), (wx + s2 * 0.33, f - 0.025, 0.98), shut))
    parts.append(S.box("house_loft", (0.36, 0.09, 0.34), (0, f, H + 0.32), glass))
    parts.append(S.box("house_loftframe", (0.46, 0.11, 0.06), (0, f - 0.015, H + 0.52), timber))
    parts.append(S.box("house_loftframe", (0.46, 0.11, 0.06), (0, f - 0.015, H + 0.12), timber))
    # roof: two team-colour slabs (east and west slope) with darker shingle courses
    half = hw + eave
    ang = _m.atan2(rise, half)
    L = _m.hypot(half, rise)
    rl = D + 2 * eave  # roof length along y
    for sx in (-1, 1):
        cx = sx * half / 2
        cz = H - 0.02 + rise / 2
        parts.append(S.box("house_roof", (L, rl, 0.14), (cx, 0, cz + 0.05), team, rot=(0, sx * ang, 0)))
        n = 6
        for k in range(n):
            t = (k + 0.5) / n  # 0 = eave, 1 = ridge
            xx = sx * half * (1 - t)
            zz = H - 0.02 + rise * t + 0.13
            ny = 3
            for i in range(ny):
                off = 0.5 if k % 2 else 0.0
                y0 = -rl / 2 + (i + off) * rl / ny
                seg = rl / ny * 0.94
                if y0 + seg > rl / 2:
                    seg = rl / 2 - y0
                if seg <= 0.1:
                    continue
                parts.append(S.box("house_shingle", (L / n * 0.2, seg, 0.04), (xx, y0 + seg / 2, zz), team_d, rot=(0, sx * ang, 0)))
    parts.append(S.box("house_ridge", (0.17, rl + 0.1, 0.15), (0, 0, H + rise + 0.07), timber))
    for sx in (-1, 1):  # fascia board along each eave
        parts.append(S.box("house_fascia", (0.05, rl, 0.12), (sx * (half + 0.0), 0, H - 0.07), timber))
    # chimney through the east slope, near the back
    ch_x = hw * 0.62
    ch_h = rise * (1 - ch_x / half) + 0.62
    parts.append(S.box("house_chimney", (0.46, 0.46, ch_h + 0.3), (ch_x, hd * 0.45, H - 0.1 + (ch_h + 0.3) / 2), stone))
    parts.append(S.box("house_chimney_cap", (0.58, 0.58, 0.1), (ch_x, hd * 0.45, H - 0.1 + ch_h + 0.33), S.mat("house_cap", (0.30, 0.29, 0.28), 0.9)))
    # woodpile in front of the west window, sack by the door
    for k in range(3):
        for j in range(3 - k):
            parts.append(S.cyl("house_log", 0.08, 0.95, (-hw * 0.62, f - 0.42 - (j - (2 - k) / 2) * 0.17, 0.1 + k * 0.14), wood, rot=(0, _m.pi / 2, 0), verts=7))
    parts.append(S.sphere("house_sack", 0.2, (dw / 2 + 0.55, f - 0.34, 0.2), sack, scale=(1, 0.9, 1.15), seg=8))
    return parts
