//! Runs two AI players against each other headlessly.

use realms_sim::ai::AiController;
use realms_sim::mapgen;
use realms_sim::world::TICKS_PER_SECOND;
use realms_sim::{BuildingKind, UnitKind};

#[test]
fn ai_vs_ai_develops_economy_and_army() {
    for seed in [1, 7, 42] {
        let mut world = mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, ["Blue", "Red"]);
        let mut ais = [AiController::new(0), AiController::new(1)];
        let mut max_workers = [0usize; 2];
        let mut had_barracks = [false; 2];
        let mut max_army = [0usize; 2];

        for _ in 0..(TICKS_PER_SECOND * 60 * 12) {
            for ai in &mut ais {
                ai.update(&mut world);
            }
            world.step();
            if world.tick.is_multiple_of(TICKS_PER_SECOND as u64) {
                for p in 0..2u8 {
                    let units = |k: UnitKind| {
                        world
                            .entities
                            .values()
                            .filter(|e| e.owner == Some(p) && e.unit_kind() == Some(k))
                            .count()
                    };
                    let i = p as usize;
                    max_workers[i] = max_workers[i].max(units(UnitKind::Worker));
                    max_army[i] = max_army[i].max(
                        UnitKind::ALL
                            .iter()
                            .filter(|k| k.is_military())
                            .map(|&k| units(k))
                            .sum::<usize>(),
                    );
                    had_barracks[i] |= world.entities.values().any(|e| {
                        e.owner == Some(p)
                            && e.building_kind() == Some(BuildingKind::Barracks)
                            && e.is_complete()
                    });
                }
            }
            if world.winner.is_some() {
                break;
            }
        }

        for p in 0..2 {
            assert!(
                max_workers[p] >= 12,
                "seed {seed} player {p}: only {} workers",
                max_workers[p]
            );
            assert!(had_barracks[p], "seed {seed} player {p}: no barracks");
            assert!(
                max_army[p] >= 3,
                "seed {seed} player {p}: army peaked at {}",
                max_army[p]
            );
        }
        println!(
            "seed {seed}: workers {max_workers:?} army {max_army:?} winner {:?} at {:.0}s",
            world.winner,
            world.elapsed_seconds()
        );
    }
}

#[test]
fn simulation_is_deterministic() {
    let run = || {
        let mut world = mapgen::skirmish(3, mapgen::DEFAULT_SIZE, ["Blue", "Red"]);
        let mut ais = [AiController::new(0), AiController::new(1)];
        for _ in 0..(TICKS_PER_SECOND * 120) {
            for ai in &mut ais {
                ai.update(&mut world);
            }
            world.step();
        }
        world
            .entities
            .values()
            .map(|e| {
                (
                    e.id.0,
                    (e.pos.x * 1000.0) as i64,
                    (e.pos.y * 1000.0) as i64,
                    e.hp as i64,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}
