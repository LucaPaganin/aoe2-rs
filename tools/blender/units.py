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
import recipes  # noqa: E402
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
    if spec.get("recipe") == "ram":
        meshes, pose = recipes.build_ram(spec)
        root = SC.make_root([o for o in bpy.data.objects if o.parent is None])
        SC.fit(root, meshes, spec["height"], spec.get("exclude_from_fit", []))
        return root, None, meshes, pose
    srcdir = srcdir_of(m, spec["source"])
    work = key_textures(spec, srcdir, os.path.join(cache, "work", spec["kind"].lower(), "tex"))
    if spec.get("recipe") == "rider":
        rig, meshes = recipes.build_rider(m, spec, srcdir_of, work)
        root = SC.make_root([o for o in bpy.data.objects if o.parent is None and o.type in ("ARMATURE",)])
        rig.animation_data_create()
        rig.animation_data.action = SC.action(spec["walk"])
        SC.set_frame(1)
        SC.fit(root, meshes, spec["height"], spec.get("exclude_from_fit", []))
        return root, rig, meshes, None
    rig, meshes = SC.import_fbx(os.path.join(srcdir, spec["model"]), work)
    if "team_material" in spec:
        SC.set_material_color(spec["team_material"], S.TEAM)
    SC.hide(meshes, spec.get("hide", []))
    for w in spec.get("weapons", []):
        if w.get("recipe") == "pickaxe":
            objs = recipes.build_pickaxe()
            meshes += SC.attach_group(rig, w["bone"], objs, w.get("loc", (0, 0, 0)), w.get("rot", (0, 0, 0)), w.get("length"), w.get("grip"))
            continue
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
    return root, rig, meshes, None


def to_strip(render_dir, anim, view, n, cell, dst):
    frames = []
    for i in range(n):
        im = Image.open(os.path.join(render_dir, f"{anim}_{view}_{i:02d}.png")).convert("RGBA")
        frames.append(pack.outline(im).resize((cell, cell), Image.LANCZOS))
    strip = Image.new("RGBA", (cell * n, cell))
    for i, f in enumerate(frames):
        strip.paste(f, (i * cell, 0))
    strip.save(dst)
    edge_check(strip, cell, dst)
    motion_check(strip, cell, dst)
    return frames


def edge_check(strip, cell, name, margin=4):
    """Warns when a figure touches the cell border (it would be cut off)."""
    import numpy as np

    a = np.asarray(strip.convert("RGBA"))[..., 3] > 8
    n = a.shape[1] // cell
    for i in range(n):
        c = a[:, i * cell : (i + 1) * cell]
        if c[:margin].any() or c[-margin:].any() or c[:, :margin].any() or c[:, -margin:].any():
            print(f"  WARNING {os.path.basename(name)} frame {i}: figure within {margin}px of the cell edge")
            return


def motion_check(strip, cell, name, min_diff=5.0):
    """Warns when consecutive walk frames are nearly identical (the unit would
    slide): mean colour difference over the pixels either frame covers."""
    import numpy as np

    im = np.asarray(strip.convert("RGBA")).astype(float)
    n = im.shape[1] // cell
    if n < 2:
        return
    for i in range(n):
        a, b = im[:, i * cell : (i + 1) * cell], im[:, ((i + 1) % n) * cell : (((i + 1) % n) + 1) * cell]
        m = (a[..., 3] > 8) | (b[..., 3] > 8)
        d = float(np.abs(a - b)[..., :3].sum(-1)[m].mean()) if m.any() else 0.0
        if d < min_diff:
            print(f"  WARNING {os.path.basename(name)}: frames {i} and {(i + 1) % n} are nearly identical (diff {d:.1f})")
            return


def render_unit(m, name, srcdir_of, cache, samples, out, report, anims):
    spec = m["unit"][name]
    r = m["render"]
    cell = spec.get("cell", r["cell"])
    figure = spec.get("figure_px", r["figure_px"])
    root, rig, meshes, pose = build_scene(m, spec, srcdir_of, cache, samples)
    SC.setup_render(cell, figure, spec["height"], samples, spec.get("exposure", r["exposure"]))
    tmp = os.path.join(cache, "work", name, "frames")
    shutil.rmtree(tmp, ignore_errors=True)
    if pose is not None:  # recipe with its own animation (the ram)
        SC.render(root, rig, None, [0, 1, 2, 3], tmp, "walk", VIEWS, pose=pose)
        os.makedirs(out, exist_ok=True)
        for v in VIEWS:
            to_strip(tmp, "walk", v, 4, cell, os.path.join(out, f"{name}_{v}.png"))
        if report:
            os.makedirs(report, exist_ok=True)
            pack.contact(out, name, list(VIEWS), cell, os.path.join(report, f"{name}.png"))
        return
    walk = SC.action(spec["walk"])
    if "foot_bones" in spec:
        frames = SC.walk_phases(rig, walk, spec["foot_bones"])
    else:  # four-legged or other gaits: four evenly spaced frames
        frames = SC.sample(walk, 4, True)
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


def import_clip(m, srcdir_of, spec, clip_spec):
    """Brings an action from another model of the pack (same rig, same bone
    names) into the scene and drops that model, keeping only its animation."""
    src = srcdir_of(m, clip_spec.get("source", spec["source"]))
    rig, meshes = SC.import_fbx(os.path.join(src, clip_spec["model"]), None)
    for o in meshes + ([rig] if rig else []):
        bpy.data.objects.remove(o, do_unlink=True)


def render_actions(m, name, srcdir_of, cache, samples, out, report, only=None):
    """Work strips: `<name>_<action>_<view>.png`, N frames each (docs/sprite-phase2.md).
    An action is a clip (possibly borrowed from another model of the same rig)
    with an optional tool in the hand."""
    spec = m["unit"][name]
    r = m["render"]
    cell = spec.get("cell", r["cell"])
    figure = spec.get("figure_px", r["figure_px"])
    for an, a in spec.get("actions", {}).items():
        if only and an not in only:
            continue
        s2 = dict(spec)
        s2["weapons"] = [a["tool"]] if "tool" in a else []
        tool = os.path.splitext(os.path.basename(a["tool"].get("model", "pickaxe")))[0].lower() if "tool" in a else "tool"
        s2["exclude_from_fit"] = list(spec.get("exclude_from_fit", [])) + [tool]
        root, rig, meshes, _ = build_scene(m, s2, srcdir_of, cache, samples)
        if "clip_from" in a:
            import_clip(m, srcdir_of, spec, a["clip_from"])
        SC.setup_render(cell, figure, spec["height"], samples, spec.get("exposure", r["exposure"]))
        act = SC.action(a["clip"])
        n = a.get("frames", 8)
        frames = SC.sample(act, n, a.get("loop", True))
        tmp = os.path.join(cache, "work", name, "frames")
        SC.render(root, rig, act, frames, tmp, an, VIEWS)
        os.makedirs(out, exist_ok=True)
        for v in VIEWS:
            to_strip(tmp, an, v, n, cell, os.path.join(out, f"{name}_{an}_{v}.png"))
        print(f"  action {an}: {n} frames x {len(VIEWS)} views")
