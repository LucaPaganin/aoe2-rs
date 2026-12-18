# Sprite sheet status

Which unit sheets exist and which still need to be generated. Update this
table in the same commit that adds or replaces a sheet. Spec, import steps and
prompts: [`sprites.md`](sprites.md).

> **2026-12-16:** every sheet and building image below was replaced by 3D
> renders made with `tools/blender/build.py` ([`sprite-pipeline.md`](sprite-pipeline.md)).
> The notes in the table describe the superseded Gemini art.
>
> **2026-12-18:** all building images except the Wall are now our own Blender
> models from primitives ([`sprite-buildings.md`](sprite-buildings.md), recipes in
> `tools/blender/bld_recipes.py`); the House was the first ([`sprite-house.md`](sprite-house.md)).

Legend: ✅ in the game (`assets/units/`, listed in `client/src/sheets.rs`) ·
🎨 raw art ready (the old `assets/raw/` is gone from the tree, see `sprites.md`) · ⬜ to generate.
West views (SW, W, NW) are mirrors and are never generated.
`tools/gen_sprites.py` reads this table to find what to generate and updates it.

| Unit    | S  | SE | E  | NE | N  | Notes |
|---------|----|----|----|----|----|-------|
| Soldier | ✅ | ✅ | ✅ | ✅ | ✅ | Now the 3D footman (`tools/blender/footman.py`, docs/sprite-footman.md): walk, attack and death strips replace the Gemini sheet. |
| Worker  | ✅ | ✅ | ✅ | ✅ | ✅ | Second version (brown trousers, rolled sleeves); replaced the first S/SE/E. |
| Pikeman | ✅ | ✅ | ✅ | ✅ | ✅ | Now the 3D pikeman (`tools/blender/pikeman.py`, docs/sprite-pikeman.md): walk, attack (thrust) and death strips replace the Gemini sheet. |
| Archer  | ✅ | ✅ | ✅ | ✅ | ✅ | Now the 3D archer (`tools/blender/archer.py`, docs/sprite-archer.md): walk (bow carried), shot (8 frames, frame 0 = release, last = full draw) and death strips replace the Gemini sheet. |
| Rider   | ✅ | ✅ | ✅ | ✅ | ✅ | Now the 3D knight (`tools/blender/rider.py`, docs/sprite-rider.md): CC0 body on a CC0 horse, walk (gallop, 4 frames) and attack (lance thrust, 8 frames, frame 0 = blow), 256 px cell. Death not made. The scout still borrows it. |
| Scout   | ✅ | ✅ | ✅ | ✅ | ✅ | 3D (`rider.py --unit scout`, docs/sprite-rider.md): lighter horse, hood, javelin; walk 4 frames, attack 8. Death not made. |
| Ram     | ✅ | ✅ | ✅ | ✅ | ✅ | 224 px cell, figure 125 px. NE and N took three tries (the model keeps drawing the iron head towards the camera): N is a rear view and NE is a mirrored rear three-quarter view, each using frame 1 repeated four times in the raw strip because the generated frames did not match (the ram has no steps; wheels roll in the client). |

Order of work for a unit: generate S from its sketch (`assets/sketches/`),
then SE, E, NE, N from that S sheet.

## Buildings

One image per building, no views (see "Buildings" in `sprites.md`). Sketches
in `assets/sketches/building_*.png`. The game loads them from `BUILDING_SHEETS`
in `client/src/sheets.rs` (kinds without an image keep their painter). Import
with `import_sheet --building SIZE`, see `sprites.md`.

| Building       | Image | Notes |
|----------------|-------|-------|
| Town Hall      | ✅ | |
| House          | ✅ | |
| Barracks       | ✅ | |
| Lumber Camp    | ✅ | |
| Mill           | ✅ | Without the sails: the client draws them rotating at `MILL_HUB` (art.rs), printed by the render. |
| Mining Camp    | ✅ | |
| Smithy         | ✅ | |
| Stable         | ✅ | |
| Siege Workshop | ✅ | |
| Farm           | ✅ | |
| Watch Tower    | ✅ | |
| Wall           | ⬜ | Keeps its painter for now. Made as a kit of 4 pieces (post, horizontal, depth, single block) with the skill command `wall`; the client will join them by neighbours. Not part of `--buildings all`. |

## Later

Not planned yet, listed so they are not forgotten: attack and gather poses
(today they are rotations of the walk frame), death frames, resource
nodes.
