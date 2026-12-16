# 3D sprite pipeline (headless Blender)

Renders ready-made CC0 3D models into the game's sprites. Contract, formats and
acceptance criteria: [`docs/sprite-pipeline.md`](../../docs/sprite-pipeline.md).

```sh
python3 -m venv ~/.cache/ferrum-venv && ~/.cache/ferrum-venv/bin/pip install bpy pillow numpy
PY=~/.cache/ferrum-venv/bin/python
$PY tools/blender/build.py fetch                       # download and verify the packs (sha256)
$PY tools/blender/build.py check                       # licences are CC0, keys present
$PY tools/blender/build.py render soldier house        # some assets (draft quality is quick)
$PY tools/blender/build.py render all --quality final --out assets/units   # ~5 minutes, 4 cores
```

Packs are cached in `$FERRUM_SPRITE_CACHE` (default `~/.cache/ferrum-sprites`)
and never committed.

| File | Role |
|---|---|
| `manifest.toml` | sources (url, sha256, licence), units, buildings, render settings |
| `build.py` | CLI: fetch, check, render |
| `units.py` | animated characters (walk strips, 5 views x 4 frames) |
| `recipes.py` | rider on a horse, procedural ram |
| `buildings.py` | buildings: assembly, cabinet projection, team flag, mill hub |
| `scene.py` | shared Blender helpers: FBX import, bones, walk phase picking, render |
| `keytex.py` | re-keys a cloth colour of a texture to the team blue |
| `soldier.py` | shared camera and light (and the first primitives prototype) |
| `pack.py` | outline, contact sheets |

Never name a script `inspect.py` (it shadows the standard library inside bpy).
