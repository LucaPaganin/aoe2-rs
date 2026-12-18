//! Tile grid: terrain plus an occupancy layer for buildings and resource nodes.

use crate::math::{Rect, TilePos};
use crate::EntityId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Grass,
    Water,
}

#[derive(Clone, Debug)]
pub struct Map {
    pub width: i32,
    pub height: i32,
    terrain: Vec<Terrain>,
    occupant: Vec<Option<EntityId>>,
    /// Occupied tiles that units may still walk over (farms).
    passable: Vec<bool>,
}

impl Map {
    pub fn new(width: i32, height: i32) -> Self {
        let n = (width * height) as usize;
        Self {
            width,
            height,
            terrain: vec![Terrain::Grass; n],
            occupant: vec![None; n],
            passable: vec![false; n],
        }
    }

    pub fn in_bounds(&self, t: TilePos) -> bool {
        t.x >= 0 && t.y >= 0 && t.x < self.width && t.y < self.height
    }

    fn idx(&self, t: TilePos) -> usize {
        (t.y * self.width + t.x) as usize
    }

    pub fn terrain(&self, t: TilePos) -> Terrain {
        if self.in_bounds(t) {
            self.terrain[self.idx(t)]
        } else {
            Terrain::Water
        }
    }

    pub fn set_terrain(&mut self, t: TilePos, terrain: Terrain) {
        if self.in_bounds(t) {
            let i = self.idx(t);
            self.terrain[i] = terrain;
        }
    }

    pub fn occupant(&self, t: TilePos) -> Option<EntityId> {
        if self.in_bounds(t) {
            self.occupant[self.idx(t)]
        } else {
            None
        }
    }

    /// Units can stand on this tile: grass that is empty or walk-through
    /// (a farm).
    pub fn is_walkable(&self, t: TilePos) -> bool {
        self.in_bounds(t)
            && self.terrain(t) == Terrain::Grass
            && (self.occupant(t).is_none() || self.passable[self.idx(t)])
    }

    /// Grass with nothing built on it, walk-through objects included.
    pub fn is_free(&self, t: TilePos) -> bool {
        self.in_bounds(t) && self.terrain(t) == Terrain::Grass && self.occupant(t).is_none()
    }

    /// Every tile of `r` is free (a building could be placed there).
    pub fn is_area_free(&self, r: Rect) -> bool {
        r.tiles().all(|t| self.is_free(t))
    }

    /// Marks `r` as taken by `id` (or free again with `None`). With
    /// `passable`, units can still walk over the tiles, but nothing else can
    /// be built there.
    pub fn occupy_with(&mut self, r: Rect, id: Option<EntityId>, passable: bool) {
        for t in r.tiles() {
            if self.in_bounds(t) {
                let i = self.idx(t);
                self.occupant[i] = id;
                self.passable[i] = id.is_some() && passable;
            }
        }
    }

    pub fn occupy(&mut self, r: Rect, id: Option<EntityId>) {
        self.occupy_with(r, id, false);
    }

    /// Closest walkable tile to `from` (ring search), within `max_radius`.
    pub fn nearest_walkable(&self, from: TilePos, max_radius: i32) -> Option<TilePos> {
        if self.is_walkable(from) {
            return Some(from);
        }
        for r in 1..=max_radius {
            let mut best: Option<(i32, TilePos)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let t = TilePos::new(from.x + dx, from.y + dy);
                    if self.is_walkable(t) {
                        let d = dx * dx + dy * dy;
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, t));
                        }
                    }
                }
            }
            if let Some((_, t)) = best {
                return Some(t);
            }
        }
        None
    }
}
