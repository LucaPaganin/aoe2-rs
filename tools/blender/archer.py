"""Archer prototype: same CC0 body and skeleton as the villager, the footman and the pikeman, our own
hood, tunic, quiver and long bow held and drawn with BOTH hands, free mocap (Quaternius).

Run with the bpy venv (see docs/sprite-archer.md):

    python tools/blender/archer.py render [--out DIR] [--dirs s,se,...] [--anims walk,shoot,death]
                                          [--samples N] [--frames 0,3]

What is made here: tunic (team colour), linen sleeves, leather bracer and gloves, leggings, boots, hood
with a tail, belt, quiver with fletched arrows, a 1.5 m bow whose limbs bend with the draw, the string
(rebuilt every frame so it always runs from tip to nock) and the arrow.

Motion: `Walk_Formal_Loop` and `Death01` as they are. There is no free bow clip, so the shot is authored:
the legs are a frozen `Idle_Loop` stance turned side-on to the target, the head is turned to look along
the arrow, and BOTH hands are posed by IK on key positions (release, follow-through, lower the bow,
reach into the quiver, nock, raise and draw, full draw). Frame 0 is the release (the client plays the
strip from the moment the sim fires, over the attack cooldown, so the last frame is the full draw that
waits for the next shot).
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import villager as V  # noqa: E402  (shared helpers: rig loading, primitives, cel material, scene)

CELL, SS, FIG_PX = V.CELL, V.SS, V.FIG_PX
DIRS = V.DIRS

# animation -> (source action, frames, aligned to passing pose, options, hold mode)
ANIMS = {
    "walk": ("Rig|Rig|Walk_Formal_Loop", 4, True, {}, "carry"),
    "shoot": ("Rig|Rig|Idle_Loop", 8, False, {"freeze": True, "shoot": True}, "shoot"),
    "death": ("Rig|Rig|Death01", 6, False, {"once": True, "range": (0.25, 0.6)}, "none"),
}

SKIN, TEAM = V.SKIN, V.TEAM
LEGGING = (0.40, 0.35, 0.23)
BOOT = (0.20, 0.14, 0.10)
LINEN = (0.80, 0.72, 0.58)
LEATHER = (0.40, 0.27, 0.15)
HOOD = (0.34, 0.42, 0.22)  # forest green, far from the team hues
STEEL, EDGE = (0.70, 0.69, 0.67), (0.96, 0.95, 0.92)
WOOD, BELT = (0.62, 0.45, 0.25), V.BELT
YEW = (0.55, 0.36, 0.17)  # bow wood, a little redder than the shafts
STRING = (0.93, 0.90, 0.80)

H_BOW = 0.75  # half length of the bow: 1.5 m
BRACE = 0.14  # distance grip -> string at rest
DRAW_MAX = 0.66  # distance grip -> nock at full draw
YAW_OFF = 80.0  # the figure is turned this far from the target (side-on); the head does the rest
POSTURE = -10.0
# bow carried in the left hand at the ready, rest-pose world coordinates (left of the body is +x, front is -y)
CARRY_GRIP, CARRY_AXIS = (0.20, -0.26, 0.98), (0.0, -0.42, 0.91)

# One key per frame of the shot: bow hand B, draw hand H, expressed from the figure (see `keys`).
# (bow hand lowered, forward, bow pitch in degrees or None = follow the arrow, draw distance or None)
FRAMES = 8


def srgb(c):
    return V.srgb(c)


def colour_body(body, arm):
    """Team tunic to the upper thigh with short sleeves, linen forearms, leather bracer (left) and gloves,
    leggings, boots; the head is the hood's colour except for the face."""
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
            return "skin" if (co.y < hy - 0.035 and co.z < htop - 0.06) else "hood"
        if d == "neck_01":
            return "linen"
        if d.startswith(("hand", "index", "middle", "ring", "pinky", "thumb")):
            return "leather"  # gloves
        if d.startswith("lowerarm"):
            return "leather" if d.endswith("_l") else "linen"  # bracer on the bow arm
        if d.startswith(("upperarm", "clavicle")):
            return "tunic"
        if d.startswith(("foot", "ball")):
            return "boot"
        if d.startswith("calf"):
            return "boot" if co.z < 0.42 else "legging"
        if d.startswith("thigh"):
            return "tunic" if co.z > 0.72 else "legging"
        if d.startswith(("pelvis", "spine", "root")):
            return "tunic" if co.z > 0.72 else "legging"
        return "legging"

    reg = [region(i) for i in range(len(dom))]
    pal = {"skin": SKIN, "hood": HOOD, "tunic": TEAM, "linen": LINEN, "leather": LEATHER, "legging": LEGGING, "boot": BOOT}
    col = me.color_attributes.new("Col", "FLOAT_COLOR", "CORNER")
    data = []
    for p in me.polygons:
        rs = [reg[v] for v in p.vertices]
        r = max(set(rs), key=rs.count)
        data += [*srgb(pal[r]), 1.0 if r == "tunic" else 0.0] * p.loop_total
    col.data.foreach_set("color", data)
    return htop, hy


def vane_parts(z0, z1, w, n=3, col=EDGE):
    parts = []
    for k in range(n):
        a = 2 * math.pi * k / n + 0.5
        c, s = math.cos(a), math.sin(a)
        v = [(0, 0, z0), (0, 0, z1), (w * c, w * s, z1), (w * c, w * s, z0 + 0.012)]
        parts.append((v, [[0, 1, 2, 3], [3, 2, 1, 0]], col, False))
    return parts


def make_arrow():
    """Local frame: nock at the origin, shaft along +Z, 0.78 m long with steel head and three vanes."""
    parts = V.cyl((0, 0, 0.375), (0, 0, 1), 0.0085, 0.75, segs=6, side=WOOD, cap=WOOD)
    parts += V.cyl((0, 0, 0.765), (0, 0, 1), 0.0175, 0.075, segs=6, side=STEEL, cap=STEEL, r2=0.002)
    parts += vane_parts(0.02, 0.17, 0.034)
    return V.mesh_from("arrow", parts)


def bow_parts(draw_back):
    """Local frame: grip at the origin, long axis +Z, the belly faces -Y (towards the archer) and the
    limbs bend back by `draw_back` more than at rest. Returns the parts and the tip y."""
    tip = -BRACE - draw_back
    parts = []
    n = 14
    pts = [(0.0, tip * (z / H_BOW) ** 2, z) for z in [H_BOW * (2 * i / n - 1) for i in range(n + 1)]]
    for (a, b) in zip(pts, pts[1:]):
        mid = tuple((a[i] + b[i]) / 2 for i in range(3))
        ax = tuple(b[i] - a[i] for i in range(3))
        ln = math.sqrt(sum(c * c for c in ax))
        rr = lambda p: 0.019 - 0.011 * abs(p[2]) / H_BOW
        parts += V.cyl(mid, ax, rr(a), ln * 1.04, segs=6, side=YEW, cap=YEW, r2=rr(b))
    parts += V.cyl((0, 0, 0), (0, 0, 1), 0.026, 0.15, segs=8, side=LEATHER, cap=LEATHER)  # grip wrap
    parts += V.cyl((0, tip - 0.005, H_BOW), (0, 0, 1), 0.012, 0.025, segs=6, side=EDGE, cap=EDGE)  # horn nocks
    parts += V.cyl((0, tip - 0.005, -H_BOW), (0, 0, 1), 0.012, 0.025, segs=6, side=EDGE, cap=EDGE)
    return parts, tip


def string_parts(tip, nock):
    """Thin string from tip to nock to tip, in bow coordinates."""
    up, dn = (0.0, tip - 0.005, H_BOW), (0.0, tip - 0.005, -H_BOW)
    parts = []
    for a, b in ((up, nock), (nock, dn)):
        mid = tuple((a[i] + b[i]) / 2 for i in range(3))
        ax = tuple(b[i] - a[i] for i in range(3))
        ln = math.sqrt(sum(c * c for c in ax))
        parts += V.cyl(mid, ax, 0.0055, ln, segs=4, side=STRING, cap=STRING)
    return parts


def make_quiver(bpy_back_y, zc):
    """Leather quiver on the back (rest coordinates, right of the body is -x), arrows sticking out."""
    from mathutils import Vector

    ax = Vector((-0.20, 0.10, 1.0)).normalized()
    c = Vector((-0.06, bpy_back_y + 0.075, zc - 0.03))
    parts = V.cyl(c, ax, 0.062, 0.44, segs=10, side=LEATHER, cap=(0.16, 0.10, 0.06), r2=0.056)
    parts += V.cyl(c + ax * 0.21, ax, 0.066, 0.045, segs=10, side=BELT, cap=BELT)  # rim
    top = c + ax * 0.22
    t = ax.cross(Vector((0, 1, 0))).normalized()
    u = ax.cross(t).normalized()
    for k, (dx, dy, ln) in enumerate(((-0.02, 0.0, 0.26), (0.025, 0.015, 0.22), (0.0, -0.025, 0.30), (-0.03, -0.02, 0.19))):
        base = top + t * dx + u * dy
        d = (ax + t * dx * 1.5 + u * dy * 1.5).normalized()
        centre = base + d * (ln / 2 - 0.05)
        parts += V.cyl(centre, d, 0.0075, ln, segs=5, side=WOOD, cap=WOOD)
        tipc = base + d * (ln - 0.05)
        for vp in vane_parts(0, 0, 0):
            pass
        # three small vanes at the nock end
        for j in range(3):
            a = 2 * math.pi * j / 3 + k
            side = t * math.cos(a) + u * math.sin(a)
            z0, z1 = base + d * (ln - 0.16), base + d * (ln - 0.02)
            v = [tuple(z0), tuple(z1), tuple(z1 + side * 0.03), tuple(z0 + d * 0.012 + side * 0.03)]
            parts.append((v, [[0, 1, 2, 3], [3, 2, 1, 0]], EDGE, False))
    return V.mesh_from("quiver", parts), (c + ax * 0.22)


def make_hood(htop, hy, hx):
    """Hood: a shell around the head, open at the face, with a point drooping behind."""
    from mathutils import Vector

    c = (hx, hy + 0.03, htop - 0.095)
    shell = V.ellipsoid(c, (0.118, 0.125, 0.128), segs=14, rings=8, col=HOOD)
    parts = []
    for v, f, col, team in shell:
        keep = []
        for face in f:
            cy = sum(v[i][1] for i in face) / len(face)
            cz = sum(v[i][2] for i in face) / len(face)
            if cy < hy - 0.035 and cz < htop - 0.045:
                continue  # the face opening
            keep.append(face)
        parts.append((v, keep, col, team))
    parts += V.cyl((hx, hy + 0.15, htop - 0.13), (0, 0.55, -0.40), 0.065, 0.20, segs=8, side=HOOD, cap=HOOD, r2=0.004)
    return V.mesh_from("hood", parts)


def main(argv):
    out = "/tmp/archer"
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

    arm, body = V.load_rig(False, extra=("Rig|Rig|Death01",))
    htop, hy = colour_body(body, arm)
    near = [v.co for v in body.data.vertices if v.co.z > htop - 0.1]
    hx = sum(c.x for c in near) / max(1, len(near))
    arm.rotation_mode = "XYZ"
    bones = arm.data.bones
    zc = bones["spine_03"].head_local.z
    back_y = max(v.co.y for v in body.data.vertices if abs(v.co.z - zc) < 0.05 and abs(v.co.x) < 0.12)
    hood = make_hood(htop, hy, hx)
    belt = V.make_belt(arm, body)
    quiver, quiver_top_rest = make_quiver(back_y, zc)
    b0, _ = bow_parts(0.0)
    bow = V.mesh_from("bow", b0)
    string = V.mesh_from("string", string_parts(-BRACE, (0.0, -BRACE, 0.0)))
    arrow = make_arrow()
    static = [body, hood, belt, quiver]
    dyn = {"bow": bow, "string": string, "arrow": arrow}
    toon, mask = V.make_materials(static + list(dyn.values()))
    sc = V.setup_scene(samples)

    def objs():
        return static + list(dyn.values())

    def rebuild(key, name, parts):
        old = dyn[key]
        me = old.data
        bpy.data.objects.remove(old, do_unlink=True)
        bpy.data.meshes.remove(me)
        o = V.mesh_from(name, parts)
        o.data.materials.append(toon)
        dyn[key] = o
        return o

    def rest_offset(bone, world):
        return bones[bone].matrix_local.inverted() @ world

    def pb_world(name):
        return arm.matrix_world @ arm.pose.bones[name].matrix

    def basis(x, y, z):
        return Matrix((x, y, z)).transposed().to_4x4()

    def grip_frame(side):
        h = bones[f"hand_{side}"].head_local
        gp = h.lerp(bones[f"middle_01_{side}"].head_local, 0.5)
        kn = (bones[f"index_01_{side}"].head_local - bones[f"pinky_01_{side}"].head_local).normalized()
        n = (bones[f"index_01_{side}"].head_local - h).cross(bones[f"pinky_01_{side}"].head_local - h).normalized()
        if n.z < 0:  # T-pose, palms down: the back of the hand points up
            n = -n
        n = (n - kn * n.dot(kn)).normalized()
        return gp, kn, n

    offs = {}
    for side in ("r", "l"):
        gp, kn, n = grip_frame(side)
        offs[side] = rest_offset(f"hand_{side}", Matrix.Translation(gp) @ basis(n.cross(kn), n, kn))

    # bow frame (X right of the aim, Y along the arrow, Z up) -> hand grip frame of the BOW hand: x=Y, y=-X, z=Z
    M_L = Matrix(((0, -1, 0), (1, 0, 0), (0, 0, 1))).to_4x4()
    # draw hand: palm to the face, back of the hand out; string runs along the knuckle line (up): x=-Y, y=X, z=Z
    M_R = Matrix(((0, 1, 0), (-1, 0, 0), (0, 0, 1))).to_4x4()
    # (columns are the hand axes written in bow coordinates)
    M_L = Matrix(((0, -1, 0), (1, 0, 0), (0, 0, 1)))  # rows: x_h=(0,1,0)? built below as columns
    M_L = Matrix(((0, 1, 0), (-1, 0, 0), (0, 0, 1))).transposed().to_4x4().transposed().transposed()
    # explicit columns, no transposing games:
    def cols(cx, cy, cz):
        m = Matrix.Identity(4)
        for i, c in enumerate((cx, cy, cz)):
            for r in range(3):
                m[r][i] = c[r]
        return m

    M_L = cols((0, 1, 0), (-1, 0, 0), (0, 0, 1))
    M_R = cols((0, -1, 0), (1, 0, 0), (0, 0, 1))

    mk = lambda nm, par=None: (lambda o: (bpy.context.collection.objects.link(o), setattr(o, "parent", par), o)[2])(bpy.data.objects.new(nm, None))
    iks, crs = {}, {}
    for side, hand, up, sx_ in (("r", "hand_r", "upperarm_r", -1.0), ("l", "hand_l", "upperarm_l", 1.0)):
        tgt, pole = mk(f"ik_t_{side}"), mk(f"ik_p_{side}", arm)
        pole.location = bones[up].head_local + Vector((0.30 * sx_, 0.25, -0.50))
        c = arm.pose.bones[hand].constraints.new("IK")
        c.target, c.pole_target = tgt, pole
        c.pole_angle = math.radians(-90.0)
        c.chain_count, c.iterations = 3, 500
        c.use_tail = False
        c.use_rotation = False
        c.use_stretch = False
        cr = arm.pose.bones[hand].constraints.new("COPY_ROTATION")
        cr.target = tgt
        cr.target_space = cr.owner_space = "WORLD"
        crs[side] = cr
        iks[side] = (c, tgt)
    last_pole = {"r": -90.0, "l": -90.0}

    def solve(side, target, high=False):
        """IK one arm on `target` (hand-bone matrix); elbow side chosen per frame (first candidate that
        reaches, or, with `high`, the reaching one with the highest elbow)."""
        c, tgt = iks[side]
        tgt.matrix_world = target
        cands = [last_pole[side]] + [a for a in (-90.0, -45.0, -135.0, 0.0, 180.0, 45.0, 90.0, -180.0) if a != last_pole[side]]
        best, good = None, []
        for pa in cands:
            c.pole_angle = math.radians(pa)
            bpy.context.view_layer.update()
            got = pb_world(f"hand_{side}")
            err = (target.translation - got.translation).length + 0.15 * target.to_quaternion().rotation_difference(got.to_quaternion()).angle
            if best is None or err < best[0]:
                best = (err, pa)
            if err < 0.03:
                good.append((pb_world(f"lowerarm_{side}").translation.z, pa))
                if not high:
                    break
        pa = max(good)[1] if (high and good) else best[1]
        last_pole[side] = pa
        c.pole_angle = math.radians(pa)
        bpy.context.view_layer.update()

    stats = {"r": [], "l": [], "head": []}
    cur = ["walk"]

    def bow_world(origin, y_dir, up=Vector((0, 0, 1))):
        """Bow frame from the grip point and the direction of the arrow (bow Y); X stays horizontal."""
        y = Vector(y_dir).normalized()
        x = y.cross(up).normalized()  # right of the aim
        z = x.cross(y)
        # right-handed: x = y x z?  bow: X right, Y forward, Z up  =>  X = Y x Z
        x = y.cross(z).normalized()
        return Matrix.Translation(origin) @ basis(x, y, z)

    def set_bow(Bw, nock_world):
        """Rebuild bow and string for the given bow frame and nock position (None = string at rest)."""
        if nock_world is None:
            back, nock_b = 0.0, None
        else:
            nb = Bw.inverted() @ nock_world
            dist = max(BRACE, -nb.y)
            back = max(0.0, (dist - BRACE) / (DRAW_MAX - BRACE)) * 0.16
            nock_b = (0.0, -dist, 0.0)
        parts, tip = bow_parts(back)
        rebuild("bow", "bow", parts)
        rebuild("string", "string", string_parts(tip, nock_b if nock_b else (0.0, tip - 0.005, 0.0)))
        dyn["bow"].matrix_world = Bw
        dyn["string"].matrix_world = Bw

    def head_centre():
        return pb_world("Head") @ rest_offset("Head", Matrix.Translation((hx, hy, htop - 0.10))).translation if False else (pb_world("Head") @ rest_offset("Head", Matrix.Translation((hx, hy, htop - 0.10)))).translation

    def turn_head(target_yaw):
        """Spine/shoulders/neck/head back to rest, then the head twisted until it looks along target_yaw."""
        for bn in ("spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r", "neck_01", "Head"):
            pbn = arm.pose.bones[bn]
            pbn.rotation_mode = "QUATERNION"
            pbn.rotation_quaternion = Quaternion((1, 0, 0, 0))
        bpy.context.view_layer.update()

        def face_yaw():
            f = arm.matrix_world.to_3x3() @ pb_world("Head").to_3x3() @ bones["Head"].matrix_local.to_3x3().inverted() @ Vector((0, -1, 0)) if False else (
                (pb_world("Head").to_3x3() @ bones["Head"].matrix_local.to_3x3().inverted()) @ Vector((0, -1, 0))
            )
            return math.atan2(f.y, f.x)

        for _ in range(3):
            err = (target_yaw - face_yaw() + math.pi) % (2 * math.pi) - math.pi
            for bn, k in (("neck_01", 0.4), ("Head", 0.6)):
                pivot = pb_world(bn).translation
                rot = Matrix.Translation(pivot) @ Matrix.Rotation(err * k, 4, "Z") @ Matrix.Translation(-pivot)
                arm.pose.bones[bn].matrix = arm.matrix_world.inverted() @ rot @ pb_world(bn)
                bpy.context.view_layer.update()

    lying = {}

    def lying_at(d, f0, span):
        if d not in lying:
            sc.frame_set(int(f0 + span), subframe=(f0 + span) % 1)
            th = math.radians(DIRS[d])
            arm.location = (math.sin(th) * 0.74, -math.cos(th) * 0.74, 0)
            bpy.context.view_layer.update()
            lying[d] = pb_world("pelvis").translation.copy()
        return lying[d]

    def place(mode, fr, psi, measure, drop=None, phase=0.0):
        for c, _ in iks.values():
            c.influence = 0.0
        for cr in crs.values():
            cr.influence = 0.0
        phi = arm.rotation_euler.z
        quiver.matrix_world = pb_world("spine_03") @ rest_offset("spine_03", Matrix.Identity(4))
        s3 = bones["spine_03"].head_local
        if mode == "carry":
            chest = pb_world("spine_03").translation
            z_ = Vector(CARRY_AXIS).normalized()
            x_ = Vector((-1, 0, 0))
            y_ = z_.cross(x_)
            Bw = Matrix.Translation(chest + Matrix.Rotation(phi, 3, "Z") @ (Vector(CARRY_GRIP) - s3)) @ Matrix.Rotation(phi, 4, "Z") @ basis(x_, y_, z_)
            for c, _ in iks.values():
                pass
            iks["l"][0].influence = crs["l"].influence = 1.0
            solve("l", Bw @ M_L @ offs["l"].inverted())
            set_bow(Bw, None)
            dyn["arrow"].hide_render = True
            stats["l"].append((cur[0], (Bw @ M_L).translation.copy(), (pb_world("hand_l") @ offs["l"]).translation.copy()))
        elif mode == "shoot":
            A = Vector((math.sin(psi), -math.cos(psi), 0.0))
            Up = Vector((0, 0, 1))
            R = A.cross(Up)
            sl, sr = pb_world("upperarm_l").translation, pb_world("upperarm_r").translation
            hc = head_centre()
            C = hc + R * 0.085 + Up * (-0.085)  # corner of the mouth, string hand at full draw
            Bf = sl + A * 0.56 + Up * 0.06 + R * 0.02
            q_top = quiver.matrix_world @ quiver_top_rest
            dC = C - Bf  # arrow line at full draw, from the bow hand back to the face
            # per frame: bow hand, draw hand (None = from the draw distance), arrow pitch handled below
            keys = [
                # 0 release: draw hand flung back past the ear, string straight, no arrow
                (Bf, C - A * 0.15 + R * 0.05 - Up * 0.01, False),
                # 1 follow-through
                (Bf + Up * (-0.03), C - A * 0.25 + R * 0.07 - Up * 0.07, False),
                # 2 lower the bow, draw hand drops towards the shoulder
                (sl + A * 0.40 + Up * (-0.17) + R * 0.03, sr + Up * (-0.10) + R * 0.12 + A * 0.02, False),
                # 3 the draw hand reaches into the quiver
                (sl + A * 0.40 + Up * (-0.15) + R * 0.03, q_top + Up * 0.0, False),
                # 4 nock: arrow on the string, bow coming up
                (sl + A * 0.50 + Up * (-0.04) + R * 0.02, None, True),
                # 5-7 raise and draw
                (Bf + Up * (-0.02), None, True),
                (Bf, None, True),
                (Bf, None, True),
            ]
            draw_s = {4: 0.30, 5: 0.58, 6: 0.86, 7: 1.0}
            B, H, nocked = keys[fr]
            if H is None:
                H = B + (dC.normalized() * dC.length) * draw_s[fr] * -1 * -1  # placeholder replaced below
                H = B - dC.normalized() * 0 + (C - Bf) * draw_s[fr]
                if fr == 4:
                    H = B + (C - Bf).normalized() * (0.20 + 0.0)
            # arrow axis = from the nock (H) through the bow hand
            axis = (B - H).normalized() if nocked else Vector((A.x, A.y, -0.08)).normalized() if fr < 2 else Vector((A.x, A.y, -0.5)).normalized()
            Bw = bow_world(B, axis)
            iks["l"][0].influence = crs["l"].influence = 1.0
            iks["r"][0].influence = crs["r"].influence = 1.0
            solve("l", Bw @ M_L @ offs["l"].inverted())
            Gr = Matrix.Translation(H) @ (Bw.to_3x3().to_4x4() @ M_R)
            solve("r", Gr @ offs["r"].inverted(), high=(fr >= 4))
            gotl = (pb_world("hand_l") @ offs["l"]).translation
            gotr = (pb_world("hand_r") @ offs["r"]).translation
            stats["l"].append((cur[0], B.copy(), gotl.copy()))
            stats["r"].append((cur[0], H.copy(), gotr.copy()))
            set_bow(Bw, gotr if nocked else None)
            if nocked:
                dyn["arrow"].hide_render = False
                dyn["arrow"].matrix_world = Matrix.Translation(gotr) @ basis(*(lambda z, x: (x, z.cross(x), z))(axis.normalized(), Bw.to_3x3() @ Vector((1, 0, 0))))
            else:
                dyn["arrow"].hide_render = True
        elif mode == "none":
            dyn["arrow"].hide_render = True
            Bw = pb_world("hand_l") @ offs["l"] @ M_L.inverted()
            set_bow(Bw, None)
            if drop is not None:
                held = dyn["bow"].matrix_world.copy()
                fwd = Vector((math.sin(psi), -math.cos(psi), 0))
                right = Vector((-math.cos(psi), -math.sin(psi), 0))
                zl = (fwd * -1 + right * 0.2).normalized()
                lie = Matrix.Translation(drop + right * 0.40 + fwd * -0.30 + Vector((0, 0, 0.03))) @ basis(Vector((0, 0, 1)), zl.cross(Vector((0, 0, 1))), zl)
                k = max(0.0, min(1.0, (phase - 0.30) / 0.45))
                k = k * k * (3 - 2 * k)
                q = held.to_quaternion().slerp(lie.to_quaternion(), k)
                mw = Matrix.Translation(held.translation.lerp(lie.translation, k)) @ q.to_matrix().to_4x4()
                dyn["bow"].matrix_world = mw
                dyn["string"].matrix_world = mw
        hood.matrix_world = pb_world("Head") @ rest_offset("Head", Matrix.Identity(4))
        belt.matrix_world = pb_world("pelvis") @ rest_offset("pelvis", Matrix.Identity(4))

    os.makedirs(out, exist_ok=True)
    report, margins = [], []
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
            psi = math.radians(DIRS[d])
            arm.rotation_euler = Euler((0, 0, psi - (math.radians(YAW_OFF) if opts.get("shoot") else 0.0)))
            bpy.context.view_layer.update()
            drop_info = lying_at(d, f0, span) if opts.get("once") else None
            for i in range(nfr):
                if frames_only is not None and i not in frames_only:
                    continue
                phase = i / (nfr - 1) if opts.get("once") else i / nfr
                tt = phase
                f = f0 if opts.get("freeze") else f0 + span * tt
                arm.animation_data.action = act
                if act.slots:
                    arm.animation_data.action_slot = act.slots[0]
                sc.frame_set(int(f), subframe=f - int(f))
                bpy.context.view_layer.update()
                # the pose is now sampled; unlink the clip so that the render does not re-evaluate it
                # over the poses edited below (head turn, posture)
                arm.animation_data.action = None
                if anim == "walk" and POSTURE:
                    for bn in ("spine_01", "spine_02", "spine_03"):
                        pbn = arm.pose.bones[bn]
                        pbn.rotation_mode = "QUATERNION"
                        pbn.rotation_quaternion = pbn.rotation_quaternion @ Quaternion((1, 0, 0), math.radians(POSTURE / 3))
                    bpy.context.view_layer.update()
                if opts.get("once"):
                    k = tt * tt * (3 - 2 * tt) * 0.74
                    arm.location = (math.sin(psi) * k, -math.cos(psi) * k, 0)
                bpy.context.view_layer.update()
                if opts.get("shoot"):
                    # shift the figure back so the extended bow arm and the bow stay inside the cell
                    arm.location = (-math.sin(psi) * 0.30, math.cos(psi) * 0.30, 0)
                    bpy.context.view_layer.update()
                    turn_head(math.atan2(-math.cos(psi), math.sin(psi)))
                place(mode, i, psi, measure=False, drop=drop_info, phase=phase)
                if os.environ.get('ARCH_DEBUG') and opts.get('shoot'):
                    print('DBG', d, i, 'head', tuple(round(c, 2) for c in head_centre()), 'hand_r', tuple(round(c, 2) for c in (pb_world('hand_r') @ offs['r']).translation), 'sh_r', tuple(round(c, 2) for c in pb_world('upperarm_r').translation), 'target', round(math.degrees(math.atan2(-math.cos(psi), math.sin(psi)))), 'face', round(math.degrees(math.atan2(*(lambda f: (f.y, f.x))((pb_world('Head').to_3x3() @ bones['Head'].matrix_local.to_3x3().inverted()) @ Vector((0, -1, 0)))))))
                bpy.context.view_layer.update()
                V.set_mask(objs(), 0, toon, mask)
                sc.render.filepath = f"{out}/_raw.png"
                bpy.ops.render.render(write_still=True)
                im = Image.open(f"{out}/_raw.png").convert("RGBA")
                final = style.downscale(style.outline(im, 2), SS)
                final.save(f"{out}/{anim}_{d}_{i:02d}.png")
                bb = final.getchannel("A").getbbox()
                if bb:
                    margins.append((min(bb[0], bb[1], CELL - bb[2]), f"{anim}_{d}_{i:02d}"))
                if i == (nfr - 1 if opts.get("shoot") else 0) and d == "se":
                    V.set_mask(objs(), 1, toon, mask)
                    sc.render.filepath = f"{out}/_mask.png"
                    bpy.ops.render.render(write_still=True)
                    mk_ = style.downscale(Image.open(f"{out}/_mask.png").convert("RGB"), SS)
                    team, band, leaked = style.team_check(final, mk_)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team} band_px={band} leaked={leaked} ground_gap={gap} height_workers={style.height_in_workers(final, FIG_PX):.2f}")
                    V.set_mask(objs(), 0, toon, mask)
    for an in anims:
        for side, nm in (("r", "draw hand"), ("l", "bow hand")):
            e = [(p - q).length for a, p, q in stats[side] if a == an]
            if e:
                report.append(f"{an} {nm}: error to the wanted grip mean {sum(e) / len(e) * 100:.1f} cm, max {max(e) * 100:.1f} cm")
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
