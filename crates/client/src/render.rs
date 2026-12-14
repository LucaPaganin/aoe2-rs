//! Drawing: world, HUD and minimap. Placeholder geometric art only.

use macroquad::prelude::*;
use realms_sim::data::{BuildingKind, NodeKind, ResourceKind};
use realms_sim::map::Terrain;
use realms_sim::math::{TilePos, Vec2 as WPos};
use realms_sim::world::{Entity, EntityKind, Order, World, CARRY_CAPACITY};
use realms_sim::UnitKind;

use crate::{Action, Button, Camera, Game, Mode, MINIMAP, PANEL_H, TOP_BAR};

const GRASS_A: Color = Color::new(0.31, 0.48, 0.24, 1.0);
const GRASS_B: Color = Color::new(0.33, 0.50, 0.26, 1.0);
const WATER: Color = Color::new(0.20, 0.37, 0.63, 1.0);
const PANEL_BG: Color = Color::new(0.12, 0.11, 0.10, 0.96);
const BUTTON_BG: Color = Color::new(0.24, 0.22, 0.19, 1.0);
const BUTTON_W: f32 = 104.0;
const BUTTON_H: f32 = 46.0;

pub fn player_color(p: Option<u8>) -> Color {
    match p {
        Some(0) => Color::new(0.25, 0.50, 0.95, 1.0),
        Some(1) => Color::new(0.90, 0.25, 0.20, 1.0),
        Some(_) => Color::new(0.9, 0.8, 0.2, 1.0),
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

fn building_label(k: BuildingKind) -> &'static str {
    match k {
        BuildingKind::TownHall => "TH",
        BuildingKind::House => "H",
        BuildingKind::Barracks => "BR",
        BuildingKind::LumberCamp => "LC",
        BuildingKind::Mill => "ML",
        BuildingKind::MiningCamp => "MC",
        BuildingKind::Farm => "",
    }
}

fn unit_letter(k: UnitKind) -> &'static str {
    match k {
        UnitKind::Worker => "w",
        UnitKind::Soldier => "S",
        UnitKind::Archer => "A",
    }
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn darker(c: Color, f: f32) -> Color {
    Color::new(c.r * f, c.g * f, c.b * f, c.a)
}

fn bar(x: f32, y: f32, w: f32, frac: f32, color: Color) {
    draw_rectangle(x, y, w, 4.0, Color::new(0.0, 0.0, 0.0, 0.7));
    draw_rectangle(x, y, w * frac.clamp(0.0, 1.0), 4.0, color);
}

fn hp_color(frac: f32) -> Color {
    if frac > 0.6 {
        GREEN
    } else if frac > 0.3 {
        YELLOW
    } else {
        RED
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

pub fn draw(game: &mut Game) {
    clear_background(BLACK);
    draw_terrain(&game.world, &game.cam);
    draw_entities(game);
    draw_effects(game);
    draw_overlays(game);
    draw_top_bar(game);
    draw_panel(game);
    draw_banner(game);
}

fn visible_tiles(world: &World, cam: &Camera) -> (i32, i32, i32, i32) {
    let a = cam.to_world(vec2(0.0, TOP_BAR));
    let b = cam.to_world(vec2(screen_width(), screen_height() - PANEL_H));
    (
        (a.x.floor() as i32 - 1).max(0),
        (a.y.floor() as i32 - 1).max(0),
        (b.x.ceil() as i32 + 1).min(world.map.width),
        (b.y.ceil() as i32 + 1).min(world.map.height),
    )
}

fn draw_terrain(world: &World, cam: &Camera) {
    let t = cam.tile_px();
    let (x0, y0, x1, y1) = visible_tiles(world, cam);
    for y in y0..y1 {
        for x in x0..x1 {
            let tile = TilePos::new(x, y);
            let s = cam.to_screen(WPos::new(x as f32, y as f32));
            let c = match world.map.terrain(tile) {
                Terrain::Water => WATER,
                Terrain::Grass if (x * 7 + y * 13) % 5 == 0 => GRASS_B,
                Terrain::Grass => GRASS_A,
            };
            draw_rectangle(s.x, s.y, t + 0.5, t + 0.5, c);
        }
    }
}

fn on_screen(p: Vec2, margin: f32) -> bool {
    p.x > -margin
        && p.y > TOP_BAR - margin
        && p.x < screen_width() + margin
        && p.y < screen_height() - PANEL_H + margin
}

fn draw_entities(game: &Game) {
    let cam = &game.cam;
    let t = cam.tile_px();
    let world = &game.world;

    // Nodes and buildings first, then units on top.
    for e in world.entities.values() {
        let p = cam.to_screen(e.pos);
        if !on_screen(p, t * 3.0) {
            continue;
        }
        match e.kind {
            EntityKind::Node(k) => draw_node(k, p, t),
            EntityKind::Building(k) => draw_building(e, k, cam),
            EntityKind::Unit(_) => {}
        }
    }
    for e in world.entities.values() {
        if let EntityKind::Unit(k) = e.kind {
            let p = cam.to_screen(e.pos);
            if on_screen(p, t) {
                draw_unit(e, k, p, t, game.selection.contains(&e.id));
            }
        }
    }

    // Selection decorations for buildings and nodes.
    for id in &game.selection {
        let Some(e) = world.entities.get(id) else {
            continue;
        };
        if e.unit_kind().is_some() {
            continue;
        }
        let r = e.rect;
        let s = cam.to_screen(WPos::new(r.x as f32, r.y as f32));
        draw_rectangle_lines(
            s.x - 1.0,
            s.y - 1.0,
            r.w as f32 * t + 2.0,
            r.h as f32 * t + 2.0,
            2.0,
            GREEN,
        );
        if e.building_kind().is_some() {
            bar(
                s.x,
                s.y - 7.0,
                r.w as f32 * t,
                e.hp / e.max_hp,
                hp_color(e.hp / e.max_hp),
            );
            if let Some(rally) = e.rally {
                let rp = cam.to_screen(rally);
                draw_line(
                    cam.to_screen(e.pos).x,
                    cam.to_screen(e.pos).y,
                    rp.x,
                    rp.y,
                    1.0,
                    with_alpha(YELLOW, 0.6),
                );
                draw_line(rp.x, rp.y, rp.x, rp.y - 14.0, 2.0, WHITE);
                draw_triangle(
                    vec2(rp.x, rp.y - 14.0),
                    vec2(rp.x + 9.0, rp.y - 10.0),
                    vec2(rp.x, rp.y - 6.0),
                    YELLOW,
                );
            }
        }
    }
}

fn draw_node(k: NodeKind, p: Vec2, t: f32) {
    match k {
        NodeKind::Tree => {
            draw_circle(
                p.x + t * 0.05,
                p.y + t * 0.08,
                t * 0.46,
                Color::new(0.08, 0.22, 0.08, 1.0),
            );
            draw_circle(p.x, p.y, t * 0.42, Color::new(0.13, 0.36, 0.14, 1.0));
            draw_circle(
                p.x - t * 0.12,
                p.y - t * 0.12,
                t * 0.18,
                Color::new(0.20, 0.46, 0.20, 1.0),
            );
        }
        NodeKind::Berries => {
            draw_circle(p.x, p.y, t * 0.38, Color::new(0.22, 0.45, 0.20, 1.0));
            for (dx, dy) in [(-0.15, -0.1), (0.14, -0.05), (0.0, 0.15), (-0.05, 0.0)] {
                draw_circle(
                    p.x + dx * t,
                    p.y + dy * t,
                    t * 0.07,
                    resource_color(ResourceKind::Food),
                );
            }
        }
        NodeKind::GoldMine | NodeKind::StoneMine => {
            let c = resource_color(k.resource());
            let s = t * 0.8;
            draw_rectangle(p.x - s / 2.0, p.y - s / 2.0, s, s, darker(c, 0.6));
            draw_rectangle(
                p.x - s / 2.0 + 3.0,
                p.y - s / 2.0 + 3.0,
                s - 8.0,
                s - 8.0,
                c,
            );
        }
    }
}

fn draw_building(e: &Entity, k: BuildingKind, cam: &Camera) {
    let t = cam.tile_px();
    let r = e.rect;
    let s = cam.to_screen(WPos::new(r.x as f32, r.y as f32));
    let (w, h) = (r.w as f32 * t, r.h as f32 * t);
    let pc = player_color(e.owner);
    let alpha = if e.is_complete() { 1.0 } else { 0.45 };
    let pad = 2.0;

    if k == BuildingKind::Farm {
        let soil = Color::new(0.45, 0.33, 0.18, alpha);
        draw_rectangle(s.x + pad, s.y + pad, w - 2.0 * pad, h - 2.0 * pad, soil);
        if e.is_complete() {
            let rows = 5;
            let ripe = (e.amount / realms_sim::data::FARM_FOOD).clamp(0.0, 1.0);
            for i in 0..rows {
                let y = s.y + pad + (i as f32 + 0.5) * (h - 2.0 * pad) / rows as f32;
                draw_line(
                    s.x + 5.0,
                    y,
                    s.x + w - 5.0,
                    y,
                    2.0,
                    Color::new(0.75, 0.70, 0.25, 0.4 + 0.6 * ripe),
                );
            }
        }
        draw_rectangle_lines(
            s.x + pad,
            s.y + pad,
            w - 2.0 * pad,
            h - 2.0 * pad,
            2.0,
            with_alpha(pc, alpha),
        );
    } else {
        draw_rectangle(
            s.x + pad + 3.0,
            s.y + pad + 3.0,
            w - 2.0 * pad,
            h - 2.0 * pad,
            Color::new(0.0, 0.0, 0.0, 0.3 * alpha),
        );
        draw_rectangle(
            s.x + pad,
            s.y + pad,
            w - 2.0 * pad,
            h - 2.0 * pad,
            with_alpha(Color::new(0.62, 0.55, 0.45, 1.0), alpha),
        );
        draw_rectangle(
            s.x + pad,
            s.y + pad,
            w - 2.0 * pad,
            h * 0.28,
            with_alpha(darker(pc, 0.85), alpha),
        );
        draw_rectangle_lines(
            s.x + pad,
            s.y + pad,
            w - 2.0 * pad,
            h - 2.0 * pad,
            2.0,
            with_alpha(darker(pc, 0.6), alpha),
        );
        if t >= 18.0 {
            centered_text(
                building_label(k),
                s.x + w / 2.0,
                s.y + h * 0.62,
                (t * 0.6) as u16,
                with_alpha(BLACK, alpha),
            );
        }
    }
    if !e.is_complete() {
        bar(s.x + 4.0, s.y + h - 9.0, w - 8.0, e.progress, SKYBLUE);
    } else if e.hp < e.max_hp {
        bar(
            s.x + 4.0,
            s.y + 4.0,
            w - 8.0,
            e.hp / e.max_hp,
            hp_color(e.hp / e.max_hp),
        );
    }
    if !e.queue.is_empty() {
        let unit = e.queue[0];
        bar(
            s.x + 4.0,
            s.y + h - 9.0,
            w - 8.0,
            e.train_timer / unit.stats().train_time,
            ORANGE,
        );
    }
}

fn draw_unit(e: &Entity, k: UnitKind, p: Vec2, t: f32, selected: bool) {
    let pc = player_color(e.owner);
    let r = t * if k == UnitKind::Worker { 0.24 } else { 0.30 };
    draw_ellipse(
        p.x,
        p.y + r * 0.8,
        r * 1.1,
        r * 0.45,
        0.0,
        Color::new(0.0, 0.0, 0.0, 0.3),
    );
    if selected {
        draw_circle_lines(p.x, p.y, r + 3.0, 1.5, GREEN);
    }
    draw_circle(p.x, p.y, r, darker(pc, 0.55));
    draw_circle(p.x, p.y, r - 2.0, pc);
    if t >= 20.0 {
        centered_text(unit_letter(k), p.x, p.y, (r * 1.4) as u16, WHITE);
    }
    if let Some((res, amount)) = e.carrying {
        if amount > 0.5 {
            let s = 3.0 + 4.0 * amount / CARRY_CAPACITY;
            draw_rectangle(p.x + r * 0.5, p.y - r * 1.1, s, s, resource_color(res));
        }
    }
    if selected || e.hp < e.max_hp {
        bar(
            p.x - r,
            p.y - r - 7.0,
            r * 2.0,
            e.hp / e.max_hp,
            hp_color(e.hp / e.max_hp),
        );
    }
}

fn draw_effects(game: &Game) {
    let cam = &game.cam;
    for fx in &game.world.effects {
        let a = cam.to_screen(fx.from);
        let b = cam.to_screen(fx.to);
        if fx.ranged {
            let k = 1.0 - fx.ttl / 0.25;
            let head = a + (b - a) * k;
            draw_line(
                a.x + (b.x - a.x) * (k - 0.2).max(0.0),
                a.y + (b.y - a.y) * (k - 0.2).max(0.0),
                head.x,
                head.y,
                2.0,
                Color::new(0.95, 0.9, 0.7, 1.0),
            );
        } else {
            draw_circle_lines(
                b.x,
                b.y,
                cam.tile_px() * 0.25,
                2.0,
                Color::new(1.0, 1.0, 1.0, fx.ttl * 4.0),
            );
        }
    }
    for m in &game.markers {
        let p = cam.to_screen(m.pos);
        let r = 4.0 + (0.6 - m.ttl) * 20.0;
        draw_circle_lines(p.x, p.y, r, 2.0, with_alpha(m.color, m.ttl / 0.6));
    }
}

fn draw_overlays(game: &Game) {
    let t = game.cam.tile_px();
    if let Some(start) = game.drag_start {
        let m: Vec2 = mouse_position().into();
        if start.distance(m) >= 5.0 {
            let (x, y) = (start.x.min(m.x), start.y.min(m.y));
            let (w, h) = ((start.x - m.x).abs(), (start.y - m.y).abs());
            draw_rectangle(x, y, w, h, Color::new(0.3, 1.0, 0.3, 0.12));
            draw_rectangle_lines(x, y, w, h, 1.5, GREEN);
        }
    }
    if let Mode::Place(kind) = game.mode {
        let tile = game.placement_tile(kind);
        let ok = game.world.can_place(kind, tile);
        let size = kind.stats().size;
        let s = game.cam.to_screen(WPos::new(tile.x as f32, tile.y as f32));
        let c = if ok {
            Color::new(0.3, 1.0, 0.3, 0.35)
        } else {
            Color::new(1.0, 0.2, 0.2, 0.4)
        };
        draw_rectangle(s.x, s.y, size as f32 * t, size as f32 * t, c);
        draw_rectangle_lines(s.x, s.y, size as f32 * t, size as f32 * t, 2.0, WHITE);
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
        draw_text(&h, 10.0, screen_height() - PANEL_H - 10.0, 20.0, WHITE);
    }
}

fn draw_top_bar(game: &Game) {
    draw_rectangle(0.0, 0.0, screen_width(), TOP_BAR, PANEL_BG);
    let p = &game.world.players[game.me as usize];
    let mut x = 10.0;
    for r in ResourceKind::ALL {
        draw_rectangle(x, 8.0, 12.0, 12.0, resource_color(r));
        let txt = format!("{} {}", r.name(), p.stock.get(r));
        draw_text(&txt, x + 18.0, 19.0, 20.0, WHITE);
        x += 130.0;
    }
    let pop = format!(
        "Pop {}/{}",
        game.world.pop_used(game.me),
        game.world.pop_cap(game.me)
    );
    let housed = game.world.pop_used(game.me) >= game.world.pop_cap(game.me);
    draw_text(&pop, x, 19.0, 20.0, if housed { ORANGE } else { WHITE });

    let secs = game.world.elapsed_seconds() as u32;
    let mut right = format!("{:02}:{:02}  x{}", secs / 60, secs % 60, game.speed());
    if game.paused {
        right.push_str("  PAUSED");
    }
    let d = measure_text(&right, None, 20, 1.0);
    draw_text(&right, screen_width() - d.width - 10.0, 19.0, 20.0, WHITE);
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
    }
}

fn draw_panel(game: &mut Game) {
    let top = screen_height() - PANEL_H;
    draw_rectangle(0.0, top, screen_width(), PANEL_H, PANEL_BG);
    draw_line(
        0.0,
        top,
        screen_width(),
        top,
        2.0,
        Color::new(0.45, 0.38, 0.25, 1.0),
    );

    // Selection info.
    let world = &game.world;
    let x = 12.0;
    let mut y = top + 26.0;
    let sel: Vec<&Entity> = game
        .selection
        .iter()
        .filter_map(|id| world.entities.get(id))
        .collect();
    match sel.as_slice() {
        [] => {
            draw_text("Nothing selected", x, y, 22.0, GRAY);
            y += 24.0;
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
            draw_text(name, x, y, 24.0, WHITE);
            if let Some(o) = owner {
                draw_text(
                    &world.players[o as usize].name,
                    x + 190.0,
                    y,
                    18.0,
                    player_color(Some(o)),
                );
            }
            y += 22.0;
            if e.node_kind().is_some() {
                draw_text(format!("Remaining: {:.0}", e.amount), x, y, 20.0, WHITE);
            } else {
                draw_text(
                    format!("HP {:.0}/{:.0}", e.hp.max(0.0), e.max_hp),
                    x,
                    y,
                    20.0,
                    WHITE,
                );
                bar(
                    x + 120.0,
                    y - 9.0,
                    150.0,
                    e.hp / e.max_hp,
                    hp_color(e.hp / e.max_hp),
                );
                y += 22.0;
                if let Some(k) = e.unit_kind() {
                    let st = k.stats();
                    draw_text(
                        format!(
                            "Attack {:.0}  Range {}  {}",
                            st.attack,
                            st.range,
                            order_text(&e.order)
                        ),
                        x,
                        y,
                        18.0,
                        LIGHTGRAY,
                    );
                    if let Some((r, a)) = e.carrying {
                        y += 20.0;
                        draw_text(
                            format!("Carrying {:.0} {}", a, r.name()),
                            x,
                            y,
                            18.0,
                            LIGHTGRAY,
                        );
                    }
                } else if !e.is_complete() {
                    draw_text(
                        format!("Under construction {:.0}%", e.progress * 100.0),
                        x,
                        y,
                        18.0,
                        LIGHTGRAY,
                    );
                } else if e.building_kind() == Some(BuildingKind::Farm) {
                    draw_text(format!("Food left {:.0}", e.amount), x, y, 18.0, LIGHTGRAY);
                } else if !e.queue.is_empty() {
                    let names: Vec<&str> = e.queue.iter().map(|u| u.stats().name).collect();
                    draw_text(
                        format!("Training: {}", names.join(", ")),
                        x,
                        y,
                        18.0,
                        LIGHTGRAY,
                    );
                    y += 12.0;
                    bar(
                        x,
                        y,
                        270.0,
                        e.train_timer / e.queue[0].stats().train_time,
                        ORANGE,
                    );
                }
            }
        }
        many => {
            draw_text(format!("{} units", many.len()), x, y, 24.0, WHITE);
            y += 24.0;
            for k in [UnitKind::Worker, UnitKind::Soldier, UnitKind::Archer] {
                let n = many.iter().filter(|e| e.unit_kind() == Some(k)).count();
                if n > 0 {
                    draw_text(format!("{} x {}", n, k.stats().name), x, y, 18.0, LIGHTGRAY);
                    y += 20.0;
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
            _ => true,
        };
        let bg = if r.contains(mouse) {
            darker(BUTTON_BG, 1.4)
        } else {
            BUTTON_BG
        };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, Color::new(0.5, 0.42, 0.3, 1.0));
        let c = if affordable {
            WHITE
        } else {
            Color::new(0.8, 0.45, 0.4, 1.0)
        };
        draw_text(b.key_name, r.x + 5.0, r.y + 15.0, 16.0, YELLOW);
        draw_text(b.label, r.x + 18.0, r.y + 18.0, 17.0, c);
        draw_text(&b.detail, r.x + 6.0, r.y + 38.0, 16.0, LIGHTGRAY);
    }

    game.minimap.draw(&game.world, &game.cam);

    if let Some((msg, _)) = &game.message {
        centered_text(msg, screen_width() / 2.0, top - 40.0, 26, ORANGE);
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
        64,
        WHITE,
    );
    centered_text(
        "Press Enter for a new map",
        screen_width() / 2.0,
        screen_height() / 2.0 + 30.0,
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

    fn refresh(&mut self, world: &World) {
        for y in 0..world.map.height {
            for x in 0..world.map.width {
                let c = match world.map.terrain(TilePos::new(x, y)) {
                    Terrain::Water => WATER,
                    Terrain::Grass => GRASS_A,
                };
                self.image.set_pixel(x as u32, y as u32, c);
            }
        }
        for e in world.entities.values() {
            let c = match e.kind {
                EntityKind::Node(NodeKind::Tree) => Color::new(0.10, 0.28, 0.10, 1.0),
                EntityKind::Node(k) => resource_color(k.resource()),
                _ => player_color(e.owner),
            };
            for t in e.footprint().tiles() {
                if world.map.in_bounds(t) {
                    self.image.set_pixel(t.x as u32, t.y as u32, c);
                }
            }
        }
        self.texture.update(&self.image);
    }

    pub fn draw(&mut self, world: &World, cam: &Camera) {
        if self.frame.is_multiple_of(10) {
            self.refresh(world);
        }
        self.frame = self.frame.wrapping_add(1);
        let r = Self::rect();
        draw_rectangle(
            r.x - 2.0,
            r.y - 2.0,
            r.w + 4.0,
            r.h + 4.0,
            Color::new(0.45, 0.38, 0.25, 1.0),
        );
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
        // Camera frustum.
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
