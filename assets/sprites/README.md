# Generated sprites (work in progress)

Branch `feature/ai-sprites` explores replacing the procedural sprites with
images made by an image model, without losing pose consistency.

## Reference sheets

`reference/` holds the current procedural sprites, exported with

```sh
cargo run --release -p realms-client -- --export-reference assets/sprites/reference
```

- `unit_<kind>_walk.png`: the 4 walk frames side by side, facing right.
- `building_<kind>.png`: one building.
- Background is flat `#FF00FF` (chroma key). Blue is the team colour and is
  recoloured per player in game, so it must stay a clean, separate blue.

The model *redraws* a reference sheet instead of inventing a sprite, so
silhouette, pose, size and anchor stay those of the game.

## Manual test (Gemini app)

1. Upload `reference/unit_soldier_walk.png` with **prompt A**.
2. Upload `reference/building_townhall.png` with **prompt B**.
3. Once one result looks right, use it as a style reference for the rest:
   upload the next reference sheet *and* the approved image, with **prompt C**.
4. Put results in `incoming/` with the same file name as the reference.

Never name existing games, studios or artists in a prompt.

**Prompt A (unit sheet)**

> Redraw this sprite sheet as polished hand-painted 2D game art for a
> medieval strategy game seen from a top-down three-quarter view.
> Keep exactly: four figures in the same positions, the same pose and leg
> position in each frame, the same silhouette and proportions, facing right,
> and the blue colour on the shield and tunic. All four frames show the same
> character: identical face, armour, colours and equipment. Background: flat
> solid #FF00FF magenta, no shadow, no ground, no gradient, no text, no border.
> Clean hard edges against the background.

**Prompt B (building)**

> Redraw this building as polished hand-painted 2D game art for a medieval
> strategy game seen from a top-down three-quarter view. Keep exactly the
> same shape, footprint, proportions, roof, tower, door and window positions,
> and the blue banners and flag. Background: flat solid #FF00FF magenta, no
> shadow, no ground, no gradient, no text, no border. Clean hard edges.

**Prompt C (style match)**

> Redraw the first image following all the rules below, in exactly the art
> style of the second image (same line work, shading, palette and level of
> detail). [then the rules of prompt A or B]

## Automatic checks (planned)

After background removal each result is compared with its reference:
silhouette overlap per frame, sprite size and anchor, team-blue area present,
no leftover magenta, colour consistency across frames. A sheet that fails
goes back to the model with a targeted correction.
