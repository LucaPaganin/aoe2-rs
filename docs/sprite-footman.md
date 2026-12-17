# Footman (soldier) 3D, free tools only

Same recipe as the villager (`docs/sprite-villager.md`): Quaternius UAL 2 mannequin (CC0), clothes as vertex
colours, our own primitives, free CC0 mocap, style layer from `style.py`. Script: `tools/blender/footman.py`
(imports the helpers of `villager.py`). Replaces `assets/units/soldier_*.png` (Gemini).

| Part | How |
|---|---|
| Tunic to the knee, shield face, helmet crest and plume | team colour (team mask, recoloured per player) |
| Mail sleeves and coif, leather gloves and bracers, dark trousers, boots | vertex colours on the body |
| Helmet (steel cap, brow band, nasal, cheek guards, crest), belt | primitives following the head / pelvis |
| Sword (grip, pommel, cross-guard, 0.74 m blade) and round shield (rim, boss, handle) | primitives following the hands |
| Walk | `Walk_Formal_Loop`, 4 frames from the passing pose, 0.58 tiles per cycle (same as the worker) |
| Attack | `Sword_Attack`, 10 frames, rotated so frame 0 is the blow landing; the client plays it over the attack cooldown |
| Death | `Death01` (fall part only), 8 frames, east view only (corpses are drawn from the side and mirrored) |

Idle is the walk's passing pose (feet together, arms held as in walk), as for the villager.

## Hands

- Sword: the grip is derived from the right hand's knuckle line (blade = pinky-to-index direction tilted 35 deg
  towards the forearm, flat of the blade facing out from the back of the hand). In the attack the right arm is the
  mocap's own, so the blade follows the real swing.
- Walk: the clip's arms swing freely, which would wave the sword around, so both hands are posed by IK
  (position and rotation): sword at the ready in front of the right hip, shield across the chest. The script
  reports the hand error (mean 0.9 cm). In the attack only the shield hand is IK; in death nothing is.

## Run

```sh
~/venv/bin/python tools/blender/villager.py fetch          # packs (same as the villager)
~/venv/bin/python tools/blender/footman.py render --out /tmp/footman --samples 24   # 8 dirs, ~35 s
python3 tools/blender/villager_sheet.py --export-footman /tmp/footman assets/units
```

Client: `WorkKind::Attack` (phase = 1 - cooldown/cooldown_max, so the blow lands when the sim applies damage) and
`WorkKind::Death` (corpses play it over 0.8 s, then lie still and fade). Atlas 79.8% of 2048 (limit 85%).

## Acceptance checklist (checked on enlarged key frames before showing)

1. Sword in the fist, blade out of the index side, cross-guard in front of the hand: attack frame 0 and walk frame 1.
2. Shield strapped to the left arm, team-coloured face readable from the front (walk S), no extra indicator.
3. Feet on the ground, 1.02 workers tall standing (helmet crest included).
4. Team colour readable at zoom 1: tunic, shield face, crest and plume; `leaked` pixels under 40 per view.
5. Same body and scale as the villager (same rig, same 104 px figure).
6. Death sprite fits the 160 px cell (the figure is slid forward while it falls so head and sword are not cut).
