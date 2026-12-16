//! Repeatable simulation benchmark: milliseconds per tick with many units.
//!
//! `cargo run -p realms-sim --release --example bench -- [options]`
//!
//! Options:
//!   --units N[,N..]   total units per scenario (default 400,1000,2000)
//!   --size S          map side in tiles (default 96, the real skirmish size)
//!   --ticks T         ticks measured per scenario (default 400)
//!   --only NAME[,..]  run only these scenarios
//!   --seed X          map seed (default 7)
//!   --minutes M       length of the `ai` scenario (default 20)
//!   --budget MS       flag rows whose p99 exceeds this (default 50 = 20 Hz)
//!
//! Scenarios (all deterministic; fog of war is on, as in the real game):
//!   idle      two armies stand idle out of sight of each other
//!   march     both armies attack-move to the enemy start (path bursts, then a fight)
//!   battle    two armies start in contact and fight
//!   pathburst every unit is told to walk across the map in the same tick
//!   workers   workers gathering around the start resources
//!   ai        a full AI-vs-AI match (--ticks is ignored, see --minutes)
//!
//! The last column is the world's state hash after the run: an optimisation
//! that must not change behaviour keeps every hash identical.
//!
//! A normal game is capped at 200 population per player (400 units in total);
//! larger counts are a stress test for headroom and for scaling behaviour.

use std::time::Instant;

use realms_sim::mapgen;
use realms_sim::rng::Rng;
use realms_sim::world::World;
use realms_sim::{Command, EntityId, NodeKind, TilePos, UnitKind, Vec2};

struct Opts {
    units: Vec<usize>,
    size: i32,
    ticks: usize,
    only: Vec<String>,
    seed: u64,
    budget: f64,
    minutes: u64,
}

fn parse() -> Opts {
    let mut o = Opts {
        units: vec![400, 1000, 2000],
        size: mapgen::DEFAULT_SIZE,
        ticks: 400,
        only: Vec::new(),
        seed: 7,
        budget: 50.0,
        minutes: 20,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let v = args.next().unwrap_or_default();
        match a.as_str() {
            "--units" => o.units = v.split(',').filter_map(|s| s.parse().ok()).collect(),
            "--size" => o.size = v.parse().unwrap_or(o.size),
            "--ticks" => o.ticks = v.parse().unwrap_or(o.ticks),
            "--only" => o.only = v.split(',').map(str::to_owned).collect(),
            "--seed" => o.seed = v.parse().unwrap_or(o.seed),
            "--minutes" => o.minutes = v.parse().unwrap_or(o.minutes),
            "--budget" => o.budget = v.parse().unwrap_or(o.budget),
            _ => {
                eprintln!("unknown option {a}");
                std::process::exit(2);
            }
        }
    }
    o
}

const MIX: [UnitKind; 4] = [
    UnitKind::Soldier,
    UnitKind::Pikeman,
    UnitKind::Archer,
    UnitKind::Rider,
];

/// Spawns `n` units of `player` at random walkable tiles of the square
/// `[x0, x0+side) x [y0, y0+side)`. Returns their ids.
fn spawn_group(
    w: &mut World,
    rng: &mut Rng,
    player: u8,
    n: usize,
    (x0, y0, side): (i32, i32, i32),
    kinds: &[UnitKind],
) -> Vec<EntityId> {
    let mut ids = Vec::new();
    let mut tries = 0;
    while ids.len() < n && tries < n * 50 {
        tries += 1;
        let t = TilePos::new(rng.range(x0, x0 + side), rng.range(y0, y0 + side));
        if w.map.is_walkable(t) {
            let kind = kinds[ids.len() % kinds.len()];
            ids.push(w.spawn_unit(player, kind, t.center()));
        }
    }
    ids
}

/// Two armies of `n/2` in opposite halves of the map. `gap` is the distance
/// between the squares (small = already in contact).
fn two_armies(w: &mut World, rng: &mut Rng, n: usize, gap: i32) -> (Vec<EntityId>, Vec<EntityId>) {
    let size = w.map.width;
    // Squares sized for ~1 unit per 2 tiles so they do not need to be sorted out.
    let side = (((n / 2) as f32 * 2.0).sqrt().ceil() as i32 + 2).min(size / 2 - 2);
    let mid = size / 2;
    let a = spawn_group(
        w,
        rng,
        0,
        n / 2,
        (mid - gap / 2 - side, mid - side / 2, side),
        &MIX,
    );
    let b = spawn_group(
        w,
        rng,
        1,
        n / 2,
        (mid + gap / 2, mid - side / 2, side),
        &MIX,
    );
    (a, b)
}

#[derive(Default)]
struct Stats {
    ms: Vec<f64>,
}

impl Stats {
    fn run(&mut self, w: &mut World, ticks: usize) {
        for _ in 0..ticks {
            let t = Instant::now();
            w.step();
            self.ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    fn report(&mut self, name: &str, n: usize, w: &World, budget: f64) {
        let mut s = self.ms.clone();
        s.sort_by(|a, b| a.total_cmp(b));
        let at = |q: f64| s[((s.len() - 1) as f64 * q) as usize];
        let avg = s.iter().sum::<f64>() / s.len() as f64;
        let units = w
            .entities
            .values()
            .filter(|e| e.unit_kind().is_some())
            .count();
        let flag = if at(0.99) > budget {
            "  OVER BUDGET"
        } else {
            ""
        };
        println!(
            "{name:<10} {n:>5} {units:>6} {:>7} {avg:>9.3} {:>8.3} {:>8.3} {:>8.3}  {:016x}{flag}",
            w.entities.len(),
            at(0.5),
            at(0.99),
            s[s.len() - 1],
            w.state_hash(),
        );
    }
}

fn skirmish(o: &Opts) -> World {
    mapgen::skirmish(o.seed, o.size, ["Blue", "Red"])
}

fn scenario(name: &str, n: usize, o: &Opts) -> Option<(Stats, World)> {
    let mut rng = Rng::new(o.seed ^ n as u64);
    let mut w = skirmish(o);
    let mut st = Stats::default();
    let size = w.map.width;
    match name {
        "idle" => {
            // Armies parked in their own corners, far outside each other's sight.
            let side = (((n / 2) as f32 * 2.0).sqrt().ceil() as i32 + 2).min(size / 3);
            spawn_group(&mut w, &mut rng, 0, n / 2, (2, 2, side), &MIX);
            spawn_group(
                &mut w,
                &mut rng,
                1,
                n / 2,
                (size - 2 - side, size - 2 - side, side),
                &MIX,
            );
            // Let the crowd spread out before measuring.
            for _ in 0..100 {
                w.step();
            }
            st.run(&mut w, o.ticks);
        }
        "march" => {
            let (a, b) = two_armies(&mut w, &mut rng, n, size / 2);
            let to_b = Vec2::new(size as f32 - 20.0, size as f32 - 20.0);
            let to_a = Vec2::new(20.0, 20.0);
            let _ = w.issue(
                0,
                Command::AttackMove {
                    units: a,
                    target: to_b,
                },
            );
            let _ = w.issue(
                1,
                Command::AttackMove {
                    units: b,
                    target: to_a,
                },
            );
            st.run(&mut w, o.ticks);
        }
        "battle" => {
            let (a, b) = two_armies(&mut w, &mut rng, n, 2);
            let _ = w.issue(
                0,
                Command::AttackMove {
                    units: a,
                    target: Vec2::new(size as f32 - 20.0, size as f32 / 2.0),
                },
            );
            let _ = w.issue(
                1,
                Command::AttackMove {
                    units: b,
                    target: Vec2::new(20.0, size as f32 / 2.0),
                },
            );
            st.run(&mut w, o.ticks);
        }
        "pathburst" => {
            let ids = spawn_group(&mut w, &mut rng, 0, n, (2, 2, size / 3), &MIX);
            // Every unit gets the order in one tick: one path search per unit.
            let target = Vec2::new(size as f32 - 12.0, size as f32 - 12.0);
            let _ = w.issue(0, Command::Move { units: ids, target });
            st.run(&mut w, o.ticks);
        }
        "workers" => {
            let trees: Vec<EntityId> = w
                .entities
                .values()
                .filter(|e| e.node_kind() == Some(NodeKind::Tree))
                .map(|e| e.id)
                .collect();
            let mid = size / 2;
            let ids = spawn_group(
                &mut w,
                &mut rng,
                0,
                n,
                (mid - 12, mid - 12, 24),
                &[UnitKind::Worker],
            );
            // Send each worker to a different tree (round robin).
            for (i, id) in ids.iter().enumerate() {
                let _ = w.issue(
                    0,
                    Command::Gather {
                        units: vec![*id],
                        node: trees[i % trees.len()],
                    },
                );
            }
            st.run(&mut w, o.ticks);
        }
        _ => return None,
    }
    Some((st, w))
}

/// A whole match between two scripted opponents: the realistic load (population
/// is capped at 200 per player). Prints sim and AI cost per game minute.
fn ai_match(o: &Opts) {
    use realms_sim::ai::{AiController, Difficulty};
    let mut w = skirmish(o);
    let mut ais = [
        AiController::with_difficulty(0, Difficulty::default()),
        AiController::with_difficulty(1, Difficulty::default()),
    ];
    println!("ai-vs-ai match, {} minutes, seed {}", o.minutes, o.seed);
    println!(
        "{:>4} {:>6} {:>6} {:>10} {:>10} {:>10} {:>10}",
        "min", "units", "ents", "step avg", "step max", "ai avg", "ai max"
    );
    let per_min = 20 * 60;
    for minute in 1..=o.minutes {
        let (mut step, mut ai) = (Vec::new(), Vec::new());
        for _ in 0..per_min {
            let t = Instant::now();
            for a in &mut ais {
                a.update(&mut w);
            }
            ai.push(t.elapsed().as_secs_f64() * 1000.0);
            let t = Instant::now();
            w.step();
            step.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        let avg = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        let max = |v: &[f64]| v.iter().cloned().fold(0.0, f64::max);
        let units = w
            .entities
            .values()
            .filter(|e| e.unit_kind().is_some())
            .count();
        println!(
            "{minute:>4} {units:>6} {:>6} {:>10.3} {:>10.3} {:>10.3} {:>10.3}",
            w.entities.len(),
            avg(&step),
            max(&step),
            avg(&ai),
            max(&ai)
        );
        if w.winner.is_some() {
            break;
        }
    }
}

fn main() {
    let o = parse();
    if o.only.iter().any(|s| s == "ai") {
        ai_match(&o);
        return;
    }
    println!(
        "map {0}x{0}, {1} ticks measured per row, budget {2} ms/tick (20 Hz = 50 ms)",
        o.size, o.ticks, o.budget
    );
    println!(
        "{:<10} {:>5} {:>6} {:>7} {:>9} {:>8} {:>8} {:>8}  {:<16}",
        "scenario", "N", "units", "ents", "avg ms", "p50", "p99", "max", "state hash"
    );
    for name in ["idle", "march", "battle", "pathburst", "workers"] {
        if !o.only.is_empty() && !o.only.iter().any(|s| s == name) {
            continue;
        }
        for &n in &o.units {
            if let Some((mut st, w)) = scenario(name, n, &o) {
                st.report(name, n, &w, o.budget);
            }
        }
    }
}
