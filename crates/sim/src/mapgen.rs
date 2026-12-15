//! Procedural skirmish map: two players in opposite corners, lakes, forests,
//! and a fair set of resources near each start.

use crate::data::{BuildingKind, NodeKind, Stock, UnitKind};
use crate::map::{Map, Terrain};
use crate::math::{TilePos, Vec2};
use crate::rng::Rng;
use crate::world::World;

pub const DEFAULT_SIZE: i32 = 96;
pub const START_STOCK: Stock = Stock::new(200, 200, 100, 200);

fn dist(a: TilePos, b: TilePos) -> f32 {
    (((a.x - b.x).pow(2) + (a.y - b.y).pow(2)) as f32).sqrt()
}

/// Fills a rough disc with `f`, skipping tiles close to any start position.
fn blob(rng: &mut Rng, center: TilePos, radius: i32, density: f32, mut f: impl FnMut(TilePos)) {
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let jitter = rng.f32() * 1.5;
            if ((dx * dx + dy * dy) as f32).sqrt() + jitter <= radius as f32 + 0.5
                && rng.chance(density)
            {
                f(TilePos::new(center.x + dx, center.y + dy));
            }
        }
    }
}

/// Places a cluster of `count` nodes around `center` using a random walk.
fn cluster(world: &mut World, rng: &mut Rng, kind: NodeKind, center: TilePos, count: usize) {
    let mut placed = 0;
    let mut cur = center;
    let mut tries = 0;
    while placed < count && tries < count * 30 {
        tries += 1;
        if world.spawn_node(kind, cur).is_some() {
            placed += 1;
        }
        cur = TilePos::new(cur.x + rng.range(-1, 2), cur.y + rng.range(-1, 2));
        if dist(cur, center) > 3.0 {
            cur = center;
        }
    }
}

/// A point at roughly `distance` tiles from `from`, in a random direction.
fn around(rng: &mut Rng, from: TilePos, distance: f32) -> TilePos {
    let a = rng.f32() * std::f32::consts::TAU;
    TilePos::new(
        from.x + (a.cos() * distance).round() as i32,
        from.y + (a.sin() * distance).round() as i32,
    )
}

/// Builds a 1v1 skirmish world. Player 0 starts top-left, player 1 bottom-right.
pub fn skirmish(seed: u64, size: i32, names: [&str; 2]) -> World {
    let mut rng = Rng::new(seed);
    let map = Map::new(size, size);
    let mut world = World::new(map, &names, START_STOCK);

    // Town hall top-left tiles and the centers players spawn around.
    let th_tiles = [TilePos::new(14, 14), TilePos::new(size - 17, size - 17)];
    let centers: Vec<TilePos> = th_tiles
        .iter()
        .map(|t| TilePos::new(t.x + 1, t.y + 1))
        .collect();
    let far_from_starts = |t: TilePos, r: f32| centers.iter().all(|&c| dist(t, c) > r);

    // Lakes.
    for _ in 0..4 {
        let c = TilePos::new(rng.range(8, size - 8), rng.range(8, size - 8));
        if !far_from_starts(c, 22.0) {
            continue;
        }
        let r = rng.range(3, 7);
        let mut tiles = Vec::new();
        blob(&mut rng, c, r, 1.0, |t| tiles.push(t));
        for t in tiles {
            world.map.set_terrain(t, Terrain::Water);
        }
    }

    // Town halls first so nothing spawns on them.
    for (p, &t) in th_tiles.iter().enumerate() {
        world.spawn_building(p as u8, BuildingKind::TownHall, t, true);
    }

    // Guaranteed start resources, mirrored in kind and amount for fairness.
    for &c in &centers {
        let forest_at = around(&mut rng, c, 9.0);
        let mut trees = Vec::new();
        blob(&mut rng, forest_at, 4, 0.85, |t| trees.push(t));
        for t in trees {
            if dist(t, c) > 6.0 {
                world.spawn_node(NodeKind::Tree, t);
            }
        }
        let berries = around(&mut rng, c, 6.0);
        cluster(&mut world, &mut rng, NodeKind::Berries, berries, 6);
        let gold = around(&mut rng, c, 9.0);
        cluster(&mut world, &mut rng, NodeKind::GoldMine, gold, 5);
        let stone = around(&mut rng, c, 10.0);
        cluster(&mut world, &mut rng, NodeKind::StoneMine, stone, 4);
    }

    // Scattered forests and contested mines in the open.
    for _ in 0..18 {
        let c = TilePos::new(rng.range(2, size - 2), rng.range(2, size - 2));
        if !far_from_starts(c, 14.0) {
            continue;
        }
        let r = rng.range(2, 6);
        let mut trees = Vec::new();
        blob(&mut rng, c, r, 0.8, |t| trees.push(t));
        for t in trees {
            if far_from_starts(t, 10.0) {
                world.spawn_node(NodeKind::Tree, t);
            }
        }
    }
    for kind in [
        NodeKind::GoldMine,
        NodeKind::GoldMine,
        NodeKind::StoneMine,
        NodeKind::Berries,
    ] {
        for _ in 0..20 {
            let c = TilePos::new(rng.range(6, size - 6), rng.range(6, size - 6));
            if far_from_starts(c, 20.0) && world.map.is_walkable(c) {
                cluster(&mut world, &mut rng, kind, c, 4);
                break;
            }
        }
    }

    // Starting workers.
    for (p, &c) in centers.iter().enumerate() {
        for i in 0..3 {
            let want = TilePos::new(c.x - 1 + i, c.y + 2);
            if let Some(t) = world.map.nearest_walkable(want, 6) {
                world.spawn_unit(p as u8, UnitKind::Worker, t.center());
            }
        }
    }

    world.update_vision();
    world
}

/// Convenience: center of a player's first town hall, if any.
pub fn home_of(world: &World, player: u8) -> Option<Vec2> {
    world
        .entities
        .values()
        .find(|e| e.owner == Some(player) && e.building_kind() == Some(BuildingKind::TownHall))
        .map(|e| e.pos)
}
