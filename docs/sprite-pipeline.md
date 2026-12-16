# Sprite pipeline: 3D models rendered to sprites

Status: **phase 1 built** (2026-12-16): all 6 units and 11 buildings are rendered by this pipeline and installed in `assets/units/`; phase 2 (extra animation rows) is not started. Luca chose to render ready-made
CC0 3D models to sprites instead of generating art with an image model or
building a 2D cutout rig (the options compared in
[`art-direction.md`](art-direction.md), where this is option C). This file is
the contract for the pipeline: what it does, how to rerun it, the formats and
the acceptance criteria. The old Gemini workflow (`sprites.md`,
`tools/gen_sprites.py`) stays in the repo as a fallback but is not the
way sprites are made any more.

## 1. Principles

1. **One command rebuilds every sprite.** `tools/blender/build.py` reads
   `tools/blender/manifest.toml` (the single source of truth), fetches the
   source packs, renders and writes the game's sprite files. Nothing about a
   sprite lives only in someone's head or in a one-off script.
2. **Sources stay out of git, products stay in.** Packs (hundreds of MB) are
   downloaded into a cache (`$FERRUM_SPRITE_CACHE`, default
   `~/.cache/ferrum-sprites`) and verified by sha256. The rendered PNGs go to
   `assets/units/` exactly where the client already looks. One copy only.
3. **Same format as today first.** Phase 1 emits the strips the client already
   loads (5 views, 4 walk frames, same cells and foot row, team blue keyed), so
   the new art drops in with no client change and can be compared with the
   old art on the same build. Richer animation (attack, gather, death frames)
   is phase 2 and needs a small client change (section 5).
4. **Only CC0 sources.** Every pack in the manifest carries its URL, author and
   licence; `build.py check` fails on anything that is not `CC0-1.0`. No assets
   from existing games, which keeps the originality rule in `CLAUDE.md`.
5. **Deterministic.** Fixed render seed, CPU Cycles, no wall-clock input.
   Re-running on the same machine reproduces the same pixels.

## 2. Running it

```sh
python3 -m venv ~/.cache/ferrum-venv && ~/.cache/ferrum-venv/bin/pip install bpy pillow numpy
~/.cache/ferrum-venv/bin/python tools/blender/build.py fetch            # download + verify packs
~/.cache/ferrum-venv/bin/python tools/blender/build.py render soldier   # one asset (or `all`)
~/.cache/ferrum-venv/bin/python tools/blender/build.py check            # licences, hashes, formats
```

`bpy` is the headless Blender as a Python wheel (about 370 MB, Python 3.13; no
GUI, no installation). `render` takes `--quality draft|final` (draft: 8
samples, for iterating; final: 48), `--out DIR` (default `assets/units`) and
`--report DIR` for contact sheets. Rendering all units and buildings takes
about 10 minutes on 4 CPU cores. `.github/workflows/sprites-3d.yml` runs the
same commands on demand (`workflow_dispatch`) and uploads the result as an
artifact, so nobody needs Blender locally.

## 3. Stages

| Stage | Script | Input | Output |
|---|---|---|---|
| fetch | `build.py fetch` | `[source.*]` in the manifest | cache dir, sha256 checked |
| scene | `units.py`, `buildings.py`, `recipes.py` (+ `scene.py` helpers, `keytex.py`) | a `[unit.*]` / `[building.*]` entry | a Blender scene: model, texture, team colour, weapon, rig |
| render | `scene.py` + `soldier.py` camera | scene | 5 views x 4 frames (units), one image (buildings), RGBA, 2x supersampled |
| pack | `pack.py` | renders | outline, 2x downsample, strips named for the game |
| report | `build.py` | strips | contact sheets and measured numbers (section 7) |

The camera, light and cell layout live in `soldier.py` (`setup_scene`) and are
shared by units and buildings: orthographic, 25 degrees of elevation, sun from
the top-left, 160 px cells at 128 px per tile, figure 104 px tall, feet on row
148 (`docs/sprites.md` has the original spec; cells are 224 px for the rider and
the ram). Because the camera is fixed in code, a change to the look is one
edit followed by a rebuild of everything.

## 4. Manifest

`tools/blender/manifest.toml` has three kinds of table:

- `[source.<id>]`: `url`, `sha256`, `license` (must be `CC0-1.0`), `author`,
  `page` (where the licence is stated).
- `[unit.<name>]`: the game unit (`kind` = `Soldier`...), the model
  (`source`, `file`), how to colour it for the team (`team_key` = a texture to
  re-key red cloth to blue, or `team_material`), the animations to use
  (`walk`, `attack`, `idle` as action names), optional `weapon` and `shield`
  meshes attached to hand bones, height and cell size.
- `[building.<name>]`: the game building, its size in tiles, one or more models
  with positions (to assemble a building from pieces), image width rules from
  `sprites.md`.

Adding a unit is a manifest entry; changing the whole look is an edit to
`soldier.py`. Anything that needs real geometry work (the ram, assembled
buildings) is a small named recipe in `recipes.py` that the manifest refers to.

## 5. Output format

**Phase 1 (current client).** `assets/units/<unit>_<view>.png`, views `s se e
ne n`, one row of 4 square cells: frame 0 and 2 are the passing poses (feet
together), 1 and 3 are the footfalls, as `anim.rs` expects. The pipeline picks
those four poses from the full mocap walk by measuring the feet, so a
different walk clip needs no manual tuning. Buildings are
`assets/units/building_<name>.png`, `size * 128` px wide, overhang above the
footprint, as `import_sheet --building` made them. The client crops the
transparent margin and packs one copy per player (`art.rs`), recolouring the
keyed blue.

**Phase 2 (client change).** The 3D renders cost nothing extra to produce at
more frames, so the format grows: a walk of 8 frames, and extra rows for
`attack` (about 8), `work` (gather, build, 8) and `death` (8). `art.rs` already
takes the frame count from the sheet; `render.rs` would pick the attack/work
rows instead of rotating the walk frame. Phase 2 starts once phase 1 is
accepted, and is measured against the atlas budget below.

**Team colour.** Phase 1 keeps the hue key (`sheets.rs::recolor`) so nothing in
the client changes: the pipeline paints team cloth in `#3070D8` and nothing else
blue. This costs one atlas copy per player. The alternative (a team-colour
mask channel and a shader) halves the atlas but is a risky change for the
web build; it is only worth it if phase 2 does not fit.

## 6. Coverage

| Game asset | Source model | Gap handled by |
|---|---|---|
| Soldier | Quaternius RPG Characters: Warrior | none (sword attack, walk, idle, death exist) |
| Archer | RPG Characters: Ranger | bow shot clip from the same rig |
| Worker | RPG Characters: Monk (tools: Medieval Weapons pack axe/hammer/scythe) | gather and build poses borrowed from the Ultimate Animated pack clips |
| Pikeman | Warrior + Medieval Weapons: Spear (+ shield) | spear attached to the hand bone, thrust from the attack clip |
| Rider | Farm Animals: Horse + Warrior | rider seated on the horse, gallop from the horse clip, rider legs posed by recipe |
| Ram | none | modelled in `recipes.py` from primitives (frame, roof, log, wheels) in the same palette |
| House, Lumber Camp, Smithy, Stable, Mill, Watch Tower | Medieval Village Pack | team banner added, footprint matched |
| Town Hall | Village Pack: Inn | team banner added |
| Barracks | Village Pack: House_2, turned to show its long side | placeholder, to be replaced by something more martial |
| Siege Workshop | Village Pack: Gazebo + cart, crates, barrel, hay, saw on a dirt yard | assembled in the manifest (`parts`) |
| Mining Camp | Village Pack rocks, cart and crate on a dirt patch | assembled in the manifest |
| Farm | Crops pack: Wheat_4 on a 11x11 grid over soil | assembled in the manifest |
| Wall | none yet | the client still paints it (`art.rs`); the Modular Medieval pack has no textures |

Buildings are rendered with the camera 50 degrees up and stretched by
1/sin(50) so a footprint of N tiles is N tiles deep in the image ("cabinet
projection", `buildings.py`). The pack's teal roofs and blue-grey stone sit in
the client's team-colour hue band, so `[render.material_override]` in the
manifest repaints them (terracotta, neutral grey). The mill's sails are drawn
by the client at `MILL_HUB` in `art.rs`; `build.py render mill` prints the hub
position to paste there.

This table is updated as the work lands; `docs/sprite-status.md` tracks what is
actually in the game.

## 7. Acceptance criteria

A sprite set is accepted when all of these hold. Each is checked by
`build.py check` where it can be automated, and by the contact sheet and an
in-game screenshot where it cannot.

1. **Reproducible.** `build.py fetch && build.py render all` from a clean
   checkout produces the files in `assets/units/`; a second run on the same
   machine gives identical bytes. Hashes of the source packs match.
2. **Licence.** Every source in the manifest is `CC0-1.0` with a page URL; no
   file under `assets/` comes from anywhere else.
3. **Format.** Sizes and foot row match section 5; `cargo test --workspace`
   passes (`sheets_decode`, `building_sheets_decode`, atlas budget).
4. **Team colour.** Recolouring player 0 vs player 1 changes at least 3% of a
   unit's opaque pixels (readability) and no more than 30% (no stray blue
   elsewhere); buildings at least 1% (the banner) and at most 10%. Measured
   2026-12-16 on the south views: soldier 3.6%, pikeman 3.2%, archer 13.6%,
   worker 25.5%, rider 2.1% (the saddle cloth; the lowest, to improve), ram 16%,
   buildings 0-4.6%. The measurement is a manual script for now, not yet part
   of `build.py check`.
5. **Atlas.** All sprites fit in the 2048 atlas with at least 15% free; no
   fallback to 4096.
6. **Consistency.** Mean brightness of every unit within 15% of the soldier's;
   same light direction (shadow side bottom-right), same outline.
7. **Readability.** At zoom 1.0 (about 26 px per unit) the six units and the
   twelve buildings are told apart by silhouette plus team colour, judged on
   a screenshot of a skirmish with all kinds on screen.
8. **Behaviour.** Skirmish and AI-vs-AI headless tests unchanged (art does not
   touch the sim); the web build (wasm) still builds and loads.

## 8. Known risks

- **Style coherence across packs.** The Warrior is textured, the Ultimate
  Animated characters are flat-coloured, the village is hand-painted in a
  third way. The manifest therefore prefers one pack per role and a shared
  light, exposure and outline pass; anything that still clashes is flagged on
  the contact sheet rather than shipped silently.
- **Perspective.** The old art was drawn as a front elevation; the 3D camera
  at 25 degrees shows more roof. Footprints are checked against the 2x2/3x3
  tiles in `data.rs`.
- **Assembled buildings and the ram** are the real modelling work. They are
  built from the same CC0 pieces or simple primitives, not freehand art.
- **Download sites.** The sources are on OpenGameArt; if a link disappears the
  hash check fails loudly and the manifest needs a new URL.
