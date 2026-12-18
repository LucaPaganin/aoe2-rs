# Buildings (3D, own models)

Status: all ten sprite buildings (town hall, house, barracks, lumber camp, mill,
mining camp, smithy, stable, siege workshop, watch tower) and the farm are our own
models; the Wall keeps its painter. The House was the prototype Luca approved
([`sprite-house.md`](sprite-house.md)); the rest follow the same method.

## Method

One function per building in `tools/blender/bld_recipes.py`, picked by
`recipe = "<name>"` in `tools/blender/manifest.toml` (`size`, `tile_m = 2.15`,
`fill`, `max_overhang`). Only primitives, no pack, no textures: flat colours with
the same sun and cabinet projection as the units (`buildings.py`). Rebuild one or
all:

```sh
python tools/blender/build.py render mill smithy --quality final --out assets/units
```

About 10 s per building. The images keep the sprite contract (`size * 128` px
wide, bottom edge on the footprint's south edge); no client code changed except
`MILL_HUB` in `art.rs` (the render prints the new value).

## Lessons (apply to every new building)

1. **Gable to the camera** (ridge north-south): the facade is then a readable
   pentagon with door and windows. A roof seen along its ridge is a blue slab.
2. **Keep the body shallow** (depth 1.8 to 2.6 m): in the cabinet projection roof
   depth dominates the picture and swallows the facade. Walls tall, depth short,
   yard props in front (south).
3. **Nothing deep over the door**: a porch roof or a lean-to hides what is under
   it at 50 degrees. Use flat pediments, thin lintels, open yards.
4. **Team colour is a wide surface**: roof, plus banners or a cloth, never just a flag.
5. **Overhang budget** (`max_overhang`): the top of the roof ridge at the back
   sets the squash. Move the body south and shorten the depth rather than squash
   (squash below about 0.7 flattens the facade).
6. Ground contact and footprint: parts stay inside the footprint; the hidden
   `*_soil` slab sizes it; the client paints the ground and the contact shadow.

## Per building

| Building | Size | Identity | Team colour |
|----------|------|----------|-------------|
| Town Hall | 3 | stone floor, plaster upper floor, porch with columns, bell tower on the ridge | roof, tower cap, pediment, banners, pennant |
| Barracks | 3 | stone drill hall, double iron-strapped door, weapon rack, dummy, target | roof, two banners, target ring |
| Stable | 3 | plank barn, two half-doors, hay loft, bales, trough, fence | roof, banner |
| Siege Workshop | 3 | timber hall with a wide bay and hoist, catapult in the yard | roof, banners, catapult cloth |
| House | 2 | timber cottage, chimney, woodpile | roof |
| Lumber Camp | 2 | open lean-to, log stack, sawbuck, chopping block | roof, pennant |
| Mining Camp | 2 | rock face with timbered portal, rail and ore cart, tool hut | hut roof |
| Smithy | 2 | stone forge, glowing opening, chimney, anvil, grindstone | roof |
| Mill | 2 | octagonal tower, conical cap, door, sacks, millstone | cap |
| Watch Tower | 2 | tall stone tower, parapet, inner pyramid roof | inner roof, banner, pennant |
| Farm | 2 | furrows with ripe wheat, fence, scarecrow | scarecrow tunic |

## States

The game draws a building under construction as a foundation that rises, with the
shared 3D scaffold (`building_scaffold_2/3.png`) fading out at the end, so no
per-building "under construction" image is needed. There are no damaged or
ruined images: rubble is client-side (`fx.rs`).

## Known limits

- Flat colours, no texture detail on walls (same as the units).
- Lumber camp and siege workshop: the lean-to roof hides most of what is under it.
- Mill: the sails are still drawn by the client over the tower top.
- Wall: still painted.
