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
| 2026-12-15 | Graphics: top-down 3/4 view with procedural sprites painted in code at startup (`client/src/art.rs`): supersampled, lit, packed in one atlas; terrain baked to a texture with shorelines. No external assets for now; real hand-made sprites can replace atlas entries later. |

> Decisions from the earlier planning chat (outside this repository) have not
> been captured yet. Add them here when available and reconcile the code.

## Current scope (v0.1)

**Map:** 96×96 tiles, grass and water; trees, berry bushes, gold and stone
mines as single-tile resource nodes. Players start in opposite corners with a
Town Hall and 3 workers. Starting stock: 200 food, 200 wood, 100 gold, 200 stone.

**Resources:** food, wood, gold, stone. Workers carry 10 units and drop them
off at the nearest suitable building.

**Units**

| Unit | HP | Attack (vs bldg) | Range | Speed | Cost | Train |
|---|---|---|---|---|---|---|
| Worker | 25 | 3 (1) | 1 | 1.8 | 50F | 8 s |
| Soldier | 50 | 7 (4) | 1 | 1.6 | 60F 20G | 10 s |
| Archer | 30 | 5 (1) | 4 | 1.7 | 25W 45G | 12 s |

**Buildings**

| Building | Size | HP | Cost | Role |
|---|---|---|---|---|
| Town Hall | 3×3 | 1500 | 275W 100S | Drop-off all, trains Workers, +5 pop |
| House | 2×2 | 400 | 25W | +5 pop |
| Farm | 2×2 | 200 | 60W | 300 food, worked by one worker |
| Mill | 2×2 | 500 | 100W | Food drop-off |
| Lumber Camp | 2×2 | 500 | 100W | Wood drop-off |
| Mining Camp | 2×2 | 500 | 100W | Gold/stone drop-off |
| Barracks | 3×3 | 900 | 175W | Trains Soldiers and Archers |

Population cap 200. Authoritative numbers: `crates/sim/src/data.rs` (keep this
table in sync when they change).

**Victory:** a player is defeated when they own no units and no buildings.

**AI:** balances workers across resources, builds houses before being housed,
farms when wild food runs out, drop-off camps near wood and gold, up to two
barracks, attack-moves at the enemy Town Hall in waves starting at 5 units and
growing by 2. It plays under fog: it only uses explored resources and ground,
and targets enemies it has seen (or the mirrored corner when it has seen none).

## Known limitations

- Fog of war is radius-only: no line of sight blocked by terrain or forests.
- Units chasing a target keep chasing it after it leaves their sight.
- The AI only scouts by guessing the mirrored map corner; it has no dedicated scouts.
- Collision is soft only: units never block each other's paths, so a dense column squeezes through chokepoints by pushing; group moves use a simple spread-out formation, not true formations.
- No armor or damage bonuses; combat is plain HP minus attack.
- Stone has no use yet besides the Town Hall.
- Only one map type and one AI difficulty.
- Client input has only been smoke-tested in spectate mode, not by hand.

## Roadmap

1. ~~Fog of war~~ (done); line of sight blocked by forests/hills
2. ~~Unit collision / separation~~ (done); formations and better group movement
3. Tech tiers ("eras") and upgrades at a research building
4. More units (cavalry, siege) with armor and attack bonuses
5. Walls, towers, garrisoning (gives stone a purpose)
6. Richer animation (attack poses, death), particles, sound
7. Save/load and replays (sim is already deterministic)
8. Lockstep multiplayer

## Open questions

- Which features from the earlier planning chat take priority?
- Keep procedural art or move to hand-made/commissioned sprites later?
- Isometric view or stay top-down 3/4?
