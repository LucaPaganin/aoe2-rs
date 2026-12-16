# Sprite sheet status

Which unit sheets exist and which still need to be generated. Update this
table in the same commit that adds or replaces a sheet. Spec, import steps and
prompts: [`sprites.md`](sprites.md).

Legend: ✅ in the game (`assets/units/`, listed in `client/src/sheets.rs`) ·
🎨 raw art ready in `assets/raw/`, not imported yet · ⬜ to generate.
West views (SW, W, NW) are mirrors and are never generated.

| Unit    | S  | SE | E  | NE | N  | Notes |
|---------|----|----|----|----|----|-------|
| Soldier | ✅ | ✅ | ✅ | ✅ | ✅ | Front sheet is the style reference for every unit. |
| Worker  | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| Pikeman | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| Archer  | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | |
| Rider   | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Wider than a foot unit: needs a bigger import cell. |
| Ram     | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | Wider than a foot unit: needs a bigger import cell; wheels roll instead of steps. |

Order of work for a unit: generate S from its sketch (`dump_unit_sketches`),
then SE, E, NE, N from that S sheet.

## Later

Not planned yet, listed so they are not forgotten: attack and gather poses
(today they are rotations of the walk frame), death frames, buildings,
resource nodes.
