"""Prototype: low-poly 3D soldier -> 8-direction sprite sheets (walk + attack).

Run headless (bpy from PyPI, Python 3.13):

    python tools/blender/soldier.py OUT_DIR [--samples 24] [--quick]

Everything is built from primitives in code: no external assets, no AI. The
rig is a real Blender armature; poses are computed analytically per frame
(see `pose`) so a new animation is one function, shared by every humanoid.

Conventions match docs/sprites.md: camera looks at the map from the south,
light from the top-left, 160x160 cells at 128 px/tile, figure 104 px tall,
feet on row 148, team colour is the keyed royal blue #3070D8.
"""

import math
import os
import sys


import bpy
import bmesh  # noqa: E402 (only importable after bpy)
from mathutils import Euler, Vector

CELL = 160
SS = 2  # supersampling factor, downscaled by tools/blender/pack.py
FIG_PX = 104
ELEV = 25  # camera elevation, degrees
FOOT_ROW = 148
# Facing -> yaw of the character. Camera looks along +Y, character at yaw 0
# faces -Y (towards the camera = "S").
DIRS = {"s": 0, "se": 45, "e": 90, "ne": 135, "n": 180, "nw": 225, "w": 270, "sw": 315}

TEAM = (0.188, 0.439, 0.847)  # #3070D8, recoloured per player by the game
STEEL = (0.62, 0.65, 0.70)
MAIL = (0.60, 0.62, 0.67)
LEATHER = (0.28, 0.16, 0.08)
SKIN = (0.80, 0.55, 0.42)
BLADE = (0.78, 0.80, 0.84)


def srgb(c):
    # Blender wants linear; the constants above are authored as sRGB.
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c)


_mats = {}


def mat(name, color, rough=0.7, metal=0.0):
    if name in _mats:
        return _mats[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*srgb(color), 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    _mats[name] = m
    return m


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    _mats.clear()


# ---------------------------------------------------------------- primitives


def finish(obj, material, name):
    obj.name = name
    obj.data.materials.append(material)
    bpy.ops.object.shade_flat()
    return obj


def box(name, size, loc, material, rot=(0, 0, 0)):
    bpy.ops.mesh.primitive_cube_add(size=1, location=loc, rotation=rot)
    o = bpy.context.object
    o.scale = size
    bpy.ops.object.transform_apply(scale=True)
    return finish(o, material, name)


def cyl(name, r, h, loc, material, rot=(0, 0, 0), verts=8, r2=None):
    if r2 is None:
        bpy.ops.mesh.primitive_cylinder_add(
            vertices=verts, radius=r, depth=h, location=loc, rotation=rot
        )
    else:
        bpy.ops.mesh.primitive_cone_add(
            vertices=verts, radius1=r, radius2=r2, depth=h, location=loc, rotation=rot
        )
    return finish(bpy.context.object, material, name)


def sphere(name, r, loc, material, scale=(1, 1, 1), seg=10, dome_below=None):
    bpy.ops.mesh.primitive_uv_sphere_add(
        segments=seg, ring_count=seg // 2 + 1, radius=r, location=loc
    )
    o = bpy.context.object
    if dome_below is not None:  # keep only the part above local z = dome_below
        bm = bmesh.new()
        bm.from_mesh(o.data)
        bmesh.ops.delete(bm, geom=[v for v in bm.verts if v.co.z < dome_below], context="VERTS")
        bm.to_mesh(o.data)
        bm.free()
    o.scale = scale
    bpy.ops.object.transform_apply(scale=True)
    return finish(o, material, name)


# ------------------------------------------------------------------- the rig

# bone name -> (parent, head, tail). Character faces -Y, +X is screen right.
# Heights are in metres; the figure is ~1.8 m with helmet.
BONES = {
    "hips": (None, (0, 0, 0.70), (0, 0, 0.78)),
    "spine": ("hips", (0, 0, 0.78), (0, 0, 1.22)),
    "head": ("spine", (0, 0, 1.22), (0, 0, 1.70)),
    # +X side: sword arm. -X side: shield arm.
    "arm_u.R": ("spine", (0.30, 0, 1.18), (0.33, 0, 0.92)),
    "arm_l.R": ("arm_u.R", (0.33, 0, 0.92), (0.33, 0, 0.68)),
    "arm_u.L": ("spine", (-0.30, 0, 1.18), (-0.33, 0, 0.92)),
    "arm_l.L": ("arm_u.L", (-0.33, 0, 0.92), (-0.33, 0, 0.68)),
    "leg_u.R": ("hips", (0.12, 0, 0.70), (0.12, 0, 0.39)),
    "leg_l.R": ("leg_u.R", (0.12, 0, 0.39), (0.12, 0, 0.08)),
    "leg_u.L": ("hips", (-0.12, 0, 0.70), (-0.12, 0, 0.39)),
    "leg_l.L": ("leg_u.L", (-0.12, 0, 0.39), (-0.12, 0, 0.08)),
}


def build_rig():
    bpy.ops.object.armature_add(enter_editmode=True, location=(0, 0, 0))
    arm_obj = bpy.context.object
    arm_obj.name = "Rig"
    arm = arm_obj.data
    for b in list(arm.edit_bones):
        arm.edit_bones.remove(b)
    for name, (parent, head, tail) in BONES.items():
        eb = arm.edit_bones.new(name)
        eb.head, eb.tail = head, tail
        eb.roll = 0
        if parent:
            eb.parent = arm.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    for pb in arm_obj.pose.bones:
        pb.rotation_mode = "XYZ"
    return arm_obj


def attach(obj, rig, bone):
    obj.parent = rig
    obj.parent_type = "BONE"
    obj.parent_bone = bone
    # Blender's bone parent matrix has its origin at the bone tail. With an
    # identity parent-inverse the child's world matrix is parentmat @ basis,
    # so parentmat = world @ basis^-1; storing its inverse leaves the part
    # exactly where it was modelled in the rest pose.
    obj.matrix_parent_inverse.identity()
    bpy.context.view_layer.update()
    parentmat = obj.matrix_world @ obj.matrix_basis.inverted()
    obj.matrix_parent_inverse = parentmat.inverted()


def build_soldier(rig):
    M = mat
    team = M("team", TEAM, 0.6)
    steel = M("steel", STEEL, 0.35, 0.6)
    mail = M("mail", MAIL, 0.5, 0.4)
    leather = M("leather", LEATHER, 0.8)
    skin = M("skin", SKIN, 0.7)
    blade = M("blade", BLADE, 0.25, 0.8)

    parts = []

    def add(obj, bone):
        parts.append((obj, bone))

    # legs: team-colour trousers, leather boots (short and sturdy: the
    # current art has a big head and chunky limbs, which reads at 26 px)
    for s_, sx in (("R", 0.12), ("L", -0.12)):
        add(cyl(f"thigh.{s_}", 0.10, 0.32, (sx, 0, 0.545), team, verts=7), f"leg_u.{s_}")
        add(cyl(f"shin.{s_}", 0.085, 0.30, (sx, 0, 0.23), team, verts=7), f"leg_l.{s_}")
        add(box(f"boot.{s_}", (0.17, 0.28, 0.17), (sx, -0.04, 0.085), leather), f"leg_l.{s_}")
    # pelvis + belt + tunic skirt
    add(cyl("skirt", 0.30, 0.22, (0, 0, 0.68), team, verts=8, r2=0.25), "hips")
    add(cyl("belt", 0.265, 0.07, (0, 0, 0.82), leather, verts=8), "hips")
    add(box("buckle", (0.08, 0.03, 0.07), (0, -0.265, 0.82), steel), "hips")
    # torso: chain mail
    add(cyl("torso", 0.26, 0.42, (0, 0, 1.03), mail, verts=8, r2=0.30), "spine")
    add(cyl("collar", 0.17, 0.06, (0, 0, 1.25), mail, verts=8), "spine")
    # head: skin face + steel helm with nose guard (big head, chibi-ish)
    add(sphere("head", 0.20, (0, 0, 1.45), skin, seg=8), "head")
    add(sphere("helm", 0.235, (0, 0.015, 1.50), steel, scale=(1, 1, 0.9), seg=10, dome_below=-0.02), "head")
    add(box("eye.R", (0.045, 0.03, 0.05), (0.075, -0.19, 1.43), M("dark", (0.08, 0.05, 0.04), 0.9)), "head")
    add(box("eye.L", (0.045, 0.03, 0.05), (-0.075, -0.19, 1.43), M("dark", (0.08, 0.05, 0.04), 0.9)), "head")
    add(box("nasal", (0.03, 0.04, 0.17), (0, -0.215, 1.45), steel), "head")
    add(cyl("helm_rim", 0.245, 0.05, (0, 0.015, 1.43), steel, verts=10), "head")
    # arms: mail sleeves, bare forearm
    for s_, sx in (("R", 0.33), ("L", -0.33)):
        add(cyl(f"arm_u.{s_}", 0.09, 0.28, (sx, 0, 1.05), team, verts=7), f"arm_u.{s_}")
        add(cyl(f"arm_l.{s_}", 0.07, 0.26, (sx, 0, 0.80), skin, verts=7), f"arm_l.{s_}")
        add(sphere(f"hand.{s_}", 0.075, (sx, 0, 0.67), skin, seg=6), f"arm_l.{s_}")
    # sword in the +X hand. Modelled pointing up and tipped forward by 45
    # degrees, so that the forearm's resting bend (about 45 degrees) leaves
    # it upright with a slight outward lean, as in the current sprite.
    hand = Vector((0.33, 0, 0.68))
    d_ = Vector((math.sin(math.radians(12)), -math.sin(math.radians(45)), math.cos(math.radians(45))))
    rot = (math.radians(45), math.radians(12), 0)
    add(cyl("grip", 0.02, 0.14, hand + d_ * 0.03, leather, rot=rot, verts=6), "arm_l.R")
    add(box("guard", (0.17, 0.03, 0.03), hand + d_ * 0.11, steel, rot=rot), "arm_l.R")
    add(box("blade", (0.05, 0.012, 0.62), hand + d_ * 0.43, blade, rot=rot), "arm_l.R")
    add(box("blade_tip", (0.03, 0.012, 0.10), hand + d_ * 0.79, blade, rot=rot), "arm_l.R")
    # round shield on the -X forearm, facing outward (-Y), team colour face
    add(cyl("shield", 0.31, 0.05, (-0.40, -0.12, 0.84), team, rot=(math.pi / 2, 0, 0), verts=14), "arm_l.L")
    add(cyl("shield_rim", 0.33, 0.04, (-0.40, -0.105, 0.84), steel, rot=(math.pi / 2, 0, 0), verts=14), "arm_l.L")
    add(sphere("boss", 0.08, (-0.40, -0.15, 0.84), steel, scale=(1, 0.5, 1), seg=8), "arm_l.L")

    bpy.context.view_layer.update()
    for obj, bone in parts:
        attach(obj, rig, bone)
    return [o for o, _ in parts]


# ----------------------------------------------------------------- animation


def smooth(x):
    return x * x * (3 - 2 * x)


def lerp(a, b, t):
    return a + (b - a) * t


def pose(rig, anim, t):
    """Set pose-bone rotations for animation `anim` at phase t in [0, 1)."""
    pb = rig.pose.bones
    for b in pb:
        b.rotation_euler = Euler((0, 0, 0))
        b.location = Vector((0, 0, 0))
    d = math.radians

    if anim == "walk":
        a = 2 * math.pi * t
        sw = math.sin(a)
        # Legs: thighs swing opposite; the knee bends only while the leg is
        # lifting (second half of its swing), feet stay planted otherwise.
        for s, ph in (("R", 0.0), ("L", math.pi)):
            x = math.sin(a + ph)
            lift = max(0.0, math.cos(a + ph))  # leg moving forward
            pb[f"leg_u.{s}"].rotation_euler.x = d(32) * x * -1
            pb[f"leg_l.{s}"].rotation_euler.x = d(48) * lift * lift * 1.0
        # Arms counter-swing; shield arm moves less (it carries a shield).
        pb["arm_u.R"].rotation_euler.x = d(26) * sw
        pb["arm_l.R"].rotation_euler.x = d(-45) + d(10) * sw
        pb["arm_u.L"].rotation_euler.x = d(-10) * sw
        pb["arm_l.L"].rotation_euler.x = d(-35)
        # Body bob twice per cycle, slight counter-twist of the torso.
        pb["hips"].location.z = 0.03 * abs(math.cos(a)) - 0.02
        pb["spine"].rotation_euler.z = d(6) * sw
        pb["head"].rotation_euler.z = d(-4) * sw
    elif anim == "attack":
        # anticipation (0-.3) -> strike (.3-.5) -> follow-through/recover.
        if t < 0.3:
            k = smooth(t / 0.3)
            up, fw = lerp(0, 150, k), lerp(0, -10, k)
            lean = lerp(0, -8, k)
            twist = lerp(0, 22, k)
        elif t < 0.5:
            k = ((t - 0.3) / 0.2) ** 0.6
            up, fw = lerp(150, 40, k), lerp(-10, -5, k)
            lean = lerp(-8, 14, k)
            twist = lerp(22, -26, k)
        else:
            k = smooth((t - 0.5) / 0.5)
            up, fw = lerp(40, 0, k), lerp(-5, 0, k)
            lean = lerp(14, 0, k)
            twist = lerp(-26, 0, k)
        pb["arm_u.R"].rotation_euler.x = d(-up)  # forward/up is negative X here
        pb["arm_l.R"].rotation_euler.x = d(-45 - 0.30 * up)
        pb["spine"].rotation_euler.x = d(lean)
        pb["spine"].rotation_euler.z = d(twist)
        pb["head"].rotation_euler.z = d(-twist * 0.6)
        # Shield arm comes up to guard, legs plant in a stance and shift.
        guard = math.sin(min(1, t * 2) * math.pi * 0.5)
        pb["arm_u.L"].rotation_euler.x = d(-12) * guard
        pb["arm_l.L"].rotation_euler.x = d(-35 - 8 * guard)
        step = smooth(min(1.0, t / 0.4)) * (1 - smooth(max(0.0, (t - 0.6) / 0.4)))
        pb["leg_u.R"].rotation_euler.x = d(-24) * step
        pb["leg_l.R"].rotation_euler.x = d(10) * step
        pb["leg_u.L"].rotation_euler.x = d(16) * step
        pb["leg_l.L"].rotation_euler.x = d(22) * step
        pb["hips"].location.y = -0.10 * lean / 14 * 0.5
        pb["hips"].location.z = -0.05 * step
    elif anim == "idle":
        a = 2 * math.pi * t
        pb["spine"].rotation_euler.x = d(1.5) * math.sin(a)
        pb["arm_l.R"].rotation_euler.x = d(-45)
        pb["arm_l.L"].rotation_euler.x = d(-35)
        pb["hips"].location.z = -0.01 * (1 - math.cos(a))
    bpy.context.view_layer.update()


# -------------------------------------------------------------- scene / render


def setup_scene(samples, ortho):
    sc = bpy.context.scene
    sc.render.engine = "CYCLES"
    sc.cycles.device = "CPU"
    sc.cycles.samples = samples
    sc.cycles.use_denoising = False
    sc.render.film_transparent = True
    sc.render.resolution_x = sc.render.resolution_y = CELL * SS
    sc.render.image_settings.file_format = "PNG"
    sc.render.image_settings.color_mode = "RGBA"
    sc.view_settings.view_transform = "Standard"
    sc.view_settings.look = "None"

    # Ambient fill: cool sky, so shadow sides stay readable and slightly blue.
    w = bpy.data.worlds.new("w")
    w.use_nodes = True
    bg = w.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (0.55, 0.62, 0.80, 1)
    bg.inputs["Strength"].default_value = 0.9
    sc.world = w

    # Sun from the top-left, in front of the figures (screen top-left, 45 deg).
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy = 4.2
    sun.color = (1.0, 0.94, 0.82)
    sun.angle = math.radians(18)
    so = bpy.data.objects.new("sun", sun)
    bpy.context.collection.objects.link(so)
    so.rotation_euler = Euler((math.radians(50), 0, math.radians(-40)))  # from -X,-Y,+Z

    # Orthographic camera from the south, tilted down by ELEV.
    elev = math.radians(ELEV)
    cam = bpy.data.cameras.new("cam")
    cam.type = "ORTHO"
    cam.ortho_scale = ortho
    co = bpy.data.objects.new("cam", cam)
    bpy.context.collection.objects.link(co)
    dist = 10
    target = Vector((0, 0, 0.9))
    co.location = target + Vector((0, -dist * math.cos(elev), dist * math.sin(elev)))
    co.rotation_euler = Euler((math.radians(90) - elev, 0, 0))
    sc.camera = co
    return co


def frame_camera(cam, ortho):
    """Aim the camera so the feet (z=0) land on FOOT_ROW: they project
    target_z*cos(elev) metres below the image centre."""
    target_z = (FOOT_ROW - CELL / 2) / CELL * ortho / math.cos(math.radians(ELEV))
    cam.location += Vector((0, 0, target_z - 0.9))


def main(argv):
    out = argv[0]
    samples = 24
    quick = "--quick" in argv
    if "--samples" in argv:
        samples = int(argv[argv.index("--samples") + 1])
    os.makedirs(out, exist_ok=True)

    reset()
    rig = build_rig()
    build_soldier(rig)
    # 1 px = ortho/(CELL*SS) metres. Calibrated so the 1.8 m figure is ~104 px
    # at 160 px cells (see calibrate.py); 128 px per tile and 0.81 tile tall.
    ortho = float(os.environ.get("ORTHO", "2.5"))
    cam = setup_scene(samples, ortho)
    frame_camera(cam, ortho)

    anims = {"walk": 8, "attack": 10, "idle": 1}
    if quick:
        anims = {"walk": 2}
    dirs = {"se": 45} if quick else DIRS
    sc = bpy.context.scene
    for anim, n in anims.items():
        for dname, yaw in dirs.items():
            rig.rotation_euler.z = math.radians(yaw)
            for i in range(n):
                pose(rig, anim, i / n)
                sc.render.filepath = os.path.join(out, f"{anim}_{dname}_{i:02d}.png")
                bpy.ops.render.render(write_still=True)
    print("done", out)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    main(argv)
