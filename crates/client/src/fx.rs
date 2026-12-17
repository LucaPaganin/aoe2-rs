//! Client-only visual effects: particles (smoke, dust, sparks, chips),
//! fading corpses and building rubble. The simulation knows nothing about
//! these; they are derived each frame by watching what changes in the world.

use std::collections::{HashMap, HashSet};

use macroquad::prelude::*;
use macroquad::rand::gen_range;
use realms_sim::data::{BuildingKind, ResourceKind};
use realms_sim::math::{TilePos, Vec2 as WPos};
use realms_sim::world::{Order, World};
use realms_sim::{Age, EntityId, UnitKind};

use crate::anim::AnimMap;
use crate::sound::Sfx;
use crate::{Camera, TOP_BAR};

const MAX_PARTICLES: usize = 1500;
/// Lifetime of the effect a sim attack creates (`world.rs`).
const EFFECT_TTL: f32 = 0.25;
const CORPSE_LIFE: f32 = 4.0;
const RUBBLE_LIFE: f32 = 14.0;

#[derive(Clone, Copy)]
pub struct Particle {
    pub pos: WPos,
    /// Height above the ground in tiles.
    pub z: f32,
    pub vel: WPos,
    pub vz: f32,
    pub ttl: f32,
    pub life: f32,
    pub size: f32,
    pub grow: f32,
    pub gravity: f32,
    pub color: Color,
}

pub struct Corpse {
    pub pos: WPos,
    pub kind: UnitKind,
    pub owner: u8,
    pub flip: bool,
    pub age: f32,
}

pub struct Rubble {
    pub rect: (f32, f32, f32, f32),
    pub seed: u32,
    pub age: f32,
}

struct SeenUnit {
    kind: UnitKind,
    owner: u8,
    pos: WPos,
    flip: bool,
}

struct SeenBuilding {
    kind: BuildingKind,
    rect: (f32, f32, f32, f32),
}

#[derive(Default)]
pub struct Fx {
    pub particles: Vec<Particle>,
    pub corpses: Vec<Corpse>,
    pub rubble: Vec<Rubble>,
    units: HashMap<EntityId, SeenUnit>,
    buildings: HashMap<EntityId, SeenBuilding>,
    /// Sounds to play this frame, with the place they come from (if any).
    pub events: Vec<(Sfx, Option<WPos>)>,
    primed: bool,
    age: Option<Age>,
    hp_me: HashMap<EntityId, f32>,
    done_me: HashSet<EntityId>,
    alert_cooldown: f32,
    announced: bool,
}

/// What `Fx::update` needs to know about the current frame.
pub struct Frame<'a> {
    pub world: &'a World,
    pub anim: &'a AnimMap,
    pub cam: &'a Camera,
    pub me: u8,
    pub reveal: bool,
    /// Simulated seconds that passed this frame (0 while paused).
    pub sim_dt: f32,
}

fn rand_unit() -> f32 {
    gen_range(-1.0, 1.0)
}

fn near_view(cam: &Camera, p: WPos) -> bool {
    let s = cam.to_screen(p);
    s.x > -80.0 && s.x < screen_width() + 80.0 && s.y > TOP_BAR - 100.0 && s.y < screen_height()
}

/// Smoke source above a building, as an offset from the footprint's top-left
/// in tiles, plus puffs per second.
fn chimney(kind: BuildingKind) -> Option<((f32, f32), f32)> {
    match kind {
        BuildingKind::House => Some(((1.42, -0.62), 0.6)),
        BuildingKind::Smithy => Some(((1.52, -0.65), 2.5)),
        _ => None,
    }
}

impl Fx {
    pub fn emit(&mut self, p: Particle) {
        if self.particles.len() < MAX_PARTICLES {
            self.particles.push(p);
        }
    }

    fn puff(&mut self, pos: WPos, z: f32, color: Color, size: f32, life: f32) {
        self.emit(Particle {
            pos,
            z,
            vel: WPos::new(rand_unit() * 0.15, rand_unit() * 0.05),
            vz: 0.25 + gen_range(0.0, 0.2),
            ttl: life,
            life,
            size,
            grow: size * 1.6,
            gravity: 0.0,
            color,
        });
    }

    fn spark(&mut self, pos: WPos, z: f32, color: Color, speed: f32, life: f32) {
        self.emit(Particle {
            pos,
            z,
            vel: WPos::new(rand_unit() * speed, rand_unit() * speed * 0.4),
            vz: gen_range(0.4, 1.2) * speed,
            ttl: life,
            life,
            size: 0.035,
            grow: -0.02,
            gravity: 3.0,
            color,
        });
    }

    pub fn update(&mut self, f: &Frame) {
        let dt = f.sim_dt;
        let vision = &f.world.vision[f.me as usize];
        let visible = |p: WPos| f.reveal || vision.is_visible(TilePos::from_vec(p));

        // Deaths and destroyed buildings: things we saw last frame that are gone.
        let gone: Vec<EntityId> = self
            .units
            .keys()
            .filter(|id| !f.world.entities.contains_key(id))
            .copied()
            .collect();
        // A unit that walked into a building is out of `entities` but alive:
        // it must not get a death sound, dust or corpse.
        let sheltered: std::collections::BTreeSet<EntityId> = if gone.is_empty() {
            Default::default()
        } else {
            f.world
                .entities
                .values()
                .flat_map(|b| b.garrison.iter().map(|u| u.id))
                .collect()
        };
        for id in gone {
            if let Some(u) = self.units.remove(&id) {
                if sheltered.contains(&id) {
                    continue;
                }
                if visible(u.pos) {
                    self.events.push((Sfx::Death, Some(u.pos)));
                    for _ in 0..4 {
                        self.puff(
                            WPos::new(u.pos.x, u.pos.y + 0.1),
                            0.0,
                            Color::new(0.7, 0.62, 0.5, 0.4),
                            0.07,
                            0.8,
                        );
                    }
                    self.corpses.push(Corpse {
                        pos: u.pos,
                        kind: u.kind,
                        owner: u.owner,
                        flip: u.flip,
                        age: 0.0,
                    });
                }
            }
        }
        let gone: Vec<EntityId> = self
            .buildings
            .keys()
            .filter(|id| !f.world.entities.contains_key(id))
            .copied()
            .collect();
        for id in gone {
            if let Some(b) = self.buildings.remove(&id) {
                let centre = WPos::new(b.rect.0 + b.rect.2 / 2.0, b.rect.1 + b.rect.3 / 2.0);
                if visible(centre) {
                    self.events.push((Sfx::Crash, Some(centre)));
                    self.rubble.push(Rubble {
                        rect: b.rect,
                        seed: (b.rect.0 as u32).wrapping_mul(31) ^ (b.rect.1 as u32),
                        age: 0.0,
                    });
                    let n = (b.rect.2 * b.rect.3 * 5.0) as usize;
                    for _ in 0..n {
                        let p = WPos::new(
                            b.rect.0 + gen_range(0.0, b.rect.2),
                            b.rect.1 + gen_range(0.0, b.rect.3),
                        );
                        self.puff(p, 0.2, Color::new(0.62, 0.58, 0.52, 0.55), 0.18, 2.2);
                    }
                    for _ in 0..n {
                        let p = WPos::new(
                            b.rect.0 + gen_range(0.0, b.rect.2),
                            b.rect.1 + gen_range(0.0, b.rect.3),
                        );
                        let c = if b.kind == BuildingKind::House {
                            Color::new(0.55, 0.38, 0.2, 1.0)
                        } else {
                            Color::new(0.5, 0.48, 0.45, 1.0)
                        };
                        self.spark(p, 0.3, c, 1.2, 0.9);
                    }
                }
            }
        }

        // Our own milestones: trained units, finished buildings, new ages,
        // attacks on us, and the end of the game.
        let me = f.me;
        self.alert_cooldown = (self.alert_cooldown - dt).max(0.0);
        for e in f.world.entities.values().filter(|e| e.owner == Some(me)) {
            let old = self.hp_me.insert(e.id, e.hp);
            if old.is_some_and(|o| e.hp < o - 0.01) && self.alert_cooldown <= 0.0 && self.primed {
                self.events.push((Sfx::Horn, None));
                self.alert_cooldown = 12.0;
            }
            if e.unit_kind().is_some() {
                if !self.units.contains_key(&e.id) && self.primed {
                    self.events.push((Sfx::Trained, None));
                }
            } else if e.is_complete() && self.done_me.insert(e.id) && self.primed {
                self.events.push((Sfx::Built, None));
            }
        }
        self.hp_me.retain(|id, _| f.world.entities.contains_key(id));
        let age = f.world.players[me as usize].age;
        if self.age.is_some_and(|a| a != age) {
            self.events.push((Sfx::Fanfare, None));
        }
        self.age = Some(age);
        if let (Some(w), false) = (f.world.winner, self.announced) {
            self.announced = true;
            self.events
                .push((if w == me { Sfx::Victory } else { Sfx::Defeat }, None));
        }
        self.primed = true;

        // Refresh what we know about the world.
        for e in f.world.entities.values() {
            if let Some(k) = e.unit_kind() {
                let flip = f.anim.get(&e.id).is_some_and(|a| a.facing_left);
                self.units.insert(
                    e.id,
                    SeenUnit {
                        kind: k,
                        owner: e.owner.unwrap_or(0),
                        pos: e.pos,
                        flip,
                    },
                );
            } else if let Some(k) = e.building_kind() {
                if k != BuildingKind::Farm && e.is_complete() {
                    let r = e.rect;
                    self.buildings.entry(e.id).or_insert(SeenBuilding {
                        kind: k,
                        rect: (r.x as f32, r.y as f32, r.w as f32, r.h as f32),
                    });
                }
            }
        }

        if dt > 0.0 {
            self.spawn_ambient(f, &visible);
            self.spawn_impacts(f, &visible);
        }

        // Age everything.
        for c in &mut self.corpses {
            c.age += dt;
        }
        self.corpses.retain(|c| c.age < CORPSE_LIFE);
        for r in &mut self.rubble {
            r.age += dt;
        }
        self.rubble.retain(|r| r.age < RUBBLE_LIFE);
        for p in &mut self.particles {
            p.ttl -= dt;
            p.pos.x += p.vel.x * dt;
            p.pos.y += p.vel.y * dt;
            p.vz -= p.gravity * dt;
            p.z = (p.z + p.vz * dt).max(0.0);
            p.size = (p.size + p.grow * dt).max(0.0);
        }
        self.particles.retain(|p| p.ttl > 0.0);
    }

    /// Smoke, dust, work debris: things that happen continuously.
    fn spawn_ambient(&mut self, f: &Frame, visible: &impl Fn(WPos) -> bool) {
        let dt = f.sim_dt;
        for e in f.world.entities.values() {
            if let Some(k) = e.building_kind() {
                if let (Some((off, rate)), true) = (chimney(k), e.is_complete()) {
                    let p = WPos::new(e.rect.x as f32 + off.0, e.rect.y as f32 + off.1);
                    if near_view(f.cam, p) && visible(e.pos) && gen_range(0.0, 1.0) < rate * dt {
                        let smoke = if k == BuildingKind::Smithy {
                            Color::new(0.3, 0.28, 0.28, 0.65)
                        } else {
                            Color::new(0.85, 0.85, 0.85, 0.55)
                        };
                        self.puff(p, 0.45, smoke, 0.07, 2.2);
                        if k == BuildingKind::Smithy && gen_range(0.0, 1.0) < 0.3 {
                            self.spark(p, 0.45, Color::new(1.0, 0.65, 0.2, 1.0), 0.5, 0.7);
                        }
                    }
                }
                continue;
            }
            let Some(kind) = e.unit_kind() else { continue };
            if !near_view(f.cam, e.pos) || !visible(e.pos) {
                continue;
            }
            let moving = f.anim.get(&e.id).is_some_and(|a| a.moving);
            let feet = WPos::new(e.pos.x, e.pos.y + 0.12);
            if moving {
                let rate = match kind {
                    UnitKind::Rider | UnitKind::Scout | UnitKind::Ram => 5.0,
                    _ => 1.8,
                };
                if gen_range(0.0, 1.0) < rate * dt {
                    self.puff(feet, 0.0, Color::new(0.72, 0.66, 0.52, 0.3), 0.045, 0.6);
                }
                continue;
            }
            let dir = if f.anim.get(&e.id).is_some_and(|a| a.facing_left) {
                -1.0
            } else {
                1.0
            };
            match e.order {
                Order::Gather {
                    resource,
                    node,
                    returning: false,
                } => {
                    if gen_range(0.0, 1.0) < 4.0 * dt {
                        let at = f
                            .world
                            .entities
                            .get(&node)
                            .map(|n| {
                                WPos::new(
                                    e.pos.x * 0.35 + n.pos.x * 0.65,
                                    e.pos.y * 0.35 + n.pos.y * 0.65,
                                )
                            })
                            .unwrap_or(feet);
                        let (c, z) = match resource {
                            ResourceKind::Wood => (Color::new(0.65, 0.45, 0.25, 1.0), 0.4),
                            ResourceKind::Gold => (Color::new(1.0, 0.85, 0.3, 1.0), 0.25),
                            ResourceKind::Stone => (Color::new(0.7, 0.7, 0.72, 1.0), 0.25),
                            ResourceKind::Food => (Color::new(0.8, 0.3, 0.3, 1.0), 0.3),
                        };
                        self.spark(at, z, c, 0.7, 0.55);
                        match resource {
                            ResourceKind::Wood => self.events.push((Sfx::Chop, Some(at))),
                            ResourceKind::Gold | ResourceKind::Stone => {
                                self.events.push((Sfx::Mine, Some(at)))
                            }
                            ResourceKind::Food => {}
                        }
                    }
                }
                Order::Build { .. } if gen_range(0.0, 1.0) < 5.0 * dt => {
                    let at = WPos::new(e.pos.x + 0.3 * dir, e.pos.y);
                    self.spark(at, 0.3, Color::new(0.75, 0.6, 0.38, 1.0), 0.7, 0.5);
                    self.puff(at, 0.1, Color::new(0.75, 0.68, 0.55, 0.3), 0.05, 0.6);
                    self.events.push((Sfx::Hammer, Some(at)));
                }
                _ => {}
            }
        }
    }

    /// Sparks where attacks land, spawned once per sim effect.
    fn spawn_impacts(&mut self, f: &Frame, visible: &impl Fn(WPos) -> bool) {
        for fx in &f.world.effects {
            // Melee hits land immediately, arrows when their flight ends.
            let fresh = fx.ttl > EFFECT_TTL - f.sim_dt - 1e-3;
            let landing = fx.ttl <= f.sim_dt + 1e-3;
            if !visible(fx.to) {
                continue;
            }
            if fx.ranged && fresh {
                self.events.push((Sfx::Shoot, Some(fx.from)));
            }
            if (fx.ranged && !landing) || (!fx.ranged && !fresh) {
                continue;
            }
            if !fx.ranged {
                self.events.push((Sfx::Hit, Some(fx.to)));
            }
            for _ in 0..3 {
                self.spark(fx.to, 0.35, Color::new(1.0, 0.9, 0.6, 1.0), 0.9, 0.35);
            }
            self.puff(fx.to, 0.3, Color::new(0.8, 0.75, 0.65, 0.3), 0.04, 0.4);
        }
    }
}

/// Draws particles, in screen space on top of the world.
pub fn draw_particles(fx: &Fx, cam: &Camera) {
    let t = cam.tile_px();
    for p in &fx.particles {
        let s = cam.to_screen(p.pos) - vec2(0.0, p.z * t);
        if s.x < -20.0 || s.x > screen_width() + 20.0 || s.y < 0.0 || s.y > screen_height() {
            continue;
        }
        let k = (p.ttl / p.life).clamp(0.0, 1.0);
        let mut c = p.color;
        c.a *= k.sqrt();
        draw_circle(s.x, s.y, (p.size * t).max(0.8), c);
    }
}

/// Dark scorched ground where a building stood.
pub fn draw_rubble(fx: &Fx, cam: &Camera) {
    let t = cam.tile_px();
    for r in &fx.rubble {
        let alpha = if r.age > RUBBLE_LIFE - 4.0 {
            ((RUBBLE_LIFE - r.age) / 4.0).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (x, y, w, h) = r.rect;
        let mut s = r.seed.wrapping_mul(2654435761).wrapping_add(7);
        let mut next = || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            (s % 1000) as f32 / 1000.0
        };
        let c = cam.to_screen(WPos::new(x + w / 2.0, y + h / 2.0));
        draw_ellipse(
            c.x,
            c.y,
            w * t * 0.5,
            h * t * 0.42,
            0.0,
            Color::new(0.12, 0.1, 0.08, 0.45 * alpha),
        );
        for i in 0..(w * h * 3.0) as usize + 4 {
            let p = cam.to_screen(WPos::new(x + next() * w, y + next() * h));
            let shade = 0.28 + 0.25 * next();
            let size = (0.07 + 0.09 * next()) * t;
            let col = if i % 3 == 0 {
                Color::new(shade * 1.2, shade * 0.85, shade * 0.55, alpha)
            } else {
                Color::new(shade, shade, shade * 0.95, alpha)
            };
            draw_rectangle(p.x - size / 2.0, p.y - size / 2.0, size, size * 0.7, col);
        }
    }
}
