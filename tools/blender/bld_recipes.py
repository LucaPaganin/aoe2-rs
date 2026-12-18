"""Own building models from primitives (no pack): one function per building,
selected by `recipe = "<name>"` in the manifest. Same method and criteria as the
house (docs/sprite-house.md, docs/sprite-buildings.md): gable or open front
towards the camera (south, -Y), a wide team-colour surface (roof, banners),
standing on the footprint, inside it. Metres; 1 tile = tile_m.

Each recipe returns the list of objects; the first one is a hidden slab that
sizes the footprint (the client paints the ground itself).
"""

import math

import soldier as S
from recipes import _poly_prism


def _footprint(size, tile, name):
    soil = S.box(name + "_soil", (size * tile * 0.96, size * tile * 0.96, 0.08), (0, 0, 0.04), S.mat(name + "_soil", (0.33, 0.24, 0.15), 0.95))
    soil.hide_render = True
    return soil


def _palette():
    return {
        "plaster": S.mat("b_plaster", (0.86, 0.78, 0.60), 0.95),
        "timber": S.mat("b_timber", (0.34, 0.21, 0.11), 0.85),
        "stone": S.mat("b_stone", (0.52, 0.50, 0.46), 0.9),
        "stone_l": S.mat("b_stone_l", (0.62, 0.60, 0.55), 0.9),
        "dark": S.mat("b_dark", (0.20, 0.12, 0.07), 0.9),
        "glass": S.mat("b_glass", (0.30, 0.38, 0.45), 0.4),
        "shut": S.mat("b_shutter", (0.45, 0.30, 0.15), 0.85),
        "wood": S.mat("b_wood", (0.55, 0.38, 0.2), 0.85),
        "wood_l": S.mat("b_wood_l", (0.68, 0.50, 0.30), 0.85),
        "iron": S.mat("b_iron", (0.22, 0.23, 0.25), 0.5, 0.6),
        "team": S.mat("team", S.TEAM, 0.75),
        "team_d": S.mat("team_dark", (0.15, 0.34, 0.70), 0.75),
        "sack": S.mat("b_sack", (0.72, 0.62, 0.42), 0.95),
        "straw": S.mat("b_straw", (0.80, 0.68, 0.30), 0.95),
        "brass": S.mat("b_brass", (0.8, 0.65, 0.2), 0.4, 0.6),
    }


def gable_roof(parts, P, cx, cy, W, D, H, rise, eave=0.34, courses=6):
    """Two team-colour slabs over walls of width W (x) and depth D (y) centred on
    (cx, cy), eaves at height H, ridge N-S, with darker shingle courses and a
    timber ridge beam. Returns the slope half-width."""
    half = W / 2 + eave
    ang = math.atan2(rise, half)
    L = math.hypot(half, rise)
    rl = D + 2 * eave
    for sx in (-1, 1):
        parts.append(S.box("roof", (L, rl, 0.14), (cx + sx * half / 2, cy, H - 0.02 + rise / 2 + 0.05), P["team"], rot=(0, sx * ang, 0)))
        ny = 3
        for k in range(courses):
            t = (k + 0.5) / courses
            xx = cx + sx * half * (1 - t)
            zz = H - 0.02 + rise * t + 0.13
            for i in range(ny):
                off = 0.5 if k % 2 else 0.0
                y0 = -rl / 2 + (i + off) * rl / ny
                seg = min(rl / ny * 0.985, rl / 2 - y0)
                if seg <= 0.1:
                    continue
                parts.append(S.box("shingle", (L / courses * 0.2, seg, 0.04), (xx, cy + y0 + seg / 2, zz), P["team_d"], rot=(0, sx * ang, 0)))
        parts.append(S.box("fascia", (0.05, rl, 0.12), (cx + sx * half, cy, H - 0.07), P["timber"]))
    parts.append(S.box("ridge", (0.17, rl + 0.1, 0.15), (cx, cy, H + rise + 0.07), P["timber"]))
    return half


def gable_walls(parts, mat, cx, cy, W, D, base, H, rise):
    """Walls and front gable in one pentagon prism (x, z) extruded along y."""
    hw = W / 2
    pts = [(cx - hw, base), (cx + hw, base), (cx + hw, H), (cx, H + rise * 0.92), (cx - hw, H)]
    parts.append(_poly_prism("walls", pts, cy - D / 2, cy + D / 2, mat))


def barge(parts, P, cx, f, W, H, rise):
    hw = W / 2
    ga = math.atan2(rise * 0.92, hw)
    gl = math.hypot(hw, rise * 0.92)
    for sx in (-1, 1):
        parts.append(S.box("barge", (gl, 0.14, 0.13), (cx + sx * hw / 2, f, H + rise * 0.92 / 2 + 0.02), P["timber"], rot=(0, sx * ga, 0)))


def banner(parts, P, x, y, z_top, w, h, mat=None):
    """A hanging banner (team colour by default) on a cross-pole, facing south."""
    mat = mat or P["team"]
    parts.append(S.box("banner_pole", (w + 0.16, 0.05, 0.05), (x, y - 0.03, z_top + 0.03), P["wood"]))
    parts.append(S.box("banner", (w, 0.04, h), (x, y - 0.03, z_top - h / 2), mat))
    parts.append(S.box("banner_tail", (w * 0.5, 0.04, h * 0.14), (x, y - 0.03, z_top - h - h * 0.05), P["team_d"]))


def build_barracks(size, spec):
    """Barracks: a stone drill hall, gable to the camera, wide double door with
    iron straps, arrow-slit windows, two team banners and a team-colour roof;
    yard with a weapon rack, a training dummy and a straw target."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "barracks")]
    W, D = spec.get("body", (5.0, 2.5))
    H = spec.get("wall_h", 2.5)
    rise = spec.get("rise", 1.0)
    cy = 0.2
    hw, hd = W / 2, D / 2
    f = cy - hd - 0.02
    fh = 0.28
    parts.append(S.box("footing", (W + 0.2, D + 0.2, fh), (0, cy, fh / 2), P["stone_l"]))
    gable_walls(parts, P["stone"], 0, cy, W, D, fh, H, rise)
    # stone courses on the facade: thin lighter bands
    for z in (0.75, 1.3, 1.85):
        parts.append(S.box("course", (W + 0.02, 0.03, 0.05), (0, f - 0.005, z), P["stone_l"]))
    for x in (-hw, hw):
        parts.append(S.box("post", (0.22, 0.22, H - fh + 0.04), (x, f, (H + fh) / 2), P["timber"]))
    parts.append(S.box("tie", (W + 0.1, 0.2, 0.18), (0, f, H - 0.06), P["timber"]))
    barge(parts, P, 0, f, W, H, rise)
    parts.append(S.box("kingpost", (0.14, 0.14, rise * 0.92 - 0.1), (0, f, H + rise * 0.92 / 2 - 0.05), P["timber"]))
    # double door
    dw, dh = 1.5, 1.65
    parts.append(S.box("door", (dw, 0.1, dh), (0, f - 0.01, fh + dh / 2), P["dark"]))
    parts.append(S.box("door_split", (0.05, 0.12, dh), (0, f - 0.02, fh + dh / 2), P["timber"]))
    for z in (0.5, 1.2):
        parts.append(S.box("strap", (dw - 0.1, 0.12, 0.07), (0, f - 0.025, fh + z), P["iron"]))
    for sx in (-1, 1):
        parts.append(S.box("doorframe", (0.14, 0.15, dh + 0.14), (sx * (dw / 2 + 0.07), f - 0.02, fh + dh / 2 + 0.07), P["timber"]))
    parts.append(S.box("lintel", (dw + 0.5, 0.18, 0.17), (0, f - 0.03, fh + dh + 0.13), P["timber"]))
    parts.append(S.box("step", (dw + 0.6, 0.55, 0.14), (0, f - 0.36, 0.07), P["stone_l"]))
    # arrow slits and one small loft window
    for sx in (-1, 1):
        for dx in (1.35, 2.0):
            parts.append(S.box("slit", (0.12, 0.08, 0.7), (sx * (dw / 2 + dx * 0.78 + 0.2), f, 1.35), P["dark"]))
    parts.append(S.box("loft", (0.4, 0.09, 0.36), (0, f, H + 0.38), P["dark"]))
    # banners either side of the door, hung from the tie beam
    for sx in (-1, 1):
        banner(parts, P, sx * (dw / 2 + 0.85), f - 0.09, H - 0.12, 0.5, 1.15)
    gable_roof(parts, P, 0, cy, W, D, H, rise)
    # yard (south of the facade): weapon rack with spears, dummy, straw target
    yz = f - 0.95
    rx = -hw * 0.72
    for dx in (-0.5, 0.5):
        parts.append(S.box("rack_post", (0.09, 0.09, 1.0), (rx + dx, yz, 0.5), P["wood"]))
    parts.append(S.box("rack_bar", (1.2, 0.08, 0.08), (rx, yz, 0.95), P["wood"]))
    parts.append(S.box("rack_bar", (1.2, 0.08, 0.08), (rx, yz, 0.45), P["wood"]))
    for k in range(5):
        px = rx - 0.4 + k * 0.2
        parts.append(S.cyl("spear", 0.025, 1.7, (px, yz + 0.03, 0.88), P["wood_l"], rot=(0.0, 0.08 * (k - 2), 0), verts=5))
        parts.append(S.cyl("spearhead", 0.045, 0.16, (px + 0.0, yz + 0.03, 1.77 + 0.0), P["iron"], verts=4, r2=0.0))
    dx0 = hw * 0.72
    parts.append(S.cyl("dummy_post", 0.07, 1.4, (dx0, yz, 0.7), P["wood"], verts=6))
    parts.append(S.box("dummy_arm", (0.8, 0.07, 0.08), (dx0, yz, 1.15), P["wood"]))
    parts.append(S.sphere("dummy_head", 0.15, (dx0, yz, 1.5), P["sack"], seg=8))
    parts.append(S.box("dummy_body", (0.34, 0.2, 0.45), (dx0, yz, 1.0), P["straw"]))
    tx = dx0 - 1.15
    parts.append(S.cyl("target", 0.4, 0.07, (tx, yz + 0.4, 0.8), P["straw"], rot=(math.pi / 2, 0, 0), verts=14))
    parts.append(S.cyl("target_r", 0.26, 0.08, (tx, yz + 0.35, 0.8), P["team"], rot=(math.pi / 2, 0, 0), verts=14))
    parts.append(S.cyl("target_c", 0.1, 0.09, (tx, yz + 0.34, 0.8), P["sack"], rot=(math.pi / 2, 0, 0), verts=10))
    for dxl in (-0.25, 0.25):
        parts.append(S.box("target_leg", (0.07, 0.07, 0.85), (tx + dxl, yz + 0.62, 0.42), P["wood"], rot=(0.0, 0, 0)))
    return parts


def build_townhall(size, spec):
    """Town hall: the grandest building. Stone ground floor and plaster upper
    floor, gable to the camera, a porch with its own team-colour gable on two
    posts, a square timber bell tower on the ridge with a pyramid team roof and
    a pennant, shuttered windows in two rows, banner and steps."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "townhall")]
    W, D = spec.get("body", (5.0, 2.0))
    H = spec.get("wall_h", 2.9)
    rise = spec.get("rise", 1.0)
    cy = 0.3
    hw, hd = W / 2, D / 2
    f = cy - hd - 0.02
    fh = 0.3
    sh = 1.45  # stone ground floor height
    parts.append(S.box("footing", (W + 0.2, D + 0.2, fh), (0, cy, fh / 2), P["stone_l"]))
    gable_walls(parts, P["plaster"], 0, cy, W, D, fh, H, rise)
    parts.append(S.box("stone_floor", (W + 0.04, D + 0.04, sh - fh), (0, cy, (sh + fh) / 2), P["stone"]))
    parts.append(S.box("floor_beam", (W + 0.14, 0.2, 0.15), (0, f - 0.01, sh + 0.04), P["timber"]))
    for x in (-hw, hw, -hw / 2, hw / 2):
        parts.append(S.box("post", (0.16, 0.16, H - sh + 0.02), (x, f, (H + sh) / 2), P["timber"]))
    for x in (-hw, hw):
        parts.append(S.box("post", (0.2, 0.2, sh - fh + 0.04), (x, f, (sh + fh) / 2), P["stone_l"]))
    parts.append(S.box("tie", (W + 0.1, 0.17, 0.15), (0, f, H - 0.05), P["timber"]))
    barge(parts, P, 0, f, W, H, rise)
    parts.append(S.box("kingpost", (0.12, 0.14, rise * 0.92 - 0.1), (0, f, H + rise * 0.92 / 2 - 0.05), P["timber"]))
    # ground floor windows (arched look: dark box with a stone lintel) and upper shuttered windows
    for sx in (-1, 1):
        for dx in (0.95, 1.85):
            wx = sx * dx * 1.0
            if abs(wx) < 0.7:
                continue
            parts.append(S.box("win_lo", (0.4, 0.09, 0.5), (wx * 1.0 + sx * 0.0, f, 0.85), P["glass"]))
            parts.append(S.box("win_lo_l", (0.52, 0.11, 0.08), (wx, f - 0.01, 1.15), P["stone_l"]))
        for dx in (0.65, 1.75):
            wx = sx * dx
            parts.append(S.box("win_up", (0.42, 0.09, 0.5), (wx, f, 2.2), P["glass"]))
            parts.append(S.box("win_fr", (0.54, 0.11, 0.06), (wx, f - 0.015, 2.47), P["timber"]))
            parts.append(S.box("win_fr", (0.54, 0.11, 0.06), (wx, f - 0.015, 1.93), P["timber"]))
            for s2 in (-1, 1):
                parts.append(S.box("shutter", (0.17, 0.06, 0.58), (wx + s2 * 0.32, f - 0.025, 2.2), P["shut"]))
    parts.append(S.box("loft", (0.4, 0.09, 0.36), (0, f, H + 0.34), P["glass"]))
    # porch: two stone columns, a small team-colour gable, steps, double door
    pw, pd = 1.9, 0.6
    pz = 1.7  # porch eave height
    px_y = f - pd / 2
    dw, dh = 1.15, 1.5
    parts.append(S.box("door", (dw, 0.1, dh), (0, f - 0.02, fh + dh / 2), P["dark"]))
    parts.append(S.box("door_split", (0.05, 0.12, dh), (0, f - 0.03, fh + dh / 2), P["timber"]))
    parts.append(S.box("door_arch", (dw + 0.3, 0.16, 0.16), (0, f - 0.03, fh + dh + 0.08), P["stone_l"]))
    parts.append(S.box("porch_floor", (pw + 0.4, pd + 0.5, 0.14), (0, f - pd / 2 - 0.1, 0.07), P["stone_l"]))
    parts.append(S.box("step", (pw + 0.9, 0.5, 0.1), (0, f - pd - 0.35, 0.05), P["stone_l"]))
    for sx in (-1, 1):
        parts.append(S.cyl("column", 0.13, pz - 0.1, (sx * pw / 2, f - pd, pz / 2 + 0.07), P["stone_l"], verts=8))
        parts.append(S.box("capital", (0.34, 0.34, 0.1), (sx * pw / 2, f - pd, pz), P["stone"]))
    parts.append(S.box("porch_beam", (pw + 0.5, 0.2, 0.18), (0, f - pd, pz + 0.1), P["timber"]))
    # a flat team-colour pediment panel on the wall above the door (a roof over the porch would hide the door)
    parts.append(S.box("pediment", (pw + 0.2, 0.06, 0.32), (0, f - 0.05, fh + dh + 0.42), P["team"]))
    gable_roof(parts, P, 0, cy, W, D, H, rise)
    # bell tower on the ridge
    tz0 = H + rise * 0.6
    tw = 1.15
    ty = cy - 0.1
    th = 1.45
    parts.append(S.box("tower", (tw, tw, th), (0, ty, tz0 + th / 2), P["plaster"]))
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(S.box("tower_post", (0.12, 0.12, th), (sx * tw / 2, ty + sy * tw / 2, tz0 + th / 2), P["timber"]))
    parts.append(S.box("tower_arch", (0.5, 0.06, 0.62), (0, ty - tw / 2 - 0.01, tz0 + th * 0.58), P["dark"]))
    parts.append(S.sphere("bell", 0.16, (0, ty - tw / 2 + 0.02, tz0 + th * 0.45), P["brass"], scale=(1, 1, 1.15), seg=8))
    parts.append(S.box("tower_belt", (tw + 0.12, tw + 0.12, 0.1), (0, ty, tz0 + th), P["timber"]))
    parts.append(S.cyl("tower_roof", tw * 0.86, 1.0, (0, ty, tz0 + th + 0.5), P["team"], rot=(0, 0, math.pi / 4), verts=4, r2=0.0))
    parts.append(S.cyl("pennant_pole", 0.03, 0.6, (0, ty, tz0 + th + 1.2), P["wood"], verts=5))
    parts.append(S.box("pennant", (0.5, 0.03, 0.26), (0.27, ty, tz0 + th + 1.35), P["team"]))
    # banners flanking the porch, hanging from the floor beam
    for sx in (-1, 1):
        banner(parts, P, sx * 1.55, f - 0.09, sh + 0.0, 0.48, 1.0)
    return parts


def build_lumbercamp(size, spec):
    """Lumber camp: an open lean-to shed with a team-colour roof sloping towards
    the camera, plank back wall, log stacks, a sawbuck with a half-cut log, a
    chopping block with an axe, and logs and planks laid about."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "lumber")]
    hx = 1.7
    y_f, y_b = 0.5, 1.6  # front and back post rows: the shed covers the north half only
    z_front, z_back = 1.75, 2.2
    hy = (y_f + y_b) / 2
    for sx in (-1, 1):
        parts.append(S.box("post_f", (0.16, 0.16, z_front), (sx * hx, y_f, z_front / 2), P["timber"]))
        parts.append(S.box("post_b", (0.16, 0.16, z_back), (sx * hx, y_b, z_back / 2), P["timber"]))
    for i in range(8):
        x = -hx + 0.1 + i * (2 * hx - 0.2) / 7
        parts.append(S.box("plank", (0.36, 0.07, z_back - 0.2), (x, y_b + 0.02, (z_back - 0.2) / 2 + 0.05), P["wood"] if i % 2 else P["wood_l"]))
    ang = math.atan2(z_back - z_front, y_b - y_f)
    rl = math.hypot(y_b - y_f + 0.8, z_back - z_front)
    parts.append(S.box("beam_f", (2 * hx + 0.4, 0.14, 0.14), (0, y_f, z_front - 0.05), P["timber"]))
    parts.append(S.box("beam_b", (2 * hx + 0.4, 0.14, 0.14), (0, y_b, z_back - 0.05), P["timber"]))
    parts.append(S.box("roof", (2 * hx + 0.8, rl, 0.14), (0, hy - 0.05, (z_front + z_back) / 2 + 0.08), P["team"], rot=(ang, 0, 0)))
    for k in range(3):
        t = (k + 0.5) / 3
        yy = y_f - 0.35 + t * (y_b - y_f + 0.7)
        zz = z_front + (yy - y_f) / (y_b - y_f) * (z_back - z_front) + 0.16
        parts.append(S.box("shingle", (2 * hx + 0.8, 0.16, 0.04), (0, yy, zz), P["team_d"], rot=(ang, 0, 0)))
    # logs stacked at the back-left under the roof
    for k in range(3):
        for j in range(4 - k):
            parts.append(S.cyl("stack_log", 0.14, 1.5, (-hx * 0.45 + (j - (3 - k) / 2) * 0.29 - 0.2, y_b - 0.35, 0.16 + k * 0.25), P["wood"], rot=(math.pi / 2, 0, 0), verts=8))
            parts.append(S.cyl("stack_end", 0.115, 0.03, (-hx * 0.45 + (j - (3 - k) / 2) * 0.29 - 0.2, y_b - 1.1, 0.16 + k * 0.25), P["wood_l"], rot=(math.pi / 2, 0, 0), verts=8))
    # plank pile at the back right
    for k in range(6):
        parts.append(S.box("plank_pile", (1.1, 0.5, 0.07), (hx * 0.55, y_b - 0.5, 0.08 + k * 0.08), P["wood_l"], rot=(0, 0, 0.04 * k)))
    # sawbuck (X-frame) with a log on it, a saw
    sx0, sy0 = 0.15, -0.75
    for dy in (-0.45, 0.45):
        for s2 in (-1, 1):
            parts.append(S.box("buck_leg", (0.09, 0.09, 1.0), (sx0 + dy, sy0, 0.45), P["wood"], rot=(0, s2 * 0.45, 0)))
    parts.append(S.cyl("buck_log", 0.17, 2.0, (sx0, sy0, 0.74), P["wood"], rot=(0, math.pi / 2, 0), verts=8))
    parts.append(S.cyl("buck_end", 0.14, 0.03, (sx0 + 1.01, sy0, 0.74), P["wood_l"], rot=(0, math.pi / 2, 0), verts=8))
    parts.append(S.box("saw", (0.9, 0.02, 0.18), (sx0 - 0.25, sy0 - 0.2, 0.96), P["iron"], rot=(0, 0, 0.1)))
    # chopping block and axe in front-right, a split log lying nearby
    bx, by = hx * 0.75, -1.0
    parts.append(S.cyl("block", 0.3, 0.42, (bx, by, 0.21), P["wood"], verts=10))
    parts.append(S.cyl("block_top", 0.27, 0.03, (bx, by, 0.43), P["wood_l"], verts=10))
    parts.append(S.cyl("axe_handle", 0.025, 0.7, (bx + 0.02, by, 0.78), P["wood_l"], rot=(0, 0.35, 0), verts=5))
    parts.append(S.box("axe_head", (0.2, 0.04, 0.16), (bx - 0.07, by, 1.08), P["iron"], rot=(0, 0.35, 0)))
    parts.append(S.cyl("lying_log", 0.14, 1.2, (-hx * 0.9, -1.0, 0.14), P["wood"], rot=(0, math.pi / 2, 0.3), verts=8))
    parts.append(S.cyl("lying_log", 0.12, 0.9, (-hx * 0.5, -1.45, 0.12), P["wood"], rot=(0, math.pi / 2, -0.2), verts=8))
    # team colour: a pennant on the front-left post
    parts.append(S.box("pennant", (0.5, 0.03, 0.28), (-hx + 0.3, y_f - 0.1, z_front + 0.1), P["team"]))
    return parts


def _fence(parts, P, x0, x1, y, step=0.9):
    n = max(1, int(round((x1 - x0) / step)))
    for i in range(n + 1):
        parts.append(S.box("fence_post", (0.1, 0.1, 1.0), (x0 + i * (x1 - x0) / n, y, 0.5), P["wood"]))
    for z in (0.35, 0.78):
        parts.append(S.box("fence_rail", (x1 - x0, 0.06, 0.08), ((x0 + x1) / 2, y, z), P["wood_l"]))


def _rocks(parts, specs, mat, mat2):
    for i, (x, y, z, r, sx, sy, sz) in enumerate(specs):
        parts.append(S.sphere("rock", r, (x, y, z), mat if i % 2 else mat2, scale=(sx, sy, sz), seg=6))


def build_mill(size, spec):
    """Mill: an octagonal stone tower, slightly tapered, with a team-colour
    conical cap, a plank door, small windows, sacks and a millstone. The client
    draws the turning sails at the hub (art.rs MILL_HUB): this recipe leaves a
    wooden axle stub there and reports the hub (see buildings.py)."""
    from mathutils import Vector

    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "mill")]
    r0, r1, h = 1.25, 0.85, 2.7
    rot = (0, 0, math.pi / 8)  # a flat face towards the camera
    parts.append(S.cyl("mill_base", r0 + 0.08, 0.3, (0, 0, 0.15), P["stone_l"], rot=rot, verts=8))
    parts.append(S.cyl("mill_tower", r0, h, (0, 0, h / 2 + 0.1), P["plaster"], rot=rot, verts=8, r2=r1))
    for z in (0.9, 1.6, 2.3):  # timber bands
        r = r0 + (r1 - r0) * (z / h)
        parts.append(S.cyl("mill_band", r + 0.03, 0.09, (0, 0, z + 0.1), P["timber"], rot=rot, verts=8, r2=r + 0.03))
    ztop = h + 0.1
    parts.append(S.cyl("mill_eave", r1 + 0.2, 0.12, (0, 0, ztop + 0.04), P["timber"], rot=rot, verts=8))
    parts.append(S.cyl("mill_cap", r1 + 0.3, 1.05, (0, 0, ztop + 0.6), P["team"], rot=rot, verts=8, r2=0.0))
    parts.append(S.cyl("mill_cap_tip", 0.07, 0.3, (0, 0, ztop + 1.2), P["timber"], verts=5))
    apo = lambda r: r * math.cos(math.pi / 8)  # distance from the axis to a flat face
    fy = -apo(r0) - 0.01
    dw, dh = 0.8, 1.25
    parts.append(S.box("mill_door", (dw, 0.1, dh), (0, fy - 0.0, 0.1 + dh / 2), P["dark"]))
    for sx in (-1, 1):
        parts.append(S.box("mill_doorframe", (0.1, 0.13, dh + 0.1), (sx * (dw / 2 + 0.05), fy - 0.01, 0.1 + dh / 2 + 0.05), P["timber"]))
    parts.append(S.box("mill_lintel", (dw + 0.34, 0.16, 0.13), (0, fy - 0.02, 0.1 + dh + 0.1), P["timber"]))
    parts.append(S.box("mill_step", (dw + 0.4, 0.4, 0.1), (0, fy - 0.26, 0.05), P["stone_l"]))
    zh = 2.05
    ra = r0 + (r1 - r0) * (zh / h)
    for dx in (-0.5, 0.5):  # small windows beside the hub
        parts.append(S.box("mill_win", (0.22, 0.08, 0.3), (dx * 0.9, -apo(ra) - 0.02, 1.35), P["glass"]))
    # the axle and the hub boss, where the client's sails turn
    hz = 2.35
    rh = r0 + (r1 - r0) * (hz / h)
    hy = -apo(rh) - 0.02
    parts.append(S.box("mill_axle", (0.2, 0.34, 0.2), (0, hy - 0.12, hz + 0.1), P["wood"]))
    spec["_hub"] = Vector((0, hy - 0.3, hz + 0.1))
    # sacks, a millstone leaning on the wall, a barrel
    for i, (x, y) in enumerate([(0.95, fy - 0.4), (1.25, fy - 0.15), (1.15, fy - 0.62)]):
        parts.append(S.sphere("sack", 0.22, (x, y, 0.22), P["sack"], scale=(1, 0.9, 1.15), seg=8))
    parts.append(S.cyl("millstone", 0.42, 0.14, (-1.1, fy - 0.2, 0.42), P["stone"], rot=(math.pi / 2 - 0.3, 0, 0), verts=14))
    parts.append(S.cyl("barrel", 0.24, 0.5, (-0.75, fy - 0.7, 0.25), P["wood"], verts=10))
    parts.append(S.box("pennant_pole", (0.05, 0.05, 0.5), (1.0, 0.7, ztop + 0.15), P["wood"]))
    return parts


def build_miningcamp(size, spec):
    """Mining camp: a rock face at the back with a timbered mine portal, a rail
    and an ore cart in front, an ore pile and a small tool hut with a
    team-colour gable roof; pickaxes against the hut."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "mining")]
    rock = S.mat("m_rock", (0.46, 0.45, 0.43), 0.95)
    rock2 = S.mat("m_rock2", (0.38, 0.37, 0.36), 0.95)
    ore = S.mat("m_ore", (0.72, 0.52, 0.22), 0.6, 0.3)
    _rocks(parts, [(-0.25, 1.2, 0.5, 0.75, 1.5, 0.9, 0.85), (0.55, 1.4, 0.6, 0.7, 1.3, 0.9, 0.9), (-1.0, 1.0, 0.4, 0.6, 1.2, 1.0, 0.8)], rock, rock2)
    # portal in the rock face
    px, py = -0.2, 0.6
    parts.append(S.box("portal_dark", (1.0, 0.3, 1.15), (px, py + 0.1, 0.62), P["dark"]))
    for sx in (-1, 1):
        parts.append(S.box("portal_post", (0.17, 0.2, 1.35), (px + sx * 0.6, py - 0.05, 0.68), P["timber"]))
    parts.append(S.box("portal_beam", (1.55, 0.22, 0.17), (px, py - 0.05, 1.38), P["timber"]))
    parts.append(S.box("portal_cap", (1.2, 0.2, 0.1), (px, py - 0.05, 1.52), P["timber"]))
    # rail from the portal south, with ties, and a loaded cart
    for sx in (-0.22, 0.22):
        parts.append(S.box("rail", (0.05, 2.1, 0.05), (px + sx, py - 0.9, 0.1), P["iron"]))
    for k in range(7):
        parts.append(S.box("tie", (0.7, 0.1, 0.05), (px, py + 0.0 - k * 0.3, 0.05), P["wood"]))
    cy0 = py - 1.0
    parts.append(S.box("cart", (0.62, 0.9, 0.34), (px, cy0, 0.4), P["wood"]))
    parts.append(S.box("cart_band", (0.66, 0.94, 0.07), (px, cy0, 0.55), P["iron"]))
    for i, (dx, dy, r) in enumerate([(-0.1, 0.1, 0.17), (0.12, -0.15, 0.15), (0.05, 0.25, 0.13), (-0.12, -0.2, 0.14)]):
        parts.append(S.sphere("cart_ore", r, (px + dx, cy0 + dy, 0.62 + r * 0.4), ore if i % 2 else rock, seg=6))
    for sx in (-1, 1):
        for dy in (-0.28, 0.28):
            parts.append(S.cyl("wheel", 0.15, 0.06, (px + sx * 0.34, cy0 + dy, 0.17), P["iron"], rot=(0, math.pi / 2, 0), verts=10))
    # ore pile at the right
    _rocks(parts, [(1.15, 0.2, 0.18, 0.28, 1.3, 1.0, 0.8), (1.45, 0.05, 0.14, 0.22, 1.0, 1.0, 0.8), (0.95, -0.05, 0.12, 0.2, 1.0, 1.0, 0.7), (1.3, 0.45, 0.12, 0.2, 1.0, 1.0, 0.7)], ore, rock)
    # tool hut with a team gable roof at the right-back
    hx0, hy0 = 1.2, 0.95
    W, D, H, rise = 1.5, 1.2, 1.15, 0.5
    gable_walls(parts, P["plaster"], hx0, hy0, W, D, 0.05, H, rise)
    fh = hy0 - D / 2 - 0.02
    for sx in (-1, 1):
        parts.append(S.box("hut_post", (0.12, 0.12, H), (hx0 + sx * W / 2, fh, H / 2 + 0.03), P["timber"]))
    parts.append(S.box("hut_door", (0.42, 0.08, 0.85), (hx0 + 0.25, fh - 0.01, 0.48), P["dark"]))
    parts.append(S.box("hut_win", (0.26, 0.08, 0.26), (hx0 - 0.38, fh - 0.01, 0.7), P["glass"]))
    barge(parts, P, hx0, fh, W, H, rise)
    gable_roof(parts, P, hx0, hy0, W, D, H, rise, eave=0.22, courses=3)
    for k in range(2):  # pickaxes leaning on the hut's front-left
        parts.append(S.cyl("pick_h", 0.022, 0.9, (hx0 - 0.75 - k * 0.12, fh - 0.12, 0.45), P["wood_l"], rot=(0.15, 0.12 + 0.2 * k, 0), verts=5))
        parts.append(S.box("pick_head", (0.3, 0.04, 0.05), (hx0 - 0.8 - k * 0.12 - 0.04 * k, fh - 0.14, 0.88), P["iron"]))
    return parts


def build_smithy(size, spec):
    """Smithy: a compact stone forge house, gable to the camera, with a glowing
    forge opening and a tall stone chimney, a door, a barrel, a grindstone and an
    anvil on a stump in front; team-colour roof."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "smithy")]
    W, D = spec.get("body", (3.2, 1.8))
    H = spec.get("wall_h", 2.1)
    rise = spec.get("rise", 0.8)
    cy = 0.25
    hw, hd = W / 2, D / 2
    f = cy - hd - 0.02
    fh = 0.22
    glow = S.mat("smithy_glow", (1.0, 0.45, 0.1), 0.5)
    parts.append(S.box("footing", (W + 0.16, D + 0.16, fh), (0, cy, fh / 2), P["stone_l"]))
    gable_walls(parts, P["stone"], 0, cy, W, D, fh, H, rise)
    for z in (0.7, 1.2, 1.7):
        parts.append(S.box("course", (W + 0.02, 0.03, 0.05), (0, f - 0.005, z), P["stone_l"]))
    for x in (-hw, hw):
        parts.append(S.box("post", (0.18, 0.18, H - fh + 0.04), (x, f, (H + fh) / 2), P["timber"]))
    parts.append(S.box("tie", (W + 0.1, 0.17, 0.15), (0, f, H - 0.05), P["timber"]))
    barge(parts, P, 0, f, W, H, rise)
    parts.append(S.box("kingpost", (0.12, 0.14, rise * 0.92 - 0.1), (0, f, H + rise * 0.92 / 2 - 0.05), P["timber"]))
    # forge opening (left): stone surround, glow, a hanging hood
    fx = -0.8
    parts.append(S.box("forge_surround", (1.1, 0.14, 0.95), (fx, f - 0.01, fh + 0.48), P["stone_l"]))
    parts.append(S.box("forge_glow", (0.78, 0.1, 0.55), (fx, f - 0.07, fh + 0.4), glow))
    parts.append(S.box("forge_hood", (1.2, 0.2, 0.14), (fx, f - 0.04, fh + 1.0), P["iron"]))
    # door (right)
    dx0, dw, dh = 0.85, 0.8, 1.35
    parts.append(S.box("door", (dw, 0.1, dh), (dx0, f - 0.01, fh + dh / 2), P["dark"]))
    for sx in (-1, 1):
        parts.append(S.box("doorframe", (0.1, 0.13, dh + 0.1), (dx0 + sx * (dw / 2 + 0.05), f - 0.015, fh + dh / 2 + 0.05), P["timber"]))
    parts.append(S.box("lintel", (dw + 0.32, 0.16, 0.13), (dx0, f - 0.02, fh + dh + 0.1), P["timber"]))
    parts.append(S.box("loft", (0.36, 0.09, 0.32), (0, f, H + 0.3), P["dark"]))
    gable_roof(parts, P, 0, cy, W, D, H, rise)
    half = hw + 0.34
    ch_x = hw * 0.55
    ch_h = rise * (1 - ch_x / half) + 0.4
    parts.append(S.box("chimney", (0.45, 0.45, ch_h + 0.4), (ch_x, cy + hd * 0.35, H - 0.1 + (ch_h + 0.4) / 2), P["stone"]))
    parts.append(S.box("chimney_cap", (0.58, 0.58, 0.1), (ch_x, cy + hd * 0.35, H - 0.1 + ch_h + 0.45), P["stone_l"]))
    # yard: anvil on a stump, barrel, grindstone
    ax, ay = -0.2, f - 0.85
    parts.append(S.cyl("stump", 0.24, 0.5, (ax, ay, 0.25), P["wood"], verts=9))
    parts.append(S.box("anvil_body", (0.5, 0.24, 0.16), (ax, ay, 0.58), P["iron"]))
    parts.append(S.box("anvil_top", (0.62, 0.3, 0.1), (ax, ay, 0.7), P["iron"]))
    parts.append(S.cyl("anvil_horn", 0.05, 0.28, (ax + 0.42, ay, 0.7), P["iron"], rot=(0, math.pi / 2, 0), verts=6, r2=0.02))
    parts.append(S.cyl("barrel", 0.26, 0.55, (hw * 0.85, f - 0.7, 0.28), P["wood"], verts=10))
    parts.append(S.cyl("barrel_top", 0.22, 0.03, (hw * 0.85, f - 0.7, 0.56), S.mat("b_water", (0.25, 0.36, 0.5), 0.3), verts=10))
    parts.append(S.cyl("grindstone", 0.33, 0.12, (-hw * 0.95, f - 0.8, 0.4), P["stone_l"], rot=(0, math.pi / 2, 0), verts=14))
    for sx in (-1, 1):
        parts.append(S.box("grind_leg", (0.07, 0.07, 0.4), (-hw * 0.95 + sx * 0.1, f - 0.8, 0.2), P["wood"]))
    return parts


def build_stable(size, spec):
    """Stable: a long plank barn, gable to the camera, with two half-doors, a hay
    loft door, hay bales, a water trough and a fence round the yard; team-colour roof."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "stable")]
    W, D = spec.get("body", (5.0, 2.2))
    H = spec.get("wall_h", 2.3)
    rise = spec.get("rise", 1.0)
    cy = 0.5
    hw, hd = W / 2, D / 2
    f = cy - hd - 0.02
    fh = 0.2
    parts.append(S.box("footing", (W + 0.16, D + 0.16, fh), (0, cy, fh / 2), P["stone"]))
    gable_walls(parts, P["wood"], 0, cy, W, D, fh, H, rise)
    n = 20
    for i in range(n + 1):  # plank seams
        x = -hw + i * W / n
        parts.append(S.box("seam", (0.035, 0.03, H - fh + (rise * 0.92 * (1 - abs(x) / hw) if True else 0)), (x, f, fh + (H - fh + rise * 0.92 * (1 - abs(x) / hw)) / 2), P["timber"]))
    for x in (-hw, hw):
        parts.append(S.box("post", (0.2, 0.2, H - fh + 0.04), (x, f - 0.02, (H + fh) / 2), P["timber"]))
    parts.append(S.box("tie", (W + 0.1, 0.18, 0.16), (0, f - 0.02, H - 0.06), P["timber"]))
    barge(parts, P, 0, f - 0.02, W, H, rise)
    # two stalls with half-doors
    for sx in (-1, 1):
        x = sx * 1.35
        parts.append(S.box("stall_open", (1.0, 0.1, 0.75), (x, f - 0.01, 1.45), P["dark"]))
        parts.append(S.box("stall_door", (1.0, 0.1, 0.9), (x, f - 0.02, 0.75), P["wood_l"]))
        for dx in (-0.5, 0.5):
            parts.append(S.box("stall_frame", (0.1, 0.13, 1.95), (x + dx, f - 0.025, 1.05), P["timber"]))
        parts.append(S.box("stall_frame", (1.2, 0.13, 0.1), (x, f - 0.025, 1.95), P["timber"]))
        parts.append(S.box("stall_brace", (1.0, 0.12, 0.07), (x, f - 0.03, 0.75), P["timber"]))
    # hay loft door in the gable, with hay
    parts.append(S.box("loft", (0.6, 0.1, 0.6), (0, f - 0.01, H + 0.3), P["dark"]))
    parts.append(S.box("loft_hay", (0.5, 0.12, 0.2), (0, f - 0.03, H + 0.17), P["straw"]))
    parts.append(S.box("loft_frame", (0.76, 0.13, 0.09), (0, f - 0.025, H + 0.66), P["timber"]))
    # a central double door? no: a team banner between the stalls
    banner(parts, P, 0, f - 0.05, 1.8, 0.45, 0.95)
    gable_roof(parts, P, 0, cy, W, D, H, rise)
    # hay bales (right), trough (left), fence along the yard
    for i, (x, y, z) in enumerate([(hw * 0.7, f - 0.55, 0.2), (hw * 0.7 + 0.5, f - 0.55, 0.2), (hw * 0.7 + 0.25, f - 0.55, 0.6)]):
        parts.append(S.box("bale", (0.5, 0.45, 0.38), (x, y, z), P["straw"]))
        parts.append(S.box("bale_band", (0.52, 0.06, 0.4), (x, y, z), P["wood"]))
    tx, ty = -hw * 0.7, f - 0.7
    parts.append(S.box("trough", (1.2, 0.4, 0.3), (tx, ty, 0.2), P["wood"]))
    parts.append(S.box("trough_water", (1.08, 0.3, 0.04), (tx, ty, 0.35), S.mat("b_water", (0.25, 0.36, 0.5), 0.3)))
    yf = -2.7
    _fence(parts, P, -hw - 0.1, -0.9, yf)
    _fence(parts, P, 0.9, hw + 0.1, yf)
    return parts


def build_siegeworkshop(size, spec):
    """Siege workshop: a lean-to shed on posts with a team-colour roof at the
    back, and a catapult being built in the yard (frame, wheels, throwing arm,
    bucket), with boulders, logs and a rope coil."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "siege")]
    W, D = spec.get("body", (4.4, 2.0))
    H = spec.get("wall_h", 2.5)
    rise = spec.get("rise", 0.9)
    cy = 0.9
    hw, hd = W / 2, D / 2
    f = cy - hd - 0.02
    fh = 0.22
    parts.append(S.box("footing", (W + 0.2, D + 0.2, fh), (0, cy, fh / 2), P["stone"]))
    gable_walls(parts, P["wood"], 0, cy, W, D, fh, H, rise)
    for i in range(22):  # plank seams
        x = -hw + (i + 0.5) * W / 22
        top = H - fh + rise * 0.92 * max(0.0, 1 - abs(x) / hw)
        parts.append(S.box("seam", (0.03, 0.03, top), (x, f, fh + top / 2), P["timber"]))
    for x in (-hw, hw):
        parts.append(S.box("post", (0.24, 0.24, H - fh + 0.04), (x, f - 0.02, (H + fh) / 2), P["timber"]))
    parts.append(S.box("tie", (W + 0.1, 0.2, 0.18), (0, f - 0.02, H - 0.06), P["timber"]))
    barge(parts, P, 0, f - 0.02, W, H, rise)
    # a wide open bay: dark opening, timber frame, a hoist beam with a rope and a hook above
    ow, oh = 2.5, 1.85
    parts.append(S.box("bay", (ow, 0.1, oh), (0, f - 0.01, fh + oh / 2), P["dark"]))
    for sx in (-1, 1):
        parts.append(S.box("bay_post", (0.2, 0.22, oh + 0.1), (sx * (ow / 2 + 0.1), f - 0.03, fh + oh / 2 + 0.05), P["timber"]))
    parts.append(S.box("bay_beam", (ow + 0.6, 0.22, 0.2), (0, f - 0.03, fh + oh + 0.1), P["timber"]))
    parts.append(S.box("hoist", (0.16, 0.9, 0.16), (0, f - 0.45, H - 0.1), P["timber"]))
    parts.append(S.box("hoist_rope", (0.03, 0.03, 0.7), (0, f - 0.85, H - 0.5), S.mat("b_rope", (0.7, 0.6, 0.4), 0.9)))
    parts.append(S.box("hoist_hook", (0.1, 0.05, 0.1), (0, f - 0.85, H - 0.9), P["iron"]))
    parts.append(S.box("loft", (0.5, 0.1, 0.45), (0, f - 0.02, H + 0.3), P["dark"]))
    for sx in (-1, 1):  # team banners flanking the bay
        banner(parts, P, sx * 1.95, f - 0.1, fh + oh - 0.1, 0.45, 1.0)
    gable_roof(parts, P, 0, cy, W, D, H, rise)
    for k in range(3):  # logs stacked against the east wall, barrel by the west one
        for j in range(3 - k):
            parts.append(S.cyl("stack_log", 0.14, 1.3, (hw + 0.35 + 0.0, f + 0.2 + j * 0.0, 0.0 + 0.16 + k * 0.26), P["wood"], rot=(math.pi / 2, 0, 0), verts=8) if False else S.cyl("stack_log", 0.14, 1.3, (hw - 0.25 + 0.0 + (j - (2 - k) / 2) * 0.29 - 0.2, f - 0.45, 0.16 + k * 0.25), P["wood"], rot=(0, math.pi / 2, 0), verts=8))
    parts.append(S.cyl("barrel", 0.26, 0.58, (-hw + 0.3, f - 0.45, 0.3), P["wood"], verts=10))
    # catapult in the yard (built, then scaled up about its centre)
    first_cat = len(parts)
    cx, cyy = 0.2, -1.9
    for sx in (-1, 1):
        parts.append(S.box("cat_beam", (0.16, 2.1, 0.16), (cx + sx * 0.55, cyy, 0.42), P["wood"]))
        for dy in (-0.7, 0.7):
            parts.append(S.cyl("cat_wheel", 0.3, 0.1, (cx + sx * 0.7, cyy + dy, 0.3), P["timber"], rot=(0, math.pi / 2, 0), verts=12))
            parts.append(S.cyl("cat_hub", 0.07, 0.14, (cx + sx * 0.7, cyy + dy, 0.3), P["iron"], rot=(0, math.pi / 2, 0), verts=6))
        parts.append(S.box("cat_post", (0.16, 0.16, 1.2), (cx + sx * 0.55, cyy + 0.25, 1.0), P["wood"]))
    for dy in (-0.7, 0.0, 0.7):
        parts.append(S.box("cat_cross", (1.3, 0.14, 0.12), (cx, cyy + dy, 0.45), P["timber"]))
    parts.append(S.box("cat_bar", (1.3, 0.14, 0.14), (cx, cyy + 0.25, 1.55), P["timber"]))
    arm = 2.2
    aa = 0.9  # the arm rises towards the front (south, -y)
    parts.append(S.box("cat_arm", (0.15, arm, 0.17), (cx, cyy + 0.25 - math.sin(aa) * arm * 0.35 + 0.35, 1.15 + 0.0), P["wood_l"], rot=(-aa, 0, 0)))
    bx, by, bz = cx, cyy + 0.6 - math.cos(aa) * arm * 0.5, 1.15 + math.sin(aa) * arm * 0.5
    parts.append(S.box("bucket", (0.5, 0.4, 0.2), (bx, by - 0.05, bz + 0.05), P["wood"]))
    parts.append(S.box("bucket_edge", (0.54, 0.44, 0.06), (bx, by - 0.05, bz + 0.18), P["iron"]))
    parts.append(S.box("cat_cloth", (0.34, 0.04, 0.5), (cx, cyy + 0.25 - 0.09, 1.9), P["team"]))
    parts.append(S.box("cat_cloth_t", (0.3, 0.04, 0.1), (cx, cyy + 0.25 - 0.09, 1.6), P["team_d"]))
    k = 1.15
    for o in parts[first_cat:]:
        dx, dy = o.location.x - cx, o.location.y - cyy
        o.location = (cx + k * -dy, cyy + k * dx, k * o.location.z)  # turned 90 degrees: broadside to the camera
        o.rotation_euler.z += math.pi / 2
        o.scale = (k, k, k)
    # boulders and a rope coil
    for i, (x, y, r) in enumerate([(-2.1, -1.3, 0.28), (-1.75, -0.95, 0.24), (-1.9, -1.65, 0.22)]):
        parts.append(S.sphere("boulder", r, (x, y, r * 0.9), P["stone"], seg=7))
    parts.append(S.cyl("rope", 0.22, 0.14, (2.0, -1.5, 0.09), S.mat("b_rope", (0.7, 0.6, 0.4), 0.9), verts=10))
    return parts


def build_tower(size, spec):
    """Watch tower: a tall square stone tower with a plinth, stone courses,
    arrow slits, a plank door, a crenellated parapet and, inside it, a small
    pyramid roof in team colour on posts; a banner hangs on the facade."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "tower")]
    w = 2.1
    h = spec.get("tower_h", 4.6)
    cy = 0.0
    parts.append(S.box("plinth", (w + 0.4, w + 0.4, 0.5), (0, cy, 0.25), P["stone_l"]))
    parts.append(S.box("body", (w, w, h), (0, cy, h / 2 + 0.1), P["stone"]))
    f = cy - w / 2 - 0.01
    for z in (1.0, 1.7, 2.4, 3.1, 3.8):
        parts.append(S.box("course", (w + 0.04, w + 0.04, 0.045), (0, cy, z), P["stone_l"]))
    for sx in (-1, 1):
        parts.append(S.box("quoin", (0.16, 0.16, h), (sx * w / 2, f, h / 2 + 0.1), P["stone_l"]))
    dw, dh = 0.75, 1.2
    parts.append(S.box("door", (dw, 0.1, dh), (0, f - 0.02, 0.5 + dh / 2), P["dark"]))
    parts.append(S.box("door_arch", (dw + 0.3, 0.16, 0.16), (0, f - 0.03, 0.5 + dh + 0.08), P["stone_l"]))
    parts.append(S.box("step", (dw + 0.5, 0.5, 0.12), (0, f - 0.32, 0.06), P["stone_l"]))
    for z in (2.2, 3.4):
        parts.append(S.box("slit", (0.12, 0.08, 0.6), (0, f - 0.0, z), P["dark"]))
    for sx in (-1, 1):
        parts.append(S.box("slit", (0.12, 0.08, 0.6), (sx * 0.6, f, 2.8), P["dark"]))
    # corbelled gallery, parapet with merlons, inner roof on posts
    gz = h + 0.1
    parts.append(S.box("gallery", (w + 0.5, w + 0.5, 0.25), (0, cy, gz + 0.1), P["timber"]))
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(S.box("corbel", (0.2, 0.2, 0.3), (sx * (w / 2 + 0.1), cy + sy * (w / 2 + 0.1), gz - 0.1), P["stone_l"]))
    m = w + 0.5
    for i in range(5):
        x = -m / 2 + 0.2 + i * (m - 0.4) / 4
        parts.append(S.box("merlon", (0.34, 0.2, 0.42), (x, cy - m / 2 + 0.1, gz + 0.45), P["stone_l"]))
        parts.append(S.box("merlon", (0.34, 0.2, 0.42), (x, cy + m / 2 - 0.1, gz + 0.45), P["stone_l"]))
    for i in range(1, 4):
        y = cy - m / 2 + 0.2 + i * (m - 0.4) / 4
        for sx in (-1, 1):
            parts.append(S.box("merlon", (0.2, 0.34, 0.42), (sx * (m / 2 - 0.1), y, gz + 0.45), P["stone_l"]))
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(S.box("roof_post", (0.1, 0.1, 1.0), (sx * 0.5, cy + sy * 0.5, gz + 0.8), P["timber"]))
    parts.append(S.cyl("roof", 1.0, 0.8, (0, cy, gz + 1.7), P["team"], rot=(0, 0, math.pi / 4), verts=4, r2=0.0))
    parts.append(S.cyl("roof_pole", 0.03, 0.5, (0, cy, gz + 2.3), P["wood"], verts=5))
    parts.append(S.box("pennant", (0.5, 0.03, 0.26), (0.27, cy, gz + 2.45), P["team"]))
    banner(parts, P, 0, f - 0.04, h - 0.4, 0.5, 1.1)
    return parts


def build_farm(size, spec):
    """Farm: ploughed furrows with rows of ripe wheat, a low fence on the south
    and west sides and a scarecrow in a team-colour tunic. Flat: the field is
    the footprint."""
    tile = spec.get("tile_m", 2.15)
    P = _palette()
    parts = [_footprint(size, tile, "farm")]
    half = size * tile / 2 * 0.9
    soil = S.mat("f_soil", (0.33, 0.22, 0.12), 0.95)
    furrow = S.mat("f_furrow", (0.24, 0.16, 0.09), 0.95)
    wheat = S.mat("f_wheat", (0.86, 0.70, 0.28), 0.9)
    wheat2 = S.mat("f_wheat2", (0.74, 0.60, 0.22), 0.9)
    leaf = S.mat("f_leaf", (0.45, 0.55, 0.22), 0.9)
    parts.append(S.box("bed", (2 * half, 2 * half, 0.08), (0, 0, 0.04), soil))
    nrows = 8
    for r in range(nrows):
        y = -half + (r + 0.5) * 2 * half / nrows
        parts.append(S.box("ridge", (2 * half - 0.1, 0.2, 0.1), (0, y, 0.09), furrow if r % 2 else soil))
        nx = 15
        for i in range(nx):
            x = -half + 0.2 + i * (2 * half - 0.4) / (nx - 1)
            jit = ((i * 7 + r * 13) % 5) / 5.0
            hgt = 0.4 + 0.12 * jit
            parts.append(S.cyl("stalk", 0.07, hgt, (x, y, 0.1 + hgt / 2), leaf, verts=5, r2=0.02))
            parts.append(S.cyl("ear", 0.065, 0.2, (x, y, 0.1 + hgt + 0.06), wheat if (i + r) % 3 else wheat2, verts=5, r2=0.02))
    # fence: west and south sides, scarecrow at the back-right
    fy = -half - 0.08
    _fence(parts, P, -half, half, fy, 0.75)
    fx = -half - 0.08
    for i in range(7):
        y = -half + i * 2 * half / 6
        parts.append(S.box("fence_post", (0.1, 0.1, 0.8), (fx, y, 0.4), P["wood"]))
    for z in (0.3, 0.62):
        parts.append(S.box("fence_rail", (0.06, 2 * half, 0.07), (fx, 0, z), P["wood_l"]))
    sx0, sy0 = half * 0.55, half * 0.45
    parts.append(S.cyl("scare_pole", 0.04, 1.5, (sx0, sy0, 0.75), P["wood"], verts=5))
    parts.append(S.box("scare_arm", (1.0, 0.05, 0.06), (sx0, sy0, 1.1), P["wood"]))
    parts.append(S.box("scare_tunic", (0.42, 0.06, 0.5), (sx0, sy0 - 0.04, 0.95), P["team"]))
    parts.append(S.sphere("scare_head", 0.14, (sx0, sy0, 1.58), P["sack"], seg=8))
    parts.append(S.cyl("scare_hat", 0.2, 0.05, (sx0, sy0, 1.7), P["wood"], verts=8))
    parts.append(S.cyl("scare_hat_t", 0.1, 0.14, (sx0, sy0, 1.78), P["wood"], verts=8))
    return parts


RECIPES = {
    "barracks": build_barracks,
    "townhall": build_townhall,
    "lumbercamp": build_lumbercamp,
    "mill": build_mill,
    "miningcamp": build_miningcamp,
    "smithy": build_smithy,
    "stable": build_stable,
    "siegeworkshop": build_siegeworkshop,
    "watchtower": build_tower,
    "farm": build_farm,
}
