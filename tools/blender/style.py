"""Common style layer for the KayKit sprite prototype (docs/sprite-style.md).

Every model, whatever pack it comes from, goes through the same four steps so
that the sprites look like one family:

1. `toonify`   - replace the pack's materials by flat-lit "cel" materials:
                 texture colour, a little extra saturation, and a three-band
                 light ramp (cool shadow, neutral mid, warm light). No scene
                 lights are used, so the render is noise-free and identical
                 between runs.
2. team mask   - parts defined as "team colour" (by mesh name or by a mask
                 texture) are painted with the game's team blue; a second render
                 pass draws them white on black so the result can be checked.
3. `outline`   - a dark contour around the silhouette, in post.
4. checks      - team-colour leakage (blue-ish pixels that are *not* team parts)
                 and height/ground contact against the scale table.

Runs inside the bpy Python (see kaykit.py); the pure-Pillow helpers at the
bottom also work without bpy.
"""

import colorsys
import math
import os

import bpy
from mathutils import Vector
from PIL import Image, ImageFilter

TEAM = (0.188, 0.439, 0.847)  # #3070D8, recoloured per player by the game
OUTLINE = (30, 24, 40)
# Direction *towards* the light: front-left, high (same side as the painted art).
LIGHT = Vector((-0.45, -0.55, 0.70)).normalized()
# Three light bands (cool shadow, neutral, warm lit) and where they switch.
BANDS = [(0.0, (0.58, 0.62, 0.86)), (0.40, (0.82, 0.84, 0.95)), (0.62, (1.05, 1.0, 0.92))]
SATURATION = 1.22


def srgb(c):
    return tuple(((x + 0.055) / 1.055) ** 2.4 if x > 0.04045 else x / 12.92 for x in c)


def _ramp(nt, src):
    """Light term: a constant-interpolated colour ramp on dot(normal, light)."""
    n = nt.nodes
    geo = n.new("ShaderNodeNewGeometry")
    dot = n.new("ShaderNodeVectorMath")
    dot.operation = "DOT_PRODUCT"
    dot.inputs[1].default_value = LIGHT
    nt.links.new(geo.outputs["Normal"], dot.inputs[0])
    half = n.new("ShaderNodeMath")
    half.operation = "MULTIPLY_ADD"
    half.inputs[1].default_value = 0.5
    half.inputs[2].default_value = 0.5
    nt.links.new(dot.outputs["Value"], half.inputs[0])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.interpolation = "CONSTANT"
    els = ramp.color_ramp.elements
    els[0].position, els[0].color = BANDS[0][0], (*BANDS[0][1], 1)
    els[1].position, els[1].color = BANDS[1][0], (*BANDS[1][1], 1)
    e = els.new(BANDS[2][0])
    e.color = (*BANDS[2][1], 1)
    nt.links.new(half.outputs["Value"], ramp.inputs["Fac"])
    return ramp


def _emission(nt, color_out, name):
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    em = nt.nodes.new("ShaderNodeEmission")
    nt.links.new(color_out, em.inputs["Color"])
    nt.links.new(em.outputs["Emission"], out.inputs["Surface"])


def toon_material(name, image=None, color=None, team=False, team_attr=None):
    """Cel material. `image` is a bpy image (sampled with Closest, the packs
    are palette textures); `color` a flat sRGB colour; `team` paints the part in
    the team blue, keeping the palette's light-to-dark gradient as detail."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    if image is not None:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = image
        tex.interpolation = "Closest"
        base = tex.outputs["Color"]
    else:
        rgb = nt.nodes.new("ShaderNodeRGB")
        rgb.outputs[0].default_value = (*srgb(color or (0.6, 0.6, 0.6)), 1)
        base = rgb.outputs[0]
    if team or team_attr:
        plain = base
        bw = nt.nodes.new("ShaderNodeRGBToBW")
        nt.links.new(base, bw.inputs["Color"])
        gain = nt.nodes.new("ShaderNodeMath")
        gain.operation = "MULTIPLY"
        gain.inputs[1].default_value = 1.6
        nt.links.new(bw.outputs["Val"], gain.inputs[0])
        mix = nt.nodes.new("ShaderNodeMix")
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 1.0
        mix.inputs["A"].default_value = (*srgb(TEAM), 1)
        nt.links.new(gain.outputs["Value"], mix.inputs["B"])
        base = mix.outputs["Result"]
    if not team:
        hs = nt.nodes.new("ShaderNodeHueSaturation")
        hs.inputs["Saturation"].default_value = SATURATION
        nt.links.new(plain if team_attr else base, hs.inputs["Color"])
        base = hs.outputs["Color"]
    if team_attr:  # per-face team parts: the mesh carries a corner attribute 0..1
        at = nt.nodes.new("ShaderNodeAttribute")
        at.attribute_name = team_attr
        sel = nt.nodes.new("ShaderNodeMix")
        sel.data_type = "RGBA"
        nt.links.new(at.outputs["Fac"], sel.inputs["Factor"])
        nt.links.new(base, sel.inputs["A"])
        nt.links.new(mix.outputs["Result"], sel.inputs["B"])
        base = sel.outputs["Result"]
    ramp = _ramp(nt, base)
    lit = nt.nodes.new("ShaderNodeMix")
    lit.data_type = "RGBA"
    lit.blend_type = "MULTIPLY"
    lit.inputs["Factor"].default_value = 1.0
    nt.links.new(base, lit.inputs["A"])
    nt.links.new(ramp.outputs["Color"], lit.inputs["B"])
    _emission(nt, lit.outputs["Result"], name)
    return m


def mask_material(name, white, image=None, attr=None):
    """Pass material for the team-mask render: white on team parts, else black.
    `image` (a mask texture) overrides `white`."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nt = m.node_tree
    nt.nodes.clear()
    if attr:
        at = nt.nodes.new("ShaderNodeAttribute")
        at.attribute_name = attr
        src = at.outputs["Color"]
    elif image is not None:
        tex = nt.nodes.new("ShaderNodeTexImage")
        tex.image = image
        tex.interpolation = "Closest"
        tex.image.colorspace_settings.name = "Non-Color"
        src = tex.outputs["Color"]
    else:
        rgb = nt.nodes.new("ShaderNodeRGB")
        rgb.outputs[0].default_value = (1, 1, 1, 1) if white else (0, 0, 0, 1)
        src = rgb.outputs[0]
    _emission(nt, src, name)
    return m


def toonify(meshes, team=lambda obj: False, team_attr=None):
    """Rebuild the materials of `meshes`. Returns {mesh: (toon, mask)} lists so
    `set_pass` can switch between the beauty and the mask render.

    `team(obj)` marks whole meshes as team colour (cape, flag, tabard);
    `team_attr` names a face-corner attribute (0..1) that marks parts of a mesh."""
    passes = {}
    for o in meshes:
        toons, masks = [], []
        for i, slot in enumerate(o.material_slots):
            old = slot.material
            img = None
            if old and old.use_nodes:
                img = next((n.image for n in old.node_tree.nodes if n.type == "TEX_IMAGE" and n.image), None)
            flat = None
            if img is None and old and old.use_nodes and "Principled BSDF" in old.node_tree.nodes:
                flat = tuple(old.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value[:3])
                flat = tuple(((x * 1.0) ** (1 / 2.2)) for x in flat)
            is_team = team(o)
            toons.append(toon_material(f"toon_{o.name}_{i}", img, flat, is_team, team_attr))
            masks.append(mask_material(f"mask_{o.name}_{i}", is_team, attr=team_attr))
        passes[o] = (toons, masks)
    set_pass(passes, 0)
    return passes


def set_pass(passes, which):
    """0 = beauty (toon materials), 1 = team mask."""
    for o, mats in passes.items():
        for slot, m in zip(o.material_slots, mats[which]):
            slot.material = m


# ------------------------------------------------------------ Pillow helpers


def outline(im, px=2):
    """Dark contour drawn outside the silhouette; `px` is in this image's pixels."""
    a = im.getchannel("A").point(lambda v: 255 if v > 40 else 0)
    grown = a.filter(ImageFilter.MaxFilter(2 * px + 1))
    base = Image.new("RGBA", im.size, OUTLINE + (0,))
    base.putalpha(grown)
    base.alpha_composite(im)
    return base


def downscale(im, ss):
    return im.resize((im.width // ss, im.height // ss), Image.LANCZOS)


def team_hue(rgb):
    """True when a pixel falls in the band the client recolours (hue 222 +-22..40
    degrees with some saturation; see docs/sprites.md)."""
    h, s, v = colorsys.rgb_to_hsv(*(c / 255 for c in rgb[:3]))
    return 200 <= h * 360 <= 262 and s > 0.3 and v > 0.2


def team_check(beauty, mask):
    """Returns (team_px, in_band_px, leaked_px): pixels painted as team parts,
    pixels the client would recolour, and recolourable pixels that are not
    team parts (they would turn into the player's colour by mistake)."""
    b, m = beauty.convert("RGBA"), mask.convert("L")
    team = band = leaked = 0
    for (r, g, bl, a), mv in zip(b.getdata(), m.getdata()):
        if a < 128:
            continue
        in_team = mv > 127
        in_band = team_hue((r, g, bl))
        team += in_team
        band += in_band
        leaked += in_band and not in_team
    return team, band, leaked


def ground_contact(img, name, cell_bottom_margin=3):
    """Rows of empty space between the lowest opaque pixel and the bottom of the
    image: a sprite that floats above its shadow fails the check."""
    a = img.getchannel("A").point(lambda v: 255 if v > 15 else 0)
    last = a.getbbox()[3]
    gap = img.height - last
    ok = gap <= cell_bottom_margin
    return ok, gap


def height_in_workers(img, worker_px):
    """Opaque height of a sprite in 'workers' (a standing worker is 1.0)."""
    a = img.getchannel("A").point(lambda v: 255 if v > 15 else 0)
    box = a.getbbox()
    return (box[3] - box[1]) / worker_px


def make_report_path(*parts):
    p = os.path.join(*parts)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    return p


__all__ = ["TEAM", "toonify", "set_pass", "outline", "downscale", "team_check", "ground_contact", "height_in_workers", "math"]
