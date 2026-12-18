"""Battering ram 3D, our own model (no source pack): a wheeled timber frame under a planked gable roof
with team-colour cloth, a log hung on chains and an iron ram's head. Everything is built here from
primitives (same helpers, cel material and outline as the other 3D units) and animated by moving
rigid parts: nothing is rigged, no clip is needed.

Run with the bpy venv (see docs/sprite-ram.md):

    python tools/blender/ram.py render [--out DIR] [--dirs s,se,...] [--anims walk,attack,idle,death]
                                       [--samples N] [--frames 0,3]

Cells are 320 px (siege uses the big cell, `sheets.rs::foot_y`), feet row 0.8 of the cell.

Animations (all rigid):
  walk   4 frames, the four spoked wheels turn a quarter turn (the spokes repeat every 90 deg, so 4 frames
         close the loop and `anim.rs::cycle_len` stays valid), the log sways on its chains;
  attack 6 frames, the log is a pendulum on two chains: drawn back, then thrown forward, frame 0 = the blow;
  idle   4 frames, the log sways a little (NOT shipped: the standing ram shows its walk frame 0, the big
         atlas page has no room for 20 more ram frames);
  death  6 frames, east view only: the roof splits and falls to both sides, the banners drop, the log breaks
         its chains and hits the ground, the front wheels splay and the frame sags.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import villager as V  # noqa: E402

V.CELL, V.FOOT_ROW = 320, 256  # big cell: the foot row is 0.8 of the cell
CELL, SS = V.CELL, V.SS
DIRS = V.DIRS

WOOD = (0.58, 0.38, 0.19)
WOOD_L = (0.66, 0.45, 0.24)
WOOD_D = (0.50, 0.32, 0.16)
DWOOD = (0.34, 0.22, 0.12)
IRON = (0.36, 0.38, 0.42)
STEEL = (0.74, 0.77, 0.82)
EDGE = (0.88, 0.90, 0.94)
LOG = (0.46, 0.30, 0.16)
CUTW = (0.80, 0.62, 0.38)
TEAM = V.TEAM

WHEEL_R, WHEEL_Z = 0.45, 0.47
WHEEL_X, WHEEL_Y = 0.84, 0.95
PIVOT_Z, LOG_Z, CHAIN_Y = 2.16, 0.95, (-0.7, 0.8)  # chain rail height, log rest height, chain attach points along the log
LOG_R = 0.23
AMP = 0.55  # pendulum swing, metres
ROOF_RIDGE, ROOF_EAVE_Z, ROOF_EAVE_X = 2.65, 2.13, 1.0
SLIDE = -0.45  # the whole group is moved by this (m, along the heading; negative = backward) to centre it in the cell


def team(parts):
    return [(v, f, c, True) for (v, f, c, _t) in parts]


def xf(parts, M):
    """Transform every vertex of `parts` by the 4x4 matrix M."""
    from mathutils import Vector

    return [([tuple(M @ Vector(p)) for p in v], f, c, t) for (v, f, c, t) in parts]


def prism(pts, y0, y1, col, is_team=False):
    """Polygon given as (x, z) points, extruded from y0 to y1 (a triangular gable board, for instance)."""
    n = len(pts)
    v = [(x, y0, z) for x, z in pts] + [(x, y1, z) for x, z in pts]
    f = [list(reversed(range(n))), [n + i for i in range(n)]]
    f += [[i, (i + 1) % n, n + (i + 1) % n, n + i] for i in range(n)]
    return [(v, f, col, is_team)]


def build_frame():
    """Chassis, posts, top plates, chain rail, gable boards (static parts of the body)."""
    from mathutils import Matrix

    p = []
    for sx in (-0.6, 0.6):
        p += V.box((sx, 0, 0.62), (0.20, 3.0, 0.20), DWOOD)  # long beams
    for y in (-1.3, -0.45, 0.45, 1.3):
        p += V.box((0, y, 0.62), (1.6, 0.16, 0.16), DWOOD)  # cross beams
    for y in (-WHEEL_Y, WHEEL_Y):
        p += V.cyl((0, y, WHEEL_Z), (1, 0, 0), 0.06, 2.0, segs=8, side=DWOOD, cap=DWOOD)  # axles
    for sx in (-0.62, 0.62):
        for y in (-1.35, 0.0, 1.35):
            p += V.box((sx, y, 1.38), (0.16, 0.16, 1.36), WOOD_D)  # posts
        p += V.box((sx, 0, 2.10), (0.18, 3.1, 0.14), DWOOD)  # top plates
        for y in (-1.05, 1.05):  # diagonal braces post -> plate
            for k in (-1, 1):
                p += xf(V.box((0, 0, 0), (0.10, 0.10, 0.62), WOOD), Matrix.Translation((sx, y + k * 0.22, 1.80)) @ Matrix.Rotation(k * math.radians(35), 4, "X"))
    for y in (-1.0, 1.0):
        p += V.box((0, y, 2.10), (1.28, 0.14, 0.14), DWOOD)  # cross plates carrying the rail
    p += V.box((0, 0, 2.22), (0.14, 2.4, 0.12), DWOOD)  # the chain rail
    p += V.cyl((0, -1.55, ROOF_RIDGE + 0.35), (0, 0, 1), 0.025, 0.7, segs=6, side=DWOOD, cap=DWOOD)  # pennon pole on the ridge
    pv = [(0.0, -1.55, ROOF_RIDGE + 0.70), (0.0, -1.55, ROOF_RIDGE + 0.42), (0.0, -1.55 + 0.50, ROOF_RIDGE + 0.56)]
    p += [(pv, [[0, 1, 2], [2, 1, 0]], TEAM, True)]
    # gable boards (front and back): a team-colour triangle, planked edge below it
    tri = [(-ROOF_EAVE_X * 0.92, ROOF_EAVE_Z), (ROOF_EAVE_X * 0.92, ROOF_EAVE_Z), (0, ROOF_RIDGE - 0.07)]
    sm = [(x * 0.55, (z - ROOF_EAVE_Z) * 0.55 + ROOF_EAVE_Z + 0.06) for x, z in tri]
    for y in (-1.74, 1.74):
        p += prism(tri, y - 0.03, y + 0.03, WOOD_L)
        p += prism(sm, y - 0.045, y + 0.045, TEAM, True)
    return V.mesh_from("frame", p)


def build_roof(sign):
    """One slope of the gable roof: two plank strips and a team-colour cloth between them."""
    from mathutils import Matrix

    s_len = math.hypot(ROOF_EAVE_X, ROOF_RIDGE - ROOF_EAVE_Z)
    ang = math.atan2(ROOF_RIDGE - ROOF_EAVE_Z, ROOF_EAVE_X)
    q = s_len / 6
    p = []
    for k, col in ((0, WOOD_L), (1, WOOD), (2, WOOD_D), (3, WOOD_L), (5, WOOD_D)):
        p += V.box((sign * (k + 0.5) * q, 0, 0), (q * 0.98, 3.5, 0.08), col)
    p += team(V.box((sign * 4.5 * q, 0, 0.012), (q * 0.96, 3.34, 0.10), TEAM))
    return V.mesh_from("roof", xf(p, Matrix.Translation((0, 0, ROOF_RIDGE - 0.05)) @ Matrix.Rotation(sign * ang, 4, "Y"))), Matrix.Translation((0, 0, ROOF_RIDGE - 0.05))


def build_banner(sign):
    return V.mesh_from("banner", team(V.box((sign * (ROOF_EAVE_X + 0.07), 0, ROOF_EAVE_Z - 0.28), (0.05, 2.3, 0.56), TEAM)) + V.box((sign * (ROOF_EAVE_X + 0.07), 0, ROOF_EAVE_Z - 0.55), (0.06, 2.3, 0.04), DWOOD))


def build_log():
    """Local frame: origin at the centre of the log, head toward -Y."""
    p = V.cyl((0, 0, 0), (0, 1, 0), LOG_R, 2.9, segs=12, side=LOG, cap=CUTW)
    for y in (-1.05, 0.15, 1.15):
        p += V.cyl((0, y, 0), (0, 1, 0), LOG_R + 0.03, 0.13, segs=12, side=IRON, cap=IRON)  # iron bands
    p += V.cyl((0, -1.62, 0), (0, 1, 0), 0.30, 0.34, segs=12, side=IRON, cap=IRON)  # collar
    p += V.cyl((0, -2.0, 0), (0, -1, 0), 0.30, 0.50, segs=12, side=STEEL, cap=STEEL, r2=0.12)  # head
    p += V.ellipsoid((0, -2.28, 0), (0.12, 0.16, 0.12), segs=10, rings=6, col=EDGE)  # tip
    for sx in (-1, 1):  # two horns
        p += V.cyl((sx * 0.30, -1.80, 0.10), (sx * 0.25, -1.0, 0.5), 0.05, 0.45, segs=6, side=STEEL, cap=EDGE, r2=0.01)
    for y in CHAIN_Y:  # eye bolts where the chains hang
        p += V.box((0, y, LOG_R + 0.02), (0.10, 0.10, 0.06), IRON)
    return V.mesh_from("log", p)


def build_wheel():
    """Axis along X, centred at the origin."""
    from mathutils import Matrix

    p = V.cyl((0, 0, 0), (1, 0, 0), WHEEL_R + 0.03, 0.17, segs=16, side=IRON, cap=IRON)  # iron tyre
    p += V.cyl((0, 0, 0), (1, 0, 0), WHEEL_R - 0.03, 0.21, segs=16, side=DWOOD, cap=WOOD_D)  # wooden felloe
    for sx in (-1, 1):
        for a in (0, 90):  # crossed planks = four spokes
            p += xf(V.box((sx * 0.115, 0, 0), (0.045, 0.10, 0.86), WOOD_L), Matrix.Rotation(math.radians(a), 4, "X"))
    p += V.cyl((0, 0, 0), (1, 0, 0), 0.12, 0.34, segs=8, side=IRON, cap=IRON)  # hub
    return V.mesh_from("wheel", p)


def chains_mesh(log_mat, body):
    """Two chains from the rail to the eye bolts on the log (rebuilt every frame: they swing with the log)."""
    from mathutils import Vector

    p = []
    for y in CHAIN_Y:
        a = body @ Vector((0, y, PIVOT_Z))
        b = log_mat @ Vector((0, y, LOG_R + 0.04))
        d = b - a
        p += V.cyl(tuple((a + b) / 2), tuple(d.normalized()), 0.028, d.length, segs=5, side=IRON, cap=IRON)
        p += V.cyl(tuple(a), (1, 0, 0), 0.05, 0.16, segs=6, side=IRON, cap=IRON)
    return V.mesh_from("chains", p)


ATTACK_P = [0.60, 0.25, -0.25, -0.60, -0.42, 0.0]  # log position along the heading (m); 0 = blow


ANIMS = {
    "walk": dict(n=4, dirs=None),
    "attack": dict(n=6, dirs=None),
    "idle": dict(n=4, dirs=None),
    "death": dict(n=6, dirs=["e"]),
}


def smooth(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def main(argv):
    out = "/tmp/ram"
    dirs, anims, samples = list(DIRS), ["walk", "attack", "death"], 12  # idle exists but is not shipped (atlas page budget)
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
    from mathutils import Euler, Matrix, Vector
    from PIL import Image

    import style

    bpy.ops.wm.read_factory_settings(use_empty=True)  # no default cube
    frame = build_frame()
    roofL, pivL = build_roof(-1)
    roofR, pivR = build_roof(1)
    banL, banR = build_banner(-1), build_banner(1)
    log = build_log()
    wheel0 = build_wheel()
    wheels = [wheel0] + [bpy.data.objects.new("wheel", wheel0.data) for _ in range(3)]
    for w in wheels[1:]:
        bpy.context.collection.objects.link(w)
    wpos = [(sx * WHEEL_X, sy * WHEEL_Y, WHEEL_Z) for sx in (-1, 1) for sy in (-1, 1)]  # (left/right, rear/front): -y is the front
    static = [frame, roofL, roofR, banL, banR, log] + wheels
    toon, mask = V.make_materials(static)
    sc = V.setup_scene(samples)
    chains = [None]

    os.makedirs(out, exist_ok=True)
    report, margins = [], []

    def place(M_root, anim, i, nfr):
        """Pose every rigid part for frame i of `anim`; returns the chain mesh."""
        T = Matrix.Translation
        R = lambda a, ax: Matrix.Rotation(math.radians(a), 4, ax)
        body = Matrix.Identity(4)  # sag/recoil of the frame (and everything carried on it)
        roofs = [Matrix.Identity(4), Matrix.Identity(4)]
        bans = [Matrix.Identity(4), Matrix.Identity(4)]
        whl = [Matrix.Identity(4)] * 4
        spin = 0.0
        p, lift, broken = 0.0, 0.0, 0.0
        if anim == "walk":
            spin = 90.0 * i / nfr
            p = 0.07 * math.sin(2 * math.pi * i / nfr)
            body = T((0, 0, 0.012 * abs(math.sin(math.pi * i / nfr * 2))))
        elif anim == "attack":
            p = ATTACK_P[i]
            body = T((0, 0.06 * max(0.0, p / 0.60), 0))  # the whole ram jolts back at the blow
        elif anim == "idle":
            p = 0.05 * math.sin(2 * math.pi * i / nfr)
        else:  # death
            e = smooth(i / (nfr - 1))
            broken = e
            body = T((0, -0.10 * e, -0.20 * e)) @ T((0, -1.35, 0.62)) @ R(7.0 * e, "X") @ T((0, 1.35, -0.62))  # front dips
            for k, sign in enumerate((-1, 1)):  # roof halves open like a book and sag
                roofs[k] = T((sign * 0.42 * e, 0, -0.55 * e)) @ T((0, 0, ROOF_RIDGE - 0.05)) @ R(sign * 38.0 * e, "Y") @ T((0, 0, -(ROOF_RIDGE - 0.05)))
                bans[k] = T((sign * 0.34 * e, 0.15 * e, -(ROOF_EAVE_Z - 0.55) * e)) @ T((sign * 1.07, 0, ROOF_EAVE_Z - 0.28)) @ R(-sign * 86.0 * e, "Y") @ T((-sign * 1.07, 0, -(ROOF_EAVE_Z - 0.28)))
            whl = [Matrix.Identity(4)] * 4
            for k, (wx, wy, wz) in enumerate(wpos):
                if wy < 0:  # front wheels splay outward and sink
                    sx = 1 if wx > 0 else -1
                    whl[k] = T((wx, wy, wz)) @ T((sx * 0.14 * e, 0, -0.07 * e)) @ R(-sx * 26.0 * e, "Y") @ T((-wx, -wy, -wz))
                else:
                    whl[k] = Matrix.Identity(4)
        # --- log: pendulum on the chains (forward = -Y); in death it drops to the ground instead
        if anim != "death":
            d = -p
            Lc = PIVOT_Z - (LOG_Z + LOG_R + 0.04)
            dz = -math.sqrt(max(Lc * Lc - d * d, 0.01)) + Lc
            log_m = body @ T((0, d, LOG_Z + dz))
        else:
            e = broken
            log_m = body @ T((0, -0.45 * e, LOG_Z - (LOG_Z - (LOG_R + 0.02)) * smooth(e * 1.3))) @ R(-6.0 * e, "X")
        frame.matrix_world = M_root @ body
        for o, M in ((roofL, roofs[0]), (roofR, roofs[1]), (banL, bans[0]), (banR, bans[1])):
            o.matrix_world = M_root @ body @ M
        log.matrix_world = M_root @ log_m
        for k, w in enumerate(wheels):
            wx, wy, wz = wpos[k]
            w.matrix_world = M_root @ body @ whl[k] @ T((wx, wy, wz)) @ R(spin, "X")
        if chains[0] is not None:
            me = chains[0].data
            bpy.data.objects.remove(chains[0], do_unlink=True)
            bpy.data.meshes.remove(me)
        chains[0] = chains_mesh(log_m, body)
        chains[0].data.materials.append(toon)
        chains[0].matrix_world = M_root
        chains[0].hide_render = anim == "death" and broken > 0.15

    for anim in anims:
        nfr = ANIMS[anim]["n"]
        for d in ANIMS[anim]["dirs"] or dirs:
            psi = math.radians(DIRS[d])
            M_root = Matrix.Translation((-math.sin(psi) * -SLIDE, math.cos(psi) * -SLIDE, 0)) @ Matrix.Rotation(psi, 4, "Z")
            for i in range(nfr):
                if frames_only is not None and i not in frames_only:
                    continue
                place(M_root, anim, i, nfr)
                bpy.context.view_layer.update()
                objs = static + [chains[0]]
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
                    team_px, band, leaked = style.team_check(final, mk_)
                    ok, gap = style.ground_contact(final, anim)
                    report.append(f"{anim}: team_px={team_px} band_px={band} leaked={leaked} ground_gap={gap}")
                    V.set_mask(objs, 0, toon, mask)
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
