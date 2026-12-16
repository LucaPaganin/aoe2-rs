# Blender sprite prototype (exploratory, not wired into the game)

Headless Blender through the `bpy` PyPI wheel (Python 3.13, ~370 MB, no GUI).

```sh
python3 -m venv /tmp/bl && /tmp/bl/bin/pip install bpy pillow
/tmp/bl/bin/python tools/blender/soldier.py /tmp/render --samples 48   # ~1 min, 152 frames
/tmp/bl/bin/python -I tools/blender/pack.py /tmp/render /tmp/sheets \
    --compare assets/units/soldier_se.png
```

`soldier.py` builds the soldier from primitives (armature + rigid parts),
poses it analytically (`pose()`: walk 8 frames, attack 10, idle 1) and renders
8 directions with an orthographic camera (25 degrees elevation, sun from the
top-left, 160 px cells, figure 104 px tall, feet on row 148, team blue
#3070D8). `pack.py` adds the outline, downsamples 2x and writes one strip per
animation and direction plus contact sheets. Output stays out of the repo.

## Ready-made CC0 models (Quaternius packs, from OpenGameArt)

`render_pack.py` renders an animated FBX character with the same camera, light
and cell layout (8 directions, actions picked by name), `keytex.py` keys the
pack's red cloth to the team blue, and `render_static.py` renders buildings.
All three feed `pack.py`. Packs tried (all CC0): "RPG Characters" (Warrior:
walk, run, sword attack, idle, death, hit), "Ultimate Animated Character Pack"
(Knight, Soldier, Worker...: walk, idle, punch, pick-up, defeat) and "Medieval
Village Pack" (house, inn, sawmill, blacksmith, stable, mill, bell tower...).
Downloaded files stay out of the repo.
