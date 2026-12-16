#!/usr/bin/env python3
"""Automatic playtester, analysis: raw data from run.mjs -> report.md / report.json.

    python3 -I tools/playtest/analyze.py playtest/main [--compare playtest/old/report.json]

Metrics and thresholds are documented in docs/playtester.md; the THRESHOLDS
table below is the single place where they live in code.
"""
import json
import re
import statistics
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parents[2]

# (warn, fail); None = not applicable. Values are starting points (docs/playtester.md).
THRESHOLDS = {
    "cpu_frame_ms": (4.0, 8.0),  # frame minus `present`, average over a window
    "sim_ms_per_tick": (2.0, 4.0),
    "hitches_per_min": (1.0, 4.0),  # frames > 3x median and > 100 ms
    "startup_s": (3.0, 6.0),
    "heap_growth": (0.20, 0.50),
}
# Console messages that are known to be harmless; reported as info only.
KNOWN_NOISE = [
    (r"register_plugin is not defined", "macroquad's bundled quad_net plugin assigns an undeclared global; harmless, the game runs"),
    (r"GPU stall due to ReadPixels", "headless SwiftShader message caused by screenshots"),
    (r"AudioContext was not allowed", "audio needs a user gesture; the run is muted"),
    (r"Plugin sapp_jsutils is present", "macroquad plugin notice"),
    (r"^\[log\] fix$", "macroquad audio unlock helper"),
]


def read_consts():
    """Constants that decide how sharp the art can look, read from the source."""
    def grab(path, name):
        m = re.search(rf"const {name}: \w+ = ([\d.]+)", (ROOT / path).read_text())
        return float(m.group(1)) if m else None
    return {
        "tile_px": grab("crates/client/src/main.rs", "TILE"),
        "atlas_ppu": grab("crates/client/src/art.rs", "PPU"),
        "terrain_ppu": grab("crates/client/src/art.rs", "TERRAIN_PPU"),
        "sheet_ppu": grab("crates/client/src/sheets.rs", "SHEET_PPU"),
    }


def severity(value, key, higher_is_worse=True):
    warn, fail = THRESHOLDS[key]
    if value is None:
        return "info"
    if higher_is_worse:
        return "fail" if value > fail else "warn" if value > warn else "ok"
    return "fail" if value < fail else "warn" if value < warn else "ok"


def parse_perf(lines):
    rows = []
    for ln in lines:
        m = re.search(r"perf: ([\d.]+) fps, frame ([\d.]+) ms \(worst ([\d.]+)\) \|(.*?)ms \|(.*)", ln)
        if not m:
            continue
        sec = {k: float(v) for k, v in re.findall(r"([\w+\-]+) ([\d.]+)", m.group(4))}
        cnt = {k: float(v) for k, v in re.findall(r"(\w+) (\d+)", m.group(5))}
        rows.append({"fps": float(m.group(1)), "frame": float(m.group(2)), "worst": float(m.group(3)),
                     "sections": sec, "counters": cnt})
    return rows


def frame_stats(frames, first_frame):
    # Start-up (wasm load, art generation) is reported on its own, not as hitches.
    frames = [f for f in frames if first_frame is None or f >= first_frame]
    dt = np.diff(np.array(frames))
    if len(dt) < 10:
        return {}
    med = float(np.median(dt))
    hitches = [(float(frames[i + 1]), float(d)) for i, d in enumerate(dt) if d > 3 * med and d > 100]
    dur_min = (frames[-1] - frames[0]) / 60000
    return {
        "frames": len(frames), "median_ms": med, "p95_ms": float(np.percentile(dt, 95)),
        "p99_ms": float(np.percentile(dt, 99)), "max_ms": float(dt.max()),
        "hitches": hitches, "hitches_per_min": len(hitches) / dur_min if dur_min else 0.0,
    }


def view_stats(img):
    """Cheap objective numbers for the game view of one screenshot."""
    a = np.asarray(img.convert("L"), dtype=np.float32)
    h, w = a.shape
    v = a[28:h - 170, :]  # between the top bar and the bottom panel
    lap = (-4 * v[1:-1, 1:-1] + v[:-2, 1:-1] + v[2:, 1:-1] + v[1:-1, :-2] + v[1:-1, 2:])
    # Share of the view covered by things that stand out from the ground
    # (units, buildings, trees, water): near 0 means the camera looks at bare ground.
    blur = np.asarray(img.convert("L").filter(ImageFilter.BoxBlur(15)), dtype=np.float32)[28:h - 170, :]
    objects = float((np.abs(v - blur) > 35).mean())
    return {"luma_std": float(v.std()), "laplacian_var": float(lap.var()), "object_share": objects}


def sprite_metrics(rgba, ppu):
    """Objective numbers for one frame (RGBA uint8 array)."""
    a = rgba[..., 3].astype(np.float32) / 255
    solid = a > 0.06
    if not solid.any():
        return None
    ys, xs = np.where(solid)
    y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    rgb = rgba[..., :3].astype(np.float32) / 255
    w = a[y0:y1, x0:x1]
    luma = (0.299 * rgb[..., 0] + 0.587 * rgb[..., 1] + 0.114 * rgb[..., 2])[y0:y1, x0:x1]
    mx, mn = rgb.max(-1), rgb.min(-1)
    sat_full = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-6), 0)
    sat = sat_full[y0:y1, x0:x1]
    # Team colour = saturated blue, the band the client recolours (sheets.rs, hue ~222 deg).
    r, g, b = rgb[..., 0], rgb[..., 1], rgb[..., 2]
    d = np.maximum(mx - mn, 1e-6)
    hue = np.where(mx == b, 60 * ((r - g) / d) + 240, np.where(mx == g, 60 * ((b - r) / d) + 120, 60 * ((g - b) / d) % 360)) % 360
    team = ((np.abs(hue - 222) < 30) & (sat_full > 0.35) & solid)[y0:y1, x0:x1]
    lap = (-4 * luma[1:-1, 1:-1] + luma[:-2, 1:-1] + luma[2:, 1:-1] + luma[1:-1, :-2] + luma[1:-1, 2:])
    wi = w[1:-1, 1:-1]
    edge = float((lap**2 * wi).sum() / max(wi.sum(), 1e-6))
    h, wd = rgba.shape[:2]
    clipped = bool(solid[0, :].any() or solid[-1, :].any() or solid[:, 0].any() or solid[:, -1].any())
    return {
        "height_tiles": (y1 - y0) / ppu, "width_tiles": (x1 - x0) / ppu,
        "luma": float((luma * w).sum() / w.sum()), "sat": float((sat * w).sum() / w.sum()),
        "team_share": float((team * w).sum() / w.sum()), "edge": edge, "clipped": clipped,
        "pixels": int(solid.sum()),
    }


def analyze_assets(assets, ppu, add):
    """Consistency of the shipped art, read straight from assets/units (the
    renderer-independent half of the 'incoherent sprites' check)."""
    units = {}
    for f in sorted(assets.glob("*_*.png")):
        if f.name.startswith("building_"):
            continue
        kind, view = f.stem.rsplit("_", 1)
        im = np.asarray(Image.open(f).convert("RGBA"))
        cell = im.shape[0]
        frames = [im[:, i * cell:(i + 1) * cell] for i in range(im.shape[1] // cell)]
        units.setdefault(kind, {})[view] = [sprite_metrics(fr, ppu) for fr in frames]
    rows, pose_rows = [], []
    for kind, views in units.items():
        for view, frames in views.items():
            ok = [m for m in frames if m]
            if not ok:
                add("fail", "sprites", f"{kind}_{view}: every frame is empty")
                continue
            rows.append({"kind": kind, "view": view, "n_frames": len(frames),
                         **{k: float(np.mean([m[k] for m in ok])) for k in ("height_tiles", "luma", "sat", "team_share", "edge")},
                         "clipped": any(m["clipped"] for m in ok)})
            clipped = [str(i) for i, m in enumerate(frames) if m and m["clipped"]]
            if clipped:
                add("warn", "sprites", f"{kind}_{view}: frames {','.join(clipped)} touch the cell border (parts may be cut off)")
            if len(ok) >= 2:
                hs = [m["height_tiles"] for m in ok]
                pose_rows.append({"kind": kind, "view": view, "height_swing": (max(hs) - min(hs)) / max(np.mean(hs), 1e-6)})
    # Walk-cycle liveness: how different are the frames of one sheet?
    for f in sorted(assets.glob("*_*.png")):
        if f.name.startswith("building_"):
            continue
        im = np.asarray(Image.open(f).convert("RGBA")).astype(np.float32)
        cell = im.shape[0]
        fr = [im[:, i * cell:(i + 1) * cell] for i in range(im.shape[1] // cell)]
        if len(fr) < 2:
            continue
        diffs = [float(np.abs(fr[i] - fr[j]).mean() / 255) for i in range(len(fr)) for j in range(i + 1, len(fr))]
        pose_rows_idx = next((r for r in pose_rows if f.stem == f"{r['kind']}_{r['view']}"), None)
        if pose_rows_idx is not None:
            pose_rows_idx["frame_diff"] = float(np.mean(diffs))
            pose_rows_idx["min_frame_diff"] = float(np.min(diffs))
    # Group outliers (units of one kind against the others of the same kind).
    for kind in sorted({r["kind"] for r in rows}):
        group = [r for r in rows if r["kind"] == kind]
        for key, tol, label in (("height_tiles", 0.15, "height"), ("luma", 0.20, "brightness")):
            med = statistics.median(r[key] for r in group)
            for r in group:
                if med and abs(r[key] - med) / med > tol:
                    add("warn", "sprites", f"{kind}_{r['view']}: {label} {r[key]:.2f} is {abs(r[key]-med)/med*100:.0f} % from the other views of the same unit ({med:.2f}), tolerance {tol*100:.0f} %")
        if all(r["team_share"] < 0.01 for r in group):
            add("warn", "team colour", f"{kind}: almost no team-colour pixels in any view ({max(r['team_share'] for r in group)*100:.1f} %): hard to tell the teams apart")
    stiff = [r for r in pose_rows if r.get("frame_diff", 1) < 0.004]
    for r in stiff:
        add("warn", "animation", f"{r['kind']}_{r['view']}: walk frames are nearly identical (mean difference {r['frame_diff']*100:.2f} %): the unit will glide without visible steps")
    # Cross-class comparison, units only.
    med_edge = statistics.median(r["edge"] for r in rows)
    for kind in sorted({r["kind"] for r in rows}):
        e = statistics.mean(r["edge"] for r in rows if r["kind"] == kind)
        if e < 0.65 * med_edge:
            add("warn", "sharpness", f"{kind}: edge contrast {e:.4f} is {100-e/med_edge*100:.0f} % below the median of the units ({med_edge:.4f}): softer than the rest")
    # Buildings.
    brows = []
    for f in sorted(assets.glob("building_*.png")):
        m = sprite_metrics(np.asarray(Image.open(f).convert("RGBA")), ppu)
        if m:
            brows.append({"kind": f.stem.replace("building_", ""), **m})
    if brows:
        # Brightness varies with the material (white plaster vs dark timber), so
        # only a building far outside the set is worth a look.
        med_l = statistics.median(r["luma"] for r in brows)
        for r in brows:
            if abs(r["luma"] - med_l) / med_l > 0.8:
                add("warn", "sprites", f"building {r['kind']}: brightness {r['luma']:.2f} is {abs(r['luma']-med_l)/med_l*100:.0f} % from the median of the buildings ({med_l:.2f})")
        med_e = statistics.median(r["edge"] for r in brows)
        for r in brows:
            if r["edge"] < 0.5 * med_e:
                add("warn", "sharpness", f"building {r['kind']}: edge contrast {r['edge']:.4f} is less than half of the median ({med_e:.4f}): blurrier than the other buildings")
    return {"units": rows, "poses": pose_rows, "buildings": brows}


def analyze_ground(assets, ppu, add):
    """Ground contact, from the shipped images: where the lowest opaque row of
    each object sits against the row the client plants on the ground (the
    entity position, where the contact shadow is drawn). Catches objects that
    float above their shadow or sink into the ground.
      units      foot row of the cell (sheets.rs foot_y)
      nodes      the anchor of sheets.rs node_anchor
      buildings  the bottom edge of the image (the footprint's south edge)"""
    src = (ROOT / "crates/client/src/sheets.rs").read_text()
    anchors = {}
    body = src[src.index("pub fn node_anchor"):]
    body = body[:body.index("\n}\n")]
    for kind, name in (("Tree", "tree"), ("Berries", "berries"), ("GoldMine", "gold"), ("StoneMine", "stone")):
        m = re.search(rf"NodeKind::{kind}\b[^=(]*=> \(([\d.]+), ([\d.]+)\)", body)
        if m:
            anchors[name] = float(m.group(2))
    nodes_dir = assets.parent / "nodes"
    bad = 0

    def lowest(a):
        rows = np.nonzero((a[..., 3] > 15).any(axis=1))[0]
        return int(rows[-1]) + 1 if len(rows) else None

    def check(label, low, plant, lo, hi):
        nonlocal bad
        if low is None:
            return
        d = (low - plant) / ppu
        if d < -lo or d > hi:
            bad += 1
            kind = "floats above the ground" if d < 0 else "sinks below the ground"
            add("warn", "ground", f"{label}: lowest opaque row is {abs(d):.2f} tiles {'above' if d < 0 else 'below'} the planted row: {kind}")

    if nodes_dir.is_dir():
        for f in sorted(nodes_dir.glob("*.png")):
            name = f.stem.split("_")[0]
            if name in anchors:
                check(f"node {f.stem}", lowest(np.asarray(Image.open(f).convert("RGBA"))), anchors[name] * ppu, 0.10, 0.25)
    for f in sorted(assets.glob("building_*.png")):
        if "scaffold" in f.name:
            continue
        a = np.asarray(Image.open(f).convert("RGBA"))
        check(f"building {f.stem.replace('building_', '')}", lowest(a), a.shape[0], 0.10, 0.02)
    for f in sorted(assets.glob("*_*.png")):
        if f.name.startswith("building_") or "_" not in f.stem:
            continue
        kind, view = f.stem.rsplit("_", 1)
        if view not in ("n", "ne", "e", "se", "s"):
            continue
        a = np.asarray(Image.open(f).convert("RGBA"))
        cell = a.shape[0]
        plant = cell * (0.8 if cell > 160 else 37 / 40)
        lows = sorted(l for l in (lowest(a[:, i * cell:(i + 1) * cell]) for i in range(a.shape[1] // cell)) if l)
        if lows:
            check(f"unit {f.stem}", lows[len(lows) // 2], plant, 0.12, 0.30)
    if not bad:
        add("ok", "ground", "ground contact: every unit, resource and building rests on its planted row")


def contact_sheet(files, out_path, cols=2, size=(640, 360)):
    ims = [Image.open(f).convert("RGB").resize(size, Image.LANCZOS) for f in files]
    rows = (len(ims) + cols - 1) // cols
    sheet = Image.new("RGB", (size[0] * cols, size[1] * rows))
    for i, im in enumerate(ims):
        sheet.paste(im, ((i % cols) * size[0], (i // cols) * size[1]))
    sheet.save(out_path)


def crops(shot_path, out_path, n=3, w=320, h=180, scale=3):
    """Centre crops of the game view at 1:1 pixels, blown up with nearest
    neighbour so blur, blocks and aliasing can be judged by eye."""
    im = Image.open(shot_path).convert("RGB")
    W, H = im.size
    cy = (28 + H - 170) // 2
    xs = [W // 4, W // 2, 3 * W // 4][:n]
    tiles = [im.crop((x - w // 2, cy - h // 2, x + w // 2, cy + h // 2)).resize((w * scale // 2, h * scale // 2), Image.NEAREST) for x in xs]
    sheet = Image.new("RGB", (sum(t.width for t in tiles), tiles[0].height))
    x = 0
    for t in tiles:
        sheet.paste(t, (x, 0))
        x += t.width
    sheet.save(out_path)


def analyze_work(run, shots, add):
    """`work` scenario: bursts of screenshots of workers at work. For each burst
    count how many consecutive frames differ in the game area and how many
    distinct poses the moving region shows; a worker that rocks or freezes
    shows few distinct poses. Also saves a frame strip of the moving region."""
    import numpy as np
    bursts = {}
    for s in shots:
        m = re.match(r"(work-[a-z]+)-(\d+)$", s["name"])
        if m:
            bursts.setdefault(m.group(1), []).append(run / s["file"])
    out = {}
    for name, files in bursts.items():
        ims = [np.asarray(Image.open(f).convert("RGB"), dtype=np.int16)[30:545] for f in sorted(files)]
        diffs = [np.abs(a - b).sum(axis=2) > 40 for a, b in zip(ims, ims[1:])]
        changed = sum(1 for d in diffs if d.sum() > 20)
        moving = np.zeros_like(diffs[0])
        for d in diffs:
            moving |= d
        ys, xs = np.nonzero(moving)
        if len(ys) == 0:
            add("warn", "work", f"{name}: nothing moved in {len(ims)} frames (no worker at work in view?)")
            continue
        cy, cx = int(np.median(ys)), int(np.median(xs))
        y0, x0 = max(cy - 40, 0), max(cx - 40, 0)
        crop = [im[y0:y0 + 80, x0:x0 + 80] for im in ims]
        distinct = len({c.astype(np.uint8).tobytes() for c in crop})
        out[name] = {"frames": len(ims), "changed_pairs": changed, "distinct_crops": distinct, "crop": [x0, y0 + 30, 80, 80]}
        strip = Image.new("RGB", (80 * len(crop), 80))
        for i, c in enumerate(crop):
            strip.paste(Image.fromarray(c.astype(np.uint8)), (80 * i, 0))
        (run / "sheets").mkdir(exist_ok=True)
        strip.resize((strip.width * 2, strip.height * 2), Image.NEAREST).save(run / "sheets" / f"{name}-strip.png")
        sev = "ok" if distinct >= max(4, len(ims) // 3) else "warn"
        add(sev, "work", f"{name}: {changed} of {len(ims) - 1} frame pairs differ; {distinct} distinct images in the busiest 80x80 region (strip in sheets/{name}-strip.png)")
    return out


def main():
    args = sys.argv[1:]
    if not args:
        sys.exit(__doc__)
    run = Path(args[0])
    compare = Path(args[args.index("--compare") + 1]) if "--compare" in args else None
    raw = json.loads((run / "raw.json").read_text())
    console = (run / "console.log").read_text().splitlines()
    findings = []  # (severity, area, text, evidence)

    def add(sev, area, text, evidence=None):
        findings.append({"severity": sev, "area": area, "text": text, "evidence": evidence})

    # --- console ---------------------------------------------------------
    unknown = []
    noise = {}
    for ln in console:
        if "perf:" in ln:
            continue
        for pat, why in KNOWN_NOISE:
            if re.search(pat, ln):
                noise[why] = noise.get(why, 0) + 1
                break
        else:
            if ln.startswith(("[error]", "[pageerror]")) or "panicked" in ln or "unreachable" in ln:
                unknown.append(ln)
    for ln in unknown:
        add("fail", "console", f"error or panic in the browser console: {ln[:200]}", "console.log")
    for why, n in noise.items():
        add("info", "console", f"known message x{n}: {why}", "console.log")

    # --- start-up and frames --------------------------------------------
    startup = None
    if raw.get("firstFrame") is not None:
        startup = (raw["firstFrame"] - raw["t0"]) / 1000
        add(severity(startup, "startup_s"), "startup", f"time to first game frame: {startup:.1f} s (warn > {THRESHOLDS['startup_s'][0]}, fail > {THRESHOLDS['startup_s'][1]})")
    else:
        add("fail", "startup", "the loading message never went away: the game did not start")
    fs = frame_stats(raw["frames"], raw.get("firstFrame"))
    if fs:
        sev = severity(fs["hitches_per_min"], "hitches_per_min")
        add(sev, "hitches", f"{len(fs['hitches'])} hitches (frame > 3x median {fs['median_ms']:.0f} ms and > 100 ms), {fs['hitches_per_min']:.1f}/min; worst frame {fs['max_ms']:.0f} ms")
        add("info", "frame rate", f"median frame {fs['median_ms']:.1f} ms, p95 {fs['p95_ms']:.1f}, p99 {fs['p99_ms']:.1f}: software rendering (SwiftShader), says nothing about a real GPU")

    # --- CPU per section (trustworthy even without a GPU) ----------------
    perf = parse_perf(console)
    perf_summary = {}
    if perf:
        cpu = [r["frame"] - r["sections"].get("present", 0.0) for r in perf]
        sim = [r["sections"].get("sim", 0.0) / r["counters"]["ticks"] for r in perf if r["counters"].get("ticks", 0) > 0]
        # `sim` is charged per frame; ticks per frame vary, so also keep the plain value.
        sim_frame = [r["sections"].get("sim", 0.0) for r in perf]
        ents = [r["counters"].get("entities", 0) for r in perf]
        perf_summary = {
            "windows": len(perf), "cpu_frame_ms_avg": statistics.mean(cpu), "cpu_frame_ms_max": max(cpu),
            "sim_ms_per_frame_avg": statistics.mean(sim_frame),
            "sim_ms_per_tick_avg": statistics.mean(sim) if sim else None,
            "entities_drawn_max": max(ents),
            "sections_avg": {k: statistics.mean(r["sections"].get(k, 0.0) for r in perf) for k in perf[0]["sections"]},
        }
        add(severity(perf_summary["cpu_frame_ms_avg"], "cpu_frame_ms"), "cpu",
            f"CPU per frame without `present`: avg {perf_summary['cpu_frame_ms_avg']:.2f} ms, worst window {perf_summary['cpu_frame_ms_max']:.2f} ms (warn > {THRESHOLDS['cpu_frame_ms'][0]}, fail > {THRESHOLDS['cpu_frame_ms'][1]})")
        if sim:
            add(severity(perf_summary["sim_ms_per_tick_avg"], "sim_ms_per_tick"), "sim", f"simulation {perf_summary['sim_ms_per_tick_avg']:.2f} ms per tick (budget 4 ms at 4x speed)")
        top = sorted(perf_summary["sections_avg"].items(), key=lambda kv: -kv[1])
        top = [kv for kv in top if kv[0] != "present"][:3]
        add("info", "cpu", "heaviest CPU sections: " + ", ".join(f"{k} {v:.2f} ms" for k, v in top))
    elif raw["scenario"] != "gallery":
        add("warn", "cpu", "no `perf:` lines in the console (is the scenario run with `perf`?)")

    if len(raw.get("heap", [])) >= 3:
        h = raw["heap"]
        growth = (h[-1] - h[1]) / max(h[1], 1)
        add(severity(growth, "heap_growth"), "memory", f"JS heap {h[1]/1e6:.1f} -> {h[-1]/1e6:.1f} MB over the run ({growth*100:+.0f} %); wasm memory is not measured")

    # --- scale ratios (static, from code and assets) ---------------------
    consts = read_consts()
    scale_rows = []
    if all(consts.values()):
        for z in (0.5, 1.0, 1.5, 2.0, 2.5):
            tile = consts["tile_px"] * z
            scale_rows.append({
                "zoom": z, "screen_px_per_tile": tile,
                "sprites": consts["atlas_ppu"] / tile,    # atlas px per screen px: >1 minify, <1 magnify
                "terrain": consts["terrain_ppu"] / tile,
            })
        for r in scale_rows:
            for kind in ("sprites", "terrain"):
                v = r[kind]
                # Terrain is baked soft on purpose: only strong enlargement counts.
                limit = 0.8 if kind == "sprites" else 0.5
                if v < limit:
                    add("warn", "sharpness", f"{kind} at zoom {r['zoom']}: {1/v:.2f}x magnified (source {consts['atlas_ppu' if kind=='sprites' else 'terrain_ppu']:.0f} px/tile on {r['screen_px_per_tile']:.0f} px/tile): blur or blocks")
                elif v > 2.01:
                    add("warn", "sharpness", f"{kind} at zoom {r['zoom']}: {v:.2f}x minified without mipmaps: shimmer while moving")
    else:
        add("warn", "sharpness", "could not read the scale constants from the source")

    # --- shipped art ------------------------------------------------------
    assets_dir = Path(args[args.index("--assets") + 1]) if "--assets" in args else ROOT / "assets" / "units"
    art = None
    if assets_dir.is_dir() and consts.get("sheet_ppu"):
        art = analyze_assets(assets_dir, consts["sheet_ppu"], add)
        analyze_ground(assets_dir, consts["sheet_ppu"], add)
        add("info", "sprites", f"art checked in {assets_dir}: {len(art['units'])} unit views, {len(art['buildings'])} building images")

    # --- screenshots -----------------------------------------------------
    shots = []
    for s in raw["shots"]:
        p = run / s["file"]
        st = view_stats(Image.open(p))
        st.update(name=s["name"], file=s["file"])
        shots.append(st)
        if st["object_share"] < 0.008:
            add("warn", "camera", f"{s['name']}: the view shows almost only bare ground ({st['object_share']*100:.2f} % of pixels are objects); the scripted camera missed the action", s["file"])
    (run / "sheets").mkdir(exist_ok=True)
    if raw["scenario"] == "work":
        analyze_work(run, shots, add)
        shots = [s for s in shots if s["name"].endswith("-00")]
    if shots:
        contact_sheet([run / s["file"] for s in shots], run / "sheets" / "overview.png")
        for s in shots:
            crops(run / s["file"], run / "sheets" / f"zoom-{s['name']}.png")

    order = {"fail": 0, "warn": 1, "info": 2, "ok": 3}
    findings.sort(key=lambda f: order[f["severity"]])
    result = {
        "scenario": raw["scenario"], "url": raw["url"], "viewport": raw["viewport"], "seconds": raw["seconds"],
        "startup_s": startup, "frames": fs, "perf": perf_summary, "scale": scale_rows, "art": art, "shots": shots,
        "findings": findings,
    }
    (run / "report.json").write_text(json.dumps(result, indent=1))

    # --- markdown ----------------------------------------------------------
    nf = sum(f["severity"] == "fail" for f in findings)
    nw = sum(f["severity"] == "warn" for f in findings)
    md = [f"# Playtest report: {raw['scenario']}", "",
          f"Build: `{raw['url']}`  |  {raw['seconds']} s at {raw['viewport']['width']}x{raw['viewport']['height']}  |  **{nf} fail, {nw} warn**", ""]
    for sev, title in (("fail", "Fail"), ("warn", "Warn"), ("ok", "Passed"), ("info", "Info")):
        items = [f for f in findings if f["severity"] == sev]
        if items:
            md.append(f"## {title}")
            md += [f"- [{f['area']}] {f['text']}" + (f" (`{f['evidence']}`)" if f["evidence"] else "") for f in items]
            md.append("")
    if scale_rows:
        md += ["## Scale of the art on screen", "", "Source pixels per screen pixel: 1.00 = exact, above 1 the image is shrunk, below 1 it is enlarged.", "",
               "| zoom | screen px / tile | sprites (atlas 64 px/tile) | terrain (24 px/tile) |", "|---|---|---|---|"]
        md += [f"| {r['zoom']} | {r['screen_px_per_tile']:.0f} | {r['sprites']:.2f} | {r['terrain']:.2f} |" for r in scale_rows]
        md.append("")
    md += ["## Evidence", "", "- `sheets/overview.png`: all screenshots on one page", "- `sheets/zoom-*.png`: 3 crops per screenshot, 1:1 pixels enlarged 1.5x, to judge blur, blocks and aliasing", "- `console.log`, `raw.json`, `shots/`", ""]
    md += ["## Not judged here", "", "Visual review (checklist in docs/playtester.md) and feel are done on the evidence images by a reviewer; this file has only the objective part.", ""]

    if compare and compare.exists():
        old = json.loads(compare.read_text())
        md += ["## Compared with " + str(compare), ""]
        def row(label, a, b, unit=""):
            if a is None or b is None:
                return
            md.append(f"- {label}: {a:.2f}{unit} -> {b:.2f}{unit} ({(b-a)/a*100 if a else 0:+.0f} %)")
        row("CPU per frame", old.get("perf", {}).get("cpu_frame_ms_avg"), perf_summary.get("cpu_frame_ms_avg"), " ms")
        row("sim per tick", old.get("perf", {}).get("sim_ms_per_tick_avg"), perf_summary.get("sim_ms_per_tick_avg"), " ms")
        row("start-up", old.get("startup_s"), startup, " s")
        md.append("")
    (run / "report.md").write_text("\n".join(md))
    print("\n".join(md))


if __name__ == "__main__":
    main()
