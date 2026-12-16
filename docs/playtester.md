# Automatic playtester

A repeatable tool that plays the browser build of the game on its own and
reports the defects a human would notice in the first minutes: slow or
stuttering frames, stiff animation, blurry or aliased art, sprites that do not
match each other. Goal: Luca tests less, and every build (main or a PR preview)
gets the same first pass before a human looks at it.

Status (2026-12-16): phase 1 done (`match`, `stress`); phase 2 half done
(`gallery`, `work` and the asset checks exist and ran on main and on PR #17; `walk`,
video analysis and CI are not built). Phases are listed at the end with the gate
to pass before starting the next. How to run it: `tools/playtest/README.md`.

## What it is, and what it is not

It is a *screening* tool. It produces numbers, screenshots, frame strips and a
short video, plus a findings list written against a fixed checklist. It
replaces "launch the build and look around" with "read a one-page report".

It is not a replacement for feel. Whether a fight is fun, or whether the pace
of the economy is right, stays with a human. The report says what it could not
judge.

Two limits that shape the design, both measured in this container:

1. **No real GPU.** Headless Chromium renders with SwiftShader, so `present`
   (swap, rasterisation) is a software-rendering cost: median frame is 25 ms
   even in an empty scene (`docs/performance.md`). Frame rate from the
   container is therefore *not* a statement about Luca's machine. What is
   trustworthy: CPU time per frame section (sim, update, anim, fx, entities,
   ui, all CPU side), hitches that are big relative to the median, start-up
   time, and everything derived from pixels (sharpness, flicker, sizes).
2. **A model judges pixels.** Objective image metrics catch a lot but not
   "this looks ugly". A vision model reads contact sheets with a checklist
   (below). That review is advisory: it lists findings with the evidence image,
   and says "uncertain" when it is. It is run by Claude in a session (or by any
   agent given the report folder); the tool itself needs no API key.

## How it drives the game

The client already takes launch options from the page URL (`platform.rs`:
`?seed=7&spectate&speed=3&zoom=1.5&stress=500&perf&mute`), and the sim is
deterministic, so **a scenario is a URL plus a script of camera and timing**.
No synthetic mouse input for the main flow: it is fragile and slower than
setting up the state. Playwright only loads the page, waits, screenshots,
records and reads the console.

Where a state cannot be reached with existing options, add a client option
(never a back door into the sim: it must go through `World::issue`/spawn the
same way `--stress` does). Built: `scene=gallery` (`crates/client/src/scene.rs`:
every unit in 8 facings for both teams, every building, every resource node on
a flat 38x68 map; the only extra is `Game::pins`, which holds a unit's facing).
The camera is placed with `zoom=` and `look=X,Y`, one page load per view.
Minimap clicks move the camera inside a running match.

Seeds are fixed, so two runs of the same build show the same match up to
wall-clock effects (frame pacing), and a regression diff is meaningful.

## Scenarios

| name      | what runs                                                           | tests                                  | phase |
|-----------|---------------------------------------------------------------------|----------------------------------------|-------|
| `match`   | `spectate`, AI vs AI, seed 7, game speed 3, 90 s wall, zoom 1 and 2, fog on | frame cost over a real game, hitches, start-up, flicker, sharpness in situ | 1 |
| `stress`  | `stress=N` (N soldiers per side fighting, reveal all), zoom 0.5/1   | worst case CPU, draw cost, clutter     | 1 |
| `gallery` (built) | `scene=gallery`: each unit kind x 5 views x idle, plus every building, team 0 and 1, zoom 1/1.5/2 | sprite consistency, scale, colour, sharpness, team colour | 2 |
| `work` (built) | real match, seed 7, camera parked on the home forest; two bursts of 16 screenshots 70 ms apart (`--look X,Y --zoom Z --burst N --gap MS` to move it) | workers at work really change pose (chop/mine/build cycle) instead of rocking; frame strip in `sheets/work-*-strip.png` | 2 |
| `walk`    | units walking a fixed route, camera still, video at full rate       | gait, foot sliding, turn flicker, rigid poses | 2 |
| `fight`   | two small squads in contact, video                                  | attack/death animation exists, hit feedback | 3 (needs art phase 2) |

### Ground contact (assets, no screenshot needed)

`analyze.py` compares the lowest opaque row of every unit, resource node and
building image with the row the client plants on the ground (unit foot row,
`node_anchor`, bottom edge for buildings). More than 0.10 tiles above (floating)
or 0.25 below (sinking) is a **warn** in area `ground`. It found the first
version of the 3D trees, berries and ore floating (the node crop used the wrong
foot row) and buildings that stand 0.2 to 0.7 tiles above their footprint edge.
The contact shadow position lives in `render.rs` (node arm of the shadow loop):
keep it on the planted row, a shadow lower than the base also reads as floating.

## Metrics and thresholds

Thresholds are starting values, to be calibrated on the first real runs and
written back here. Every finding carries a severity: **fail** (a human would
see it at once), **warn** (visible if you look), **info**.

### Performance (from `--perf` lines and the page)

| metric | source | warn | fail |
|--------|--------|------|------|
| CPU frame, without `present` (avg) | perf line | > 4 ms | > 8 ms |
| CPU frame, without `present`, worst 120-frame window | perf lines | > 6 ms | > 12 ms |
| sim ms per tick (avg of the `sim` section / ticks) | perf line | > 2 ms | > 4 ms (budget in `docs/performance.md`) |
| hitch: frame > 3x median and > 100 ms | rAF timestamps in page | >= 1 / min | >= 4 / min |
| start-up: navigation to first painted frame | page | > 3 s | > 6 s |
| JS heap / wasm memory growth over the run | `performance.memory`, wasm memory size | > 20 % | > 50 % |
| console errors, panics, `unreachable` | console | - | any |

Frame rate is reported but never fails a run (limit 1 above).

### Pixels (from screenshots; no model needed)

- **Scale ratio** per sprite: source pixels per tile (`SHEET_PPU` = 128 for
  units, building images by their import size) over on-screen pixels per tile
  (`TILE x zoom`). Ratio between 1 and 2 is fine; above 2 without mipmaps
  shimmers while moving (alias); below 1 means magnification, so blur or
  blocks. Computed from the code and the assets, reported per zoom.
- **Sharpness**: variance of the Laplacian of the sprite's luma inside its
  bounding box, normalised by the mean over the set; flags sprites more than
  35 % below their group.
- **Flicker**: with the camera still, mean absolute difference between
  consecutive frames over the tiles with no moving unit. Idle ground and idle
  units should not change; the fog edge and trees may drift slightly.
- **Consistency** (gallery): per sprite height in tiles, mean luma, mean
  saturation, and the share of team-colour pixels; flag > 25 % from the median
  of the same class, and any view of one unit that differs from the other four
  views of it by more than 15 % in height or 20 % in luma.
- **Clipping and empties**: sprite touching its cell border, a view that is
  fully transparent, a team-colour share of zero.

### Animation (phase 2, from video frames)

- **Pose count**: number of visually distinct poses in one walk cycle
  (frame-to-frame difference of the unit crop, clustered). Below 4 = stiff.
- **Foot sliding**: unit centre speed vs the cadence of pose changes; large
  mismatch = ice skating.
- **Turn flicker**: view changes per second on a path that turns once; more
  than 2 per turn = boundary flipping.
- **Missing states**: attack, work, death must differ from walk/idle; reported
  as "no animation" while art phase 2 is open.

### Visual review (vision model, checklist)

Run on contact sheets and in-game screenshots. For each item the reviewer gives
pass / warn / fail, the evidence file, and one line. Checklist:

1. Readability at zoom 1: can I tell unit types, teams, buildings apart at a
   glance? Is anything too small or too dark?
2. Pixelation or blur: any sprite visibly blocky, smeared, or with jagged
   edges or halos around the outline?
3. Style coherence: same light direction, outline weight, saturation and
   detail level across units, buildings, trees, terrain, and HUD.
4. Scale coherence: relative sizes (villager vs house vs horse) believable.
5. Team colour: visible on every unit, consistent, not leaking onto skin or
   terrain.
6. Ground contact: shadows present, units standing on the ground, buildings
   seated on their footprint, no floating or clipped sprites.
7. Terrain: tiling or repetition artefacts, hard seams, fog edge quality.
8. HUD: text legible, nothing overlapping, nothing cut off at 1280x720 and
   1920x1080.
9. Clutter: in `stress` and fights, can the player still read what is going on?
10. Animation (video strips): does it look alive or like sliding statues?

## Output

One folder per run: `playtest/<label>/` (git-ignored; CI uploads it as an
artifact, and the report is attached to Luca's thread from `/mnt/project-files`).

```
report.md        one page: verdict per area, findings ranked fail > warn > info,
                 each with metric value, threshold and an image link
report.json      all numbers, for diffing two runs (--compare other/report.json)
shots/           PNG screenshots, named <scenario>-<zoom>-<t>.png
sheets/          contact sheets built from the shots (zoomed crops, 4 per row)
clips/           short WebM, 25 fps, only when a metric fired or on request
console.log      full browser console
```

`--compare` prints metric deltas against an earlier `report.json`, so a PR can
be judged as "better / worse than main" and not only against absolute
thresholds.

## Layout

```
tools/playtest/run.mjs        driver: serve a build, run scenarios, collect raw data
tools/playtest/analyze.py     metrics from raw data and screenshots, writes report.json/md, contact sheets
tools/playtest/README.md      how to run, how to review (checklist above)
```

Node + Playwright for the browser (already in the container), Python with
Pillow and NumPy for pixels. The runner takes either a URL (a deployed main or
`/pr-N/` preview) or `--dist web/dist` (a local `./web/build.sh` output, served
statically), so it can test a PR before it is merged.

## Phases and gates

1. **Prototype, `match` only. Done.** Gate: run on main, the numbers are stable
   between two runs (perf within 15 %, same findings), and at least one real
   defect or a clean bill is backed by evidence. Thresholds adjusted from data.
2. **Gallery and walk** (gallery done, walk open). Gate: runs on
   PR #17 and flags something Luca or Claude confirms by eye, with no false
   alarm storm (< 3 spurious warns per run).
3. **Fight, stress, CI.** Workflow `playtest.yml` (manual dispatch with a URL or
   PR number, artifact upload, report as a PR comment). Gate: one week of PR
   use without Luca having to fix the thresholds.

## Open points

- The asset checks read `assets/units` from the checkout (`--assets DIR`), not
  from the build under test: point it at the right worktree when testing a PR.
- The 3D units and buildings of PR #17 need their own tolerance review: the
  group-outlier rules were written against the 2D sheets.

- Real GPU numbers need Luca's machine: a one-click `?perf` page that prints a
  summary he can paste would complement this. Not built yet.
- Audio is out of scope (`mute`).
- Touch / mobile layouts are out of scope.
