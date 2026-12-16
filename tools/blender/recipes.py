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

    def pose(i):
        # a quarter of the 8-spoke pattern per frame: the cycle looks continuous
        for w in wheels:
            w.rotation_euler = Euler((i * math.radians(11.25), 0, 0))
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
