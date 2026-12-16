"""Render static pack models (buildings, props) from the game camera.

    python tools/blender/render_static.py OUT_DIR MODEL.fbx [MODEL.fbx ...] \
        [--yaw 30] [--px-per-tile 128] [--tile-m 4.0] [--samples 32]

Same camera elevation and light as the unit renders, so a building drawn here
sits in the same lighting as the 3D units. The scale is set by --tile-m: how
many model units make one game tile, which keeps different buildings in
proportion (the pack's houses are about 6-8 units wide).
"""

import math
import os
import sys

import bpy
from mathutils import Euler, Vector

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import render_pack as R  # noqa: E402
import soldier as S  # noqa: E402


def arg(argv, name, default):
    return type(default)(argv[argv.index(name) + 1]) if name in argv else default


def main(argv):
    out = argv[0]
    models = [a for a in argv[1:] if a.endswith(".fbx")]
    yaw = arg(argv, "--yaw", 30.0)
    ppt = arg(argv, "--px-per-tile", 128.0)
    tile_m = arg(argv, "--tile-m", 4.0)
    samples = arg(argv, "--samples", 32)
    cell = 512
    os.makedirs(out, exist_ok=True)
    S.CELL, S.SS = cell, 1
    for path in models:
        R.import_char(path, "/nonexistent")
        meshes = [o for o in bpy.data.objects if o.type == "MESH"]
        root = bpy.data.objects.new("root", None)
        bpy.context.collection.objects.link(root)
        for o in bpy.data.objects:
            if o.parent is None and o is not root:
                o.parent = root
        bpy.context.view_layer.update()
        lo, hi = R.bbox(meshes)
        root.location = Vector((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -lo.z))
        root.rotation_euler = Euler((0, 0, math.radians(yaw)))
        # pivot the rotation at the footprint centre
        bpy.context.view_layer.update()
        ortho = cell / ppt * tile_m  # metres covered by the cell
        cam = S.setup_scene(samples, ortho)
        sc = bpy.context.scene
        sc.view_settings.exposure = 1.0
        # centre on the building's footprint, a bit above the ground
        cam.location += Vector((0, 0, (hi.z - lo.z) * 0.4 - 0.9))
        name = os.path.splitext(os.path.basename(path))[0]
        sc.render.filepath = os.path.join(out, name + ".png")
        bpy.ops.render.render(write_still=True)
        print("size", name, [round(v, 1) for v in (hi - lo)])
        bpy.ops.wm.read_factory_settings(use_empty=True)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    main(argv)
