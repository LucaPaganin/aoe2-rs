# Performance

How the game is measured, what the numbers were on the first measurement
(2026-12-16) and what is worth fixing. Read this before touching the hot paths
listed below, and re-run the benchmark after changing them.

Machine for all numbers: 4-core Xeon @ 2.1 GHz (cloud container), release
build, 96x96 map, fog of war on. Absolute values will differ elsewhere; compare
before/after on the same machine.

## Budgets

- Sim: 20 ticks per second, so **50 ms per tick** is the hard limit; at 4x game
  speed the client runs 4 ticks per frame, so the practical budget is
  16 ms / 4 = **4 ms per tick** to hold 60 fps at the top speed.
- Population is capped at 200 per player: a real game has at most ~400 units.
  Larger counts are headroom (bigger caps, mass-unit modes, modding).

## How to measure

Simulation (headless, deterministic, no window):

```sh
cargo run -p realms-sim --release --example bench -- --units 400,1000,2000
cargo run -p realms-sim --release --example bench -- --only ai --minutes 25   # real match
```

Scenarios: `idle` (armies parked, nobody in sight), `march` (attack-move across
the map, then a fight), `battle` (armies in contact), `pathburst` (every unit
ordered across the map in one tick), `workers` (workers gathering trees), `ai`
(full AI-vs-AI match). The last column is the world's `state_hash` after the
run: **an optimisation that must not change behaviour leaves every hash
unchanged**, so compare it before/after. A row is flagged when its p99 exceeds
the budget (`--budget`).

Client (window or browser), CPU time per section of the frame:

```sh
cargo run --release -p realms-client -- 7 --spectate --mute --perf --zoom 0.5 --stress 500
# browser: .../?seed=7&spectate&mute&perf&zoom=0.5&stress=500   (console, one line per 120 frames)
```

`--stress N` puts N soldiers per side fighting in the middle (reveals the map).
`--perf` prints fps and the average ms per section (update, anim, fx, fog,
terrain, entities, ui, present) and the number of entities drawn. Times are the
CPU side only: `present` is time inside `next_frame` (swap, vsync, driver) and
under Xvfb/SwiftShader it measures software rasterisation, not a real GPU.

Profiler for the sim: `CARGO_PROFILE_RELEASE_DEBUG=1 cargo build --release -p
realms-sim --example bench`, then `valgrind --tool=callgrind` on the example and
`callgrind_annotate --inclusive=yes`.

## Baseline, simulation (ms per tick)

| scenario  | N=400 avg / p99 | N=1000 avg / p99 | N=2000 avg / p99 |
|-----------|-----------------|------------------|------------------|
| idle      | 2.0 / 2.9       | 9.3 / 16.2       | 34.7 / 46.8      |
| march     | 2.2 / 3.9       | 9.6 / 12.0       | 34.2 / 43.2      |
| battle    | 1.2 / 2.8       | 3.9 / 7.6        | 20.4 / 34.3      |
| pathburst | 0.7 / 1.7       | 1.4 / 4.1        | 2.7 / 5.8        |
| workers   | 1.1 / 2.6       | 3.1 / 7.1        | 7.4 / 17.7       |

After the spatial grid for enemy search (finding 1; same state hashes):

| scenario  | N=400 avg / p99 | N=1000 avg / p99 | N=2000 avg / p99 |
|-----------|-----------------|------------------|------------------|
| idle      | 0.6 / 1.6       | 1.2 / 3.7        | 2.4 / 6.5        |
| march     | 0.7 / 1.8       | 1.4 / 2.9        | 2.8 / 6.1        |
| battle    | 1.1 / 3.5       | 1.4 / 3.0        | 2.9 / 6.6        |
| pathburst | 0.7 / 1.8       | 1.9 / 4.6        | 2.8 / 8.2        |
| workers   | 1.4 / 3.4       | 4.5 / 10.8       | 9.5 / 27.5       |

Cost is now close to linear in unit count; what is left at the top end is path
search (pathburst, workers).

Worst single tick (before): 20-30 ms (march/pathburst at 400) up to 100-130 ms (2000
units), and 130 / 290 / 675 ms for 400 / 1000 / 2000 workers sent to trees.

Real AI-vs-AI matches (seed 7, 25 minutes): 0.1-0.4 ms per tick, worst tick
under 4 ms, AI decision code under 0.01 ms. The game as shipped is nowhere near
the budget; the cost is quadratic in unit count and only bites above ~1000.

## Baseline, client

- Draw calls: 8-16 per frame, 2.5k-18k vertices per frame from 400 to 2000
  units. The single atlas and batching work; draw submission is not a problem
  (entities section 0.2 ms at 400 entities, 2 ms at ~1900).
- Constant cost: the fog layer rebuild takes 1.1 ms per frame natively and
  1.5 ms in the browser, every frame, whatever happens (O(map area)).
- The browser build runs the CPU parts at 1.0-1.5x the native time. GPU time
  could not be measured in the container.
- Start-up: building the procedural art takes 1.6 s on the main thread.

## Findings, in order of impact

1. **Enemy search was O(entities) per unit per tick** (`find_enemy_near_filtered`
   in `world.rs`): every idle or attack-moving soldier scanned the whole entity
   map each tick, 93 % of the tick with 1000 idle soldiers. **Fixed** with
   `grid.rs`, a per-tick spatial snapshot (own units are skipped without a
   lookup); answers are identical to the full scan (unit test
   `enemy_search_matches_a_full_scan`, and every bench hash is unchanged).
   2000 idle units: 34.7 -> 2.4 ms per tick. Other full scans of the same kind
   remain but only for few callers (`building_defense` per tower, node lookups
   for gatherers).
2. **A\* spikes.** One search allocates three map-sized vectors and an unreachable
   goal (a tree inside a forest) floods up to `MAX_EXPANSIONS = 30000` nodes,
   which is more than the whole 96x96 map. 2000 simultaneous orders cost 100 ms
   in one tick; 2000 gatherers heading for trees, 675 ms. Fixes: reuse scratch
   buffers (generation stamps instead of clearing), cap expansions near the map
   size, cache "unreachable" per goal for a few ticks, and a per-tick budget of
   path searches (queued orders wait a tick: a behaviour change, needs a
   decision).
3. **Fog layer rebuild per frame** (`FogLayer::update`): redo only when vision or
   the fade changed, do the blur in integers on the raw bytes. Scales with map
   area (4x cost on a 192x192 map).
4. Smaller: `selection.contains` inside the draw loops is O(visible x selected);
   the minimap refresh walks the whole map every 10 frames; vision rebuild is 4-5 %
   of a tick; `BTreeMap` remove/insert of the big `Entity` per tick; art
   generation blocks start-up for 1.6 s; release profile has no LTO (about
   5-15 % on the sim, measured with `lto = "fat"`, `codegen-units = 1`).
5. Memory/limits: terrain texture is 96x24 = 2304 px square (21 MB) and the
   atlas 2048 px square; fine for 4096-px GPUs, not for older 2048-px mobile
   ones, and a 192x192 map would need 4608 px.
