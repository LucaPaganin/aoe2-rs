# Archer (long bow) 3D, free tools only

Same recipe as the villager, the footman and the pikeman (`docs/sprite-villager.md`): Quaternius UAL 2 mannequin
(CC0), clothes as vertex colours, our own primitives, free CC0 mocap, style layer from `style.py`.
Script: `tools/blender/archer.py` (imports the helpers of `villager.py`). Replaces `assets/units/archer_*.png` (Gemini).

| Part | How |
|---|---|
| Tunic to the upper thigh with short sleeves | team colour (team mask, recoloured per player) |
| Linen forearm (right), leather bracer (left), gloves, ochre-olive leggings, boots, belt | vertex colours on the body |
| Hood with a drooping point, open at the face | primitive following the head (forest green, far from the team hues) |
| Quiver with four fletched arrows | primitive following the spine (leather, off-white vanes) |
| Long bow, 1.5 m | primitive rebuilt every frame: limbs bend with the draw (tips go back up to 16 cm), grip wrap, horn nocks |
| String | rebuilt every frame from tip to nock to tip, so it always touches the draw hand |
| Arrow | 0.78 m, wood shaft, steel head, three vanes; nocked from frame 4 of the shot |
| Walk | `Walk_Formal_Loop`, 4 frames from the passing pose, 0.58 tiles per cycle; bow carried upright in the left hand (IK) |
| Shot | 8 frames, authored (there is no free bow clip): see below |
| Death | `Death01` (fall part), 6 frames, east view only; the bow leaves the hand and lands beside the body |

## The shot

Legs are a frozen `Idle_Loop` stance, the whole figure turned side-on to the target (80 deg off the aim) and slid back
0.30 m so bow and arm stay inside the 160 px cell. The head twists (neck 40%, head 60%) until it looks along the
arrow. Both hands are posed by IK on key positions, the bow follows the bow hand and the arrow follows the draw hand:

| Frame | Pose |
|---|---|
| 0 | release: draw hand flung back past the ear, string straight, no arrow (the sim fires at this moment) |
| 1 | follow-through |
| 2 | bow lowered, draw hand drops from the face |
| 3 | draw hand reaches into the quiver over the shoulder |
| 4 | nock: arrow on the string, bow coming up |
| 5, 6 | raise and draw (draw distance 58%, 86%) |
| 7 | full draw, hand at the corner of the mouth: the last frame is held until the next shot |

The client plays the strip over the attack cooldown (`WorkKind::Attack`, same as the footman and the pikeman), so an
archer that is waiting for its next shot stands at full draw. The arrow in flight (`render.rs::draw_effects`) is the
same arrow: it leaves at shoulder height and has wood shaft, steel head and vanes.

- Bow hand grip = knuckle line vertical, back of the hand to the left of the aim; draw hand = knuckle line vertical,
  palm to the face (hand to target error 0.0 cm in all frames, printed in `report.txt`).
- Gotcha found here: a clip assigned to the armature is re-evaluated when the frame is rendered, which silently
  overwrites pose edits made after `frame_set` (head turn, posture). The script samples the frame, unlinks the action
  and then edits the pose.

## Run

```sh
~/venv/bin/python tools/blender/villager.py fetch          # packs (same as the villager)
~/venv/bin/python tools/blender/archer.py render --out /tmp/archer --anims walk,shoot --samples 24    # 8 dirs
~/venv/bin/python tools/blender/archer.py render --out /tmp/archer --dirs e --anims death --samples 24
python3 tools/blender/villager_sheet.py --export-archer /tmp/archer assets/units
cargo run --release -p realms-client -- 1 --scene duel --zoom 3   # two lines of archers shooting each other
```

## Acceptance checklist (checked on enlarged key frames and in the game before showing)

1. Bow in the left hand in every frame, string hand at the corner of the mouth at full draw, hand error 0 cm.
2. Team colour readable at zoom 1: tunic (`leaked` 16 to 24 pixels per view, limit 40).
3. Feet on the ground, standing figure 0.99 workers tall with the hood (the villager is 1.0).
4. Same body and scale as the villager, footman and pikeman; the 1.5 m bow is a little shorter than the figure is tall.
5. The arrow in flight matches the arrow in the sheet and starts where the bow hand is.
6. No indicator over the unit; all frames inside the cell (smallest margin 10 px).
