# CLAUDE.md

Guidance for Claude Code sessions working on this repository.

## What this is

**Ferrum Realms**: an original real-time strategy game in Rust, in the genre of
classic historical RTS games (gather, build, train, fight). The repository is
named `aoe2-rs` for historical reasons only.

**Originality rule:** this is *not* a recreation of any existing game. Do not
add names, civilizations, characters, art, sounds, music, maps or other assets
taken from existing games. Genre mechanics (resources, workers, drop-off
buildings, population cap, ages/tech tiers) are fine; give everything our own
names and look.

Design decisions and the roadmap live in [`docs/design.md`](docs/design.md).
Read it before adding features and update it when a decision changes.
Performance measurements, budgets and known hot spots:
[`docs/performance.md`](docs/performance.md); run the `bench` example before and
after touching `world.rs` hot paths or `path.rs` (identical state hashes = same
behaviour).
Art and animation direction (style bible, animation method, atlas budgets,
phased plan with gates): [`docs/art-direction.md`](docs/art-direction.md). Read
it before generating more sprites or touching `anim.rs`/`art.rs`.

## Layout

```
crates/sim/      realms-sim: headless, deterministic game logic, zero dependencies
  src/data.rs      all stats and balance numbers (units, buildings, resources)
  src/tech.rs      ages, 15 technologies, research, per-player Modifiers
  src/map.rs       terrain + occupancy grid
  src/mapgen.rs    procedural 1v1 skirmish map
  src/path.rs      A* (8-dir, no corner cutting, falls back to closest tile)
  src/world.rs     entities, orders, Command API, fixed-tick step()
  src/vision.rs    fog of war: visible/explored tiles + ghosts of seen buildings
  src/ai.rs        scripted opponent (issues ordinary Commands)
  src/replay.rs    command text codec, Replay (also used as save game)
  examples/headless.rs   AI-vs-AI match with per-minute economy report
  examples/bench.rs      repeatable ms-per-tick benchmark with many units
  tests/ai_match.rs      integration tests (AI matches, determinism)
crates/net/      realms-net: two-player lockstep over TCP (std only), desync hash
crates/client/   realms-client: macroquad window, camera, input, rendering, HUD
  src/art.rs       procedural sprites (CPU painter, supersampled) packed in one
                   atlas; terrain baked to a texture. All art is made in code.
  src/sheets.rs    external unit sprite sheets (5 views, team recolour) and
                   building images (BUILDING_SHEETS); spec
                   and image-model prompts in docs/sprites.md, progress in
                   docs/sprite-status.md (update it with every new sheet)
  examples/import_sheet.rs   magenta-keyed raw art → assets/units/*.png
                   (also cuts a grid of views with --rows, and imports one
                   building image with --building SIZE)
  src/anim.rs      unit animation state: tick interpolation, gait phase from
                   distance walked, turn smoothing, bob/sway/squash pose
tools/blender/   3D sprite pipeline (headless Blender, CC0 packs): `build.py fetch|check|render`,
                 manifest.toml is the single source; docs/sprite-pipeline.md. Rebuild
                 with `python tools/blender/build.py render all --quality final --out assets/units`
tools/gen_sprites.py   (legacy, Gemini) batch-generates missing sheets with the Gemini API
                 (docs/sprites.md, "Making several sheets at once");
                 .github/workflows/gen-sprites.yml runs it from GitHub
  src/render.rs    depth-sorted drawing, unit poses, HUD, minimap
  src/perf.rs      optional frame profiler (--perf), --stress N crowds
  src/fx.rs        client-only effects: particles, corpses, rubble (derived by
                   watching the world; the sim knows nothing about them)
  src/platform.rs  desktop vs browser: launch options (CLI or URL query), saves
                   (files or localStorage)
assets/          units/ (sheets, work strips, building and scaffold images) and
                 nodes/ (trees, ore, berries by stage), both made by tools/blender;
                 sketches/ (painted art exported as references, dump_sketches)
web/             browser build: index.html, realms.js (JS side of platform.rs),
                 build.sh → web/dist; published by .github/workflows/pages.yml
```

## Architectural rules

- **The sim never depends on the client** or on any rendering/windowing crate.
  Keep `realms-sim` dependency-free unless there is a strong reason.
- **All game-state changes go through `World::issue(player, Command)`**, and time
  advances only through `World::step()` (fixed 20 Hz, `DT = 0.05 s`). Humans and
  AI use the same path. Never mutate `World` directly from the client.
- **Determinism:** no wall-clock time, no `HashMap` iteration order, no
  thread-dependent behaviour inside the sim. Randomness only via `rng::Rng`
  seeded from the map seed. Entities live in a `BTreeMap` for stable order.
- During `step()` each entity is temporarily removed from `entities` while it
  updates. Queries that should include the entity itself must account for this
  (see the population-cap handling in `update_building`).
- Balance numbers belong in `data.rs` (units/buildings) and `tech.rs` (ages,
  techs), not scattered through logic. Read unit stats through
  `World::unit_attack/unit_range/unit_armor` so researched upgrades apply.
- Unit collision is soft separation at the end of `step()` (`separate_units`).
  Keep it deterministic (sorted sweep, stable tie-breaks) and keep the rule that
  walking units are never pushed backwards; a livelock at destination edges
  appeared without it.
- **Fog of war lives in the sim** (`World::vision[player]`), refreshed every 4
  ticks, so human and AI play by the same rules: attack targets must be seen or
  remembered (`World::knows`), buildings need explored ground
  (`can_place_for`), and the AI uses `find_node_known`. Use `World::set_fog(false)`
  in unit tests that do not care about visibility. The client only *renders*
  fog; `reveal_all` (`--spectate`, `--nofog`) is a display switch.
- **Anything a player does must be a `Command`** so it can be recorded, replayed
  and sent over the network; new commands need an arm in `replay.rs`'s codec
  (the match there is exhaustive on purpose). Never let the sim read wall-clock
  time or local state: both peers must compute the same `World::state_hash`.
- The client is a thin layer: selection, camera, UI state and drawing only.
- **The client must keep building for `wasm32-unknown-unknown`** (CI checks it).
  No `std::fs`, `std::env`, threads or sockets outside `platform.rs` and the
  desktop-only network paths; wall-clock time only via `miniquad::date`.
- Art is generated in `art.rs`; new entity kinds need a painter there (unit
  sheets from `sheets.rs` override the painter where they exist). Keep
  everything in two atlas pages (world sprites, unit sheets; `Sprite::page`,
  `Art::texture`) so drawing stays batched per page. Sprites
  anchor on the entity (buildings: footprint top-left, with an overhang above).

## Commands

```sh
cargo test --workspace --release        # unit + AI-vs-AI integration tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run --release -p realms-sim --example bench -- --units 400,1000,2000   # ms per tick
cargo run --release -p realms-client -- [seed] [--spectate] [--speed N]
cargo run --release -p realms-client -- 42 --host 7777        # lockstep host
cargo run --release -p realms-client -- --join 127.0.0.1:7777  # lockstep guest
cargo run --release -p realms-sim --example headless -- <seed> <minutes>
./web/build.sh                          # browser build into web/dist (wasm32)
cargo clippy -p realms-client --target wasm32-unknown-unknown -- -D warnings
```

CI (`.github/workflows/ci.yml`) runs fmt check, clippy with `-D warnings` and
the tests; keep all three green.

## Working conventions

- Add a unit test in the relevant module for new sim rules; use the headless
  example to check that AI economies still develop after balance changes.
- The client can be smoke-tested in this container with Xvfb
  (`Xvfb :99 &` then `DISPLAY=:99 cargo run --release -p realms-client -- 42 --spectate --zoom 2`)
  and screenshots via `import -window root`.
- The user writes in Italian; code, comments and docs are in English.
