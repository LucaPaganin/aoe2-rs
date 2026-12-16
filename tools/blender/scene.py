"""Blender scene building and rendering for the sprite pipeline (see
docs/sprite-pipeline.md). Imported by build.py inside the bpy Python; it holds
no policy, only mechanisms driven by manifest entries:

- import a rigged FBX, give its materials textures, key a team colour;
- attach weapons to bones, hide default props;
- fit the figure to the game's cell, aim the shared camera and light;
- sample an animation (picking the walk's passing poses by measuring feet);
- render 8 directions of a list of frames.

Camera, light and cell conventions live in soldier.py (`setup_scene`).
"""

import math
import os
import sys

import bpy
from mathutils import Euler, Matrix, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import keytex  # noqa: E402
import soldier as S  # noqa: E402  (shared camera, light and conventions)

DIRS = S.DIRS


def reset():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    S._mats.clear()


# ------------------------------------------------------------------- import


def import_fbx(path, textures=None):
    """Imports an FBX; returns (armature or None, mesh objects). Materials get
    `<textures>/<material>.png` when it exists; alpha is forced opaque (some
    packs export alpha 0)."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=path)
    new = [o for o in bpy.data.objects if o not in before]
    for m in bpy.data.materials:
        if not (m.use_nodes and "Principled BSDF" in m.node_tree.nodes):
            continue
        bsdf = m.node_tree.nodes["Principled BSDF"]
        bsdf.inputs["Alpha"].default_value = 1.0
        bsdf.inputs["Roughness"].default_value = 0.8
        if "Specular IOR Level" in bsdf.inputs:
            bsdf.inputs["Specular IOR Level"].default_value = 0.1
        tex = os.path.join(textures, m.name + ".png") if textures else None
        if tex and os.path.exists(tex) and not _has_image(m):
            node = m.node_tree.nodes.new("ShaderNodeTexImage")
            node.image = bpy.data.images.load(tex)
            node.interpolation = "Closest"
            m.node_tree.links.new(node.outputs["Color"], bsdf.inputs["Base Color"])
    rig = next((o for o in new if o.type == "ARMATURE"), None)
    return rig, [o for o in new if o.type == "MESH"]


def _has_image(m):
    return any(n.type == "TEX_IMAGE" for n in m.node_tree.nodes)


def set_material_color(name, rgb):
    """Flat-colour a material (used for team blue on packs without textures)."""
    m = bpy.data.materials[name]
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*S.srgb(rgb), 1)


def attach(rig, bone, path, loc=(0, 0, 0), rot=(0, 0, 0), length=None, textures=None, grip=None):
    """Imports `path` and parents it to a bone of `rig`. `loc`/`rot` (metres,
    degrees) are in the bone's space; `length` rescales the longest side to
    that many metres in the rig's units. `grip` (0..1) is the fraction of the
    model's length (along its local Z) that sits on the bone."""
    _, meshes = import_fbx(path, textures)
    pb = rig.pose.bones[bone]
    bpy.context.view_layer.update()
    for o in meshes:
        if o.parent is not None:
            o.parent = None
        if length:
            k = length / max(o.dimensions)
            o.scale = (o.scale[0] * k, o.scale[1] * k, o.scale[2] * k)
        o.parent = rig
        o.parent_type = "BONE"
        o.parent_bone = bone
        o.matrix_parent_inverse = Matrix.Identity(4)
        o.rotation_euler = Euler([math.radians(a) for a in rot])
        o.location = Vector(loc)
        if grip is not None:
            zs = [c[2] for c in o.bound_box]
            gz = (min(zs) + grip * (max(zs) - min(zs))) * o.scale[2]
            o.location = Vector(loc) - o.rotation_euler.to_matrix() @ Vector((0, 0, gz))
    return meshes


def attach_group(rig, bone, objs, loc=(0, 0, 0), rot=(0, 0, 0), length=None, grip=None):
    """Like `attach`, for a tool made of several primitives: they share one
    parent empty that is sized to `length` and pinned to the bone. The tool is
    modelled along +Z from z=0 (tip) to z=1 (butt)... any size works."""
    bpy.context.view_layer.update()
    lo, hi = bbox(objs)
    top = bpy.data.objects.new("tool", None)
    bpy.context.collection.objects.link(top)
    for o in objs:
        o.parent = top
    size = max(hi.x - lo.x, hi.y - lo.y, hi.z - lo.z)
    k = (length / size) if length else 1.0
    top.scale = (k, k, k)
    top.parent = rig
    top.parent_type = "BONE"
    top.parent_bone = bone
    top.matrix_parent_inverse = Matrix.Identity(4)
    top.rotation_euler = Euler([math.radians(a) for a in rot])
    top.location = Vector(loc)
    if grip is not None:
        gz = (lo.z + grip * (hi.z - lo.z)) * k
        top.location = Vector(loc) - top.rotation_euler.to_matrix() @ Vector((0, 0, gz))
    return objs


def hide(meshes, names):
    for o in meshes:
        if any(n.lower() in o.name.lower() for n in names):
            o.hide_render = True
            o.hide_viewport = True


# ---------------------------------------------------------------- measuring


def bbox(meshes):
    dg = bpy.context.evaluated_depsgraph_get()
    lo = Vector((1e9,) * 3)
    hi = Vector((-1e9,) * 3)
    for o in meshes:
        if o.hide_render:
            continue
        ev = o.evaluated_get(dg)
        for c in ev.bound_box:
            w = ev.matrix_world @ Vector(c)
            lo = Vector((min(lo[i], w[i]) for i in range(3)))
            hi = Vector((max(hi[i], w[i]) for i in range(3)))
    return lo, hi


def action(name):
    for a in bpy.data.actions:
        if a.name.endswith("|" + name) or a.name == name:
            return a
    raise KeyError(name)


def set_frame(f):
    sc = bpy.context.scene
    sc.frame_set(int(math.floor(f)), subframe=f - math.floor(f))
    bpy.context.view_layer.update()


def walk_phases(rig, act, foot_bones):
    """Four frames of a walk cycle in the game's order: passing pose, footfall,
    passing pose, footfall. Found by measuring how far apart the feet are along
    the walking direction (-Y), so any clip works without tuning."""
    rig.animation_data_create()
    rig.animation_data.action = act
    f0, f1 = act.frame_range
    frames = list(range(int(f0), int(f1) + 1))
    sep = []
    for f in frames:
        set_frame(f)
        ys = [(rig.matrix_world @ rig.pose.bones[b].head).y for b in foot_bones]
        sep.append(abs(ys[0] - ys[1]))
    # cycle length: the last frame repeats the first when the feet match
    set_frame(f0)
    a0 = (rig.matrix_world @ rig.pose.bones[foot_bones[0]].head).y
    set_frame(f1)
    a1 = (rig.matrix_world @ rig.pose.bones[foot_bones[0]].head).y
    cycle = (f1 - f0) if abs(a0 - a1) < 0.02 * max(sep) else (f1 - f0 + 1)
    i0 = min(range(len(frames) - 1), key=lambda i: sep[i])  # a passing pose
    t0 = frames[i0]
    return [f0 + (t0 - f0 + cycle * k / 4) % cycle for k in range(4)]


def sample(act, n, loop):
    """`n` frames spread over an action (not repeating frame 0 for loops)."""
    f0, f1 = act.frame_range
    span = (f1 - f0 + 1) if loop else (f1 - f0)
    return [f0 + span * (i / n if loop else (i / (n - 1) if n > 1 else 0)) for i in range(n)]


# ------------------------------------------------------------------- render


def fit(root, meshes, height, exclude=()):
    """Scales `root` so the figure (minus `exclude` meshes, e.g. a long
    weapon) is `height` metres tall, feet on z=0, centred on x/y."""
    body = [o for o in meshes if not any(n in o.name.lower() for n in exclude)]
    bpy.context.view_layer.update()
    lo, hi = bbox(body or meshes)
    k = height / (hi.z - lo.z)
    root.scale = (k, k, k)
    root.location = Vector((0, 0, 0))
    bpy.context.view_layer.update()
    lo, hi = bbox(meshes)
    root.location = Vector((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -lo.z))
    bpy.context.view_layer.update()


def make_root(objs):
    root = bpy.data.objects.new("root", None)
    bpy.context.collection.objects.link(root)
    for o in objs:
        if o.parent is None:
            o.parent = root
    return root


def setup_render(cell, figure_px, height_m, samples, exposure):
    """Shared camera and light at `cell` px, scaled so `height_m` metres are
    `figure_px` pixels; feet land on the game's foot row."""
    S.CELL = cell
    # big cells (rider, ram) keep the planted point higher: their near hooves and
    # wheels reach well below it (`foot_y` in sheets.rs uses the same rule)
    S.FOOT_ROW = cell * (0.8 if cell > 160 else 37 / 40)
    ortho = cell / (figure_px / height_m)
    cam = S.setup_scene(samples, ortho)
    S.frame_camera(cam, ortho)
    sc = bpy.context.scene
    sc.view_settings.exposure = exposure
    sc.cycles.seed = 7  # deterministic noise
    return ortho


def render(root, rig, act, frames, out, anim, dirs=None, yaw0=0.0, pose=None):
    """Renders `frames` of `act` for every direction to `out/<anim>_<dir>_<NN>.png`."""
    os.makedirs(out, exist_ok=True)
    sc = bpy.context.scene
    if act is not None:
        rig.animation_data_create()
        rig.animation_data.action = act
    for dname, yaw in (dirs or DIRS).items():
        root.rotation_euler = Euler((0, 0, math.radians(yaw + yaw0)))
        for i, f in enumerate(frames):
            if pose is not None:
                pose(i)
            if act is not None:
                set_frame(f)
            else:
                bpy.context.view_layer.update()
            sc.render.filepath = os.path.join(out, f"{anim}_{dname}_{i:02d}.png")
            bpy.ops.render.render(write_still=True)
