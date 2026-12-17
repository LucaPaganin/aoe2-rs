"""Pikeman prototype: same CC0 body and skeleton as the villager and the footman, our own padded
jerkin, kettle hat and long spear held with BOTH hands, free mocap (Quaternius).

Run with the bpy venv (see docs/sprite-pikeman.md):

    python tools/blender/pikeman.py render [--out DIR] [--dirs s,se,...] [--anims walk,attack,death]
                                           [--samples N] [--frames 0,3]

What is made here: jerkin with sleeves (team colour), linen forearms, leather gloves, dark leggings,
kettle hat, belt, spear. Motion: `Walk_Formal_Loop` and `Death01` as they are; for the attack the
legs and trunk come from `Sword_Attack` (a lunge) and the spear thrust is authored: the spear slides
along its own axis (draw back, thrust, recover) and BOTH hands are posed by IK on the shaft, so the
grip is the same in every frame. The spear sits in the rear (right) fist; the front hand is
placed on the shaft where the rear fist actually ended up.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import villager as V  # noqa: E402  (shared helpers: rig loading, primitives, cel material, scene)

CELL, SS, FIG_PX = V.CELL, V.SS, V.FIG_PX
DIRS = V.DIRS

# animation -> (source action, frames, aligned to passing pose, options, hold mode)
# hold: "spear" = both hands on the spear (IK), "none" = the clip alone (spear stays in the rear fist)
ANIMS = {
    "walk": ("Rig|Rig|Walk_Formal_Loop", 4, True, {}, "spear"),
    # attack: legs and trunk from the sword lunge, frame 0 = the thrust landing; the spear is authored
    "attack": ("Rig|Rig|Sword_Attack", 8, False, {"start": 0.3, "thrust": True}, "spear"),
    "death": ("Rig|Rig|Death01", 6, False, {"once": True, "range": (0.25, 0.6)}, "none"),
}

SKIN, HAIR, TEAM = V.SKIN, V.HAIR, V.TEAM
LEGGING = (0.46, 0.37, 0.26)
BOOT = (0.20, 0.14, 0.10)
LINEN = (0.80, 0.72, 0.58)
LEATHER = (0.40, 0.27, 0.15)
# warm greys (the cel shadow band is bluish; a neutral grey would leak into the team hue band)
STEEL, EDGE = (0.70, 0.69, 0.67), (0.96, 0.95, 0.92)
WOOD, BELT = (0.62, 0.45, 0.25), V.BELT

# Spear at the ready, in rest-pose world coordinates (right of the body is -x, front is -y):
# midpoint between the hands and shaft direction. Hands sit HAND_D either side of the midpoint.
SPEAR_READY = ((-0.14, -0.45, 1.20), (0.03, -0.53, 0.85))
HAND_D = 0.27  # half the distance between the hands when carried
SPEAR_BACK, SPEAR_FRONT = 0.45, 1.05  # butt and tip along the shaft from the midpoint (1.5 m)
POSTURE = -10.0
# grip of each hand: (tilt of the shaft towards the forearm, roll about the shaft), degrees
GRIP = {"r": (0.0, -30.0), "l": (55.0, 60.0)}
if os.environ.get("PIKE_GRIP"):
    _g = [float(x) for x in os.environ["PIKE_GRIP"].split(",")]
    GRIP = {"r": (_g[0], _g[1]), "l": (_g[2], _g[3])}
READY_PITCH = math.degrees(math.asin(0.85))  # spear angle above the horizontal when carried
LEAN = 14.0  # degrees the trunk leans into the thrust
READY_DIR_X = 0.03
THRUST_PITCH = 16.0  # and at the thrust landing

# distance between the hands over the attack cycle (t = 0 is the thrust landing): (t, metres). The front
# hand stays put and guides; the rear fist pushes the spear through it, like a real thrust.
THRUST = [(0.0, 0.26), (0.1, 0.30), (0.2, 0.40), (0.35, 0.54), (0.6, 0.54), (0.8, 0.62), (0.9, 0.80), (1.0, 0.26)]


def gap_at(t):
    for (t0, a), (t1, b) in zip(THRUST, THRUST[1:]):
        if t0 <= t <= t1:
            u = (t - t0) / (t1 - t0)
            return a + (b - a) * u * u * (3 - 2 * u)
    return 0.54


def srgb(c):
    return V.srgb(c)


def colour_body(body, arm):
    """Jerkin with sleeves in team colour, linen forearms, leather gloves, leggings, boots."""
    me = body.data
    names = [g.name for g in body.vertex_groups]
    dom = [names[max(v.groups, key=lambda g: g.weight).group] for v in me.vertices]
    z = [v.co.z for v in me.vertices]
    head_ids = [i for i, d in enumerate(dom) if d == "Head"]
    htop = max(z[i] for i in head_ids)
    hy = sum(me.vertices[i].co.y for i in head_ids) / len(head_ids)

    def region(i):
        d, co = dom[i], me.vertices[i].co
        if d == "Head":
            return "skin" if (co.y < hy - 0.035 and co.z < htop - 0.06) else "hair"
        if d == "neck_01":
            return "linen"
        if d.startswith(("hand", "index", "middle", "ring", "pinky", "thumb")):
            return "leather"  # gloves
        if d.startswith("lowerarm"):
            return "linen"
        if d.startswith(("upperarm", "clavicle")):
            return "tunic"  # padded sleeves
        if d.startswith(("foot", "ball")):
            return "boot"
        if d.startswith("calf"):
            return "boot" if co.z < 0.42 else "legging"
        if d.startswith("thigh"):
            return "tunic" if co.z > 0.74 else "legging"  # the jerkin ends at the upper thigh
        if d.startswith(("pelvis", "spine", "root")):
            return "tunic" if co.z > 0.74 else "legging"
        return "legging"

    reg = [region(i) for i in range(len(dom))]
    pal = {"skin": SKIN, "hair": HAIR, "tunic": TEAM, "linen": LINEN, "leather": LEATHER, "legging": LEGGING, "boot": BOOT}
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    data = []
    for p in me.polygons:
        rs = [reg[v] for v in p.vertices]
        r = max(set(rs), key=rs.count)
        data += [*srgb(pal[r]), 1.0 if r == "tunic" else 0.0] * p.loop_total
    col.data.foreach_set("color", data)
    return htop, hy


def make_spear():
    """Local frame: shaft along +Z (tip at +SPEAR_FRONT), +Y is the back of the hands, grips at z = +-HAND_D."""
    parts = V.cyl((0, 0, (SPEAR_FRONT - SPEAR_BACK) / 2), (0, 0, 1), 0.026, SPEAR_FRONT + SPEAR_BACK - 0.20, segs=8, side=WOOD, cap=WOOD)
    parts += V.cyl((0, 0, -SPEAR_BACK), (0, 0, 1), 0.030, 0.07, segs=8, side=STEEL, cap=STEEL)  # butt ferrule
    parts += V.cyl((0, 0, SPEAR_FRONT - 0.20), (0, 0, 1), 0.032, 0.10, segs=8, side=STEEL, cap=STEEL)  # socket
    # leaf-shaped head, flat, 0.24 m
    L, w = 0.30, 0.050
    zb = SPEAR_FRONT - 0.13
    prof = [(-w, zb), (w, zb), (w * 0.9, zb + L * 0.45), (0.0, zb + L), (-w * 0.9, zb + L * 0.45)]
    n = len(prof)
    ty = [0.007, 0.007, 0.006, 0.002, 0.006]
    v = [(x, ty[i], z) for i, (x, z) in enumerate(prof)] + [(x, -ty[i], z) for i, (x, z) in enumerate(prof)]
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))]
    for i in range(n):
        j = (i + 1) % n
        faces.append([i, n + i, n + j, j])
    parts.append((v, faces, STEEL, False))
    parts += V.box((0, 0, zb + L * 0.55), (0.010, 0.034, 0.17), EDGE)  # shine along the head
    # small pennon under the head in team colour (reads at zoom 1, flutters never: static)
    pz = SPEAR_FRONT - 0.19
    pv = [(0.0, 0.0, pz), (0.0, 0.0, pz - 0.22), (0.15, 0.0, pz - 0.11)]
    pt = [(a + 0.0, b + 0.002, c) for a, b, c in pv]
    pb = [(a, b - 0.002, c) for a, b, c in pv]
    parts.append((pt + pb, [[0, 1, 2], [5, 4, 3], [0, 3, 4, 1], [1, 4, 5, 2], [2, 5, 3, 0]], TEAM, True))
    return V.mesh_from("spear", parts)


def make_hat(htop, hy, hx):
    """Kettle hat: steel dome with a sloping brim; a plain band in leather."""
    z0 = htop - 0.052
    dome = V.ellipsoid((hx, hy, z0 + 0.01), (0.112, 0.122, 0.098), segs=14, rings=8, col=STEEL, top_only=True)
    brim = V.cyl((hx, hy, z0 + 0.002), (0, 0, 1), 0.20, 0.016, segs=18, side=STEEL, cap=STEEL, r2=0.13)
    band = V.cyl((hx, hy, z0 + 0.025), (0, 0, 1), 0.117, 0.024, segs=16, side=LEATHER, cap=LEATHER)
    return V.mesh_from("hat", dome + brim + band)


def main(argv):
    out = "/tmp/pikeman"
    dirs, anims, samples = list(DIRS), list(ANIMS), 12
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    if "--dirs" in argv:
        dirs = argv[argv.index("--dirs") + 1].split(",")
    if "--anims" in argv:
        anims = argv[argv.index("--anims") + 1].split(",")
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])
    frames_only = None
    if "--frames" in argv:
        frames_only = {int(x) for x in argv[argv.index("--frames") + 1].split(",")}

    bpy = V._bpy()
    from mathutils import Euler, Matrix, Quaternion, Vector
    from PIL import Image

    import style

    arm, body = V.load_rig(False, extra=("Rig|Rig|Sword_Attack", "Rig|Rig|Death01"))
    htop, hy = colour_body(body, arm)
    hx = sum(v.co.x for v in body.data.vertices if v.co.z > htop - 0.1) / max(1, sum(1 for v in body.data.vertices if v.co.z > htop - 0.1))
    arm.rotation_mode = "XYZ"
    hat, belt, spear = make_hat(htop, hy, hx), V.make_belt(arm, body), make_spear()
    objs = [body, hat, belt, spear]
    toon, mask = V.make_materials(objs)
    sc = V.setup_scene(samples)
    bones = arm.data.bones

    def rest_offset(bone, world):
        return bones[bone].matrix_local.inverted() @ world

    def pb_world(name):
        return arm.matrix_world @ arm.pose.bones[name].matrix

    def basis(x, y, z):
        return Matrix((x, y, z)).transposed().to_4x4()

    # ---- grip frames of the hands at rest: z = knuckle line (pinky -> index), y = back of the hand
    def grip_frame(side):
        b = bones
        h = b[f"hand_{side}"].head_local
        gp = h.lerp(b[f"middle_01_{side}"].head_local, 0.5)
        kn = (b[f"index_01_{side}"].head_local - b[f"pinky_01_{side}"].head_local).normalized()
        n = (b[f"index_01_{side}"].head_local - h).cross(b[f"pinky_01_{side}"].head_local - h).normalized()
        if n.z < 0:  # the rest pose is a T-pose with palms down: the back of the hand points up
            n = -n
        n = (n - kn * n.dot(kn)).normalized()
        return gp, kn, n

    offs = {}
    for side in ("r", "l"):
        gp, kn, n = grip_frame(side)
        # shaft direction in the hand: the knuckle line turned about the back-of-hand normal by GRIP tilt
        # (a fist does not hold a shaft exactly along the knuckles; the shaft meets the forearm at ~50 deg)
        fore = (bones[f"hand_{side}"].head_local - bones[f"lowerarm_{side}"].head_local).normalized()
        tilt, roll = GRIP[side]
        z = Matrix.Rotation(math.radians(tilt), 3, n) @ kn
        if Matrix.Rotation(math.radians(tilt), 3, n) @ kn != kn and (Matrix.Rotation(math.radians(1.0), 3, n) @ kn).dot(fore) < kn.dot(fore):
            z = Matrix.Rotation(-math.radians(tilt), 3, n) @ kn  # positive tilt = towards the forearm
        y = (n - z * n.dot(z)).normalized()
        y = Matrix.Rotation(math.radians(roll), 3, z) @ y
        offs[side] = rest_offset(f"hand_{side}", Matrix.Translation(gp) @ basis(y.cross(z), y, z))
        print(f"grip {side}: knuckle", tuple(round(c, 2) for c in kn), "back", tuple(round(c, 2) for c in n))

    # spear frame at rest (origin between the hands, z along the shaft, y up)
    sd = Vector(SPEAR_READY[1]).normalized()
    sy = (Vector((0, 0, 1)) - sd * sd.z).normalized()
    # chest -> front hand (midpoint plus HAND_D along the shaft), at rest
    front_off = Vector(SPEAR_READY[0]) + Vector(SPEAR_READY[1]).normalized() * HAND_D - bones["spine_03"].head_local

    # ---- IK on both arms (target = wanted hand-bone matrix)
    mk = lambda nm, par=None: (lambda o: (bpy.context.collection.objects.link(o), setattr(o, "parent", par), o)[2])(bpy.data.objects.new(nm, None))
    iks, crs = {}, {}
    for side, hand, up, sx_ in (("r", "hand_r", "upperarm_r", -1.0), ("l", "hand_l", "upperarm_l", 1.0)):
        tgt, pole = mk(f"ik_t_{side}"), mk(f"ik_p_{side}", arm)
        pole.location = bones[up].head_local + Vector((0.30 * sx_, 0.25, -0.50))
        c = arm.pose.bones[hand].constraints.new("IK")
        c.target, c.pole_target = tgt, pole
        c.pole_angle = math.radians(-90.0)
        c.chain_count = int(os.environ.get("PIKE_CHAIN", "3"))
        c.iterations = int(os.environ.get("PIKE_ITER", "500"))
        c.use_tail = False
        c.use_rotation = False  # the IK solver leaves the hand orientation half-way; a Copy Rotation after it does it exactly
        c.use_stretch = False
        cr = arm.pose.bones[hand].constraints.new("COPY_ROTATION")
        cr.target = tgt
        cr.target_space = cr.owner_space = "WORLD"
        crs[side] = cr
        iks[side] = (c, tgt)

    last_pole = {"r": -90.0, "l": -90.0}

    def solve(side, target):
        """Pose one arm on `target` (hand-bone matrix). The elbow side (pole angle) is chosen per frame:
        the first candidate that reaches position and orientation, else the best one."""
        c, tgt = iks[side]
        tgt.matrix_world = target
        if os.environ.get("PIKE_POLES") and side == "r":
            for pa in range(-180, 181, 30):
                c.pole_angle = math.radians(pa)
                bpy.context.view_layer.update()
                got = pb_world("hand_r")
                print("POLE", pa, "pos err cm", round((target.translation - got.translation).length * 100, 1), "rot err deg", round(math.degrees(target.to_quaternion().rotation_difference(got.to_quaternion()).angle)))
        best = None
        for pa in [last_pole[side]] + [a for a in (-90.0, -45.0, -135.0, 0.0, 180.0, 45.0, 90.0, -180.0) if a != last_pole[side]]:
            c.pole_angle = math.radians(pa)
            bpy.context.view_layer.update()
            got = pb_world(f"hand_{side}")
            err = (target.translation - got.translation).length + 0.15 * target.to_quaternion().rotation_difference(got.to_quaternion()).angle
            if best is None or err < best[0]:
                best = (err, pa)
            if err < 0.02:
                break
        last_pole[side] = best[1]
        c.pole_angle = math.radians(best[1])
        bpy.context.view_layer.update()

    stats = {"r": [], "l": [], "clear": []}
    cur = ["walk"]
    body_idx = [i for i, g in enumerate(body.vertex_groups) if not g.name.startswith(("hand", "index", "middle", "ring", "pinky", "thumb", "lowerarm", "upperarm", "clavicle"))]

    def place(mode, gap, measure, blend=0.0, drop=None, phase=0.0):
        for c, _ in iks.values():
            c.influence = 0.0
        for cr in crs.values():
            cr.influence = 0.0
        # The spear is aimed along the unit's facing (the arm object's yaw) and anchored to the chest
        # position: the mocap trunk twists and leans (it is a sword swing), which would aim a spear
        # fixed to the trunk at the side or the ground. The FRONT hand is the fixed point; the rear
        # fist is `gap` behind it, and the spear is in the rear fist.
        psi = arm.rotation_euler.z
        chest = pb_world("spine_03").translation
        pitch = math.radians(READY_PITCH + (THRUST_PITCH - READY_PITCH) * blend)
        d_loc = Vector((READY_DIR_X * (1 - blend), -math.cos(pitch), math.sin(pitch))).normalized()
        y_loc = (Vector((0, 0, 1)) - d_loc * d_loc.z).normalized()
        rot = Matrix.Rotation(psi, 4, "Z") @ basis(y_loc.cross(d_loc), y_loc, d_loc)
        front = chest + Matrix.Rotation(psi, 3, "Z") @ (front_off + Vector((0, -0.06, -0.18)) * blend)
        sp_world = Matrix.Translation(front) @ rot @ Matrix.Translation((0, 0, HAND_D - gap))  # spear origin
        if mode == "spear":
            for c, _ in iks.values():
                c.influence = 1.0
            for cr in crs.values():
                cr.influence = 1.0
            tr = sp_world @ Matrix.Translation((0, 0, -HAND_D)) @ offs["r"].inverted()
            solve("r", tr)
            grip_r = pb_world("hand_r") @ offs["r"]
            sp_actual = grip_r @ Matrix.Translation((0, 0, HAND_D))
            zf = gap - HAND_D  # where the front hand sits on the shaft
            solve("l", sp_actual @ Matrix.Translation((0, 0, zf)) @ offs["l"].inverted())
            if os.environ.get("PIKE_DEBUG"):
                za = sp_world.to_3x3() @ Vector((0, 0, 1))
                zb = sp_actual.to_3x3() @ Vector((0, 0, 1))
                print("DBG yaw", round(math.degrees(psi)), "gap", round(gap, 2), "ideal z", tuple(round(c, 2) for c in za), "actual z", tuple(round(c, 2) for c in zb), "angle", round(math.degrees(za.angle(zb))))
            for side, want in (("r", sp_world @ Matrix.Translation((0, 0, -HAND_D))), ("l", sp_actual @ Matrix.Translation((0, 0, zf)))):
                got = pb_world(f"hand_{side}") @ offs[side]
                stats[side].append((cur[0], (want.translation - got.translation).length))
        spear.matrix_world = pb_world("hand_r") @ offs["r"] @ Matrix.Translation((0, 0, HAND_D))
        if drop is not None:
            # the spear leaves the hand and falls to the ground beside the body, so it does not stick out of the cell
            held = spear.matrix_world.copy()
            fwd = Vector((math.sin(psi), -math.cos(psi), 0))
            right = Vector((-math.cos(psi), -math.sin(psi), 0))
            z = (fwd * -1 + right * 0.15).normalized()  # tip towards the head side, a little askew
            lie = Matrix.Translation(drop[0] + right * 0.45 + fwd * -0.25 + Vector((0, 0, 0.03))) @ basis(z.cross(Vector((0, 0, 1))), Vector((0, 0, 1)), z)
            k = max(0.0, min(1.0, (phase - 0.30) / 0.45))
            k = k * k * (3 - 2 * k)
            q = held.to_quaternion().slerp(lie.to_quaternion(), k)
            spear.matrix_world = Matrix.Translation(held.translation.lerp(lie.translation, k)) @ q.to_matrix().to_4x4()
        hat.matrix_world = pb_world("Head") @ rest_offset("Head", Matrix.Identity(4))
        belt.matrix_world = pb_world("pelvis") @ rest_offset("pelvis", Matrix.Identity(4))
        if measure:
            # distance of the shaft axis to the trunk and legs (no arms or hands): must clear the cloth
            ev = body.evaluated_get(bpy.context.evaluated_depsgraph_get())
            mw = ev.matrix_world
            a = spear.matrix_world @ Vector((0, 0, -SPEAR_BACK))
            b = spear.matrix_world @ Vector((0, 0, SPEAR_FRONT))
            ab = b - a
            best = 9.0
            groups = {body.vertex_groups[i].name for i in body_idx}
            for v in ev.data.vertices:
                if not v.groups:
                    continue
                if body.vertex_groups[max(v.groups, key=lambda g: g.weight).group].name not in groups:
                    continue
                p = mw @ v.co
                t = max(0.0, min(1.0, (p - a).dot(ab) / ab.dot(ab)))
                best = min(best, (p - (a + ab * t)).length)
            stats["clear"].append((cur[0], best))

    def straighten(psi, lean_deg):
        """Sword lunge -> spear lunge: drop the mocap's trunk twist and swing (neck, head, shoulders and
        spine back to rest), then turn the trunk to face the unit's heading and lean it into the thrust."""
        for bn in ("spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r", "neck_01", "Head"):
            pbn = arm.pose.bones[bn]
            pbn.rotation_mode = "QUATERNION"
            pbn.rotation_quaternion = Quaternion((1, 0, 0, 0))
        bpy.context.view_layer.update()

        def chest_yaw():
            sh = pb_world("upperarm_l").translation - pb_world("upperarm_r").translation
            return math.atan2(sh.y, sh.x)

        # twist about the spine's own axis until the shoulder line faces the heading (two refinements)
        alpha = 0.0
        for _ in range(3):
            err = (chest_yaw() - psi + math.pi) % (2 * math.pi) - math.pi
            alpha -= err
            arm.pose.bones["spine_01"].rotation_quaternion = Quaternion((0, 1, 0), alpha)
            bpy.context.view_layer.update()
        # lean forward about the sideways axis (the sign that moves the chest towards the heading)
        fwd = Vector((math.sin(psi), -math.cos(psi), 0))
        best = None
        for sgn in (1, -1):
            q = Quaternion((0, 1, 0), alpha) @ Quaternion((1, 0, 0), sgn * math.radians(lean_deg))
            arm.pose.bones["spine_01"].rotation_quaternion = q
            bpy.context.view_layer.update()
            adv = (pb_world("spine_03").translation - pb_world("pelvis").translation).dot(fwd)
            if best is None or adv > best[0]:
                best = (adv, q)
        arm.pose.bones["spine_01"].rotation_quaternion = best[1]
        bpy.context.view_layer.update()

    lying = {}

    def lying_at(d, f0, span):
        """Where the pelvis ends up when the body lies still (last frame of the fall), for the dropped spear."""
        if d not in lying:
            sc.frame_set(int(f0 + span), subframe=(f0 + span) % 1)
            th = math.radians(DIRS[d])
            arm.location = (math.sin(th) * 0.74, -math.cos(th) * 0.74, 0)
            bpy.context.view_layer.update()
            lying[d] = (pb_world("pelvis").translation.copy(),)
        return lying[d]

    os.makedirs(out, exist_ok=True)
    report = []
    margins = []
    for anim in anims:
        aname, nfr, aligned, opts, mode = ANIMS[anim]
        cur[0] = anim
        act = bpy.data.actions[aname]
        arm.animation_data.action = act
        if act.slots:
            arm.animation_data.action_slot = act.slots[0]
        f0, f1 = act.frame_range
        span = f1 - f0
        if "range" in opts:
            f0, f1 = f0 + span * opts["range"][0], f0 + span * opts["range"][1]
            span = f1 - f0
        if aligned:

            def sep(f):
                sc.frame_set(int(f), subframe=f - int(f))
                bpy.context.view_layer.update()
                return abs(arm.pose.bones["foot_l"].head.y - arm.pose.bones["foot_r"].head.y)

            f0 = min([f0 + span * i / 48 for i in range(24)], key=sep)
            ys = []
            for i in range(48):
                sc.frame_set(int(f0 + span * i / 48), subframe=(f0 + span * i / 48) % 1)
                bpy.context.view_layer.update()
                ys.append(arm.pose.bones["foot_l"].head.y)
            stride = max(ys) - min(ys)
            report.append(f"{anim}: starts at frame {f0:.1f}, cycle travel {2 * stride:.2f} m = {2 * stride * 0.451:.2f} tiles")
        for d in dirs:
            arm.rotation_euler = Euler((0, 0, math.radians(DIRS[d])))
            bpy.context.view_layer.update()
            drop_info = lying_at(d, f0, span) if opts.get("once") else None
            for i in range(nfr):
                if frames_only is not None and i not in frames_only:
                    continue
                tt = i / (nfr - 1) if opts.get("once") else i / nfr
                phase = tt
                if "start" in opts:
                    tt = (tt + opts["start"]) % 1.0
                f = f0 + span * tt
                sc.frame_set(int(f), subframe=f - int(f))
                if anim == "walk" and POSTURE:
                    for bn in ("spine_01", "spine_02", "spine_03"):
                        pbn = arm.pose.bones[bn]
                        pbn.rotation_mode = "QUATERNION"
                        pbn.rotation_quaternion = pbn.rotation_quaternion @ Quaternion((1, 0, 0), math.radians(POSTURE / 3))
                    bpy.context.view_layer.update()
                if opts.get("once"):
                    th = math.radians(DIRS[d])
                    k = tt * tt * (3 - 2 * tt) * 0.74
                    arm.location = (math.sin(th) * k, -math.cos(th) * k, 0)
                if opts.get("thrust"):
                    bpy.context.view_layer.update()
                    straighten(math.radians(DIRS[d]), LEAN)
                gap = gap_at(phase) if opts.get("thrust") else 2 * HAND_D
                blend = max(0.0, min(1.0, (2 * HAND_D - gap) / 0.36)) if opts.get("thrust") else 0.0
                if opts.get("thrust"):
                    # recentre the lunge: the body steps forward, slide the figure back so spear and
                    # body stay inside the cell
                    th = math.radians(DIRS[d])
                    k = -0.64 * blend
                    arm.location = (math.sin(th) * k, -math.cos(th) * k, 0)
                bpy.context.view_layer.update()  # matrix_world must follow the new yaw / shift before IK targets use it
                place(mode, gap, measure=(d == dirs[0]) and mode == "spear", blend=blend, drop=drop_info, phase=phase)
                bpy.context.view_layer.update()
                V.set_mask(objs, 0, toon, mask)
                sc.render.filepath = f"{out}/_raw.png"
                bpy.ops.render.render(write_still=True)
                im = Image.open(f"{out}/_raw.png").convert("RGBA")
                final = style.downscale(style.outline(im, 2), SS)
                final.save(f"{out}/{anim}_{d}_{i:02d}.png")
                bb = final.getchannel("A").getbbox()
                if bb:
                    margins.append((min(bb[0], bb[1], CELL - bb[2]), f"{anim}_{d}_{i:02d}"))  # feet may sit low in the cell: bottom not checked
                if i == 0 and d == "se":
                    V.set_mask(objs, 1, toon, mask)
                    sc.render.filepath = f"{out}/_mask.png"
                    bpy.ops.render.render(write_still=True)
                    mk_ = style.downscale(Image.open(f"{out}/_mask.png").convert("RGB"), SS)
                    team, band, leaked = style.team_check(final, mk_)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team} band_px={band} leaked={leaked} ground_gap={gap} height_workers={style.height_in_workers(final, FIG_PX):.2f}")
                    V.set_mask(objs, 0, toon, mask)
    for an in anims:
        for side, nm in (("r", "rear"), ("l", "front")):
            e = [x for a, x in stats[side] if a == an]
            if e:
                report.append(f"{an} hand {nm}: error to the shaft mean {sum(e) / len(e) * 100:.1f} cm, max {max(e) * 100:.1f} cm")
        c = [x for a, x in stats["clear"] if a == an]
        if c:
            report.append(f"{an} shaft to trunk/legs: closest {min(c) * 100:.1f} cm (shaft radius 2.6 cm)")
    for an in anims:
        m = [x for x in margins if x[1].startswith(an)]
        if m:
            report.append(f"{an} cell margin: smallest {min(m)[0]} px at {min(m)[1]} (0 = cut by the cell edge)")
    for fn in ("_raw.png", "_mask.png"):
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
