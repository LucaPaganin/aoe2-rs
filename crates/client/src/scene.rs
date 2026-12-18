//! Fixed showcase scenes for the automatic playtester (`--scene gallery`,
//! docs/playtester.md). A scene is an ordinary `World` built with the same
//! spawn calls the map generator uses, so it renders exactly like a game; the
//! only extra is `pins`, which holds a unit's facing so every view can be
//! looked at without walking the unit around.

use realms_sim::map::Map;
use realms_sim::math::{TilePos, Vec2};
use realms_sim::world::World;
use realms_sim::{BuildingKind, EntityId, NodeKind, Stock, UnitKind};

/// Map size of the gallery and the `look` targets of its sections (tiles).
/// Kept in sync with `tools/playtest/run.mjs`.
pub const WIDTH: i32 = 38;
pub const HEIGHT: i32 = 68;

const UNITS: [UnitKind; 6] = [
    UnitKind::Worker,
    UnitKind::Soldier,
    UnitKind::Pikeman,
    UnitKind::Archer,
    UnitKind::Rider,
    UnitKind::Ram,
];

const BUILDINGS: [BuildingKind; 11] = [
    BuildingKind::TownHall,
    BuildingKind::House,
    BuildingKind::Barracks,
    BuildingKind::LumberCamp,
    BuildingKind::Mill,
    BuildingKind::MiningCamp,
    BuildingKind::Farm,
    BuildingKind::Smithy,
    BuildingKind::Stable,
    BuildingKind::SiegeWorkshop,
    BuildingKind::Tower,
];

/// Every unit kind in the eight facings (south, then clockwise on screen),
/// one row per kind, for each team in its own band: y 3..12 and y 17..26.
/// Then every building for both teams (y 31..53) and every resource node
/// (y 56..65). Returns the world and the facing to hold for each unit.
pub fn gallery() -> (World, Vec<(EntityId, u8)>) {
    let mut world = World::new(
        Map::new(WIDTH, HEIGHT),
        &["Blue", "Red"],
        Stock::new(200, 200, 100, 200),
    );
    world.set_fog(false);
    let mut pins = Vec::new();

    for team in 0..2u8 {
        let top = 3.0 + 14.0 * team as f32;
        for (row, kind) in UNITS.into_iter().enumerate() {
            for dir in 0..8u8 {
                let pos = Vec2::new(4.0 + 4.0 * (dir as f32) * 0.8, top + 1.8 * row as f32);
                pins.push((world.spawn_unit(team, kind, pos), dir));
            }
        }
    }

    for team in 0..2u8 {
        let mut x = 2;
        let mut y = 31 + 12 * team as i32;
        for kind in BUILDINGS {
            let size = kind.stats().size;
            if x + size > WIDTH - 1 {
                x = 2;
                y += 5;
            }
            world.spawn_building(team, kind, TilePos::new(x, y), true);
            x += size + 2;
        }
    }

    const NODES: [NodeKind; 4] = [
        NodeKind::Tree,
        NodeKind::Berries,
        NodeKind::GoldMine,
        NodeKind::StoneMine,
    ];
    for (row, kind) in NODES.into_iter().enumerate() {
        for i in 0..10 {
            world.spawn_node(kind, TilePos::new(3 + 3 * i, 56 + 3 * row as i32));
        }
    }
    (world, pins)
}

/// Two lines of archers 3.5 tiles apart (range 4): they shoot each other as soon as the world runs,
/// so the shot strips and the arrows in flight can be looked at (`--scene duel`).
pub fn duel() -> World {
    let mut world = World::new(
        Map::new(24, 20),
        &["Blue", "Red"],
        Stock::new(200, 200, 100, 200),
    );
    world.set_fog(false);
    for i in 0..4 {
        let y = 6.0 + 2.0 * i as f32;
        world.spawn_unit(0, UnitKind::Archer, Vec2::new(8.0, y));
        world.spawn_unit(1, UnitKind::Archer, Vec2::new(11.5, y + 0.4));
    }
    world
}

/// Two lines of riders (knights, the last pair scouts) 7 tiles apart: they gallop into each other and fight (`--scene joust`).
pub fn joust() -> World {
    let mut world = World::new(
        Map::new(26, 20),
        &["Blue", "Red"],
        Stock::new(200, 200, 100, 200),
    );
    world.set_fog(false);
    for i in 0..3 {
        let y = 6.0 + 2.5 * i as f32;
        // the last pair are scouts, to compare the two horses
        let kind = if i == 2 {
            UnitKind::Scout
        } else {
            UnitKind::Rider
        };
        world.spawn_unit(0, kind, Vec2::new(6.0, y));
        world.spawn_unit(1, kind, Vec2::new(13.0, y + 0.4));
    }
    // two rams against a house, to see the swing and the collapse
    for y in [14.0f32, 16.5] {
        world.spawn_unit(0, UnitKind::Ram, Vec2::new(6.0, y));
    }
    let _ = world.spawn_building(1, BuildingKind::House, TilePos::new(14, 14), true);
    world
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_holds_every_kind_and_fits_the_map() {
        let (world, pins) = gallery();
        // 6 kinds x 8 facings x 2 teams.
        assert_eq!(pins.len(), 96);
        let buildings = world
            .entities
            .values()
            .filter(|e| e.building_kind().is_some())
            .count();
        assert_eq!(buildings, BUILDINGS.len() * 2, "a building did not fit");
        let nodes = world
            .entities
            .values()
            .filter(|e| e.node_kind().is_some())
            .count();
        assert_eq!(nodes, 40);
        assert!(world
            .entities
            .values()
            .all(|e| e.pos.x < WIDTH as f32 && e.pos.y < HEIGHT as f32));
    }
}
