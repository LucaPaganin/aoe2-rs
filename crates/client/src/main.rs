//! Ferrum Realms — graphical client.
//!
//! Owns the window, camera, selection and input; everything that affects the
//! game goes through `World::issue` as a `Command`, just like the AI.

mod anim;
mod art;
mod fx;
mod perf;
mod platform;
mod render;
mod scene;
mod sheets;
mod sound;

use macroquad::prelude::*;
use realms_net::{Session, Step};
use realms_sim::ai::{AiController, Difficulty};
use realms_sim::data::BuildingKind;
use realms_sim::mapgen;
use realms_sim::math::{TilePos, Vec2 as WPos};
use realms_sim::replay::Replay;
use realms_sim::world::{Command, CommandError, Order, PlayerId, World, DT};
use realms_sim::{EntityId, Research, UnitKind};

pub const TILE: f32 = 32.0;
pub const TOP_BAR: f32 = 28.0;
pub const PANEL_H: f32 = 170.0;
pub const MINIMAP: f32 = 150.0;
const SPEEDS: [f32; 4] = [1.0, 1.5, 2.0, 4.0];
/// Edge scrolling: width of the sensitive band along the window border (px),
/// top speed (px/s at zoom 1) and time to reach it when the cursor stays put.
const EDGE_ZONE: f32 = 6.0;
const SCROLL_SPEED: f32 = 900.0;
const SCROLL_RAMP_SECS: f32 = 0.35;
const SCROLL_MIN_GAIN: f32 = 0.4;
const SAVE_FILE: &str = "ferrum-save.txt";

pub struct Camera {
    /// Top-left of the view, in screen pixels at the current zoom.
    pub offset: Vec2,
    pub zoom: f32,
}

impl Camera {
    pub fn tile_px(&self) -> f32 {
        TILE * self.zoom
    }
    pub fn view_h() -> f32 {
        screen_height() - TOP_BAR - PANEL_H
    }
    pub fn to_screen(&self, p: WPos) -> Vec2 {
        let t = self.tile_px();
        vec2(p.x * t - self.offset.x, p.y * t - self.offset.y + TOP_BAR)
    }
    pub fn to_world(&self, s: Vec2) -> WPos {
        let t = self.tile_px();
        WPos::new(
            (s.x + self.offset.x) / t,
            (s.y - TOP_BAR + self.offset.y) / t,
        )
    }
    pub fn center_on(&mut self, p: WPos) {
        let t = self.tile_px();
        self.offset = vec2(
            p.x * t - screen_width() / 2.0,
            p.y * t - Self::view_h() / 2.0,
        );
    }
    fn clamp(&mut self, map_w: i32, map_h: i32) {
        let t = self.tile_px();
        let max_x = (map_w as f32 * t - screen_width()).max(0.0);
        let max_y = (map_h as f32 * t - Self::view_h()).max(0.0);
        self.offset.x = self.offset.x.clamp(0.0, max_x);
        self.offset.y = self.offset.y.clamp(0.0, max_y);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Place(BuildingKind),
    AttackMove,
    Rally,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Build(BuildingKind),
    Train(UnitKind),
    CancelTrain,
    AttackMove,
    Stop,
    Rally,
    Research(Research),
    CancelResearch,
    Ungarrison,
    /// Town Hall: nearby workers shelter in buildings with room.
    Alarm,
    /// Town Hall: sheltered workers come out and go back to work.
    AllClear,
    /// Toggle automatic rebuilding of exhausted farms.
    AutoReseed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Building(BuildingKind),
    Unit(UnitKind),
}

pub struct Button {
    pub icon: Option<Icon>,
    pub label: &'static str,
    pub detail: String,
    pub key: KeyCode,
    pub key_name: &'static str,
    pub action: Action,
    /// Why the button cannot be used right now (age, prerequisite, busy).
    pub lock: Option<&'static str>,
    /// Longer explanation shown while hovering.
    pub hint: String,
}

pub struct Marker {
    pub pos: WPos,
    pub ttl: f32,
    pub color: Color,
}

pub struct Game {
    pub world: World,
    pub ai: Option<AiController>,
    /// Lockstep connection when playing against another person.
    pub net: Option<Session>,
    /// A recorded game being watched, and the next entry to feed to the sim.
    pub replay: Option<(Replay, usize)>,
    /// Optional AI for our own side (`--spectate`), handy for demos and testing.
    pub autopilot: Option<AiController>,
    pub me: PlayerId,
    pub seed: u64,
    pub cam: Camera,
    pub selection: Vec<EntityId>,
    /// Control groups on the number keys (Ctrl+n assigns, n recalls).
    pub groups: [Vec<EntityId>; 10],
    pub drag_start: Option<Vec2>,
    pub mode: Mode,
    pub speed_idx: usize,
    pub paused: bool,
    pub message: Option<(String, f32)>,
    pub markers: Vec<Marker>,
    pub minimap: render::Minimap,
    pub art: art::Art,
    pub anim: render::AnimMap,
    pub fx: fx::Fx,
    pub sound: Option<sound::Sounds>,
    pub fog: render::FogLayer,
    /// Show the whole map regardless of fog (`--spectate`, `--nofog`).
    pub reveal_all: bool,
    /// Frame profiler (`--perf`).
    pub perf: perf::Perf,
    /// Facings held fixed by a showcase scene (see `scene`); empty in a game.
    pub pins: Vec<(EntityId, u8)>,
    /// The browser reports no mouse position until the mouse first moves, so
    /// it reads (0, 0): edge scrolling must wait for a real position.
    mouse_live: bool,
    /// 0..=1 ramp of the edge scroll: a graze nudges the view, holding the
    /// cursor on the edge speeds it up (see `scroll_gain`).
    scroll_ramp: f32,
    acc: f32,
    last_middle: Option<Vec2>,
}

impl Game {
    fn new(seed: u64, spectate: bool) -> Self {
        let mut world = mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, ["You", "Rival"]);
        world.log = Some(Vec::new());
        let mut g = Self::from_world(world, seed, 0, spectate);
        g.ai = Some(AiController::new(1));
        g
    }

    /// A game over an existing world; the caller decides who plays what.
    fn from_world(world: World, seed: u64, me: PlayerId, spectate: bool) -> Self {
        let mut cam = Camera {
            offset: vec2(0.0, 0.0),
            zoom: 1.0,
        };
        if let Some(home) = mapgen::home_of(&world, me) {
            cam.center_on(home);
        }
        let minimap = render::Minimap::new(&world);
        let art = art::Art::new(&world);
        let fog = render::FogLayer::new(&world);
        Self {
            world,
            ai: None,
            net: None,
            replay: None,
            autopilot: spectate.then(|| AiController::new(me)),
            me,
            seed,
            cam,
            selection: Vec::new(),
            groups: Default::default(),
            drag_start: None,
            mode: Mode::Normal,
            speed_idx: 0,
            paused: false,
            message: None,
            markers: Vec::new(),
            minimap,
            art,
            anim: Default::default(),
            fx: Default::default(),
            sound: None,
            fog,
            reveal_all: spectate,
            perf: perf::Perf::default(),
            pins: Vec::new(),
            mouse_live: false,
            scroll_ramp: 0.0,
            acc: 0.0,
            last_middle: None,
        }
    }

    pub fn speed(&self) -> f32 {
        SPEEDS[self.speed_idx]
    }

    /// Writes the game so far as a replay; `--load` resumes it.
    fn save(&mut self) {
        let text = Replay::from_world(&self.world, self.seed).to_text();
        match platform::write_text(SAVE_FILE, &text) {
            Ok(()) => self.say(format!("Saved to {}", platform::describe_save(SAVE_FILE))),
            Err(e) => self.say(format!("Save failed: {e}")),
        }
    }

    fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), 2.5));
    }

    /// Issues a unit command, queued behind current orders when Shift is held.
    fn issue_unit(&mut self, cmd: Command) -> bool {
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if shift {
            self.issue(Command::Queue {
                command: Box::new(cmd),
            })
        } else {
            self.issue(cmd)
        }
    }

    fn issue(&mut self, cmd: Command) -> bool {
        if let Some(net) = &mut self.net {
            // Played by everyone at the next turn boundary; errors cannot be
            // reported because the outcome is decided on both machines.
            net.queue(cmd);
            return true;
        }
        if self.replay.is_some() {
            return false;
        }
        match self.world.issue(self.me, cmd) {
            Ok(()) => true,
            Err(e) => {
                self.say(match e {
                    CommandError::NotEnoughResources => "Not enough resources",
                    CommandError::InvalidPlacement => "Cannot build there",
                    CommandError::QueueFull => "Queue is full",
                    CommandError::InvalidTarget => "Invalid target",
                    CommandError::NoValidUnits => "No suitable units selected",
                    CommandError::RequirementsNotMet => "Requirements not met",
                    CommandError::AlreadyResearched => "Already researched",
                    CommandError::Busy => "Already researching",
                });
                false
            }
        }
    }

    /// Own units in the selection (optionally workers only).
    fn selected_units(&self, workers_only: bool) -> Vec<EntityId> {
        self.selection
            .iter()
            .copied()
            .filter(|id| {
                self.world.entities.get(id).is_some_and(|e| {
                    e.owner == Some(self.me)
                        && e.unit_kind()
                            .is_some_and(|k| !workers_only || k == UnitKind::Worker)
                })
            })
            .collect()
    }

    /// The single selected own building, if that is what is selected.
    fn selected_building(&self) -> Option<EntityId> {
        match self.selection.as_slice() {
            [id] => self
                .world
                .entities
                .get(id)
                .filter(|e| e.owner == Some(self.me) && e.building_kind().is_some())
                .map(|e| e.id),
            _ => None,
        }
    }

    /// Entity under a world position: units first, then buildings and nodes.
    pub fn pick(&self, p: WPos) -> Option<EntityId> {
        let unit = self
            .world
            .entities
            .values()
            .filter(|e| e.unit_kind().is_some() && self.sees(e))
            .map(|e| (e.pos.distance(p), e.id))
            .filter(|(d, _)| *d < 0.45)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id);
        unit.or_else(|| {
            self.world
                .map
                .occupant(TilePos::from_vec(p))
                .filter(|&id| self.knows(id))
        })
    }

    /// The entity is visible to the player (or the whole map is revealed).
    pub fn sees(&self, e: &realms_sim::Entity) -> bool {
        self.reveal_all || self.world.is_seen_by(self.me, e)
    }

    /// The player sees the entity now or remembers it as a ghost.
    pub fn knows(&self, id: EntityId) -> bool {
        self.reveal_all || self.world.knows(self.me, id)
    }

    /// Context-sensitive buttons for the current selection.
    pub fn buttons(&self) -> Vec<Button> {
        let mut out = Vec::new();
        if let Some(b) = self.selected_building() {
            let e = &self.world.entities[&b];
            if e.is_complete() {
                let kind = e.building_kind().unwrap();
                let stats = kind.stats();
                let player = &self.world.players[self.me as usize];
                let keys = [(KeyCode::Q, "Q"), (KeyCode::W, "W"), (KeyCode::E, "E")];
                for (&unit, &(key, key_name)) in stats.trains.iter().zip(keys.iter()) {
                    let locked = player.age < unit.age();
                    out.push(Button {
                        icon: Some(Icon::Unit(unit)),
                        label: unit.stats().name,
                        detail: unit.stats().cost.label(),
                        key,
                        key_name,
                        action: Action::Train(unit),
                        lock: locked.then(|| unit.age().name()),
                        hint: if locked {
                            format!("Requires the {}", unit.age().name())
                        } else {
                            unit_hint(unit)
                        },
                    });
                }
                // Research: the next age (Town Hall) and the technologies of
                // this building that are not yet owned.
                let mut options: Vec<Research> = Vec::new();
                if kind == BuildingKind::TownHall {
                    if let Some(next) = player.age.next() {
                        options.push(Research::Age(next));
                    }
                }
                options.extend(
                    realms_sim::Tech::ALL
                        .iter()
                        .filter(|t| t.info().building == kind && !player.techs.contains(t))
                        .map(|&t| Research::Tech(t)),
                );
                let research_keys = [
                    (KeyCode::T, "T"),
                    (KeyCode::Y, "Y"),
                    (KeyCode::U, "U"),
                    (KeyCode::I, "I"),
                    (KeyCode::O, "O"),
                    (KeyCode::P, "P"),
                    (KeyCode::G, "G"),
                    (KeyCode::J, "J"),
                ];
                for (&r, &(key, key_name)) in options.iter().zip(research_keys.iter()) {
                    let (lock, hint) = self.research_lock(r, e.research.is_some());
                    out.push(Button {
                        icon: None,
                        label: r.name(),
                        detail: r.cost().label(),
                        key,
                        key_name,
                        action: Action::Research(r),
                        lock,
                        hint,
                    });
                }
                if !stats.trains.is_empty() {
                    out.push(Button {
                        icon: None,
                        label: "Rally",
                        detail: "point".into(),
                        key: KeyCode::R,
                        key_name: "R",
                        action: Action::Rally,
                        lock: None,
                        hint: String::new(),
                    });
                }
                if !e.queue.is_empty() {
                    out.push(Button {
                        icon: None,
                        label: "Cancel",
                        detail: "last".into(),
                        key: KeyCode::X,
                        key_name: "X",
                        action: Action::CancelTrain,
                        lock: None,
                        hint: String::new(),
                    });
                }
                if !e.garrison.is_empty() {
                    out.push(Button {
                        icon: None,
                        label: "Unload",
                        detail: format!("{} inside", e.garrison.len()),
                        key: KeyCode::V,
                        key_name: "V",
                        action: Action::Ungarrison,
                        lock: None,
                        hint: String::new(),
                    });
                }
                if kind == BuildingKind::TownHall {
                    out.push(Button {
                        icon: None,
                        label: "Alarm",
                        detail: "shelter".into(),
                        key: KeyCode::B,
                        key_name: "B",
                        action: Action::Alarm,
                        lock: None,
                        hint: "Nearby workers shelter in buildings with room".into(),
                    });
                    out.push(Button {
                        icon: None,
                        label: "All clear",
                        detail: "back to work".into(),
                        key: KeyCode::N,
                        key_name: "N",
                        action: Action::AllClear,
                        lock: None,
                        hint: "Sheltered workers come out and return to work".into(),
                    });
                }
                if e.research.is_some() {
                    out.push(Button {
                        icon: None,
                        label: "Cancel",
                        detail: "research".into(),
                        key: KeyCode::C,
                        key_name: "C",
                        action: Action::CancelResearch,
                        lock: None,
                        hint: String::new(),
                    });
                }
            }
            return out;
        }
        if !self.selected_units(true).is_empty() {
            let keys: [(BuildingKind, KeyCode, &str); 12] = [
                (BuildingKind::House, KeyCode::H, "H"),
                (BuildingKind::Farm, KeyCode::F, "F"),
                (BuildingKind::Mill, KeyCode::M, "M"),
                (BuildingKind::LumberCamp, KeyCode::L, "L"),
                (BuildingKind::MiningCamp, KeyCode::N, "N"),
                (BuildingKind::Barracks, KeyCode::B, "B"),
                (BuildingKind::TownHall, KeyCode::T, "T"),
                (BuildingKind::Smithy, KeyCode::K, "K"),
                (BuildingKind::Stable, KeyCode::D, "D"),
                (BuildingKind::SiegeWorkshop, KeyCode::V, "V"),
                (BuildingKind::Tower, KeyCode::G, "G"),
                (BuildingKind::Wall, KeyCode::Z, "Z"),
            ];
            let age = self.world.players[self.me as usize].age;
            for (kind, key, key_name) in keys {
                let locked = age < kind.age();
                out.push(Button {
                    icon: Some(Icon::Building(kind)),
                    label: kind.stats().name,
                    detail: kind.stats().cost.label(),
                    key,
                    key_name,
                    action: Action::Build(kind),
                    lock: locked.then(|| kind.age().name()),
                    hint: if locked {
                        format!("Requires the {}", kind.age().name())
                    } else {
                        String::new()
                    },
                });
            }
            let reseed = self.world.players[self.me as usize].auto_reseed;
            out.push(Button {
                icon: None,
                label: "Auto farms",
                detail: if reseed { "on" } else { "off" }.into(),
                key: KeyCode::J,
                key_name: "J",
                action: Action::AutoReseed,
                lock: None,
                hint: "Rebuild exhausted farms automatically (costs wood)".into(),
            });
        }
        if !self.selected_units(false).is_empty() {
            out.push(Button {
                icon: None,
                label: "Attack-move",
                detail: String::new(),
                key: KeyCode::A,
                key_name: "A",
                action: Action::AttackMove,
                lock: None,
                hint: String::new(),
            });
            out.push(Button {
                icon: None,
                label: "Stop",
                detail: String::new(),
                key: KeyCode::S,
                key_name: "S",
                action: Action::Stop,
                lock: None,
                hint: String::new(),
            });
        }
        out
    }

    /// Lock reason and hover text for a research option.
    fn research_lock(&self, r: Research, building_busy: bool) -> (Option<&'static str>, String) {
        let p = &self.world.players[self.me as usize];
        match r {
            Research::Age(a) => {
                let hint = format!("Advance to the {}. {}", a.name(), a.requirement());
                if !self.world.can_advance(self.me, a) {
                    (Some("Locked"), hint)
                } else if building_busy {
                    (Some("Busy"), hint)
                } else {
                    (None, hint)
                }
            }
            Research::Tech(t) => {
                let info = t.info();
                let hint = format!("{} ({:.0}s)", info.description, info.time);
                if p.age < info.age {
                    (Some(info.age.name()), hint)
                } else if info.requires.is_some_and(|q| !p.techs.contains(&q)) {
                    (Some("Needs prior"), hint)
                } else if building_busy {
                    (Some("Busy"), hint)
                } else {
                    (None, hint)
                }
            }
        }
    }

    fn run_action(&mut self, action: Action) {
        self.fx.events.push((sound::Sfx::Click, None));
        match action {
            Action::Build(kind) => self.mode = Mode::Place(kind),
            Action::AttackMove => self.mode = Mode::AttackMove,
            Action::Rally => self.mode = Mode::Rally,
            Action::Stop => {
                let units = self.selected_units(false);
                self.issue(Command::Stop { units });
            }
            Action::Train(unit) => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::Train { building, unit });
                }
            }
            Action::CancelTrain => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::CancelTrain { building });
                }
            }
            Action::Research(research) => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::Research { building, research });
                }
            }
            Action::Ungarrison => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::Ungarrison { building });
                }
            }
            Action::CancelResearch => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::CancelResearch { building });
                }
            }
            Action::Alarm => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::Alarm { building });
                }
            }
            Action::AllClear => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::AllClear { building });
                }
            }
            Action::AutoReseed => {
                let on = !self.world.players[self.me as usize].auto_reseed;
                self.issue(Command::SetAutoReseed { on });
                self.say(if on {
                    "Farms are rebuilt automatically"
                } else {
                    "Farms are no longer rebuilt"
                });
            }
        }
    }

    /// Top-left tile for placing `kind` centred under the mouse.
    pub fn placement_tile(&self, kind: BuildingKind) -> TilePos {
        let p = self.cam.to_world(mouse_position().into());
        let s = kind.stats().size as f32;
        TilePos::from_vec(WPos::new(p.x - s / 2.0 + 0.5, p.y - s / 2.0 + 0.5))
    }

    fn mark(&mut self, pos: WPos, color: Color) {
        self.markers.push(Marker {
            pos,
            ttl: 0.6,
            color,
        });
    }

    fn right_click(&mut self, p: WPos) {
        if self.mode != Mode::Normal {
            self.mode = Mode::Normal;
            return;
        }
        if let Some(building) = self.selected_building() {
            self.issue(Command::SetRally { building, pos: p });
            self.mark(p, YELLOW);
            return;
        }
        let units = self.selected_units(false);
        if units.is_empty() {
            return;
        }
        let workers = self.selected_units(true);
        let others: Vec<EntityId> = units
            .iter()
            .copied()
            .filter(|u| !workers.contains(u))
            .collect();
        let target = self.pick(p).and_then(|id| self.world.entities.get(&id));

        if let Some(t) = target {
            let id = t.id;
            if t.owner.is_some_and(|o| o != self.me) {
                self.issue_unit(Command::Attack { units, target: id });
                self.mark(p, RED);
                return;
            }
            let shelter = t.owner == Some(self.me)
                && t.is_complete()
                && t.building_kind().is_some_and(|k| k.stats().garrison > 0);
            // Loaded workers hand in their cargo and go back to work; the
            // rest (and unloaded workers) shelter inside.
            let loaded: Vec<EntityId> = workers
                .iter()
                .copied()
                .filter(|u| {
                    self.world.entities.get(u).is_some_and(|w| {
                        w.carrying.is_some_and(|(r, a)| {
                            a > 0.0
                                && t.building_kind()
                                    .is_some_and(|k| k.stats().dropoff.contains(&r))
                        })
                    })
                })
                .collect();
            if t.owner == Some(self.me) && t.is_complete() && !loaded.is_empty() {
                let rest: Vec<EntityId> = units
                    .iter()
                    .copied()
                    .filter(|u| !loaded.contains(u))
                    .collect();
                self.issue(Command::Deposit {
                    units: loaded,
                    building: id,
                });
                if shelter && !rest.is_empty() {
                    self.issue_unit(Command::Garrison {
                        units: rest,
                        building: id,
                    });
                }
                self.mark(p, GREEN);
                return;
            }
            if shelter {
                self.issue_unit(Command::Garrison {
                    units,
                    building: id,
                });
                self.mark(p, GREEN);
                return;
            }
            if !workers.is_empty() {
                if self.world.gatherable(self.me, t).is_some() {
                    self.issue_unit(Command::Gather {
                        units: workers,
                        node: id,
                    });
                    if !others.is_empty() {
                        self.issue_unit(Command::Move {
                            units: others,
                            target: p,
                        });
                    }
                    self.mark(p, GREEN);
                    return;
                }
                if t.owner == Some(self.me) && t.building_kind().is_some() && !t.is_complete() {
                    self.issue_unit(Command::Construct {
                        units: workers,
                        site: id,
                    });
                    if !others.is_empty() {
                        self.issue_unit(Command::Move {
                            units: others,
                            target: p,
                        });
                    }
                    self.mark(p, GREEN);
                    return;
                }
            }
        }
        self.issue_unit(Command::Move { units, target: p });
        self.mark(p, WHITE);
    }

    fn left_press_world(&mut self, screen: Vec2) {
        let p = self.cam.to_world(screen);
        match self.mode {
            Mode::Place(kind) => {
                let tile = self.placement_tile(kind);
                let units = self.selected_units(true);
                if self.issue_unit(Command::Build { units, kind, tile })
                    && !is_key_down(KeyCode::LeftShift)
                {
                    self.mode = Mode::Normal;
                }
            }
            Mode::AttackMove => {
                let units = self.selected_units(false);
                self.issue_unit(Command::AttackMove { units, target: p });
                self.mark(p, RED);
                self.mode = Mode::Normal;
            }
            Mode::Rally => {
                if let Some(building) = self.selected_building() {
                    self.issue(Command::SetRally { building, pos: p });
                    self.mark(p, YELLOW);
                }
                self.mode = Mode::Normal;
            }
            Mode::Normal => self.drag_start = Some(screen),
        }
    }

    fn left_release(&mut self, screen: Vec2) {
        let Some(start) = self.drag_start.take() else {
            return;
        };
        let add = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if start.distance(screen) < 5.0 {
            let picked = self.pick(self.cam.to_world(screen));
            match picked {
                Some(id) => {
                    let own_unit = self.world.entities[&id].owner == Some(self.me)
                        && self.world.entities[&id].unit_kind().is_some();
                    if add
                        && own_unit
                        && !self.selection.is_empty()
                        && self.selected_building().is_none()
                    {
                        if let Some(i) = self.selection.iter().position(|&s| s == id) {
                            self.selection.remove(i);
                        } else {
                            self.selection.push(id);
                        }
                    } else {
                        self.selection = vec![id];
                    }
                }
                None if !add => self.selection.clear(),
                None => {}
            }
            return;
        }
        let a = self.cam.to_world(start);
        let b = self.cam.to_world(screen);
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        let boxed: Vec<EntityId> = self
            .world
            .entities
            .values()
            .filter(|e| e.owner == Some(self.me) && e.unit_kind().is_some())
            .filter(|e| e.pos.x >= x0 && e.pos.x <= x1 && e.pos.y >= y0 && e.pos.y <= y1)
            .map(|e| e.id)
            .collect();
        if add {
            for id in boxed {
                if !self.selection.contains(&id) {
                    self.selection.push(id);
                }
            }
        } else if !boxed.is_empty() {
            self.selection = boxed;
        }
    }

    fn select_idle_worker(&mut self) {
        let idle: Vec<EntityId> = self
            .world
            .entities
            .values()
            .filter(|e| {
                e.owner == Some(self.me)
                    && e.unit_kind() == Some(UnitKind::Worker)
                    && e.order == Order::Idle
            })
            .map(|e| e.id)
            .collect();
        if idle.is_empty() {
            self.say("No idle workers");
            return;
        }
        let current = self.selection.first().copied();
        let next = current
            .and_then(|c| idle.iter().position(|&i| i == c))
            .map_or(idle[0], |i| idle[(i + 1) % idle.len()]);
        self.selection = vec![next];
        let pos = self.world.entities[&next].pos;
        self.cam.center_on(pos);
    }

    fn update_camera(&mut self, dt: f32) {
        let (mx, my) = mouse_position();
        self.mouse_live |= (mx, my) != (0.0, 0.0);
        let edge = if self.mouse_live && !is_mouse_button_down(MouseButton::Middle) {
            edge_scroll_dir(mx, my, screen_width(), screen_height())
        } else {
            Vec2::ZERO
        };
        let mut dir = edge;
        for (key, v) in [
            (KeyCode::Left, vec2(-1.0, 0.0)),
            (KeyCode::Right, vec2(1.0, 0.0)),
            (KeyCode::Up, vec2(0.0, -1.0)),
            (KeyCode::Down, vec2(0.0, 1.0)),
        ] {
            if is_key_down(key) {
                dir += v;
            }
        }
        // Keys go at full speed at once; only the mouse edge uses the ramp.
        self.scroll_ramp = if edge == Vec2::ZERO {
            0.0
        } else {
            (self.scroll_ramp + dt / SCROLL_RAMP_SECS).min(1.0)
        };
        let gain = if edge == Vec2::ZERO || dir != edge {
            1.0
        } else {
            scroll_gain(self.scroll_ramp)
        };
        // Same speed on screen at zoom 1; a little faster when zoomed in and
        // slower when zoomed out, so the feel stays similar at every zoom.
        let speed = SCROLL_SPEED * self.cam.zoom.sqrt() * gain * dt;
        self.cam.offset += dir.normalize_or_zero() * speed;

        if is_mouse_button_down(MouseButton::Middle) {
            let m: Vec2 = mouse_position().into();
            if let Some(last) = self.last_middle {
                self.cam.offset -= m - last;
            }
            self.last_middle = Some(m);
        } else {
            self.last_middle = None;
        }

        let wheel = mouse_wheel().1;
        if wheel != 0.0 && my < screen_height() - PANEL_H {
            let anchor = self.cam.to_world(mouse_position().into());
            let before = self.cam.to_screen(anchor);
            let factor = if wheel > 0.0 { 1.1 } else { 1.0 / 1.1 };
            self.cam.zoom = (self.cam.zoom * factor).clamp(0.4, 2.5);
            let after = self.cam.to_screen(anchor);
            self.cam.offset += after - before;
        }
        self.cam.clamp(self.world.map.width, self.world.map.height);
    }

    fn handle_input(&mut self, buttons: &[Button]) {
        if is_key_pressed(KeyCode::Escape) {
            if self.mode != Mode::Normal {
                self.mode = Mode::Normal;
            } else {
                self.selection.clear();
            }
        }
        if is_key_pressed(KeyCode::F2) {
            if let Some(s) = &mut self.sound {
                s.toggle_music();
            }
        }
        if is_key_pressed(KeyCode::P) && self.net.is_none() {
            self.paused = !self.paused;
        }
        let speed_ok = self.net.is_none();
        if speed_ok && (is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd)) {
            self.speed_idx = (self.speed_idx + 1).min(SPEEDS.len() - 1);
        }
        if speed_ok && (is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract)) {
            self.speed_idx = self.speed_idx.saturating_sub(1);
        }
        let ctrl = is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper);
        const DIGITS: [KeyCode; 10] = [
            KeyCode::Key0,
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
            KeyCode::Key9,
        ];
        for (n, key) in DIGITS.iter().enumerate() {
            if !is_key_pressed(*key) {
                continue;
            }
            if ctrl {
                self.groups[n] = self.selection.clone();
            } else {
                let alive: Vec<EntityId> = self.groups[n]
                    .iter()
                    .copied()
                    .filter(|id| self.world.entities.contains_key(id))
                    .collect();
                self.groups[n] = alive.clone();
                if !alive.is_empty() {
                    // Pressing the same group twice centres the camera on it.
                    if alive == self.selection {
                        if let Some(e) = self.world.entities.get(&alive[0]) {
                            let p = e.pos;
                            self.cam.center_on(p);
                        }
                    }
                    self.selection = alive;
                }
            }
        }
        if is_key_pressed(KeyCode::Period) {
            self.select_idle_worker();
        }
        if is_key_pressed(KeyCode::Space) {
            if let Some(home) = mapgen::home_of(&self.world, self.me) {
                self.cam.center_on(home);
            }
        }
        for b in buttons {
            if is_key_pressed(b.key) {
                self.run_action(b.action);
                break;
            }
        }

        let mouse: Vec2 = mouse_position().into();
        let in_panel = mouse.y >= screen_height() - PANEL_H;
        let in_world = !in_panel && mouse.y > TOP_BAR;

        if is_mouse_button_pressed(MouseButton::Left) {
            if in_panel {
                if let Some(action) = render::button_at(buttons, mouse) {
                    self.run_action(action);
                } else if let Some(p) = self.minimap.world_at(mouse, &self.world) {
                    self.cam.center_on(p);
                }
            } else if in_world {
                self.left_press_world(mouse);
            }
        }
        if is_mouse_button_down(MouseButton::Left) && in_panel && self.drag_start.is_none() {
            if let Some(p) = self.minimap.world_at(mouse, &self.world) {
                self.cam.center_on(p);
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            self.left_release(mouse);
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            if in_world {
                let p = self.cam.to_world(mouse);
                self.right_click(p);
            } else if let Some(p) = self.minimap.world_at(mouse, &self.world) {
                self.right_click(p);
            }
        }
    }

    fn update(&mut self) {
        let dt = get_frame_time().min(0.1);
        self.update_camera(dt);
        let buttons = self.buttons();
        self.handle_input(&buttons);
        self.perf.mark("input");

        if !self.paused && self.world.winner.is_none() {
            self.acc += dt * self.speed();
            let mut steps = 0;
            while self.acc >= DT && steps < 16 {
                if let Some(net) = &mut self.net {
                    if net.update(&mut self.world) == Step::Waiting {
                        self.acc = self.acc.min(0.5);
                        break;
                    }
                }
                if let Some((rp, next)) = &mut self.replay {
                    while *next < rp.entries.len() && rp.entries[*next].0 <= self.world.tick {
                        let (_, p, cmd) = rp.entries[*next].clone();
                        let _ = self.world.issue(p, cmd);
                        *next += 1;
                    }
                }
                if let Some(ai) = &mut self.ai {
                    ai.update(&mut self.world);
                }
                if let Some(ai) = &mut self.autopilot {
                    ai.update(&mut self.world);
                }
                self.world.step();
                self.acc -= DT;
                steps += 1;
            }
            self.perf.count("ticks", steps);
        }
        self.perf.mark("sim");

        let world = &self.world;
        let (me, reveal) = (self.me, self.reveal_all);
        self.selection.retain(|id| {
            world
                .entities
                .get(id)
                .is_some_and(|e| e.alive() && (reveal || world.knows(me, e.id)))
        });
        for m in &mut self.markers {
            m.ttl -= dt;
        }
        self.markers.retain(|m| m.ttl > 0.0);
        if let Some((_, ttl)) = &mut self.message {
            *ttl -= dt;
            if *ttl <= 0.0 {
                self.message = None;
            }
        }
        if let Some(net) = &self.net {
            if !net.connected {
                self.message = Some(("Connection lost".into(), 1.0));
            } else if let Some(t) = net.desync {
                self.message = Some((format!("Out of sync at tick {t}"), 1.0));
            }
        }
        if is_key_pressed(KeyCode::F5) && self.net.is_none() && self.replay.is_none() {
            self.save();
        }
        if self.world.winner.is_some()
            && self.net.is_none()
            && self.replay.is_none()
            && is_key_pressed(KeyCode::Enter)
        {
            let sound = self.sound.take();
            *self = Game::new(self.seed.wrapping_add(1), self.autopilot.is_some());
            self.sound = sound;
        }
    }
}

/// A game for one side of a lockstep match; the opponent is a person.
fn net_game(session: Session) -> Game {
    let me = session.local;
    let seed = session.seed;
    let world = mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, realms_net::NAMES);
    let mut g = Game::from_world(world, seed, me, false);
    g.net = Some(session);
    g
}

/// Scroll direction (components in -1..=1, not normalised) for a cursor at
/// `(mx, my)` in a window of `w` x `h`. The cursor must be inside the window:
/// outside it the browser/OS reports stale positions.
fn edge_scroll_dir(mx: f32, my: f32, w: f32, h: f32) -> Vec2 {
    if !(0.0..=w).contains(&mx) || !(0.0..=h).contains(&my) {
        return Vec2::ZERO;
    }
    let axis = |p: f32, size: f32| {
        if p <= EDGE_ZONE {
            -1.0
        } else if p >= size - EDGE_ZONE {
            1.0
        } else {
            0.0
        }
    };
    vec2(axis(mx, w), axis(my, h))
}

/// Speed multiplier for the edge scroll after holding the cursor on the
/// border for a fraction `ramp` (0..=1) of `SCROLL_RAMP_SECS`.
fn scroll_gain(ramp: f32) -> f32 {
    SCROLL_MIN_GAIN + (1.0 - SCROLL_MIN_GAIN) * ramp.clamp(0.0, 1.0)
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Ferrum Realms".to_owned(),
        window_width: 1280,
        window_height: 800,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Usage: ferrum-realms [seed] [--ai easy|normal|hard] [--spectate] [--fog] [--nofog] [--speed N] [--zoom Z] [--look X Y] [--perf] [--stress N] [--scene gallery|duel|joust]
    // In the browser the options come from the page URL (see `platform`).
    let args = platform::args();
    let seed = args
        .iter()
        .find_map(|a| a.parse().ok())
        .unwrap_or_else(|| macroquad::miniquad::date::now() as u64);
    let spectate = args.iter().any(|a| a == "--spectate");
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let read_replay = |path: &str| {
        platform::read_text(path)
            .and_then(|t| Replay::from_text(&t))
            .unwrap_or_else(|| {
                eprintln!("cannot read replay {path}");
                std::process::exit(1)
            })
    };
    let mut game = if let Some(port) = args.iter().position(|a| a == "--host").map(|i| {
        args.get(i + 1)
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(7777)
    }) {
        // Wait for the guest while keeping the window alive.
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(Session::host(("0.0.0.0", port), seed));
        });
        let session = loop {
            clear_background(Color::new(0.05, 0.06, 0.05, 1.0));
            draw_text(
                format!("Waiting for an opponent on port {port} ..."),
                40.0,
                80.0,
                32.0,
                WHITE,
            );
            if let Ok(r) = rx.try_recv() {
                break r;
            }
            next_frame().await;
        };
        match session {
            Ok(s) => net_game(s),
            Err(e) => {
                eprintln!("hosting failed: {e}");
                return;
            }
        }
    } else if let Some(addr) = value("--join") {
        match Session::join(addr.as_str()) {
            Ok(s) => net_game(s),
            Err(e) => {
                eprintln!("cannot join {addr}: {e}");
                return;
            }
        }
    } else if let Some(path) = value("--load") {
        let rp = read_replay(&path);
        let mut world = rp.play_to(rp.ticks);
        world.log = Some(rp.entries.clone());
        let mut g = Game::from_world(world, rp.seed, 0, spectate);
        g.ai = Some(AiController::new(1));
        g
    } else if let Some(path) = value("--replay") {
        let rp = read_replay(&path);
        let world = mapgen::skirmish(
            rp.seed,
            rp.size,
            [rp.names[0].as_str(), rp.names[1].as_str()],
        );
        let mut g = Game::from_world(world, rp.seed, 0, false);
        g.reveal_all = true;
        g.replay = Some((rp, 0));
        g
    } else if value("--scene").as_deref() == Some("gallery") {
        // Showcase for the automatic playtester: every unit, building and node.
        let (world, pins) = scene::gallery();
        let mut g = Game::from_world(world, seed, 0, false);
        g.reveal_all = true;
        g.pins = pins;
        g.cam.center_on(WPos::new(13.0, 8.0));
        g
    } else if value("--scene").as_deref() == Some("duel") {
        // Two lines of archers shooting each other (shot strips, arrows in flight).
        let mut g = Game::from_world(scene::duel(), seed, 0, false);
        g.reveal_all = true;
        g.cam.center_on(WPos::new(10.0, 9.0));
        g
    } else if value("--scene").as_deref() == Some("joust") {
        // Two lines of riders charging each other (gallop and lance strips).
        let mut g = Game::from_world(scene::joust(), seed, 0, false);
        g.reveal_all = true;
        g.cam.center_on(WPos::new(12.0, 9.0));
        g
    } else {
        Game::new(seed, spectate)
    };
    if let Some(d) = value("--ai").and_then(|v| Difficulty::parse(&v)) {
        if game.ai.is_some() {
            game.ai = Some(AiController::with_difficulty(1, d));
        }
    }
    if args.iter().any(|a| a == "--nofog") {
        game.reveal_all = true;
    }
    if args.iter().any(|a| a == "--fog") {
        game.reveal_all = false; // spectate with fog, seeing what player 0 sees
    }
    if let Some(z) = args
        .iter()
        .position(|a| a == "--zoom")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse::<f32>().ok())
    {
        game.cam.zoom = z.clamp(0.4, 2.5);
        if let Some(home) = mapgen::home_of(&game.world, game.me) {
            game.cam.center_on(home);
        }
    }
    // `--look X Y`: centre the camera on a tile (handy for demos and captures).
    if let Some(i) = args.iter().position(|a| a == "--look") {
        let coord = |k: usize| args.get(i + k).and_then(|s| s.parse::<f32>().ok());
        if let (Some(x), Some(y)) = (coord(1), coord(2)) {
            game.cam.center_on(WPos::new(x, y));
        }
    }
    // `--stress N`: N extra soldiers per side fighting in the middle of the
    // map, for performance measurements (combine with `--perf`).
    if let Some(n) = value("--stress").and_then(|v| v.parse::<usize>().ok()) {
        mapgen::spawn_armies(&mut game.world, n);
        game.reveal_all = true;
        let (w, h) = (game.world.map.width as f32, game.world.map.height as f32);
        game.cam.center_on(WPos::new(w / 2.0, h / 2.0));
    }
    if !args.iter().any(|a| a == "--mute") {
        game.sound = sound::Sounds::load().await;
    }
    if let Some(i) = args.iter().position(|a| a == "--speed") {
        if let Some(n) = args.get(i + 1).and_then(|s| s.parse::<usize>().ok()) {
            game.speed_idx = n.min(SPEEDS.len() - 1);
        }
    }
    game.perf = perf::Perf::new(args.iter().any(|a| a == "--perf"));
    loop {
        game.perf.begin_frame();
        game.update();
        render::draw(&mut game);
        next_frame().await;
        game.perf.end_frame();
    }
}

/// One-line stats shown while hovering a training button.
fn unit_hint(kind: UnitKind) -> String {
    let st = kind.stats();
    let mut s = format!(
        "{}: HP {:.0}, attack {:.0}, armor {:.0}/{:.0}",
        st.class.name(),
        st.hp,
        st.attack,
        st.armor_melee,
        st.armor_pierce
    );
    for (class, extra) in st.bonus {
        s.push_str(&format!(", +{extra:.0} vs {}", class.name()));
    }
    s
}

#[cfg(test)]
mod scroll_tests {
    use super::*;

    #[test]
    fn edge_zone_and_corners() {
        let (w, h) = (1280.0, 800.0);
        assert_eq!(edge_scroll_dir(640.0, 400.0, w, h), Vec2::ZERO);
        assert_eq!(edge_scroll_dir(0.0, 400.0, w, h), vec2(-1.0, 0.0));
        assert_eq!(edge_scroll_dir(w, 400.0, w, h), vec2(1.0, 0.0));
        assert_eq!(edge_scroll_dir(640.0, 5.0, w, h), vec2(0.0, -1.0));
        assert_eq!(edge_scroll_dir(w - 1.0, h - 1.0, w, h), vec2(1.0, 1.0));
        assert_eq!(edge_scroll_dir(100.0, 7.5, w, h), Vec2::ZERO);
    }

    #[test]
    fn outside_the_window_does_not_scroll() {
        assert_eq!(edge_scroll_dir(-20.0, 100.0, 1280.0, 800.0), Vec2::ZERO);
        assert_eq!(edge_scroll_dir(100.0, 900.0, 1280.0, 800.0), Vec2::ZERO);
    }

    #[test]
    fn ramp_starts_gentle_and_reaches_full_speed() {
        assert!((scroll_gain(0.0) - SCROLL_MIN_GAIN).abs() < 1e-6);
        assert!((scroll_gain(1.0) - 1.0).abs() < 1e-6);
        assert!(scroll_gain(0.5) > scroll_gain(0.2));
    }
}
