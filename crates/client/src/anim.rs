//! Client-side unit animation: the sim only knows positions at 20 ticks per
//! second, so everything that makes units look alive is derived here.
//!
//! * **Render position**: units are drawn between their last two tick
//!   positions (one tick behind the sim) so movement is smooth at any frame
//!   rate instead of stepping 20 times a second.
//! * **Gait phase**: the walk cycle advances with the *distance* travelled,
//!   not with time, so feet do not slide when a group walks at a reduced pace,
//!   at another game speed, or when the unit is a rider instead of a soldier.
//! * **Stopping and starting**: the cycle finishes on a neutral frame instead
//!   of snapping, and a short grace period keeps crowd jitter from toggling
//!   between walking and idle.
//! * **Turning**: the heading is smoothed over time and the view only changes
//!   past a margin (hysteresis), so a unit does not flicker between two views
//!   on a boundary.
//! * **Pose**: small procedural bob, sway, forward lean and squash on top of
//!   the sheet frames, which hold only four poses per cycle.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use macroquad::prelude::*;
use realms_sim::math::Vec2 as WPos;
use realms_sim::world::{Order, World};
use realms_sim::{EntityId, UnitKind};

use crate::art::WALK_FRAMES;

pub type AnimMap = HashMap<EntityId, UnitAnim>;

/// Tick-to-tick movement below this (tiles) counts as standing still; crowd
/// separation pushes are smaller.
const MOVE_EPS: f32 = 0.01;
/// A jump longer than this in one frame is a teleport (spawn, leaving a
/// garrison), not movement: snap instead of gliding.
const SNAP_DIST: f32 = 1.5;
/// Ticks without movement before a unit counts as stopped (0.2 s of game time).
const STOP_TICKS: u32 = 4;
/// Heading smoothing, per second (higher = snappier turns).
const TURN_RATE: f32 = 12.0;
/// How far past the 45° sector boundary the heading must go to switch view.
const VIEW_HYSTERESIS: f32 = 0.2;
/// How fast the walk pose blends in and out, per second.
const GAIT_RATE: f32 = 9.0;
/// Frames per second used to finish a step when a unit stops.
const SETTLE_FPS: f32 = 10.0;

/// Seconds of game time for one loop of a work animation (one axe swing).
pub const WORK_CYCLE: f32 = 0.9;

/// Distance (tiles) covered by one full walk cycle, i.e. two steps. Tuned so
/// the feet roughly match the ground speed in the sheets.
pub fn cycle_len(kind: UnitKind) -> f32 {
    match kind {
        UnitKind::Rider | UnitKind::Scout => 1.3,
        // 4 frames = a quarter turn of the wheels (`recipes.py::build_ram`).
        UnitKind::Ram => 0.33,
        // Measured on the mocap walk (`tools/blender/villager.py` report): 0.58 tiles.
        UnitKind::Worker => 0.6,
        // Same body and clip as the worker (`tools/blender/footman.py` report): 0.58 tiles.
        UnitKind::Soldier => 0.58,
        // Same body and clip again (`tools/blender/pikeman.py` report): 0.58 tiles.
        UnitKind::Pikeman => 0.58,
        // Same body and clip once more (`tools/blender/archer.py` report): 0.58 tiles.
        UnitKind::Archer => 0.58,
    }
}

/// Per-unit animation state kept by the client (the sim has no facing).
#[derive(Clone, Copy, Default)]
pub struct UnitAnim {
    /// Positions at the previous and the latest sim tick seen.
    prev: WPos,
    cur: WPos,
    tick: u64,
    /// Ticks since the unit last moved.
    still_ticks: u32,
    /// Where the unit is drawn (between `prev` and `cur`).
    pub pos: WPos,
    pub facing_left: bool,
    /// Facing in eighths of a turn: 0 south (towards the camera), 2 east,
    /// 4 north, 6 west. Drives the view of sheet-based sprites.
    pub dir8: u8,
    /// Smoothed heading and the direction it is turning towards.
    heading: Vec2,
    target: Vec2,
    /// Walk cycle position in frames, `0..WALK_FRAMES`; integers are the
    /// sheet's poses (even = neutral, odd = a foot forward).
    pub walk: f32,
    pub moving: bool,
    /// 0 standing .. 1 walking, eased so the procedural pose fades.
    pub gait: f32,
    /// Seconds a unit has been drawn so far; work loops run on it.
    work_clock: f32,
    last_hp: f32,
    /// Seconds of red hit-flash left.
    pub flash: f32,
}

impl UnitAnim {
    fn new(pos: WPos, hp: f32, tick: u64) -> Self {
        Self {
            prev: pos,
            cur: pos,
            pos,
            tick,
            still_ticks: STOP_TICKS,
            last_hp: hp,
            ..Default::default()
        }
    }

    /// Horizontal part of the heading, `-1..=1` (east positive).
    pub fn heading_x(&self) -> f32 {
        self.heading.x
    }

    /// Position in a work loop, `0..1`, out of step between units (`id`).
    pub fn work_phase(&self, id: EntityId) -> f32 {
        (self.work_clock / WORK_CYCLE + id.0 as f32 * 0.37).rem_euclid(1.0)
    }

    /// Holds the facing at `dir8` (showcase scenes only).
    pub fn pin_facing(&mut self, dir8: u8) {
        self.dir8 = dir8 % 8;
        self.facing_left = (5..8).contains(&self.dir8);
    }

    /// Sheet or painter frame to show.
    pub fn frame(&self) -> u8 {
        (self.walk + 0.5) as i32 as u8 % WALK_FRAMES
    }
}

/// Procedural extras on top of the sprite frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// Vertical offset in tiles (negative = up).
    pub dy: f32,
    /// Rotation in radians around the feet (clockwise on screen).
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
}

/// Bob, sway, lean and squash for a walk phase. The sheets' neutral frames
/// (even) are the passing poses, where the body is highest; the odd frames
/// are footfalls, where it is lowest and the feet stay planted on the ground.
pub fn walk_pose(phase: f32, gait: f32, heading_x: f32) -> Pose {
    let up = 0.5 * (1.0 + (PI * phase).cos());
    let squash = (up - 0.5) * 0.05 * gait;
    Pose {
        dy: -0.05 * up * gait,
        rot: gait * (0.03 * (FRAC_PI_2 * phase).sin() + 0.05 * heading_x),
        sy: 1.0 + squash,
        sx: 1.0 - squash * 0.6,
    }
}

/// A standing unit breathes: a barely visible swell, out of step between units.
pub fn idle_pose(time: f32, seed: f32) -> Pose {
    let s = (time * 2.4 + seed).sin();
    Pose {
        dy: 0.0,
        rot: 0.0,
        sy: 1.0 + 0.012 * s,
        sx: 1.0 - 0.006 * s,
    }
}

fn dist(a: WPos, b: WPos) -> f32 {
    ((a.x - b.x).powi(2) + (a.y - b.y).powi(2)).sqrt()
}

/// Facing sector (continuous, in eighths of a turn) of a heading vector.
fn sector(h: Vec2) -> f32 {
    h.x.atan2(h.y) / FRAC_PI_4
}

/// Next view for a heading: keep `current` until the heading is clearly
/// inside another sector.
pub fn next_dir8(current: u8, heading: Vec2) -> u8 {
    let s = sector(heading);
    let diff = (s - current as f32 + 4.0).rem_euclid(8.0) - 4.0;
    if diff.abs() > 0.5 + VIEW_HYSTERESIS {
        (s.round() as i32).rem_euclid(8) as u8
    } else {
        current
    }
}

/// Advances the walk phase by the distance walked; when stopped, finishes the
/// step on the next neutral (even) frame.
pub fn advance_phase(phase: f32, walked: f32, cycle: f32, moving: bool, dt: f32) -> f32 {
    let n = WALK_FRAMES as f32;
    let next = if moving {
        phase + walked / cycle * n
    } else {
        let target = ((phase / 2.0 - 1e-3).ceil() * 2.0).max(0.0);
        (phase + dt * SETTLE_FPS).min(target)
    };
    next.rem_euclid(n)
}

/// Refreshes every unit's animation state. `dt` is frame time, `sim_dt` game
/// time (scaled by speed, zero when paused). `alpha` is how far the sim clock
/// is into the current tick (`0..1`), used to interpolate positions.
pub fn update(anims: &mut AnimMap, world: &World, dt: f32, sim_dt: f32, alpha: f32) {
    anims.retain(|id, _| world.entities.contains_key(id));
    let alpha = alpha.clamp(0.0, 1.0);
    for e in world.entities.values() {
        let Some(kind) = e.unit_kind() else { continue };
        let a = anims
            .entry(e.id)
            .or_insert_with(|| UnitAnim::new(e.pos, e.hp, world.tick));

        if a.last_hp > 0.0 && e.hp < a.last_hp - 0.01 {
            a.flash = 0.18;
        }
        a.last_hp = e.hp;
        a.flash = (a.flash - dt).max(0.0);
        // Work loops run on game time: they speed up with the game and stop on pause.
        a.work_clock = (a.work_clock + sim_dt) % 1000.0;

        // Tick bookkeeping: movement is judged per sim tick, never per frame.
        let mut snapped = false;
        if a.tick != world.tick {
            let ticks = world.tick.saturating_sub(a.tick).min(1000) as u32;
            a.tick = world.tick;
            a.prev = a.cur;
            a.cur = e.pos;
            let step = dist(a.prev, a.cur);
            if step > SNAP_DIST {
                a.prev = a.cur;
                snapped = true;
            }
            if step > MOVE_EPS {
                a.still_ticks = 0;
                a.target = vec2(a.cur.x - a.prev.x, a.cur.y - a.prev.y) / step;
            } else {
                a.still_ticks = a.still_ticks.saturating_add(ticks);
            }
        }
        a.moving = a.still_ticks < STOP_TICKS;

        // Draw position and gait.
        let old = a.pos;
        a.pos = WPos::new(
            a.prev.x + (a.cur.x - a.prev.x) * alpha,
            a.prev.y + (a.cur.y - a.prev.y) * alpha,
        );
        let walked = if snapped { 0.0 } else { dist(old, a.pos) };
        a.walk = advance_phase(a.walk, walked, cycle_len(kind), a.moving, dt);
        let goal = if a.moving { 1.0 } else { 0.0 };
        let k = 1.0 - (-GAIT_RATE * dt).exp();
        a.gait += (goal - a.gait) * k;

        // Facing: the direction of travel, or towards the work/enemy.
        if !a.moving {
            if let Order::Attack { target, .. } | Order::Gather { node: target, .. } = e.order {
                if let Some(t) = world.entities.get(&target) {
                    let d = vec2(t.pos.x - e.pos.x, t.pos.y - e.pos.y);
                    if d.length() > 0.2 {
                        a.target = d.normalize();
                    }
                }
            }
        }
        if a.target != Vec2::ZERO {
            a.heading = if a.heading == Vec2::ZERO {
                a.dir8 = (sector(a.target).round() as i32).rem_euclid(8) as u8;
                a.target
            } else {
                a.heading.lerp(a.target, 1.0 - (-TURN_RATE * dt).exp())
            };
            if a.heading.x.abs() > 0.2 {
                a.facing_left = a.heading.x < 0.0;
            }
            if a.heading.length() > 0.3 {
                a.dir8 = next_dir8(a.dir8, a.heading);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_follows_distance_not_time() {
        let cycle = cycle_len(UnitKind::Soldier);
        let one = advance_phase(0.0, cycle, cycle, true, 0.016);
        assert!(one.abs() < 1e-4 || (one - 4.0).abs() < 1e-4, "{one}");
        let half = advance_phase(0.0, cycle / 2.0, cycle, true, 0.016);
        assert!((half - 2.0).abs() < 1e-4);
        // No distance, no movement of the feet.
        assert_eq!(advance_phase(1.3, 0.0, cycle, true, 0.016), 1.3);
    }

    #[test]
    fn stopping_settles_on_a_neutral_frame() {
        let mut p = 1.0;
        for _ in 0..30 {
            p = advance_phase(p, 0.0, 0.75, false, 0.016);
        }
        assert_eq!(p, 2.0);
        // Already neutral: stays put (a hair above is pulled back).
        assert_eq!(advance_phase(0.0, 0.0, 0.75, false, 0.016), 0.0);
        assert_eq!(advance_phase(2.0001, 0.0, 0.75, false, 0.016), 2.0);
        // Past the last neutral frame it wraps to the first one.
        let mut p = 3.2;
        for _ in 0..30 {
            p = advance_phase(p, 0.0, 0.75, false, 0.016);
        }
        assert_eq!(p, 0.0);
    }

    #[test]
    fn view_switches_only_past_the_margin() {
        // Heading just over the 22.5° boundary between east (2) and
        // south-east (1) keeps the current view...
        let a = 2.0 + 0.6; // sector value
        let h = vec2((a * FRAC_PI_4).sin(), (a * FRAC_PI_4).cos());
        assert_eq!(next_dir8(2, h), 2);
        // ...but a clear turn changes it.
        let a = 2.0 + 0.9;
        let h = vec2((a * FRAC_PI_4).sin(), (a * FRAC_PI_4).cos());
        assert_eq!(next_dir8(2, h), 3);
        // Wraps around the south seam.
        let h = vec2((-0.9 * FRAC_PI_4).sin(), (-0.9 * FRAC_PI_4).cos());
        assert_eq!(next_dir8(0, h), 7);
    }

    #[test]
    fn walk_pose_is_highest_on_neutral_frames() {
        let neutral = walk_pose(0.0, 1.0, 0.0);
        let step = walk_pose(1.0, 1.0, 0.0);
        assert!(neutral.dy < step.dy, "body rises when the feet pass");
        assert_eq!(step.dy, 0.0, "feet planted on footfall frames");
        assert!(neutral.sy > step.sy);
        // Standing: the pose fades out completely.
        let rest = walk_pose(0.0, 0.0, 1.0);
        assert_eq!((rest.dy, rest.rot, rest.sy), (0.0, 0.0, 1.0));
        // Opposite footfalls sway opposite ways.
        assert!(walk_pose(1.0, 1.0, 0.0).rot > 0.0);
        assert!(walk_pose(3.0, 1.0, 0.0).rot < 0.0);
    }

    #[test]
    fn frame_rounds_to_the_nearest_pose() {
        let at = |walk| UnitAnim {
            walk,
            ..Default::default()
        };
        assert_eq!(at(0.4).frame(), 0);
        assert_eq!(at(0.6).frame(), 1);
        assert_eq!(at(3.6).frame(), 0);
    }

    /// A soldier walking across open ground, sim at 20 Hz, drawn at 60 Hz:
    /// the draw position and the gait must advance on every frame, not only
    /// on frames that happen to contain a sim tick.
    #[test]
    fn walking_is_smooth_between_sim_ticks() {
        use realms_sim::data::{BuildingKind, Stock};
        use realms_sim::map::Map;
        use realms_sim::math::TilePos;
        use realms_sim::world::{Command, DT};

        let mut w = World::new(Map::new(40, 40), &["A", "B"], Stock::new(0, 0, 0, 0));
        w.set_fog(false);
        // A far-away house for each side so the game does not end at once.
        for p in 0..2 {
            w.spawn_building(
                p,
                BuildingKind::House,
                TilePos::new(36, 36 - 30 * p as i32),
                true,
            )
            .unwrap();
        }
        let id = w.spawn_unit(0, UnitKind::Soldier, WPos::new(5.5, 20.5));
        w.issue(
            0,
            Command::Move {
                units: vec![id],
                target: WPos::new(30.5, 20.5),
            },
        )
        .unwrap();

        let (frame_dt, mut acc) = (1.0 / 60.0, 0.0);
        let mut anims = AnimMap::new();
        let mut last = None;
        let mut steps = Vec::new();
        let mut phases = Vec::new();
        for f in 0..180 {
            acc += frame_dt;
            while acc >= DT {
                w.step();
                acc -= DT;
            }
            update(&mut anims, &w, frame_dt, frame_dt, acc / DT);
            let a = anims[&id];
            // Skip the first tick while the interpolation is primed.
            if f >= 10 {
                if let Some((x, ph)) = last {
                    steps.push(a.pos.x - x);
                    phases.push((a.walk - ph + 4.0) % 4.0);
                }
            }
            last = Some((a.pos.x, a.walk));
            if f >= 10 {
                assert!(a.moving, "frame {f}: flickered to idle");
            }
        }
        let speed = UnitKind::Soldier.stats().speed;
        let per_frame = speed * frame_dt;
        for (i, d) in steps.iter().enumerate() {
            assert!(
                (d - per_frame).abs() < per_frame * 0.35,
                "frame {i}: moved {d}, expected about {per_frame}"
            );
        }
        // Gait: every frame advances, at about the same rate.
        let want = per_frame / cycle_len(UnitKind::Soldier) * WALK_FRAMES as f32;
        for (i, d) in phases.iter().enumerate() {
            assert!((d - want).abs() < want * 0.35, "frame {i}: phase +{d}");
        }

        // Arrive and stand: the cycle ends on a neutral frame.
        for _ in 0..900 {
            acc += frame_dt;
            while acc >= DT {
                w.step();
                acc -= DT;
            }
            update(&mut anims, &w, frame_dt, frame_dt, acc / DT);
        }
        let a = anims[&id];
        assert!(!a.moving && a.gait < 0.01);
        assert!(a.walk == 0.0 || a.walk == 2.0, "stopped at {}", a.walk);
    }
}
