"""Characters: manifest entry -> Blender scene -> game strips (phase 1 format).

Called by build.py inside the bpy Python. See docs/sprite-pipeline.md.
"""

import os
import shutil
import sys

import bpy
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import keytex  # noqa: E402
import pack  # noqa: E402
import scene as SC  # noqa: E402
import soldier as S  # noqa: E402

VIEWS = {"s": 0, "se": 45, "e": 90, "ne": 135, "n": 180}
WEAPONS = ("sword", "spear", "bow", "axe", "hammer", "staff", "dagger", "shield")


def key_textures(spec, srcdir, work):
    """Copies the pack's textures to `work`, re-keying the team cloth."""
    tex = os.path.join(srcdir, spec["textures"])
    os.makedirs(work, exist_ok=True)
    for f in os.listdir(tex):
        shutil.copy(os.path.join(tex, f), os.path.join(work, f))
    for alias, real in spec.get("texture_alias", {}).items():
        shutil.copy(os.path.join(tex, real + ".png"), os.path.join(work, alias + ".png"))
    for mat, params in spec.get("team_key", {}).items():
        lo, hi, sat = params[:3]
        val = params[3] if len(params) > 3 else 0.2
        frac = keytex.key_file(os.path.join(tex, mat + ".png"), os.path.join(work, mat + ".png"), (lo, hi), sat, val)
        print(f"  team key {mat}: {frac * 100:.2f}% of the texture")
    gain = spec.get("texture_gain", 1.0)
    if gain != 1.0:  # the packs paint dark; lighten the pack's own textures
        import numpy as np

        for f in os.listdir(work):
            im = Image.open(os.path.join(work, f)).convert("RGBA")
            a = np.asarray(im).astype(float)
            a[..., :3] = np.clip(a[..., :3] * gain, 0, 255)
            Image.fromarray(a.astype("uint8")).save(os.path.join(work, f))
    return work


def build_scene(m, spec, srcdir_of, cache, samples):
    """Imports and dresses the character; returns (root, rig, meshes, ctx)."""
    SC.reset()
    srcdir = srcdir_of(m, spec["source"])
    work = key_textures(spec, srcdir, os.path.join(cache, "work", spec["kind"].lower(), "tex"))
    rig, meshes = SC.import_fbx(os.path.join(srcdir, spec["model"]), work)
    if "team_material" in spec:
        SC.set_material_color(spec["team_material"], S.TEAM)
    SC.hide(meshes, spec.get("hide", []))
    for w in spec.get("weapons", []):
        wdir = srcdir_of(m, w["source"])
        meshes += SC.attach(
            rig, w["bone"], os.path.join(wdir, w["model"]), w.get("loc", (0, 0, 0)), w.get("rot", (0, 0, 0)), w.get("length"), None, w.get("grip")
        )
        if "team_material" in w:
            SC.set_material_color(w["team_material"], S.TEAM)
    root = SC.make_root([rig])
    rig.animation_data_create()
    rig.animation_data.action = SC.action(spec["idle"])
    SC.set_frame(1)
    SC.fit(root, meshes, spec["height"], spec.get("exclude_from_fit", []))
    return root, rig, meshes


def to_strip(render_dir, anim, view, n, cell, dst):
    frames = []
    for i in range(n):
        im = Image.open(os.path.join(render_dir, f"{anim}_{view}_{i:02d}.png")).convert("RGBA")
        frames.append(pack.outline(im).resize((cell, cell), Image.LANCZOS))
    strip = Image.new("RGBA", (cell * n, cell))
    for i, f in enumerate(frames):
        strip.paste(f, (i * cell, 0))
    strip.save(dst)
    return frames


def render_unit(m, name, srcdir_of, cache, samples, out, report, anims):
    spec = m["unit"][name]
    r = m["render"]
    cell = spec.get("cell", r["cell"])
    figure = spec.get("figure_px", r["figure_px"])
    root, rig, meshes = build_scene(m, spec, srcdir_of, cache, samples)
    SC.setup_render(cell, figure, spec["height"], samples, spec.get("exposure", r["exposure"]))
    tmp = os.path.join(cache, "work", name, "frames")
    shutil.rmtree(tmp, ignore_errors=True)
    walk = SC.action(spec["walk"])
    frames = SC.walk_phases(rig, walk, spec["foot_bones"])
    print("  walk frames", [round(f, 1) for f in frames])
    SC.render(root, rig, walk, frames, tmp, "walk", VIEWS)
    os.makedirs(out, exist_ok=True)
    for v in VIEWS:
        to_strip(tmp, "walk", v, 4, cell, os.path.join(out, f"{name}_{v}.png"))
    if report:
        os.makedirs(report, exist_ok=True)
        pack.contact(out, name, list(VIEWS), cell, os.path.join(report, f"{name}.png"))
        if anims:
            extra = {"attack": (spec["attack"], 8, False), "idle": (spec["idle"], 1, True), "death": (spec["death"], 8, False)}
            for an, (act_name, n, loop) in extra.items():
                act = SC.action(act_name)
                SC.render(root, rig, act, SC.sample(act, n, loop), tmp, an, VIEWS)
                for v in VIEWS:
                    to_strip(tmp, an, v, n, cell, os.path.join(report, f"{name}_{an}_{v}.png"))
