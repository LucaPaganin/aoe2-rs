//! Fog of war: per-player visibility, exploration and remembered structures.
//!
//! Visibility is recomputed every few ticks from the sight radius of each
//! entity a player owns. A tile is *visible* while something sees it and
//! *explored* once it has been seen at least once. Buildings and resource
//! nodes the player has seen are remembered as *ghosts* (a snapshot of the
//! entity as it was last seen) until the spot is observed again.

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
    fn reveal(&mut self, pos: Vec2, radius: f32) {
        let r = radius.ceil() as i32 + 1;
        let (cx, cy) = (pos.x.floor() as i32, pos.y.floor() as i32);
        let r2 = radius * radius;
        for y in (cy - r).max(0)..=(cy + r).min(self.height - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.width - 1) {
                let (dx, dy) = (x as f32 + 0.5 - pos.x, y as f32 + 0.5 - pos.y);
                if dx * dx + dy * dy <= r2 {
                    let i = (y * self.width + x) as usize;
                    self.visible[i] = true;
                    self.explored[i] = true;
                }
            }
        }
    }

    /// Recomputes visibility for the player `me` from `entities`.
    pub fn update(&mut self, me: u8, entities: &BTreeMap<EntityId, Entity>) {
        if !self.fog {
            return;
        }
        self.begin();
        for e in entities.values().filter(|e| e.owner == Some(me)) {
            self.reveal(e.pos, e.vision_radius());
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
