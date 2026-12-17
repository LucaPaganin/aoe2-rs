# Pikeman (spear) 3D, free tools only

Same recipe as the villager and the footman (`docs/sprite-villager.md`, `docs/sprite-footman.md`): Quaternius UAL 2
mannequin (CC0), clothes as vertex colours, our own primitives, free CC0 mocap, style layer from `style.py`.
Script: `tools/blender/pikeman.py` (imports the helpers of `villager.py`). Replaces `assets/units/pikeman_*.png` (Gemini).

| Part | How |
|---|---|
| Padded jerkin to the upper thigh and its sleeves, spear pennon | team colour (team mask, recoloured per player) |
| Linen forearms and collar, leather gloves, ochre leggings, boots, hair | vertex colours on the body |
| Kettle hat (steel dome, sloping brim, leather band), belt | primitives following the head / pelvis |
| Spear: 1.5 m shaft, steel butt, socket, leaf head, team pennon | primitive, held in the rear fist, front hand on the shaft |
| Walk | `Walk_Formal_Loop`, 4 frames from the passing pose, 0.58 tiles per cycle; spear carried at 58 deg in both hands (IK) |
| Attack | legs from `Sword_Attack` (a lunge), 8 frames, frame 0 = thrust landing; spear thrust authored (below) |
| Death | `Death01` (fall part), 6 frames, east view only; the spear leaves the hand and lands beside the body |

## Two hands on the spear

- Grip frame of each hand = knuckle line turned about the back-of-hand normal (`GRIP`: rear hand 0 deg, roll -30;
  front hand 55 deg, roll 60; found by sweeping and measuring the hand-to-shaft error), so the fist wraps the shaft.
- The spear sits in the rear (right) fist wherever that ends up; the front hand is placed on the shaft at the
  distance `gap` ahead of it. Hand error to the shaft: 0.0 cm in all frames (printed in `report.txt`).
- The IK solver alone leaves the hand orientation 60+ deg off in the lunge. Fix: IK for position, then a Copy
  Rotation constraint on the hand from the same target for the orientation.
- Thrust: the front hand stays put and guides, the rear fist pushes the shaft through it (`THRUST` table =
  distance between the hands over the cycle: draw back, drive, recover), like a real spear thrust.
- The mocap trunk is a sword swing (twisted, leaning): spine, shoulders, neck and head are reset and the trunk
  is turned to the unit's heading and leaned 14 deg (`straighten`). The spear is aimed along the heading, not
  along the trunk, so it always points at the target.
- The figure is slid back while thrusting so the wide lunge plus the spear stays inside the 160 px cell.

## Run

```sh
~/venv/bin/python tools/blender/villager.py fetch          # packs (same as the villager)
~/venv/bin/python tools/blender/pikeman.py render --out /tmp/pikeman --samples 24   # 8 dirs, ~40 s
python3 tools/blender/villager_sheet.py --export-pikeman /tmp/pikeman assets/units
```

Client: `WorkKind::Attack` (blow at the moment the sim applies damage, strip played over the attack cooldown) and
`WorkKind::Death` for the pikeman, entries in `sheets::WORK_SHEETS`; `cycle_len(Pikeman)` 0.58.

## Atlas

One 2048 page was full (84.2%, attack 8 and death 6 frames were already the cut-down version). The atlas now has two
pages, `Sprite::page` and `Art::texture(sprite)`: page 0 = world (trees, mines, buildings, scaffolds, icons, 23% used),
page 1 = unit sheets and work strips (61% used, both 2048). Each page falls back to 4096 on its own if it ever overflows.
The `atlas_fits_default_size` test checks both pages. The frame counts could go back up (10 and 8) if wanted.

## Acceptance checklist (checked on enlarged key frames and at zoom 1 before showing)

1. Both hands on the shaft in every frame (hand-to-shaft error 0 cm), gloves visible.
2. Team colour readable at zoom 1: jerkin, sleeves, pennon (`leaked` under 40 pixels per view).
3. Feet on the ground, standing figure 1.00 workers tall with the hat.
4. Same body and scale as the villager and the footman.
5. Shaft does not go through the body: closest approach to trunk and legs 2.4 cm (radius 2.6 cm: it rests against the jerkin, no deeper).
6. No indicator over the unit; all frames inside the cell (smallest margin 2 px).
