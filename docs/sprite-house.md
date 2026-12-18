# House (3D prototype, first building)

Status: **prototype for Luca's checkpoint**. Not yet wired into the game
(`assets/units/building_house.png` is still the old PR #17 box). One building
first; the others follow only if this one passes.

## Method

Own model from primitives (`recipes.build_house`, manifest `[building.house]`,
`recipe = "house"`), no pack: the PR #17 buildings were reused pack pieces with
recoloured roofs, which the review rejected as "generic boxes". Rendered by the
existing building path (`buildings.py`: orthographic camera at 50 degrees,
cabinet stretch, same sun and ambient as the units) so it sits with the 3D
villager. Rebuild: `python tools/blender/build.py render house --quality final --out assets/units`
(about 5 s). Everything is metres, 1 tile = 2.15 m (`tile_m`).

Design: timber-framed cottage with the **gable end towards the camera**, so the
facade is a readable pentagon with door and windows instead of a roof seen
along its ridge (the PR #17 problem). Stone footing and door step, door with
frame and lintel, two shuttered windows, loft window, king post and bargeboards,
stone chimney through the east slope, a woodpile and a sack. The roof is the
team colour with darker shingle courses.

## Acceptance criteria (written before judging)

1. **Identity:** from the silhouette alone it reads as a dwelling (pitched roof,
   chimney), distinct from barracks/mill/camp; door and windows visible at zoom 1.
2. **Team colour:** a wide surface, not a flag: the roof (60% of the opaque pixels
   are team hue; the client recolours exactly those).
3. **Ground contact:** the lowest opaque row is the footing/step, trimmed so the
   image stands on the footprint's south edge (`buildings.py` does this).
4. **Scale:** footprint 2x2 tiles; overhang at most 0.9 tile (`max_overhang`),
   door about as tall as the villager (door 1.1 m, villager 1.74 m with hat).
5. **Beats the old box side by side**, judged by a person on one image at zoom 2
   (`/mnt/project-files/sprites/casa/casa_vecchia_nuova_villager.png`).
6. Fits the building sprite contract: width `size * 128` px, even height >= width.

## Known limits

- Flat colours and no texture detail on plaster (the units are the same style).
- Woodpile reads as planks; the chimney top is plain.
- Wired into the client only after the checkpoint (it replaces
  `building_house.png`; the client needs no code change, same size and format).
