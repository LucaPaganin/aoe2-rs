//! Fog of war: per-player visibility, exploration and remembered structures.
//!
//! Visibility is recomputed every few ticks from the sight radius of each
//! entity a player owns. A tile is *visible* while something sees it and
//! *explored* once it has been seen at least once. Buildings and resource
//! nodes the player has seen are remembered as *ghosts* (a snapshot of the
//! entity as it was last seen) until the spot is observed again.
//!
//! Dense forest blocks line of sight: a tile behind it stays hidden unless
//! another entity sees it from a clearer angle. Standing at the edge of a
//! forest you see its first row of trees but not beyond.

use std::collections::BTreeMap;

use crate::math::{Rect, TilePos, Vec2};
use crate::world::Entity;
use crate::EntityId;

#[derive(Clone, Debug)]
pub struct Vision {
    width: i32,
    height: i32,
    fog: bool,
    visible: Vec<bool>,
    explored: Vec<bool>,
    /// Last known state of buildings and resource nodes seen by this player.
    pub ghosts: BTreeMap<EntityId, Entity>,
}

impl Vision {
    pub fn new(width: i32, height: i32, fog: bool) -> Self {
        let n = (width * height) as usize;
        Self {
            width,
            height,
            fog,
            visible: vec![false; n],
            explored: vec![false; n],
            ghosts: BTreeMap::new(),
        }
    }

    pub fn fog_enabled(&self) -> bool {
        self.fog
    }

    pub fn set_fog(&mut self, fog: bool) {
        self.fog = fog;
        if !fog {
            self.ghosts.clear();
        }
    }

    fn in_bounds(&self, t: TilePos) -> bool {
        t.x >= 0 && t.y >= 0 && t.x < self.width && t.y < self.height
    }

    fn idx(&self, t: TilePos) -> usize {
        (t.y * self.width + t.x) as usize
    }

    /// Currently seen by one of the player's entities (always true without fog).
    pub fn is_visible(&self, t: TilePos) -> bool {
        self.in_bounds(t) && (!self.fog || self.visible[self.idx(t)])
    }

    /// Seen at some point (always true without fog).
    pub fn is_explored(&self, t: TilePos) -> bool {
        self.in_bounds(t) && (!self.fog || self.explored[self.idx(t)])
    }

    /// At least one tile of `r` is currently visible.
    pub fn rect_visible(&self, r: Rect) -> bool {
        r.tiles().any(|t| self.is_visible(t))
    }

    /// Every tile of `r` has been explored.
    pub fn rect_explored(&self, r: Rect) -> bool {
        r.tiles().all(|t| self.is_explored(t))
    }

    fn begin(&mut self) {
        self.visible.fill(false);
    }

    /// Marks every tile whose centre lies within `radius` of `pos`.
    fn reveal(&mut self, pos: Vec2, radius: f32, opaque: &[bool]) {
        let r = radius.ceil() as i32 + 1;
        let (cx, cy) = (pos.x.floor() as i32, pos.y.floor() as i32);
        let r2 = radius * radius;
        for y in (cy - r).max(0)..=(cy + r).min(self.height - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.width - 1) {
                let (dx, dy) = (x as f32 + 0.5 - pos.x, y as f32 + 0.5 - pos.y);
                if dx * dx + dy * dy <= r2 && !self.blocked(opaque, (cx, cy), (x, y)) {
                    let i = (y * self.width + x) as usize;
                    self.visible[i] = true;
                    self.explored[i] = true;
                }
            }
        }
    }

    /// True if an opaque tile lies strictly between the two tiles.
    fn blocked(&self, opaque: &[bool], from: (i32, i32), to: (i32, i32)) -> bool {
        if from == to {
            return false;
        }
        let (mut x, mut y) = from;
        let (dx, dy) = ((to.0 - x).abs(), -(to.1 - y).abs());
        let (sx, sy) = (if x < to.0 { 1 } else { -1 }, if y < to.1 { 1 } else { -1 });
        let mut err = dx + dy;
        loop {
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
            if (x, y) == to {
                return false;
            }
            if opaque[(y * self.width + x) as usize] {
                return true;
            }
        }
    }

    /// Recomputes visibility for the player `me` from `entities`. `opaque`
    /// marks tiles that block line of sight (see `World::opacity_grid`).
    pub fn update(&mut self, me: u8, entities: &BTreeMap<EntityId, Entity>, opaque: &[bool]) {
        if !self.fog {
            return;
        }
        self.begin();
        for e in entities.values().filter(|e| e.owner == Some(me)) {
            self.reveal(e.pos, e.vision_radius(), opaque);
        }
        // Remember what is in sight; forget what is no longer there.
        for e in entities.values() {
            if e.owner == Some(me) || e.unit_kind().is_some() || !e.alive() {
                continue;
            }
            if self.rect_visible(e.rect) {
                self.ghosts.insert(e.id, e.clone());
            }
        }
        let visible: Vec<EntityId> = self
            .ghosts
            .iter()
            .filter(|(id, g)| !entities.contains_key(id) && self.rect_visible(g.rect))
            .map(|(id, _)| *id)
            .collect();
        for id in visible {
            self.ghosts.remove(&id);
        }
    }
}
