"""Footman (swordsman) prototype: same CC0 body and skeleton as the villager, our own
armour, sword and shield, free mocap (Quaternius `Sword_*`, `Death01`).

Run with the bpy venv (see docs/sprite-footman.md; the packs are the ones `villager.py fetch` loads):

    python tools/blender/footman.py render [--out DIR] [--dirs s,se,...] [--anims walk,attack,death]
                                           [--samples N] [--grip DEG] [--roll DEG]

What is made here: tunic and trousers (vertex colours on the body, like the villager), mail
sleeves, helmet with crest, belt, sword and round shield (primitives that follow the hands and
the head). Motion: `Walk_Formal_Loop`, `Sword_Attack`, `Death01` from UAL 1. In walk the sword
hand and the shield hand are posed by IK (weapon at the ready, shield across the chest) so the
sword does not wave around with the arm swing; in the attack the right arm is the mocap's own.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import villager as V  # noqa: E402  (shared helpers: rig loading, primitives, cel material, scene)

CELL, SS, FIG_PX = V.CELL, V.SS, V.FIG_PX
DIRS = V.DIRS

# animation -> (source action, frames, aligned to passing pose, options, hold mode)
# hold: "ready" = sword and shield hand by IK, "guard" = only the shield hand by IK, "none" = the clip alone
ANIMS = {
    "walk": ("Rig|Rig|Walk_Formal_Loop", 4, True, {}, "ready"),
    # attack: the clip is rotated so frame 0 is the blow landing (the client plays it from the moment
    # the sim applies damage, over the attack cooldown), then recovery, guard, wind-up.
    "attack": ("Rig|Rig|Sword_Attack", 10, False, {"start": 0.3}, "guard"),
    # death: only the part of the clip with the fall, the last frame is the body lying still
    "death": ("Rig|Rig|Death01", 8, False, {"once": True, "range": (0.25, 0.6)}, "none"),
}

# Palette (sRGB). Tunic, shield face and helmet crest are the team parts.
SKIN, HAIR, TEAM = V.SKIN, V.HAIR, V.TEAM
TROUSER = (0.30, 0.27, 0.25)
BOOT = (0.20, 0.14, 0.10)
# Metals are warm greys: the cel shadow band is bluish and would push a neutral grey into the
# hue band the client recolours (leaked pixels in report.txt).
MAIL = (0.50, 0.49, 0.47)
STEEL, EDGE, WOOD, BELT = (0.70, 0.69, 0.67), (0.96, 0.95, 0.92), V.WOOD, V.BELT
LEATHER = (0.40, 0.27, 0.15)
GOLD = (0.85, 0.68, 0.25)

# Sword grip: blade direction = knuckle line (pinky -> index) tilted towards the forearm by GRIP deg.
GRIP = {"deg": 35.0, "roll": 0.0}
POSTURE = -10.0

# Weapon at the ready, in rest-pose world coordinates (right of the body is -x, front is -y).
SWORD_READY = ((-0.24, -0.26, 1.02), (0.0, -0.58, 0.81))  # grip point, blade direction
SHIELD_HELD = ((0.08, -0.27, 1.20), (0.67, -0.74, 0.0))  # centre, normal (faces front-left)


def srgb(c):
    return V.srgb(c)


def colour_body(body, arm):
    """Armour by region: team tunic to the knee, mail sleeves and coif, dark trousers, boots."""
    bpy = V._bpy()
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
            # face stays bare, the coif covers back and sides, the helmet covers the top
            return "skin" if (co.y < hy - 0.035 and co.z < htop - 0.06) else "mail"
        if d == "neck_01":
            return "mail"
        if d.startswith(("hand", "index", "middle", "ring", "pinky", "thumb")):
            return "leather"  # gloves
        if d.startswith("lowerarm"):
            return "leather"  # bracers
        if d.startswith("upperarm") or d.startswith("clavicle"):
            return "mail"
        if d.startswith(("foot", "ball")):
            return "boot"
        if d.startswith("calf"):
            return "boot" if co.z < 0.42 else "trouser"
        if d.startswith("thigh"):
            return "tunic" if co.z > 0.58 else "trouser"
        if d.startswith(("pelvis", "spine", "root")):
            return "tunic" if co.z > 0.58 else "trouser"
        return "trouser"

    reg = [region(i) for i in range(len(dom))]
    pal = {"skin": SKIN, "tunic": TEAM, "mail": MAIL, "leather": LEATHER, "trouser": TROUSER, "boot": BOOT}
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    data = []
    for p in me.polygons:
        rs = [reg[v] for v in p.vertices]
        r = max(set(rs), key=rs.count)
        data += [*srgb(pal[r]), 1.0 if r == "tunic" else 0.0] * p.loop_total
    col.data.foreach_set("color", data)
    return htop, hy


def prism(profile, thick, col, team=False, taper=None):
    """Flat shape from a 2D profile (x, z) with thickness along y (optionally tapered per point)."""
    n = len(profile)
    ty = taper or [thick / 2] * n
    v = [(x, ty[i], z) for i, (x, z) in enumerate(profile)] + [(x, -ty[i], z) for i, (x, z) in enumerate(profile)]
    faces = [list(range(n)), list(range(2 * n - 1, n - 1, -1))]
    for i in range(n):
        j = (i + 1) % n
        faces.append([i, n + i, n + j, j])
    return (v, faces, col, team)


def make_sword():
    """Arming sword, local frame: blade along +Z, flat normal +Y, edge towards +X. Grip centre at z=0."""
    parts = V.cyl((0, 0, 0), (0, 0, 1), 0.019, 0.17, segs=8, side=LEATHER, cap=LEATHER)  # grip
    parts += V.ellipsoid((0, 0, -0.10), (0.032, 0.032, 0.032), segs=8, rings=4, col=GOLD)  # pommel
    parts += V.box((0, 0, 0.095), (0.25, 0.034, 0.030), GOLD)  # cross-guard
    # blade 0.74 m: wide at the guard, tapering to a point; thin at the edges
    L, w = 0.74, 0.040
    prof = [(-w, 0.11), (w, 0.11), (w * 0.9, 0.11 + L * 0.7), (0.0, 0.11 + L), (-w * 0.9, 0.11 + L * 0.7)]
    parts.append(prism(prof, 0.016, STEEL, taper=[0.007, 0.007, 0.006, 0.002, 0.006]))
    parts.append(prism([(-0.004, 0.12), (0.004, 0.12), (0.004, 0.11 + L * 0.8), (-0.004, 0.11 + L * 0.8)], 0.024, EDGE))  # fuller shine
    return V.mesh_from("sword", parts)


def make_shield():
    """Round shield, local frame: face normal +Z, disc in XY, handle on the back (-Z)."""
    parts = V.cyl((0, 0, 0), (0, 0, 1), 0.245, 0.045, segs=20, side=STEEL, cap=WOOD)  # rim + back
    face = V.cyl((0, 0, 0.026), (0, 0, 1), 0.215, 0.008, segs=20, side=TEAM, cap=TEAM)
    parts += [(v, f, c, True) for (v, f, c, _t) in face]  # team part: painted in the player's colour
    parts += V.ellipsoid((0, 0, 0.03), (0.06, 0.06, 0.05), segs=10, rings=4, col=STEEL, top_only=True)  # boss
    parts += V.box((0, 0, -0.045), (0.03, 0.16, 0.03), LEATHER)  # handle bar
    return V.mesh_from("shield", parts)


def make_helmet(htop, hy, hx):
    """Steel cap with brow band, nasal bar, cheek guards and a crest in team colour."""
    z0 = htop - 0.052
    dome = V.ellipsoid((hx, hy, z0), (0.112, 0.124, 0.100), segs=14, rings=8, col=STEEL, top_only=True)
    band = V.cyl((hx, hy, z0 - 0.002), (0, 0, 1), 0.119, 0.034, segs=16, side=BELT, cap=BELT)
    nasal = V.box((hx, hy - 0.122, z0 - 0.050), (0.020, 0.012, 0.085), STEEL)
    cheeks = V.box((hx + 0.108, hy - 0.020, z0 - 0.055), (0.014, 0.085, 0.100), STEEL)
    cheeks += V.box((hx - 0.108, hy - 0.020, z0 - 0.055), (0.014, 0.085, 0.100), STEEL)
    # crest: a ridge from front to back, higher in the middle, in the team colour
    n = 7
    prof = []
    for i in range(n):
        t = i / (n - 1)
        prof.append((-0.115 + 0.23 * t, 0.085 + 0.085 * math.sin(math.pi * t)))
    crest_top = prof
    crest = (
        [(hx, hy + x, z0 + z) for (x, z) in crest_top] + [(hx, hy + x, z0 + 0.085) for (x, z) in crest_top],
        [],
        TEAM,
        True,
    )
    cv = [(hx, hy + x, z0 + z) for (x, z) in crest_top]
    base = [(hx, hy + x, z0 + 0.065) for (x, _z) in crest_top]
    cf = [[i, i + 1, n + i + 1, n + i] for i in range(n - 1)]
    crest = (cv + base, cf + [[f[3], f[2], f[1], f[0]] for f in cf], TEAM, True)
    # give the ridge some width so it reads from the front too
    wide = []
    for dx in (-0.016, 0.016):
        wide.append(([(a + dx, b, c) for (a, b, c) in crest[0]], crest[1], TEAM, True))
    # plume tail: hangs from the back of the crest down to the neck (team colour, readable from behind)
    tail = V.box((hx, hy + 0.125, z0 - 0.02), (0.05, 0.05, 0.20), TEAM)
    tail = [(v, f, c, True) for (v, f, c, _t) in tail]
    return V.mesh_from("helmet", dome + band + nasal + cheeks + wide + tail)


def main(argv):
    out = "/tmp/footman"
    dirs, anims, samples = list(DIRS), list(ANIMS), 12
    if "--out" in argv:
        out = argv[argv.index("--out") + 1]
    if "--dirs" in argv:
        dirs = argv[argv.index("--dirs") + 1].split(",")
    if "--anims" in argv:
        anims = argv[argv.index("--anims") + 1].split(",")
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])
    for k in ("grip", "roll"):
        if f"--{k}" in argv:
            GRIP["deg" if k == "grip" else "roll"] = float(argv[argv.index(f"--{k}") + 1])
    frames_only = None
    if "--frames" in argv:
        frames_only = {int(x) for x in argv[argv.index("--frames") + 1].split(",")}

    bpy = V._bpy()
    from mathutils import Euler, Matrix, Quaternion, Vector
    from PIL import Image

    import style

    arm, body = V.load_rig(False, extra=("Rig|Rig|Sword_Attack", "Rig|Rig|Death01", "Rig|Rig|Sword_Idle"))
    htop, hy = colour_body(body, arm)
    hx = sum(v.co.x for v in body.data.vertices if v.co.z > htop - 0.1) / max(1, sum(1 for v in body.data.vertices if v.co.z > htop - 0.1))
    arm.rotation_mode = "XYZ"
    helmet, belt, sword, shield = make_helmet(htop, hy, hx), V.make_belt(arm, body), make_sword(), make_shield()
    objs = [body, helmet, belt, sword, shield]
    toon, mask = V.make_materials(objs)
    sc = V.setup_scene(samples)
    bones = arm.data.bones

    def rest_offset(bone, world):
        return bones[bone].matrix_local.inverted() @ world

    def pb_world(name):
        return arm.matrix_world @ arm.pose.bones[name].matrix

    def basis(x, y, z):
        return Matrix((x, y, z)).transposed().to_4x4()

    # ---- grips, derived from the hand bones at rest
    def back_of_hand(side):
        h = bones[f"hand_{side}"].head_local
        i, p = bones[f"index_01_{side}"].head_local, bones[f"pinky_01_{side}"].head_local
        n = (i - h).cross(p - h).normalized()
        # the rest pose is a T-pose with palms down: the back of the hand points up
        return n if n.z > 0 else -n

    def hand_frame(side):
        """Grip point, knuckle line (pinky -> index), back-of-hand normal, forearm direction."""
        b = bones
        gp = b[f"hand_{side}"].head_local.lerp(b[f"middle_01_{side}"].head_local, 0.5)
        kn = (b[f"index_01_{side}"].head_local - b[f"pinky_01_{side}"].head_local).normalized()
        fore = (b[f"hand_{side}"].head_local - b[f"lowerarm_{side}"].head_local).normalized()
        n = back_of_hand(side)
        return gp, kn, n, fore

    gp, kn, n_r, fore = hand_frame("r")
    z_s = (kn * math.cos(math.radians(GRIP["deg"])) + fore * math.sin(math.radians(GRIP["deg"]))).normalized()
    y_s = (n_r - z_s * n_r.dot(z_s)).normalized()
    y_s = Matrix.Rotation(math.radians(GRIP["roll"]), 3, z_s) @ y_s
    x_s = y_s.cross(z_s)
    sword_off = rest_offset("hand_r", Matrix.Translation(gp) @ basis(x_s, y_s, z_s))
    print("grip r: knuckle", tuple(round(c, 2) for c in kn), "back", tuple(round(c, 2) for c in n_r), "fore", tuple(round(c, 2) for c in fore))

    gpl, knl, n_l, forel = hand_frame("l")
    xl = (knl - n_l * knl.dot(n_l)).normalized()
    shield_off = rest_offset("hand_l", Matrix.Translation(gpl + n_l * 0.06) @ basis(xl, n_l.cross(xl), n_l))
    print("grip l: knuckle", tuple(round(c, 2) for c in knl), "back", tuple(round(c, 2) for c in n_l))

    def tool_rest(g, d, flat):
        z = Vector(d).normalized()
        y = (Vector(flat) - z * Vector(flat).dot(z)).normalized()
        return Matrix.Translation(g) @ basis(y.cross(z), y, z)

    sword_rest = tool_rest(SWORD_READY[0], SWORD_READY[1], (-1, 0, 0))
    sc_, sn = SHIELD_HELD
    sn = Vector(sn).normalized()
    sx = Vector((0, 0, 1))
    sx = (sx - sn * sx.dot(sn)).normalized()
    shield_rest = Matrix.Translation(sc_) @ basis(sx, sn.cross(sx), sn)

    # ---- IK: both hands, position and rotation (target = wanted hand matrix)
    mk = lambda nm, par=None: (lambda o: (bpy.context.collection.objects.link(o), setattr(o, "parent", par), o)[2])(bpy.data.objects.new(nm, None))
    iks = {}
    for side, hand, up, sx_, pole_ang in (("r", "hand_r", "upperarm_r", -1.0, -90.0), ("l", "hand_l", "upperarm_l", 1.0, -90.0)):
        tgt, pole = mk(f"ik_t_{side}"), mk(f"ik_p_{side}", arm)
        pole.location = bones[up].head_local + Vector((0.30 * sx_, 0.25, -0.50))
        c = arm.pose.bones[hand].constraints.new("IK")
        c.target, c.pole_target = tgt, pole
        c.pole_angle = math.radians(pole_ang)
        c.chain_count = 3
        c.use_tail = False
        c.use_rotation = True
        c.use_stretch = False
        iks[side] = (c, tgt)

    ik_err, rot_err = [], []

    def place(mode):
        for c, _ in iks.values():
            c.influence = 0.0
        if mode in ("ready", "guard"):
            iks["l"][0].influence = 1.0
            sp = pb_world("spine_03") @ rest_offset("spine_03", shield_rest)
            iks["l"][1].matrix_world = sp @ shield_off.inverted()
        if mode == "ready":
            iks["r"][0].influence = 1.0
            sp = pb_world("spine_03") @ rest_offset("spine_03", sword_rest)
            iks["r"][1].matrix_world = sp @ sword_off.inverted()
        bpy.context.view_layer.update()
        for side in ("r", "l"):
            if iks[side][0].influence > 0:
                want = iks[side][1].matrix_world
                got = pb_world("hand_" + side)
                ik_err.append((want.translation - got.translation).length)
                rot_err.append(math.degrees(want.to_quaternion().rotation_difference(got.to_quaternion()).angle))
        sword.matrix_world = pb_world("hand_r") @ sword_off
        shield.matrix_world = pb_world("hand_l") @ shield_off
        hf = pb_world("Head") @ rest_offset("Head", Matrix.Identity(4))
        helmet.matrix_world = hf
        belt.matrix_world = pb_world("pelvis") @ rest_offset("pelvis", Matrix.Identity(4))

    os.makedirs(out, exist_ok=True)
    report = []
    for anim in anims:
        aname, nfr, aligned, opts, mode = ANIMS[anim]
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
            for i in range(nfr):
                if frames_only is not None and i not in frames_only:
                    continue
                tt = i / (nfr - 1) if opts.get("once") else i / nfr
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
                    # the body falls backwards and would leave the cell: slide the whole figure forward
                    # (smoothly, while it falls) so the lying body ends up centred
                    th = math.radians(DIRS[d])
                    k = tt * tt * (3 - 2 * tt) * 0.70
                    arm.location = (math.sin(th) * k, -math.cos(th) * k, 0)
                place(mode)
                bpy.context.view_layer.update()
                V.set_mask(objs, 0, toon, mask)
                sc.render.filepath = f"{out}/_raw.png"
                bpy.ops.render.render(write_still=True)
                im = Image.open(f"{out}/_raw.png").convert("RGBA")
                final = style.downscale(style.outline(im, 2), SS)
                final.save(f"{out}/{anim}_{d}_{i:02d}.png")
                if i == 0 and d == "se":
                    V.set_mask(objs, 1, toon, mask)
                    sc.render.filepath = f"{out}/_mask.png"
                    bpy.ops.render.render(write_still=True)
                    mk_ = style.downscale(Image.open(f"{out}/_mask.png").convert("RGB"), SS)
                    team, band, leaked = style.team_check(final, mk_)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team} band_px={band} leaked={leaked} ground_gap={gap} height_workers={style.height_in_workers(final, FIG_PX):.2f}")
                    V.set_mask(objs, 0, toon, mask)
    if ik_err:
        report.append(f"IK hands: position error mean {sum(ik_err) / len(ik_err) * 100:.1f} cm, max {max(ik_err) * 100:.1f} cm; orientation error mean {sum(rot_err) / len(rot_err):.1f} deg, max {max(rot_err):.1f} deg")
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
