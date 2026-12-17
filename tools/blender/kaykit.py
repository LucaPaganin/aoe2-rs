"""KayKit prototype: one barracks and one worker through the common style layer
(style.py). Standalone on purpose: it does not touch manifest.toml or the
Quaternius recipes of build.py. See docs/sprite-style.md.

    python tools/blender/kaykit.py fetch
    python tools/blender/kaykit.py sheet  OUT        # all 6 characters, to pick the worker
    python tools/blender/kaykit.py proto  OUT        # barracks + worker, with checks

Needs the `bpy` wheel (same venv as build.py). Models are downloaded from the
author's itch.io pages (CC0) into $FERRUM_SPRITE_CACHE and never committed.
"""

import glob
import json
import math
import os
import re
import sys
import tomllib
import urllib.parse
import urllib.request
import http.cookiejar
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
CACHE = os.environ.get("FERRUM_SPRITE_CACHE", os.path.expanduser("~/.cache/ferrum-sprites"))
SRC = os.path.join(CACHE, "kaykit")


def cfg():
    with open(os.path.join(HERE, "kaykit.toml"), "rb") as f:
        return tomllib.load(f)


# ------------------------------------------------------------------- fetch


def _itch_zip(page, dest):
    """Downloads the first (free) upload of a name-your-own-price itch.io page,
    the same three requests the website makes for a click on 'Download'."""
    jar = http.cookiejar.CookieJar()
    op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
    op.addheaders = [("User-Agent", "ferrum-realms-sprite-pipeline")]

    def get(url, data=None):
        body = urllib.parse.urlencode(data).encode() if data is not None else None
        return op.open(url, body, timeout=300).read()

    def csrf(html):
        return re.search(r'csrf_token" value="([^"]+)', html.decode()).group(1)

    html = get(page)
    dl = json.loads(get(page + "/download_url", {"csrf_token": csrf(html)}))["url"]
    html = get(dl)
    uid = re.search(r'data-upload_id="(\d+)"', html.decode()).group(1)
    info = json.loads(get(f"{page}/file/{uid}?source=game_download&as_props=1", {"csrf_token": csrf(html)}))
    with urllib.request.urlopen(info["url"], timeout=300) as r, open(dest, "wb") as f:
        f.write(r.read())


def fetch():
    os.makedirs(SRC, exist_ok=True)
    for sid, s in cfg()["source"].items():
        dest = os.path.join(SRC, sid)
        if os.path.isdir(dest):
            print("ok", sid)
            continue
        z = dest + ".zip"
        print("downloading", sid, s["page"])
        _itch_zip(s["page"], z)
        with zipfile.ZipFile(z) as zf:
            zf.extractall(dest)
        print("ok", sid, "(license:", s["license"] + ")")


def path(sid, pattern):
    hits = glob.glob(os.path.join(os.environ.get("KK_ROOT", SRC), sid, "**", pattern), recursive=True)
    if not hits:
        sys.exit(f"{pattern}: not found under {sid}; run `kaykit.py fetch`")
    return sorted(hits)[0]


# ------------------------------------------------------------------ blender


def blender_part():
    global bpy, Euler, Matrix, Vector, np, Image, SC, S, ST
    import bpy  # noqa
    import numpy as np  # noqa
    from mathutils import Euler, Matrix, Vector  # noqa
    from PIL import Image  # noqa

    sys.path.insert(0, HERE)
    import scene as SC  # noqa
    import soldier as S  # noqa
    import style as ST  # noqa


def gltf(p):
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=p)
    new = [o for o in bpy.data.objects if o not in before]
    stray = [o for o in new if o.type == "MESH" and not o.material_slots]  # the packs ship an "Icosphere" helper
    new = [o for o in new if o not in stray]
    for o in stray:
        bpy.data.objects.remove(o)
    return next((o for o in new if o.type == "ARMATURE"), None), [o for o in new if o.type == "MESH"]


def character(name, clip, clips="Rig_Medium_General.glb", tool=None, team_meshes=()):
    """Imports a character, gives it a clip from the shared animation file and
    an optional tool in the right hand; returns (root, rig, meshes, action)."""
    rig, meshes = gltf(path("adventurers", name + ".glb"))
    a_rig, a_meshes = gltf(path("adventurers", clips))
    act = next(a for a in bpy.data.actions if a.name == clip)
    for o in a_meshes + [a_rig]:
        bpy.data.objects.remove(o)
    rig.animation_data_create()
    rig.animation_data.action = act
    if getattr(act, "slots", None) and rig.animation_data.action_slot is None:  # Blender 4.4+ slotted actions
        rig.animation_data.action_slot = act.slots[0]
    if tool:
        _, ms = gltf(path("adventurers", tool["model"]))
        for o in ms:
            o.parent = rig
            o.parent_type = "BONE"
            o.parent_bone = tool.get("bone", "handslot.r")
            o.matrix_parent_inverse = Matrix.Identity(4)
            o.rotation_euler = [math.radians(a) for a in tool.get("rot", (0, 0, 0))]
            o.location = Vector(tool.get("loc", (0, 0, 0)))
        meshes += ms
    return rig, meshes, act


# ------------------------------------------------------------------ commands


def render_pass(passes, which, rig, act, frame, root, yaw, out):
    ST.set_pass(passes, which)
    sc = bpy.context.scene
    root.rotation_euler = Euler((0, 0, math.radians(yaw)))
    if act is not None:
        SC.set_frame(frame)
    else:
        bpy.context.view_layer.update()
    sc.render.filepath = out
    sc.view_settings.view_transform = "Standard"
    bpy.ops.render.render(write_still=True)
    return Image.open(out).convert("RGBA")


def worker_sprite(c, out, yaw=45, clip=None, frame=0):
    w = c["worker"]
    SC.reset()
    rig, meshes, act = character(w["model"], clip or w["clip"], w.get("clips", "Rig_Medium_General.glb"), w.get("tool"))
    root = SC.make_root([rig] + [m for m in meshes if m.parent is None])
    SC.fit(root, meshes, c["scale"]["worker_height_m"], exclude=("axe", "tool"))
    SC.setup_render(c["render"]["cell"], c["scale"]["worker_px"], c["scale"]["worker_height_m"], 6, 0.0)
    team_names = tuple(n.lower() for n in w.get("team_meshes", ()))
    passes = ST.toonify(meshes, team=lambda o: any(n in o.name.lower() for n in team_names))
    ss = S.SS
    os.makedirs(out, exist_ok=True)
    beauty = render_pass(passes, 0, rig, act, frame, root, yaw, os.path.join(out, "_b.png"))
    mask = render_pass(passes, 1, rig, act, frame, root, yaw, os.path.join(out, "_m.png"))
    return ST.downscale(ST.outline(beauty, 2), ss), ST.downscale(mask, ss)


def sheet(out):
    """Contact sheet of every character (idle, one direction) to pick the worker."""
    c = cfg()
    os.makedirs(out, exist_ok=True)
    names = ["Barbarian", "Knight", "Mage", "Ranger", "Rogue", "Rogue_Hooded"]
    from PIL import Image as I

    row = []
    for n in names:
        c["worker"]["model"] = n
        c["worker"].pop("tool", None)
        c["worker"]["team_meshes"] = ["cape"]
        b, _ = worker_sprite(c, out, 45)
        row.append(b)
    cell = row[0].width
    img = I.new("RGBA", (cell * len(row), cell), (96, 120, 70, 255))
    for i, b in enumerate(row):
        img.alpha_composite(b, (i * cell, 0))
    img.save(os.path.join(out, "characters.png"))
    print("wrote", os.path.join(out, "characters.png"), names)


def main(argv):
    if argv and argv[0] == "fetch":
        return fetch()
    blender_part()
    if argv[0] == "sheet":
        return sheet(argv[1])
    if argv[0] == "proto":
        import kaykit_proto

        return kaykit_proto.run(sys.modules[__name__], argv[1])


if __name__ == "__main__":
    main(sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:])
