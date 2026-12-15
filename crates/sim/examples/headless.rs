//! Runs an AI-vs-AI match without graphics and prints a status line per minute.
//!
//! `cargo run -p realms-sim --release --example headless -- [seed] [minutes] [easy|normal|hard] [easy|normal|hard]`

use realms_sim::ai::{AiController, Difficulty};
use realms_sim::mapgen;
use realms_sim::world::TICKS_PER_SECOND;
use realms_sim::{BuildingKind, UnitKind};

fn main() {
    let mut args = std::env::args().skip(1);
    let seed: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(1);
    let minutes: u32 = args.next().and_then(|s| s.parse().ok()).unwrap_or(20);

    // Optional difficulties for the two players, e.g. `... 42 20 hard easy`.
    let diff = |a: Option<String>| a.and_then(|s| Difficulty::parse(&s)).unwrap_or_default();
    let (d0, d1) = (diff(args.next()), diff(args.next()));
    let mut world = mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, ["Blue", "Red"]);
    let mut ais = [
        AiController::with_difficulty(0, d0),
        AiController::with_difficulty(1, d1),
    ];
    for _ in 0..TICKS_PER_SECOND * 60 * minutes {
        for ai in &mut ais {
            ai.update(&mut world);
        }
        world.step();
        if world.tick.is_multiple_of(TICKS_PER_SECOND as u64 * 60) {
            println!("--- minute {}", world.tick / (TICKS_PER_SECOND as u64 * 60));
            for p in &world.players {
                let count_u = |k: UnitKind| {
                    world
                        .entities
                        .values()
                        .filter(|e| e.owner == Some(p.id) && e.unit_kind() == Some(k))
                        .count()
                };
                let count_b = |k: BuildingKind| {
                    world
                        .entities
                        .values()
                        .filter(|e| e.owner == Some(p.id) && e.building_kind() == Some(k))
                        .count()
                };
                println!(
                    "{:>5}: {:<5} F{:>5} W{:>5} G{:>5} S{:>5} | pop {:>3}/{:<3} | wrk {:>2} sol {:>2} pik {:>2} arc {:>2} rid {:>2} ram {:>2} | techs {:>2} | TH {} H {} B {} camps {}",
                    p.name, p.age.name(), p.stock.food, p.stock.wood, p.stock.gold, p.stock.stone,
                    world.pop_used(p.id), world.pop_cap(p.id),
                    count_u(UnitKind::Worker), count_u(UnitKind::Soldier), count_u(UnitKind::Pikeman), count_u(UnitKind::Archer),
                    count_u(UnitKind::Rider), count_u(UnitKind::Ram), p.techs.len(),
                    count_b(BuildingKind::TownHall), count_b(BuildingKind::House), count_b(BuildingKind::Barracks),
                    count_b(BuildingKind::LumberCamp) + count_b(BuildingKind::MiningCamp) + count_b(BuildingKind::Mill),
                );
            }
        }
        if let Some(w) = world.winner {
            println!(
                "{} wins after {:.0}s",
                world.players[w as usize].name,
                world.elapsed_seconds()
            );
            break;
        }
    }
}
