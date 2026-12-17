//! Procedural art: every sprite is painted in code at startup (no external
//! assets), supersampled for anti-aliasing and packed into one atlas texture.

use std::collections::HashMap;

use macroquad::prelude::*;
use realms_sim::data::{BuildingKind, NodeKind, ResourceKind};
use realms_sim::map::Terrain;
use realms_sim::math::TilePos;
use realms_sim::world::World;
use realms_sim::UnitKind;

use crate::sheets::{self, View, WorkKind};

/// Atlas pixels per tile.
pub const PPU: f32 = 64.0;
/// Supersampling factor while painting.
const SS: usize = 3;
/// Terrain texture pixels per tile.
const TERRAIN_PPU: usize = 24;

pub type C = [f32; 4];

pub const fn hex(h: u32) -> C {
    [
        ((h >> 16) & 255) as f32 / 255.0,
        ((h >> 8) & 255) as f32 / 255.0,
        (h & 255) as f32 / 255.0,
        1.0,
    ]
}
pub fn shade(c: C, f: f32) -> C {
    [
        (c[0] * f).min(1.0),
        (c[1] * f).min(1.0),
        (c[2] * f).min(1.0),
        c[3],
    ]
}
pub fn mix(a: C, b: C, t: f32) -> C {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
        a[3] + (b[3] - a[3]) * t,
    ]
}
fn with_a(c: C, a: f32) -> C {
    [c[0], c[1], c[2], a]
}
pub fn to_color(c: C) -> Color {
    Color::new(c[0], c[1], c[2], c[3])
}

pub fn player_rgb(p: u8) -> C {
    match p {
        0 => hex(0x3d74d9),
        1 => hex(0xd23c2e),
        _ => hex(0xd9b52e),
    }
}

// ---------------------------------------------------------------------------
// Noise
// ---------------------------------------------------------------------------

fn hash2(x: i32, y: i32, s: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ s.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}

fn vnoise(x: f32, y: f32, s: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let a = hash2(xi, yi, s);
    let b = hash2(xi + 1, yi, s);
    let c = hash2(xi, yi + 1, s);
    let d = hash2(xi + 1, yi + 1, s);
    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

pub fn fbm(x: f32, y: f32, s: u32) -> f32 {
    (vnoise(x, y, s) * 0.5
        + vnoise(x * 2.0, y * 2.0, s + 1) * 0.3
        + vnoise(x * 4.0, y * 4.0, s + 2) * 0.2)
        .clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Canvas: a supersampled RGBA float buffer addressed in tile units
// ---------------------------------------------------------------------------

pub struct Canvas {
    w_tiles: f32,
    h_tiles: f32,
    w: usize,
    h: usize,
    px: Vec<C>,
}

impl Canvas {
    pub fn new(w_tiles: f32, h_tiles: f32) -> Self {
        let w = (w_tiles * PPU).ceil() as usize * SS;
        let h = (h_tiles * PPU).ceil() as usize * SS;
        Self {
            w_tiles,
            h_tiles,
            w,
            h,
            px: vec![[0.0; 4]; w * h],
        }
    }

    /// Calls `f` for every pixel centre inside the box (tile units) and
    /// blends the returned colour over the canvas.
    pub fn paint(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, f: impl Fn(f32, f32) -> Option<C>) {
        let s = PPU * SS as f32;
        let px0 = ((x0 * s).floor().max(0.0)) as usize;
        let py0 = ((y0 * s).floor().max(0.0)) as usize;
        let px1 = ((x1 * s).ceil().max(0.0) as usize).min(self.w);
        let py1 = ((y1 * s).ceil().max(0.0) as usize).min(self.h);
        for py in py0..py1 {
            for px in px0..px1 {
                let (x, y) = ((px as f32 + 0.5) / s, (py as f32 + 0.5) / s);
                if let Some(c) = f(x, y) {
                    let d = &mut self.px[py * self.w + px];
                    let a = c[3];
                    let out = a + d[3] * (1.0 - a);
                    if out > 0.0 {
                        for i in 0..3 {
                            d[i] = (c[i] * a + d[i] * d[3] * (1.0 - a)) / out;
                        }
                    }
                    d[3] = out;
                }
            }
        }
    }

    pub fn rect(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: C) {
        self.paint(x0, y0, x1, y1, |_, _| Some(c));
    }

    pub fn rect_fn(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, f: impl Fn(f32, f32) -> C) {
        self.paint(x0, y0, x1, y1, |x, y| Some(f(x, y)));
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: C) {
        self.paint(cx - rx, cy - ry, cx + rx, cy + ry, |x, y| {
            let (nx, ny) = ((x - cx) / rx, (y - cy) / ry);
            (nx * nx + ny * ny <= 1.0).then_some(c)
        });
    }

    /// A lit, outlined, slightly noisy ellipse (light from the top-left).
    pub fn blob(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, base: C, seed: u32) {
        self.paint(cx - rx, cy - ry, cx + rx, cy + ry, |x, y| {
            let (nx, ny) = ((x - cx) / rx, (y - cy) / ry);
            let d = (nx * nx + ny * ny).sqrt();
            if d > 1.0 {
                return None;
            }
            let light = 1.0 + 0.32 * (-nx * 0.6 - ny * 0.8) * d.min(1.0);
            let noise = 0.94 + 0.12 * vnoise(x * 40.0, y * 40.0, seed);
            let rim = if d > 0.88 { 0.62 } else { 1.0 };
            Some(shade(base, light * noise * rim))
        });
    }

    pub fn poly(&mut self, pts: &[(f32, f32)], c: C) {
        self.poly_fn(pts, |_, _| c);
    }

    pub fn poly_fn(&mut self, pts: &[(f32, f32)], f: impl Fn(f32, f32) -> C) {
        let x0 = pts.iter().map(|p| p.0).fold(f32::MAX, f32::min);
        let x1 = pts.iter().map(|p| p.0).fold(f32::MIN, f32::max);
        let y0 = pts.iter().map(|p| p.1).fold(f32::MAX, f32::min);
        let y1 = pts.iter().map(|p| p.1).fold(f32::MIN, f32::max);
        self.paint(x0, y0, x1, y1, |x, y| {
            let mut inside = false;
            let mut j = pts.len() - 1;
            for i in 0..pts.len() {
                let (xi, yi) = pts[i];
                let (xj, yj) = pts[j];
                if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            inside.then(|| f(x, y))
        });
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: C) {
        let r = width / 2.0;
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len2 = (dx * dx + dy * dy).max(1e-6);
        self.paint(
            x0.min(x1) - r,
            y0.min(y1) - r,
            x0.max(x1) + r,
            y0.max(y1) + r,
            |x, y| {
                let t = (((x - x0) * dx + (y - y0) * dy) / len2).clamp(0.0, 1.0);
                let (px, py) = (x0 + dx * t - x, y0 + dy * t - y);
                (px * px + py * py <= r * r).then_some(c)
            },
        );
    }

    /// Box-filters the supersampled buffer down to RGBA8.
    fn into_rgba8(self) -> (usize, usize, Vec<u8>) {
        let (w, h) = (self.w / SS, self.h / SS);
        let mut out = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let mut acc = [0.0f32; 4];
                for sy in 0..SS {
                    for sx in 0..SS {
                        let p = self.px[(y * SS + sy) * self.w + x * SS + sx];
                        for i in 0..3 {
                            acc[i] += p[i] * p[3];
                        }
                        acc[3] += p[3];
                    }
                }
                let n = (SS * SS) as f32;
                let a = acc[3] / n;
                let o = (y * w + x) * 4;
                for i in 0..3 {
                    let v = if acc[3] > 0.0 { acc[i] / acc[3] } else { 0.0 };
                    out[o + i] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                }
                out[o + 3] = (a.clamp(0.0, 1.0) * 255.0) as u8;
            }
        }
        (w, h, out)
    }
}

// ---------------------------------------------------------------------------
// Atlas
// ---------------------------------------------------------------------------

/// A sprite in the atlas. Sizes are in tiles; `(ax, ay)` is the point of the
/// sprite (from its top-left) that sits on the entity's anchor.
#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    /// Which atlas page holds it: 0 = world (nodes, buildings, icons), 1 = unit
    /// sheets, 2 = the big-cell units (riders, siege; see `big_cell_kind`).
    pub page: u8,
    pub src: Rect,
    pub w: f32,
    pub h: f32,
    pub ax: f32,
    pub ay: f32,
}

struct Packer {
    /// Page number stored in every sprite placed here (see `Sprite::page`).
    page: u8,
    size: usize,
    data: Vec<u8>,
    /// Free rectangles (x, y, w, h) not yet covered by a sprite: MaxRects.
    free: Vec<(usize, usize, usize, usize)>,
    /// Set instead of panicking when a sprite does not fit: `Art::new` then
    /// retries with a bigger atlas (see `ATLAS_SIZES`).
    overflow: bool,
    /// Pixels used by sprites, for the budget test.
    used: usize,
}

/// Atlas sizes tried in order, per page. The web build must never crash on a
/// full atlas: 4096² is 64 MB of GPU memory, so it is only the fallback.
/// There are three pages (world sprites, unit sheets, big-cell unit sheets): the
/// 3D unit strips (walk, work, attack, death, two players) outgrew one 2048²
/// page, and one more 2048² page (16 MB) is cheaper than a 4096² (64 MB).
const ATLAS_SIZES: [usize; 2] = [2048, 4096];

impl Packer {
    fn new(size: usize, page: u8) -> Self {
        Self {
            page,
            size,
            data: vec![0; size * size * 4],
            free: vec![(0, 0, size, size)],
            overflow: false,
            used: 0,
        }
    }

    /// Removes the placed rectangle `(x, y, w, h)` from every free rectangle
    /// it overlaps, keeping the maximal remainders.
    fn split_free(&mut self, x: usize, y: usize, w: usize, h: usize) {
        let mut out: Vec<(usize, usize, usize, usize)> = Vec::with_capacity(self.free.len() + 4);
        for &(fx, fy, fw, fh) in &self.free {
            if x >= fx + fw || x + w <= fx || y >= fy + fh || y + h <= fy {
                out.push((fx, fy, fw, fh));
                continue;
            }
            if x > fx {
                out.push((fx, fy, x - fx, fh));
            }
            if x + w < fx + fw {
                out.push((x + w, fy, fx + fw - x - w, fh));
            }
            if y > fy {
                out.push((fx, fy, fw, y - fy));
            }
            if y + h < fy + fh {
                out.push((fx, y + h, fw, fy + fh - y - h));
            }
        }
        // Drop rectangles contained in another one.
        let keep: Vec<bool> = (0..out.len())
            .map(|i| {
                let a = out[i];
                !out.iter().enumerate().any(|(j, b)| {
                    j != i
                        && a.0 >= b.0
                        && a.1 >= b.1
                        && a.0 + a.2 <= b.0 + b.2
                        && a.1 + a.3 <= b.1 + b.3
                        && (a != *b || j < i)
                })
            })
            .collect();
        self.free = out
            .into_iter()
            .zip(keep)
            .filter_map(|(r, k)| k.then_some(r))
            .collect();
    }

    fn add(&mut self, canvas: Canvas, ax: f32, ay: f32) -> Sprite {
        let (wt, ht) = (canvas.w_tiles, canvas.h_tiles);
        let (w, h, px) = canvas.into_rgba8();
        self.place(w, h, &px, wt, ht, ax, ay)
    }

    /// Adds ready-made RGBA8 pixels (`w`×`h`) as a sprite of `wt`×`ht` tiles.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        w: usize,
        h: usize,
        px: &[u8],
        wt: f32,
        ht: f32,
        ax: f32,
        ay: f32,
    ) -> Sprite {
        // MaxRects, best short side fit: sprites of any mix of sizes (tall
        // buildings next to short unit strips) pack without wasting rows.
        // A sprite takes a 1 px gutter on every side against texture bleeding.
        let (pw, ph) = (w + 2, h + 2);
        let best = self
            .free
            .iter()
            .filter(|r| r.2 >= pw && r.3 >= ph)
            .min_by_key(|r| ((r.2 - pw).min(r.3 - ph), (r.2 - pw).max(r.3 - ph)))
            .copied();
        let Some((fx, fy, _, _)) = best else {
            self.overflow = true;
            return Sprite {
                page: self.page,
                src: Rect::new(0.0, 0.0, 1.0, 1.0),
                w: wt,
                h: ht,
                ax,
                ay,
            };
        };
        let (sx, sy) = (fx + 1, fy + 1);
        self.split_free(fx, fy, pw, ph);
        self.used += w * h;
        for row in 0..h {
            let dst = ((sy + row) * self.size + sx) * 4;
            self.data[dst..dst + w * 4].copy_from_slice(&px[row * w * 4..(row + 1) * w * 4]);
        }
        let src = Rect::new(sx as f32, sy as f32, w as f32, h as f32);
        Sprite {
            page: self.page,
            src,
            w: wt,
            h: ht,
            ax,
            ay,
        }
    }
}

/// Rows and half-width of the opaque part of a `cell`×`cell` RGBA8 frame:
/// `(top, bottom, half)` with `half` the largest distance of an opaque pixel
/// from the vertical centre line. Trimming symmetrically about that line keeps
/// `flip_x` (west views) mirroring about the anchor.
fn opaque_bounds(px: &[u8], cell: usize) -> Option<(usize, usize, usize)> {
    let (mut top, mut bottom, mut half) = (usize::MAX, 0, 0);
    for y in 0..cell {
        for x in 0..cell {
            if px[(y * cell + x) * 4 + 3] > 8 {
                top = top.min(y);
                bottom = bottom.max(y);
                half = half.max((2 * x + 1).abs_diff(cell) / 2 + 1);
            }
        }
    }
    (top != usize::MAX).then_some((top, bottom, half))
}

impl Packer {
    /// Places a `cell`×`cell` unit frame cropped to its opaque pixels (all the
    /// frames of a sheet share `bounds`, so the walk cycle does not jitter).
    /// `ax, ay` are the anchor inside the whole cell, in tiles.
    fn place_cropped(
        &mut self,
        cell: usize,
        px: &[u8],
        bounds: (usize, usize, usize),
        ax: f32,
        ay: f32,
    ) -> Sprite {
        let (top, bottom, half) = bounds;
        let half = half.min(cell / 2);
        let (x0, w, h) = (cell / 2 - half, half * 2, bottom + 1 - top);
        let mut out = Vec::with_capacity(w * h * 4);
        for y in top..=bottom {
            let i = (y * cell + x0) * 4;
            out.extend_from_slice(&px[i..i + w * 4]);
        }
        self.place(
            w,
            h,
            &out,
            w as f32 / PPU,
            h as f32 / PPU,
            ax - x0 as f32 / PPU,
            ay - top as f32 / PPU,
        )
    }
}

pub struct Art {
    /// Atlas page 0: nodes, buildings, scaffolds, icons.
    pub atlas: Texture2D,
    /// Atlas page 1: unit sheets and work strips.
    pub unit_atlas: Texture2D,
    /// Atlas page 2: the units with a big cell (riders, siege), 256 px or more.
    pub big_atlas: Texture2D,
    pub terrain: Texture2D,
    /// World objects: per kind, stages (full first, most depleted last), each
    /// a list of variants picked by entity id.
    pub nodes: HashMap<NodeKind, Vec<Vec<Sprite>>>,
    pub buildings: HashMap<(BuildingKind, u8), Sprite>,
    /// Scaffolding drawn over a building under construction, by footprint size.
    pub scaffolds: HashMap<i32, Sprite>,
    pub units: HashMap<(UnitKind, u8, u8), Sprite>,
    /// Sheet-based units (`sheets.rs`): (kind, player, view, frame).
    pub sheet_units: HashMap<(UnitKind, u8, u8, View, u8), Sprite>,
    /// Walk frames per (kind, view) sheet.
    pub sheet_frames: HashMap<(UnitKind, u8, View), u8>,
    /// Work strips (`sheets::WORK_SHEETS`): (kind, work, player, view, frame).
    pub work_units: HashMap<(UnitKind, u8, WorkKind, u8, View, u8), Sprite>,
    pub work_frames: HashMap<(UnitKind, u8, WorkKind, View), u8>,
    pub icons: HashMap<ResourceKind, Sprite>,
}

/// Where the windmill hub sits on the Mill sprite (tiles from top-left).
pub const MILL_HUB: (f32, f32) = (1.00, 1.57);

/// Everything `Art` keeps from packing the atlas.
struct Packed {
    nodes: HashMap<NodeKind, Vec<Vec<Sprite>>>,
    buildings: HashMap<(BuildingKind, u8), Sprite>,
    scaffolds: HashMap<i32, Sprite>,
    units: HashMap<(UnitKind, u8, u8), Sprite>,
    sheet_units: HashMap<(UnitKind, u8, u8, View, u8), Sprite>,
    sheet_frames: HashMap<(UnitKind, u8, View), u8>,
    work_units: HashMap<(UnitKind, u8, WorkKind, u8, View, u8), Sprite>,
    work_frames: HashMap<(UnitKind, u8, WorkKind, View), u8>,
    icons: HashMap<ResourceKind, Sprite>,
}

/// Paints and packs every sprite into `p` (CPU only, no GPU or world needed).
/// Units whose sheets use a big cell (riders and siege) live on their own
/// atlas page, so the foot units' page keeps room for new work strips.
fn big_cell_kind(kind: UnitKind) -> bool {
    matches!(
        art_kind(kind),
        UnitKind::Rider | UnitKind::Scout | UnitKind::Ram
    )
}

fn pack_all(p: &mut Packer, up: &mut Packer, big: &mut Packer) -> Packed {
    let mut nodes = HashMap::new();
    nodes.insert(
        NodeKind::Tree,
        node_stages(p, NodeKind::Tree, |p| {
            (0..6).map(|i| p.add(paint_tree(i), 0.7, 1.45)).collect()
        }),
    );
    nodes.insert(
        NodeKind::Berries,
        node_stages(p, NodeKind::Berries, |p| {
            (0..2).map(|i| p.add(paint_berries(i), 0.5, 0.6)).collect()
        }),
    );
    nodes.insert(
        NodeKind::GoldMine,
        node_stages(p, NodeKind::GoldMine, |p| {
            (0..3)
                .map(|i| p.add(paint_mine(i, true), 0.6, 0.7))
                .collect()
        }),
    );
    nodes.insert(
        NodeKind::StoneMine,
        node_stages(p, NodeKind::StoneMine, |p| {
            (0..3)
                .map(|i| p.add(paint_mine(i, false), 0.6, 0.7))
                .collect()
        }),
    );
    let mut buildings = HashMap::new();
    let mut scaffolds = HashMap::new();
    for &(size, png) in sheets::SCAFFOLD_IMAGES {
        let b = sheets::building(png, 0, size);
        let (wt, ht) = (size as f32, size as f32 + b.overhang);
        scaffolds.insert(size, p.place(b.w, b.h, &b.px, wt, ht, 0.0, b.overhang));
    }
    let mut units = HashMap::new();
    let mut sheet_units = HashMap::new();
    let mut sheet_frames = HashMap::new();
    let mut work_units = HashMap::new();
    let mut work_frames = HashMap::new();
    for player in 0..2u8 {
        let pc = player_rgb(player);
        for kind in BuildingKind::ALL {
            let sprite = match sheets::BUILDING_SHEETS.iter().find(|(k, _)| *k == kind) {
                Some(&(_, png)) => {
                    let size = kind.stats().size;
                    let b = sheets::building(png, player, size);
                    let (wt, ht) = (size as f32, size as f32 + b.overhang);
                    p.place(b.w, b.h, &b.px, wt, ht, 0.0, b.overhang)
                }
                None => {
                    let (canvas, overhang) = paint_building(kind, pc);
                    p.add(canvas, 0.0, overhang)
                }
            };
            buildings.insert((kind, player), sprite);
        }
        for (variant, list) in [(0u8, sheets::SHEETS), (1u8, sheets::SHEETS_ALT)] {
            for &(kind, view, png) in list {
                let strip = pack_strip(if big_cell_kind(kind) { big } else { up }, png, player);
                sheet_frames.insert((kind, variant, view), strip.len() as u8);
                for (frame, sprite) in strip.into_iter().enumerate() {
                    sheet_units.insert((kind, variant, player, view, frame as u8), sprite);
                }
            }
        }
        for (variant, list) in [(0u8, sheets::WORK_SHEETS), (1u8, sheets::WORK_SHEETS_ALT)] {
            for &(kind, work, view, png) in list {
                let strip = pack_strip(if big_cell_kind(kind) { big } else { up }, png, player);
                work_frames.insert((kind, variant, work, view), strip.len() as u8);
                for (frame, sprite) in strip.into_iter().enumerate() {
                    work_units.insert((kind, variant, work, player, view, frame as u8), sprite);
                }
            }
        }
        // Painted fallbacks only for kinds without any sheet view: they
        // are never drawn otherwise (see `unit`) and would fill the atlas.
        for kind in UnitKind::ALL {
            if sheets::SHEETS.iter().any(|&(k, _, _)| k == art_kind(kind)) {
                continue;
            }
            for frame in 0..WALK_FRAMES {
                let (canvas, ax, ay) = paint_unit(kind, pc, frame);
                units.insert((kind, player, frame), up.add(canvas, ax, ay));
            }
        }
    }
    let icons = ResourceKind::ALL
        .iter()
        .map(|&r| (r, p.add(paint_icon(r), 0.5, 0.5)))
        .collect();
    Packed {
        nodes,
        buildings,
        scaffolds,
        units,
        sheet_units,
        sheet_frames,
        work_units,
        work_frames,
        icons,
    }
}

/// Packs one sheet strip for a player.
fn pack_strip(p: &mut Packer, png: &[u8], player: u8) -> Vec<Sprite> {
    let (cell, frames) = sheets::frames(png, player);
    let half = cell / 2;
    let size = cell as f32 / sheets::SHEET_PPU;
    // Anchor a bit above the feet, like the painted units.
    let (ax, ay) = (size / 2.0, sheets::foot_y(cell) / sheets::SHEET_PPU - 0.12);
    // Every frame is cropped to its own opaque part (symmetric about the
    // centre so mirroring keeps working); the anchor moves with the crop, so
    // frames stay put relative to the feet.
    frames
        .iter()
        .map(|px| match opaque_bounds(px, half) {
            Some(bounds) => p.place_cropped(half, px, bounds, ax, ay),
            None => p.place(half, half, px, size, size, ax, ay),
        })
        .collect()
}

/// Packs the three pages, each into the smallest size of `ATLAS_SIZES` that fits it.
fn pack_fitting() -> (Packer, Packer, Packer, Packed) {
    let (mut i0, mut i1, mut i2) = (0, 0, 0);
    loop {
        let mut world = Packer::new(ATLAS_SIZES[i0], 0);
        let mut units = Packer::new(ATLAS_SIZES[i1], 1);
        let mut big = Packer::new(ATLAS_SIZES[i2], 2);
        let packed = pack_all(&mut world, &mut units, &mut big);
        if !world.overflow && !units.overflow && !big.overflow {
            return (world, units, big, packed);
        }
        for (name, pk, i) in [
            ("world", &world, &mut i0),
            ("unit", &units, &mut i1),
            ("big unit", &big, &mut i2),
        ] {
            if pk.overflow {
                eprintln!(
                    "sprite atlas page {name} {0}x{0} is full, trying a bigger one",
                    pk.size
                );
                *i += 1;
                assert!(
                    *i < ATLAS_SIZES.len(),
                    "{name} sprites do not fit in a {0}x{0} atlas",
                    ATLAS_SIZES[ATLAS_SIZES.len() - 1]
                );
            }
        }
    }
}

impl Art {
    pub fn new(world: &World) -> Self {
        let (world_page, unit_page, big_page, packed) = pack_fitting();
        let page = |p: &Packer| {
            let t = Texture2D::from_rgba8(p.size as u16, p.size as u16, &p.data);
            t.set_filter(FilterMode::Linear);
            t
        };
        Self {
            atlas: page(&world_page),
            unit_atlas: page(&unit_page),
            big_atlas: page(&big_page),
            terrain: bake_terrain(world),
            nodes: packed.nodes,
            buildings: packed.buildings,
            scaffolds: packed.scaffolds,
            units: packed.units,
            sheet_units: packed.sheet_units,
            sheet_frames: packed.sheet_frames,
            work_units: packed.work_units,
            work_frames: packed.work_frames,
            icons: packed.icons,
        }
    }

    /// The atlas page texture a sprite lives on.
    pub fn texture(&self, sprite: &Sprite) -> &Texture2D {
        match sprite.page {
            0 => &self.atlas,
            1 => &self.unit_atlas,
            _ => &self.big_atlas,
        }
    }

    /// The sprite for a unit facing `dir8` (eighths of a turn, 0 = south,
    /// 2 = east, 6 = west) and whether to mirror it. Units with sheets use the
    /// closest view that exists; the rest use the painted side view, mirrored
    /// when `facing_left`.
    pub fn unit(
        &self,
        kind: UnitKind,
        player: u8,
        dir8: u8,
        facing_left: bool,
        frame: u8,
    ) -> (&Sprite, bool) {
        self.unit_v(kind, 0, player, dir8, facing_left, frame)
    }

    /// The sheet variant to use: `variant` when this kind has sheets for it
    /// (the women of the worker kind are variant 1), else the base art.
    fn variant_for(&self, kind: UnitKind, variant: u8) -> u8 {
        let has = |v: u8| self.sheet_frames.keys().any(|k| k.0 == kind && k.1 == v);
        if variant > 0 && has(variant) {
            variant
        } else {
            0
        }
    }

    /// `unit` for a sheet variant (see `variant_for`).
    pub fn unit_v(
        &self,
        kind: UnitKind,
        variant: u8,
        player: u8,
        dir8: u8,
        facing_left: bool,
        frame: u8,
    ) -> (&Sprite, bool) {
        let kind = art_kind(kind);
        let variant = self.variant_for(kind, variant);
        let (want, flip) = View::from_dir8(dir8);
        let best = View::ALL
            .into_iter()
            .filter(|v| self.sheet_frames.contains_key(&(kind, variant, *v)))
            .min_by_key(|v| (*v as i32 - want as i32).abs());
        match best {
            Some(view) => {
                let n = self.sheet_frames[&(kind, variant, view)].max(1);
                // Front and back views are never mirrored: it would swap the
                // hands every time the unit turns.
                let flip = flip && !matches!(view, View::S | View::N);
                (
                    &self.sheet_units[&(kind, variant, player, view, frame % n)],
                    flip,
                )
            }
            None => (&self.units[&(kind, player, frame)], facing_left),
        }
    }

    /// Frame of a work animation (`phase` in `0..1` is the loop position), or
    /// `None` when that unit has no sheet for it (the caller falls back to
    /// the walk frame with a procedural lean).
    pub fn work_frame(
        &self,
        kind: UnitKind,
        variant: u8,
        work: WorkKind,
        player: u8,
        dir8: u8,
        phase: f32,
    ) -> Option<(&Sprite, bool)> {
        let kind = art_kind(kind);
        let variant = self.variant_for(kind, variant);
        let (want, flip) = View::from_dir8(dir8);
        let view = View::ALL
            .into_iter()
            .filter(|v| self.work_frames.contains_key(&(kind, variant, work, *v)))
            .min_by_key(|v| (*v as i32 - want as i32).abs())?;
        let n = self.work_frames[&(kind, variant, work, view)].max(1);
        let frame = ((phase.rem_euclid(1.0) * n as f32) as u8).min(n - 1);
        let flip = flip && !matches!(view, View::S | View::N);
        Some((
            &self.work_units[&(kind, variant, work, player, view, frame)],
            flip,
        ))
    }

    /// Frame of a carry strip (`work` is one of the `Carry*` kinds; the load is
    /// in the arms) in step with the walk cycle, or `None` when the unit has
    /// no such strip.
    pub fn carry_frame(
        &self,
        kind: UnitKind,
        variant: u8,
        work: WorkKind,
        player: u8,
        dir8: u8,
        frame: u8,
    ) -> Option<(&Sprite, bool)> {
        let kind = art_kind(kind);
        let variant = self.variant_for(kind, variant);
        let (want, flip) = View::from_dir8(dir8);
        let view = View::ALL
            .into_iter()
            .filter(|v| self.work_frames.contains_key(&(kind, variant, work, *v)))
            .min_by_key(|v| (*v as i32 - want as i32).abs())?;
        let n = self.work_frames[&(kind, variant, work, view)].max(1);
        let flip = flip && !matches!(view, View::S | View::N);
        Some((
            &self.work_units[&(kind, variant, work, player, view, frame % n)],
            flip,
        ))
    }

    pub fn node(&self, kind: NodeKind, id: u32, frac: f32) -> &Sprite {
        let stages = &self.nodes[&kind];
        let v = &stages[node_stage(kind, frac, stages.len())];
        &v[id as usize % v.len()]
    }
}

/// The unit whose art is drawn for `kind`: every kind has its own sheets now, so
/// this is the identity (it stays so a future kind can borrow another's art).
pub fn art_kind(kind: UnitKind) -> UnitKind {
    kind
}

/// Depletion stage for `frac` of a node left, out of `n` stages: a tree turns
/// into a stump when little wood is left, other nodes split the range evenly.
pub fn node_stage(kind: NodeKind, frac: f32, n: usize) -> usize {
    if n <= 1 {
        return 0;
    }
    let frac = frac.clamp(0.0, 1.0);
    if kind == NodeKind::Tree {
        return usize::from(frac <= 0.3);
    }
    (((1.0 - frac) * n as f32) as usize).min(n - 1)
}

/// Stages of a world object: the 3D renders from `assets/nodes` when there
/// are some for `kind`, else one stage of painted variants.
fn node_stages(
    p: &mut Packer,
    kind: NodeKind,
    painted: impl FnOnce(&mut Packer) -> Vec<Sprite>,
) -> Vec<Vec<Sprite>> {
    let imgs: Vec<_> = sheets::NODE_IMAGES
        .iter()
        .filter(|(k, ..)| *k == kind)
        .collect();
    if imgs.is_empty() {
        return vec![painted(p)];
    }
    let (ax, ay) = sheets::node_anchor(kind);
    let n_stages = imgs.iter().map(|(_, s, ..)| *s).max().unwrap_or(0) + 1;
    (0..n_stages)
        .map(|stage| {
            let mut v: Vec<_> = imgs.iter().filter(|(_, s, ..)| *s == stage).collect();
            v.sort_by_key(|(_, _, variant, _)| *variant);
            v.iter()
                .map(|(_, _, _, png)| {
                    let n = sheets::node_image(png);
                    p.place(n.w, n.h, &n.px, n.wt, n.ht, ax, ay)
                })
                .collect()
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Terrain
// ---------------------------------------------------------------------------

fn bake_terrain(world: &World) -> Texture2D {
    let map = &world.map;
    let (w, h) = (
        map.width as usize * TERRAIN_PPU,
        map.height as usize * TERRAIN_PPU,
    );
    let mut data = vec![0u8; w * h * 4];
    let grass_a = hex(0x4c7a2e);
    let grass_b = hex(0x6e9b3c);
    let dirt = hex(0x8a7448);
    let sand = hex(0xd6c088);
    let shallow = hex(0x4e9fc2);
    let deep = hex(0x1d4c86);
    let is_water = |t: TilePos| map.in_bounds(t) && map.terrain(t) == Terrain::Water;

    for py in 0..h {
        for px in 0..w {
            let (x, y) = (
                (px as f32 + 0.5) / TERRAIN_PPU as f32,
                (py as f32 + 0.5) / TERRAIN_PPU as f32,
            );
            let t = TilePos::new(x as i32, y as i32);
            let here = is_water(t);
            // Distance to the nearest tile of the other terrain.
            let mut d: f32 = 2.0;
            for dy in -2..=2 {
                for dx in -2..=2 {
                    let n = TilePos::new(t.x + dx, t.y + dy);
                    if !map.in_bounds(n) || is_water(n) == here {
                        continue;
                    }
                    let cx = x.clamp(n.x as f32, n.x as f32 + 1.0);
                    let cy = y.clamp(n.y as f32, n.y as f32 + 1.0);
                    d = d.min(((x - cx).powi(2) + (y - cy).powi(2)).sqrt());
                }
            }
            let wobble = (fbm(x * 1.7, y * 1.7, 7) - 0.5) * 0.7;
            let signed = if here { -d } else { d } + wobble;

            let c = if signed < 0.0 {
                let depth = (-signed / 1.6).clamp(0.0, 1.0);
                let ripple = fbm(x * 3.0 + y * 1.0, y * 6.0, 21);
                let mut c = mix(shallow, deep, depth.sqrt());
                c = shade(c, 0.92 + 0.16 * ripple);
                if -signed < 0.07 {
                    c = mix(c, hex(0xe8f2f0), 0.55);
                }
                c
            } else {
                let n = fbm(x * 0.45, y * 0.45, 1);
                let mut c = mix(grass_a, grass_b, n);
                c = shade(c, 0.9 + 0.2 * fbm(x * 3.5, y * 3.5, 3));
                let patch = fbm(x * 0.22 + 40.0, y * 0.22, 11);
                if patch > 0.62 {
                    c = mix(
                        c,
                        dirt,
                        ((patch - 0.62) * 5.0).min(0.65) * (0.7 + 0.3 * fbm(x * 5.0, y * 5.0, 5)),
                    );
                }
                // Grass tufts and tiny flowers.
                let tuft = hash2(px as i32 / 3, py as i32 / 3, 9);
                if tuft > 0.985 {
                    c = shade(c, 0.75);
                } else if tuft < 0.0004 {
                    c = mix(c, hex(0xf2e6a0), 0.6);
                }
                if signed < 0.32 {
                    c = mix(sand, c, (signed / 0.32).powf(1.5));
                }
                c
            };
            let o = (py * w + px) * 4;
            for i in 0..3 {
                data[o + i] = (c[i].clamp(0.0, 1.0) * 255.0) as u8;
            }
            data[o + 3] = 255;
        }
    }
    let tex = Texture2D::from_rgba8(w as u16, h as u16, &data);
    tex.set_filter(FilterMode::Linear);
    tex
}

// ---------------------------------------------------------------------------
// Nature
// ---------------------------------------------------------------------------

fn paint_tree(variant: u32) -> Canvas {
    let mut c = Canvas::new(1.4, 1.9);
    let cx = 0.7;
    let trunk = hex(0x5e3d22);
    c.rect_fn(cx - 0.07, 1.05, cx + 0.07, 1.5, |x, _| {
        shade(trunk, if x < cx { 1.15 } else { 0.8 })
    });
    if variant % 3 == 2 {
        // Conifer: stacked triangles.
        let base = hex(0x24553a);
        for (i, (w, top, bot)) in [(0.5, 0.55, 1.25), (0.42, 0.3, 0.95), (0.3, 0.08, 0.62)]
            .iter()
            .enumerate()
        {
            let col = shade(base, 1.0 + i as f32 * 0.06);
            c.poly_fn(&[(cx, *top), (cx + w, *bot), (cx - w, *bot)], |x, y| {
                let side = if x < cx { 1.12 } else { 0.82 };
                let n = 0.92 + 0.16 * vnoise(x * 30.0, y * 30.0, variant);
                let edge = if *bot - y < 0.04 { 0.7 } else { 1.0 };
                shade(col, side * n * edge)
            });
        }
    } else {
        // Broadleaf: overlapping lit blobs.
        let base = if variant.is_multiple_of(3) {
            hex(0x2f6b2a)
        } else {
            hex(0x3b7a2c)
        };
        let mut s = variant * 7 + 3;
        let mut rnd = || {
            s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
            (s >> 16 & 0x7fff) as f32 / 32767.0
        };
        let mut blobs = Vec::new();
        for _ in 0..5 {
            let a = rnd() * std::f32::consts::TAU;
            let r = 0.18 + rnd() * 0.12;
            blobs.push((cx + a.cos() * 0.22, 0.72 + a.sin() * 0.16, r));
        }
        blobs.sort_by(|a, b| a.1.total_cmp(&b.1));
        c.blob(cx, 0.75, 0.45, 0.38, shade(base, 0.75), variant);
        for (i, (bx, by, r)) in blobs.into_iter().enumerate() {
            c.blob(
                bx,
                by,
                r,
                r * 0.92,
                shade(base, 0.95 + 0.04 * i as f32),
                variant + i as u32,
            );
        }
    }
    c
}

fn paint_berries(variant: u32) -> Canvas {
    let mut c = Canvas::new(1.0, 1.1);
    let leaf = hex(0x356e2c);
    c.blob(0.5, 0.62, 0.38, 0.3, shade(leaf, 0.8), variant);
    c.blob(0.36, 0.55, 0.2, 0.18, leaf, variant + 1);
    c.blob(0.62, 0.52, 0.22, 0.19, shade(leaf, 1.08), variant + 2);
    let berry = hex(0xc4243f);
    let spots = [
        (0.3, 0.6),
        (0.45, 0.48),
        (0.6, 0.62),
        (0.7, 0.5),
        (0.5, 0.7),
        (0.38, 0.72),
        (0.56, 0.42),
    ];
    for (i, (x, y)) in spots.iter().enumerate() {
        if (i as u32 + variant) % 4 == 3 {
            continue;
        }
        c.blob(*x, *y, 0.055, 0.055, berry, 50 + i as u32);
        c.ellipse(*x - 0.018, *y - 0.02, 0.015, 0.015, hex(0xffd0d8));
    }
    c
}

fn paint_mine(variant: u32, gold: bool) -> Canvas {
    let mut c = Canvas::new(1.2, 1.2);
    let rock = if gold { hex(0x7d7468) } else { hex(0xa6a29a) };
    let rocks = [
        (0.42, 0.72, 0.3, 0.22),
        (0.72, 0.76, 0.26, 0.19),
        (0.58, 0.55, 0.27, 0.22),
        (0.32, 0.86, 0.18, 0.12),
    ];
    for (i, (x, y, rx, ry)) in rocks.iter().enumerate() {
        let jitter = ((variant * 3 + i as u32) % 5) as f32 * 0.015;
        c.blob(
            *x + jitter,
            *y,
            *rx,
            *ry,
            shade(rock, 0.9 + 0.05 * i as f32),
            variant * 10 + i as u32,
        );
    }
    if gold {
        let nugget = hex(0xf2c230);
        for (i, (x, y)) in [
            (0.5, 0.55),
            (0.68, 0.72),
            (0.38, 0.7),
            (0.6, 0.45),
            (0.8, 0.78),
        ]
        .iter()
        .enumerate()
        {
            c.blob(*x, *y, 0.06, 0.05, nugget, 90 + i as u32);
            c.ellipse(*x - 0.02, *y - 0.015, 0.018, 0.012, hex(0xfff3b0));
        }
    } else {
        for (x0, y0, x1, y1) in [(0.5, 0.45, 0.6, 0.62), (0.68, 0.7, 0.76, 0.84)] {
            c.line(x0, y0, x1, y1, 0.015, hex(0x6d6a64));
        }
    }
    c
}

fn paint_icon(r: ResourceKind) -> Canvas {
    let mut c = Canvas::new(1.0, 1.0);
    match r {
        ResourceKind::Food => {
            c.blob(0.5, 0.42, 0.18, 0.1, hex(0x3f8a32), 1);
            for (x, y) in [(0.36, 0.6), (0.62, 0.6), (0.5, 0.72), (0.5, 0.52)] {
                c.blob(x, y, 0.15, 0.15, hex(0xc4243f), 2);
                c.ellipse(x - 0.05, y - 0.05, 0.04, 0.04, hex(0xffd0d8));
            }
        }
        ResourceKind::Wood => {
            c.poly_fn(
                &[(0.1, 0.4), (0.8, 0.3), (0.85, 0.62), (0.15, 0.72)],
                |_, y| shade(hex(0x8a5a30), 1.2 - (y - 0.3)),
            );
            c.blob(0.82, 0.46, 0.12, 0.16, hex(0xd9b07a), 3);
            c.ellipse(0.82, 0.46, 0.05, 0.07, hex(0xa87c4a));
        }
        ResourceKind::Gold => {
            for (i, y) in [0.75, 0.62, 0.49, 0.36].iter().enumerate() {
                c.blob(
                    0.5,
                    *y,
                    0.32,
                    0.12,
                    shade(hex(0xf0c030), 0.9 + 0.05 * i as f32),
                    4,
                );
            }
        }
        ResourceKind::Stone => {
            c.blob(0.42, 0.6, 0.3, 0.24, hex(0xa8a49c), 5);
            c.blob(0.65, 0.45, 0.22, 0.2, hex(0xbdb9b0), 6);
        }
    }
    c
}

// ---------------------------------------------------------------------------
// Buildings
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
enum RoofStyle {
    Tiles,
    Thatch,
    Shingles,
}

fn stone_wall(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, base: C, seed: u32) {
    c.rect_fn(x0, y0, x1, y1, |x, y| {
        let row = ((y - y0) / 0.11).floor();
        let off = if row as i32 % 2 == 0 { 0.0 } else { 0.12 };
        let col = ((x - x0 + off) / 0.24).floor();
        let fy = ((y - y0) / 0.11).fract();
        let fx = ((x - x0 + off) / 0.24).fract();
        let side = 1.08 - 0.2 * (x - x0) / (x1 - x0);
        if fy < 0.14 || fx < 0.06 {
            shade(base, 0.62 * side)
        } else {
            let v = hash2(col as i32, row as i32, seed);
            shade(
                base,
                (0.86 + 0.24 * v) * side * (0.95 + 0.1 * vnoise(x * 50.0, y * 50.0, seed)),
            )
        }
    });
    c.rect(x0, y1 - 0.03, x1, y1, with_a(hex(0x000000), 0.3));
}

fn plaster_wall(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, base: C, seed: u32) {
    c.rect_fn(x0, y0, x1, y1, |x, y| {
        let side = 1.06 - 0.16 * (x - x0) / (x1 - x0);
        shade(
            base,
            side * (0.93 + 0.12 * vnoise(x * 25.0, y * 25.0, seed)),
        )
    });
    let beam = hex(0x4a3020);
    let t = 0.05;
    c.rect(x0, y0, x1, y0 + t, beam);
    c.rect(x0, y1 - t, x1, y1, beam);
    c.rect(x0, y0, x0 + t, y1, beam);
    c.rect(x1 - t, y0, x1, y1, beam);
    let mid = (x0 + x1) / 2.0;
    c.line(x0 + t, y1 - t, mid - 0.15, y0 + t, 0.04, beam);
    c.line(x1 - t, y1 - t, mid + 0.15, y0 + t, 0.04, beam);
}

fn plank_wall(c: &mut Canvas, x0: f32, y0: f32, x1: f32, y1: f32, base: C, seed: u32) {
    c.rect_fn(x0, y0, x1, y1, |x, y| {
        let plank = ((x - x0) / 0.13).floor() as i32;
        let fx = ((x - x0) / 0.13).fract();
        let side = 1.06 - 0.16 * (x - x0) / (x1 - x0);
        if fx < 0.08 {
            shade(base, 0.55)
        } else {
            let v = hash2(plank, 0, seed);
            shade(
                base,
                side * (0.85 + 0.25 * v) * (0.93 + 0.12 * vnoise(x * 8.0, y * 60.0, seed)),
            )
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn roof(
    c: &mut Canvas,
    x0: f32,
    x1: f32,
    y_eave: f32,
    y_ridge: f32,
    inset: f32,
    base: C,
    style: RoofStyle,
    seed: u32,
) {
    let pts = [
        (x0 - 0.06, y_eave),
        (x1 + 0.06, y_eave),
        (x1 - inset, y_ridge),
        (x0 + inset, y_ridge),
    ];
    let span = y_eave - y_ridge;
    c.poly_fn(&pts, |x, y| {
        let t = (y - y_ridge) / span;
        let side = 1.05 - 0.15 * (x - x0) / (x1 - x0);
        let light = (1.12 - 0.28 * t) * side;
        match style {
            RoofStyle::Tiles | RoofStyle::Shingles => {
                let rows = if matches!(style, RoofStyle::Tiles) {
                    0.1
                } else {
                    0.08
                };
                let r = ((y - y_ridge) / rows).floor();
                let fr = ((y - y_ridge) / rows).fract();
                let off = if r as i32 % 2 == 0 { 0.0 } else { 0.07 };
                let fc = ((x + off) / 0.14).fract();
                let v = hash2(((x + off) / 0.14).floor() as i32, r as i32, seed);
                let edge = if fr > 0.8 || fc < 0.06 { 0.7 } else { 1.0 };
                shade(base, light * edge * (0.9 + 0.2 * v))
            }
            RoofStyle::Thatch => {
                let streak = vnoise(x * 70.0, y * 6.0, seed);
                let band = if ((y - y_ridge) / 0.16).fract() > 0.85 {
                    0.82
                } else {
                    1.0
                };
                shade(base, light * band * (0.8 + 0.35 * streak))
            }
        }
    });
    c.rect(
        x0 + inset,
        y_ridge - 0.02,
        x1 - inset,
        y_ridge + 0.04,
        shade(base, 0.6),
    );
    c.rect(
        x0 - 0.04,
        y_eave,
        x1 + 0.04,
        y_eave + 0.05,
        with_a(hex(0x000000), 0.35),
    );
}

fn door(c: &mut Canvas, cx: f32, yb: f32, w: f32, h: f32) {
    let wood = hex(0x3a2414);
    c.rect(
        cx - w / 2.0 - 0.03,
        yb - h + w / 2.0,
        cx + w / 2.0 + 0.03,
        yb,
        hex(0x2a1a10),
    );
    c.ellipse(
        cx,
        yb - h + w / 2.0,
        w / 2.0 + 0.03,
        w / 2.0 + 0.03,
        hex(0x2a1a10),
    );
    c.paint(cx - w / 2.0, yb - h, cx + w / 2.0, yb, |x, y| {
        let top = yb - h + w / 2.0;
        let inside = y > top || ((x - cx).powi(2) + (y - top).powi(2)) <= (w / 2.0).powi(2);
        inside.then(|| {
            let seam = (((x - cx + w) / (w / 3.0)).fract() < 0.1) as i32 as f32;
            shade(wood, 1.15 - seam * 0.4)
        })
    });
}

fn window(c: &mut Canvas, cx: f32, cy: f32, s: f32) {
    c.rect(cx - s, cy - s, cx + s, cy + s, hex(0x3a2818));
    c.rect(
        cx - s * 0.72,
        cy - s * 0.72,
        cx + s * 0.72,
        cy + s * 0.72,
        hex(0x24303a),
    );
    c.rect(cx - s * 0.72, cy - s * 0.72, cx, cy, hex(0x3c4e5c));
    c.line(cx, cy - s, cx, cy + s, 0.02, hex(0x3a2818));
    c.line(cx - s, cy, cx + s, cy, 0.02, hex(0x3a2818));
}

fn flag(c: &mut Canvas, x: f32, y_top: f32, pc: C) {
    c.line(x, y_top, x, y_top + 0.6, 0.035, hex(0x3a2818));
    c.ellipse(x, y_top, 0.03, 0.03, hex(0xd9b44a));
    c.poly_fn(
        &[
            (x + 0.02, y_top + 0.03),
            (x + 0.36, y_top + 0.08),
            (x + 0.32, y_top + 0.16),
            (x + 0.36, y_top + 0.24),
            (x + 0.02, y_top + 0.22),
        ],
        |px, _| shade(pc, 1.1 - (px - x) * 0.8),
    );
}

fn banner(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, pc: C) {
    c.rect(x - 0.03, y - 0.03, x + w + 0.03, y + 0.01, hex(0x3a2818));
    c.poly_fn(
        &[
            (x, y),
            (x + w, y),
            (x + w, y + h),
            (x + w / 2.0, y + h - 0.1),
            (x, y + h),
        ],
        |px, _| shade(pc, 1.1 - 0.3 * (px - x) / w),
    );
    c.rect(x, y + 0.04, x + w, y + 0.065, hex(0xd9b44a));
}

/// Returns the canvas and its overhang (how far above the footprint it reaches).
fn paint_building(kind: BuildingKind, pc: C) -> (Canvas, f32) {
    let size = kind.stats().size as f32;
    let o = match kind {
        BuildingKind::TownHall => 1.2,
        BuildingKind::House => 0.6,
        BuildingKind::Barracks => 0.8,
        BuildingKind::Mill => 0.9,
        BuildingKind::LumberCamp | BuildingKind::MiningCamp => 0.5,
        BuildingKind::Smithy => 0.7,
        BuildingKind::Stable => 0.9,
        BuildingKind::SiegeWorkshop => 0.9,
        BuildingKind::Tower => 1.4,
        BuildingKind::Wall => 0.35,
        BuildingKind::Farm => 0.0,
    };
    let mut c = Canvas::new(size, size + o);
    let bottom = o + size - 0.05;
    match kind {
        BuildingKind::TownHall => {
            stone_wall(&mut c, 0.12, o + 1.3, 2.88, bottom, hex(0xc2b497), 1);
            roof(
                &mut c,
                0.08,
                2.92,
                o + 1.4,
                o + 0.15,
                0.45,
                hex(0x9a4630),
                RoofStyle::Tiles,
                2,
            );
            stone_wall(&mut c, 1.08, 0.75, 1.92, o + 0.95, hex(0xb5a88c), 3);
            roof(
                &mut c,
                1.0,
                2.0,
                0.85,
                0.32,
                0.5,
                hex(0x8a3d2a),
                RoofStyle::Tiles,
                4,
            );
            window(&mut c, 1.5, 1.5, 0.09);
            flag(&mut c, 1.5, 0.0, pc);
            door(&mut c, 1.5, bottom, 0.5, 0.62);
            window(&mut c, 0.55, o + 1.85, 0.1);
            window(&mut c, 2.45, o + 1.85, 0.1);
            banner(&mut c, 0.92, o + 1.52, 0.2, 0.55, pc);
            banner(&mut c, 1.88, o + 1.52, 0.2, 0.55, pc);
        }
        BuildingKind::House => {
            plaster_wall(&mut c, 0.18, o + 1.05, 1.82, bottom, hex(0xe6dcc2), 5);
            roof(
                &mut c,
                0.12,
                1.88,
                o + 1.12,
                o + 0.1,
                0.3,
                hex(0xc9a052),
                RoofStyle::Thatch,
                6,
            );
            stone_wall(&mut c, 1.32, o - 0.05, 1.52, o + 0.45, hex(0x8f8a80), 7);
            door(&mut c, 1.15, bottom, 0.3, 0.46);
            c.rect(0.98, bottom - 0.5, 1.32, bottom - 0.46, pc);
            window(&mut c, 0.55, o + 1.4, 0.1);
            flag(&mut c, 0.35, 0.0, pc);
        }
        BuildingKind::Barracks => {
            stone_wall(&mut c, 0.1, o + 1.9, 2.9, bottom, hex(0x9d968a), 8);
            plank_wall(&mut c, 0.1, o + 1.3, 2.9, o + 1.9, hex(0x7a5232), 9);
            roof(
                &mut c,
                0.05,
                2.95,
                o + 1.38,
                o + 0.12,
                0.35,
                hex(0x58627a),
                RoofStyle::Shingles,
                10,
            );
            door(&mut c, 1.5, bottom, 0.62, 0.68);
            banner(&mut c, 0.35, o + 1.38, 0.24, 0.75, pc);
            banner(&mut c, 2.41, o + 1.38, 0.24, 0.75, pc);
            // Crossed swords above the door.
            let steel = hex(0xd4d8de);
            c.line(1.3, o + 1.42, 1.7, o + 1.78, 0.04, steel);
            c.line(1.7, o + 1.42, 1.3, o + 1.78, 0.04, steel);
            c.blob(1.5, o + 1.6, 0.1, 0.1, pc, 11);
            flag(&mut c, 1.5, 0.0, pc);
        }
        BuildingKind::LumberCamp => {
            c.rect(0.2, o + 0.75, 1.8, o + 1.5, hex(0x2c1e14));
            for x in [0.22, 1.72] {
                plank_wall(&mut c, x, o + 0.75, x + 0.08, o + 1.55, hex(0x6a4528), 12);
            }
            roof(
                &mut c,
                0.1,
                1.9,
                o + 0.85,
                o + 0.0,
                0.2,
                hex(0x8a6038),
                RoofStyle::Shingles,
                13,
            );
            let end = hex(0xd8b07a);
            for (row, n, y) in [(0, 4, o + 1.72), (1, 3, o + 1.52)] {
                for i in 0..n {
                    let x = 0.5 + i as f32 * 0.24 + row as f32 * 0.12;
                    c.blob(x, y, 0.12, 0.12, hex(0x7a4e2a), 14);
                    c.ellipse(x, y, 0.08, 0.08, end);
                    c.ellipse(x, y, 0.035, 0.035, shade(end, 0.75));
                }
            }
            c.line(1.6, o + 1.3, 1.78, o + 1.85, 0.035, hex(0x6a4528));
            c.poly(
                &[(1.55, o + 1.28), (1.7, o + 1.22), (1.68, o + 1.38)],
                hex(0xb8bcc4),
            );
            flag(&mut c, 0.2, 0.0, pc);
        }
        BuildingKind::MiningCamp => {
            c.rect(0.2, o + 0.75, 1.8, o + 1.5, hex(0x2c1e14));
            stone_wall(&mut c, 0.15, o + 1.2, 0.5, o + 1.55, hex(0x8f8a80), 15);
            stone_wall(&mut c, 1.5, o + 1.2, 1.85, o + 1.55, hex(0x8f8a80), 15);
            roof(
                &mut c,
                0.1,
                1.9,
                o + 0.85,
                o + 0.0,
                0.2,
                hex(0x6d5a48),
                RoofStyle::Shingles,
                16,
            );
            // Ore cart.
            c.poly_fn(
                &[
                    (0.75, o + 1.45),
                    (1.55, o + 1.45),
                    (1.48, o + 1.78),
                    (0.82, o + 1.78),
                ],
                |x, _| shade(hex(0x6a4528), 1.1 - 0.3 * (x - 0.75)),
            );
            for (x, y, gold) in [
                (0.95, o + 1.42, false),
                (1.15, o + 1.38, true),
                (1.35, o + 1.43, false),
            ] {
                c.blob(
                    x,
                    y,
                    0.12,
                    0.08,
                    if gold { hex(0xe8b830) } else { hex(0x9a968e) },
                    17,
                );
            }
            for x in [0.92, 1.42] {
                c.blob(x, o + 1.82, 0.1, 0.1, hex(0x2a2a2a), 18);
                c.ellipse(x, o + 1.82, 0.03, 0.03, hex(0x8a8a8a));
            }
            flag(&mut c, 0.2, 0.0, pc);
        }
        BuildingKind::Mill => {
            plaster_wall(&mut c, 0.35, o + 0.95, 1.65, bottom, hex(0xe2d6b8), 19);
            roof(
                &mut c,
                0.3,
                1.7,
                o + 1.02,
                o - 0.35,
                0.62,
                hex(0xc29a4e),
                RoofStyle::Thatch,
                20,
            );
            door(&mut c, 1.0, bottom, 0.3, 0.45);
            for (x, y) in [
                (1.7, bottom - 0.1),
                (1.82, bottom - 0.05),
                (1.76, bottom - 0.25),
            ] {
                c.blob(x, y, 0.11, 0.1, hex(0xd9c79a), 21);
            }
            c.rect(0.85, bottom - 0.52, 1.15, bottom - 0.48, pc);
            c.blob(MILL_HUB.0, MILL_HUB.1, 0.07, 0.07, hex(0x4a3020), 22);
        }
        BuildingKind::Smithy => {
            stone_wall(&mut c, 0.12, o + 0.9, 1.88, bottom, hex(0x8f8a80), 31);
            stone_wall(&mut c, 1.35, 0.05, 1.7, o + 0.6, hex(0x7d7870), 32);
            c.blob(1.52, 0.05, 0.14, 0.05, hex(0xd9622a), 33);
            roof(
                &mut c,
                0.08,
                1.92,
                o + 0.95,
                o + 0.15,
                0.3,
                hex(0x4f5560),
                RoofStyle::Shingles,
                34,
            );
            // Open forge with glowing coals and an anvil.
            c.rect(0.3, bottom - 0.7, 1.0, bottom, hex(0x241810));
            c.blob(0.65, bottom - 0.15, 0.3, 0.12, hex(0xe8742a), 35);
            c.blob(0.65, bottom - 0.2, 0.15, 0.07, hex(0xffc060), 36);
            c.rect(1.25, bottom - 0.3, 1.65, bottom - 0.2, hex(0x3a3d44));
            c.rect(1.35, bottom - 0.2, 1.55, bottom, hex(0x2c2e34));
            flag(&mut c, 0.18, 0.0, pc);
        }
        BuildingKind::Stable => {
            plaster_wall(&mut c, 0.12, o + 1.1, 2.88, bottom, hex(0xb8925c), 37);
            roof(
                &mut c,
                0.08,
                2.92,
                o + 1.18,
                o + 0.1,
                0.5,
                hex(0x7a5a3a),
                RoofStyle::Thatch,
                38,
            );
            // Wide double door and hay.
            door(&mut c, 1.1, bottom, 0.95, 1.0);
            c.line(1.1, bottom - 0.5, 1.1, bottom, 0.03, hex(0x2a1a10));
            for (x, y) in [
                (2.25, bottom - 0.12),
                (2.5, bottom - 0.1),
                (2.38, bottom - 0.3),
            ] {
                c.blob(x, y, 0.2, 0.14, hex(0xd6b95a), 39);
            }
            // Fence rail.
            c.line(1.8, bottom - 0.5, 2.85, bottom - 0.5, 0.035, hex(0x5a3a22));
            c.line(1.8, bottom - 0.3, 2.85, bottom - 0.3, 0.035, hex(0x5a3a22));
            banner(&mut c, 1.62, o + 1.2, 0.2, 0.5, pc);
            flag(&mut c, 1.5, 0.0, pc);
        }
        BuildingKind::SiegeWorkshop => {
            stone_wall(&mut c, 0.12, o + 1.6, 2.88, bottom, hex(0x8a8478), 40);
            roof(
                &mut c,
                0.08,
                2.92,
                o + 1.5,
                o + 0.1,
                0.45,
                hex(0x6d5a48),
                RoofStyle::Shingles,
                41,
            );
            // Open bay with a half-built ram frame inside.
            c.rect(0.4, o + 1.5, 2.6, bottom, hex(0x2a1d14));
            for x in [0.4, 1.5, 2.6] {
                c.rect(x - 0.06, o + 1.45, x + 0.06, bottom, hex(0x5a3a22));
            }
            c.line(0.65, bottom - 0.4, 2.3, bottom - 0.45, 0.15, hex(0x8a5e34));
            c.blob(2.35, bottom - 0.45, 0.1, 0.09, hex(0x9a9ea6), 42);
            for x in [0.9, 1.9] {
                c.blob(x, bottom - 0.12, 0.13, 0.13, hex(0x3a2818), 43);
                c.ellipse(x, bottom - 0.12, 0.04, 0.04, hex(0x8a8a8a));
            }
            // Winch on the roof.
            c.blob(2.5, o + 0.1, 0.16, 0.16, hex(0x5a3a22), 44);
            c.line(2.5, o + 0.1, 2.5, o + 0.55, 0.03, hex(0xcfc7b0));
            flag(&mut c, 0.2, 0.0, pc);
        }
        BuildingKind::Tower => {
            // Tapered stone shaft with a crenellated platform and a pennant.
            let base = hex(0x9a958a);
            stone_wall(&mut c, 0.3, o - 0.4, 1.7, bottom, base, 45);
            c.poly_fn(
                &[
                    (0.12, bottom),
                    (0.3, bottom - 0.5),
                    (1.7, bottom - 0.5),
                    (1.88, bottom),
                ],
                |x, _| shade(hex(0x8a857a), 1.1 - 0.3 * (x - 0.12)),
            );
            c.rect(0.2, o - 0.55, 1.8, o - 0.35, hex(0x7d786e));
            for i in 0..4 {
                let x = 0.22 + i as f32 * 0.42;
                c.rect(x, o - 0.78, x + 0.26, o - 0.55, hex(0x8f8a80));
            }
            c.rect(0.45, o - 0.5, 1.55, o - 0.4, hex(0x2c2a28));
            window(&mut c, 1.0, o + 0.35, 0.07);
            window(&mut c, 1.0, o + 0.85, 0.07);
            door(&mut c, 1.0, bottom, 0.3, 0.42);
            flag(&mut c, 1.0, 0.0, pc);
        }
        BuildingKind::Wall => {
            stone_wall(&mut c, 0.0, o - 0.05, 1.0, bottom, hex(0x9a958a), 46);
            c.rect(0.0, o - 0.2, 1.0, o + 0.0, hex(0x7d786e));
            for x in [0.05, 0.4, 0.75] {
                c.rect(x, o - 0.32, x + 0.2, o - 0.2, hex(0x8f8a80));
            }
        }
        BuildingKind::Farm => {
            let soil = hex(0x6e4f2c);
            c.rect_fn(0.06, 0.06, 1.94, 1.94, |x, y| {
                let furrow = ((y - 0.06) / 0.22).fract();
                let f = if furrow < 0.3 { 0.78 } else { 1.0 };
                shade(soil, f * (0.9 + 0.2 * vnoise(x * 20.0, y * 20.0, 23)))
            });
            for row in 0..8 {
                let y = 0.06 + 0.22 * row as f32 + 0.15;
                for i in 0..9 {
                    let x = 0.2 + i as f32 * 0.2 + if row % 2 == 0 { 0.0 } else { 0.1 };
                    if x > 1.85 {
                        continue;
                    }
                    c.blob(x, y, 0.07, 0.06, hex(0xb8b040), 24 + i);
                    c.line(x, y - 0.06, x + 0.02, y - 0.12, 0.02, hex(0x8a9a30));
                }
            }
            let fence = hex(0x7a5232);
            for (x0, y0, x1, y1) in [
                (0.04, 0.04, 1.96, 0.04),
                (0.04, 1.96, 1.96, 1.96),
                (0.04, 0.04, 0.04, 1.96),
                (1.96, 0.04, 1.96, 1.96),
            ] {
                c.line(x0, y0, x1, y1, 0.035, fence);
            }
            for (x, y) in [(0.04, 0.04), (1.96, 0.04), (0.04, 1.96), (1.96, 1.96)] {
                c.blob(x, y, 0.05, 0.05, shade(fence, 0.8), 30);
            }
            c.ellipse(0.04, 0.04, 0.035, 0.035, pc);
        }
    }
    (c, o)
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

/// Frames in a walk cycle (frame 0 is also the idle pose).
pub const WALK_FRAMES: u8 = 4;

/// Leg swing in `-1..=1` for a walk frame: 0, +1, 0, -1.
fn stride(frame: u8) -> f32 {
    (frame as f32 / WALK_FRAMES as f32 * std::f32::consts::TAU).sin()
}

/// Returns the canvas and the entity anchor inside it (tiles).
fn paint_unit(kind: UnitKind, pc: C, frame: u8) -> (Canvas, f32, f32) {
    match kind {
        UnitKind::Rider => (paint_rider(pc, frame), 0.7, 0.95),
        UnitKind::Ram => (paint_ram(pc, frame), 0.8, 0.8),
        _ => (paint_foot_unit(kind, pc, frame), 0.45, 0.82),
    }
}

fn paint_foot_unit(kind: UnitKind, pc: C, frame: u8) -> Canvas {
    let mut c = Canvas::new(0.9, 1.0);
    let cx = 0.45;
    let skin = hex(0xe2b48c);
    let leather = hex(0x4a3020);
    let steel = hex(0xc8ccd4);
    let wood = hex(0x7a5232);
    // Walk cycle: neutral, step, neutral, step with the other leg.
    let swing = stride(frame);
    let (l1, l2) = (-0.055 * swing, 0.055 * swing);

    if kind == UnitKind::Archer {
        // Quiver on the back.
        c.poly(
            &[
                (cx - 0.2, 0.42),
                (cx - 0.12, 0.38),
                (cx - 0.04, 0.68),
                (cx - 0.12, 0.72),
            ],
            leather,
        );
        for dx in [-0.17, -0.13] {
            c.line(cx + dx, 0.4, cx + dx - 0.02, 0.32, 0.02, hex(0xeeeeee));
        }
    }
    c.rect(cx - 0.1, 0.72 + l1, cx - 0.03, 0.93 + l1, hex(0x3b2a1e));
    c.rect(cx + 0.03, 0.72 + l2, cx + 0.1, 0.93 + l2, hex(0x3b2a1e));
    c.ellipse(cx - 0.065, 0.93 + l1, 0.05, 0.025, hex(0x22160e));
    c.ellipse(cx + 0.065, 0.93 + l2, 0.05, 0.025, hex(0x22160e));

    let tunic = if kind == UnitKind::Worker {
        mix(pc, hex(0xc8b89a), 0.35)
    } else {
        pc
    };
    c.blob(cx, 0.58, 0.16, 0.19, tunic, 1);
    if matches!(kind, UnitKind::Soldier | UnitKind::Pikeman) {
        // Mail shirt over the tunic.
        c.paint(cx - 0.15, 0.44, cx + 0.15, 0.66, |x, y| {
            let (nx, ny) = ((x - cx) / 0.15, (y - 0.56) / 0.12);
            (nx * nx + ny * ny <= 1.0).then(|| {
                shade(
                    steel,
                    0.8 + 0.25 * hash2((x * 160.0) as i32, (y * 160.0) as i32, 3),
                )
            })
        });
    }
    c.rect(cx - 0.15, 0.66, cx + 0.15, 0.695, leather);
    c.blob(cx - 0.16, 0.6, 0.05, 0.05, skin, 2);
    c.blob(cx + 0.16, 0.6, 0.05, 0.05, skin, 3);
    c.blob(cx, 0.33, 0.11, 0.11, skin, 4);

    match kind {
        UnitKind::Worker => {
            c.blob(cx, 0.25, 0.09, 0.07, hex(0xd9b45a), 5);
            c.ellipse(cx, 0.28, 0.17, 0.045, hex(0xc9a24a));
            c.line(cx + 0.16, 0.66, cx + 0.3, 0.3, 0.035, wood);
            c.poly_fn(
                &[
                    (cx + 0.26, 0.27),
                    (cx + 0.38, 0.31),
                    (cx + 0.36, 0.41),
                    (cx + 0.27, 0.37),
                ],
                |x, _| shade(steel, 1.1 - (x - cx - 0.26) * 2.0),
            );
        }
        UnitKind::Soldier => {
            c.paint(cx - 0.13, 0.19, cx + 0.13, 0.34, |x, y| {
                let (nx, ny) = ((x - cx) / 0.125, (y - 0.33) / 0.13);
                (nx * nx + ny * ny <= 1.0 && y <= 0.33)
                    .then(|| shade(steel, 1.15 - 0.4 * (nx + 1.0) / 2.0))
            });
            c.line(cx + 0.02, 0.3, cx + 0.02, 0.4, 0.025, shade(steel, 0.8));
            c.line(cx + 0.17, 0.7, cx + 0.3, 0.36, 0.035, steel);
            c.line(cx + 0.12, 0.64, cx + 0.24, 0.69, 0.03, hex(0xb08a3a));
            c.blob(cx - 0.17, 0.6, 0.14, 0.16, pc, 6);
            c.paint(cx - 0.31, 0.44, cx - 0.03, 0.76, |x, y| {
                let (nx, ny) = ((x - cx + 0.17) / 0.14, (y - 0.6) / 0.16);
                let d = (nx * nx + ny * ny).sqrt();
                (d <= 1.0 && d > 0.82).then_some(hex(0xb8a060))
            });
            c.blob(cx - 0.17, 0.6, 0.04, 0.04, steel, 7);
        }
        UnitKind::Pikeman => {
            // Open helm and a long spear held upright.
            c.paint(cx - 0.12, 0.2, cx + 0.12, 0.32, |x, y| {
                let (nx, ny) = ((x - cx) / 0.12, (y - 0.32) / 0.12);
                (nx * nx + ny * ny <= 1.0 && y <= 0.32)
                    .then(|| shade(steel, 1.1 - 0.4 * (nx + 1.0) / 2.0))
            });
            c.line(cx + 0.2, 0.9, cx + 0.2, 0.0, 0.03, wood);
            c.poly(
                &[(cx + 0.2, -0.02), (cx + 0.15, 0.1), (cx + 0.25, 0.1)],
                steel,
            );
            c.blob(cx + 0.2, 0.62, 0.035, 0.035, skin, 10);
            c.rect(cx + 0.17, 0.2, cx + 0.23, 0.26, pc);
        }
        UnitKind::Rider | UnitKind::Scout | UnitKind::Ram => {}
        UnitKind::Archer => {
            c.blob(cx, 0.29, 0.13, 0.1, shade(pc, 0.7), 8);
            c.blob(cx + 0.02, 0.36, 0.07, 0.07, skin, 9);
            c.paint(cx + 0.1, 0.3, cx + 0.38, 0.82, |x, y| {
                let (dx, dy) = (x - (cx + 0.08), y - 0.56);
                let d = (dx * dx + dy * dy).sqrt();
                ((d - 0.24).abs() < 0.018 && dx > 0.1).then_some(wood)
            });
            c.line(cx + 0.26, 0.4, cx + 0.26, 0.72, 0.01, hex(0xeeeeee));
        }
    }
    c
}

fn paint_rider(pc: C, frame: u8) -> Canvas {
    let mut c = Canvas::new(1.4, 1.2);
    let coat = hex(0x7a4a2a);
    let dark = hex(0x2c1a10);
    let steel = hex(0xc8ccd4);
    let skin = hex(0xe2b48c);
    let (a, b) = (0.07 * stride(frame), -0.07 * stride(frame));
    // Far legs, body, near legs.
    for (x, off) in [(0.45, a), (0.95, b)] {
        c.line(x, 0.72, x + off, 1.02, 0.06, shade(coat, 0.7));
    }
    c.line(0.28, 0.65, 0.2, 0.8, 0.05, coat);
    c.blob(0.7, 0.68, 0.42, 0.2, coat, 1);
    for (x, off) in [(0.38, b), (1.0, a)] {
        c.line(x, 0.74, x + off, 1.04, 0.065, coat);
        c.ellipse(x + off, 1.05, 0.05, 0.025, dark);
    }
    // Neck, head, mane.
    c.poly(&[(0.95, 0.6), (1.12, 0.3), (1.25, 0.38), (1.1, 0.72)], coat);
    c.blob(1.25, 0.42, 0.12, 0.08, coat, 2);
    c.line(1.0, 0.45, 1.12, 0.3, 0.05, dark);
    c.line(0.3, 0.6, 0.18, 0.78, 0.045, dark);
    // Saddle cloth in player colour.
    c.rect(0.55, 0.5, 0.88, 0.62, pc);
    // Rider.
    c.blob(0.7, 0.4, 0.1, 0.15, pc, 3);
    c.blob(0.7, 0.2, 0.08, 0.08, skin, 4);
    c.paint(0.6, 0.08, 0.8, 0.2, |x, y| {
        let (nx, ny) = ((x - 0.7) / 0.1, (y - 0.2) / 0.12);
        (nx * nx + ny * ny <= 1.0 && y <= 0.2).then_some(steel)
    });
    c.line(0.8, 0.44, 1.3, 0.02, 0.03, hex(0x7a5232));
    c.poly(&[(1.3, 0.02), (1.22, 0.04), (1.32, -0.06)], steel);
    c
}

fn paint_ram(pc: C, frame: u8) -> Canvas {
    let mut c = Canvas::new(1.6, 1.0);
    let wood = hex(0x7a5232);
    let dark = hex(0x3a2414);
    let steel = hex(0xc8ccd4);
    // Swinging log with an iron cap.
    c.line(0.1, 0.62, 1.45, 0.58, 0.15, shade(wood, 1.1));
    c.blob(1.5, 0.58, 0.07, 0.08, steel, 1);
    // Frame posts and hide roof.
    for x in [0.35, 1.15] {
        c.rect(x - 0.04, 0.3, x + 0.04, 0.8, dark);
    }
    c.poly_fn(
        &[(0.2, 0.38), (0.55, 0.14), (1.0, 0.14), (1.3, 0.38)],
        |x, _| shade(hex(0x8a6a48), 1.15 - 0.3 * (x - 0.2)),
    );
    c.rect(0.5, 0.2, 0.9, 0.3, pc);
    // Wheels, spokes turn between frames.
    for x in [0.4, 1.15] {
        c.blob(x, 0.82, 0.13, 0.13, dark, 2);
        c.ellipse(x, 0.82, 0.04, 0.04, hex(0x8a8a8a));
        let ang = frame as f32 * 0.4;
        for k in 0..2 {
            let a = ang + k as f32 * 1.57;
            c.line(
                x - 0.11 * a.cos(),
                0.82 - 0.11 * a.sin(),
                x + 0.11 * a.cos(),
                0.82 + 0.11 * a.sin(),
                0.02,
                hex(0x8a8a8a),
            );
        }
    }
    c
}

#[cfg(test)]
mod tests {
    #[test]
    fn node_stages_follow_what_is_left() {
        use super::node_stage;
        // A tree stays a tree until little wood is left, then it is a stump.
        assert_eq!(node_stage(NodeKind::Tree, 1.0, 2), 0);
        assert_eq!(node_stage(NodeKind::Tree, 0.31, 2), 0);
        assert_eq!(node_stage(NodeKind::Tree, 0.3, 2), 1);
        // Painted nodes have one stage whatever is left.
        assert_eq!(node_stage(NodeKind::GoldMine, 0.1, 1), 0);
        // Ore splits the range evenly and never runs past the last stage.
        assert_eq!(node_stage(NodeKind::GoldMine, 1.0, 3), 0);
        assert_eq!(node_stage(NodeKind::GoldMine, 0.5, 3), 1);
        assert_eq!(node_stage(NodeKind::GoldMine, 0.0, 3), 2);
    }

    use super::*;

    /// Lays canvases side by side on white, scaled up `up` times with
    /// nearest-neighbour, bottom-aligned, and writes them as a PNG.
    fn write_sketch(canvases: Vec<Canvas>, up: usize, path: &str) {
        let frames: Vec<_> = canvases.into_iter().map(Canvas::into_rgba8).collect();
        let cell_w = frames.iter().map(|f| f.0).max().unwrap_or(1);
        let cell_h = frames.iter().map(|f| f.1).max().unwrap_or(1);
        let pad = 8;
        let (w, h) = ((cell_w + pad) * frames.len() * up, (cell_h + pad) * up);
        let mut img = Image::gen_image_color(w as u16, h as u16, WHITE);
        let data = img.get_image_data_mut();
        for (i, (fw, fh, px)) in frames.iter().enumerate() {
            let x0 = (i * (cell_w + pad) + pad / 2 + (cell_w - fw) / 2) * up;
            let y0 = (pad / 2 + cell_h - fh) * up;
            for y in 0..fh * up {
                for x in 0..fw * up {
                    let s = ((y / up) * fw + x / up) * 4;
                    let a = px[s + 3] as f32 / 255.0;
                    let c = |k: usize| (px[s + k] as f32 * a + 255.0 * (1.0 - a)) as u8;
                    // `export_png` writes rows bottom-up.
                    data[(h - 1 - (y0 + y)) * w + x0 + x] = [c(0), c(1), c(2), 255];
                }
            }
        }
        img.export_png(path);
    }

    /// Documents how full the atlas is: the web app used to crash when it
    /// overflowed. Fails loudly if the content no longer fits the first size,
    /// so the fallback to 4096 (64 MB) is a conscious choice, not a surprise.
    #[test]
    fn atlas_fits_default_size() {
        let mut world = Packer::new(ATLAS_SIZES[0], 0);
        let mut units = Packer::new(ATLAS_SIZES[0], 1);
        let mut big = Packer::new(ATLAS_SIZES[0], 2);
        pack_all(&mut world, &mut units, &mut big);
        for (name, p) in [("world", &world), ("units", &units), ("big units", &big)] {
            let fill = p.used as f32 / (p.size * p.size) as f32;
            eprintln!(
                "atlas page {name} {0}x{0}: {1:.1}% of pixels used",
                p.size,
                fill * 100.0
            );
            assert!(
                !p.overflow,
                "{name} sprites overflow the {0}x{0} page",
                p.size
            );
            assert!(fill < 0.85, "{name} page is {:.0}% full", fill * 100.0);
        }
    }

    #[test]
    fn crop_keeps_mirror_symmetry() {
        // 8x8 cell with one opaque pixel at x=2: bounds must be symmetric
        // about the centre so flip_x mirrors around the anchor.
        let mut px = vec![0u8; 8 * 8 * 4];
        px[(3 * 8 + 2) * 4 + 3] = 255;
        let (top, bottom, half) = opaque_bounds(&px, 8).unwrap();
        assert_eq!((top, bottom), (3, 3));
        assert_eq!(half, 2, "pixel 2 spans columns 2..4, 2 px from the centre");
        let mut p = Packer::new(64, 0);
        let s = p.place_cropped(8, &px, (top, bottom, half), 4.0 / PPU, 7.0 / PPU);
        assert_eq!(s.src.w, 4.0);
        assert!(
            (s.ax - 2.0 / PPU).abs() < 1e-6,
            "anchor stays on the centre"
        );
        assert!((s.ay - 4.0 / PPU).abs() < 1e-6);
    }

    /// Writes the painted art (player 0) to `assets/sketches/` as shape
    /// references for generated sprites: `unit_<kind>.png` with the 4 walk
    /// frames, `building_<kind>.png` with one building. Run with
    /// `cargo test -p realms-client --release dump_sketches -- --ignored`.
    #[test]
    #[ignore]
    fn dump_sketches() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/sketches");
        std::fs::create_dir_all(dir).unwrap();
        let pc = player_rgb(0);
        let file = |kind: &str, name: &str| {
            format!("{dir}/{kind}_{}.png", name.to_lowercase().replace(' ', ""))
        };
        for kind in UnitKind::ALL {
            let frames = (0..WALK_FRAMES)
                .map(|f| paint_unit(kind, pc, f).0)
                .collect();
            write_sketch(frames, 6, &file("unit", kind.stats().name));
        }
        for kind in BuildingKind::ALL {
            let canvas = paint_building(kind, pc).0;
            write_sketch(vec![canvas], 3, &file("building", kind.stats().name));
        }
    }
}
