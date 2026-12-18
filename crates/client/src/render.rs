//! Drawing: world, HUD and minimap, using the procedural sprites in `art`.

use macroquad::prelude::*;
use realms_sim::data::{BuildingKind, NodeKind, ResourceKind, FARM_FOOD};
use realms_sim::map::Terrain;
use realms_sim::math::{TilePos, Vec2 as WPos};
use realms_sim::world::{Entity, EntityKind, Order, World, DT};
use realms_sim::UnitKind;

use crate::anim::{self, idle_pose, walk_pose};
use crate::art::{self, Sprite, MILL_HUB};
use crate::fx;
use crate::sheets::WorkKind;
use crate::{Action, Button, Camera, Game, Icon, Mode, MINIMAP, PANEL_H, TOP_BAR};

const PANEL_BG: Color = Color::new(0.16, 0.12, 0.08, 0.97);
const PANEL_EDGE: Color = Color::new(0.62, 0.48, 0.26, 1.0);
const BUTTON_BG: Color = Color::new(0.27, 0.21, 0.14, 1.0);
const BUTTON_W: f32 = 124.0;
const BUTTON_H: f32 = 48.0;

pub use crate::anim::AnimMap;

pub fn player_color(p: Option<u8>) -> Color {
    match p {
        Some(p) => art::to_color(art::player_rgb(p)),
        None => GRAY,
    }
}

fn resource_color(r: ResourceKind) -> Color {
    match r {
        ResourceKind::Food => Color::new(0.85, 0.25, 0.40, 1.0),
        ResourceKind::Wood => Color::new(0.55, 0.36, 0.18, 1.0),
        ResourceKind::Gold => Color::new(0.95, 0.78, 0.20, 1.0),
        ResourceKind::Stone => Color::new(0.65, 0.65, 0.68, 1.0),
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn darker(c: Color, f: f32) -> Color {
    Color::new(c.r * f, c.g * f, c.b * f, c.a)
}

fn bar(x: f32, y: f32, w: f32, frac: f32, color: Color) {
    draw_rectangle(
        x - 1.0,
        y - 1.0,
        w + 2.0,
        6.0,
        Color::new(0.0, 0.0, 0.0, 0.75),
    );
    draw_rectangle(x, y, w * frac.clamp(0.0, 1.0), 4.0, color);
    draw_rectangle(x, y, w * frac.clamp(0.0, 1.0), 1.5, with_alpha(WHITE, 0.25));
}

fn hp_color(frac: f32) -> Color {
    if frac > 0.6 {
        Color::new(0.35, 0.85, 0.3, 1.0)
    } else if frac > 0.3 {
        Color::new(0.95, 0.8, 0.2, 1.0)
    } else {
        Color::new(0.9, 0.2, 0.15, 1.0)
    }
}

fn centered_text(text: &str, x: f32, y: f32, size: u16, color: Color) {
    let d = measure_text(text, None, size, 1.0);
    draw_text(
        text,
        x - d.width / 2.0,
        y + d.offset_y / 2.0,
        size as f32,
        color,
    );
}

fn shadow_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(text, x + 1.0, y + 1.0, size, Color::new(0.0, 0.0, 0.0, 0.7));
    draw_text(text, x, y, size, color);
}

/// Draws `sprite` so that its anchor lands on `anchor` (world tiles).
fn draw_sprite(game: &Game, sprite: &Sprite, anchor: WPos, tint: Color, flip: bool) {
    draw_sprite_rot(game, sprite, anchor, tint, flip, 0.0);
}

/// Like `draw_sprite`, tilted by `rot` radians (clockwise) around the anchor.
fn draw_sprite_rot(game: &Game, sprite: &Sprite, anchor: WPos, tint: Color, flip: bool, rot: f32) {
    draw_sprite_xf(game, sprite, anchor, tint, flip, rot, (1.0, 1.0));
}

/// Like `draw_sprite_rot`, also scaling the sprite around its anchor (squash
/// and stretch keep the feet where they are).
fn draw_sprite_xf(
    game: &Game,
    sprite: &Sprite,
    anchor: WPos,
    tint: Color,
    flip: bool,
    rot: f32,
    (sx, sy): (f32, f32),
) {
    let t = game.cam.tile_px();
    let tl = game.cam.to_screen(WPos::new(
        anchor.x - sprite.ax * sx,
        anchor.y - sprite.ay * sy,
    ));
    let pivot = game.cam.to_screen(anchor);
    draw_texture_ex(
        game.art.texture(sprite),
        tl.x,
        tl.y,
        tint,
        DrawTextureParams {
            dest_size: Some(vec2(sprite.w * t * sx, sprite.h * t * sy)),
            source: Some(sprite.src),
            flip_x: flip,
            rotation: rot,
            pivot: Some(pivot),
            ..Default::default()
        },
    );
}

/// Draws the bottom `frac` of a sprite (buildings rising during construction).
fn draw_sprite_partial(game: &Game, sprite: &Sprite, anchor: WPos, frac: f32, tint: Color) {
    let t = game.cam.tile_px();
    let frac = frac.clamp(0.0, 1.0);
    let tl = game
        .cam
        .to_screen(WPos::new(anchor.x - sprite.ax, anchor.y - sprite.ay));
    let hidden = sprite.h * (1.0 - frac);
    let src = Rect::new(
        sprite.src.x,
        sprite.src.y + sprite.src.h * (1.0 - frac),
        sprite.src.w,
        sprite.src.h * frac,
    );
    draw_texture_ex(
        game.art.texture(sprite),
        tl.x,
        tl.y + hidden * t,
        tint,
        DrawTextureParams {
            dest_size: Some(vec2(sprite.w * t, sprite.h * frac * t)),
            source: Some(src),
            ..Default::default()
        },
    );
}

pub fn draw(game: &mut Game) {
    let dt = get_frame_time().min(0.1);
    // How far the sim clock is into the current tick: units are drawn between
    // their last two tick positions.
    game.perf.mark("update");
    let sim_dt = if game.paused || game.world.winner.is_some() {
        0.0
    } else {
        dt * game.speed()
    };
    anim::update(&mut game.anim, &game.world, dt, sim_dt, game.acc / DT);
    for &(id, dir) in &game.pins {
        if let Some(a) = game.anim.get_mut(&id) {
            a.pin_facing(dir);
        }
    }
    game.perf.mark("anim");
    game.fx.update(&fx::Frame {
        world: &game.world,
        anim: &game.anim,
        cam: &game.cam,
        me: game.me,
        reveal: game.reveal_all,
        sim_dt,
    });
    game.perf.mark("fx");
    let listener = game
        .cam
        .to_world(vec2(screen_width() / 2.0, TOP_BAR + Camera::view_h() / 2.0));
    let now = get_time();
    match &mut game.sound {
        Some(s) => {
            for (sfx, at) in game.fx.events.drain(..) {
                s.play(sfx, at, listener, now);
            }
        }
        None => game.fx.events.clear(),
    }
    game.fog.update(
        &game.world,
        game.me,
        game.reveal_all,
        get_frame_time().min(0.1),
    );
    game.perf.mark("sound+fog-update");
    clear_background(Color::new(0.05, 0.06, 0.05, 1.0));
    draw_terrain(game);
    game.perf.mark("terrain");
    fx::draw_rubble(&game.fx, &game.cam);
    draw_corpses(game);
    game.perf.mark("rubble+corpses");
    let drawn = draw_entities(game);
    game.perf.count("entities", drawn);
    game.perf.mark("entities");
    fx::draw_particles(&game.fx, &game.cam);
    game.fog.draw(&game.cam);
    draw_effects(game);
    draw_overlays(game);
    game.perf.mark("particles+fog+fx");
    draw_top_bar(game);
    draw_panel(game);
    draw_banner(game);
    game.perf.mark("ui");
}

fn draw_terrain(game: &Game) {
    let map = &game.world.map;
    let tl = game.cam.to_screen(WPos::new(0.0, 0.0));
    let t = game.cam.tile_px();
    draw_texture_ex(
        &game.art.terrain,
        tl.x,
        tl.y,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(map.width as f32 * t, map.height as f32 * t)),
            ..Default::default()
        },
    );
    // Gentle water shimmer.
    let time = get_time() as f32;
    let a = game.cam.to_world(vec2(0.0, TOP_BAR));
    let b = game
        .cam
        .to_world(vec2(screen_width(), screen_height() - PANEL_H));
    for y in (a.y.floor() as i32).max(0)..(b.y.ceil() as i32).min(map.height) {
        for x in (a.x.floor() as i32).max(0)..(b.x.ceil() as i32).min(map.width) {
            if map.terrain(TilePos::new(x, y)) != Terrain::Water {
                continue;
            }
            let phase = (x * 13 + y * 7) as f32;
            let k = ((time * 0.9 + phase).sin() * 0.5 + 0.5).powi(6);
            if k > 0.05 {
                let p = game.cam.to_screen(WPos::new(
                    x as f32 + 0.3,
                    y as f32 + 0.5 + (phase % 3.0) * 0.1,
                ));
                draw_line(
                    p.x,
                    p.y,
                    p.x + t * 0.35,
                    p.y,
                    1.5,
                    Color::new(0.85, 0.95, 1.0, 0.35 * k),
                );
            }
        }
    }
}

fn on_screen(p: Vec2, margin: f32) -> bool {
    p.x > -margin
        && p.y > TOP_BAR - margin
        && p.x < screen_width() + margin
        && p.y < screen_height() - PANEL_H + margin * 2.0
}

/// Where an entity is drawn: units are interpolated between sim ticks.
fn draw_pos(game: &Game, e: &Entity) -> WPos {
    game.anim.get(&e.id).map_or(e.pos, |a| a.pos)
}

/// Draws everything on screen; returns how many entities were drawn.
fn draw_entities(game: &Game) -> usize {
    let cam = &game.cam;
    let t = cam.tile_px();
    let world = &game.world;

    // What the player can see right now, plus last-seen ghosts of buildings and
    // resources that are currently hidden by the fog.
    let real = world
        .entities
        .values()
        .filter(|e| game.sees(e))
        .map(|e| (e, false));
    let remembered = (!game.reveal_all)
        .then(|| &world.vision[game.me as usize].ghosts)
        .into_iter()
        .flat_map(|g| g.values())
        .filter(|g| !world.entities.get(&g.id).is_some_and(|e| game.sees(e)))
        .map(|g| (g, true));

    // Painter's algorithm: flat farms first, then everything by its base line.
    let mut list: Vec<(f32, &Entity, bool)> = real
        .chain(remembered)
        .filter(|(e, _)| on_screen(cam.to_screen(draw_pos(game, e)), t * 3.0))
        .map(|(e, ghost)| {
            let key = match e.kind {
                EntityKind::Building(BuildingKind::Farm) => -1.0,
                EntityKind::Building(_) => (e.rect.y + e.rect.h) as f32 - 0.05,
                EntityKind::Node(_) => e.pos.y + 0.3,
                EntityKind::Unit(_) => draw_pos(game, e).y + 0.3,
            };
            (key, e, ghost)
        })
        .collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.id.cmp(&b.1.id)));

    // Ground decorations (selection rings, shadows) under everything.
    for (_, e, _) in &list {
        let selected = game.selection.contains(&e.id);
        match e.kind {
            EntityKind::Unit(_) => {
                let at = draw_pos(game, e);
                let p = cam.to_screen(WPos::new(at.x, at.y + 0.12));
                draw_ellipse(
                    p.x,
                    p.y,
                    t * 0.24,
                    t * 0.09,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.3),
                );
                if selected {
                    draw_ellipse_lines(
                        p.x,
                        p.y,
                        t * 0.3,
                        t * 0.13,
                        0.0,
                        2.0,
                        Color::new(0.4, 1.0, 0.4, 0.95),
                    );
                }
            }
            EntityKind::Building(k) if k != BuildingKind::Farm => {
                let r = e.rect;
                let c = cam.to_screen(WPos::new(
                    r.x as f32 + r.w as f32 * 0.58,
                    (r.y + r.h) as f32 - 0.12,
                ));
                draw_ellipse(
                    c.x,
                    c.y,
                    r.w as f32 * t * 0.6,
                    r.h as f32 * t * 0.16,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.22),
                );
                if !e.is_complete() {
                    let s = cam.to_screen(WPos::new(r.x as f32, r.y as f32));
                    draw_rectangle(
                        s.x,
                        s.y,
                        r.w as f32 * t,
                        r.h as f32 * t,
                        Color::new(0.45, 0.35, 0.2, 0.55),
                    );
                }
            }
            EntityKind::Node(k) => {
                // The 3D node images plant their base on the entity position,
                // so the contact shadow sits right there (not below it: a
                // shadow that is lower than the base makes the object float).
                let (dy, rx, ry) = match k {
                    NodeKind::Tree => (0.03, 0.30, 0.10),
                    NodeKind::Berries => (0.05, 0.34, 0.12),
                    NodeKind::GoldMine | NodeKind::StoneMine => (0.10, 0.50, 0.17),
                };
                let p = cam.to_screen(WPos::new(e.pos.x, e.pos.y + dy));
                draw_ellipse(
                    p.x,
                    p.y,
                    t * rx,
                    t * ry,
                    0.0,
                    Color::new(0.0, 0.0, 0.0, 0.28),
                );
            }
            _ => {}
        }
        if selected && e.unit_kind().is_none() {
            let r = e.rect;
            let c = cam.to_screen(r.center());
            draw_ellipse_lines(
                c.x,
                c.y + r.h as f32 * t * 0.25,
                r.w as f32 * t * 0.62,
                r.h as f32 * t * 0.38,
                0.0,
                2.0,
                Color::new(0.4, 1.0, 0.4, 0.95),
            );
        }
    }

    for (_, e, _) in &list {
        match e.kind {
            EntityKind::Node(k) => draw_node(game, e, k),
            EntityKind::Building(k) => draw_building(game, e, k),
            EntityKind::Unit(k) => draw_unit(game, e, k),
        }
    }

    // Bars and rally flags on top of all sprites.
    for (_, e, ghost) in &list {
        if *ghost {
            continue; // remembered structures show no live status
        }
        let selected = game.selection.contains(&e.id);
        match e.kind {
            EntityKind::Unit(k) => {
                if selected || e.hp < e.max_hp {
                    let p = cam.to_screen(draw_pos(game, e));
                    // riders sit above the horse: the bar goes over the rider's head, not on it
                    let up = if matches!(k, UnitKind::Rider | UnitKind::Scout) {
                        0.98
                    } else {
                        0.72
                    };
                    bar(
                        p.x - t * 0.25,
                        p.y - t * up,
                        t * 0.5,
                        e.hp / e.max_hp,
                        hp_color(e.hp / e.max_hp),
                    );
                }
            }
            EntityKind::Building(k) => {
                let r = e.rect;
                let s = cam.to_screen(WPos::new(r.x as f32, r.y as f32));
                let w = r.w as f32 * t;
                let top = s.y - game.art.buildings[&(k, e.owner.unwrap_or(0))].ay * t;
                if !e.is_complete() {
                    bar(
                        s.x + w * 0.15,
                        s.y + r.h as f32 * t - 10.0,
                        w * 0.7,
                        e.progress,
                        Color::new(0.4, 0.75, 1.0, 1.0),
                    );
                } else {
                    if !e.queue.is_empty() {
                        bar(
                            s.x + w * 0.15,
                            s.y + r.h as f32 * t - 10.0,
                            w * 0.7,
                            e.train_timer / e.queue[0].stats().train_time,
                            ORANGE,
                        );
                    }
                    if let Some((res, done)) = e.research {
                        bar(
                            s.x + w * 0.15,
                            s.y + r.h as f32 * t - 17.0,
                            w * 0.7,
                            done / res.time(),
                            Color::new(0.75, 0.55, 1.0, 1.0),
                        );
                    }
                }
                if e.is_complete() && !e.garrison.is_empty() && e.owner == Some(game.me) {
                    // Units sheltering inside are out of sight: show how many.
                    let label = format!("{}", e.garrison.len());
                    let d = measure_text(&label, None, 18, 1.0);
                    let (bx, by) = (s.x + w * 0.5, s.y + r.h as f32 * t - 4.0);
                    draw_rectangle(
                        bx - d.width * 0.5 - 6.0,
                        by - 15.0,
                        d.width + 12.0,
                        20.0,
                        Color::new(0.05, 0.07, 0.12, 0.8),
                    );
                    shadow_text(&label, bx - d.width * 0.5, by, 18.0, WHITE);
                }
                if selected || (e.hp < e.max_hp && e.is_complete()) {
                    bar(
                        s.x + w * 0.1,
                        top - 6.0,
                        w * 0.8,
                        e.hp / e.max_hp,
                        hp_color(e.hp / e.max_hp),
                    );
                }
                if selected {
                    if let Some(rally) = e.rally {
                        draw_rally(game, e.pos, rally);
                    }
                }
            }
            EntityKind::Node(_) => {}
        }
    }
    list.len()
}

fn draw_rally(game: &Game, from: WPos, rally: WPos) {
    let a = game.cam.to_screen(from);
    let rp = game.cam.to_screen(rally);
    let steps = (a.distance(rp) / 10.0) as i32;
    for i in 0..steps {
        if i % 2 == 0 {
            let p0 = a + (rp - a) * (i as f32 / steps as f32);
            let p1 = a + (rp - a) * ((i + 1) as f32 / steps as f32);
            draw_line(p0.x, p0.y, p1.x, p1.y, 1.5, with_alpha(WHITE, 0.6));
        }
    }
    draw_line(
        rp.x,
        rp.y,
        rp.x,
        rp.y - 18.0,
        2.0,
        Color::new(0.3, 0.2, 0.1, 1.0),
    );
    let pc = player_color(Some(game.me));
    draw_triangle(
        vec2(rp.x + 1.0, rp.y - 18.0),
        vec2(rp.x + 13.0, rp.y - 14.0),
        vec2(rp.x + 1.0, rp.y - 9.0),
        pc,
    );
}

fn draw_node(game: &Game, e: &Entity, k: NodeKind) {
    let full = k.initial_amount();
    let sprite = game.art.node(k, e.id.0, (e.amount / full).clamp(0.0, 1.0));
    // Depleting nodes shrink a little.
    let fade = if k == NodeKind::Tree {
        1.0
    } else {
        0.75 + 0.25 * (e.amount / full).clamp(0.0, 1.0)
    };
    let tint = Color::new(fade, fade, fade, 1.0);
    draw_sprite(
        game,
        sprite,
        e.pos,
        tint,
        e.id.0.is_multiple_of(2) && k == NodeKind::Tree,
    );
}

fn draw_building(game: &Game, e: &Entity, k: BuildingKind) {
    let owner = e.owner.unwrap_or(0);
    let sprite = &game.art.buildings[&(k, owner)];
    let anchor = WPos::new(e.rect.x as f32, e.rect.y as f32);
    if !e.is_complete() {
        // Foundation, then the building rising out of it, then the scaffolding
        // around it, which fades away at the very end.
        draw_foundation(game, e);
        draw_sprite_partial(
            game,
            sprite,
            anchor,
            0.12 + 0.88 * e.progress,
            Color::new(1.0, 0.95, 0.85, 0.92),
        );
        match game.art.scaffolds.get(&k.stats().size) {
            Some(scaffold) => {
                let a = ((1.0 - e.progress) / SCAFFOLD_FADE).clamp(0.0, 1.0);
                draw_sprite(game, scaffold, anchor, Color::new(1.0, 1.0, 1.0, a), false);
            }
            None => draw_scaffold(game, e),
        }
        return;
    }
    let tint = if k == BuildingKind::Farm {
        let ripe = (e.amount / FARM_FOOD).clamp(0.0, 1.0);
        Color::new(0.75 + 0.25 * ripe, 0.7 + 0.3 * ripe, 0.6 + 0.4 * ripe, 1.0)
    } else {
        WHITE
    };
    draw_sprite(game, sprite, anchor, tint, false);
    if k == BuildingKind::Mill {
        draw_sails(game, anchor, sprite.ay);
    }
}

/// Share of the work, at the end, over which the scaffolding fades out.
const SCAFFOLD_FADE: f32 = 0.2;

/// Packed earth where a building is going up.
fn draw_foundation(game: &Game, e: &Entity) {
    let t = game.cam.tile_px();
    let r = e.rect;
    let s = game.cam.to_screen(WPos::new(r.x as f32, r.y as f32));
    let (w, h) = (r.w as f32 * t, r.h as f32 * t);
    draw_rectangle(s.x, s.y, w, h, Color::new(0.33, 0.24, 0.15, 0.85));
    draw_rectangle_lines(s.x, s.y, w, h, 2.0, Color::new(0.2, 0.14, 0.08, 0.9));
}

/// Fallback scaffolding (lines) for sizes without an image.
fn draw_scaffold(game: &Game, e: &Entity) {
    let t = game.cam.tile_px();
    let r = e.rect;
    let s = game.cam.to_screen(WPos::new(r.x as f32, r.y as f32));
    let (w, h) = (r.w as f32 * t, r.h as f32 * t);
    let wood = Color::new(0.55, 0.38, 0.2, 0.95);
    let height = h * (0.3 + 0.5 * (1.0 - e.progress));
    for i in 0..=r.w {
        let x = s.x + w * i as f32 / r.w as f32;
        draw_line(x, s.y + h, x, s.y + h - height, 2.5, wood);
    }
    for j in 1..3 {
        let y = s.y + h - height * j as f32 / 3.0;
        draw_line(s.x, y, s.x + w, y, 2.0, wood);
    }
}

fn draw_sails(game: &Game, anchor: WPos, overhang: f32) {
    let t = game.cam.tile_px();
    let hub = game.cam.to_screen(WPos::new(
        anchor.x + MILL_HUB.0,
        anchor.y - overhang + MILL_HUB.1,
    ));
    let angle = get_time() as f32 * 0.7;
    let cloth = Color::new(0.92, 0.88, 0.78, 0.95);
    let frame = Color::new(0.35, 0.22, 0.12, 1.0);
    for i in 0..4 {
        let a = angle + i as f32 * std::f32::consts::FRAC_PI_2;
        let dir = vec2(a.cos(), a.sin());
        let normal = vec2(-dir.y, dir.x);
        let (r0, r1, wd) = (0.15 * t, 0.85 * t, 0.17 * t);
        let p0 = hub + dir * r0;
        let p1 = hub + dir * r1;
        draw_triangle(p0, p1, p1 + normal * wd, cloth);
        draw_triangle(p0, p1 + normal * wd, p0 + normal * wd, cloth);
        draw_line(hub.x, hub.y, p1.x, p1.y, 0.05 * t, frame);
        draw_line(
            p1.x,
            p1.y,
            p1.x + normal.x * wd,
            p1.y + normal.y * wd,
            0.03 * t,
            frame,
        );
    }
    draw_circle(hub.x, hub.y, 0.07 * t, frame);
}

fn draw_unit(game: &Game, e: &Entity, k: UnitKind) {
    let owner = e.owner.unwrap_or(0);
    let anim = game.anim.get(&e.id).copied().unwrap_or_default();
    // Half of the workers are women (variant 1 of the worker sheets), by entity id.
    let variant = if k == UnitKind::Worker {
        (e.id.0 % 2) as u8
    } else {
        0
    };
    let (mut sprite, mut flip) =
        game.art
            .unit_v(k, variant, owner, anim.dir8, anim.facing_left, anim.frame());
    // Poses: strikes are driven by the attack cooldown (1 right after a hit,
    // counting down to 0 when ready again); work is a looping swing.
    let dir = if anim.facing_left { -1.0 } else { 1.0 };
    let time = get_time() as f32;
    let seed = e.id.0 as f32 * 1.7;
    let attacking = matches!(e.order, Order::Attack { .. }) && !anim.moving;
    let gathering = matches!(
        e.order,
        Order::Gather {
            returning: false,
            ..
        }
    ) && !anim.moving;
    let building = matches!(e.order, Order::Build { .. }) && !anim.moving;
    // A work sheet, when there is one, replaces the walk frame and the lean.
    let work_kind = match e.order {
        Order::Gather {
            node,
            resource,
            returning: false,
        } if !anim.moving => match resource {
            ResourceKind::Wood => Some(WorkKind::Chop),
            ResourceKind::Gold | ResourceKind::Stone => Some(WorkKind::Mine),
            // Food comes from berry bushes or from a farm (a building).
            ResourceKind::Food => match game.world.entities.get(&node).map(|n| &n.kind) {
                Some(EntityKind::Building(_)) => Some(WorkKind::Farm),
                _ => Some(WorkKind::Forage),
            },
        },
        Order::Build { .. } if !anim.moving => Some(WorkKind::Build),
        Order::Attack { .. } if !anim.moving => Some(WorkKind::Attack),
        // Standing still: units with an idle strip (the riders) breathe and move the head
        _ if !anim.moving && e.carrying.is_none() => Some(WorkKind::Idle),
        _ => None,
    };
    // A strike strip follows the attack cooldown (blow at 1, ready again at 0);
    // work strips loop on the work clock.
    let work_phase = if work_kind == Some(WorkKind::Attack) {
        let ready = (e.cooldown / k.stats().cooldown).clamp(0.0, 1.0);
        (1.0 - ready).min(0.999)
    } else if work_kind == Some(WorkKind::Idle) {
        // slow: one breath every 2.6 s, out of step between units
        (time / 2.6 + e.id.0 as f32 * 0.37).rem_euclid(1.0)
    } else {
        anim.work_phase(e.id)
    };
    let work_sheet = work_kind.and_then(|w| {
        game.art
            .work_frame(k, variant, w, owner, anim.dir8, work_phase)
    });
    if let Some((s, f)) = work_sheet {
        (sprite, flip) = (s, f);
    }
    // A unit carrying a load shows it in its arms (drawn in the sprite): the
    // walk frame is swapped for the carry strip of that resource.
    if work_sheet.is_none() {
        if let Some((res, amount)) = e.carrying {
            let load = match res {
                ResourceKind::Wood => WorkKind::Carry,
                ResourceKind::Food => WorkKind::CarryFood,
                ResourceKind::Gold => WorkKind::CarryGold,
                ResourceKind::Stone => WorkKind::CarryStone,
            };
            if amount > 0.5 {
                if let Some((s, f)) =
                    game.art
                        .carry_frame(k, variant, load, owner, anim.dir8, anim.frame())
                {
                    (sprite, flip) = (s, f);
                }
            }
        }
    }
    let (mut lean, mut lunge) = (0.0f32, 0.0f32);
    if attacking && e.cooldown > 0.0 && work_sheet.is_none() {
        let phase = (e.cooldown / k.stats().cooldown).clamp(0.0, 1.0);
        let strike = phase.powi(3);
        let windup = (1.0 - phase).powi(4);
        match k {
            UnitKind::Archer => lean = -0.18 * strike + 0.05 * windup,
            UnitKind::Ram => lunge = 0.28 * strike - 0.06 * windup,
            UnitKind::Rider | UnitKind::Scout => {
                lean = 0.22 * strike - 0.2 * windup;
                lunge = 0.1 * strike;
            }
            _ => {
                lean = 0.5 * strike - 0.18 * windup;
                lunge = 0.06 * strike;
            }
        }
    } else if gathering && k == UnitKind::Worker && work_sheet.is_none() {
        lean = 0.3 * (time * 7.0 + seed).sin();
        lunge = 0.02 * (time * 7.0 + seed).sin().max(0.0);
    } else if building && work_sheet.is_none() {
        lean = 0.25 * (time * 10.0 + seed).sin().abs();
    }
    // Walking and standing get a procedural pose on top of the sheet frame;
    // work and fighting poses above replace it.
    let acting = attacking || gathering || building;
    let pose = if acting {
        anim::Pose {
            dy: 0.0,
            rot: 0.0,
            sx: 1.0,
            sy: 1.0,
        }
    } else if anim.gait > 0.02 {
        walk_pose(anim.walk, anim.gait, anim.heading_x())
    } else {
        idle_pose(time, seed)
    };
    let rot = lean * dir + pose.rot;
    let pos = anim.pos;
    let bob = pose.dy;
    let anchor = WPos::new(pos.x + lunge * dir, pos.y + 0.12 + bob);
    let flash = anim.flash / 0.18;
    let tint = Color::new(1.0, 1.0 - 0.55 * flash, 1.0 - 0.55 * flash, 1.0);
    let size = 1.0;
    draw_sprite_xf(
        game,
        sprite,
        anchor,
        tint,
        flip,
        rot,
        (pose.sx * size, pose.sy * size),
    );
}

/// Fallen units: topple backwards, lie still, then fade out.
fn draw_corpses(game: &Game) {
    for c in &game.fx.corpses {
        let side = if c.flip { 6 } else { 2 };
        let alpha = if c.age > 2.2 {
            1.0 - (c.age - 2.2) / (4.0 - 2.2)
        } else {
            1.0
        }
        .clamp(0.0, 1.0);
        let anchor = WPos::new(c.pos.x, c.pos.y + 0.12);
        // A death strip (the body falls and lies down) when the unit has one.
        if let Some((sprite, flip)) = game.art.work_frame(
            c.kind,
            0,
            WorkKind::Death,
            c.owner,
            side,
            (c.age / 0.8).min(0.999),
        ) {
            draw_sprite_rot(
                game,
                sprite,
                anchor,
                Color::new(1.0, 1.0, 1.0, alpha),
                flip,
                0.0,
            );
            continue;
        }
        let (sprite, _) = game.art.unit(c.kind, c.owner, side, c.flip, 0);
        let fall = (c.age / 0.35).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - fall) * (1.0 - fall);
        let dir = if c.flip { -1.0 } else { 1.0 };
        let shade = 1.0 - 0.3 * eased;
        draw_sprite_rot(
            game,
            sprite,
            anchor,
            Color::new(shade, shade, shade, alpha),
            c.flip,
            -dir * 1.45 * eased,
        );
    }
}

fn draw_effects(game: &Game) {
    let cam = &game.cam;
    let t = cam.tile_px();
    let vision = &game.world.vision[game.me as usize];
    for fx in &game.world.effects {
        if !game.reveal_all
            && !vision.is_visible(TilePos::from_vec(fx.from))
            && !vision.is_visible(TilePos::from_vec(fx.to))
        {
            continue;
        }
        let a = cam.to_screen(fx.from);
        let b = cam.to_screen(fx.to);
        let k = 1.0 - fx.ttl / 0.25;
        if fx.ranged {
            // The arrow leaves the bow at shoulder height (0.62 tile, the archer sprite's bow hand) and
            // comes down on the target's chest; the same arrow as in the archer sheets: wood shaft,
            // steel head, three pale vanes (two show from the side).
            let arc = |k: f32| {
                let p = a + (b - a) * k;
                let height = 0.62 * (1.0 - k) + 0.30 * k + (k * std::f32::consts::PI).sin() * 0.5;
                p - vec2(0.0, height * t)
            };
            let head = arc(k);
            let tail = arc((k - 0.08).max(0.0));
            let d = (head - tail).normalize_or_zero();
            let len = 0.35 * t; // 0.78 m
            let tail = head - d * len;
            let n = vec2(-d.y, d.x);
            let wood = Color::new(0.62, 0.45, 0.25, 1.0);
            let thick = (0.03 * t).max(1.5);
            draw_line(tail.x, tail.y, head.x, head.y, thick, wood);
            let vane = Color::new(0.96, 0.95, 0.92, 1.0);
            for sgn in [-1.0f32, 1.0] {
                let root = tail + d * (0.08 * t);
                let tip = tail + d * (0.01 * t) + n * (sgn * 0.045 * t);
                draw_line(root.x, root.y, tip.x, tip.y, thick, vane);
            }
            let steel = Color::new(0.70, 0.69, 0.67, 1.0);
            let base = head - d * (0.05 * t);
            draw_triangle(
                head + d * (0.03 * t),
                base + n * (0.022 * t),
                base - n * (0.022 * t),
                steel,
            );
        } else {
            let alpha = fx.ttl * 4.0;
            let p = b - vec2(0.0, 0.25 * t);
            for i in 0..4 {
                let ang = i as f32 * 1.57 + k * 2.0;
                let r = (0.08 + 0.15 * k) * t;
                draw_line(
                    p.x,
                    p.y,
                    p.x + ang.cos() * r,
                    p.y + ang.sin() * r,
                    2.0,
                    Color::new(1.0, 0.95, 0.7, alpha),
                );
            }
        }
    }
    for m in &game.markers {
        let p = cam.to_screen(m.pos);
        let k = m.ttl / 0.6;
        draw_ellipse_lines(
            p.x,
            p.y,
            (1.2 - k) * 0.5 * t,
            (1.2 - k) * 0.22 * t,
            0.0,
            2.0,
            with_alpha(m.color, k),
        );
    }
}

fn draw_overlays(game: &Game) {
    let t = game.cam.tile_px();
    if let Some(start) = game.drag_start {
        let m: Vec2 = mouse_position().into();
        if start.distance(m) >= 5.0 {
            let (x, y) = (start.x.min(m.x), start.y.min(m.y));
            let (w, h) = ((start.x - m.x).abs(), (start.y - m.y).abs());
            draw_rectangle(x, y, w, h, Color::new(0.4, 1.0, 0.4, 0.1));
            draw_rectangle_lines(x, y, w, h, 1.5, Color::new(0.5, 1.0, 0.5, 0.9));
        }
    }
    if let Mode::Place(kind) = game.mode {
        let tile = game.placement_tile(kind);
        let ok = game.world.can_place_for(game.me, kind, tile);
        let size = kind.stats().size;
        let s = game.cam.to_screen(WPos::new(tile.x as f32, tile.y as f32));
        let c = if ok {
            Color::new(0.3, 1.0, 0.3, 0.28)
        } else {
            Color::new(1.0, 0.2, 0.2, 0.35)
        };
        draw_rectangle(s.x, s.y, size as f32 * t, size as f32 * t, c);
        let sprite = &game.art.buildings[&(kind, game.me)];
        let tint = if ok {
            Color::new(0.85, 1.0, 0.85, 0.7)
        } else {
            Color::new(1.0, 0.6, 0.6, 0.6)
        };
        draw_sprite(
            game,
            sprite,
            WPos::new(tile.x as f32, tile.y as f32),
            tint,
            false,
        );
    }
    let hint = match game.mode {
        Mode::Place(k) => Some(format!(
            "Place {} — left click to build (Shift = keep placing), right click / Esc to cancel",
            k.stats().name
        )),
        Mode::AttackMove => Some("Attack-move — left click a destination".to_string()),
        Mode::Rally => Some("Set rally point — left click".to_string()),
        Mode::Normal => None,
    };
    if let Some(h) = hint {
        shadow_text(&h, 12.0, screen_height() - PANEL_H - 12.0, 20.0, WHITE);
    }
}

fn draw_icon(game: &Game, sprite: &Sprite, x: f32, y: f32, size: f32) {
    let scale = size / sprite.w.max(sprite.h);
    draw_texture_ex(
        game.art.texture(sprite),
        x + (size - sprite.w * scale) / 2.0,
        y + (size - sprite.h * scale) / 2.0,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(sprite.w * scale, sprite.h * scale)),
            source: Some(sprite.src),
            ..Default::default()
        },
    );
}

fn draw_top_bar(game: &Game) {
    draw_rectangle(0.0, 0.0, screen_width(), TOP_BAR, PANEL_BG);
    draw_line(0.0, TOP_BAR, screen_width(), TOP_BAR, 2.0, PANEL_EDGE);
    let p = &game.world.players[game.me as usize];
    let mut x = 10.0;
    for r in ResourceKind::ALL {
        draw_icon(game, &game.art.icons[&r], x, 3.0, 22.0);
        shadow_text(&format!("{}", p.stock.get(r)), x + 27.0, 20.0, 22.0, WHITE);
        x += 100.0;
    }
    let pop = format!(
        "Pop {}/{}",
        game.world.pop_used(game.me),
        game.world.pop_cap(game.me)
    );
    let housed = game.world.pop_used(game.me) >= game.world.pop_cap(game.me);
    shadow_text(
        &pop,
        x + 10.0,
        20.0,
        22.0,
        if housed { ORANGE } else { WHITE },
    );

    shadow_text(
        p.age.name(),
        x + 110.0,
        20.0,
        22.0,
        Color::new(1.0, 0.85, 0.4, 1.0),
    );

    let secs = game.world.elapsed_seconds() as u32;
    let mut right = format!("{:02}:{:02}  x{}", secs / 60, secs % 60, game.speed());
    if game.paused {
        right.push_str("  PAUSED");
    }
    let d = measure_text(&right, None, 20, 1.0);
    shadow_text(&right, screen_width() - d.width - 12.0, 19.0, 20.0, WHITE);
}

fn buttons_origin() -> Vec2 {
    vec2(330.0, screen_height() - PANEL_H + 12.0)
}

fn button_rect(i: usize) -> Rect {
    let o = buttons_origin();
    let cols = 5;
    Rect::new(
        o.x + (i % cols) as f32 * (BUTTON_W + 6.0),
        o.y + (i / cols) as f32 * (BUTTON_H + 6.0),
        BUTTON_W,
        BUTTON_H,
    )
}

pub fn button_at(buttons: &[Button], p: Vec2) -> Option<Action> {
    buttons
        .iter()
        .enumerate()
        .find(|(i, _)| button_rect(*i).contains(p))
        .map(|(_, b)| b.action)
}

fn order_text(o: &Order) -> &'static str {
    match o {
        Order::Idle => "Idle",
        Order::Move { .. } => "Moving",
        Order::AttackMove { .. } => "Attack-moving",
        Order::Attack { .. } => "Attacking",
        Order::Gather {
            returning: true, ..
        } => "Returning resources",
        Order::Gather { .. } => "Gathering",
        Order::Build { .. } => "Building",
        Order::Garrison { .. } => "Entering building",
        Order::Deposit { .. } => "Returning resources",
        Order::Follow { .. } => "Following",
    }
}

fn portrait(game: &Game, e: &Entity) -> Option<Sprite> {
    match e.kind {
        EntityKind::Unit(k) => Some(*game.art.unit(k, e.owner.unwrap_or(0), 0, false, 0).0),
        EntityKind::Building(k) => game.art.buildings.get(&(k, e.owner.unwrap_or(0))).copied(),
        EntityKind::Node(k) => Some(*game.art.node(k, e.id.0, 1.0)),
    }
}

fn draw_panel(game: &mut Game) {
    let top = screen_height() - PANEL_H;
    draw_rectangle(0.0, top, screen_width(), PANEL_H, PANEL_BG);
    for i in 0..6 {
        let y = top + 8.0 + i as f32 * 27.0;
        draw_line(
            0.0,
            y,
            screen_width(),
            y,
            1.0,
            Color::new(0.0, 0.0, 0.0, 0.12),
        );
    }
    draw_line(0.0, top, screen_width(), top, 3.0, PANEL_EDGE);
    draw_line(
        0.0,
        top + 3.0,
        screen_width(),
        top + 3.0,
        1.0,
        Color::new(0.0, 0.0, 0.0, 0.5),
    );

    // Selection info.
    let world = &game.world;
    let x = 12.0;
    let mut y = top + 28.0;
    let sel: Vec<&Entity> = game
        .selection
        .iter()
        .filter_map(|id| world.entities.get(id))
        .collect();
    match sel.as_slice() {
        [] => {
            shadow_text("Nothing selected", x, y, 22.0, LIGHTGRAY);
            y += 26.0;
            draw_text(
                "Drag to select units, right click to command.",
                x,
                y,
                16.0,
                GRAY,
            );
            draw_text(
                ". idle worker   Space home   P pause   +/- speed",
                x,
                y + 20.0,
                16.0,
                GRAY,
            );
        }
        [e] => {
            let (name, owner) = match e.kind {
                EntityKind::Unit(k) => (k.stats().name, e.owner),
                EntityKind::Building(k) => (k.stats().name, e.owner),
                EntityKind::Node(k) => (k.name(), None),
            };
            draw_rectangle(x, top + 14.0, 64.0, 64.0, Color::new(0.0, 0.0, 0.0, 0.3));
            draw_rectangle_lines(x, top + 14.0, 64.0, 64.0, 1.5, PANEL_EDGE);
            if let Some(s) = portrait(game, e) {
                draw_icon(game, &s, x + 4.0, top + 18.0, 56.0);
            }
            let tx = x + 76.0;
            shadow_text(name, tx, y, 24.0, WHITE);
            if let Some(o) = owner {
                draw_text(
                    &world.players[o as usize].name,
                    tx + 150.0,
                    y,
                    18.0,
                    player_color(Some(o)),
                );
            }
            y += 24.0;
            if !game.sees(e) {
                draw_text("Out of sight - last seen", tx, y, 18.0, LIGHTGRAY);
            } else if e.node_kind().is_some() {
                draw_text(format!("Remaining: {:.0}", e.amount), tx, y, 20.0, WHITE);
            } else {
                draw_text(
                    format!("HP {:.0}/{:.0}", e.hp.max(0.0), e.max_hp),
                    tx,
                    y,
                    18.0,
                    WHITE,
                );
                bar(
                    tx + 100.0,
                    y - 9.0,
                    120.0,
                    e.hp / e.max_hp,
                    hp_color(e.hp / e.max_hp),
                );
                y += 34.0;
                let info = if let Some(k) = e.unit_kind() {
                    let o = e.owner.unwrap_or(0);
                    let (am, ap) = world.unit_armor(o, k);
                    let mut s = format!(
                        "Attack {:.0}  Range {}  Armor {:.0}/{:.0}  ·  {}",
                        world.unit_attack(o, k),
                        world.unit_range(o, k),
                        am,
                        ap,
                        order_text(&e.order)
                    );
                    if let Some((r, a)) = e.carrying {
                        s.push_str(&format!("\nCarrying {:.0} {}", a, r.name()));
                    }
                    s
                } else if !e.is_complete() {
                    format!("Under construction {:.0}%", e.progress * 100.0)
                } else if e.building_kind() == Some(BuildingKind::Farm) {
                    format!("Food left {:.0}", e.amount)
                } else if let Some(cap) = e
                    .building_kind()
                    .map(|k| k.stats().garrison)
                    .filter(|&c| c > 0 && e.research.is_none() && e.queue.is_empty())
                {
                    format!("Garrison {}/{}", e.garrison.len(), cap)
                } else if let Some((res, _)) = e.research {
                    let mut s = format!("Researching: {}", res.name());
                    if !e.queue.is_empty() {
                        let names: Vec<&str> = e.queue.iter().map(|u| u.stats().name).collect();
                        s.push_str(&format!("\nTraining: {}", names.join(", ")));
                    }
                    s
                } else if !e.queue.is_empty() {
                    let names: Vec<&str> = e.queue.iter().map(|u| u.stats().name).collect();
                    format!("Training: {}", names.join(", "))
                } else {
                    String::new()
                };
                for (i, line) in info.lines().enumerate() {
                    draw_text(line, x, y + i as f32 * 20.0, 18.0, LIGHTGRAY);
                }
                if e.is_complete() && !e.queue.is_empty() {
                    bar(
                        x,
                        y + 50.0,
                        290.0,
                        e.train_timer / e.queue[0].stats().train_time,
                        ORANGE,
                    );
                }
                if let Some((res, done)) = e.research.filter(|_| e.is_complete()) {
                    bar(
                        x,
                        y + 38.0,
                        290.0,
                        done / res.time(),
                        Color::new(0.75, 0.55, 1.0, 1.0),
                    );
                }
            }
        }
        many => {
            shadow_text(&format!("{} units", many.len()), x, y, 24.0, WHITE);
            let mut ix = x;
            let iy = y + 12.0;
            for k in UnitKind::ALL {
                let n = many.iter().filter(|e| e.unit_kind() == Some(k)).count();
                if n > 0 {
                    let s = *game.art.unit(k, game.me, 0, false, 0).0;
                    draw_icon(game, &s, ix, iy, 48.0);
                    shadow_text(&format!("x{n}"), ix + 34.0, iy + 48.0, 20.0, WHITE);
                    ix += 80.0;
                }
            }
        }
    }

    // Buttons.
    let stock = world.players[game.me as usize].stock;
    let mouse: Vec2 = mouse_position().into();
    for (i, b) in game.buttons().iter().enumerate() {
        let r = button_rect(i);
        let affordable = match b.action {
            Action::Build(k) => stock.covers(&k.stats().cost),
            Action::Train(u) => stock.covers(&u.stats().cost),
            Action::Research(res) => stock.covers(&res.cost()),
            _ => true,
        } && b.lock.is_none();
        let hover = r.contains(mouse);
        draw_rectangle(
            r.x,
            r.y,
            r.w,
            r.h,
            if hover {
                darker(BUTTON_BG, 1.45)
            } else {
                BUTTON_BG
            },
        );
        draw_rectangle(r.x, r.y, r.w, 2.0, with_alpha(WHITE, 0.08));
        draw_rectangle_lines(
            r.x,
            r.y,
            r.w,
            r.h,
            1.5,
            if hover { WHITE } else { PANEL_EDGE },
        );
        let icon = b.icon.and_then(|ic| match ic {
            Icon::Building(k) => game.art.buildings.get(&(k, game.me)).copied(),
            Icon::Unit(k) => Some(*game.art.unit(k, game.me, 0, false, 0).0),
        });
        let text_x = if let Some(s) = icon {
            draw_icon(game, &s, r.x + 3.0, r.y + 4.0, 40.0);
            r.x + 46.0
        } else {
            r.x + 8.0
        };
        let c = if affordable {
            WHITE
        } else {
            Color::new(0.85, 0.45, 0.4, 1.0)
        };
        draw_text(b.label, text_x, r.y + 19.0, 16.0, c);
        let detail = b
            .lock
            .map(str::to_string)
            .unwrap_or_else(|| b.detail.clone());
        draw_text(&detail, text_x, r.y + 38.0, 15.0, LIGHTGRAY);
        draw_rectangle(
            r.x + r.w - 17.0,
            r.y + 3.0,
            14.0,
            15.0,
            Color::new(0.0, 0.0, 0.0, 0.4),
        );
        draw_text(b.key_name, r.x + r.w - 14.0, r.y + 15.0, 15.0, YELLOW);
    }

    if let Some(b) = game
        .buttons()
        .iter()
        .enumerate()
        .find(|(i, _)| button_rect(*i).contains(mouse))
        .map(|(_, b)| b)
    {
        if !b.hint.is_empty() {
            let d = measure_text(&b.hint, None, 18, 1.0);
            let (x, y) = (buttons_origin().x, top - 12.0);
            draw_rectangle(
                x - 6.0,
                y - 18.0,
                d.width + 12.0,
                26.0,
                Color::new(0.0, 0.0, 0.0, 0.7),
            );
            draw_text(&b.hint, x, y, 18.0, WHITE);
        }
    }

    game.minimap
        .draw(&game.world, &game.cam, game.me, game.reveal_all);

    if let Some((msg, _)) = &game.message {
        let d = measure_text(msg, None, 26, 1.0);
        let (cx, cy) = (screen_width() / 2.0, top - 44.0);
        draw_rectangle(
            cx - d.width / 2.0 - 12.0,
            cy - 20.0,
            d.width + 24.0,
            32.0,
            Color::new(0.0, 0.0, 0.0, 0.55),
        );
        centered_text(msg, cx, cy - 4.0, 26, ORANGE);
    }
}

fn draw_banner(game: &Game) {
    let Some(w) = game.world.winner else { return };
    let text = if w == game.me { "Victory!" } else { "Defeat" };
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::new(0.0, 0.0, 0.0, 0.5),
    );
    centered_text(
        text,
        screen_width() / 2.0,
        screen_height() / 2.0 - 20.0,
        72,
        Color::new(1.0, 0.85, 0.4, 1.0),
    );
    centered_text(
        "Press Enter for a new map",
        screen_width() / 2.0,
        screen_height() / 2.0 + 34.0,
        24,
        LIGHTGRAY,
    );
}

pub struct Minimap {
    image: Image,
    texture: Texture2D,
    frame: u32,
}

impl Minimap {
    pub fn new(world: &World) -> Self {
        let image = Image::gen_image_color(world.map.width as u16, world.map.height as u16, BLACK);
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Nearest);
        Self {
            image,
            texture,
            frame: 0,
        }
    }

    fn rect() -> Rect {
        Rect::new(
            screen_width() - MINIMAP - 10.0,
            screen_height() - PANEL_H + 10.0,
            MINIMAP,
            MINIMAP,
        )
    }

    pub fn world_at(&self, p: Vec2, world: &World) -> Option<WPos> {
        let r = Self::rect();
        r.contains(p).then(|| {
            WPos::new(
                (p.x - r.x) / r.w * world.map.width as f32,
                (p.y - r.y) / r.h * world.map.height as f32,
            )
        })
    }

    fn refresh(&mut self, world: &World, me: u8, reveal: bool) {
        let vision = &world.vision[me as usize];
        for y in 0..world.map.height {
            for x in 0..world.map.width {
                let t = TilePos::new(x, y);
                let c = if reveal || vision.is_visible(t) {
                    minimap_terrain(world, t, 1.0)
                } else if vision.is_explored(t) {
                    minimap_terrain(world, t, 0.55)
                } else {
                    Color::new(0.02, 0.03, 0.05, 1.0)
                };
                self.image.set_pixel(x as u32, y as u32, c);
            }
        }
        let mut paint = |e: &Entity, dim: f32| {
            let c = match e.kind {
                EntityKind::Node(NodeKind::Tree) => Color::new(0.12, 0.3, 0.12, 1.0),
                EntityKind::Node(k) => resource_color(k.resource()),
                _ => player_color(e.owner),
            };
            let c = darker(c, dim);
            for t in e.footprint().tiles() {
                if world.map.in_bounds(t) {
                    self.image.set_pixel(t.x as u32, t.y as u32, c);
                }
            }
        };
        if !reveal {
            for g in vision.ghosts.values() {
                paint(g, 0.6);
            }
        }
        for e in world.entities.values() {
            if reveal || world.is_seen_by(me, e) {
                paint(e, 1.0);
            }
        }
        self.texture.update(&self.image);
    }

    pub fn draw(&mut self, world: &World, cam: &Camera, me: u8, reveal: bool) {
        if self.frame.is_multiple_of(10) {
            self.refresh(world, me, reveal);
        }
        self.frame = self.frame.wrapping_add(1);
        let r = Self::rect();
        draw_rectangle(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0, PANEL_EDGE);
        draw_texture_ex(
            &self.texture,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(r.w, r.h)),
                ..Default::default()
            },
        );
        let a = cam.to_world(vec2(0.0, TOP_BAR));
        let b = cam.to_world(vec2(screen_width(), screen_height() - PANEL_H));
        let sx = r.w / world.map.width as f32;
        let sy = r.h / world.map.height as f32;
        let x0 = (r.x + a.x * sx).max(r.x);
        let y0 = (r.y + a.y * sy).max(r.y);
        let x1 = (r.x + b.x * sx).min(r.x + r.w);
        let y1 = (r.y + b.y * sy).min(r.y + r.h);
        draw_rectangle_lines(x0, y0, (x1 - x0).max(1.0), (y1 - y0).max(1.0), 1.0, WHITE);
    }
}

fn minimap_terrain(world: &World, t: TilePos, dim: f32) -> Color {
    let c = match world.map.terrain(t) {
        Terrain::Water => Color::new(0.2, 0.4, 0.65, 1.0),
        Terrain::Grass => Color::new(0.33, 0.5, 0.24, 1.0),
    };
    darker(c, dim)
}

/// Darkness over the map: black where unexplored, dim where explored but not
/// currently visible. Kept at tile resolution, faded over time and scaled up
/// with bilinear filtering for soft edges.
pub struct FogLayer {
    w: usize,
    h: usize,
    alpha: Vec<f32>,
    image: Image,
    texture: Texture2D,
}

const FOG_COLOR: (f32, f32, f32) = (0.015, 0.02, 0.04);
const FOG_UNEXPLORED: f32 = 1.0;
const FOG_EXPLORED: f32 = 0.5;

impl FogLayer {
    pub fn new(world: &World) -> Self {
        let (w, h) = (world.map.width as usize, world.map.height as usize);
        let image = Image::gen_image_color(w as u16, h as u16, BLACK);
        let texture = Texture2D::from_image(&image);
        texture.set_filter(FilterMode::Linear);
        Self {
            w,
            h,
            alpha: vec![FOG_UNEXPLORED; w * h],
            image,
            texture,
        }
    }

    pub fn update(&mut self, world: &World, me: u8, reveal: bool, dt: f32) {
        let vision = &world.vision[me as usize];
        let k = 1.0 - (-dt * 8.0).exp();
        for y in 0..self.h {
            for x in 0..self.w {
                let t = TilePos::new(x as i32, y as i32);
                let target = if reveal || vision.is_visible(t) {
                    0.0
                } else if vision.is_explored(t) {
                    FOG_EXPLORED
                } else {
                    FOG_UNEXPLORED
                };
                let a = &mut self.alpha[y * self.w + x];
                *a += (target - *a) * k;
            }
        }
        // Soften the tile mask with a 3x3 box blur so edges look organic.
        for y in 0..self.h {
            for x in 0..self.w {
                let (mut sum, mut n) = (0.0, 0.0);
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                        if nx >= 0 && ny >= 0 && (nx as usize) < self.w && (ny as usize) < self.h {
                            sum += self.alpha[ny as usize * self.w + nx as usize];
                            n += 1.0;
                        }
                    }
                }
                self.image.set_pixel(
                    x as u32,
                    y as u32,
                    Color::new(FOG_COLOR.0, FOG_COLOR.1, FOG_COLOR.2, sum / n),
                );
            }
        }
        self.texture.update(&self.image);
    }

    pub fn draw(&self, cam: &Camera) {
        let t = cam.tile_px();
        let tl = cam.to_screen(WPos::new(0.0, 0.0));
        draw_texture_ex(
            &self.texture,
            tl.x,
            tl.y,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(self.w as f32 * t, self.h as f32 * t)),
                ..Default::default()
            },
        );
    }
}
