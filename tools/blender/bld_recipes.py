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


RECIPES = {
    "barracks": build_barracks,
    "townhall": build_townhall,
    "lumbercamp": build_lumbercamp,
}
