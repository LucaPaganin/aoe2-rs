"""Sprite pipeline driver (docs/sprite-pipeline.md).

    python tools/blender/build.py fetch
    python tools/blender/build.py render soldier [worker ...|all] [--quality draft|final]
                                         [--out DIR] [--report DIR] [--anims]
    python tools/blender/build.py check

`fetch` and `check` need only the standard library (+ Pillow for formats);
`render` needs the `bpy` wheel. Run with the Python that has it.
"""

import argparse
import hashlib
import os
import shutil
import sys
import tomllib
import urllib.request
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
CACHE = os.environ.get("FERRUM_SPRITE_CACHE", os.path.expanduser("~/.cache/ferrum-sprites"))
QUALITY = {"draft": 8, "final": 48}


def manifest():
    with open(os.path.join(HERE, "manifest.toml"), "rb") as f:
        return tomllib.load(f)


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def src_dir(m, sid):
    s = m["source"][sid]
    return os.path.normpath(os.path.join(CACHE, "src", sid, s.get("root", ".")))


# ------------------------------------------------------------------- fetch


def fetch(m):
    os.makedirs(os.path.join(CACHE, "zips"), exist_ok=True)
    for sid, s in m["source"].items():
        z = os.path.join(CACHE, "zips", sid + ".zip")
        if not (os.path.exists(z) and sha256(z) == s["sha256"]):
            print("downloading", sid, s["url"])
            req = urllib.request.Request(s["url"], headers={"User-Agent": "ferrum-realms-sprite-pipeline"})
            with urllib.request.urlopen(req, timeout=300) as r, open(z, "wb") as f:
                shutil.copyfileobj(r, f)
        got = sha256(z)
        if got != s["sha256"]:
            sys.exit(f"{sid}: sha256 mismatch ({got}); the source changed, review and update the manifest")
        dest = os.path.join(CACHE, "src", sid)
        if not os.path.isdir(dest):
            with zipfile.ZipFile(z) as zf:
                zf.extractall(dest)
        print("ok", sid)


# ------------------------------------------------------------------- check


def check(m):
    bad = 0
    for sid, s in m["source"].items():
        for k in ("url", "sha256", "license", "author", "page"):
            if k not in s:
                print(f"source {sid}: missing {k}")
                bad += 1
        if s.get("license") != "CC0-1.0":
            print(f"source {sid}: licence {s.get('license')!r} is not CC0-1.0")
            bad += 1
    for name, u in m.get("unit", {}).items():
        if "source" in u and u["source"] not in m["source"]:
            print(f"unit {name}: unknown source {u['source']}")
            bad += 1
    print("manifest ok" if not bad else f"{bad} problem(s)")
    return bad == 0


# ------------------------------------------------------------------ render


def render(m, names, quality, out, report, anims, out_nodes):
    import bpy  # noqa: F401  (fail early with a clear message if missing)

    import buildings
    import nodes
    import units

    samples = QUALITY[quality]
    allnames = list(m.get("unit", {})) + list(m.get("building", {})) + list(m.get("node", {}))
    todo = allnames if names == ["all"] else names
    for name in todo:
        print("== render", name)
        if name in m.get("unit", {}):
            units.render_unit(m, name, src_dir, CACHE, samples, out, report, anims)
            if m["unit"][name].get("actions"):
                units.render_actions(m, name, src_dir, CACHE, samples, out, report)
        elif name in m.get("building", {}):
            buildings.render_building(m, name, src_dir, CACHE, samples, out, report)
        elif name in m.get("node", {}):
            nodes.render_node(m, name, src_dir, CACHE, samples, out_nodes, report)
        else:
            sys.exit(f"unknown asset {name}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("cmd", choices=["fetch", "render", "check"])
    ap.add_argument("names", nargs="*")
    ap.add_argument("--quality", choices=list(QUALITY), default="final")
    ap.add_argument("--out", default=os.path.join(ROOT, "assets", "units"))
    ap.add_argument("--report", default=None)
    ap.add_argument("--out-nodes", default="assets/nodes", help="where trees, ore and bushes go")
    ap.add_argument("--anims", action="store_true", help="also render attack/idle/death for the report")
    a = ap.parse_args()
    m = manifest()
    if a.cmd == "fetch":
        fetch(m)
    elif a.cmd == "check":
        sys.exit(0 if check(m) else 1)
    else:
        sys.path.insert(0, HERE)
        render(m, a.names or ["all"], a.quality, a.out, a.report, a.anims, a.out_nodes)


if __name__ == "__main__":
    main()
