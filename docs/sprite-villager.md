# Villager 3D prototype (free tools only)

Status: **prototype**, one unit, not wired into the game. Branch
`claude/project-thread-c4ekg2` (from `claude/project-thread-3voiha`, which has the
style layer in `docs/sprite-style.md`). Script: `tools/blender/villager.py`
(+ `villager_sheet.py` for contact sheets).

## Recipe (zero cost, all CC0)

| Part | Source | Licence |
|---|---|---|
| Body + skeleton (1.83 m, realistic proportions) | Quaternius Universal Animation Library 2, "Mannequin" | CC0 |
| idle, walk | UAL 1 clips `Idle_Loop`, `Walk_Formal_Loop` | CC0 |
| walk carrying, chop a tree | UAL 2 clips `Walk_Carry_Loop`, `TreeChopping_Loop` | CC0 |
| Clothes (tunic, trousers, boots, skin, hair) | body faces coloured by region (vertex colours), so they deform with the body | ours |
| Hat, belt, hatchet, log bundle | primitives built in `villager.py`, follow a bone every frame | ours |
| Look | emission cel shading + outline + team mask from `style.py` | ours |

Both libraries share the same skeleton (UE mannequin bone names), so **no
retargeting** is needed. Downloads come from opengameart.org
(`python tools/blender/villager.py fetch`, cache `$FERRUM_SPRITE_CACHE`, never
committed). Not usable from this container: itch.io (Quaternius), mocap.cs.cmu.edu,
archive.org (network policy). CMU mocap would need an extra bone-name retarget; it
is not needed for the villager.

## Run

```sh
python3 -m venv ~/venv && ~/venv/bin/pip install bpy pillow numpy
~/venv/bin/python tools/blender/villager.py fetch
~/venv/bin/python tools/blender/villager.py render --out /tmp/villager --samples 24   # 8 dirs, ~40 s
python3 tools/blender/villager_sheet.py /tmp/villager sheet.png idle:* walk:* carry:* chop:*
python3 tools/blender/villager_sheet.py /tmp/villager g2.png --game 2   # in-game scale
```

Output: `<anim>_<dir>_<NN>.png`, 160 px cell, feet on row 148, standing figure 104 px
(1.0 worker), 8 directions (the client mirrors W, so 5 are enough), idle 4 / walk 8 /
carry 8 / chop 8 frames. `report.txt` has the checks (team pixels, leakage, ground gap).

## Lessons / gotchas

- The UAL 1 FBX clips also animate the armature *object* (yaw, scale); the script
  drops those channels, otherwise every direction looks the same.
- The idle/walk clips are hunched; `POSTURE` bends the spine back 12 degrees.
- Axe grip is derived from the knuckle line of the right hand (`AXE` sign/roll).
- Game zoom 1 shows a 160 px cell at 1/4 size (TILE 32 = 128/4), zoom 2 at 1/2.

## In the game (PR)

`villager_sheet.py --export` writes the strips into `assets/units/`: `worker_<view>` (walk, 4
frames starting on the passing pose), `worker_chop_<view>` and `worker_mine_<view>` (8 frames,
mining reuses the chop clip with a pickaxe), `worker_carry_<view>` (4 frames, logs in the arms,
used for a wood-carrying unit). Client: `WorkKind::Carry`, `Art::carry_frame`, worker
`cycle_len` 0.6 tiles (measured). Build/forage/farm strips are still the old PR #17 model.

## Open

Wire into the client (new rows: carry, chop), more variety (female mannequin exists in
the pack), pick/mine/build clips (UAL has `Farm_*`, `Fixing_Kneeling`; mining has no
clip, would be hand-posed), other units reuse the same body with other clothes/weapons.

## Two hands, loads on the model (update)

- Chop and mine are authored two-handed: the clip's arm swing is one-handed, so the tool follows
  key poses (`SWING` in `villager.py`) in the chest's frame and both arms are solved by IK onto the
  handle (the script reports hand-to-handle error, 0 cm, and elbow side).
- The old client dot that filled with the carried amount is gone. Loads are drawn on the model:
  `worker_carry_{,food_,gold_,stone_}<view>` (logs, berry basket, gold ingots, stones).

## Acceptance checklist (look at one enlarged key frame per action before showing anything)

1. Tool held the way the real tool is held: axe and pickaxe with two hands (right high, left low), hammer in one hand.
2. No indicator above the unit: the load is only on the body (logs, berry basket, gold ingots, stones).
3. Feet on the ground (`ground_gap` in `report.txt`), figure about 1.0 worker tall (kneeling and bending are lower).
4. Team colour readable: tunic / dress in the team blue, `leaked` pixels under 40 per view.
5. Tool and load readable at game zoom 2 (a 160 px cell is drawn at 80 px).
6. Same scale and style for the woman (`--female`, prefix `workerf_`, chosen by entity id in the client).

## Build, forage, farm, woman (update)

- build = kneeling pose frozen from `Fixing_Kneeling`, with a mallet swing authored like the axe (`HAMMER_SWING`: raised above the head, strike, rebound, IK on the right hand, big mallet);
  forage = `Farm_Harvest`; farm = `Farm_PlantSeed`. All CC0, no retarget.
- Woman: `Mannequin_F` (same skeleton, so the male clips drive it): dress = body faces in team colour down to
  mid-calf with the hem flared outwards, kerchief and ponytail instead of the straw hat.
  Client: sheet variant 1 of the worker (`SHEETS_ALT`, `WORK_SHEETS_ALT`), picked by `entity id % 2`.
- Atlas: 72.9% of 2048 with both variants (test limit 85%).
