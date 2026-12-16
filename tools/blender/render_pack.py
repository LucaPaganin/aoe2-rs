"""Render a ready-made animated character (FBX, CC0 pack) to 8-direction strips.

    python tools/blender/render_pack.py CHAR.fbx TEXTURE_DIR OUT_DIR \
        [--samples 32] [--team-material NAME] [--anim walk=Walk:8:loop] [--only walk,idle] [--height 1.75] [--yaw-offset 0] [--exposure 1.0] [--quick]

Same camera, light, cell size and output naming as soldier.py, so the strips go
through pack.py unchanged. Animations are picked by name from the FBX actions
(ANIMS below) and sampled evenly into N frames; TEXTURE_DIR holds `<material>.png`, so a team-colour-keyed copy of
the pack's own texture (see keytex.py) can replace the original.
"""

import math
import os
import sys

import bpy
from mathutils import Euler, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import soldier as S  # noqa: E402  (shared camera, light and conventions)

# animation -> (action name suffix, frames to render). Loops sample N frames
# without repeating the first one; one-shots (attack) include the last.
ANIMS = {
    "walk": ("Walk", 8, True),
    "attack": ("Sword_Attack", 10, False),
    "idle": ("Idle", 1, True),
    "death": ("Death", 8, False),
}


def import_char(fbx, texdir):
    """Import the FBX and give every material its texture from TEXDIR, found
    by material name (`<material>.png`, as in the Quaternius packs)."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.fbx(filepath=fbx)
    for m in bpy.data.materials:
        if m.use_nodes and "Principled BSDF" in m.node_tree.nodes:
            # some packs export materials with alpha 0 (invisible when rendered)
            m.node_tree.nodes["Principled BSDF"].inputs["Alpha"].default_value = 1.0
        path = os.path.join(texdir, m.name + ".png")
        if not os.path.exists(path):
            continue
        img = bpy.data.images.load(path)
        m.use_nodes = True
        nt = m.node_tree
        bsdf = nt.nodes.get("Principled BSDF")
        if bsdf is None:
            continue
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = img
        tex.interpolation = "Closest"
        nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
        bsdf.inputs["Roughness"].default_value = 0.8
        if "Specular IOR Level" in bsdf.inputs:
            bsdf.inputs["Specular IOR Level"].default_value = 0.1
    rig = next((o for o in bpy.data.objects if o.type == "ARMATURE"), None)
    meshes = [o for o in bpy.data.objects if o.type == "MESH"]
    return rig, meshes


def bbox(meshes):
    dg = bpy.context.evaluated_depsgraph_get()
    lo = Vector((1e9,) * 3)
    hi = Vector((-1e9,) * 3)
    for o in meshes:
        ev = o.evaluated_get(dg)
        for c in ev.bound_box:
            w = ev.matrix_world @ Vector(c)
            lo = Vector((min(lo[i], w[i]) for i in range(3)))
            hi = Vector((max(hi[i], w[i]) for i in range(3)))
    return lo, hi


def action(name):
    for a in bpy.data.actions:
        if a.name.endswith("|" + name):
            return a
    raise KeyError(name)


def main(argv):
    fbx, tex, out = argv[0], argv[1], argv[2]
    samples = int(argv[argv.index("--samples") + 1]) if "--samples" in argv else 32
    height = float(argv[argv.index("--height") + 1]) if "--height" in argv else 1.75
    yaw0 = float(argv[argv.index("--yaw-offset") + 1]) if "--yaw-offset" in argv else 0
    quick = "--quick" in argv
    os.makedirs(out, exist_ok=True)

    rig, meshes = import_char(fbx, tex)
    # flat-colour packs have no texture: key a named material to the team blue
    if "--team-material" in argv:
        tm = bpy.data.materials[argv[argv.index("--team-material") + 1]]
        tm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*S.srgb(S.TEAM), 1)
    # Root empty: scale to the target height with feet on z=0, and yaw per view.
    root = bpy.data.objects.new("root", None)
    bpy.context.collection.objects.link(root)
    rig.parent = root
    rig.animation_data_create()
    rig.animation_data.action = action("Idle")
    bpy.context.scene.frame_set(1)
    bpy.context.view_layer.update()
    lo, hi = bbox(meshes)
    # exclude the weapon from the height: use the body mesh if it can be told
    body = [o for o in meshes if "sword" not in o.name.lower() and "bow" not in o.name.lower()]
    lo, hi = bbox(body or meshes)
    k = height / (hi.z - lo.z)
    root.scale = (k, k, k)
    root.location = Vector((0, 0, 0))
    bpy.context.view_layer.update()
    lo, hi = bbox(meshes)
    root.location.z -= lo.z  # feet on the ground
    cx = (lo.x + hi.x) / 2
    root.location.x -= cx
    bpy.context.view_layer.update()

    ortho = float(os.environ.get("ORTHO", "2.5"))
    cam = S.setup_scene(samples, ortho)
    S.frame_camera(cam, ortho)
    sc = bpy.context.scene
    # the packs' textures are painted dark; lift them to the painted sprites' key
    sc.view_settings.exposure = float(argv[argv.index("--exposure") + 1]) if "--exposure" in argv else 1.0

    anims = dict(ANIMS)
    for i, a in enumerate(argv):  # --anim name=Action:N:loop|once
        if a == "--anim":
            name, spec = argv[i + 1].split("=")
            act_name, n, mode = spec.split(":")
            anims[name] = (act_name, int(n), mode == "loop")
    if "--only" in argv:
        keep = argv[argv.index("--only") + 1].split(",")
        anims = {k_: v for k_, v in anims.items() if k_ in keep}
    if quick:
        anims = {"walk": ANIMS["walk"]}
    dirs = {"se": 45} if quick else S.DIRS
    for aname, (act_name, n, loop) in anims.items():
        act = action(act_name)
        rig.animation_data.action = act
        f0, f1 = act.frame_range
        for dname, yaw in dirs.items():
            root.rotation_euler = Euler((0, 0, math.radians(yaw + yaw0)))
            for i in range(n):
                t = i / n if loop else (i / (n - 1) if n > 1 else 0)
                sc.frame_set(int(round(f0 + (f1 - f0) * t)) if not loop else int(f0 + (f1 - f0 + 1) * t))
                bpy.context.view_layer.update()
                sc.render.filepath = os.path.join(out, f"{aname}_{dname}_{i:02d}.png")
                bpy.ops.render.render(write_still=True)
    print("done", out)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    main(argv)
