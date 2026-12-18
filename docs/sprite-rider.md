# Knight (Rider) and scout 3D, free tools only

Same body as the villager, footman, pikeman and archer (`docs/sprite-villager.md`): Quaternius UAL 2 mannequin (CC0),
colours from `footman.py` (team tunic, mail sleeves, dark trousers, boots) and an own helm (the foot soldier's helmet was too small on a rider),
now seated on a free CC0 horse (Quaternius Farm Animals, `tools/blender/manifest.toml`, source `farm`).
Script: `tools/blender/rider.py`. Replaces `assets/units/rider_*.png`. The scout has its own sheets (`--unit scout`, below).

| Part | How |
|---|---|
| Horse | the pack's mesh, chestnut coat and dark mane/tail/hooves as vertex colours, scale 0.31 (back 1.45 m) |
| Face | lighter coat on the head, a white blaze down the face and two dark eyes, so the head reads against the chest when the horse comes towards the camera (before, the head was the same flat brown as the chest and looked missing) |
| Gait | the horse's own `Run` clip, 4 frames; the rider has no clip at all (see below) |
| Helm | bright steel dome, brass brow band, nasal, cheek plates, neck guard, tall team-colour plume with a tail |
| Saddle cloth, pennon, tunic, plume | team colour (recoloured per player) |
| Saddle, reins | primitives: saddle follows the horse's `Torso` bone, the reins are redrawn every frame from the left hand to the bit |
| Lance | 2.1 m, wood shaft, steel point, vamplate, team pennon; carried leaning forward in the right hand |
| Attack | 8 frames, horse stands (`Idle`, frozen). Frame 0 = the thrust (the sim hits at that moment), 1 recover, 2-4 raise, 5-7 lower and couch again (held until the next blow). The group is slid back 0.7 m so the lance stays inside the cell |
| Death | not made: the horse has a `Death` clip, the rider would have to fall off (next step) |

## Scout

`rider.py render --unit scout` and `villager_sheet.py --export-rider DIR assets/units scout` (files `scout_*`,
`scout_attack_*`). Same horse and same IK, but lighter: dun coat, horse scale 0.285 (0.92 of the knight's), the
villager's clothes (team tunic, no mail), a steel kettle hat with a wide brim (reads from every side; Luca: no bare heads), a 1.7 m javelin with no
vamplate or pennon. Team colour is the tunic and the saddle cloth (`leaked` 10 to 12 pixels). The client no longer
scales the scout down: it draws its own sheets.

## How the rider follows the horse

The mannequin is posed from its rest pose every frame: the pelvis goes to the horse's `Torso` bone plus the height
of the back measured on the horse mesh at rest, the spine leans a few degrees, the feet go to stirrup points beside
the pelvis and both hands to grip points, all by IK with the elbow/knee side chosen per frame (as in the archer).
Gripping a shaft is a fist, which has no direction: both signs of the grip axis are tried and the better reached one
wins, but the lance itself keeps its own direction (bug found here: it flipped end for end in some frames).

**Bug that cost two rejected reviews:** the mannequin comes with the action `A_TPose` assigned, which Blender
re-evaluates at render time over every bone rotation set in Python (lean, nod), while IK and location survive. So
the numbers measured in Python were of a pose that was never rendered, the lean did nothing, and the head cover
(placed from the Python pose) floated away from the rendered head. `rider.py` now sets `arm.animation_data.action = None`
and `report.txt` checks the result numerically (see the checklist). Same gotcha as the archer; any new script that
poses the mannequin by hand must unlink the action first.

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
5. Head cover on the head: the head-top vertices of the skinned body against the same point carried by the helm/hat, `head cover` 0.0 cm in `report.txt`; look at one frame enlarged with the cover hidden (`RIDER_HIDE_HELMET=1`) if in doubt.
   Elbows bent: `elbow angle` (deviation from straight) 55 to 70 deg while galloping, at least 39 in the thrust.
6. Upright back: shoulders over the pelvis, tilt printed per animation in `report.txt` (`trunk tilt`, base of the neck over the pelvis: -1 deg; Luca: "devono stare dritti"). The mannequin's rest spine leans back, so `LEAN = 11` per spine bone is needed.
7. The thrust lands on frame 0 and the strip is played over the attack cooldown (`WorkKind::Attack`, like the pikeman).
8. Elbows tucked: of all pole angles that reach the grip, the elbow closest to 0.27 m from the body's centre line wins (`ELBOW_OUT`), so the arms do not flare out. Horse face: eyes and blaze visible in the south view.
9. Atlas: the units with a big cell (rider, scout, ram) live on their own third page (`art.rs::big_cell_kind`):
   units page 59.1 %, big units page 52.3 % (with idle and death for both riders), test limit 85 % each.
10. Every unit ships with all its animations (Luca's rule): walk, attack, **idle** and **death**.
    - Idle: 6 frames of the horse's own Idle clip (breathing, head, tail), rider seated with the lance carried; played slowly (one loop per 2.6 s, `WorkKind::Idle`, render.rs) whenever the unit stands still with no order.
    - Death: 6 frames, east view only (`rider.py` mode `fall`): the horse plays its Death clip (rears and collapses on its left), the rider is thrown out of the saddle to the right and lands on his back beside it, the lance drops flat. One rigid move of the whole rider (armature object + IK targets), constants `FALL_*` at the top of `rider.py`; never below the ground (`low < 0.02` push). Reins are hidden once he leaves the saddle. Wired through `WorkKind::Death` like the footman's corpse strip.
