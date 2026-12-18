# Ferrum Realms — design notes

Living document: record decisions here (with the date) when they are made or
changed, so every session starts from the same context.

## Vision

A compact, readable RTS in Rust in the spirit of classic historical RTS games:
economy first, then military. Start small and playable, then grow feature by
feature, always keeping the game playable and the sim deterministic.

Everything is original: name, units, buildings, art and audio.

## Decisions log

| Date | Decision |
|---|---|
| 2026-12-14 | Rust workspace split into `realms-sim` (pure logic) and `realms-client` (macroquad). |
| 2026-12-14 | Simulation is fixed-step (20 Hz), deterministic and command-driven, to enable replays and lockstep multiplayer later. |
| 2026-12-14 | Start with a simplified 1v1 skirmish vs AI on a procedural 96×96 map. |
| 2026-12-14 | Farms added as renewable (but depletable, 300 food) food source: without them economies stalled once berries ran out. |
| 2026-12-15 | Decisions and conventions are kept in the repo (`CLAUDE.md`, this file) so they survive across sessions. |
| 2026-12-15 | Fog of war is part of the sim, per player: tiles are visible (in sight now), explored (seen once) or unexplored. Radius-based sight (units `sight`, buildings `BuildingKind::sight`), no terrain line-of-sight yet. Seen buildings/resources stay as *ghosts* (last-seen snapshot) until the spot is seen again. The AI follows the same rules and scouts the mirrored corner when it knows nothing about the enemy. |
| 2026-12-15 | Unit collision is *soft*: after each tick overlapping units push each other apart (`World::separate_units`, body radius in `UnitStats`). Working/fighting units hold ground (priority 8), walking units 4, idle units 1 (they yield most). Walking units are never pushed backwards, only sideways, so crowds cannot pin a unit at the edge of its destination. Pushes never enter unwalkable tiles. Units do not block pathfinding. |
| 2026-12-17 | Camera edge scroll AoE-style: 6 px band on the window border, diagonals normalised, speed ramps from 40% to 100% over 0.35 s while the cursor stays on the edge (a graze nudges, holding runs), speed follows sqrt(zoom). Arrow keys share the direction logic at full speed. Pure helpers `edge_scroll_dir`/`scroll_gain` in `client/src/main.rs` are unit-tested. |
| 2026-12-15 | Graphics: top-down 3/4 view with procedural sprites painted in code at startup (`client/src/art.rs`): supersampled, lit, packed in one atlas; terrain baked to a texture with shorelines. No external assets for now; real hand-made sprites can replace atlas entries later. |
| 2026-12-15 | Three ages (Dawn → Iron → Crown). Advancing is researched at the Town Hall (Iron 400F 100G / 40 s, Crown 600F 300G / 55 s) and needs buildings: Iron needs 2 different economy/military buildings, Crown needs a Smithy and a Stable. The age gates units, buildings and technologies. All numbers: `tech.rs` and `data.rs`. |
| 2026-12-15 | Technologies are plain data (`tech.rs`, `TECHS` table of `Effect`s). Owning one adds its effects to the player's `Modifiers` (gather speed per resource, carry capacity, attack/range/armor per `UnitClass`). Sim code reads stats through `World::unit_attack/unit_range/unit_armor` and `Modifiers`, never `UnitStats` directly, so upgrades always apply. A building researches one thing at a time, in parallel with training; cancelling refunds in full. |
| 2026-12-15 | Combat: each unit has a class (Worker, Infantry, Archer, Cavalry, Siege), an attack type (melee/pierce), melee and pierce armor, and optional bonus damage vs a class. Damage = max(1, attack + upgrades + class bonus − armor of the matching type). Buildings take `building_attack` instead (rams: 40). Rams only auto-acquire buildings, so soldiers must protect them. |
| 2026-12-15 | Animation and effects are client-only and procedural. Poses (attack strike/wind-up from the cooldown, gather and build swings, hit flash) are rotations of the existing sprite around the feet. `fx.rs` watches the world each frame: units that vanish become fading corpses, destroyed buildings leave rubble and dust, and particles (chimney smoke, walking dust, gather chips, impact sparks) are spawned from orders and `world.effects`. Nothing here may feed back into the sim. |
| 2026-12-15 | Replays and saves are the same thing: map seed + every accepted command with its tick (`replay.rs`, text format with floats as hex bits). The sim logs commands when `World::log` is set. Loading replays the log to the saved tick (AI state restarts fresh). `World::state_hash` checksums the whole state. |
| 2026-12-15 | Multiplayer is lockstep (`crates/net`): turns of 4 ticks, local input scheduled 2 turns ahead, both sides apply both players' commands in player order, each turn message carries a state hash so desyncs are flagged immediately. TCP, one line per message, std only; host is player 0. No pause or speed change in network games. |
| 2026-12-15 | Watch Tower and Wall (Iron Age). Towers and the Town Hall shoot enemy units in range; each garrisoned unit (right-click a friendly tower/hall) adds an arrow per volley and units pop out when the building falls. Walls are 1×1 stone blocks that block pathing; units attack them like any building. |
| 2026-12-15 | Dense forest blocks line of sight (Bresenham ray per tile in the sight radius, `Vision::blocked`). The opacity grid is computed once per vision update in `World::opacity_grid`; lone trees do not block, so the fog does not get speckled. The client needed no change: it renders the sim's vision. |
| 2026-12-15 | Group moves form a battle line facing the march direction (`World::formation_slots`): infantry in front, cavalry/siege next, archers and workers behind; units keep their left-to-right order within a rank. A multi-unit Move/AttackMove sets `Entity::pace` to the slowest unit's speed, cleared by any new order, so the group arrives together. Control groups are client-only UI state. |
| 2026-12-15 | Sound effects are synthesised in code at startup (`client/src/sound.rs`: sine sweeps, filtered noise, short melodies → WAV bytes → macroquad audio); no audio files. Events come from the same world-watching code as the visual effects (`Fx::events`), positional ones fade with distance from the screen centre, each effect has a minimum repeat interval. `--mute` disables audio; with no audio device the game still runs. Linux builds need `libasound2-dev`. No music yet. |
| 2026-12-15 | Music is a procedural 32 s loop (A minor pad, bass, plucked arpeggio) generated at startup and looped; `F2` toggles it. Walk cycles use 4 frames (neutral, step, neutral, other step); frame 0 doubles as the idle pose. |
| 2026-12-16 | Browser demo: the client builds for `wasm32-unknown-unknown` (macroquad's own loader, no wasm-bindgen) and GitHub Pages hosts it as static files (`web/`, `pages.yml`). Platform differences sit in `client/src/platform.rs`: options come from the URL query, saves go to `localStorage`, and lockstep TCP play stays desktop-only (a WebSocket/WebRTC transport would be a separate project). `web/realms.js` is the JS side, crossing strings one byte at a time to avoid depending on wasm memory layout. |
| 2026-12-16 | Worker automation: a builder that finishes (or finds finished) its site farms it if it is a free farm, else helps the nearest own unfinished site within 12 tiles (`SITE_SEARCH_RADIUS`), else gathers next to the new drop-off, else resumes the resource it carries. `SetRally` resolves what the point lands on (`Entity::rally_target`): a known node or own farm makes new workers gather it (or the nearest node of the same kind once it is gone), an own site makes them build it; other units, and rallies on open ground, just move there. No new command, so replays stay compatible. |
| 2026-12-16 | More worker automation. `Command::Queue` wraps a unit command (move, attack, gather, build, construct, garrison) so busy units append it to `Entity::next_orders`; any plain order clears the queue, and `after_build` yields to the queue first. Workers remember `last_gather` and go back to it after building. `auto_reseed` (per player, `SetAutoReseed`, on by default, AI included) turns an exhausted farm back into a foundation that its farmer rebuilds for the farm's cost. `Alarm`/`AllClear` at a Town Hall send workers within 16 tiles into buildings with room (remembering their order in `Entity::resume`) and release them back to it. Idle workers hit by a unit or tower run `FLEE_DISTANCE` away; idle soldiers already fought back. Rally points can also land on a garrison building (`RallyTarget::Garrison`) or an own unit (`Follow`, a new `Order`). All new commands have codec arms. AI matches got slower to resolve, so `hard_beats_normal` was re-seeded (Hard never lost to Normal over seeds 1-8). |
| 2026-12-18 | Farms are walk-through: units cross them (foundation too) instead of walking around, but nothing can be built on them. `Map` keeps a `passable` flag next to the occupant (`occupy_with`); `is_walkable` honours it, `is_free`/`is_area_free` (placement) do not. |
| 2026-12-16 | Units may use external sprite sheets instead of painted art (`docs/sprites.md`): 5 drawn views (S, SE, E, NE, N; west views mirrored), 4 walk frames each, magenta-keyed raw art normalized by `examples/import_sheet.rs` into `assets/units/`, embedded with `include_bytes!`, team colour recoloured from blue at startup, still packed in the single atlas. The client keeps an 8-way facing per unit (smoothed heading); painted units keep using left/right. Missing views fall back to the closest drawn one. The Soldier is the first unit with a sheet (front view, made with an image model). |

> Decisions from the earlier planning chat (outside this repository) have not
> been captured yet. Add them here when available and reconcile the code.

## Current scope (v0.1)

**Map:** 96×96 tiles, grass and water; trees, berry bushes, gold and stone
mines as single-tile resource nodes. Players start in opposite corners with a
Town Hall, 3 workers and 1 Scout. Starting stock: 200 food, 200 wood, 100 gold, 200 stone.

**Resources:** food, wood, gold, stone. Workers carry 10 units and drop them
off at the nearest suitable building.

**Units**

| Unit | Class | HP | Attack (vs bldg) | Armor m/p | Range | Speed | Cost | Train | Age |
|---|---|---|---|---|---|---|---|---|---|
| Worker | Worker | 25 | 3 (1) | 0/0 | 1 | 1.8 | 50F | 8 s | Dawn |
| Soldier | Infantry | 50 | 7 (4) | 1/1 | 1 | 1.6 | 60F 20G | 10 s | Dawn |
| Pikeman | Infantry | 45 | 3 (2), +9 vs Cavalry | 0/2 | 1 | 1.6 | 40F 25W | 9 s | Iron |
| Archer | Archer | 30 | 5 (1) | 0/0 | 4 | 1.7 | 25W 45G | 12 s | Iron |
| Rider | Cavalry | 70 | 8 (3), +6 vs Archer | 1/2 | 1 | 2.6 | 70F 50G | 14 s | Iron |
| Scout | Cavalry | 45 | 3 (1) | 0/1 | 1 | 3.4 | 80F (not trainable yet) | 12 s | Dawn |
| Ram | Siege | 160 | 2 (40) | 1/8 | 1 | 1.1 | 160W 70G | 20 s | Crown |

The Scout is the starting explorer: fast, sight 12 tiles, fragile. The AI keeps
it out of its attack waves. Its art is provisional (the Rider sheets drawn at
85%); a dedicated 3D model is still to do.

**Buildings**

| Building | Size | HP | Cost | Age | Role |
|---|---|---|---|---|---|
| Town Hall | 3×3 | 1500 | 275W 100S | Dawn | Drop-off all, trains Workers, +5 pop, researches ages |
| House | 2×2 | 400 | 25W | Dawn | +5 pop |
| Farm | 2×2 | 200 | 60W | Dawn | 300 food, worked by one worker |
| Mill | 2×2 | 500 | 100W | Dawn | Food drop-off, farming techs |
| Lumber Camp | 2×2 | 500 | 100W | Dawn | Wood drop-off, wood techs |
| Mining Camp | 2×2 | 500 | 100W | Dawn | Gold/stone drop-off, mining techs |
| Barracks | 3×3 | 900 | 175W | Dawn | Trains Soldiers, Pikemen, Archers |
| Smithy | 2×2 | 700 | 150W 50S | Iron | Military upgrades |
| Stable | 3×3 | 900 | 175W | Iron | Trains Riders |
| Siege Workshop | 3×3 | 1000 | 200W 100S | Crown | Trains Rams |
| Watch Tower | 2×2 | 900 | 100W 100S | Iron | Shoots units in range 7 (6 dmg), garrison 5 |
| Wall | 1×1 | 500 | 5S | Iron | Blocks movement |

**Technologies** (15). Each needs the listed age and, where shown, its
predecessor. Costs: F/W/G/S.

| Tech | Where | Age | Effect |
|---|---|---|---|
| Hand Cart → Wheelbarrow | Town Hall | Dawn / Iron | +5 carry each |
| Iron Axes → Bow Saw | Lumber Camp | Dawn / Iron | wood +20% each |
| Plough → Crop Rotation | Mill | Dawn / Iron | food +20% each |
| Gold Picks, Stone Picks | Mining Camp | Dawn | gold / stone +20% |
| Forged Blades | Smithy | Iron | infantry +1 attack |
| Chain Mail → Plate Mail | Smithy | Iron / Crown | infantry +1 / +2 melee armor (+1 pierce for Plate) |
| Leather Vests → Horse Armor | Smithy | Iron / Crown | +1 pierce armor / cavalry +2/+2 |
| Barbed Arrows → Bracers | Smithy | Iron / Crown | archers +1 attack (+1 range for Bracers) |

Population cap 200. Authoritative numbers: `crates/sim/src/data.rs` (keep this
table in sync when they change).

**Victory:** a player is defeated when they own no units and no buildings.

**AI:** balances workers across resources, builds houses before being housed,
farms when wild food runs out, drop-off camps near wood and gold, up to two
barracks, ages up (saving resources while it can afford it), builds a Smithy,
Stable and Siege Workshop, researches economy then military techs, and
attack-moves at the enemy Town Hall in waves starting at 5 units and
growing by 2. It plays under fog: it only uses explored resources and ground,
and targets enemies it has seen (or the mirrored corner when it has seen none).

## Known limitations

- Line of sight is blocked only by dense forest (trees with 2+ tree neighbours); buildings and units never block it.
- Units chasing a target keep chasing it after it leaves their sight.
- The AI only scouts by guessing the mirrored map corner; it has no dedicated scouts.
- Collision is soft only: units never block each other's paths, so a dense column squeezes through chokepoints by pushing; formations are a single battle line, no wedge/box or facing after arrival.
- The AI trains a fixed unit cycle: it does not adapt its composition to what it sees, and it does not research at the Smithy before it has an army of 4.
- Rams cannot be garrisoned or repaired; there are no towers or walls to use them on yet.
- Stone has no use yet besides the Town Hall.
- Only one map type and one AI difficulty.
- Client input has only been smoke-tested in spectate mode, not by hand.

## Roadmap

1. ~~Fog of war~~ (done, with forest line of sight)
2. ~~Unit collision, formations, control groups~~ (done)
3. ~~Tech tiers and upgrades~~ (done: ages, 15 techs)
4. ~~More units with armor and attack bonuses~~ (done: pikeman, rider, ram); more unit variety and a Castle-like unique unit later
5. ~~Walls, towers, garrisoning~~ (done)
6. ~~Procedural animation, particles, sound effects, music, 4-frame walk cycle~~ (done); sprites still face only left/right
7. ~~Save/load and replays~~ (done)
8. ~~Lockstep multiplayer~~ (done, 2 players, no lobby/reconnect)

## Open questions

- Isometric view or stay top-down 3/4? ([`art-direction.md`](art-direction.md) proposes staying top-down 3/4.)
- How to animate units fluidly (more AI frames, 2D cutout rigs, or 3D renders) and how to make the world less basic: proposal with phases and acceptance gates in [`art-direction.md`](art-direction.md), awaiting a decision.

## Resolved questions

- **Architecture: hexagonal (ports and adapters), not a hex tile grid.** The
  core is `realms-sim`; its inbound port is `World::issue(Command)` +
  `World::step()`, driven by adapters (client input, AI, replay player,
  lockstep session). Tiles stay square.
- **Art:** v0.1.0 ships the procedural art. Generated sprites (AI image tools)
  are explored on a separate branch and must keep the single-atlas rule and
  the originality rule (no prompts naming existing games).

## AI difficulty and defence (decision log)

- `Difficulty {Easy, Normal, Hard}` in `ai.rs` changes think rate, worker cap
  (12/22/28), army cap (Easy 10), first attack wave, and whether techs/towers
  are used. A test (`harder_levels_beat_easy`) guards the ordering.
- The AI defends: visible enemies near home pull the whole army back.
- Age-up needs an army (8 for Iron, 14 for Crown) so saving never leaves the
  base defenceless; Dawn soldier spam punished early over-investment in ages.
- Gold was the real bottleneck of long games: starting gold clusters are now
  8 mines, and the AI builds extra camps when gold/wood run short.
- Worker shares are damped by stockpile (no 6000 idle food).
- Hard vs. Normal is only slightly in Hard's favour.
- Gold mines hold 800 (was 400): at 400 most long games stalled with no gold
  and no winner. Measured over seeds 2-10, both seats, 30 min: 14 of 16
  games finish and Hard wins 10 of 14 against Normal.
