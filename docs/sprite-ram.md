# Battering ram 3D, our own model, free tools only

`tools/blender/ram.py` builds the ram from primitives (same helpers, cel material, outline and team mask as the
other 3D units, `villager.py`/`style.py`). No source pack, no rig: every part is a rigid mesh moved by a matrix per
frame. It supersedes the old `recipes.py::build_ram` (still used by `build.py`, but not by the game any more).

Run (bpy venv, see docs/sprite-rider.md for the setup):

    python tools/blender/ram.py render --out /tmp/ram [--dirs s,se,e,ne,n] [--anims walk,attack,death] [--frames 0,3]
    python tools/blender/villager_sheet.py --export-ram /tmp/ram assets/units      # strips, 320 px cells

## Model (metres, faces -Y)

Timber chassis on four spoked wheels (radius 0.45, iron tyre, four spokes), six posts, top plates, a chain rail,
a planked gable roof (6 strips per slope, one team-colour cloth strip each), team banners hanging from the eaves,
team triangle on both gable boards, team pennon on the ridge. The log (2.9 m, three iron bands, iron collar, steel
cone head with two horns) hangs on two chains from the rail: a pendulum of length 0.98 m.

## Animations (all of them, Luca's rule)

| Strip | Frames | How |
|---|---|---|
| walk (`ram_{view}`) | 4 | wheels turn 90 deg per loop (the four spokes repeat every 90 deg, so `anim.rs::cycle_len` 0.33 stays right), small bob, log sways |
| attack (`ram_attack_{view}`) | 6 | pendulum: drawn back, thrown forward, frame 0 = the blow (`WorkKind::Attack`, played over the cooldown), the whole ram jolts back 6 cm |
| death (`ram_death_e`) | 6 | east view only: roof halves open and sag, banners drop flat, log breaks its chains and hits the ground, front wheels splay, frame dips (`WorkKind::Death`) |
| idle | 0 shipped | a standing ram shows its walk frame 0 (wheels stopped). `--anims idle` renders a 4-frame sway, not shipped: the big atlas page has no room for 20 more frames |

## Checks

- Cell margin (`report.txt`): walk 25 px, attack 10 px, death 12 px (0 = cut by the cell).
- Team colour: ~5600 px at the se view, leaked ~170 (a lot of cloth; the ram is much bigger than a soldier).
- Atlas: the big page (riders, scout, ram) is now **80.6 %** of 2048x2048 (test limit 85 %, overflow around 83 %).
  It is nearly full: another big-cell unit needs a fourth page or a 4096 page.
- In game: `--scene joust` has two rams walking on a house (walk and standing seen; attack/death use the same wiring as the riders).
