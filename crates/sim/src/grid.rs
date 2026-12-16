//! Coarse spatial index of units and buildings, used to answer "who is near
//! here?" without scanning every entity.
//!
//! The index is a snapshot rebuilt at the start of every tick, so it holds the
//! cell of each unit as of the tick start. A unit moves less than
//! [`MARGIN`] tiles during a tick, so queries widen their window by that much
//! and then test the *current* positions: the answer is exactly what a scan of
//! all entities would give. Entities that appear in the middle of a tick (a
//! freshly trained unit, units leaving a building) are kept in `fresh` and
//! always checked. Resource nodes are not indexed (they have no owner, so they
//! are never enemies).
//!
//! The grid is derived data: it is not part of the state hash and not saved.

use std::collections::BTreeMap;

use crate::math::Vec2;
use crate::world::{Entity, PlayerId};
use crate::EntityId;

/// Cell side in tiles: a few sight radii of the shortest-sighted units, so a
/// typical query touches a handful of cells.
const CELL: f32 = 4.0;
/// Upper bound on how far an entity can have moved since the snapshot.
const MARGIN: f32 = 1.0;

#[derive(Clone, Debug, Default)]
pub struct SpatialGrid {
    cols: i32,
    rows: i32,
    /// Entity and owner per cell, so a query can skip own units without
    /// looking them up.
    cells: Vec<Vec<(EntityId, PlayerId)>>,
    /// Entities added after the last rebuild.
    fresh: Vec<EntityId>,
}

impl SpatialGrid {
    pub fn new(map_w: i32, map_h: i32) -> Self {
        let cols = (map_w as f32 / CELL).ceil() as i32 + 1;
        let rows = (map_h as f32 / CELL).ceil() as i32 + 1;
        Self {
            cols,
            rows,
            cells: vec![Vec::new(); (cols * rows) as usize],
            fresh: Vec::new(),
        }
    }

    fn col(&self, x: f32) -> i32 {
        ((x / CELL).floor() as i32).clamp(0, self.cols - 1)
    }

    fn row(&self, y: f32) -> i32 {
        ((y / CELL).floor() as i32).clamp(0, self.rows - 1)
    }

    /// Re-indexes every unit and building. Ids are added in ascending order, so
    /// the content of a cell is deterministic.
    pub fn rebuild(&mut self, entities: &BTreeMap<EntityId, Entity>) {
        for c in &mut self.cells {
            c.clear();
        }
        self.fresh.clear();
        for e in entities.values() {
            // Only owned entities can be anybody's enemy.
            let Some(owner) = e.owner else { continue };
            if e.unit_kind().is_some() {
                let i = self.row(e.pos.y) * self.cols + self.col(e.pos.x);
                self.cells[i as usize].push((e.id, owner));
            } else if e.building_kind().is_some() {
                let r = e.rect;
                for row in self.row(r.y as f32)..=self.row((r.y + r.h) as f32) {
                    for col in self.col(r.x as f32)..=self.col((r.x + r.w) as f32) {
                        self.cells[(row * self.cols + col) as usize].push((e.id, owner));
                    }
                }
            }
        }
    }

    /// Records an entity that entered the world after the last rebuild.
    pub fn note_new(&mut self, id: EntityId) {
        self.fresh.push(id);
    }

    /// Calls `f` for every id that may be an enemy of `me` within `radius` of
    /// `pos` (a superset; the caller tests exact distances). Entities of `me`
    /// are skipped. An id may repeat.
    pub fn for_each_enemy_near(
        &self,
        me: PlayerId,
        pos: Vec2,
        radius: f32,
        mut f: impl FnMut(EntityId),
    ) {
        let reach = radius + MARGIN;
        let (c0, c1) = (self.col(pos.x - reach), self.col(pos.x + reach));
        let (r0, r1) = (self.row(pos.y - reach), self.row(pos.y + reach));
        for row in r0..=r1 {
            for col in c0..=c1 {
                for &(id, owner) in &self.cells[(row * self.cols + col) as usize] {
                    if owner != me {
                        f(id);
                    }
                }
            }
        }
        for &id in &self.fresh {
            f(id);
        }
    }
}
