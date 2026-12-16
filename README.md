# Ferrum Realms

A small real-time strategy game written in Rust, in the spirit of classic
historical RTS games: gather resources, grow an economy, raise an army and
destroy your rival. All code, data and art are original: every sprite is
painted procedurally in code at startup, so there are no external assets.

This is the **first release (v0.1.0)**: a 1v1 skirmish against an AI on a
procedurally generated map, with three ages, 15 technologies, walls and
towers, save/replay and two-player network play.

![Two AI armies clash at a base (AI vs AI, recorded in game)](docs/media/gameplay.gif)

![screenshot](docs/screenshot.png)
![overview](docs/screenshot-overview.png)
![fog of war](docs/screenshot-fog.png)

## Running

On Linux the audio backend needs ALSA headers to build
(`sudo apt install libasound2-dev pkg-config`). Pass `--mute` to start without sound.

```sh
cargo run --release -p realms-client            # random map
cargo run --release -p realms-client -- 42      # fixed seed
cargo run --release -p realms-client -- 42 --spectate --speed 3   # watch AI vs AI
cargo run --release -p realms-client -- 42 --zoom 2               # start zoomed in
cargo run --release -p realms-client -- 42 --nofog                # reveal the whole map
cargo run --release -p realms-client -- 42 --spectate --fog       # AI vs AI through player 0's fog
```

Resume a save, watch a recorded game, or play over the network:

```sh
cargo run --release -p realms-client -- --load ferrum-save.txt
cargo run --release -p realms-client -- --load ferrum-save.txt --spectate --look 26 23  # AI vs AI from a save, camera on tile 26,23
cargo run --release -p realms-client -- --replay ferrum-save.txt
cargo run --release -p realms-client -- 42 --host 7777            # player 1
cargo run --release -p realms-client -- --join <host-ip>:7777      # player 2
```

Headless AI-vs-AI match with a per-minute economy report:

```sh
cargo run --release -p realms-sim --example headless -- <seed> <minutes>
```

### In the browser

The game also builds for WebAssembly and runs in any modern browser, with no
server: pushes to `main` publish it on GitHub Pages
(`.github/workflows/pages.yml`, demo at
<https://lucapaganin.github.io/aoe2-rs/>). Every open pull request from this
repository is also published at `/pr-<number>/` (list at `/previews/`), with
the link posted as a comment on the PR. The preview is refreshed a few
minutes after each push (when the CI workflow finishes); the folder disappears
at the next refresh after the PR is closed. To build and serve it locally:

```sh
rustup target add wasm32-unknown-unknown
./web/build.sh                              # output in web/dist
python3 -m http.server -d web/dist 8000     # open http://localhost:8000
```

Options go in the URL instead of the command line: `?seed=42&ai=hard`,
`?seed=42&spectate&speed=3`, `?nofog`, `?zoom=2`, `?look=26,23`, `?mute`.
F5 saves to the browser's storage and `?load` resumes that save (`?replay`
plays it back). Network play (`--host`/`--join`) is desktop-only. Click the
page once to enable sound: browsers start audio only after a user gesture.

## How to play

| Input | Action |
|---|---|
| Left click / drag | Select (Shift adds to the selection) |
| Right click | Contextual order: move, gather, build/help build, attack; on a selected building it sets the rally point (on a resource or farm new workers gather it, on a construction site they build it, on a building with room or on one of your units they garrison or follow) |
| Shift + right click / place | Queue the order after the current ones (several buildings in a row, build then gather, waypoints) |
| Arrows, screen edge, middle drag, wheel | Move and zoom the camera |
| Minimap click | Jump the camera there (right click = order there) |
| `H` `F` `M` `L` `N` `B` `T` `K` `D` `V` (workers selected) | Place House, Farm, Mill, Lumber Camp, Mining Camp, Barracks, Town Hall, Smithy, Stable, Siege Workshop (Shift keeps placing) |
| `Q` `W` `E` (building selected) | Train units; `X` cancels the last one, `R` sets the rally point |
| `B` / `N` (Town Hall selected) | Alarm: nearby workers shelter in buildings with room; All clear: they come out and go back to work |
| `J` (workers selected) | Toggle automatic rebuilding of exhausted farms (on by default, costs the farm's wood) |
| `T` `Y` `U` `I` `O` `P` `G` `J` (building selected) | Research the age or technologies listed on the buttons; `C` cancels the research. Hover a button for details |
| `A` / `S` | Attack-move / stop |
| `Ctrl`+`1`-`9` / `1`-`9` | Assign / recall a control group (twice = centre the camera) |
| `.` | Cycle idle workers |
| `F5` | Save the game to `ferrum-save.txt` (single player) |
| `Space` | Centre on your Town Hall |
| `P`, `+`/`-` | Pause, game speed |
| `F2` | Music on/off |

You win when the rival has no units or buildings left.

The map starts in darkness. Your units and buildings reveal the area around
them; ground you have seen stays visible but dimmed, and enemy buildings you
have seen are remembered as they were last seen. Dense forest blocks your view of what lies behind it. You can only build on ground
you have explored and only attack what you can see or remember.

## Game content (v0.1)

- **Resources:** food (berry bushes, farms), wood (trees), gold and stone (mines).
  Workers carry 10 at a time to the nearest suitable drop-off.
- **Ages:** Dawn, Iron and Crown; advance at the Town Hall once you own the required buildings. Each age unlocks units, buildings and upgrades.
- **Units:** Worker, Soldier, Pikeman (strong vs cavalry), Archer (range 4), Rider (strong vs archers), Ram (siege, destroys buildings). Units have armor and bonus damage; see `docs/design.md`.
- **Technologies:** 15 upgrades for gathering, carrying and military stats, researched at Town Hall, camps, Mill and Smithy.
- **Buildings:** Town Hall (drop-off for everything, trains workers, +5 pop),
  House (+5 pop), Farm (renewable food until exhausted), Mill / Lumber Camp /
  Mining Camp (drop-offs), Barracks, Smithy, Stable, Siege Workshop.
- **AI opponent:** balances workers between resources, builds houses and farms,
  expands with drop-off camps and sends growing attack waves.

All balance numbers live in [`crates/sim/src/data.rs`](crates/sim/src/data.rs).

## Architecture

```
crates/
  sim/      realms-sim: headless, deterministic game logic (no dependencies)
    data.rs     units, buildings, resources and their stats
    tech.rs     ages, technologies, research and per-player modifiers
    map.rs      terrain + occupancy grid
    mapgen.rs   procedural skirmish map
    path.rs     A* (8 directions, falls back to closest reachable tile)
    vision.rs   fog of war: visible/explored tiles and remembered ghosts
    world.rs    entities, orders, commands, fixed 20 Hz tick
    ai.rs       scripted opponent, issues ordinary Commands
    replay.rs   command codec, replays and save games
  net/      realms-net: lockstep multiplayer over TCP
  client/   realms-client: macroquad window, camera, input, rendering, HUD
    art.rs      procedural sprite painter + atlas + baked terrain
    render.rs   depth-sorted drawing, animation, HUD, minimap
```

The simulation is only changed through `World::issue(player, Command)` and
advanced with `World::step()`. Human input and the AI go through the same
path, which keeps the logic testable headlessly and will make lockstep
multiplayer and replays straightforward later.

## Roadmap

Ideas for the next steps, roughly in order:

1. ~~Line of sight blocked by forests~~ (done)
2. ~~Formations and group movement~~ (done: battle line, slowest-unit pace, control groups)
3. ~~Ages and upgrades~~ (done)
4. ~~Cavalry, siege, armor and attack bonuses~~ (done)
5. ~~Walls, towers and garrisoning~~ (done)
6. ~~Procedural animation, particles, sound, music, walk cycles~~ (done)
7. ~~Save/load and replays~~ (done)
8. ~~Lockstep multiplayer~~ (done)

## AI difficulty

`--ai easy|normal|hard` selects the scripted opponent (default `normal`).
Easy thinks slowly, keeps 12 workers and a 10-unit army, and skips techs and
towers; Normal builds a 22-worker economy; Hard reacts faster and runs 28
workers. All levels defend their base against visible raiders, pick counter
units (pikemen vs. riders), open new camps when nodes run dry, and rebalance
gatherers away from resources they are piling up. An integration test checks
that Normal and Hard beat Easy. Hard vs. Normal is close (Hard wins most
games, not all).
