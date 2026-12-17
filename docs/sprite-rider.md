# Knight (Rider) 3D, free tools only

Same body as the villager, footman, pikeman and archer (`docs/sprite-villager.md`): Quaternius UAL 2 mannequin (CC0),
colours from `footman.py` (team tunic, mail sleeves, dark trousers, boots) and the footman's helmet with the team crest,
now seated on a free CC0 horse (Quaternius Farm Animals, `tools/blender/manifest.toml`, source `farm`).
Script: `tools/blender/rider.py`. Replaces `assets/units/rider_*.png`. The scout still borrows these sheets (85 % scale).

| Part | How |
|---|---|
| Horse | the pack's mesh, chestnut coat and dark mane/tail/hooves as vertex colours, scale 0.31 (back 1.45 m) |
| Gait | the horse's own `Run` clip, 4 frames; the rider has no clip at all (see below) |
| Saddle cloth, pennon, tunic, helmet crest | team colour (recoloured per player) |
| Saddle, reins | primitives: saddle follows the horse's `Torso` bone, the reins are redrawn every frame from the left hand to the bit |
| Lance | 2.1 m, wood shaft, steel point, vamplate, team pennon; carried leaning forward in the right hand |
| Attack | 8 frames, horse stands (`Idle`, frozen). Frame 0 = the thrust (the sim hits at that moment), 1 recover, 2-4 raise, 5-7 lower and couch again (held until the next blow). The group is slid back 0.7 m so the lance stays inside the cell |
| Death | not made: the horse has a `Death` clip, the rider would have to fall off (next step) |

## How the rider follows the horse

The mannequin is posed from its rest pose every frame: the pelvis goes to the horse's `Torso` bone plus the height
of the back measured on the horse mesh at rest, the spine leans a few degrees, the feet go to stirrup points beside
the pelvis and both hands to grip points, all by IK with the elbow/knee side chosen per frame (as in the archer).
Gripping a shaft is a fist, which has no direction: both signs of the grip axis are tried and the better reached one
wins, but the lance itself keeps its own direction (bug found here: it flipped end for end in some frames).

Gotchas found here: the farm pack's FBX clips also animate the armature *object* (scale, yaw), which silently ignores
`rotation_euler` and `scale`; the script drops the non-bone channels (same as `villager.py::load_rig`). The armature's
rotation mode is quaternion, so set `rotation_mode = "XYZ"` before using `rotation_euler`. The horse mesh is low
poly: measuring its back needs a wide window along the body (±1.3 units), not ±0.4.

## Run

```sh
~/venv/bin/python tools/blender/villager.py fetch && ~/venv/bin/python tools/blender/build.py fetch   # packs
~/venv/bin/python tools/blender/rider.py render --out /tmp/knight --anims walk,attack --samples 24 --dirs s,se,e,ne,n   # ~30 s
python3 tools/blender/villager_sheet.py --export-rider /tmp/knight assets/units rider
cargo run --release -p realms-client -- 1 --scene joust --zoom 3     # two lines of riders charging
```

## Acceptance checklist (checked on enlarged frames and in the game)

1. Both hands on the reins and the lance in every frame (IK error printed in `report.txt`, max 0.9 cm).
2. Team colour readable at zoom 1: saddle cloth, tunic, crest, pennon (`leaked` 18 to 25 pixels, limit 40).
3. Hooves on the foot row; all frames inside the 256 px cell (smallest margin 10 px).
4. The same body and scale as the other 3D soldiers; horse back 1.45 m, rider head above the horse's head.
5. The thrust lands on frame 0 and the strip is played over the attack cooldown (`WorkKind::Attack`, like the pikeman).
6. Atlas: units page 79.6 % of 2048 (test limit 85 %). A scout sheet of its own or the ram will NOT fit without a
   decision (second units page or 4096 texture).
