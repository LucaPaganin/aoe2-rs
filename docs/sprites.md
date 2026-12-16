# Unit sprite sheets

Painted units (`client/src/art.rs`) can be replaced, one unit at a time, by
sprite sheets drawn by hand or with an image model. This file is the spec for
those sheets and the prompts used to make them. What exists and what is
still missing is tracked in [`sprite-status.md`](sprite-status.md).

## Views

The camera looks down at the map from the south (top-down 3/4). A unit can
face 8 directions, but only **5 views are drawn**; the west-facing ones are
mirrors of the east-facing ones:

| Facing      | Sheet view | Mirrored |
|-------------|-----------|----------|
| S (towards the camera) | `s`  | no |
| SE          | `se`      | no  |
| E           | `e`       | no  |
| NE          | `ne`      | no  |
| N (away from the camera) | `n` | no |
| SW / W / NW | `se` / `e` / `ne` | yes |

Mirroring swaps the hands (the sword ends up in the left hand when walking
west). That is the usual trade-off in 2D RTS games and is not noticeable at
game zoom. Front and back views are never mirrored.

Until a view exists the game uses the closest one that does (with only `s`,
every direction shows the front view).

## Raw sheet (what the image model produces)

- One horizontal row of **4 walk frames**, evenly spaced, nothing overlapping.
- Frame order: 1 neutral (both feet down), 2 left foot forward, 3 neutral,
  4 right foot forward. Frames 1 and 3 being almost the same is expected: it
  matches the game's 4-frame cycle (frame 1 is also the idle pose).
- Background: flat pure magenta `#FF00FF`, no gradient, no ground, no cast
  shadow, no text or frame borders.
- **Team colour**: saturated royal blue (around `#3070D8`) on tunic, trousers
  and shield face, and *no other blue anywhere*. The game recolours that blue
  to each player's colour; steel, leather and skin stay as drawn.
- Same character, proportions, line weight, lighting (from the top-left) and
  camera height in every view. Any size works; around 400-500 px per figure
  is plenty.

## Import

```sh
cargo run --release -p realms-client --example import_sheet -- \
    assets/raw/soldier_e.png assets/units/soldier_e.png
```

The importer reads PNG only: convert JPEGs first (`magick in.jpg -resize 50%
assets/raw/soldier_e.png`; halving a 3750 px wide image keeps plenty of detail
and the repo small). The tool keys out the magenta (with despill on the edges), finds the 4
figures, scales them all by one factor so the tallest is 104 px, and writes a
640×160 RGBA PNG: four 160×160 cells at 128 px per tile, the planted foot on
row 148 and the head centred in the cell. Options: `--frames N`,
`--height PX`.

Then add the sheet to `SHEETS` in `client/src/sheets.rs`:

```rust
(UnitKind::Soldier, View::E, include_bytes!("../../../assets/units/soldier_e.png")),
```

At startup the client recolours each sheet per player, halves it to the atlas
resolution (64 px per tile) and packs it in the atlas.

## Prompts (Nano Banana / Gemini image)

The Gemini skill used day to day is [`gemini-skill.md`](gemini-skill.md)
(paste it into a Gemini skill, attach `assets/raw/soldier_s.png`). The
per-view prompts below are the same rules in long form.

Attach the existing front sheet (`assets/raw/soldier_s.png`, the original with the
magenta background) as the reference image every time, and generate one view
per request. Regenerate until the figure matches the reference in size and
colours; small differences are fine because the importer normalizes size.

Shared block (append to each view prompt):

> Same character, same art style, same colours, same line thickness, same
> proportions and the same camera height as the reference image. Four walk
> cycle frames in one horizontal row, evenly spaced, not overlapping, in this
> order: 1 neutral stance with both feet on the ground, 2 left foot stepping
> forward, 3 neutral stance, 4 right foot stepping forward. Shield on the left
> arm, short sword in the right hand. Royal blue only on the tunic, trousers
> and shield face, no other blue. Light from the top-left. Flat solid magenta
> #FF00FF background, no ground, no shadow, no text, no borders.

Per view:

- **SE** — "Draw this soldier walking diagonally toward the viewer and to the
  right (three-quarter front view, body turned 45 degrees to his left so we
  see his front and his right side)."
- **E** — "Draw this soldier walking to the right, seen exactly from his right
  side (profile view facing right). The sword arm is nearest to the viewer,
  the shield is on the far side and shows only its rim."
- **NE** — "Draw this soldier walking diagonally away from the viewer and to
  the right (three-quarter back view: we see his back and his right side, the
  face is not visible). The shield is on the far side."
- **N** — "Draw this soldier walking straight away from the viewer (back
  view). We see the back of the helmet, the back of the mail shirt and the
  belt; the shield is on his left arm, the sword in the right hand."

Shape references (the painted sprites, upscaled on white) live in
`assets/sketches/`: `unit_<kind>.png` with the 4 walk frames and
`building_<kind>.png`. Regenerate them after changing a painter with
`cargo test -p realms-client --release dump_sketches -- --ignored` (writes
straight into `assets/sketches/`). Generate the front (`s`) sheet of a
new unit from its sketch plus the soldier sheet as style reference, then the
other views from that front sheet.

## Buildings

Not wired into the game yet: buildings still use the painters. Their sketches
are ready so art can be generated ahead of time. A building has one view
only (no facing, no animation), anchored on the footprint's top-left with the
roof overhanging above it, so a raw building image is one figure on magenta,
team colour in royal blue on banners and flags only. The Mill's rotating
sails are drawn separately by the client and must not be in its image. Raw
files go in `assets/raw/building_<kind>.png`; the import and loader for them
come with the first building.

Tips:

- If the model changes the character, start a new chat with only the
  reference image and the prompt; long chats drift.
- If a frame repeats or the legs do not alternate, ask for just "the same
  sheet, but in frame 2 the left leg is forward and in frame 4 the right leg
  is forward".
- Do the same for other units afterwards (worker, pikeman, archer): first the
  front sheet, then the four views with the same prompts.
