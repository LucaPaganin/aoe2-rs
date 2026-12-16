# Unit sprite sheets

> **Legacy.** Sprites are now made by the 3D pipeline ([`sprite-pipeline.md`](sprite-pipeline.md)).
> The raw Gemini sheets that used to live in `assets/raw/` were removed from the
> working tree (they are still in git history, last present at `45df4bf`); this file
> and `tools/gen_sprites.py` describe the old image-model workflow and need
> them back to run (`git checkout 45df4bf -- assets/raw`).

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

The importer reads PNG and JPEG, but keep `assets/raw/` in PNG and not too big
(`magick in.jpg -resize 50% assets/raw/soldier_e.png`; halving a 3750 px wide
image keeps plenty of detail and the repo small). The tool keys out the magenta (with despill on the edges), finds the 4
figures, scales them all by one factor so the tallest is 104 px, and writes a
640×160 RGBA PNG: four 160×160 cells at 128 px per tile, the planted foot on
row 148 and the head centred in the cell. Options: `--frames N`,
`--height PX`, `--cell PX` (default 160; the rider and the ram use 224 with
their own `--height`; the foot row is always 37/40 of the cell and the client
reads the cell size from the sheet's height). When the figures of a strip touch
the importer cuts the strip at the emptiest columns instead of evenly.

Then add the sheet to `SHEETS` in `client/src/sheets.rs`:

```rust
(UnitKind::Soldier, View::E, include_bytes!("../../../assets/units/soldier_e.png")),
```

At startup the client recolours each sheet per player, halves it to the atlas
resolution (64 px per tile) and packs it in the atlas.

## Making several sheets at once

Two ways, both using the same rules (the skill in `gemini-skill.md`) and the
same importer. Do the S (front) sheet of a unit first and check it: every
other view is made from it.

**From the terminal, with the Gemini API** (`tools/gen_sprites.py`, Python 3,
no packages). It reads the index in `sprite-status.md`, asks the model for
every sheet still marked ⬜ (skill as system prompt, with `soldier_s` as style
reference, the unit's S sheet and its sketch as character references), saves
the raw art in `assets/raw/`, imports it, adds it to `sheets.rs` and updates
the index.

```sh
export GEMINI_API_KEY=...      # key from Google AI Studio; only in your shell
python3 tools/gen_sprites.py --dry-run     # list the requests, nothing is sent
python3 tools/gen_sprites.py               # S sheet of every unit still missing one
python3 tools/gen_sprites.py               # after checking them: the other views
python3 tools/gen_sprites.py --units archer --views ne --force   # redo one sheet
```

**From GitHub, no local setup** (`.github/workflows/gen-sprites.yml`). It runs
the same script on a GitHub runner. One-time setup: repository Settings →
Secrets and variables → Actions → New repository secret, name
`GEMINI_API_KEY`, value the key from Google AI Studio. Then Actions →
"Generate sprites" → Run workflow, with the same options as the script:
units, buildings (`all` or names), views, mode (`sheet` or `grid`), chain,
force, size, model, a free-text `note` for the model (a fix, a detail to
change) and `refs` (repo paths of extra reference images), and `dry_run` to
only list the requests. `publish` chooses where the result goes: `main`
commits the new sheets straight to main (only after `cargo fmt` and the client
tests pass on them), `pull-request` opens a PR to look at them first, `branch`
only pushes `sprites/gen-<run>` to look at (then merge or delete it).
The run page shows the script's summary, and the new files are also kept as an
artifact for 30 days. A run with some failed requests still publishes the
sheets that worked and then ends red. Because pushes made with the workflow
token do not start other workflows, it asks for the web demo build itself;
CI does not run on those commits (the workflow ran fmt and the client tests
already). If main is protected against pushes, use `pull-request`.

**From a cloud session** the script also runs directly. Allow the host
`generativelanguage.googleapis.com` in the environment and add a Network
secret for it (header `x-goog-api-key`, value the key): the proxy injects the
key, so run with any non-empty `GEMINI_API_KEY`, for example `proxy`.

Useful flags: `--buildings all|NAME...` (the building images, imported with
their footprint; check the mill's hub afterwards), `--note TEXT`, `--ref PATH`,
`--mode grid` (one request per unit with a row per view, like `sheets` below), `--chain` (go on with the other views right after the S
sheet), `--raw-only` (stop at `assets/raw/`), `--model`, `--size 1K|2K|4K`,
`--list-models`. The rider and the ram are wider than a foot unit and are
imported with a bigger cell (`BIG_CELL` in the script). The model id is the one in the Gemini API docs
today (`gemini-3.1-flash-image`); if Google renames it, pass `--model` or set
`GEMINI_IMAGE_MODEL`.

**In the Gemini chat: `sheets <unit> [views]`.** One image, one row per view
(default SE, E, NE, N), 4 frames per row. Download it (PNG or JPEG) and cut it
into all the views in one go:

```sh
cargo run --release -p realms-client --example import_sheet -- grid.jpg \
    'assets/units/pikeman_{view}.png' --rows se,e,ne,n \
    --save-bands 'assets/raw/pikeman_{view}.png'
```

`--rows` lists the views from top to bottom, `{view}` is replaced by each name
and `--save-bands` writes every row as its own raw PNG, so `assets/raw/` keeps
one file per view whichever way it was made (do not commit the grid). The
importer finds the rows by the magenta bands between them and falls back to
equal bands with a warning, so check that warning. If one row is wrong, redo
just that view with `sheet <unit> <view>`.

A grid is quicker but each figure is drawn smaller and the model keeps rows
less consistent than in a single request; if the views drift apart, use
`sheet` per view (or `gen_sprites.py` in its default mode).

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

One image per building, no views and no animation. The Gemini command is
`building <name>` (see [`gemini-skill.md`](gemini-skill.md)); attach the
building's sketch from `assets/sketches/building_<kind>.png`. The raw image is
one building on magenta, the team colour in royal blue on flags and banners
only. The Mill's rotating sails are drawn separately by the client
(`MILL_HUB` in `art.rs` is where the hub sits) and must not be in its image.

Import with the footprint size in tiles from `crates/sim/src/data.rs` (town
hall, barracks, stable and siege workshop 3; house, lumber camp, mill, mining
camp, smithy, farm and watch tower 2; wall 1):

```sh
cargo run --release -p realms-client --example import_sheet -- \
    assets/raw/building_house.png assets/units/building_house.png --building 2
```

The importer keys out the magenta, crops to the building and scales it so its
width is the footprint (128 px per tile); the bottom of the image is the
bottom of the footprint and whatever rises above it is the overhang, which
the client derives from the image height. Then add a line to `BUILDING_SHEETS`
in `client/src/sheets.rs`:

```rust
(BuildingKind::House, include_bytes!("../../../assets/units/building_house.png")),
```

Kinds without an image keep using their painter in `art.rs`. The client
recolours the blue per player like for units. The Mill needs its `MILL_HUB`
checked against the new art.

Tips:

- If the model changes the character, start a new chat with only the
  reference image and the prompt; long chats drift.
- If a frame repeats or the legs do not alternate, ask for just "the same
  sheet, but in frame 2 the left leg is forward and in frame 4 the right leg
  is forward".
- Do the same for other units afterwards (worker, pikeman, archer): first the
  front sheet, then the four views with the same prompts.
