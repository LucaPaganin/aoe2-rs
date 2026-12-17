# Sprite style layer (KayKit prototype)

Status: **prototype, one barracks and one worker**, judged below. Branch
`claude/project-thread-3voiha` (from PR #17). Not wired into `build.py` or the game.

## Why

PR #17 mixed several packs and lit them with scene lights; the review found
generic buildings, dark units and weak team colour. This prototype tests the
alternative: **one pack family (KayKit, CC0, Kay Lousberg)** plus a **common
style layer** applied to every model.

## Files (tools/blender/)

- `kaykit.toml`: sources (itch.io pages, CC0), render cell, **scale table**
  (`worker_px`, building `height_workers`), worker and barracks settings.
- `style.py`: the style layer (inside bpy) and the checks (Pillow).
- `kaykit.py` (`fetch`, `sheet`, `proto`) and `kaykit_proto.py` (barracks).
- Packs are downloaded by `kaykit.py fetch` into `$FERRUM_SPRITE_CACHE/kaykit`,
  never committed. itch.io rate-limits repeated downloads (HTTP 429): wait a few minutes.

## The style layer

1. **Cel shading, no scene lights.** Every material becomes an emission shader:
   palette colour, +22% saturation, times a 3-band ramp on `dot(normal, light)`
   (cool shadow, neutral, warm light). Noise-free, identical between runs, and
   ~0.3 s per frame instead of minutes.
2. **Outline** of the silhouette, in post (1 px at final size).
3. **Team colour from defined parts**: whole meshes by name (`team_meshes`, here
   cape and body of the worker) or per face (buildings: a face corner is "team"
   when its palette colour differs between the red and blue variants of the
   pack; this paints roofs and banners). Parts are drawn in the game's team blue
   (#3070D8) keeping the palette's light/dark detail. A second pass renders the
   mask (white = team) so the result can be checked.
4. **Scale table in workers.** A standing worker is 104 px in the 160 px cell
   (0.81 tile). Buildings declare their real height in workers
   (`height_workers`), the model is scaled to it.
5. **Checks** (`report.txt`): ground gap under the sprite, opaque height of a
   unit in workers, team-colour leakage (pixels the client would recolour that
   are not team parts).

## Result and judgement

See `/mnt/project-files/sprites/kaykit-proto/` (cmp_z1.png, cmp_z2.png).

- Style layer and pipeline: works, fast, deterministic; units are readable at
  26 px and the team colour is clearly visible on the worker's tunic.
- **Barracks: worse than main.** The Medieval Hexagon barracks is a cross-shaped
  castle with flat plan geometry; under the game's top-down projection it looks
  like a floor plan (roof tiles dominate, almost no facade), and it needs ~4.7
  tiles of height. Main's painted barracks has a real front elevation.
- **Worker: coherent but not better than main.** Chibi proportions (big head)
  clash with the more realistic painted style of main; the axe prop is a blob
  (hand-slot rotation not solved); the free pack has no chop, mine or build clips,
  only idle, interact and run (the full pack is paid).
- Known gaps: worker leakage check fails slightly (outline antialiasing, ~5%).
