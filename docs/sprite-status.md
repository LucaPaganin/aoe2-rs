# Sprite sheet status

Which unit sheets exist and which still need to be generated. Update this
table in the same commit that adds or replaces a sheet. Spec, import steps and
prompts: [`sprites.md`](sprites.md).

Legend: ✅ in the game (`assets/units/`, listed in `client/src/sheets.rs`) ·
🎨 raw art ready in `assets/raw/`, not imported yet · ⬜ to generate.
West views (SW, W, NW) are mirrors and are never generated.
`tools/gen_sprites.py` reads this table to find what to generate and updates it.

| Unit    | S  | SE | E  | NE | N  | Notes |
|---------|----|----|----|----|----|-------|
| Soldier | ✅ | ✅ | ✅ | ✅ | ✅ | Front sheet is the style reference for every unit. |
| Worker  | ✅ | ✅ | ✅ | ✅ | ✅ | Second version (brown trousers, rolled sleeves); replaced the first S/SE/E. |
| Pikeman | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| Archer  | ✅ | ✅ | ✅ | ✅ | ✅ | SE and NE regenerated with the Gemini API (NE is now a three-quarter back view, distinct from N). |
| Rider   | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Wider than a foot unit: needs a bigger import cell. |
| Ram     | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Wider than a foot unit: needs a bigger import cell; wheels roll instead of steps. |

Order of work for a unit: generate S from its sketch (`assets/sketches/`),
then SE, E, NE, N from that S sheet.

## Buildings

One image per building, no views (see "Buildings" in `sprites.md`). Sketches
in `assets/sketches/building_*.png`. The game loads them from `BUILDING_SHEETS`
in `client/src/sheets.rs` (kinds without an image keep their painter). Import
with `import_sheet --building SIZE`, see `sprites.md`.

| Building       | Image | Notes |
|----------------|-------|-------|
| Town Hall      | ⬜ | |
| House          | ⬜ | |
| Barracks       | ⬜ | |
| Lumber Camp    | ⬜ | |
| Mill           | ⬜ | Without the sails: the client draws them rotating. |
| Mining Camp    | ⬜ | |
| Smithy         | ⬜ | |
| Stable         | ⬜ | |
| Siege Workshop | ⬜ | |
| Farm           | ⬜ | |
| Watch Tower    | ⬜ | |
| Wall           | ⬜ | |

## Later

Not planned yet, listed so they are not forgotten: attack and gather poses
(today they are rotations of the walk frame), death frames, resource
nodes.
