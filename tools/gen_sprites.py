#!/usr/bin/env python3
"""Generate the missing unit sprite sheets with the Gemini image API.

Reads the index in docs/sprite-status.md, finds the sheets still marked as
to-generate, asks the image model for each one (the skill in
docs/gemini-skill.md is the system prompt, so the API gets exactly the rules
and commands used in the Gemini chat), saves the raw art in assets/raw/, then
imports it into assets/units/, registers it in client/src/sheets.rs and marks
the index. Standard library only.

    export GEMINI_API_KEY=...        # Google AI Studio key; never put it in the repo
                                     # (not needed where a proxy injects x-goog-api-key)
    python3 tools/gen_sprites.py --dry-run          # what would be generated
    python3 tools/gen_sprites.py                    # step 1: the S sheet of every unit
    python3 tools/gen_sprites.py                    # step 2 (after checking the S sheets)

The S (front) sheet is the character reference for the other views, so a unit
without one only gets its S sheet per run, to be looked at before the rest is
generated from it. `--chain` goes on to the other views straight away.
`--buildings all` (or names such as townhall) does the building images; `--note`
adds a fix or detail to every request and `--ref` an extra reference image.
Where the key is injected by a proxy (a Network secret of the cloud
environment), any non-empty GEMINI_API_KEY works, for example `proxy`.
Exits 1 if any request failed (what worked is kept). The workflow
.github/workflows/gen-sprites.yml runs this script from GitHub Actions.
"""

import argparse
import base64
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "assets/raw"
UNITS = ROOT / "assets/units"
SKETCHES = ROOT / "assets/sketches"
SKILL = ROOT / "docs/gemini-skill.md"
STATUS = ROOT / "docs/sprite-status.md"
SHEETS_RS = ROOT / "crates/client/src/sheets.rs"

VIEWS = ["s", "se", "e", "ne", "n"]
GRID_VIEWS = ["se", "e", "ne", "n"]
STYLE_UNIT = "soldier"  # its S sheet is the style reference for every unit
# The importer's default 160 px cell is too small for these: they are imported
# with a bigger cell and their own figure height (`import_sheet --cell --height`);
# the client reads the cell size from the sheet.
BIG_CELL = {"rider": (224, 150), "ram": (224, 125)}  # unit: (cell px, height px)
WIDE_UNITS = set(BIG_CELL)

# Buildings: slug -> (BuildingKind, footprint in tiles, aspect of the image).
# Slugs match assets/sketches/building_<slug>.png; the table row in
# sprite-status.md is the slug with spaces ("Town Hall" -> townhall).
BUILDINGS = {
    "townhall": ("TownHall", 3, "4:3"),
    "house": ("House", 2, "4:3"),
    "barracks": ("Barracks", 3, "4:3"),
    "lumbercamp": ("LumberCamp", 2, "4:3"),
    "mill": ("Mill", 2, "4:3"),
    "miningcamp": ("MiningCamp", 2, "4:3"),
    "smithy": ("Smithy", 2, "4:3"),
    "stable": ("Stable", 3, "4:3"),
    "siegeworkshop": ("SiegeWorkshop", 3, "4:3"),
    "farm": ("Farm", 2, "1:1"),
    "watchtower": ("Tower", 2, "3:4"),
    "wall": ("Wall", 1, "21:9"),
}
# The name the skill's `building <name>` command knows each one by.
BUILDING_NAMES = {"townhall": "town hall", "lumbercamp": "lumber camp",
                  "miningcamp": "mining camp", "siegeworkshop": "siege workshop",
                  "watchtower": "watch tower"}

API = os.environ.get("GEMINI_API_BASE", "https://generativelanguage.googleapis.com/v1beta")
# Current image models, checked against the Gemini API docs on 2026-12-16;
# `--list-models` shows what your key can use. Override with --model or
# GEMINI_IMAGE_MODEL.
DEFAULT_MODEL = "gemini-3.1-flash-image"
# Aspect ratio of the whole image: a strip of 4 frames, or a grid of strips.
STRIP_ASPECT = "21:9"
GRID_ASPECT = {2: "16:9", 3: "4:3", 4: "1:1"}


# --------------------------------------------------------------------- index


def parse_status():
    """{unit: {view: symbol}} from the first table of sprite-status.md."""
    table = {}
    for line in STATUS.read_text(encoding="utf-8").splitlines():
        if line.startswith("## Buildings"):
            break
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) >= 6 and cells[0].lower() in WIDE_UNITS | {
            "soldier", "worker", "pikeman", "archer"
        }:
            table[cells[0].lower()] = dict(zip(VIEWS, cells[1:6]))
    return table


def parse_buildings():
    """{slug: symbol} from the buildings table of sprite-status.md."""
    table, inside = {}, False
    for line in STATUS.read_text(encoding="utf-8").splitlines():
        if line.startswith("## Buildings"):
            inside = True
        elif line.startswith("## ") and inside:
            break
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        slug = cells[0].lower().replace(" ", "")
        if inside and len(cells) >= 2 and slug in BUILDINGS:
            table[slug] = cells[1]
    return table


def set_building_status(slug, symbol, only_if=None):
    lines = STATUS.read_text(encoding="utf-8").split("\n")
    inside = False
    for i, line in enumerate(lines):
        if line.startswith("## Buildings"):
            inside = True
        elif line.startswith("## ") and inside:
            break
        parts = line.split("|")
        if inside and len(parts) > 3 and parts[1].strip().lower().replace(" ", "") == slug:
            if only_if is None or parts[2].strip() == only_if:
                parts[2] = f" {symbol} "
                lines[i] = "|".join(parts)
            break
    STATUS.write_text("\n".join(lines), encoding="utf-8")


def register_building(slug):
    """Adds the image to BUILDING_SHEETS in client/src/sheets.rs (idempotent)."""
    path = f"../../../assets/units/building_{slug}.png"
    text = SHEETS_RS.read_text(encoding="utf-8")
    if path in text:
        return False
    entry = f'    (BuildingKind::{BUILDINGS[slug][0]}, include_bytes!("{path}")),\n'
    start = text.index("pub const BUILDING_SHEETS")
    empty = text.find("= &[];", start)
    if 0 <= empty - start < 120:  # still the empty list on one line
        text = text[:empty] + "= &[\n" + entry + "];" + text[empty + len("= &[];"):]
    else:
        end = text.index("\n];", start) + 1
        text = text[:end] + entry + text[end:]
    SHEETS_RS.write_text(text, encoding="utf-8")
    return True


def set_status(unit, view, symbol, only_if=None):
    """Rewrites one cell of the index; keeps the rest of the line as it is."""
    lines = STATUS.read_text(encoding="utf-8").split("\n")
    col = VIEWS.index(view) + 1
    for i, line in enumerate(lines):
        if line.startswith("## Buildings"):
            break
        if re.match(rf"\|\s*{unit}\s*\|", line, re.I):
            parts = line.split("|")  # ['', unit, s, se, e, ne, n, notes, '']
            if only_if is None or parts[col + 1].strip() == only_if:
                parts[col + 1] = f" {symbol} "
                lines[i] = "|".join(parts)
            break
    STATUS.write_text("\n".join(lines), encoding="utf-8")


def register_sheet(unit, view):
    """Adds the sheet to SHEETS in client/src/sheets.rs (idempotent)."""
    path = f"../../../assets/units/{unit}_{view}.png"
    text = SHEETS_RS.read_text(encoding="utf-8")
    if path in text:
        return False
    entry = (
        "    (\n"
        f"        UnitKind::{unit.capitalize()},\n"
        f"        View::{view.upper()},\n"
        f'        include_bytes!("{path}"),\n'
        "    ),\n"
    )
    start = text.index("pub const SHEETS")
    end = text.index("\n];", start) + 1
    SHEETS_RS.write_text(text[:end] + entry + text[end:], encoding="utf-8")
    return True


# ------------------------------------------------------------------- request


def skill_text():
    """The skill body, without the YAML front matter, as system prompt."""
    text = SKILL.read_text(encoding="utf-8")
    return re.sub(r"\A---\n.*?\n---\n", "", text, flags=re.S).strip()


def png_part(path):
    mime = "image/jpeg" if Path(path).suffix.lower() in (".jpg", ".jpeg") else "image/png"
    data = base64.b64encode(Path(path).read_bytes()).decode()
    return {"inlineData": {"mimeType": mime, "data": data}}


def extra_parts(args):
    """The free-text note and the extra reference images of this run."""
    parts = []
    for ref in args.ref:
        parts += [{"text": f"Extra reference image ({Path(ref).name}), use it as the user says:"},
                  png_part(ref)]
    if args.note:
        parts.append({"text": "Extra instructions and corrections for this request "
                              "(apply them, everything else stays as the rules say):\n" + args.note})
    return parts


def refs(unit, view_known_s):
    """Reference images (with a label before each) for a unit's request."""
    parts = []
    if unit != STYLE_UNIT:
        parts += [
            {"text": "Style reference, soldier_s.png (the soldier seen from the front):"},
            png_part(RAW / f"{STYLE_UNIT}_s.png"),
        ]
    if view_known_s:
        parts += [
            {"text": f"S sheet of the {unit} (the character to keep, seen from the front):"},
            png_part(RAW / f"{unit}_s.png"),
        ]
    sketch = SKETCHES / f"unit_{unit}.png"
    if sketch.exists():
        parts += [
            {"text": f"Sketch of the {unit} (shape and equipment only):"},
            png_part(sketch),
        ]
    return parts


def building_refs(slug):
    parts = [
        {"text": "Style reference, soldier_s.png (the soldier seen from the front):"},
        png_part(RAW / f"{STYLE_UNIT}_s.png"),
    ]
    sketch = SKETCHES / f"building_{slug}.png"
    if sketch.exists():
        parts += [
            {"text": f"Sketch of the {BUILDING_NAMES.get(slug, slug)} (shape, proportions and details):"},
            png_part(sketch),
        ]
    return parts


def build_body(parts, aspect, size, variant):
    gen = {"responseModalities": ["TEXT", "IMAGE"]}
    img = {"aspectRatio": aspect, "imageSize": size}
    if variant == "imageConfig":
        gen["imageConfig"] = img
    elif variant == "responseFormat":
        gen["responseFormat"] = {"image": img}
    return {
        "systemInstruction": {"parts": [{"text": skill_text()}]},
        "contents": [{"role": "user", "parts": parts}],
        "generationConfig": gen,
    }


def call(model, key, body, tries=4):
    """POST generateContent; returns the parsed JSON. Retries rate limits."""
    req_url = f"{API}/models/{model}:generateContent"
    data = json.dumps(body).encode()
    for attempt in range(tries):
        req = urllib.request.Request(
            req_url,
            data=data,
            headers={"Content-Type": "application/json", "x-goog-api-key": key},
        )
        try:
            with urllib.request.urlopen(req, timeout=420) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            msg = e.read().decode(errors="replace")[:600]
            if e.code in (429, 500, 502, 503, 504) and attempt + 1 < tries:
                wait = 15 * (attempt + 1) ** 2
                print(f"    HTTP {e.code}, retrying in {wait}s")
                time.sleep(wait)
                continue
            raise ApiError(e.code, msg)
        except (urllib.error.URLError, TimeoutError) as e:
            if attempt + 1 < tries:
                print(f"    network error ({e}), retrying")
                time.sleep(10)
                continue
            raise ApiError(0, str(e))


class ApiError(Exception):
    def __init__(self, code, msg):
        super().__init__(f"HTTP {code}: {msg}")
        self.code = code


def extract_image(reply):
    """(bytes, mime, text) of the last non-thought image in the reply."""
    img, text = None, []
    for cand in reply.get("candidates", [])[:1]:
        for part in cand.get("content", {}).get("parts", []):
            if part.get("thought"):
                continue
            blob = part.get("inlineData") or part.get("inline_data")
            if blob:
                mime = blob.get("mimeType") or blob.get("mime_type") or "image/png"
                img = (base64.b64decode(blob["data"]), mime)
            elif part.get("text"):
                text.append(part["text"])
    return img, " ".join(text).strip()


class Generator:
    def __init__(self, args, key):
        self.args, self.key = args, key
        self.variants = ["imageConfig", "responseFormat", "none"]

    def image(self, parts, aspect):
        """One image for a request, or raises. Tries the config spellings the
        API has used for the aspect ratio until one is accepted."""
        for attempt in range(self.args.retries + 1):
            reply = self.request(parts, aspect)
            img, text = extract_image(reply)
            if img:
                return img
            reason = (reply.get("candidates") or [{}])[0].get("finishReason", "no candidate")
            print(f"    no image in the reply ({reason}): {text[:200]}")
        raise ApiError(0, "the model returned no image")

    def request(self, parts, aspect):
        while True:
            body = build_body(parts, aspect, self.args.size, self.variants[0])
            try:
                return call(self.args.model, self.key, body)
            except ApiError as e:
                bad_config = e.code == 400 and re.search(
                    r"imageConfig|responseFormat|aspect|image_size|imageSize|Unknown name", str(e)
                )
                if bad_config and len(self.variants) > 1:
                    print(f"    config {self.variants[0]!r} rejected, trying {self.variants[1]!r}")
                    self.variants.pop(0)
                    continue
                raise


def to_png(data, mime, out):
    """Writes the image as PNG (the importer also reads JPEG, the repo keeps PNG)."""
    out.parent.mkdir(parents=True, exist_ok=True)
    if mime == "image/png":
        out.write_bytes(data)
        return
    tool = shutil.which("magick") or shutil.which("convert")
    if not tool:
        raise RuntimeError(f"got {mime} but ImageMagick is not installed to convert it to PNG")
    with tempfile.NamedTemporaryFile(suffix=".img") as tmp:
        tmp.write(data)
        tmp.flush()
        subprocess.run([tool, tmp.name, str(out)], check=True)


# ---------------------------------------------------------------------- jobs


def plan(args, status):
    """Ordered list of jobs: ('base', unit) / ('sheet', unit, view) /
    ('grid', unit, [views]) / ('building', slug)."""
    jobs = []
    units = args.units or ([] if args.buildings else list(status))
    for unit in units:
        if unit not in status:
            sys.exit(f"unknown unit {unit!r}; known: {', '.join(status)}")
        if unit == STYLE_UNIT and not args.units:
            continue

        def wanted(view):
            have = status[unit][view] != "⬜" or (RAW / f"{unit}_{view}.png").exists()
            return args.force or not have

        if "s" in args.views and wanted("s"):
            jobs.append(("base", unit))
            if not args.chain:
                continue
        elif not (RAW / f"{unit}_s.png").exists():
            continue  # nothing to base other views on, and S was not asked for
        todo = [v for v in args.views if v != "s" and wanted(v)]
        if args.mode == "grid" and len(todo) >= 2:
            jobs.append(("grid", unit, todo))
        else:
            jobs += [("sheet", unit, v) for v in todo]
    if args.buildings:
        have = parse_buildings()
        # The wall is a kit of pieces (skill command `wall`), not one image:
        # it is made by hand in the chat, never by `all`.
        slugs = [b for b in BUILDINGS if b != "wall"] if args.buildings == ["all"] else args.buildings
        for slug in slugs:
            if slug not in BUILDINGS:
                sys.exit(f"unknown building {slug!r}; known: {', '.join(BUILDINGS)}")
            exists = have.get(slug, "⬜") != "⬜" or (RAW / f"building_{slug}.png").exists()
            if args.force or not exists:
                jobs.append(("building", slug))
    return jobs


def describe(job):
    if job[0] == "building":
        return f"building {BUILDING_NAMES.get(job[1], job[1])}"
    if job[0] == "base":
        return f"base {job[1]}"
    if job[0] == "sheet":
        return f"sheet {job[1]} {job[2].upper()}"
    return f"sheets {job[1]} {','.join(v.upper() for v in job[2])}"


def run_importer(args, raw, out, extra=()):
    cmd = ["cargo", "run", "--release", "-q", "-p", "realms-client", "--example",
           "import_sheet", "--", str(raw), str(out), *extra]
    r = subprocess.run(cmd, cwd=ROOT, capture_output=True, text=True)
    sys.stdout.write("".join(f"    {l}\n" for l in r.stdout.splitlines()))
    warn = [l for l in r.stderr.splitlines() if "warning" in l]
    sys.stderr.write("".join(f"    {l}\n" for l in warn))
    if r.returncode != 0:
        raise RuntimeError("import_sheet failed:\n" + r.stderr[-800:])
    return warn


def finish_sheet(args, unit, view, report):
    """Import + register + index for a raw sheet that is on disk."""
    if args.raw_only:
        set_status(unit, view, "🎨", only_if="⬜")
        report.append((unit, view, "raw saved"))
        return
    extra = []
    if unit in BIG_CELL:
        cell, height = BIG_CELL[unit]
        extra = ["--cell", str(cell), "--height", str(height)]
    warn = run_importer(args, RAW / f"{unit}_{view}.png", UNITS / f"{unit}_{view}.png", extra)
    register_sheet(unit, view)
    set_status(unit, view, "✅")
    report.append((unit, view, "imported" + (" - CHECK: " + warn[0].strip() if warn else "")))


def finish_building(args, slug, report):
    raw = RAW / f"building_{slug}.png"
    if args.raw_only:
        set_building_status(slug, "🎨", only_if="⬜")
        report.append((slug, "image", "raw saved"))
        return
    warn = run_importer(args, raw, UNITS / f"building_{slug}.png",
                        ["--building", str(BUILDINGS[slug][1])])
    register_building(slug)
    set_building_status(slug, "✅")
    note = " - CHECK MILL_HUB in art.rs against the new art" if slug == "mill" else ""
    report.append((slug, "image", "imported" + note + (" - CHECK: " + warn[0].strip() if warn else "")))


def execute(args, key, jobs):
    gen = Generator(args, key)
    report = []
    for n, job in enumerate(jobs, 1):
        kind, unit = job[0], job[1]
        print(f"[{n}/{len(jobs)}] {describe(job)}")
        try:
            if kind == "building":
                parts = building_refs(unit) + [{"text": describe(job)}] + extra_parts(args)
                data, mime = gen.image(parts, args.aspect or BUILDINGS[unit][2])
                to_png(data, mime, RAW / f"building_{unit}.png")
                print(f"    saved assets/raw/building_{unit}.png")
                finish_building(args, unit, report)
                continue
            has_s = kind != "base"
            parts = refs(unit, has_s) + [{"text": describe(job)}] + extra_parts(args)
            if kind == "grid":
                aspect = args.aspect or GRID_ASPECT.get(len(job[2]), "1:1")
            else:
                aspect = args.aspect or STRIP_ASPECT
            data, mime = gen.image(parts, aspect)
            if kind == "grid":
                with tempfile.TemporaryDirectory() as tmp:
                    grid = Path(tmp) / f"{unit}_grid.png"
                    to_png(data, mime, grid)
                    views = ",".join(job[2])
                    # Split into one raw PNG per view; the throwaway imports go to tmp.
                    run_importer(
                        args, grid, Path(tmp) / "{view}.png",
                        ["--rows", views, "--save-bands", str(RAW / f"{unit}_{{view}}.png")],
                    )
                for v in job[2]:
                    finish_sheet(args, unit, v, report)
            else:
                view = "s" if kind == "base" else job[2]
                to_png(data, mime, RAW / f"{unit}_{view}.png")
                print(f"    saved assets/raw/{unit}_{view}.png")
                finish_sheet(args, unit, view, report)
        except (ApiError, RuntimeError, OSError) as e:
            print(f"    FAILED: {e}")
            report.append((unit, "image" if kind == "building" else "/".join(job[2:]) or "s", f"FAILED: {str(e)[:120]}"))
    return report


# ---------------------------------------------------------------------- main


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--units", nargs="+", metavar="UNIT", help="only these units (default: every unit with missing sheets)")
    ap.add_argument("--views", default=",".join(VIEWS), help="views to generate, comma separated (default: all)")
    ap.add_argument("--buildings", nargs="+", metavar="NAME",
                    help="building images to make (slug like townhall, or 'all' for every missing one); alone, no units")
    ap.add_argument("--note", default="", help="free text added to every request: a fix, a detail to change")
    ap.add_argument("--ref", action="append", default=[], metavar="PATH",
                    help="extra reference image from the repo (repeatable), e.g. assets/raw/archer_s.png")
    ap.add_argument("--mode", choices=["sheet", "grid"], default="sheet",
                    help="sheet: one request per view (default); grid: one request per unit with a row per view")
    ap.add_argument("--chain", action="store_true", help="also make the other views right after a unit's S sheet")
    ap.add_argument("--force", action="store_true", help="regenerate sheets that already exist (overwrites assets/raw)")
    ap.add_argument("--raw-only", action="store_true", help="save assets/raw only; no import, no sheets.rs, no ✅")
    ap.add_argument("--dry-run", action="store_true", help="list what would be generated and exit")
    ap.add_argument("--model", default=os.environ.get("GEMINI_IMAGE_MODEL", DEFAULT_MODEL))
    ap.add_argument("--size", default="2K", help="image size: 1K, 2K or 4K (default 2K)")
    ap.add_argument("--aspect", help=f"aspect ratio of the image (default {STRIP_ASPECT} for a strip)")
    ap.add_argument("--retries", type=int, default=2, help="extra tries when the model answers without an image")
    ap.add_argument("--list-models", action="store_true", help="print the image models this key can use and exit")
    args = ap.parse_args()
    args.views = [v.strip().lower() for v in args.views.split(",") if v.strip()]
    args.units = [u.lower() for u in args.units or []]
    args.buildings = [b.lower().replace(" ", "") for b in args.buildings or []]
    for i, ref in enumerate(args.ref):
        path = (ROOT / ref).resolve()
        if ROOT not in path.parents or not path.is_file() or path.suffix.lower() not in (".png", ".jpg", ".jpeg"):
            sys.exit(f"--ref {ref!r}: must be a png/jpg file inside the repo")
        args.ref[i] = path
    bad = [v for v in args.views if v not in VIEWS]
    if bad:
        sys.exit(f"unknown view(s) {bad}; use {','.join(VIEWS)}")

    status = parse_status()
    jobs = plan(args, status)
    if args.dry_run:
        print(f"model {args.model}, size {args.size}, mode {args.mode}")
        for j in jobs:
            print("  would run:", describe(j))
        print(f"{len(jobs)} request(s).")
        return

    key = os.environ.get("GEMINI_API_KEY") or os.environ.get("GOOGLE_API_KEY")
    if not key:
        # Behind a proxy that injects the x-goog-api-key header itself (the cloud
        # environment's network secret) no local key exists: send a placeholder
        # that the proxy overwrites. Without such a proxy the API answers 400.
        key = "proxy-injected"
        print("No GEMINI_API_KEY set: assuming the proxy injects the key.")
    if args.list_models:
        req = urllib.request.Request(f"{API}/models?pageSize=200", headers={"x-goog-api-key": key})
        with urllib.request.urlopen(req, timeout=60) as r:
            for m in json.load(r).get("models", []):
                if "image" in m["name"]:
                    print(m["name"].removeprefix("models/"), "-", m.get("displayName", ""))
        return
    if not (RAW / f"{STYLE_UNIT}_s.png").exists():
        sys.exit(f"missing style reference assets/raw/{STYLE_UNIT}_s.png")
    if not jobs:
        print("Nothing to generate: every selected sheet already exists.")
        return

    report = execute(args, key, jobs)
    if shutil.which("cargo"):  # keep the sheets.rs entries rustfmt-clean
        subprocess.run(["cargo", "fmt", "--all"], cwd=ROOT, check=False)
    print("\nSummary")
    for unit, view, what in report:
        print(f"  {unit:8} {view:10} {what}")
    print("\nLook at assets/raw/ (and play a match) before committing. "
          "Fix a bad one with: --units <unit> --views <view> --force")
    # Non-zero when a request failed, after everything that worked was saved
    # (the GitHub workflow still commits those, then reports the failure).
    if any(what.startswith("FAILED") for _, _, what in report):
        sys.exit(1)


if __name__ == "__main__":
    main()
