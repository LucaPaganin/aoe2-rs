//! Small, dependency-free math types. World units are tiles.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn length(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn dot(self, other: Vec2) -> f32 {
        self.x * other.x + self.y * other.y
    }
    pub fn distance(self, other: Vec2) -> f32 {
        (self - other).length()
    }
}

impl Add for Vec2 {
    type Output = Vec2;
    fn add(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x + o.x, self.y + o.y)
    }
}
impl Sub for Vec2 {
    type Output = Vec2;
    fn sub(self, o: Vec2) -> Vec2 {
        Vec2::new(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for Vec2 {
    type Output = Vec2;
    fn mul(self, s: f32) -> Vec2 {
        Vec2::new(self.x * s, self.y * s)
    }
}

/// Integer tile coordinate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TilePos {
    pub x: i32,
    pub y: i32,
}

impl TilePos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
    pub fn from_vec(v: Vec2) -> Self {
        Self::new(v.x.floor() as i32, v.y.floor() as i32)
    }
    pub fn center(self) -> Vec2 {
        Vec2::new(self.x as f32 + 0.5, self.y as f32 + 0.5)
    }
}

/// Axis-aligned rectangle of tiles: covers `x..x+w`, `y..y+h`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub const fn tile(t: TilePos) -> Self {
        Self::new(t.x, t.y, 1, 1)
    }
    pub fn contains(&self, t: TilePos) -> bool {
        t.x >= self.x && t.y >= self.y && t.x < self.x + self.w && t.y < self.y + self.h
    }
    pub fn contains_point(&self, p: Vec2) -> bool {
        p.x >= self.x as f32
            && p.y >= self.y as f32
            && p.x < (self.x + self.w) as f32
            && p.y < (self.y + self.h) as f32
    }
    pub fn center(&self) -> Vec2 {
        Vec2::new(
            self.x as f32 + self.w as f32 / 2.0,
            self.y as f32 + self.h as f32 / 2.0,
        )
    }
    pub fn expand(&self, by: i32) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + 2 * by, self.h + 2 * by)
    }
    /// Per-axis tile distance from `t` to the nearest tile of the rectangle.
    pub fn axis_dist(&self, t: TilePos) -> (i32, i32) {
        let dx = (self.x - t.x).max(t.x - (self.x + self.w - 1)).max(0);
        let dy = (self.y - t.y).max(t.y - (self.y + self.h - 1)).max(0);
        (dx, dy)
    }
    /// Chebyshev distance (king moves) from `t` to the rectangle; 0 if inside.
    pub fn cheb_dist(&self, t: TilePos) -> i32 {
        let (dx, dy) = self.axis_dist(t);
        dx.max(dy)
    }
    /// Euclidean distance from a point to the rectangle's area.
    pub fn dist_to_point(&self, p: Vec2) -> f32 {
        let cx = p.x.clamp(self.x as f32, (self.x + self.w) as f32);
        let cy = p.y.clamp(self.y as f32, (self.y + self.h) as f32);
        p.distance(Vec2::new(cx, cy))
    }
    pub fn tiles(&self) -> impl Iterator<Item = TilePos> + '_ {
        (self.y..self.y + self.h)
            .flat_map(move |y| (self.x..self.x + self.w).map(move |x| TilePos::new(x, y)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheb_dist_to_rect() {
        let r = Rect::new(10, 10, 3, 3);
        assert_eq!(r.cheb_dist(TilePos::new(11, 11)), 0);
        assert_eq!(r.cheb_dist(TilePos::new(9, 9)), 1);
        assert_eq!(r.cheb_dist(TilePos::new(13, 11)), 1);
        assert_eq!(r.cheb_dist(TilePos::new(16, 8)), 4);
    }
}
