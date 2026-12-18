"""Knight (Rider) and scout 3D: the common CC0 body (Quaternius UAL 2 mannequin, same skeleton and
scale as the villager, footman, pikeman and archer) seated on a free CC0 horse (Quaternius Farm Animals),
our own helmet, saddle cloth, reins and lance, free mocap for the horse's gait.

Run with the bpy venv (see docs/sprite-rider.md):

    python tools/blender/rider.py render [--unit knight|scout] [--out DIR] [--dirs s,se,...]
                                          [--anims walk,attack] [--samples N] [--frames 0,3]

Cells are 256 px (riders and siege use the big cell, see `sheets.rs::foot_y`).

How the rider is made: the horse plays its own clip (`Run` for the gallop, `Idle` for the attack); the rider
has no clip at all. Every frame the pelvis is moved onto the horse's saddle (a bone of the horse), the spine
is leaned, both feet are put in the stirrups and both hands on the reins / the lance by IK on target points
computed from the horse. So the rider follows every bob of the gallop without any retargeting.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import villager as V  # noqa: E402  (shared helpers: rig loading, primitives, cel material, scene)
import footman as F  # noqa: E402  (colour_body)

V.CELL, V.FOOT_ROW = 256, 205  # big cell: the foot row is 0.8 of the cell (sheets.rs::foot_y)
CELL, SS, FIG_PX = V.CELL, V.SS, V.FIG_PX
DIRS = V.DIRS

K = 0.31  # horse scale: the mannequin is 1.8 m, the horse's back is then 1.45 m high
HORSE_SCALE = {"knight": 0.31, "scout": 0.285}  # the scout's horse is a little lighter
# animation -> (horse clip, frames, loop?, options)
ANIMS = {
    "walk": ("Armature.001|Armature|Run", 4, True, {"mode": "carry"}),
    "attack": ("Armature.001|Armature|Idle", 8, False, {"mode": "thrust", "freeze": True}),
    # standing: the horse's own breathing/head clip, the rider sits upright with the lance carried
    "idle": ("Armature.001|Armature|Idle", 6, True, {"mode": "carry"}),
    # dying: the horse collapses (its Death clip), the rider is thrown out of the saddle to the horse's right
    "death": ("Armature.001|Armature|Death", 6, False, {"mode": "carry", "fall": True, "dirs": ["e"]}),
}

COATS = {"knight": (0.45, 0.24, 0.12), "scout": (0.62, 0.45, 0.26)}  # chestnut, dun
DARK = (0.11, 0.08, 0.06)  # mane, tail, hooves
BLAZE = (0.90, 0.84, 0.72)  # white stripe down the face
LEATHER, WOOD, STEEL, EDGE = (0.40, 0.27, 0.15), (0.60, 0.43, 0.24), (0.70, 0.69, 0.67), (0.96, 0.95, 0.92)
TEAM = V.TEAM
SEAT_UP = 0.02  # pelvis above the horse's back (m)
SEAT_Y = 0.0  # pelvis behind (+) / ahead (-) of the back bone (m)
FOOT = (0.50, 0.02, -0.60)  # stirrup relative to the pelvis, right foot sign handled below
LEAN = 11.0  # per spine bone: puts the shoulders over the pelvis (measured: 'trunk tilt' in report.txt)
FALL_T0, FALL_LEN, FALL_SIDE, FALL_FWD, FALL_HOP, FALL_REST_Z, FALL_YAW, FALL_ROLL = 0.10, 0.70, 1.80, -0.10, 0.35, 0.25, 0.0, 15.0
FALL_PITCH = 90.0
ELBOW_OUT = 0.27  # wanted distance of each elbow from the body's centre line (m): tucked, not flared, not inside the chest
NOD = 0.0   # extra forward nod of neck and head, degrees each  # spine lean per bone, degrees


def close_horse(hm):
    """The pack's horse mesh is open at the front of the face (seen from the front the head was see-through):
    fill every hole made of boundary edges and recompute the normals outwards. Returns (holes before, after)."""
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(hm.data)
    before = sum(1 for e in bm.edges if e.is_boundary)
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=16)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    after = sum(1 for e in bm.edges if e.is_boundary)
    bm.to_mesh(hm.data)
    bm.free()
    hm.data.update()
    return before, after


def colour_horse(hm, coat):
    me = hm.data
    for a in list(me.color_attributes):
        me.color_attributes.remove(a)
    att = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    flat = []
    for p in me.polygons:
        c = coat if p.material_index == 0 else DARK
        ctr = p.center
        if p.material_index == 0 and ctr.y < -3.55 and ctr.z > 4.9:  # the head: a lighter coat, so it reads against the chest
            c = tuple(min(1.0, 1.35 * k + 0.02) for k in coat)
            if abs(ctr.x) < 0.2 and p.normal.y < -0.1 and ctr.z > 5.2:  # blaze down the face
                c = BLAZE
        flat += [*V.srgb(c), 0.0] * p.loop_total
    att.data.foreach_set("color", flat)
    for p in me.polygons:
        p.use_smooth = False


def make_lance(length=2.1, grip_from_butt=0.35, heavy=True):
    """Local frame: axis +Z, origin at the grip. Wooden shaft, steel head, vamplate, team pennon.
    `heavy=False` is the scout's javelin: no vamplate, no pennon."""
    z0, z1 = -grip_from_butt, length - grip_from_butt
    parts = V.cyl((0, 0, (z0 + z1 - 0.22) / 2), (0, 0, 1), 0.026, z1 - z0 - 0.22, segs=8, side=WOOD, cap=WOOD, r2=0.020)
    parts += V.cyl((0, 0, z1 - 0.11), (0, 0, 1), 0.021, 0.22, segs=8, side=STEEL, cap=EDGE, r2=0.002)  # point
    if heavy:
        parts += V.cyl((0, 0, 0.28), (0, 0, 1), 0.085, 0.10, segs=14, side=STEEL, cap=STEEL, r2=0.03)  # vamplate
    parts += V.cyl((0, 0, z0 + 0.03), (0, 0, 1), 0.034, 0.06, segs=8, side=LEATHER, cap=LEATHER)  # butt cap
    zt = z1 - 0.30
    flag = ([(0.0, 0.0, zt), (0.36, 0.0, zt - 0.06), (0.30, 0.0, zt - 0.16), (0.36, 0.0, zt - 0.26), (0.0, 0.0, zt - 0.30)], [[0, 1, 2, 3, 4], [4, 3, 2, 1, 0]], TEAM, True)
    return V.mesh_from("lance", parts + ([flag] if heavy else []))


GOLD = (0.80, 0.62, 0.22)
STEEL_BRIGHT = (0.80, 0.82, 0.86)


def team_parts(parts):
    return [(v, f, c, True) for (v, f, c, _t) in parts]


def make_knight_helm(htop, hy, hx):
    """Closed-top steel helm that reads at game size: tall dome, brass brow band, nasal bar, big cheek plates,
    neck guard and a tall team-colour plume with a tail (the foot soldier's helmet is too small on a rider)."""
    z0 = htop - 0.062
    parts = V.ellipsoid((hx, hy, z0), (0.138, 0.150, 0.130), segs=16, rings=8, col=STEEL_BRIGHT, top_only=True)
    parts += V.cyl((hx, hy, z0 - 0.004), (0, 0, 1), 0.146, 0.045, segs=18, side=GOLD, cap=GOLD)  # brow band
    parts += V.box((hx, hy - 0.150, z0 - 0.065), (0.024, 0.014, 0.115), STEEL_BRIGHT)  # nasal
    for sx in (-1, 1):
        parts += V.box((hx + sx * 0.138, hy - 0.015, z0 - 0.070), (0.018, 0.110, 0.130), STEEL_BRIGHT)  # cheek plates
    parts += V.box((hx, hy + 0.150, z0 - 0.050), (0.200, 0.030, 0.110), STEEL_BRIGHT)  # neck guard
    parts += team_parts(V.box((hx, hy, z0 + 0.135), (0.030, 0.210, 0.060), TEAM))  # plume ridge
    parts += team_parts(V.box((hx, hy + 0.150, z0 + 0.040), (0.036, 0.040, 0.200), TEAM))  # plume tail
    return V.mesh_from("helm", parts)


def make_kettle(htop, hy, hx):
    """Scout's kettle hat: steel dome with a wide brim, leather band. The brim shows from every side."""
    z0 = htop - 0.072
    parts = V.ellipsoid((hx, hy, z0), (0.128, 0.138, 0.115), segs=16, rings=8, col=STEEL_BRIGHT, top_only=True)
    parts += V.cyl((hx, hy, z0 - 0.012), (0, 0, 1), 0.215, 0.016, segs=20, side=(0.58, 0.58, 0.60), cap=STEEL_BRIGHT)  # brim
    parts += V.cyl((hx, hy, z0 + 0.012), (0, 0, 1), 0.133, 0.035, segs=18, side=LEATHER, cap=LEATHER)  # band
    return V.mesh_from("kettle", parts)


def make_saddle():
    """Saddle cloth (team colour) and leather saddle, in the horse's local (armature) units, centred at the origin
    which the caller places on the horse's back. The cloth drapes over the barrel."""
    parts = []
    for sx in (-1, 1):
        flap = V.box((sx * 0.62, 0, -0.32), (0.07, 1.55, 0.62), TEAM)
        parts += [(v, f, c, True) for (v, f, c, _t) in flap]
    top = V.box((0, 0, 0.0), (1.30, 1.55, 0.08), TEAM)
    parts += [(v, f, c, True) for (v, f, c, _t) in top]
    parts += V.box((0, 0.0, 0.10), (0.80, 1.10, 0.16), LEATHER)  # seat
    parts += V.box((0, 0.50, 0.20), (0.80, 0.14, 0.18), LEATHER)  # cantle
    return V.mesh_from("saddle", parts)


def rein(a, b, r=0.008):
    from mathutils import Vector

    a, b = Vector(a), Vector(b)
    d = b - a
    return V.cyl(tuple((a + b) / 2), tuple(d.normalized()), r, d.length, segs=5, side=LEATHER, cap=LEATHER)


def main(argv):
    out, unit = "/tmp/rider", "knight"
    dirs, anims, samples = list(DIRS), list(ANIMS), 12
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    if "--unit" in argv:
        unit = argv[argv.index("--unit") + 1]
    if "--dirs" in argv:
        dirs = argv[argv.index("--dirs") + 1].split(",")
    if "--anims" in argv:
        anims = argv[argv.index("--anims") + 1].split(",")
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])
    frames_only = None
    if "--frames" in argv:
        frames_only = {int(x) for x in argv[argv.index("--frames") + 1].split(",")}
    for k, v in (("lean", "LEAN"), ("nod", "NOD"), ("elbow", "ELBOW_OUT"), ("seat_up", "SEAT_UP"), ("seat_y", "SEAT_Y")):
        if f"--{k}" in argv:
            globals()[v] = float(argv[argv.index(f"--{k}") + 1])

    bpy = V._bpy()
    import glob

    from mathutils import Euler, Matrix, Quaternion, Vector
    from PIL import Image

    import style

    arm, body = V.load_rig(False)
    before = set(bpy.data.objects)
    horse_dir = glob.glob(os.path.join(V.CACHE, "src", "farm", "*"))[0]
    bpy.ops.import_scene.fbx(filepath=os.path.join(horse_dir, "FBX/Horse.fbx"))
    new = [o for o in bpy.data.objects if o not in before]
    harm = next(o for o in new if o.type == "ARMATURE")
    hm = next(o for o in new if o.type == "MESH" and o.name == "Horse")
    for o in new:
        if o not in (harm, hm):
            bpy.data.objects.remove(o)
    holes = close_horse(hm)
    print('HORSE HOLES (boundary edges before, after)', holes)
    colour_horse(hm, COATS[unit])
    harm.animation_data_create()
    harm.rotation_mode = "XYZ"
    for a in bpy.data.actions:
        if a.name.startswith("Armature.001"):
            a.use_fake_user = True
            # the FBX clips also animate the armature object (yaw, scale): keep the bone channels only
            for cb in a.layers[0].strips[0].channelbags:
                for fc in [f for f in cb.fcurves if not f.data_path.startswith("pose.bones")]:
                    cb.fcurves.remove(fc)
    arm.rotation_mode = "XYZ"
    # THE BUG that made hats float and the lean ignored: the mannequin keeps an action assigned, which the render
    # re-evaluates over every pose edit made here (same gotcha as the archer). The rider has no clip at all.
    arm.animation_data.action = None
    bones, hbones = arm.data.bones, harm.data.bones

    global K
    K = HORSE_SCALE[unit]
    scout = unit == "scout"
    # knight: mail, helmet with the team crest, heavy lance; scout: the villager's clothes (team tunic),
    # a kettle hat and a light javelin
    htop, hy = (V.colour_body if scout else F.colour_body)(body, arm)
    near = [v.co for v in body.data.vertices if v.co.z > htop - 0.1]
    hx = sum(c.x for c in near) / max(1, len(near))
    helmet = make_kettle(htop, hy, hx) if scout else make_knight_helm(htop, hy, hx)
    head_ids = [v.index for v in body.data.vertices if v.co.z > htop - 0.12]
    head_rest = sum((body.data.vertices[i].co for i in head_ids), Vector((0, 0, 0))) / len(head_ids)
    eyes = V.mesh_from("eyes", sum((V.ellipsoid((sx * 0.50, -4.18, 6.22), (0.11, 0.11, 0.11), segs=8, rings=4, col=(0.05, 0.04, 0.04)) for sx in (-1, 1)), []))
    belt = V.make_belt(arm, body)
    lance = make_lance(1.7, 0.30, heavy=False) if scout else make_lance()
    saddle = make_saddle()
    reins = V.mesh_from("reins", rein((0, 0, 0), (0, 0.1, 0)))
    static = [body, helmet, belt, lance, saddle, reins, hm, eyes]
    toon, mask = V.make_materials(static)
    sc = V.setup_scene(samples)

    def rest_offset(bone, world, bset=bones):
        return bset[bone].matrix_local.inverted() @ world

    def pb_world(name):
        return arm.matrix_world @ arm.pose.bones[name].matrix

    def hb_world(name):
        return harm.matrix_world @ harm.pose.bones[name].matrix

    def basis(x, y, z):
        return Matrix((x, y, z)).transposed().to_4x4()

    def grip_frame(side):
        h = bones[f"hand_{side}"].head_local
        gp = h.lerp(bones[f"middle_01_{side}"].head_local, 0.5)
        kn = (bones[f"index_01_{side}"].head_local - bones[f"pinky_01_{side}"].head_local).normalized()
        n = (bones[f"index_01_{side}"].head_local - h).cross(bones[f"pinky_01_{side}"].head_local - h).normalized()
        if n.z < 0:
            n = -n
        n = (n - kn * n.dot(kn)).normalized()
        return gp, kn, n

    offs = {}
    for side in ("r", "l"):
        gp, kn, n = grip_frame(side)
        offs[side] = rest_offset(f"hand_{side}", Matrix.Translation(gp) @ basis(n.cross(kn), n, kn))

    mk = lambda nm, par=None: (lambda o: (bpy.context.collection.objects.link(o), setattr(o, "parent", par), o)[2])(bpy.data.objects.new(nm, None))
    iks, crs, last_pole = {}, {}, {}
    side_axis = [Vector((1, 0, 0))]  # the rider's own right-left axis in the world, set per frame
    # (bone, shoulder/hip bone for the pole, sign of x)
    for key, bone, root, sx_ in (("hr", "hand_r", "upperarm_r", -1.0), ("hl", "hand_l", "upperarm_l", 1.0), ("fr", "foot_r", "thigh_r", -1.0), ("fl", "foot_l", "thigh_l", 1.0)):
        tgt, pole = mk(f"ik_t_{key}"), mk(f"ik_p_{key}", arm)
        pole.location = bones[root].head_local + (Vector((0.30 * sx_, 0.25, -0.50)) if key[0] == "h" else Vector((0.45 * sx_, -0.70, 0.0)))
        c = arm.pose.bones[bone].constraints.new("IK")
        c.target, c.pole_target = tgt, pole
        c.pole_angle = math.radians(-90.0)
        c.chain_count, c.iterations = 3, 500
        c.use_tail = False
        c.use_rotation = False
        c.use_stretch = False
        cr = arm.pose.bones[bone].constraints.new("COPY_ROTATION")
        cr.target = tgt
        cr.target_space = cr.owner_space = "WORLD"
        crs[key] = cr
        iks[key] = (c, tgt, bone)
        last_pole[key] = -90.0

    def solve(key, target):
        """IK `key` (hand or foot bone matrix target); tries pole angles. Feet: first angle that reaches. Hands: of
        all the angles that reach, the one whose elbow is closest to the body and lowest (elbows tucked in, not
        flared out like an ape's). Returns the error (m)."""
        c, tgt, bone = iks[key]
        tgt.matrix_world = target
        c.influence = crs[key].influence = 1.0
        cands = [last_pole[key]] + [a for a in (-90.0, -45.0, -135.0, 0.0, 180.0, 45.0, 90.0, -180.0, -67.5, -112.5, -22.5, -157.5, 22.5, 67.5, 112.5, 157.5) if a != last_pole[key]]
        best, good = None, []
        for pa in cands:
            c.pole_angle = math.radians(pa)
            bpy.context.view_layer.update()
            got = pb_world(bone)
            err = (target.translation - got.translation).length + 0.15 * target.to_quaternion().rotation_difference(got.to_quaternion()).angle
            if best is None or err < best[0]:
                best = (err, pa)
            if err < 0.03:
                if key[0] == "f":
                    best = (err, pa)
                    break
                el = pb_world(f"lowerarm_{key[1]}").translation - pb_world("pelvis").translation
                lateral = abs(el.dot(side_axis[0]))
                good.append((abs(lateral - ELBOW_OUT) + 0.4 * max(0.0, el.z - 0.30), err, pa))
        if good:
            _, e_, pa_ = min(good)
            best = (e_, pa_)
        last_pole[key] = best[1]
        c.pole_angle = math.radians(best[1])
        bpy.context.view_layer.update()
        return best[0]

    def hand_target(side, grip_world, axis, up):
        """Hand-bone matrix that holds a shaft along `axis` at `grip_world`, back of the hand to `up`.
        Tries both signs of the axis (a fist has no direction) and keeps the one the arm reaches best."""
        best = None
        for s in (1.0, -1.0):
            z = (axis * s).normalized()
            y = (up - z * up.dot(z)).normalized()
            x = y.cross(z)
            G = Matrix.Translation(grip_world) @ basis(x, y, z)
            tgt = G @ offs[side].inverted()
            c, t, bone = iks["h" + side]
            c.influence = crs["h" + side].influence = 0.0
            t.matrix_world = tgt
            e = solve("h" + side, tgt)
            if best is None or e < best[0]:
                best = (e, G, tgt)
        return best

    os.makedirs(out, exist_ok=True)
    report, margins = [], []
    stat, tilt, cover_err, elbow = [], [], [], []
    horse_saddle_rest = None
    # saddle height from the horse's own mesh at the rest pose: top of the back around the back bone
    harm.data.pose_position = "REST"
    bpy.context.view_layer.update()
    dg = bpy.context.evaluated_depsgraph_get()
    ev = hm.evaluated_get(dg)
    mw = hm.matrix_world
    tb = hbones["Torso"].head_local
    tb = harm.pose.bones["Torso"].head.copy()  # rest pose here

    sel = [mw @ v.co for v in ev.data.vertices if abs((mw @ v.co).y - tb.y) < 1.3 and (mw @ v.co).z > 3.0]
    ztop = max(p.z for p in sel)
    report.append(f"back section at the saddle: x +-{max(p.x for p in sel):.2f}, z {min(p.z for p in sel):.2f}..{max(p.z for p in sel):.2f}")
    harm.data.pose_position = "POSE"
    bpy.context.view_layer.update()
    report.append(f"horse back at rest: top z {ztop:.2f}, Torso bone z {tb.z:.2f} (horse units, scale {K})")
    saddle_off = Matrix.Translation((0, tb.y, ztop - 0.02))  # saddle cloth centre in armature units
    saddle_follow = hbones["Torso"].matrix_local.inverted() @ saddle_off

    for anim in anims:
        hname, nfr, loop, opts = ANIMS[anim]
        mode = opts["mode"]
        act = bpy.data.actions[hname]
        harm.animation_data.action = act
        if act.slots:
            harm.animation_data.action_slot = act.slots[0]
        f0, f1 = act.frame_range
        span = f1 - f0 + (1 if loop else 0)
        for d in (opts["dirs"] if "dirs" in opts else dirs):
            psi = math.radians(DIRS[d])
            R3 = Matrix.Rotation(psi, 3, "Z")
            side_axis[0] = R3 @ Vector((1, 0, 0))
            R4 = Matrix.Rotation(psi, 4, "Z")
            for i in range(nfr):
                if frames_only is not None and i not in frames_only:
                    continue
                fall = opts.get("fall", False)
                tt = i / (nfr - 1)
                f = f0 if opts.get("freeze") else f0 + (span * tt if fall else span * i / nfr)
                harm.rotation_euler = Euler((0, 0, psi))
                harm.scale = (K, K, K)
                slide = 0.70 if mode == "thrust" else 0.0  # the thrust reaches far: shift the group back inside the cell
                harm.location = (-math.sin(psi) * slide, math.cos(psi) * slide, 0.0)
                sc.frame_set(int(f), subframe=f - int(f))
                bpy.context.view_layer.update()
                # --- rider: rest pose, lean, then onto the saddle
                for pb in arm.pose.bones:
                    pb.rotation_mode = "QUATERNION"
                    pb.rotation_quaternion = Quaternion((1, 0, 0, 0))
                    pb.location = (0, 0, 0)
                lean = LEAN
                for bn in ("spine_01", "spine_02", "spine_03"):
                    arm.pose.bones[bn].rotation_quaternion = Quaternion((1, 0, 0), math.radians(lean))
                for bn in ("neck_01", "Head"):  # nod forward a little: the head looks along the horse, not at the sky
                    arm.pose.bones[bn].rotation_quaternion = Quaternion((1, 0, 0), math.radians(NOD))
                arm.rotation_euler = Euler((0, 0, psi))
                arm.location = (0, 0, 0)
                bpy.context.view_layer.update()
                seat = hb_world("Torso").translation if False else (harm.matrix_world @ harm.pose.bones["Torso"].head)
                target_pelvis = Vector((seat.x, seat.y, seat.z + (ztop - tb.z) * K + SEAT_UP)) + R3 @ Vector((0, SEAT_Y, 0))
                arm.location = target_pelvis - pb_world("pelvis").translation
                bpy.context.view_layer.update()
                pel = pb_world("pelvis").translation
                # --- feet in the stirrups
                errs = {}
                for key, sx in (("fl", 1.0), ("fr", -1.0)):
                    pos = pel + R3 @ Vector((sx * FOOT[0], FOOT[1], FOOT[2]))
                    rot = (R3 @ bones[iks[key][2]].matrix_local.to_3x3()).to_4x4()
                    errs[key] = solve(key, Matrix.Translation(pos) @ rot)
                # --- hands
                up = Vector((0, 0, 1))
                head_pos = hb_world("Head").translation
                bit = hb_world("Head_end").translation
                if mode == "carry":
                    g_l = pel + R3 @ Vector((0.14, -0.27, 0.36))
                    axis_l = R3 @ Vector((0.0, -0.8, -0.6))
                    g_r = pel + R3 @ Vector((-0.27, -0.25, 0.33))
                    axis_r = (R3 @ Vector((-0.20, -0.72, 0.52))).normalized()
                else:  # thrust, frame 0 = the blow
                    t = i / (nfr - 1)  # 0 blow, then draw back and raise, then couch again, held
                    ext = [0.8, 0.5, 0.2, 0.0, 0.0, 0.15, 0.45, 0.7][min(i, 7)]
                    elev = [-0.12, 0.15, 0.55, 0.70, 0.60, 0.40, 0.15, -0.05][min(i, 7)]
                    g_l = pel + R3 @ Vector((0.14, -0.27, 0.36))
                    axis_l = R3 @ Vector((0.0, -0.8, -0.6))
                    g_r = pel + R3 @ Vector((-0.27, -0.25 - 0.17 * ext, 0.30 + 0.06 * elev))
                    axis_r = (R3 @ Vector((-0.06, -math.cos(math.asin(elev)), elev))).normalized()
                el, Gl, _ = hand_target("l", g_l, axis_l, up)
                er, Gr, _ = hand_target("r", g_r, axis_r, up)
                errs["hl"], errs["hr"] = el, er
                stat.append((anim, d, i, errs))
                for side in ("l", "r"):
                    u, lw, hd = (pb_world(f"{n}_{side}").translation for n in ("upperarm", "lowerarm", "hand"))
                    elbow.append((anim, math.degrees((lw - u).angle(hd - lw)) if False else 180.0 - math.degrees((u - lw).angle(hd - lw))))
                fwd = R3 @ Vector((0, -1, 0))
                trunk = pb_world("neck_01").translation - pel
                tilt.append((anim, math.degrees(math.atan2(trunk.dot(fwd), trunk.z))))
                fall_s = 0.0
                if fall:
                    # thrown out of the saddle to the horse's right: one rigid move of the whole rider (armature
                    # object, IK targets, lance) that rolls him on his side, drops him to the ground and turns him
                    # a little, with a small hop on the way
                    x_ = min(max((tt - FALL_T0) / FALL_LEN, 0.0), 1.0)
                    fall_s = x_ * x_ * (3 - 2 * x_)
                    right_v = R3 @ Vector((-1, 0, 0))
                    fwd_v = R3 @ Vector((0, -1, 0))
                    delta = right_v * (FALL_SIDE * fall_s) + fwd_v * (FALL_FWD * fall_s) + Vector((0, 0, FALL_HOP * math.sin(math.pi * fall_s) - (pel.z - FALL_REST_Z) * fall_s))
                    M = Matrix.Translation(pel + delta) @ Matrix.Rotation(math.radians(FALL_YAW) * fall_s, 4, "Z") @ Matrix.Rotation(math.radians(FALL_ROLL) * fall_s, 4, fwd_v) @ Matrix.Rotation(math.radians(FALL_PITCH) * fall_s, 4, right_v) @ Matrix.Translation(-pel)
                    arm.matrix_world = M @ arm.matrix_world
                    for _k, (_c, tg_, _b) in iks.items():
                        tg_.matrix_world = M @ tg_.matrix_world
                    bpy.context.view_layer.update()
                    # never below the ground
                    evb0 = body.evaluated_get(bpy.context.evaluated_depsgraph_get())
                    low = min((body.matrix_world @ v.co).z for v in evb0.data.vertices)
                    if low < 0.02:
                        arm.location.z += 0.02 - low
                        for _k, (_c, tg_, _b) in iks.items():
                            tg_.location.z += 0.02 - low
                        bpy.context.view_layer.update()
                        M = Matrix.Translation((0, 0, 0.02 - low)) @ M
                    g_r = M @ g_r
                    axis_r = (M.to_3x3() @ axis_r).normalized()
                    # the dropped lance lies down: its pitch fades to the ground
                    flat = Vector((axis_r.x, axis_r.y, 0.0)).normalized() if abs(axis_r.z) < 0.99 else axis_r
                    axis_r = (axis_r * (1 - fall_s) + flat * fall_s).normalized()
                    g_r.z = max(g_r.z, 0.06) if fall_s > 0.5 else g_r.z
                # the lance keeps its own direction; only the hand's fist may flip (it has no direction)
                lz = axis_r.normalized()
                ly = (up - lz * up.dot(lz)).normalized()
                lance.matrix_world = Matrix.Translation(g_r) @ basis(ly.cross(lz), ly, lz)
                saddle.matrix_world = harm.matrix_world @ harm.pose.bones["Torso"].matrix @ saddle_follow
                hl_pos = (pb_world("hand_l") @ offs["l"]).translation
                # reins: hand to the bit, drawn as one thin straight line (a loop on each side of the head)
                me = reins.data
                bpy.data.objects.remove(reins, do_unlink=True)
                bpy.data.meshes.remove(me)
                reins = V.mesh_from("reins", rein(hl_pos, bit + R3 @ Vector((0.05, 0.0, 0.0))) + rein(hl_pos + R3 @ Vector((0.02, 0, 0)), bit + R3 @ Vector((-0.05, 0.0, 0.0))))
                reins.data.materials.append(toon)
                reins.hide_render = fall_s > 0.05
                helmet.matrix_world = pb_world("Head") @ rest_offset("Head", Matrix.Identity(4))
                belt.matrix_world = pb_world("pelvis") @ rest_offset("pelvis", Matrix.Identity(4))
                bpy.context.view_layer.update()
                # numeric check: the head-top vertices of the (skinned) body against the same point carried
                # by the head cover (which follows the Head bone rigidly)
                evb = body.evaluated_get(bpy.context.evaluated_depsgraph_get())
                got = sum((body.matrix_world @ evb.data.vertices[i].co for i in head_ids), Vector((0, 0, 0))) / len(head_ids)
                want = helmet.matrix_world @ head_rest
                cover_err.append((anim, (got - want).length))
                if os.environ.get('RIDER_DEBUG'):
                    from bpy_extras.object_utils import world_to_camera_view as w2c0
                    for nm, lp in (("nose", Vector((0, -5.0, 5.2))), ("tail", Vector((0, 4.0, 4.5)))):
                        wp = harm.matrix_world @ lp
                        c0 = w2c0(sc, sc.camera, wp)
                        print("DBG2", d, nm, round(c0.x * CELL), round((1 - c0.y) * CELL), "psi", round(math.degrees(psi)))
                    from bpy_extras.object_utils import world_to_camera_view as w2c

                    def px(v):
                        c = w2c(sc, sc.camera, v)
                        return (round(c.x * CELL), round((1 - c.y) * CELL))

                    print("DBG got", px(got), "want", px(want), "Head bone", px(pb_world("Head").translation), "helmet origin", px(helmet.matrix_world.translation), "arm.loc", tuple(round(c, 2) for c in arm.location))
                eyes.matrix_world = harm.matrix_world @ harm.pose.bones["Head"].matrix @ hbones["Head"].matrix_local.inverted()
                objs = [body, helmet, belt, lance, saddle, reins, hm, eyes]
                helmet.hide_render = bool(os.environ.get('RIDER_HIDE_HELMET'))
                for o_ in (body, helmet, belt, lance, saddle, reins, eyes):
                    o_.hide_render = bool(os.environ.get('RIDER_HORSE_ONLY')) or (o_ is reins and fall_s > 0.05)
                V.set_mask(objs, 0, toon, mask)
                sc.render.filepath = f"{out}/_raw.png"
                bpy.ops.render.render(write_still=True)
                im = Image.open(f"{out}/_raw.png").convert("RGBA")
                final = style.downscale(style.outline(im, 2), SS)
                final.save(f"{out}/{anim}_{d}_{i:02d}.png")
                bb = final.getchannel("A").getbbox()
                if bb:
                    margins.append((min(bb[0], bb[1], CELL - bb[2]), f"{anim}_{d}_{i:02d}"))
                if i == 0 and d == "se":
                    V.set_mask(objs, 1, toon, mask)
                    sc.render.filepath = f"{out}/_mask.png"
                    bpy.ops.render.render(write_still=True)
                    mk_ = style.downscale(Image.open(f"{out}/_mask.png").convert("RGB"), SS)
                    team, band, leaked = style.team_check(final, mk_)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team} band_px={band} leaked={leaked} ground_gap={gap}")
                    V.set_mask(objs, 0, toon, mask)
    for an in anims:
        ce = [x for a, x in cover_err if a == an]
        if ce:
            report.append(f"{an}: head cover vs skinned head top, mean {sum(ce) / len(ce) * 100:.1f} cm, max {max(ce) * 100:.1f} cm")
        el = [x for a, x in elbow if a == an]
        if el:
            report.append(f"{an}: elbow angle (180 = straight) mean {sum(el) / len(el):.0f}, max {max(el):.0f}, min {min(el):.0f} deg")
        t = [x for a, x in tilt if a == an]
        if t:
            report.append(f"{an}: trunk tilt (base of the neck over the pelvis, + = forward) mean {sum(t) / len(t):.1f} deg, min {min(t):.1f}, max {max(t):.1f}")
    for an in anims:
        e = [v for a, _d, _i, ee in stat if a == an for v in [max(ee.values())]]
        if e:
            report.append(f"{an}: worst IK error per frame, mean {sum(e) / len(e) * 100:.1f} cm, max {max(e) * 100:.1f} cm")
        m = [x for x in margins if x[1].startswith(an)]
        if m:
            report.append(f"{an} cell margin: smallest {min(m)[0]} px at {min(m)[1]} (0 = cut by the cell edge)")
    for fn in ((() if os.environ.get("RIDER_KEEP_RAW") else ("_raw.png",)) + ("_mask.png",)):
        if os.path.exists(f"{out}/{fn}"):
            os.remove(f"{out}/{fn}")
    open(f"{out}/report.txt", "w").write("\n".join(report) + "\n")
    print("\n".join(report))


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    if args and args[0] == "render":
        main(args[1:])
    else:
        print(__doc__)
