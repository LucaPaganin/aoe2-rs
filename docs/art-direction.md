# Ferrum Realms — art direction and animation pipeline

Status: **decided: 3D rendered sprites (option C), see [`sprite-pipeline.md`](sprite-pipeline.md)**. Original status line: proposal, waiting for a decision (2026-12-16, revised the same day
for a tight AI-generation budget: see section 4.1 and the tiers in section 8). Nothing in this file
is built yet. It is meant to be read before any further sprite generation or
animation work: the point is to choose a method that scales, then prove it on
one unit before spending anything on the rest.

Related docs: [`design.md`](design.md) (decisions), [`sprites.md`](sprites.md)
(current sheet pipeline), [`sprite-status.md`](sprite-status.md) (what exists).

## 1. Why the game feels basic and stiff

Findings from the code and assets as of `main` (0adfc29). Numbers are measured,
not guessed.

**Animation (the "rigid oscillation")**

- A walk cycle has 4 frames, and frames 1 and 3 are the same neutral pose. The
  art contains **2 distinct poses** (left foot forward, right foot forward).
  `anim.rs` already interpolates positions, ties the cycle to distance walked
  and smooths turns, so what is left to fix is the data, not the timing.
- Everything that is not walking is a **rotation of the walk frame** around
  the feet (`render.rs`, `draw_unit`): attack = lean, gather = sine lean, build
  = abs-sine lean, death = topple. The limbs never move. This is the "rigid
  oscillation" Luca sees. More code on top of the same 2 poses cannot fix it.
- 8 facings are faked with 5 drawn views plus mirroring. That is fine, but it
  means every extra animation costs five times.

**World**

- The sim knows two terrains, `Grass` and `Water`. The map is one green field
  with speckle, a sand rim on the water, and scattered trees and mines.
- Shadows are a flat black ellipse under every unit and building. The sprites
  are lit from the top-left but cast no shadow in that direction.
- The only ambient motion is water glints, chimney smoke and the mill sails.
  Trees, grass, flags and water are static.
- **Two art styles are mixed.** Units and buildings are painted illustrations
  from an image model; terrain, trees, bushes, mines, icons and the wall are
  procedural vector-ish blobs from `art.rs`. Side by side they do not look
  like the same game, which by itself reads as "basic".
- On screen a unit is small: 104 px authored at 128 px/tile = 0.81 tile, and
  `TILE` is 32 px at zoom 1, so a soldier is about **26 px tall** at the default
  zoom (zoom range 0.4–2.5).

**Pipeline and memory**

- Unit sheets are stored at 128 px/tile, halved to 64 px/tile for the atlas,
  recoloured **once per player** (two copies), and drawn at 32 px/tile. The
  atlas is a single 2048×2048 texture; the unit and building sheets alone fill
  about **65%** of it (2.7 M of 4.2 M pixels, measured with padding), before
  anything new is added. It already overflowed once (`ad4a257`).
- Sprites use bilinear filtering with no mipmaps (to be verified in
  macroquad 0.4.16 / miniquad 0.4.11) and are shown at half the stored
  resolution, which is the classic recipe for shimmering on moving sprites.
- `assets/raw/` is 102 MB and the git pack is about 211 MiB. Fine today, a
  problem if every new animation adds raw art.

## 2. Visual goal

**Target:** a readable, warm, hand-painted-looking 2D RTS in the tradition of
the late-90s/2000s sprite RTS genre, with modern lighting polish. Read the
battlefield at a glance, enjoy the details when zoomed in. We take the genre's
*principles*, never its assets, names or art (originality rule in `CLAUDE.md`).

Pillars:

1. **Silhouette first.** Every unit and building is identifiable from its
   silhouette plus team colour at 24–30 px tall. Detail is for zoom 2+.
2. **One coherent look.** Units, buildings, terrain, trees, props, effects and UI
   share one style bible (section 3). No mixed procedural and painted looks.
3. **Light tells the story.** One sun from the top-left, warm highlights, cool
   shadows, a real cast shadow on the ground for everything.
4. **The world is alive.** Things sway, flow, drift and react even when nobody
   touches them, as long as it never hurts readability.
5. **Fluid motion.** Movement must hold up at any game speed, any unit count and
   any zoom. Smooth in motion beats detailed in a still.

## 3. Technical specification (the style bible, to be locked)

| Item | Spec |
|---|---|
| Projection | Top-down 3/4, square tiles on the ground, sprites drawn as a slightly-from-above front elevation (what the game already does). Keep it; do not switch to isometric (open question in `design.md`, closed by this document unless Luca wants otherwise). |
| Light | Sun from the top-left, about 45° elevation. Highlights on the top-left faces, core shadow bottom-right. Cast shadows fall to the **bottom-right**, short (about 0.4× object height), soft, low contrast. |
| Scale | World 1 tile = 128 px authored, 64 px in the atlas. A foot soldier is 0.8 tile tall, a rider and a ram about 1.2 tiles, a house 2×2, a town hall 3×3 plus overhang. Keep the existing proportions: the 6 units and 11 buildings are already balanced against them. |
| Reference zoom | Design for **zoom 1.5 (48 px/tile)** as "the" view and check that zoom 1.0 still reads. Today the default is 1.0, which is why art feels tiny. Decide whether the default moves; an art change, not a sim one. |
| Palette | Warm natural mid-tones with limited saturation, a few accent colours reserved for gameplay (team colour, resource hues, selection green, damage red). Per-material ramps of 3–4 values (highlight, base, shade, core shadow), shadows shifted towards cool blue-violet. Write the ramps down as a table in `art.rs` constants so painted and generated art can be checked against them. |
| Outline | Thin (about 1 px at atlas scale), dark and warm-tinted, on units and props only; buildings and terrain are not outlined. Same rule for every unit. |
| Team colour | Royal blue source (`#3070D8`) is keyed and replaced per player, no other blue anywhere in unit art. Target: a **mask**, not baked copies (section 7). Team colour only on cloth, banners and shield faces, so it stays readable and never dominates. |
| Views | 5 drawn (S, SE, E, NE, N) + west mirrored, as today. Mirroring swaps hands; acceptable. |
| Animation set per unit | Idle, walk, attack, death; workers also chop, mine, farm, build, carry. Riders add gallop; rams roll. Idle and death have 2 variants to avoid clones. |
| Frame budget | 60 fps in the browser build with 200 animated units on a laptop-class integrated GPU. |

## 4. Animation options, compared

Definitions for the cost model: **N** units (6 now, realistically 10–20 with
later ages), **M** animations per unit (about 8 for a humanoid), **V** = 5 views,
**P** = players (2 now, more later), **F** = frames per animation.

### A. More AI frames per animation (8-frame sheets, same workflow)

- *What it is:* the current method with 8 walk frames, plus new strips for
  attack, gather and death.
- *Cost:* linear in everything: N × M × V strips. At 6 units this is 90–150
  strips before retries. Every style change means regenerating everything.
- *Atlas:* 24 frames × 5 views × 6 units × 2 players at 80×80 px is 9 M pixels,
  more than the whole 2048² atlas (4.2 M) twice over; needs 4096² (64 MB GPU
  memory) and breaks again for the rider and ram, whose cells are bigger.
- *Fluidity:* better than today (8 steps instead of 2) but still stepped, and
  you cannot blend between animations or adapt to speed. Cross-fading two
  painted frames just makes a ghost.
- *Risk:* **high**. Image models keep identity badly across frames: the ram NE
  and N took three tries and ended up reusing one frame four times. 8 frames
  per strip in 5 views multiplies the chance of flicker in legs, weapon, and
  face. There is no editing step: a bad frame means a re-roll.
- *Verdict:* a useful quick win for one walk cycle, **not a plan**. It does not
  solve attack and death.

### B. 2D cutout / skeletal animation (recommended)

- *What it is:* each figure is split into about 10–14 parts (head, torso, pelvis,
  two arms in two segments, two legs in two segments, weapon, shield, cape).
  The game places them with bones and animates them with keyframes and smooth
  curves. The same skeleton drives every humanoid, so an animation is authored
  **once per skeleton**, not once per unit.
- *Cost:* N × V part sets (art, mostly image model plus cleanup) + S skeletons
  × M animations (authored data). For the 4 humanoids (soldier, worker,
  pikeman, archer) that is 4 × 5 part sets and **one** set of 8 animations.
  Adding a seventh unit costs its 5 part sets and nothing else; adding a
  ninth animation costs one data file for all humanoids.
- *Atlas:* parts are small (a part is roughly 20–40 px). A whole humanoid with
  its 5 views is about 12 parts × 5 views × about 1000 px² = 60 k px per
  player, against about 128 k px per player and unit today (4 frames × 5 views
  × 80×80). Memory goes **down**, not up.
- *Fluidity:* continuous. Any frame rate, any game speed, blends between idle,
  walk and attack, foot plant tuned to speed so no sliding, weapon swings with
  easing and follow-through, hit reactions layered on top.
- *Runtime:* a few hundred lines in the client (bones, keyframes, curve
  evaluation, per-view draw order). About 12 quads per unit instead of 1:
  200 units is about 2400 quads, trivial for macroquad's batching.
- *Risks, honestly:*
  1. **Part generation.** An image model cannot be trusted to deliver clean
     separated parts with the hidden areas completed (what is behind the arm).
     Mitigation: ask for an "exploded" sheet in a neutral pose, cut it with a
     script, and fix hidden areas by hand-painting or inpainting. This is
     exactly what the prototype tests.
  2. **Paper-doll look** at joints, worse in the 3/4 views (SE, NE) with heavy
     overlap. Mitigation: at 26–40 px on screen, overlapping joint pieces
     and a few extra parts (shoulder caps, hips) hide it; this is the standard
     solution in modern 2D games. Proved or disproved by the prototype.
  3. **Five rigs per unit.** Each view needs its own parts and draw order.
     Mitigation: the skeleton and animation data are shared; only part art and
     pivots differ.
  4. **Tooling.** There is no editor. Mitigation: pose data in a small text
     format kept in the repo, plus a viewer example with hot reload and
     scrubbing, in the spirit of `import_sheet`. Commercial editors are not
     needed and would not run in wasm.
- *Escape hatch:* the rig can **bake** itself into ordinary sprite sheets
  offline for any frame count, so if performance or the atlas ever needs it
  we are not locked in.
- *Verdict:* best fluidity, best scaling in N and M, smaller memory, keeps the
  current painted style. Cost is upfront (runtime + part art) and one real risk
  (part quality) that a prototype can test cheaply.

### C. 3D models rendered to sprites

- *What it is:* 3D character and building models, a shared skeleton with
  mocap-style animation, rendered offline from a fixed orthographic camera to
  8 directions × frames. How classic RTS games were made.
- *Cost:* the highest upfront. A 3D toolchain (Blender headless in CI or
  locally), models (hand-made or AI image-to-3D plus cleanup, with licence
  checks on both the meshes and any animation library), rigging, a render
  script, and a normal/ID pass for team colour. After that, animations are
  cheap and views are **truly consistent** (8 real directions, no mirroring).
- *Atlas:* the worst. 8 directions × about 24 frames × 6 units × 2 players at
  80×80 is about 15 M pixels, so multi-page 4096² atlases or compressed
  textures are mandatory, plus a bigger download for the web build.
- *Fluidity:* good (as many frames as you bake) but still discrete, no blending.
- *Risks:* a **style break**. 3D renders look different from the painted 2D
  buildings, so either buildings are redone in 3D too (11 models) or the game
  ships two styles. The ground is square-tile while a normal 3D camera is
  pitched; this needs an oblique projection to match. It also leaves the
  repo's "everything is code, one atlas" model, and makes every contributor
  install Blender.
- *Verdict:* the best final quality ceiling and the right answer for a large
  studio with 3D artists. Wrong for a small team right now; revisit only if B
  fails its prototype and A is not enough.

#### Measured: 3D soldier prototype (another thread, branch `claude/project-thread-dhafqt`)

Numbers reported by the prototype thread (Blender headless through the `bpy`
package, scripts in `tools/blender/`); not re-measured here.

- Rig, a soldier built from primitives, walk (8 frames), attack (10), idle, in
  **8 true directions** (no mirroring): 152 rendered frames in about 30 s
  (16 samples) or 70 s (48 samples) on 4 CPUs, **no AI spend**.
- A new humanoid is mostly an equipment function of about 30–50 lines on the
  same rig; a new weapon may need its own attack clip (about 30 lines). The
  rider and the ram need different rigs.
- Atlas, 80 px cells at 64 px/tile, cropped: soldier with walk 8 + attack 10 +
  idle 1 = 19 frames. 8 views = 152 frames, about 304 k px per player (about 14%
  of a 2048² atlas with two team copies); 5 views plus mirroring = 95 frames,
  about 190 k px per player (about 9%). Today's soldier is about 48 k px per
  player (about 2.3%). So **4–6× heavier per unit**: with 6–8 units it needs
  a 4096² atlas or pages, or a team-colour mask (one copy instead of two).
- Style: clean low-poly, a little toy-like and flatter than the painted
  sheets. For coherence the 11 buildings, trees and mines would have to be
  redone the same way.
- Fluidity: discrete frames like option A, no blending between animations (the
  cutout rig can blend).

What this changes: C is **not** more expensive in AI requests when models are
built procedurally (my earlier estimate assumed generated meshes), it is
reproducible and consistent across views, and it is cheap to extend to new
humanoids. What it does not change: the style break, the atlas weight
(solvable with the mask and pages of section 7) and the missing blending.
The choice between B and C is now mostly about **look and effort of redoing
the buildings**, so Luca should judge the rendered soldier next to the painted
one before the decision. A hybrid is possible: render the soldier in 3D only
as the source of *parts* or reference poses for the cutout rig.

### Side by side

| | A: more AI frames | B: 2D cutout | C: 3D rendered |
|---|---|---|---|
| Fluidity | Better, still stepped | **Continuous, blendable** | Good, stepped |
| Cost for N units × M animations | N·M·V strips | **N·V part sets + S·M data** | N models + S·M data, then renders |
| Adding an animation | Regenerate every unit | **One data file for a skeleton** | One clip for a skeleton |
| Adding a unit | Re-roll M·V strips | 5 part sets | A model |
| Atlas pressure | Very high (needs 4096²+) | **Low (smaller than today)** | Very high (multi-page) |
| Frame-to-frame consistency | Poor (model drift) | **Perfect (same pixels)** | Perfect |
| View consistency | Medium | Medium (parts per view) | **Perfect (8 real views)** |
| Keeps current style | Yes | **Yes** | No (style break) |
| Main risk | Flicker, re-rolls | Paper-doll joints, part quality | Toolchain, style break |
| Upfront effort | Lowest | Medium | Highest |
| Fits "everything in repo, wasm" | Yes | **Yes** | Awkward |

**Recommendation: B for characters, built for the four humanoids first, in
tiers: tier 0 (cut from existing sheets, 0 requests) first, tier 1 (arm and
weapon parts, about 9 requests for the prototype) only if tier 0 is not
enough.** With the budget limit this is clearly the cheapest of the three:
A needs about 75 to 225 requests, C needs other paid tools, B needs between 0
and about 55 in total and the first useful result needs none. The
rider (horse and rider as two linked rigs) and the ram (body plus rolling
wheels, already half done) come after. Buildings stay static images with
**state variants and overlays** (section 6), not skeletal.

Why not A "just for the walk"? It would spend the generation budget and the
atlas on a result we then replace. The sheets we already have are not wasted:
they become the style reference for the part sheets.

### 4.1 Generation budget (constraint: very few AI image requests)

Image generation through the API has already run out of credits once, so the
plan must be cheap in **requests**, not only in hours. Counting unit: one
request = one image from the model, including the retries that are normal for
this pipeline (about 2.5 tries per accepted image, from the ram and archer
history). Per-image prices and the free chat limits change and were **not
verified** here; the counts below are what to multiply by the current price.

| Option | Requests (approx.) | Notes |
|---|---|---|
| A, 8-frame walk only, one strip per unit and view | 30 strips × 2.5 ≈ 75 | Attack and death on top: about 225 in total. |
| A, same in grid mode (one image per unit, a row per view) | 6 × 2.5 ≈ 15 per animation, about 45 for walk + attack + death | Cheaper, but rows drift apart (see `sprites.md`). |
| B tier 0: legs and torso cut from the **existing** sheets | **0** | Procedural cut, no model. See below. |
| B tier 1, prototype: arm and weapon parts for the Soldier, views E and SE, plus one shared props sheet | about 9 | The prototype that decides the method. |
| B tier 1, rest of the Soldier (S, NE, N) | about 9 | Only after gate G1. |
| B tier 1, other humanoids, only where tier 0 is not enough | up to about 38 (15 unit-views × 2.5), likely much less | Decided per unit after looking at tier 0. |
| C, 3D | **0** if the models are built from primitives in Blender (as the prototype did); about 10 reference images plus image-to-3D credits if meshes are generated | The cost moves to scripting time and to the style break; see the measured prototype below. |
| World track (section 6) | **0** | Shadows, terrain, water, sway, props, ambient are all code. Optional: restyle trees, bushes and mines with one grid image per category, about 8 in total. |

**Tier 0 in detail: a rig from art we already paid for.** Every humanoid
sheet has, per view, a neutral frame (1) and two stepping frames (2 and 4).
A script (an `import_rig` example next to `import_sheet`) can cut them:

- *Upper body* (head, torso, both arms and the weapon as drawn): from frame 1,
  cut at the hem line, one number per unit.
- *Legs*: from frames 2 and 4, split by column into the near and the far leg
  (hand-tuned once per unit and view). The top of each leg is hidden under the
  tunic, so no hidden area has to be invented.
- The game then swings each leg around the hip, bobs the torso and rotates it
  around the **hips** instead of the feet. Today the whole sprite tilts, feet
  included, which is the worst part of the rigid look.

What it buys: continuous walk at any speed (legs are interpolated, not
swapped), planted feet, attacks and gathering that bend at the waist, a clear
upgrade over the rotated sprite, and zero requests. What it cannot do: the
arms and the weapon move with the torso, so a sword does not swing on its own.
That is the reason for tier 1.

**Tier 1, the only generation that is really needed: arm and weapon.** For
each unit and view the model draws one *exploded* image (the weapon arm
alone, the shield arm alone, the weapon alone), on magenta, from the existing
sheet as reference. Hidden torso under the arm is filled by a small
procedural patch (nearest-colour smear) in the importer; at 26–40 px on screen
that is invisible. Weapons are rigid and nearly view independent, so **one
props sheet** (sword, spear, bow, axe, pick, hammer, shield, club) serves
all units and all views, rotated by the rig.

**How to keep the request count low whatever we choose**

1. Generate in the **free Gemini chat** (the `sheets`/`parts` skill commands
   in `gemini-skill.md`), not through the API. It costs Luca's time instead of
   credits. The free daily limits are small and have changed several times, so
   plan in batches of a few images per day; this is the main reason the plan
   is gated and incremental.
2. **Grid mode**: one request per unit with a row per view or per part
   group, at 1K size; redo a single row only when needed.
3. The API and the `gen-sprites.yml` workflow stay unused unless Luca says
   otherwise. Add a guard before they are used again: `gen_sprites.py`
   prints the number of requests and refuses to send more than `--max-requests`
   (default 10) without `--yes`; `--dry-run` already lists the requests.
4. **Reuse by design**: one humanoid skeleton and one animation set for four
   units; mirrored west views; one props sheet; palette variants for
   clothing (worker vs peasants, later ages) done by recolouring parts, not by
   regenerating; death and hit reactions are rig poses (a fall is a rotation
   and a fade, plus the existing corpse effect), not new art.
5. **Fewer views if needed**: if the budget is still too tight after G1, draw
   only S, E and N for rigs and derive SE and NE from E with a horizontal
   squash. This is a hypothesis to test in the prototype, not a promise.
6. Keep a **request ledger** in `sprite-status.md` (date, what, how many tries)
   so the real cost per accepted asset is known after the prototype.

## 5. What B changes in the code (outline, not a design yet)

- New `crates/client/src/rig.rs`: `Skeleton` (bones, parents, rest pose, draw
  order per view), `Clip` (keyframes with easing and loop flags), `Pose`
  evaluation and blending. Client-only, like `anim.rs`; the sim keeps knowing
  nothing about it. `anim.rs` keeps tracking position, heading, gait and view
  and now also selects and blends clips (walk speed from distance walked, as
  now; attack clip driven by the sim's cooldown, as now).
- Parts packed in the same single atlas through `Packer::place`. Team colour
  stays recoloured in the prototype and moves to a mask in the atlas work.
- Pose data and part art in `assets/rigs/<unit>/…`, loaded with
  `include_bytes!` like the sheets; pose data in a simple text format parsed
  by a tiny function (no new dependency).
- A viewer example next to `import_sheet`: loads a rig, plays any clip, scrubs,
  shows pivots and draw order, hot reloads.
- Determinism and the architecture rules are untouched: this is all
  rendering. The wasm build must keep working (no `std::fs` outside
  `platform.rs`).

## 6. Making the world less basic

All of this is independent of the animation choice and can run as a parallel
track. Everything below is client-side and cosmetic; terrain variety is
derived from the map seed with its own noise, never from sim state, so
determinism and lockstep are unaffected. Gameplay terrain (forest floor, hills,
shallows) would be a later sim change and needs a design decision of its own.

**Terrain** (biggest visible win per hour)

- Large-scale variation in the baked terrain texture: lush and dry grass,
  dirt patches, meadow flowers, pebbles, soft transitions via noise-masked
  blending or 16/47-tile autotiling.
- Shore: wet sand band, foam line, shallow vs deep water colour, reeds.
- Ground aprons under buildings (packed dirt), worn paths between buildings
  and drop-offs drawn from actual unit traffic.
- A deterministic scatter of decorative props: rocks, bushes, stumps, tall
  grass, reeds, fallen logs. Never on tiles that gameplay uses.

**Light and shadow**

- Real cast shadows: the sprite's own silhouette, darkened, flattened and
  skewed towards the bottom-right, for units, buildings and trees. Replaces
  the ellipses. Cheap: the same atlas rectangle drawn twice with a tint.
- Contact shadow and soft ambient occlusion under buildings.
- One colour-grading pass (render target + a small shader, warm highlights and
  cool shadows) and a very light vignette. Slow cloud shadows drifting over
  the map. Optional day tint later.

**Ambient and juice**

- Trees sway with a shear around their base, each with its own phase;
  bushes and reeds too. Falling leaves, butterflies, birds, drifting dust motes.
- Water as two scrolling noise layers with sparkle, instead of random lines.
- Flags and banners waving (a small animated overlay on building banner
  anchors), embers and fire on badly damaged buildings, smoke already exists.
- Footprints and dust per terrain, splashes when units cross shallows, trail
  and impact variations on weapons, screen shake for collapses.
- Buildings: construction in 3 visible stages, damage overlays at 75/50/25%,
  rubble (exists), wall kit joined by neighbours.

**Style coherence**

- Replace procedural trees, bushes, mines, stones and the wall with assets
  in the same style as the buildings. Same image-model pipeline as the
  buildings (one image each, a few variants), same atlas rules.

## 7. Atlas and memory management

Rules to adopt now, independent of the animation choice:

1. **Team colour by mask, not by copy.** Today each sheet is stored once per
   player. Move to a team-colour mask (second channel or a parallel region of
   the atlas) and tint in a small shader (macroquad supports custom materials;
   verify on the wasm build). Result: memory independent of the number of
   players, 50% smaller now. This also allows non-blue-only team colours.
2. **Budget and a guard.** A CI test that builds the atlas layout without a GL
   context and fails with the used percentage when it exceeds 80%. The earlier
   overflow was only found by running the web build.
3. **Pages instead of one giant texture** if the budget is ever exceeded: a
   small `Vec<Texture2D>` with one batch per page. Do it only when needed.
4. **Minification quality.** Check mipmaps / generated mip levels for the
   atlas (or store sprites at the resolution they are drawn at for the
   reference zoom). Test: look for shimmer on a walking group at zoom 1.
5. **Raw art out of git.** Keep only accepted, trimmed sources in the repo;
   put `assets/raw/` bulk in Git LFS or a release asset. Single copy rule
   from the project instructions still holds: one location.
6. **Budgets in the doc, enforced by tests:** atlas ≤ 80% of one 2048² page
   (or one 4096² page), wasm download size tracked per PR, CPU time of
   `draw_entities` for 200 units tracked in the prototype.

## 8. Plan in phases, with gates

Nothing scales before its gate passes. Each phase ends with something Luca can
see in the browser preview, not only a document.

**Phase 0: decisions** (this document, no code)

Luca decides: animation method (B recommended), reference zoom, whether the
world track runs in parallel, and whether the raw art moves out of git. Until
then: no AI requests at all.
Output: the style bible in section 3 locked, and a short "what we stop doing"
list (no more 4-frame sheets, no new unit sheets).

**Phase 1: prototype, one unit** (Soldier, views E and SE)

Do it in two steps, so the first costs nothing: **1a** is tier 0 (legs and
torso cut from the existing sheets, no requests), **1b** adds the arm and
weapon parts (about 9 requests, free chat) only if the gate review of 1a says
the stiff arms are what is missing. The gate below is judged after 1a and
again after 1b.

Why the Soldier: the style reference, with the hardest props (shield + sword).
Why E and SE: E is the easy profile view, SE is the worst case for overlap. If
both pass, the other three views are routine.

Deliverables:

- `rig.rs`, a viewer example, part art for Soldier E and SE, clips: idle, walk,
  attack, death, and a hit reaction.
- Soldier uses the rig in the real game, behind a switch (`--rig`), next to the
  current sheet soldier for a direct A/B at zoom 1, 1.5 and 2.5.
- A short GIF of the A/B and a table of measured numbers.

**Gate G1 (all must hold):**

1. *Look:* in a blind A/B of 10-second clips at zoom 1.5 and 2.5, Luca picks the
   rigged soldier as clearly better, and sees no gaps, popping parts or
   detached weapon in any frame of any clip.
2. *Motion:* no foot sliding above 1 px at atlas scale on a straight walk; the
   walk stays clean at 0.5×, 1× and 1.5× game speed and when turning; attack
   has visible wind-up and follow-through tied to the sim cooldown.
3. *Cost:* part art for one more view of one unit, from raw generation to
   in-game, repeatable in **one working session**; extra animation for all
   humanoids is data only. Record the real hours.
4. *Performance:* 200 rigged units hold 60 fps in the browser preview on the
   reference laptop; the soldier's atlas footprint is below 25% of what it
   uses today.
5. *Integration:* sim and replay untouched, `cargo clippy` and the wasm build
   pass, the sim determinism tests pass.

If G1 fails on **look** only: iterate on parts (extra overlap pieces) once.
If it fails on **cost** or still on look after the iteration: stop, fall back to
A for walk and idle only and re-evaluate C. The prototype is sized (two views
of one unit) so that this failure costs days, not weeks.

**Phase 2: humanoid roll-out**

Soldier S, NE, N; then worker (with chop, mine, farm, build, carry as clips),
pikeman, archer (bow draw, release), all on the same skeleton. Death variants.
**Gate G2:** all four humanoids in all five views pass the G1 look and motion
checks in a mixed 50-unit fight, and the atlas is under budget.

**Phase 3: the rest**

Rider (horse gait rig plus rider rig), ram (body and rolling wheels), building
states (construction stages, damage overlays), wall kit, team-colour mask
shader, atlas guard test. **Gate G3:** full game session, 10 minutes with the AI,
no visual regressions, budgets green.

**Track W: world** (parallel to phases 1–3, no dependency on the gate)

In this order, each step reviewed with an A/B screenshot at zoom 1.5:

1. Cast shadows and a colour-grading pass.
2. Terrain variety, shoreline and animated water.
3. Props scatter, ground aprons, swaying trees.
4. Ambient life (birds, butterflies, leaves), flags, damage fire.
5. Replace procedural trees, mines and bushes with assets in the unit style.

**Acceptance for Track W:** a side-by-side screenshot of the same seed before and
after at zoom 1.0 and 1.5, both judged by Luca; no readability loss (units and
team colours still visible in a forest and in a fight); wasm frame rate within
10% of today.

## 9. Open decisions for Luca

1. **Animation method:** B recommended (A only as a stop-gap, C later).
2. **Reference zoom:** keep 1.0 or move the default to 1.5.
3. **Parallel world track:** start now (recommended: it is low risk and
   independent), or wait for G1.
4. **Request budget:** how many images per week Luca is willing to spend (free
   chat or paid); the plan above needs 0 for tier 0 and the world track, about 9
   for the prototype.
5. **Raw art storage:** move `assets/raw/` bulk out of git history (LFS or a
   release asset), or leave it for now.
