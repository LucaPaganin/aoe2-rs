//! The game world: entities, players, orders and the fixed-step update.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::data::{
    AttackType, BuildingKind, NodeKind, ResourceKind, Stock, UnitClass, UnitKind, FARM_FOOD,
};
use crate::grid::SpatialGrid;
use crate::map::Map;
use crate::math::{Rect, TilePos, Vec2};
use crate::path::find_path;
use crate::tech::{Age, Modifiers, Research, Tech};
use crate::vision::Vision;
use crate::EntityId;

pub const TICKS_PER_SECOND: u32 = 20;
pub const DT: f32 = 1.0 / TICKS_PER_SECOND as f32;
pub const POP_LIMIT: u32 = 200;
pub const CARRY_CAPACITY: f32 = 10.0;
pub const MAX_QUEUE: usize = 5;
/// Fraction of a unit overlap corrected per tick.
const SEPARATION_STRENGTH: f32 = 0.5;
/// Largest distance a unit is pushed in one tick (tiles).
const SEPARATION_MAX_STEP: f32 = 0.08;
/// Upper bound for the sum of two unit radii; lets the sweep stop early.
const SEPARATION_REACH: f32 = 0.7;
/// Visibility is refreshed every this many ticks.
const VISION_INTERVAL: u64 = 4;
/// How far a gatherer looks for a new node when its current one runs out.
const NODE_SEARCH_RADIUS: f32 = 10.0;
/// How far from the edge of a resource or building site a working worker stands, in tiles.
const WORK_STANDOFF: f32 = 0.2;
/// How far a worker looks for the next construction after finishing one.
const SITE_SEARCH_RADIUS: f32 = 12.0;
/// Workers within this distance of a town hall answer its alarm.
const ALARM_RADIUS: f32 = 16.0;
/// How far a worker runs from an attacker.
const FLEE_DISTANCE: f32 = 6.0;

pub type PlayerId = u8;

#[derive(Clone, Debug)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub stock: Stock,
    pub defeated: bool,
    pub age: Age,
    /// Technologies researched so far.
    pub techs: BTreeSet<Tech>,
    /// Combined effect of `techs`, kept in sync when research finishes.
    pub mods: Modifiers,
    /// Exhausted farms are rebuilt automatically (paying the farm's cost).
    pub auto_reseed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityKind {
    Unit(UnitKind),
    Building(BuildingKind),
    Node(NodeKind),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Idle,
    Move {
        target: Vec2,
    },
    /// Move, but engage any enemy met on the way.
    AttackMove {
        target: Vec2,
    },
    Attack {
        target: EntityId,
        /// Attack-move destination to resume once the target is gone.
        resume: Option<Vec2>,
    },
    Gather {
        node: EntityId,
        resource: ResourceKind,
        returning: bool,
    },
    Build {
        site: EntityId,
    },
    /// Walk to a building and shelter inside it.
    Garrison {
        building: EntityId,
    },
    /// Carry a load to a specific drop-off building, hand it in, then go back
    /// to `resume` (the node that was being worked) if there was one.
    Deposit {
        building: EntityId,
        resume: Option<(EntityId, ResourceKind)>,
    },
    /// Stay next to a friendly unit.
    Follow {
        target: EntityId,
    },
}

#[derive(Clone, Debug)]
pub struct Entity {
    pub id: EntityId,
    pub owner: Option<PlayerId>,
    pub kind: EntityKind,
    /// Center position in tile units.
    pub pos: Vec2,
    pub hp: f32,
    pub max_hp: f32,

    // --- units ---
    pub order: Order,
    /// Remaining waypoints, stored reversed (next waypoint is `last()`).
    pub path: Vec<TilePos>,
    path_goal: Option<(Rect, i32)>,
    pub carrying: Option<(ResourceKind, f32)>,
    pub cooldown: f32,
    /// Speed limit shared by a group that was ordered to move together.
    pub pace: Option<f32>,

    // --- buildings and nodes ---
    pub rect: Rect,
    /// Construction progress in `0.0..=1.0`.
    pub progress: f32,
    pub queue: VecDeque<UnitKind>,
    pub train_timer: f32,
    pub rally: Option<Vec2>,
    /// What the rally point was set on, if anything: new workers go straight
    /// to work on it instead of just walking there.
    pub rally_target: Option<RallyTarget>,
    /// Orders queued with Shift, started one by one when the current one ends.
    pub next_orders: VecDeque<Order>,
    /// The last node a worker gathered from (node, resource, node position),
    /// so it can go back to it after building something.
    pub last_gather: Option<(EntityId, ResourceKind, Vec2)>,
    /// Order to go back to when the alarm is over.
    pub resume: Option<Order>,
    /// Research in progress (at most one per building) and its elapsed seconds.
    pub research: Option<(Research, f32)>,
    /// Units sheltering inside (towers, town halls).
    pub garrison: Vec<Entity>,
    /// Remaining resources in a node.
    pub amount: f32,
}

impl Entity {
    fn new(id: EntityId, owner: Option<PlayerId>, kind: EntityKind, pos: Vec2, rect: Rect) -> Self {
        Self {
            id,
            owner,
            kind,
            pos,
            hp: 1.0,
            max_hp: 1.0,
            order: Order::Idle,
            path: Vec::new(),
            path_goal: None,
            carrying: None,
            cooldown: 0.0,
            pace: None,
            rect,
            progress: 1.0,
            queue: VecDeque::new(),
            train_timer: 0.0,
            rally: None,
            rally_target: None,
            next_orders: VecDeque::new(),
            last_gather: None,
            resume: None,
            research: None,
            garrison: Vec::new(),
            amount: 0.0,
        }
    }

    pub fn tile(&self) -> TilePos {
        TilePos::from_vec(self.pos)
    }
    /// The tiles the entity occupies (a unit occupies its current tile).
    pub fn footprint(&self) -> Rect {
        match self.kind {
            EntityKind::Unit(_) => Rect::tile(self.tile()),
            _ => self.rect,
        }
    }
    pub fn unit_kind(&self) -> Option<UnitKind> {
        match self.kind {
            EntityKind::Unit(k) => Some(k),
            _ => None,
        }
    }
    pub fn building_kind(&self) -> Option<BuildingKind> {
        match self.kind {
            EntityKind::Building(k) => Some(k),
            _ => None,
        }
    }
    pub fn node_kind(&self) -> Option<NodeKind> {
        match self.kind {
            EntityKind::Node(k) => Some(k),
            _ => None,
        }
    }
    /// How far this entity sees (foundations see little).
    pub fn vision_radius(&self) -> f32 {
        match self.kind {
            EntityKind::Unit(k) => k.stats().sight,
            EntityKind::Building(k) if self.is_complete() => k.sight(),
            EntityKind::Building(_) => 3.0,
            EntityKind::Node(_) => 0.0,
        }
    }

    pub fn is_complete(&self) -> bool {
        self.progress >= 1.0
    }
    pub fn alive(&self) -> bool {
        match self.kind {
            EntityKind::Node(_) => self.amount > 0.0,
            _ => self.hp > 0.0,
        }
    }
    fn set_order(&mut self, order: Order) {
        self.order = order;
        self.pace = None;
        self.path.clear();
        self.path_goal = None;
    }
}

/// Something a rally point was placed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RallyTarget {
    /// A resource node or own farm: new workers gather `resource` from it (or
    /// from the nearest node of the same kind once it is gone).
    Gather {
        node: EntityId,
        resource: ResourceKind,
    },
    /// An own construction site: new workers help build it.
    Build { site: EntityId },
    /// An own finished building with room inside: new units garrison in it.
    Garrison { building: EntityId },
    /// An own unit: new units follow it.
    Follow { unit: EntityId },
}

/// Short-lived visual hint (an attack) for the renderer.
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub from: Vec2,
    pub to: Vec2,
    pub ranged: bool,
    pub ttl: f32,
}

/// Everything a player (human or AI) can ask the simulation to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Start a technology or the next age at a completed building.
    Research {
        building: EntityId,
        research: Research,
    },
    CancelResearch {
        building: EntityId,
    },
    Move {
        units: Vec<EntityId>,
        target: Vec2,
    },
    AttackMove {
        units: Vec<EntityId>,
        target: Vec2,
    },
    Attack {
        units: Vec<EntityId>,
        target: EntityId,
    },
    Gather {
        units: Vec<EntityId>,
        node: EntityId,
    },
    /// Pay for and place a foundation, then send the workers to build it.
    Build {
        units: Vec<EntityId>,
        kind: BuildingKind,
        tile: TilePos,
    },
    /// Help building an existing foundation.
    Construct {
        units: Vec<EntityId>,
        site: EntityId,
    },
    Train {
        building: EntityId,
        unit: UnitKind,
    },
    CancelTrain {
        building: EntityId,
    },
    SetRally {
        building: EntityId,
        pos: Vec2,
    },
    Stop {
        units: Vec<EntityId>,
    },
    /// Send units to shelter in a tower or town hall.
    Garrison {
        units: Vec<EntityId>,
        building: EntityId,
    },
    /// Let everyone out of a building.
    Ungarrison {
        building: EntityId,
    },
    /// Workers carrying a load take it to a drop-off building and then return
    /// to what they were gathering.
    Deposit {
        units: Vec<EntityId>,
        building: EntityId,
    },
    /// Shift-queue a unit command: units that are busy do it after what they
    /// are doing (and after earlier queued orders), idle units start at once.
    Queue {
        command: Box<Command>,
    },
    /// Ring the alarm at a town hall: nearby workers shelter in the closest
    /// buildings with room and remember what they were doing.
    Alarm {
        building: EntityId,
    },
    /// End the alarm: sheltered workers near the town hall come out and go
    /// back to work.
    AllClear {
        building: EntityId,
    },
    /// Turn automatic farm rebuilding on or off.
    SetAutoReseed {
        on: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandError {
    NoValidUnits,
    InvalidTarget,
    InvalidPlacement,
    NotEnoughResources,
    QueueFull,
    /// The age, building or technology prerequisites are not met.
    RequirementsNotMet,
    AlreadyResearched,
    /// The building (or another one) is already researching this.
    Busy,
}

enum Approach {
    Arrived,
    Moving,
    Unreachable,
}

pub struct World {
    pub map: Map,
    pub entities: BTreeMap<EntityId, Entity>,
    pub players: Vec<Player>,
    pub tick: u64,
    pub effects: Vec<Effect>,
    pub winner: Option<PlayerId>,
    /// Per-player fog of war state, indexed by player id.
    pub vision: Vec<Vision>,
    /// When set, every accepted command is appended here (for replays).
    pub log: Option<Vec<(u64, PlayerId, Command)>>,
    next_id: u32,
    /// Spatial index for enemy searches, rebuilt every tick (derived data).
    grid: SpatialGrid,
    /// Units that reached a garrison target this tick: (unit, building).
    entering: Vec<(EntityId, EntityId)>,
    /// Set while a [`Command::Queue`] is being applied.
    queueing: bool,
}

impl World {
    pub fn new(map: Map, player_names: &[&str], start_stock: Stock) -> Self {
        let players = player_names
            .iter()
            .enumerate()
            .map(|(i, n)| Player {
                id: i as PlayerId,
                name: n.to_string(),
                stock: start_stock,
                defeated: false,
                age: Age::Dawn,
                techs: BTreeSet::new(),
                mods: Modifiers::default(),
                auto_reseed: true,
            })
            .collect();
        let vision = (0..player_names.len())
            .map(|_| Vision::new(map.width, map.height, true))
            .collect();
        let grid = SpatialGrid::new(map.width, map.height);
        Self {
            map,
            entities: BTreeMap::new(),
            players,
            tick: 0,
            effects: Vec::new(),
            winner: None,
            vision,
            log: None,
            entering: Vec::new(),
            queueing: false,
            next_id: 1,
            grid,
        }
    }

    /// Turns fog of war on or off for every player (on by default).
    pub fn set_fog(&mut self, fog: bool) {
        for v in &mut self.vision {
            v.set_fog(fog);
        }
        self.update_vision();
    }

    /// Recomputes what every player can currently see.
    pub fn update_vision(&mut self) {
        let opaque = self.opacity_grid();
        for (p, v) in self.vision.iter_mut().enumerate() {
            v.update(p as PlayerId, &self.entities, &opaque);
        }
    }

    /// Tiles that block line of sight: trees that stand in a dense stand
    /// (at least two tree neighbours), so a lone tree does not cast a shadow.
    pub fn opacity_grid(&self) -> Vec<bool> {
        let (w, h) = (self.map.width, self.map.height);
        let mut tree = vec![false; (w * h) as usize];
        for e in self.entities.values() {
            if e.node_kind() == Some(NodeKind::Tree) && e.alive() {
                let t = e.tile();
                if self.map.in_bounds(t) {
                    tree[(t.y * w + t.x) as usize] = true;
                }
            }
        }
        let mut opaque = vec![false; tree.len()];
        for y in 0..h {
            for x in 0..w {
                if !tree[(y * w + x) as usize] {
                    continue;
                }
                let mut n = 0;
                for (dx, dy) in [
                    (-1, -1),
                    (0, -1),
                    (1, -1),
                    (-1, 0),
                    (1, 0),
                    (-1, 1),
                    (0, 1),
                    (1, 1),
                ] {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= 0 && ny >= 0 && nx < w && ny < h && tree[(ny * w + nx) as usize] {
                        n += 1;
                    }
                }
                opaque[(y * w + x) as usize] = n >= 2;
            }
        }
        opaque
    }

    /// `e` is owned by `player` or currently in sight of `player`.
    pub fn is_seen_by(&self, player: PlayerId, e: &Entity) -> bool {
        e.owner == Some(player) || self.vision[player as usize].rect_visible(e.footprint())
    }

    /// `player` may target the entity: they see it now or remember a ghost of it.
    pub fn knows(&self, player: PlayerId, id: EntityId) -> bool {
        self.vision[player as usize].ghosts.contains_key(&id)
            || self
                .entities
                .get(&id)
                .is_some_and(|e| self.is_seen_by(player, e))
    }

    pub fn elapsed_seconds(&self) -> f32 {
        self.tick as f32 * DT
    }

    // ------------------------------------------------------------------
    // Spawning
    // ------------------------------------------------------------------

    fn alloc_id(&mut self) -> EntityId {
        let id = EntityId(self.next_id);
        self.next_id += 1;
        id
    }

    pub fn spawn_unit(&mut self, owner: PlayerId, kind: UnitKind, pos: Vec2) -> EntityId {
        let id = self.alloc_id();
        let mut e = Entity::new(
            id,
            Some(owner),
            EntityKind::Unit(kind),
            pos,
            Rect::tile(TilePos::from_vec(pos)),
        );
        e.hp = kind.stats().hp;
        e.max_hp = e.hp;
        self.entities.insert(id, e);
        self.grid.note_new(id);
        id
    }

    /// Places a building (or a foundation when `complete` is false).
    /// Returns `None` if the area is not free.
    pub fn spawn_building(
        &mut self,
        owner: PlayerId,
        kind: BuildingKind,
        tile: TilePos,
        complete: bool,
    ) -> Option<EntityId> {
        let rect = self.building_rect(kind, tile);
        if !self.map.is_area_free(rect) {
            return None;
        }
        let id = self.alloc_id();
        let mut e = Entity::new(
            id,
            Some(owner),
            EntityKind::Building(kind),
            rect.center(),
            rect,
        );
        e.max_hp = kind.stats().hp;
        if complete {
            e.hp = e.max_hp;
            e.progress = 1.0;
            if kind == BuildingKind::Farm {
                e.amount = FARM_FOOD;
            }
        } else {
            e.hp = 1.0;
            e.progress = 0.0;
        }
        // Farms are flat fields: units walk across them (also while they are
        // still a foundation), but nothing else can be built on them.
        self.map
            .occupy_with(rect, Some(id), kind == BuildingKind::Farm);
        self.entities.insert(id, e);
        self.grid.note_new(id);
        Some(id)
    }

    pub fn spawn_node(&mut self, kind: NodeKind, tile: TilePos) -> Option<EntityId> {
        let rect = Rect::tile(tile);
        if !self.map.is_area_free(rect) {
            return None;
        }
        let id = self.alloc_id();
        let mut e = Entity::new(id, None, EntityKind::Node(kind), rect.center(), rect);
        e.amount = kind.initial_amount();
        self.map.occupy(rect, Some(id));
        self.entities.insert(id, e);
        Some(id)
    }

    pub fn building_rect(&self, kind: BuildingKind, tile: TilePos) -> Rect {
        let s = kind.stats().size;
        Rect::new(tile.x, tile.y, s, s)
    }

    pub fn can_place(&self, kind: BuildingKind, tile: TilePos) -> bool {
        self.map.is_area_free(self.building_rect(kind, tile))
    }

    /// Like [`can_place`](Self::can_place), and the whole footprint must have
    /// been explored by `player`.
    pub fn can_place_for(&self, player: PlayerId, kind: BuildingKind, tile: TilePos) -> bool {
        self.can_place(kind, tile)
            && self.vision[player as usize].rect_explored(self.building_rect(kind, tile))
    }

    // ------------------------------------------------------------------
    // Queries
    // ------------------------------------------------------------------

    pub fn pop_used(&self, player: PlayerId) -> u32 {
        self.entities
            .values()
            .filter(|e| e.owner == Some(player))
            .map(|e| match e.kind {
                EntityKind::Unit(_) => 1,
                _ => e.garrison.len(),
            })
            .sum::<usize>() as u32
    }

    pub fn pop_cap(&self, player: PlayerId) -> u32 {
        let cap: u32 = self
            .entities
            .values()
            .filter(|e| e.owner == Some(player) && e.is_complete())
            .filter_map(|e| e.building_kind())
            .map(|k| k.stats().pop_provided)
            .sum();
        cap.min(POP_LIMIT)
    }

    fn is_enemy(&self, me: Option<PlayerId>, other: &Entity) -> bool {
        match (me, other.owner) {
            (Some(a), Some(b)) => a != b,
            _ => false,
        }
    }

    /// Nearest enemy within `radius`, preferring units over buildings.
    pub fn find_enemy_near(
        &self,
        owner: Option<PlayerId>,
        pos: Vec2,
        radius: f32,
    ) -> Option<EntityId> {
        self.find_enemy_near_filtered(owner, pos, radius, false)
    }

    /// Like [`find_enemy_near`](Self::find_enemy_near); with `buildings_only`
    /// units are ignored (used by siege engines).
    pub fn find_enemy_near_filtered(
        &self,
        owner: Option<PlayerId>,
        pos: Vec2,
        radius: f32,
        buildings_only: bool,
    ) -> Option<EntityId> {
        let me = owner?;
        let mut best: Option<(bool, f32, EntityId)> = None;
        self.grid.for_each_enemy_near(me, pos, radius, |id| {
            let Some(e) = self.entities.get(&id) else {
                return;
            };
            if !e.alive() || !self.is_enemy(owner, e) {
                return;
            }
            if buildings_only && e.building_kind().is_none() {
                return;
            }
            let d = e.footprint().dist_to_point(pos);
            if d > radius {
                return;
            }
            // Units before buildings, then nearest, then lowest id.
            let key = (e.building_kind().is_some(), d, e.id);
            if best.is_none_or(|b| key < b) {
                best = Some(key);
            }
        });
        best.map(|b| b.2)
    }

    /// A node can be gathered if at least one neighbouring tile is walkable.
    fn node_accessible(&self, rect: Rect) -> bool {
        rect.expand(1)
            .tiles()
            .any(|t| !rect.contains(t) && self.map.is_walkable(t))
    }

    /// Nearest accessible node yielding `resource` within `radius` of `pos`.
    pub fn find_node(
        &self,
        resource: ResourceKind,
        pos: Vec2,
        radius: f32,
        exclude: Option<EntityId>,
    ) -> Option<EntityId> {
        self.find_node_impl(resource, pos, radius, exclude, None)
    }

    /// Like [`find_node`](Self::find_node) but only considers nodes on tiles
    /// that `player` has explored.
    pub fn find_node_known(
        &self,
        player: PlayerId,
        resource: ResourceKind,
        pos: Vec2,
        radius: f32,
    ) -> Option<EntityId> {
        self.find_node_impl(resource, pos, radius, None, Some(player))
    }

    fn find_node_impl(
        &self,
        resource: ResourceKind,
        pos: Vec2,
        radius: f32,
        exclude: Option<EntityId>,
        known_by: Option<PlayerId>,
    ) -> Option<EntityId> {
        self.entities
            .values()
            .filter(|e| Some(e.id) != exclude && e.alive())
            .filter(|e| e.node_kind().map(|k| k.resource()) == Some(resource))
            .filter(|e| known_by.is_none_or(|p| self.vision[p as usize].is_explored(e.tile())))
            .map(|e| (e.pos.distance(pos), e))
            .filter(|(d, _)| *d <= radius)
            .filter(|(_, e)| self.node_accessible(e.rect))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, e)| e.id)
    }

    /// What `player` could gather from `e`, if anything: a resource node, or one
    /// of the player's own finished farms.
    pub fn gatherable(&self, player: PlayerId, e: &Entity) -> Option<ResourceKind> {
        if !e.alive() || e.amount <= 0.0 {
            return None;
        }
        match e.kind {
            EntityKind::Node(k) => Some(k.resource()),
            EntityKind::Building(BuildingKind::Farm)
                if e.owner == Some(player) && e.is_complete() =>
            {
                Some(ResourceKind::Food)
            }
            _ => None,
        }
    }

    /// Nearest own finished farm within `radius` that nobody is working.
    pub fn find_free_farm(&self, player: PlayerId, pos: Vec2, radius: f32) -> Option<EntityId> {
        self.entities
            .values()
            .filter(|e| e.building_kind() == Some(BuildingKind::Farm))
            .filter(|e| self.gatherable(player, e).is_some())
            .map(|e| (e.pos.distance(pos), e.id))
            .filter(|(d, id)| *d <= radius && !self.farm_taken(*id))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    /// Nearest completed own building that accepts `resource`.
    pub fn nearest_dropoff(
        &self,
        owner: PlayerId,
        pos: Vec2,
        resource: ResourceKind,
    ) -> Option<EntityId> {
        self.entities
            .values()
            .filter(|e| e.owner == Some(owner) && e.is_complete() && e.alive())
            .filter(|e| {
                e.building_kind()
                    .is_some_and(|k| k.stats().dropoff.contains(&resource))
            })
            .map(|e| (e.rect.dist_to_point(pos), e.id))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }

    // ------------------------------------------------------------------
    // Commands
    // ------------------------------------------------------------------

    fn own_units(&self, player: PlayerId, ids: &[EntityId], workers_only: bool) -> Vec<EntityId> {
        ids.iter()
            .copied()
            .filter(|id| {
                self.entities.get(id).is_some_and(|e| {
                    e.owner == Some(player)
                        && e.alive()
                        && match e.unit_kind() {
                            Some(k) => !workers_only || k == UnitKind::Worker,
                            None => false,
                        }
                })
            })
            .collect()
    }

    /// Battle line facing the march direction: infantry in front, then
    /// cavalry and siege, archers and workers behind. Within a rank units keep
    /// their left-to-right order so paths do not cross.
    fn formation_slots(&self, units: &[EntityId], target: Vec2) -> Vec<(EntityId, Vec2)> {
        let n = units.len();
        if n <= 1 {
            return units.iter().map(|&u| (u, target)).collect();
        }
        let pos = |id: &EntityId| self.entities[id].pos;
        let centre = units.iter().fold(Vec2::new(0.0, 0.0), |a, u| a + pos(u)) * (1.0 / n as f32);
        let mut dir = target - centre;
        dir = if dir.length() < 0.5 {
            Vec2::new(0.0, 1.0)
        } else {
            dir * (1.0 / dir.length())
        };
        let perp = Vec2::new(-dir.y, dir.x);
        let role = |id: &EntityId| match self.entities[id].unit_kind().map(|k| k.stats().class) {
            Some(UnitClass::Infantry) => 0,
            Some(UnitClass::Cavalry) | Some(UnitClass::Siege) => 1,
            Some(UnitClass::Archer) => 2,
            _ => 3,
        };
        let mut order: Vec<EntityId> = units.to_vec();
        order.sort_by_key(|id| (role(id), *id));
        let cols = ((n as f32 * 2.0).sqrt().ceil() as usize).max(2);
        let spacing = 0.95;
        let mut used: Vec<TilePos> = Vec::new();
        let mut out = Vec::with_capacity(n);
        for (rank, chunk) in order.chunks(cols).enumerate() {
            let mut chunk: Vec<EntityId> = chunk.to_vec();
            chunk.sort_by(|a, b| {
                let (la, lb) = (pos(a).dot(perp), pos(b).dot(perp));
                la.total_cmp(&lb).then(a.cmp(b))
            });
            for (col, id) in chunk.iter().enumerate() {
                let lateral = (col as f32 - (chunk.len() as f32 - 1.0) / 2.0) * spacing;
                let slot = target + perp * lateral - dir * (rank as f32 * spacing);
                let spot = self.free_spot_near(slot, &used).unwrap_or(target);
                used.push(TilePos::from_vec(spot));
                out.push((*id, spot));
            }
        }
        out
    }

    /// Nearest walkable tile centre to `p` that is not in `used`.
    fn free_spot_near(&self, p: Vec2, used: &[TilePos]) -> Option<Vec2> {
        let c = TilePos::from_vec(p);
        for r in 0..=5i32 {
            let mut best: Option<(f32, TilePos)> = None;
            for dy in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    let t = TilePos::new(c.x + dx, c.y + dy);
                    if self.map.is_walkable(t) && !used.contains(&t) {
                        let d = t.center().distance(p);
                        if best.is_none_or(|(bd, _)| d < bd) {
                            best = Some((d, t));
                        }
                    }
                }
            }
            if let Some((_, t)) = best {
                return Some(t.center());
            }
        }
        None
    }

    pub fn issue(&mut self, player: PlayerId, cmd: Command) -> Result<(), CommandError> {
        let recorded = self.log.is_some().then(|| cmd.clone());
        let result = self.issue_inner(player, cmd);
        if let (Ok(()), Some(cmd), Some(log)) = (&result, recorded, self.log.as_mut()) {
            log.push((self.tick, player, cmd));
        }
        result
    }

    /// Order-independent checksum of the whole simulation state, used to
    /// verify replays and to detect desyncs in lockstep play.
    pub fn state_hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |text: &str| {
            for b in text.bytes() {
                h ^= b as u64;
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed(&format!("{} {:?}", self.tick, self.winner));
        for p in &self.players {
            feed(&format!("{:?}", p));
        }
        for e in self.entities.values() {
            feed(&format!("{:?}", e));
        }
        h
    }

    fn issue_inner(&mut self, player: PlayerId, cmd: Command) -> Result<(), CommandError> {
        let attack = matches!(cmd, Command::AttackMove { .. });
        match cmd {
            Command::Move { units, target } | Command::AttackMove { units, target } => {
                let units = self.own_units(player, &units, false);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                // March at the pace of the slowest unit so the formation arrives together.
                let pace = (units.len() > 1)
                    .then(|| {
                        units
                            .iter()
                            .filter_map(|id| self.entities[id].unit_kind())
                            .map(|k| k.stats().speed)
                            .fold(f32::MAX, f32::min)
                    })
                    .filter(|p| *p < f32::MAX);
                for (id, spot) in self.formation_slots(&units, target) {
                    let order = if attack {
                        Order::AttackMove { target: spot }
                    } else {
                        Order::Move { target: spot }
                    };
                    if self.give_order(id, order) {
                        self.entities.get_mut(&id).unwrap().pace = pace;
                    }
                }
            }
            Command::Attack { units, target } => {
                let units = self.own_units(player, &units, false);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                let valid = self
                    .entities
                    .get(&target)
                    .is_some_and(|t| t.alive() && t.owner.is_some_and(|o| o != player))
                    && self.knows(player, target);
                if !valid {
                    return Err(CommandError::InvalidTarget);
                }
                for id in units {
                    self.give_order(
                        id,
                        Order::Attack {
                            target,
                            resume: None,
                        },
                    );
                }
            }
            Command::Gather { units, node } => {
                let units = self.own_units(player, &units, true);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                let resource = self
                    .entities
                    .get(&node)
                    .and_then(|n| self.gatherable(player, n))
                    .ok_or(CommandError::InvalidTarget)?;
                for id in units {
                    self.give_order(
                        id,
                        Order::Gather {
                            node,
                            resource,
                            returning: false,
                        },
                    );
                }
            }
            Command::Build { units, kind, tile } => {
                let units = self.own_units(player, &units, true);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                if self.players[player as usize].age < kind.age() {
                    return Err(CommandError::RequirementsNotMet);
                }
                if !self.can_place_for(player, kind, tile) {
                    return Err(CommandError::InvalidPlacement);
                }
                let cost = kind.stats().cost;
                if !self.players[player as usize].stock.pay(&cost) {
                    return Err(CommandError::NotEnoughResources);
                }
                let site = self
                    .spawn_building(player, kind, tile, false)
                    .expect("placement checked above");
                for id in units {
                    self.give_order(id, Order::Build { site });
                }
            }
            Command::Construct { units, site } => {
                let units = self.own_units(player, &units, true);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                let valid = self.entities.get(&site).is_some_and(|s| {
                    s.owner == Some(player) && s.building_kind().is_some() && !s.is_complete()
                });
                if !valid {
                    return Err(CommandError::InvalidTarget);
                }
                for id in units {
                    self.give_order(id, Order::Build { site });
                }
            }
            Command::Garrison { units, building } => {
                let units = self.own_units(player, &units, false);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                let valid = self.entities.get(&building).is_some_and(|b| {
                    b.owner == Some(player)
                        && b.is_complete()
                        && b.building_kind().is_some_and(|k| k.stats().garrison > 0)
                });
                if !valid {
                    return Err(CommandError::InvalidTarget);
                }
                for id in units {
                    self.give_order(id, Order::Garrison { building });
                }
            }
            Command::Deposit { units, building } => {
                let b = self
                    .entities
                    .get(&building)
                    .filter(|b| b.owner == Some(player) && b.is_complete() && b.alive())
                    .ok_or(CommandError::InvalidTarget)?;
                let accepts: &[ResourceKind] =
                    b.building_kind().map_or(&[][..], |k| k.stats().dropoff);
                let mut any = false;
                for id in self.own_units(player, &units, true) {
                    let u = &self.entities[&id];
                    let Some((res, _)) =
                        u.carrying.filter(|(r, a)| *a > 0.0 && accepts.contains(r))
                    else {
                        continue;
                    };
                    let resume = match u.order {
                        Order::Gather { node, resource, .. } if resource == res => {
                            Some((node, resource))
                        }
                        Order::Deposit { resume, .. } => resume,
                        _ => None,
                    };
                    self.give_order(id, Order::Deposit { building, resume });
                    any = true;
                }
                if !any {
                    return Err(CommandError::NoValidUnits);
                }
            }
            Command::Ungarrison { building } => {
                let valid = self
                    .entities
                    .get(&building)
                    .is_some_and(|b| b.owner == Some(player) && !b.garrison.is_empty());
                if !valid {
                    return Err(CommandError::InvalidTarget);
                }
                let mut b = self.entities.remove(&building).unwrap();
                self.release_garrison(&mut b);
                self.entities.insert(building, b);
            }
            Command::Research { building, research } => {
                let p = player as usize;
                let b = self
                    .entities
                    .get(&building)
                    .filter(|b| b.owner == Some(player) && b.is_complete() && b.alive())
                    .ok_or(CommandError::InvalidTarget)?;
                let kind = b.building_kind().ok_or(CommandError::InvalidTarget)?;
                if kind != research.building() {
                    return Err(CommandError::InvalidTarget);
                }
                if b.research.is_some() {
                    return Err(CommandError::Busy);
                }
                match research {
                    Research::Tech(t) => {
                        let info = t.info();
                        if self.players[p].techs.contains(&t) {
                            return Err(CommandError::AlreadyResearched);
                        }
                        let prerequisite_missing = info
                            .requires
                            .is_some_and(|r| !self.players[p].techs.contains(&r));
                        if self.players[p].age < info.age || prerequisite_missing {
                            return Err(CommandError::RequirementsNotMet);
                        }
                    }
                    Research::Age(a) => {
                        let current = self.players[p].age;
                        if a <= current {
                            return Err(CommandError::AlreadyResearched);
                        }
                        if current.next() != Some(a) || !self.can_advance(player, a) {
                            return Err(CommandError::RequirementsNotMet);
                        }
                    }
                }
                let duplicate = self.entities.values().any(|o| {
                    o.owner == Some(player) && o.research.is_some_and(|(r, _)| r == research)
                });
                if duplicate {
                    return Err(CommandError::Busy);
                }
                if !self.players[p].stock.pay(&research.cost()) {
                    return Err(CommandError::NotEnoughResources);
                }
                self.entities.get_mut(&building).unwrap().research = Some((research, 0.0));
            }
            Command::CancelResearch { building } => {
                let b = self
                    .entities
                    .get_mut(&building)
                    .filter(|b| b.owner == Some(player))
                    .ok_or(CommandError::InvalidTarget)?;
                let (research, _) = b.research.take().ok_or(CommandError::InvalidTarget)?;
                self.players[player as usize].stock.refund(&research.cost());
            }
            Command::Train { building, unit } => {
                let b = self
                    .entities
                    .get(&building)
                    .filter(|b| b.owner == Some(player) && b.is_complete() && b.alive())
                    .ok_or(CommandError::InvalidTarget)?;
                let kind = b.building_kind().ok_or(CommandError::InvalidTarget)?;
                if !kind.stats().trains.contains(&unit) {
                    return Err(CommandError::InvalidTarget);
                }
                if self.players[player as usize].age < unit.age() {
                    return Err(CommandError::RequirementsNotMet);
                }
                if b.queue.len() >= MAX_QUEUE {
                    return Err(CommandError::QueueFull);
                }
                if !self.players[player as usize].stock.pay(&unit.stats().cost) {
                    return Err(CommandError::NotEnoughResources);
                }
                self.entities
                    .get_mut(&building)
                    .unwrap()
                    .queue
                    .push_back(unit);
            }
            Command::CancelTrain { building } => {
                let b = self
                    .entities
                    .get_mut(&building)
                    .filter(|b| b.owner == Some(player))
                    .ok_or(CommandError::InvalidTarget)?;
                let unit = b.queue.pop_back().ok_or(CommandError::InvalidTarget)?;
                if b.queue.is_empty() {
                    b.train_timer = 0.0;
                }
                self.players[player as usize]
                    .stock
                    .refund(&unit.stats().cost);
            }
            Command::SetRally { building, pos } => {
                self.entities
                    .get(&building)
                    .filter(|b| b.owner == Some(player) && b.building_kind().is_some())
                    .ok_or(CommandError::InvalidTarget)?;
                let target = self.rally_target_at(player, pos);
                let b = self.entities.get_mut(&building).unwrap();
                b.rally = Some(pos);
                b.rally_target = target;
            }
            Command::Stop { units } => {
                let units = self.own_units(player, &units, false);
                if units.is_empty() {
                    return Err(CommandError::NoValidUnits);
                }
                for id in units {
                    self.give_order(id, Order::Idle);
                }
            }
            Command::Queue { command } => {
                let queueable = matches!(
                    *command,
                    Command::Move { .. }
                        | Command::AttackMove { .. }
                        | Command::Attack { .. }
                        | Command::Gather { .. }
                        | Command::Build { .. }
                        | Command::Construct { .. }
                        | Command::Garrison { .. }
                );
                if !queueable {
                    return Err(CommandError::InvalidTarget);
                }
                self.queueing = true;
                let result = self.issue_inner(player, *command);
                self.queueing = false;
                return result;
            }
            Command::Alarm { building } => {
                let centre = self.alarm_bell(player, building)?;
                self.ring_alarm(player, centre);
            }
            Command::AllClear { building } => {
                let centre = self.alarm_bell(player, building)?;
                self.all_clear(player, centre);
            }
            Command::SetAutoReseed { on } => {
                self.players[player as usize].auto_reseed = on;
            }
        }
        Ok(())
    }

    /// Gives `order` to unit `id`, or appends it to the unit's queue while a
    /// [`Command::Queue`] is applied and the unit is busy. Returns whether the
    /// order started now.
    fn give_order(&mut self, id: EntityId, order: Order) -> bool {
        let queueing = self.queueing;
        let e = self.entities.get_mut(&id).unwrap();
        if queueing && (e.order != Order::Idle || !e.next_orders.is_empty()) {
            e.next_orders.push_back(order);
            return false;
        }
        e.next_orders.clear();
        e.resume = None;
        e.set_order(order);
        true
    }

    /// Centre of `building` if it is an own finished town hall.
    fn alarm_bell(&self, player: PlayerId, building: EntityId) -> Result<Vec2, CommandError> {
        self.entities
            .get(&building)
            .filter(|b| {
                b.owner == Some(player)
                    && b.alive()
                    && b.is_complete()
                    && b.building_kind() == Some(BuildingKind::TownHall)
            })
            .map(|b| b.rect.center())
            .ok_or(CommandError::InvalidTarget)
    }

    /// Sends own workers near `centre` to the nearest own buildings with room.
    fn ring_alarm(&mut self, player: PlayerId, centre: Vec2) {
        // Free places per shelter, in id order for determinism.
        let mut shelters: Vec<(EntityId, Rect, usize)> = self
            .entities
            .values()
            .filter(|b| b.owner == Some(player) && b.alive() && b.is_complete())
            .filter_map(|b| {
                let cap = b.building_kind()?.stats().garrison;
                let d = b.rect.dist_to_point(centre);
                (cap > b.garrison.len() && d <= ALARM_RADIUS + 8.0).then_some((
                    b.id,
                    b.rect,
                    cap - b.garrison.len(),
                ))
            })
            .collect();
        let workers: Vec<(EntityId, Vec2)> = self
            .entities
            .values()
            .filter(|u| u.owner == Some(player) && u.unit_kind() == Some(UnitKind::Worker))
            .filter(|u| u.pos.distance(centre) <= ALARM_RADIUS)
            .filter(|u| !matches!(u.order, Order::Garrison { .. }))
            .map(|u| (u.id, u.pos))
            .collect();
        // Places already promised to workers walking in.
        for (b, _, free) in shelters.iter_mut() {
            let coming = self
                .entities
                .values()
                .filter(|u| u.order == Order::Garrison { building: *b })
                .count();
            *free = free.saturating_sub(coming);
        }
        for (id, pos) in workers {
            let best = shelters
                .iter_mut()
                .filter(|(_, _, free)| *free > 0)
                .min_by(|a, b| a.1.dist_to_point(pos).total_cmp(&b.1.dist_to_point(pos)));
            let Some((building, _, free)) = best else {
                break;
            };
            *free -= 1;
            let building = *building;
            let u = self.entities.get_mut(&id).unwrap();
            let current = u.order;
            u.set_order(Order::Garrison { building });
            if current != Order::Idle {
                u.resume = Some(current);
            }
        }
    }

    /// Lets workers out of own buildings near `centre` and sends anyone still
    /// on the way back to work.
    fn all_clear(&mut self, player: PlayerId, centre: Vec2) {
        let shelters: Vec<EntityId> = self
            .entities
            .values()
            .filter(|b| b.owner == Some(player) && b.building_kind().is_some())
            .filter(|b| b.rect.dist_to_point(centre) <= ALARM_RADIUS + 8.0)
            .filter(|b| {
                b.garrison
                    .iter()
                    .any(|u| u.unit_kind() == Some(UnitKind::Worker))
            })
            .map(|b| b.id)
            .collect();
        for id in shelters {
            let mut b = self.entities.remove(&id).unwrap();
            self.release_garrison(&mut b);
            self.entities.insert(id, b);
        }
        for u in self.entities.values_mut() {
            if u.owner == Some(player) && matches!(u.order, Order::Garrison { .. }) {
                if let Some(order) = u.resume.take() {
                    u.set_order(order);
                }
            }
        }
    }

    // ------------------------------------------------------------------
    // Simulation step
    // ------------------------------------------------------------------

    /// Advances the simulation by one tick ([`DT`] seconds).
    pub fn step(&mut self) {
        if self.winner.is_some() {
            return;
        }
        self.grid.rebuild(&self.entities);
        let ids: Vec<EntityId> = self.entities.keys().copied().collect();
        for id in ids {
            let Some(mut e) = self.entities.remove(&id) else {
                continue;
            };
            if e.alive() {
                match e.kind {
                    EntityKind::Unit(_) => self.update_unit(&mut e),
                    EntityKind::Building(_) => self.update_building(&mut e),
                    EntityKind::Node(_) => {}
                }
            }
            self.entities.insert(id, e);
        }

        self.process_garrison();
        self.separate_units();

        // Remove the dead and depleted.
        let dead: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| !e.alive())
            .map(|e| e.id)
            .collect();
        for id in dead {
            if let Some(e) = self.entities.remove(&id) {
                if e.unit_kind().is_none() {
                    self.map.occupy(e.rect, None);
                }
                if !e.garrison.is_empty() {
                    let mut e = e;
                    self.release_garrison(&mut e);
                }
            }
        }

        for fx in &mut self.effects {
            fx.ttl -= DT;
        }
        self.effects.retain(|fx| fx.ttl > 0.0);

        self.update_defeat();
        if self.tick.is_multiple_of(VISION_INTERVAL) {
            self.update_vision();
        }
        self.tick += 1;
    }

    /// Soft collision: units that overlap push each other apart.
    ///
    /// Units that are working or fighting in place hold their ground, moving
    /// units yield a little and idle ones yield the most, so a column can walk
    /// through a crowd and idle groups spread out. Pushes never move a unit
    /// onto an unwalkable tile.
    fn separate_units(&mut self) {
        struct U {
            id: EntityId,
            pos: Vec2,
            radius: f32,
            priority: f32,
            /// Unit vector towards the next waypoint, for units that are walking.
            heading: Option<Vec2>,
        }
        let mut units: Vec<U> = self
            .entities
            .values()
            .filter(|e| e.alive())
            .filter_map(|e| {
                let kind = e.unit_kind()?;
                let working = e.path.is_empty()
                    && matches!(
                        e.order,
                        Order::Attack { .. }
                            | Order::Gather { .. }
                            | Order::Build { .. }
                            | Order::Garrison { .. }
                            | Order::Deposit { .. }
                    );
                let priority = if working {
                    8.0
                } else if e.order == Order::Idle {
                    1.0
                } else {
                    4.0
                };
                let heading = e.path.last().and_then(|w| {
                    let d = w.center() - e.pos;
                    (d.length() > 1e-4).then(|| d * (1.0 / d.length()))
                });
                Some(U {
                    id: e.id,
                    pos: e.pos,
                    radius: kind.stats().radius,
                    priority,
                    heading,
                })
            })
            .collect();
        // Sweep along x so only nearby pairs are compared.
        units.sort_by(|a, b| a.pos.x.total_cmp(&b.pos.x).then(a.id.cmp(&b.id)));

        let mut push = vec![Vec2::default(); units.len()];
        for i in 0..units.len() {
            for j in i + 1..units.len() {
                let dx = units[j].pos.x - units[i].pos.x;
                if dx >= SEPARATION_REACH {
                    break;
                }
                let dy = units[j].pos.y - units[i].pos.y;
                let min = units[i].radius + units[j].radius;
                let d2 = dx * dx + dy * dy;
                if d2 >= min * min {
                    continue;
                }
                let d = d2.sqrt();
                let (nx, ny) = if d > 1e-4 {
                    (dx / d, dy / d)
                } else {
                    // Exactly on top of each other: pick a stable direction.
                    let h = units[i].id.0.wrapping_mul(2_654_435_761) ^ units[j].id.0;
                    let a = (h % 360) as f32 * std::f32::consts::PI / 180.0;
                    (a.cos(), a.sin())
                };
                let correction = (min - d) * SEPARATION_STRENGTH;
                let total = units[i].priority + units[j].priority;
                let (share_i, share_j) = (units[j].priority / total, units[i].priority / total);
                push[i].x -= nx * correction * share_i;
                push[i].y -= ny * correction * share_i;
                push[j].x += nx * correction * share_j;
                push[j].y += ny * correction * share_j;
            }
        }

        for (u, p) in units.iter().zip(push) {
            let len = p.length();
            if len < 1e-6 {
                continue;
            }
            // A walking unit is never pushed backwards (that could pin it at the
            // edge of its destination); the blocked part turns into a sidestep.
            let p = match u.heading {
                Some(h) if p.x * h.x + p.y * h.y < 0.0 => {
                    let along = p.x * h.x + p.y * h.y;
                    let side = along.abs() * 0.5;
                    Vec2::new(
                        p.x - h.x * along - h.y * side,
                        p.y - h.y * along + h.x * side,
                    )
                }
                _ => p,
            };
            let len = p.length();
            if len < 1e-6 {
                continue;
            }
            let p = if len > SEPARATION_MAX_STEP {
                p * (SEPARATION_MAX_STEP / len)
            } else {
                p
            };
            let walkable = |v: Vec2| self.map.is_walkable(TilePos::from_vec(v));
            let full = Vec2::new(u.pos.x + p.x, u.pos.y + p.y);
            let along_x = Vec2::new(u.pos.x + p.x, u.pos.y);
            let along_y = Vec2::new(u.pos.x, u.pos.y + p.y);
            let new_pos = if walkable(full) {
                Some(full)
            } else if walkable(along_x) {
                Some(along_x)
            } else if walkable(along_y) {
                Some(along_y)
            } else {
                None
            };
            if let (Some(np), Some(e)) = (new_pos, self.entities.get_mut(&u.id)) {
                e.pos = np;
            }
        }
    }

    fn finish_research(&mut self, owner: PlayerId, research: Research) {
        let player = &mut self.players[owner as usize];
        match research {
            Research::Age(age) => player.age = age,
            Research::Tech(tech) => {
                player.techs.insert(tech);
                player.mods = Modifiers::from_techs(&player.techs);
            }
        }
    }

    /// Whether `player` has the buildings needed to advance into `age`.
    pub fn can_advance(&self, player: PlayerId, age: Age) -> bool {
        let owns = |k: BuildingKind| {
            self.entities.values().any(|e| {
                e.owner == Some(player)
                    && e.building_kind() == Some(k)
                    && e.is_complete()
                    && e.alive()
            })
        };
        match age {
            Age::Dawn => false,
            Age::Iron => {
                [
                    BuildingKind::House,
                    BuildingKind::Mill,
                    BuildingKind::LumberCamp,
                    BuildingKind::MiningCamp,
                    BuildingKind::Barracks,
                ]
                .iter()
                .filter(|&&k| owns(k))
                .count()
                    >= 2
            }
            Age::Crown => owns(BuildingKind::Smithy) && owns(BuildingKind::Stable),
        }
    }

    /// Attack range of a unit of `owner`, including researched upgrades.
    pub fn unit_range(&self, owner: PlayerId, kind: UnitKind) -> i32 {
        let st = kind.stats();
        st.range + self.players[owner as usize].mods.range_bonus(st.class)
    }

    /// Damage per hit against units, before the target's armor.
    pub fn unit_attack(&self, owner: PlayerId, kind: UnitKind) -> f32 {
        let st = kind.stats();
        st.attack + self.players[owner as usize].mods.attack_bonus(st.class)
    }

    /// `(melee, pierce)` armor of a unit of `owner`, including upgrades.
    pub fn unit_armor(&self, owner: PlayerId, kind: UnitKind) -> (f32, f32) {
        let st = kind.stats();
        let m = &self.players[owner as usize].mods;
        (
            st.armor_melee + m.melee_armor_bonus(st.class),
            st.armor_pierce + m.pierce_armor_bonus(st.class),
        )
    }

    fn update_defeat(&mut self) {
        for p in 0..self.players.len() {
            if self.players[p].defeated {
                continue;
            }
            let alive = self
                .entities
                .values()
                .any(|e| e.owner == Some(p as PlayerId) && e.node_kind().is_none());
            if !alive {
                self.players[p].defeated = true;
            }
        }
        let remaining: Vec<PlayerId> = self
            .players
            .iter()
            .filter(|p| !p.defeated)
            .map(|p| p.id)
            .collect();
        if self.players.len() > 1 && remaining.len() == 1 {
            self.winner = Some(remaining[0]);
        }
    }

    /// Walks a unit to a garrison building; the unit is stashed inside by
    /// `process_garrison` once it arrives.
    fn do_garrison(&mut self, e: &mut Entity, building: EntityId) {
        let rect = self
            .entities
            .get(&building)
            .filter(|b| b.alive() && b.is_complete() && b.owner == e.owner)
            .map(|b| b.rect);
        let Some(rect) = rect else {
            e.set_order(Order::Idle);
            return;
        };
        let speed = e.unit_kind().map_or(1.0, |k| k.stats().speed);
        match self.approach(e, rect, 1, speed) {
            Approach::Arrived => {
                self.entering.push((e.id, building));
                e.set_order(Order::Idle);
            }
            Approach::Moving => {}
            Approach::Unreachable => e.set_order(Order::Idle),
        }
    }

    /// Walks a loaded worker to `building`, hands in the cargo and goes back
    /// to work.
    fn do_deposit(
        &mut self,
        e: &mut Entity,
        building: EntityId,
        resume: Option<(EntityId, ResourceKind)>,
    ) {
        let owner = e.owner.expect("units have owners");
        let target = self
            .entities
            .get(&building)
            .filter(|b| b.alive() && b.is_complete() && b.owner == e.owner)
            .map(|b| (b.rect, b.building_kind()));
        let load = e.carrying.filter(|(r, _)| {
            target
                .as_ref()
                .and_then(|(_, k)| *k)
                .is_some_and(|k| k.stats().dropoff.contains(r))
        });
        let (Some((rect, _)), Some((res, amount))) = (target, load) else {
            // The building is gone, or cannot take this load: carry on with
            // the old job (it drops off at the nearest suitable building).
            e.set_order(match (resume, e.carrying) {
                (Some((node, resource)), Some(_)) => Order::Gather {
                    node,
                    resource,
                    returning: true,
                },
                (Some((node, resource)), None) => Order::Gather {
                    node,
                    resource,
                    returning: false,
                },
                _ => Order::Idle,
            });
            return;
        };
        let speed = UnitKind::Worker.stats().speed;
        match self.approach(e, rect, 1, speed) {
            Approach::Arrived => {
                *self.players[owner as usize].stock.get_mut(res) += amount.round() as u32;
                e.carrying = None;
                e.set_order(match resume {
                    Some((node, resource)) => Order::Gather {
                        node,
                        resource,
                        returning: false,
                    },
                    None => Order::Idle,
                });
            }
            Approach::Moving => {}
            Approach::Unreachable => e.set_order(Order::Idle),
        }
    }

    /// Moves units that reached their garrison building inside it.
    fn process_garrison(&mut self) {
        let entering = std::mem::take(&mut self.entering);
        for (unit, building) in entering {
            let room = self.entities.get(&building).is_some_and(|b| {
                b.building_kind()
                    .is_some_and(|k| b.garrison.len() < k.stats().garrison)
            });
            if !room {
                continue;
            }
            if let Some(mut u) = self.entities.remove(&unit) {
                let b = self.entities.get_mut(&building).unwrap();
                // Sheltering at a drop-off building hands in the cargo first,
                // so a worker sent "home" with a full load does not lose it.
                if let (Some((res, amount)), Some(owner)) = (u.carrying, u.owner) {
                    if b.building_kind()
                        .is_some_and(|k| k.stats().dropoff.contains(&res))
                    {
                        *self.players[owner as usize].stock.get_mut(res) += amount.round() as u32;
                        u.carrying = None;
                    }
                }
                b.garrison.push(u);
            }
        }
    }

    /// Lets everyone out of `building` onto free tiles around it.
    fn release_garrison(&mut self, building: &mut Entity) {
        let centre = TilePos::from_vec(building.rect.center());
        let mut taken: Vec<TilePos> = Vec::new();
        for mut u in std::mem::take(&mut building.garrison) {
            let spot = (0..40)
                .flat_map(|r| {
                    let r: i32 = r;
                    (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (dx, dy)))
                })
                .map(|(dx, dy)| TilePos::new(centre.x + dx, centre.y + dy))
                .find(|t| {
                    self.map.is_walkable(*t) && !taken.contains(t) && !building.rect.contains(*t)
                });
            let Some(t) = spot else {
                // No free ground anywhere near: keep the unit inside rather
                // than let it vanish.
                building.garrison.push(u);
                continue;
            };
            taken.push(t);
            u.pos = t.center();
            let next = u.resume.take().unwrap_or(Order::Idle);
            u.set_order(next);
            if next == Order::Idle {
                u.next_orders.clear();
            }
            self.grid.note_new(u.id);
            self.entities.insert(u.id, u);
        }
    }

    /// Arrow volleys from buildings with a `defense`. Garrisoned units add arrows.
    fn building_defense(&mut self, e: &mut Entity) {
        e.cooldown = (e.cooldown - DT).max(0.0);
        let Some(kind) = e.building_kind() else {
            return;
        };
        let Some(def) = kind.stats().defense else {
            return;
        };
        if e.cooldown > 0.0 {
            return;
        }
        let owner = e.owner;
        let from = e.rect.center();
        let mut best: Option<(f32, EntityId)> = None;
        for t in self.entities.values() {
            if t.unit_kind().is_none() || !t.alive() || !self.is_enemy(owner, t) {
                continue;
            }
            let d = t.pos.distance(from);
            if d <= def.range && best.is_none_or(|b| d < b.0) {
                best = Some((d, t.id));
            }
        }
        let Some((_, target)) = best else { return };
        let arrows = 1 + e.garrison.len();
        let flee = self.flee_spot(self.entities[&target].pos, from);
        let t = self.entities.get_mut(&target).unwrap();
        react_to_hit(t, e.id, flee);
        let tk = t.unit_kind().unwrap();
        let ts = tk.stats();
        let armor = ts.armor_pierce
            + t.owner.map_or(0.0, |o| {
                self.players[o as usize].mods.pierce_armor_bonus(ts.class)
            });
        t.hp -= arrows as f32 * (def.damage - armor).max(1.0);
        let to = t.pos;
        e.cooldown = def.cooldown;
        self.effects.push(Effect {
            from,
            to,
            ranged: true,
            ttl: 0.25,
        });
    }

    fn update_building(&mut self, e: &mut Entity) {
        if !e.is_complete() {
            return;
        }
        let owner = e.owner.expect("buildings have owners");
        if let Some((research, elapsed)) = e.research {
            let elapsed = elapsed + DT;
            if elapsed >= research.time() {
                e.research = None;
                self.finish_research(owner, research);
            } else {
                e.research = Some((research, elapsed));
            }
        }
        self.building_defense(e);
        if e.queue.is_empty() {
            return;
        }
        // `e` is temporarily out of `entities` while it updates, so add its own
        // population room back in.
        let own_room = e.building_kind().map_or(0, |k| k.stats().pop_provided);
        // The same goes for the units sheltering inside it, which `pop_used`
        // counts through the building.
        let cap = (self.pop_cap(owner) + own_room).min(POP_LIMIT);
        let used = self.pop_used(owner) + e.garrison.len() as u32;
        if e.train_timer == 0.0 && used >= cap {
            return; // housed: wait for more population room
        }
        let unit = *e.queue.front().unwrap();
        e.train_timer += DT;
        if e.train_timer < unit.stats().train_time {
            return;
        }
        let center = TilePos::from_vec(e.rect.center());
        let Some(spawn) = self.map.nearest_walkable(center, 8) else {
            return; // boxed in: hold the unit until there is room
        };
        e.queue.pop_front();
        e.train_timer = 0.0;
        let id = self.spawn_unit(owner, unit, spawn.center());
        if let Some(rally) = e.rally {
            let order = self.rally_work(owner, unit, rally, e.rally_target);
            self.entities
                .get_mut(&id)
                .unwrap()
                .set_order(order.unwrap_or(Order::Move { target: rally }));
        }
    }

    /// What a rally point placed at `pos` by `player` lands on: an own unit,
    /// a resource node or own farm the player knows about, an own construction
    /// site, or an own finished building with room inside.
    fn rally_target_at(&self, player: PlayerId, pos: Vec2) -> Option<RallyTarget> {
        let unit = self
            .entities
            .values()
            .filter(|u| u.owner == Some(player) && u.alive() && u.unit_kind().is_some())
            .map(|u| (u.pos.distance(pos), u.id))
            .filter(|(d, _)| *d <= 0.6)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, unit)) = unit {
            return Some(RallyTarget::Follow { unit });
        }
        let tile = TilePos::from_vec(pos);
        self.entities
            .values()
            .filter(|t| t.unit_kind().is_none() && t.rect.contains(tile))
            .filter(|t| self.knows(player, t.id) || t.owner == Some(player))
            .find_map(|t| {
                if let Some(resource) = self.gatherable(player, t) {
                    return Some(RallyTarget::Gather {
                        node: t.id,
                        resource,
                    });
                }
                if t.owner != Some(player) || !t.alive() {
                    return None;
                }
                let k = t.building_kind()?;
                if !t.is_complete() {
                    Some(RallyTarget::Build { site: t.id })
                } else if k.stats().garrison > 0 {
                    Some(RallyTarget::Garrison { building: t.id })
                } else {
                    None
                }
            })
    }

    /// The order a freshly trained unit gets from its building's rally target.
    /// Workers gather and build; every unit can garrison or follow.
    fn rally_work(
        &self,
        owner: PlayerId,
        unit: UnitKind,
        rally: Vec2,
        target: Option<RallyTarget>,
    ) -> Option<Order> {
        let worker = unit == UnitKind::Worker;
        match target? {
            RallyTarget::Gather { node, resource } if worker => {
                self.resume_gather(owner, node, resource, rally)
            }
            RallyTarget::Build { site } if worker => {
                let s = self.entities.get(&site)?;
                if s.owner == Some(owner) && s.alive() && !s.is_complete() {
                    Some(Order::Build { site })
                } else {
                    // Finished in the meantime: farm it if it is a free farm,
                    // otherwise help the next construction nearby.
                    self.find_free_farm(owner, s.rect.center(), 0.5)
                        .map(|node| Order::Gather {
                            node,
                            resource: ResourceKind::Food,
                            returning: false,
                        })
                        .or_else(|| {
                            self.next_site_near(owner, s.rect.center())
                                .map(|site| Order::Build { site })
                        })
                }
            }
            RallyTarget::Garrison { building } => self
                .entities
                .get(&building)
                .filter(|b| b.owner == Some(owner) && b.alive() && b.is_complete())
                .map(|_| Order::Garrison { building }),
            RallyTarget::Follow { unit } => self
                .entities
                .get(&unit)
                .filter(|u| u.owner == Some(owner) && u.alive())
                .map(|_| Order::Follow { target: unit }),
            _ => None,
        }
    }

    /// Gather order for going back to `node` (last seen at `pos`): the node
    /// itself if it still yields `resource` (and, for a farm, nobody else works
    /// it), otherwise the nearest free farm or node of the same kind.
    fn resume_gather(
        &self,
        owner: PlayerId,
        node: EntityId,
        resource: ResourceKind,
        pos: Vec2,
    ) -> Option<Order> {
        let usable = self.entities.get(&node).is_some_and(|n| {
            self.gatherable(owner, n) == Some(resource)
                && (n.building_kind() != Some(BuildingKind::Farm) || !self.farm_taken(node))
        });
        let node = if usable {
            node
        } else if resource == ResourceKind::Food {
            self.find_free_farm(owner, pos, NODE_SEARCH_RADIUS)
                .or_else(|| self.find_node(resource, pos, NODE_SEARCH_RADIUS, None))?
        } else {
            self.find_node(resource, pos, NODE_SEARCH_RADIUS, None)?
        };
        Some(Order::Gather {
            node,
            resource,
            returning: false,
        })
    }

    /// Whether some unit is working (or walking to) `farm`.
    fn farm_taken(&self, farm: EntityId) -> bool {
        self.entities
            .values()
            .any(|u| matches!(u.order, Order::Gather { node, .. } if node == farm))
    }

    fn update_unit(&mut self, e: &mut Entity) {
        let kind = e.unit_kind().unwrap();
        e.cooldown = (e.cooldown - DT).max(0.0);

        // A foundation may have been placed on top of us: step out.
        if !self.map.is_walkable(e.tile()) {
            if let Some(t) = self.map.nearest_walkable(e.tile(), 6) {
                e.pos = t.center();
                e.path.clear();
                e.path_goal = None;
            }
        }

        let st = kind.stats();
        match e.order {
            Order::Idle => {
                if kind.is_military() {
                    if let Some(t) = self.find_enemy_near_filtered(
                        e.owner,
                        e.pos,
                        st.sight,
                        kind.buildings_only(),
                    ) {
                        e.set_order(Order::Attack {
                            target: t,
                            resume: None,
                        });
                    }
                }
            }
            Order::Move { target } => {
                let goal = Rect::tile(TilePos::from_vec(target));
                if !matches!(self.approach(e, goal, 0, st.speed), Approach::Moving) {
                    e.set_order(Order::Idle);
                }
            }
            Order::AttackMove { target } => {
                if let Some(t) =
                    self.find_enemy_near_filtered(e.owner, e.pos, st.sight, kind.buildings_only())
                {
                    e.set_order(Order::Attack {
                        target: t,
                        resume: Some(target),
                    });
                } else {
                    let goal = Rect::tile(TilePos::from_vec(target));
                    if !matches!(self.approach(e, goal, 0, st.speed), Approach::Moving) {
                        e.set_order(Order::Idle);
                    }
                }
            }
            Order::Attack { target, resume } => self.do_attack(e, kind, target, resume),
            Order::Gather {
                node,
                resource,
                returning,
            } => self.do_gather(e, node, resource, returning),
            Order::Build { site } => self.do_build(e, site),
            Order::Garrison { building } => self.do_garrison(e, building),
            Order::Deposit { building, resume } => self.do_deposit(e, building, resume),
            Order::Follow { target } => {
                let goal = self
                    .entities
                    .get(&target)
                    .filter(|t| t.alive() && t.owner == e.owner && t.unit_kind().is_some())
                    .map(|t| Rect::tile(t.tile()));
                match goal {
                    Some(goal) => {
                        if matches!(self.approach(e, goal, 1, st.speed), Approach::Unreachable) {
                            e.path.clear();
                            e.path_goal = None;
                        }
                    }
                    None => e.set_order(Order::Idle),
                }
            }
        }
        if e.order == Order::Idle {
            if let Some(next) = e.next_orders.pop_front() {
                e.set_order(next);
            }
        }
    }

    /// Moves `e` towards the region within `reach` tiles of `goal`.
    fn approach(&mut self, e: &mut Entity, goal: Rect, reach: i32, speed: f32) -> Approach {
        if goal.cheb_dist(e.tile()) <= reach {
            e.path.clear();
            e.path_goal = None;
            return Approach::Arrived;
        }
        if e.path.is_empty() || e.path_goal != Some((goal, reach)) {
            let mut p = find_path(&self.map, e.tile(), goal, reach);
            if p.is_empty() {
                e.path_goal = None;
                return Approach::Unreachable;
            }
            p.reverse();
            e.path = p;
            e.path_goal = Some((goal, reach));
        }
        self.follow_path(e, speed);
        Approach::Moving
    }

    fn follow_path(&self, e: &mut Entity, speed: f32) {
        let speed = e.pace.map_or(speed, |p| speed.min(p));
        let mut budget = speed * DT;
        while budget > 0.0 {
            let Some(&next) = e.path.last() else { break };
            if !self.map.is_walkable(next) {
                // Path got blocked (new building): force a re-plan next tick.
                e.path.clear();
                e.path_goal = None;
                break;
            }
            let delta = next.center() - e.pos;
            let dist = delta.length();
            if dist <= budget {
                e.pos = next.center();
                budget -= dist;
                e.path.pop();
            } else {
                e.pos = e.pos + delta * (budget / dist);
                budget = 0.0;
            }
        }
    }

    /// While working on `rect`, steps the worker up to the resource until its
    /// body is `WORK_STANDOFF` tiles from the edge, so the tool reaches the
    /// tree or rock instead of swinging at empty air. It stays on the tile it
    /// arrived on (that tile is walkable and was already chosen by the path).
    fn close_in(&self, e: &mut Entity, rect: Rect, speed: f32) {
        let nx = e.pos.x.clamp(rect.x as f32, (rect.x + rect.w) as f32);
        let ny = e.pos.y.clamp(rect.y as f32, (rect.y + rect.h) as f32);
        let delta = Vec2::new(nx - e.pos.x, ny - e.pos.y);
        let gap = delta.length() - WORK_STANDOFF;
        if gap <= 0.01 {
            return;
        }
        let step = gap.min(speed * DT);
        let to = e.pos + delta * (step / delta.length());
        if TilePos::from_vec(to) == e.tile() {
            e.pos = to;
        }
    }

    fn do_attack(
        &mut self,
        e: &mut Entity,
        kind: UnitKind,
        target: EntityId,
        resume: Option<Vec2>,
    ) {
        let st = kind.stats();
        let (attack_bonus, range_bonus) = e.owner.map_or((0.0, 0), |o| {
            let m = &self.players[o as usize].mods;
            (m.attack_bonus(st.class), m.range_bonus(st.class))
        });
        let range = st.range + range_bonus;
        // Target footprint, position, and for units the class and the armor
        // that applies to this attack (base armor plus researched upgrades).
        let target_info = self
            .entities
            .get(&target)
            .filter(|t| t.alive() && self.is_enemy(e.owner, t))
            .map(|t| {
                let unit = t.unit_kind().map(|tk| {
                    let ts = tk.stats();
                    let tm = t.owner.map(|o| &self.players[o as usize].mods);
                    let armor = match st.attack_type {
                        AttackType::Melee => {
                            ts.armor_melee + tm.map_or(0.0, |m| m.melee_armor_bonus(ts.class))
                        }
                        AttackType::Pierce => {
                            ts.armor_pierce + tm.map_or(0.0, |m| m.pierce_armor_bonus(ts.class))
                        }
                    };
                    (ts.class, armor)
                });
                (t.footprint(), t.pos, unit)
            });
        let Some((rect, tpos, unit_target)) = target_info else {
            e.set_order(resume.map_or(Order::Idle, |p| Order::AttackMove { target: p }));
            return;
        };
        match self.approach(e, rect, range, st.speed) {
            Approach::Arrived => {
                if e.cooldown <= 0.0 {
                    let dmg = match unit_target {
                        None => st.building_attack,
                        Some((class, armor)) => {
                            let bonus = st
                                .bonus
                                .iter()
                                .find(|(c, _)| *c == class)
                                .map_or(0.0, |(_, b)| *b);
                            (st.attack + attack_bonus + bonus - armor).max(1.0)
                        }
                    };
                    e.cooldown = st.cooldown;
                    self.effects.push(Effect {
                        from: e.pos,
                        to: tpos,
                        ranged: range > 1,
                        ttl: 0.25,
                    });
                    let flee = self.flee_spot(tpos, e.pos);
                    if let Some(t) = self.entities.get_mut(&target) {
                        t.hp -= dmg;
                        react_to_hit(t, e.id, flee);
                    }
                }
            }
            Approach::Moving => {}
            Approach::Unreachable => {
                e.set_order(resume.map_or(Order::Idle, |p| Order::AttackMove { target: p }))
            }
        }
    }

    fn do_gather(
        &mut self,
        e: &mut Entity,
        node: EntityId,
        resource: ResourceKind,
        returning: bool,
    ) {
        let owner = e.owner.expect("units have owners");
        let speed = UnitKind::Worker.stats().speed;
        let carried = match e.carrying {
            Some((r, a)) if r == resource => a,
            _ => 0.0,
        };

        let capacity = CARRY_CAPACITY + self.players[owner as usize].mods.carry;
        if returning || carried >= capacity {
            let Some(drop) = self.nearest_dropoff(owner, e.pos, resource) else {
                e.set_order(Order::Idle);
                return;
            };
            let rect = self.entities[&drop].rect;
            match self.approach(e, rect, 1, speed) {
                Approach::Arrived => {
                    *self.players[owner as usize].stock.get_mut(resource) += carried.round() as u32;
                    e.carrying = None;
                    e.order = Order::Gather {
                        node,
                        resource,
                        returning: false,
                    };
                }
                Approach::Moving => {
                    e.order = Order::Gather {
                        node,
                        resource,
                        returning: true,
                    };
                }
                Approach::Unreachable => e.set_order(Order::Idle),
            }
            return;
        }

        let node_ok = self
            .entities
            .get(&node)
            .is_some_and(|n| self.gatherable(owner, n) == Some(resource));
        let node = if node_ok {
            node
        } else {
            let next = if resource == ResourceKind::Food {
                self.find_free_farm(owner, e.pos, NODE_SEARCH_RADIUS)
                    .or_else(|| self.find_node(resource, e.pos, NODE_SEARCH_RADIUS, Some(node)))
            } else {
                self.find_node(resource, e.pos, NODE_SEARCH_RADIUS, Some(node))
            };
            match next {
                Some(n) => {
                    e.set_order(Order::Gather {
                        node: n,
                        resource,
                        returning: false,
                    });
                    n
                }
                None => {
                    e.set_order(if carried > 0.0 {
                        Order::Gather {
                            node,
                            resource,
                            returning: true,
                        }
                    } else {
                        Order::Idle
                    });
                    return;
                }
            }
        };

        let (rect, node_pos) = {
            let n = &self.entities[&node];
            (n.rect, n.pos)
        };
        e.last_gather = Some((node, resource, node_pos));
        match self.approach(e, rect, 1, speed) {
            Approach::Arrived => {
                self.close_in(e, rect, speed);
                let player = &mut self.players[owner as usize];
                let n = self.entities.get_mut(&node).unwrap();
                let rate = resource.gather_rate() * player.mods.gather_multiplier(resource);
                let take = (rate * DT).min(n.amount).min(capacity - carried);
                n.amount -= take;
                let mut reseeded = false;
                if n.amount <= 0.0 && n.building_kind() == Some(BuildingKind::Farm) {
                    if player.auto_reseed && player.stock.pay(&BuildingKind::Farm.stats().cost) {
                        // Back to a foundation that this farmer rebuilds.
                        n.amount = 0.0;
                        n.progress = 0.0;
                        n.hp = 1.0;
                        reseeded = true;
                    } else {
                        n.hp = 0.0; // exhausted farms disappear
                    }
                }
                let now = carried + take;
                e.carrying = Some((resource, now));
                if reseeded {
                    e.set_order(Order::Build { site: node });
                    return;
                }
                if now >= capacity - 1e-3 {
                    e.order = Order::Gather {
                        node,
                        resource,
                        returning: true,
                    };
                }
            }
            Approach::Moving => {}
            Approach::Unreachable => {
                // Probably a tree deep inside a forest: try a neighbour.
                match self.find_node(resource, rect.center(), NODE_SEARCH_RADIUS, Some(node)) {
                    Some(n) if n != node => e.set_order(Order::Gather {
                        node: n,
                        resource,
                        returning: false,
                    }),
                    _ => e.set_order(Order::Idle),
                }
            }
        }
    }

    fn do_build(&mut self, e: &mut Entity, site: EntityId) {
        let speed = UnitKind::Worker.stats().speed;
        let site_info = self
            .entities
            .get(&site)
            .filter(|s| s.owner == e.owner && s.alive() && !s.is_complete())
            .and_then(|s| s.building_kind().map(|k| (s.rect, k)));
        let Some((rect, kind)) = site_info else {
            self.after_build(e, site);
            return;
        };
        match self.approach(e, rect, 1, speed) {
            Approach::Arrived => {
                self.close_in(e, rect, speed);
                let s = self.entities.get_mut(&site).unwrap();
                let delta = DT / kind.stats().build_time;
                s.progress = (s.progress + delta).min(1.0);
                s.hp = (s.hp + s.max_hp * delta).min(s.max_hp);
                if s.progress >= 1.0 && kind == BuildingKind::Farm {
                    s.amount = FARM_FOOD;
                }
                if s.progress >= 1.0 {
                    self.after_build(e, site);
                }
            }
            Approach::Moving => {}
            Approach::Unreachable => e.set_order(Order::Idle),
        }
    }

    /// What a worker does once its construction is over: its next queued
    /// order; else farm the farm it just built if nobody else works it; else
    /// help the nearest unfinished construction; else gather next to the new
    /// drop-off building; else go back to the node it gathered from before
    /// (or to whatever it is carrying).
    fn after_build(&mut self, e: &mut Entity, site: EntityId) {
        if !e.next_orders.is_empty() {
            e.set_order(Order::Idle); // the queue takes over in update_unit
            return;
        }
        let owner = e.owner.expect("units have owners");
        let built = self.entities.get(&site);
        let farm_free = built.is_some_and(|s| {
            s.building_kind() == Some(BuildingKind::Farm)
                && self.gatherable(owner, s).is_some()
                && !self.farm_taken(site)
        });
        let next = if farm_free {
            Some(Order::Gather {
                node: site,
                resource: ResourceKind::Food,
                returning: false,
            })
        } else {
            self.next_site_near(owner, e.pos)
                .map(|site| Order::Build { site })
                .or_else(|| {
                    let s = built.filter(|s| s.is_complete() && s.alive())?;
                    let k = s.building_kind()?;
                    if k == BuildingKind::TownHall {
                        return None;
                    }
                    k.stats().dropoff.iter().find_map(|&r| {
                        self.find_node(r, s.rect.center(), 8.0, None)
                            .map(|n| Order::Gather {
                                node: n,
                                resource: r,
                                returning: false,
                            })
                    })
                })
                .or_else(|| {
                    let (node, r, pos) = e.last_gather?;
                    self.resume_gather(owner, node, r, pos)
                })
                .or_else(|| {
                    let (r, _) = e.carrying.filter(|(_, a)| *a > 0.0)?;
                    self.resume_gather(owner, EntityId(u32::MAX), r, e.pos)
                })
        };
        e.set_order(next.unwrap_or(Order::Idle));
    }

    /// Where a unit at `pos` runs to, away from a threat at `threat`.
    fn flee_spot(&self, pos: Vec2, threat: Vec2) -> Option<Vec2> {
        let away = pos - threat;
        let len = away.length();
        let dir = if len > 1e-3 {
            away * (1.0 / len)
        } else {
            Vec2::new(1.0, 0.0)
        };
        let p = pos + dir * FLEE_DISTANCE;
        let max_x = (self.map.width - 1) as f32;
        let max_y = (self.map.height - 1) as f32;
        let p = Vec2::new(p.x.clamp(0.0, max_x), p.y.clamp(0.0, max_y));
        self.map
            .nearest_walkable(TilePos::from_vec(p), 4)
            .map(|t| t.center())
    }

    /// Nearest own unfinished construction within [`SITE_SEARCH_RADIUS`].
    fn next_site_near(&self, owner: PlayerId, pos: Vec2) -> Option<EntityId> {
        self.entities
            .values()
            .filter(|s| s.owner == Some(owner) && s.alive() && !s.is_complete())
            .filter(|s| s.building_kind().is_some())
            .map(|s| (s.rect.dist_to_point(pos), s.id))
            .filter(|(d, _)| *d <= SITE_SEARCH_RADIUS)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    }
}

/// How an idle unit reacts to being hit by `attacker`: soldiers fight back,
/// workers run to `flee` (busy units keep doing what they were told).
fn react_to_hit(t: &mut Entity, attacker: EntityId, flee: Option<Vec2>) {
    if t.order != Order::Idle || !t.next_orders.is_empty() {
        return;
    }
    match t.unit_kind() {
        Some(k) if k.is_military() => t.set_order(Order::Attack {
            target: attacker,
            resume: None,
        }),
        Some(UnitKind::Worker) => {
            if let Some(p) = flee {
                t.set_order(Order::Move { target: p });
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare_world() -> World {
        let mut w = World::new(
            Map::new(40, 40),
            &["A", "B"],
            Stock::new(200, 200, 100, 200),
        );
        w.set_fog(false);
        w
    }

    /// Player B owns a far-away house so the game does not end immediately.
    fn world() -> World {
        let mut w = bare_world();
        w.spawn_building(1, BuildingKind::House, TilePos::new(36, 36), true)
            .unwrap();
        w
    }

    fn run(w: &mut World, seconds: f32) {
        for _ in 0..(seconds * TICKS_PER_SECOND as f32) as u32 {
            w.step();
        }
    }

    #[test]
    fn worker_gathers_and_deposits() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(12, 6)).unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 6.5));
        w.issue(
            0,
            Command::Gather {
                units: vec![worker],
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 40.0);
        assert!(
            w.players[0].stock.wood >= 220,
            "wood = {}",
            w.players[0].stock.wood
        );
        assert!(w.entities[&tree].amount < 80.0);
    }

    #[test]
    fn training_costs_and_spawns() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        assert_eq!(w.players[0].stock.food, 150);
        assert_eq!(w.pop_used(0), 0);
        run(&mut w, 8.5);
        assert_eq!(w.pop_used(0), 1);
    }

    #[test]
    fn builder_moves_on_to_the_next_site() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(12.5, 6.5));
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(13, 5),
            },
        )
        .unwrap();
        let first = w.entities.keys().copied().max().unwrap();
        // A second house placed with nobody assigned to it.
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(17, 5),
            },
        )
        .unwrap();
        let second = w.entities.keys().copied().max().unwrap();
        w.issue(
            0,
            Command::Construct {
                units: vec![worker],
                site: first,
            },
        )
        .unwrap();
        run(&mut w, 60.0);
        assert!(w.entities[&first].is_complete());
        assert!(w.entities[&second].is_complete());
    }

    #[test]
    fn builder_of_a_house_resumes_what_it_carried() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        w.spawn_node(NodeKind::Tree, TilePos::new(16, 9)).unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(12.5, 6.5));
        w.entities.get_mut(&worker).unwrap().carrying = Some((ResourceKind::Wood, 4.0));
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(13, 5),
            },
        )
        .unwrap();
        run(&mut w, 40.0);
        assert!(matches!(
            w.entities[&worker].order,
            Order::Gather {
                resource: ResourceKind::Wood,
                ..
            }
        ));
    }

    #[test]
    fn rally_on_a_resource_sends_new_workers_to_gather_it() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(12, 6)).unwrap();
        let spare = w.spawn_node(NodeKind::Tree, TilePos::new(13, 8)).unwrap();
        w.issue(
            0,
            Command::SetRally {
                building: th,
                pos: Vec2::new(12.4, 6.6),
            },
        )
        .unwrap();
        assert_eq!(
            w.entities[&th].rally_target,
            Some(RallyTarget::Gather {
                node: tree,
                resource: ResourceKind::Wood
            })
        );
        for _ in 0..2 {
            w.issue(
                0,
                Command::Train {
                    building: th,
                    unit: UnitKind::Worker,
                },
            )
            .unwrap();
        }
        run(&mut w, 8.5);
        let first = w.entities.keys().copied().max().unwrap();
        assert!(matches!(w.entities[&first].order, Order::Gather { node, .. } if node == tree));
        // The tree is cut down before the second worker comes out.
        w.entities.get_mut(&tree).unwrap().amount = 0.0;
        run(&mut w, 8.5);
        let second = w.entities.keys().copied().max().unwrap();
        assert_ne!(first, second);
        assert!(matches!(w.entities[&second].order, Order::Gather { node, .. } if node == spare));
    }

    #[test]
    fn rally_on_open_ground_just_walks_there() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        w.issue(
            0,
            Command::SetRally {
                building: th,
                pos: Vec2::new(14.5, 14.5),
            },
        )
        .unwrap();
        assert_eq!(w.entities[&th].rally_target, None);
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        run(&mut w, 8.5);
        let worker = w.entities.keys().copied().max().unwrap();
        assert!(matches!(w.entities[&worker].order, Order::Move { .. }));
    }

    #[test]
    fn rally_on_a_construction_site_sends_new_workers_to_build() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let helper = w.spawn_unit(0, UnitKind::Worker, Vec2::new(20.5, 20.5));
        w.issue(
            0,
            Command::Build {
                units: vec![helper],
                kind: BuildingKind::House,
                tile: TilePos::new(12, 5),
            },
        )
        .unwrap();
        let site = w.entities.keys().copied().max().unwrap();
        w.issue(
            0,
            Command::Stop {
                units: vec![helper],
            },
        )
        .unwrap();
        w.issue(
            0,
            Command::SetRally {
                building: th,
                pos: Vec2::new(12.5, 5.5),
            },
        )
        .unwrap();
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        run(&mut w, 8.5);
        let worker = w.entities.keys().copied().max().unwrap();
        assert!(matches!(w.entities[&worker].order, Order::Build { site: s } if s == site));
    }

    fn newest(w: &World) -> EntityId {
        w.entities.keys().copied().max().unwrap()
    }

    fn train_worker(w: &mut World, th: EntityId) -> EntityId {
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        run(w, 8.5);
        newest(w)
    }

    #[test]
    fn shift_queue_builds_then_gathers() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(20, 12)).unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(12.5, 6.5));
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(13, 5),
            },
        )
        .unwrap();
        w.issue(
            0,
            Command::Queue {
                command: Box::new(Command::Build {
                    units: vec![worker],
                    kind: BuildingKind::House,
                    tile: TilePos::new(13, 9),
                }),
            },
        )
        .unwrap();
        w.issue(
            0,
            Command::Queue {
                command: Box::new(Command::Gather {
                    units: vec![worker],
                    node: tree,
                }),
            },
        )
        .unwrap();
        assert_eq!(w.entities[&worker].next_orders.len(), 2);
        run(&mut w, 60.0);
        let houses = w
            .entities
            .values()
            .filter(|e| {
                e.owner == Some(0)
                    && e.building_kind() == Some(BuildingKind::House)
                    && e.is_complete()
            })
            .count();
        assert_eq!(houses, 2);
        assert!(matches!(w.entities[&worker].order, Order::Gather { node, .. } if node == tree));
        // A plain command replaces the queue.
        w.issue(
            0,
            Command::Stop {
                units: vec![worker],
            },
        )
        .unwrap();
        assert!(w.entities[&worker].next_orders.is_empty());
    }

    #[test]
    fn builder_goes_back_to_the_resource_it_was_working() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(16, 9)).unwrap();
        w.spawn_node(NodeKind::Tree, TilePos::new(30, 30)).unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(14.5, 8.5));
        w.issue(
            0,
            Command::Gather {
                units: vec![worker],
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 2.0);
        // Dropped off (carrying nothing) and sent to build a house.
        w.entities.get_mut(&worker).unwrap().carrying = None;
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(13, 5),
            },
        )
        .unwrap();
        run(&mut w, 40.0);
        assert!(matches!(w.entities[&worker].order, Order::Gather { node, .. } if node == tree));
    }

    #[test]
    fn exhausted_farm_is_rebuilt_when_enabled() {
        for on in [true, false] {
            let mut w = world();
            w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
                .unwrap();
            let farm = w
                .spawn_building(0, BuildingKind::Farm, TilePos::new(9, 5), true)
                .unwrap();
            w.entities.get_mut(&farm).unwrap().amount = 5.0;
            w.issue(0, Command::SetAutoReseed { on }).unwrap();
            let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 8.5));
            w.issue(
                0,
                Command::Gather {
                    units: vec![worker],
                    node: farm,
                },
            )
            .unwrap();
            let wood = w.players[0].stock.wood;
            run(&mut w, 8.0);
            if on {
                assert_eq!(w.players[0].stock.wood, wood - 60);
                assert!(w.entities[&farm].amount > 0.0 || !w.entities[&farm].is_complete());
                assert!(w.entities.contains_key(&farm));
            } else {
                assert!(!w.entities.contains_key(&farm));
                assert_eq!(w.players[0].stock.wood, wood);
            }
        }
    }

    #[test]
    fn alarm_shelters_workers_and_all_clear_sends_them_back() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(12, 6)).unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5, 6.5));
        w.issue(
            0,
            Command::Gather {
                units: vec![worker],
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 1.0);
        w.issue(0, Command::Alarm { building: th }).unwrap();
        run(&mut w, 10.0);
        assert!(!w.entities.contains_key(&worker));
        assert_eq!(w.entities[&th].garrison.len(), 1);
        w.issue(0, Command::AllClear { building: th }).unwrap();
        assert!(w.entities[&th].garrison.is_empty());
        assert!(matches!(w.entities[&worker].order, Order::Gather { node, .. } if node == tree));
    }

    #[test]
    fn hit_workers_run_and_idle_soldiers_hit_back() {
        let mut w = world();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5, 10.5));
        let busy = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5, 14.5));
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(10, 16)).unwrap();
        w.issue(
            0,
            Command::Gather {
                units: vec![busy],
                node: tree,
            },
        )
        .unwrap();
        let sword = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(20.5, 20.5));
        let enemy = w.spawn_unit(1, UnitKind::Soldier, Vec2::new(11.5, 10.5));
        w.issue(
            1,
            Command::Attack {
                units: vec![enemy],
                target: worker,
            },
        )
        .unwrap();
        w.issue(
            1,
            Command::Attack {
                units: vec![enemy],
                target: sword,
            },
        )
        .unwrap();
        // Hit the worker directly through the same path combat uses.
        let flee = w.flee_spot(Vec2::new(10.5, 10.5), Vec2::new(11.5, 10.5));
        react_to_hit(w.entities.get_mut(&worker).unwrap(), enemy, flee);
        let Order::Move { target } = w.entities[&worker].order else {
            panic!("worker should flee, has {:?}", w.entities[&worker].order);
        };
        assert!(target.x < 10.5);
        // A busy worker keeps working, an idle soldier turns on the attacker.
        react_to_hit(w.entities.get_mut(&busy).unwrap(), enemy, flee);
        assert!(matches!(w.entities[&busy].order, Order::Gather { .. }));
        react_to_hit(w.entities.get_mut(&sword).unwrap(), enemy, None);
        assert!(matches!(
            w.entities[&sword].order,
            Order::Attack { target, .. } if target == enemy
        ));
    }

    #[test]
    fn rally_on_a_building_garrisons_and_on_a_unit_follows() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tower = w
            .spawn_building(0, BuildingKind::Tower, TilePos::new(14, 5), true)
            .unwrap();
        w.issue(
            0,
            Command::SetRally {
                building: th,
                pos: Vec2::new(14.5, 5.5),
            },
        )
        .unwrap();
        assert_eq!(
            w.entities[&th].rally_target,
            Some(RallyTarget::Garrison { building: tower })
        );
        let worker = train_worker(&mut w, th);
        assert!(
            matches!(w.entities[&worker].order, Order::Garrison { building } if building == tower)
        );

        let leader = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(20.5, 20.5));
        w.issue(
            0,
            Command::SetRally {
                building: th,
                pos: Vec2::new(20.6, 20.4),
            },
        )
        .unwrap();
        assert_eq!(
            w.entities[&th].rally_target,
            Some(RallyTarget::Follow { unit: leader })
        );
        let follower = train_worker(&mut w, th);
        assert!(
            matches!(w.entities[&follower].order, Order::Follow { target } if target == leader)
        );
        run(&mut w, 30.0);
        assert!(w.entities[&follower].pos.distance(w.entities[&leader].pos) < 3.5);
    }

    #[test]
    fn housed_blocks_training() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        for i in 0..5 {
            w.spawn_unit(0, UnitKind::Worker, Vec2::new(15.5 + i as f32, 15.5));
        }
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        run(&mut w, 20.0);
        assert_eq!(w.pop_used(0), 5);
    }

    #[test]
    fn build_house_raises_pop_cap() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 9.5));
        assert_eq!(w.pop_cap(0), 5);
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(12, 12),
            },
        )
        .unwrap();
        assert_eq!(w.players[0].stock.wood, 175);
        run(&mut w, 20.0);
        assert_eq!(w.pop_cap(0), 10);
    }

    #[test]
    fn farm_is_built_then_farmed() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 9.5));
        w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::Farm,
                tile: TilePos::new(9, 5),
            },
        )
        .unwrap();
        run(&mut w, 60.0);
        assert!(
            w.players[0].stock.food > 230,
            "food = {}",
            w.players[0].stock.food
        );
        assert!(matches!(
            w.entities[&worker].order,
            Order::Gather {
                resource: ResourceKind::Food,
                ..
            }
        ));
    }

    #[test]
    fn units_walk_across_farms_but_nothing_is_built_on_them() {
        let mut w = world();
        let farm = w
            .spawn_building(0, BuildingKind::Farm, TilePos::new(12, 10), true)
            .unwrap();
        // A water wall with a gap exactly where the farm lies: the only way
        // across is over the field.
        for y in 0..40 {
            for x in [12, 13] {
                if !(10..12).contains(&y) {
                    w.map
                        .set_terrain(TilePos::new(x, y), crate::map::Terrain::Water);
                }
            }
        }
        assert!(w.map.is_walkable(TilePos::new(12, 10)));
        assert!(!w.can_place(BuildingKind::House, TilePos::new(12, 10)));
        let soldier = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(5.5, 10.5));
        w.issue(
            0,
            Command::Move {
                units: vec![soldier],
                target: Vec2::new(20.5, 10.5),
            },
        )
        .unwrap();
        run(&mut w, 15.0);
        assert!(w.entities[&soldier].pos.x > 19.0, "soldier did not cross");
        // When the farm is gone the tiles are ordinary ground again.
        w.entities.get_mut(&farm).unwrap().hp = 0.0;
        run(&mut w, 0.2);
        assert!(!w.entities.contains_key(&farm));
        assert!(w.map.is_free(TilePos::new(12, 10)));
    }

    #[test]
    fn invalid_placement_is_rejected() {
        let mut w = world();
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 9.5));
        let r = w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: TilePos::new(6, 6),
            },
        );
        assert_eq!(r, Err(CommandError::InvalidPlacement));
        assert_eq!(w.players[0].stock.wood, 200);
        // Cannot command the enemy's units either.
        let r = w.issue(
            1,
            Command::Stop {
                units: vec![worker],
            },
        );
        assert_eq!(r, Err(CommandError::NoValidUnits));
        let _ = th;
    }

    #[test]
    fn soldiers_fight_and_win_is_detected() {
        let mut w = bare_world();
        let a: Vec<_> = (0..3)
            .map(|i| w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 10.5 + i as f32)))
            .collect();
        let b = w.spawn_unit(1, UnitKind::Worker, Vec2::new(20.5, 10.5));
        w.issue(
            0,
            Command::Attack {
                units: a,
                target: b,
            },
        )
        .unwrap();
        run(&mut w, 20.0);
        assert!(!w.entities.contains_key(&b));
        assert_eq!(w.winner, Some(0));
    }

    /// The grid answer must equal a scan of every entity, also when units have
    /// moved since the snapshot and when something spawned mid-tick.
    #[test]
    fn enemy_search_matches_a_full_scan() {
        fn scan(
            w: &World,
            owner: Option<PlayerId>,
            pos: Vec2,
            radius: f32,
            bo: bool,
        ) -> Option<EntityId> {
            let mut best: Option<(bool, f32, EntityId)> = None;
            for e in w.entities.values() {
                if !e.alive() || !w.is_enemy(owner, e) || (bo && e.building_kind().is_none()) {
                    continue;
                }
                let d = e.footprint().dist_to_point(pos);
                if d > radius {
                    continue;
                }
                let key = (e.building_kind().is_some(), d, e.id);
                if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
                    best = Some(key);
                }
            }
            best.map(|b| b.2)
        }
        let mut w = bare_world();
        let mut rng = crate::rng::Rng::new(5);
        for i in 0..120 {
            let p = Vec2::new(rng.range(2, 30) as f32 + 0.5, rng.range(2, 30) as f32 + 0.5);
            let kind = [UnitKind::Soldier, UnitKind::Archer, UnitKind::Rider][i % 3];
            w.spawn_unit((i % 2) as PlayerId, kind, p);
        }
        w.spawn_building(1, BuildingKind::House, TilePos::new(20, 20), true);
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(8, 8), true);
        let ids: Vec<EntityId> = w
            .entities
            .values()
            .filter(|e| e.owner == Some(0) && e.unit_kind().is_some())
            .map(|e| e.id)
            .collect();
        w.issue(
            0,
            Command::Move {
                units: ids,
                target: Vec2::new(30.5, 30.5),
            },
        )
        .unwrap();
        for step in 0..40 {
            w.step();
            if step % 8 == 0 {
                // Appears after the snapshot of the next tick is taken: must still be found.
                w.grid.rebuild(&w.entities);
                w.spawn_unit(1, UnitKind::Pikeman, Vec2::new(15.5, 15.5));
            }
            for owner in [Some(0), Some(1), None] {
                for _ in 0..20 {
                    let pos = Vec2::new(
                        rng.range(0, 640) as f32 / 20.0,
                        rng.range(0, 640) as f32 / 20.0,
                    );
                    let radius = rng.range(1, 90) as f32 / 10.0;
                    for bo in [false, true] {
                        assert_eq!(
                            w.find_enemy_near_filtered(owner, pos, radius, bo),
                            scan(&w, owner, pos, radius, bo),
                            "step {step} owner {owner:?} pos {pos:?} radius {radius}"
                        );
                    }
                }
            }
        }
    }

    fn fog_world() -> World {
        let mut w = World::new(
            Map::new(60, 60),
            &["A", "B"],
            Stock::new(200, 200, 100, 200),
        );
        w.spawn_building(0, BuildingKind::House, TilePos::new(2, 2), true)
            .unwrap();
        w.spawn_building(1, BuildingKind::House, TilePos::new(56, 56), true)
            .unwrap();
        w
    }

    #[test]
    fn units_see_radius_and_exploration_persists() {
        let mut w = fog_world();
        let scout = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5, 10.5));
        w.update_vision();
        let v = &w.vision[0];
        assert!(v.is_visible(TilePos::new(10, 10)));
        assert!(v.is_visible(TilePos::new(13, 10)));
        assert!(!v.is_visible(TilePos::new(20, 10)));
        assert!(!v.is_explored(TilePos::new(20, 10)));
        // Move away: the old area stays explored but is no longer visible.
        w.issue(
            0,
            Command::Move {
                units: vec![scout],
                target: Vec2::new(30.5, 10.5),
            },
        )
        .unwrap();
        run(&mut w, 15.0);
        let v = &w.vision[0];
        assert!(!v.is_visible(TilePos::new(10, 10)));
        assert!(v.is_explored(TilePos::new(10, 10)));
        assert!(v.is_visible(w.entities[&scout].tile()));
    }

    #[test]
    fn enemy_must_be_seen_to_be_attacked_and_ghosts_are_remembered() {
        let mut w = fog_world();
        let soldier = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(30.5, 30.5));
        let enemy_house = *w
            .entities
            .values()
            .find(|e| e.owner == Some(1))
            .map(|e| &e.id)
            .unwrap();
        w.update_vision();
        let attack = Command::Attack {
            units: vec![soldier],
            target: enemy_house,
        };
        assert_eq!(w.issue(0, attack.clone()), Err(CommandError::InvalidTarget));
        assert!(!w.knows(0, enemy_house));

        // A scout walks up, sees the house, then leaves: a ghost remains.
        let scout = w.spawn_unit(0, UnitKind::Worker, Vec2::new(53.5, 56.5));
        w.update_vision();
        assert!(w.knows(0, enemy_house));
        w.issue(0, Command::Stop { units: vec![scout] }).unwrap();
        w.entities.get_mut(&scout).unwrap().pos = Vec2::new(10.5, 40.5);
        w.update_vision();
        assert!(!w.is_seen_by(0, &w.entities[&enemy_house]));
        assert!(w.vision[0].ghosts.contains_key(&enemy_house));
        assert!(w.issue(0, attack).is_ok());

        // The house vanishes while unseen: the ghost stays until revisited.
        w.entities.remove(&enemy_house);
        w.update_vision();
        assert!(w.vision[0].ghosts.contains_key(&enemy_house));
        w.entities.get_mut(&scout).unwrap().pos = Vec2::new(53.5, 56.5);
        w.update_vision();
        assert!(!w.vision[0].ghosts.contains_key(&enemy_house));
    }

    #[test]
    fn building_needs_explored_ground() {
        let mut w = fog_world();
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(5.5, 5.5));
        w.update_vision();
        let far = TilePos::new(40, 40);
        assert!(!w.can_place_for(0, BuildingKind::House, far));
        let r = w.issue(
            0,
            Command::Build {
                units: vec![worker],
                kind: BuildingKind::House,
                tile: far,
            },
        );
        assert_eq!(r, Err(CommandError::InvalidPlacement));
        assert_eq!(w.players[0].stock.wood, 200);
        assert!(w.can_place_for(0, BuildingKind::House, TilePos::new(6, 6)));
    }

    fn min_pair_distance(w: &World, ids: &[EntityId]) -> f32 {
        let mut best = f32::MAX;
        for (i, a) in ids.iter().enumerate() {
            for b in &ids[i + 1..] {
                best = best.min(w.entities[a].pos.distance(w.entities[b].pos));
            }
        }
        best
    }

    #[test]
    fn stacked_units_spread_out() {
        let mut w = world();
        let ids: Vec<_> = (0..8)
            .map(|_| w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 10.5)))
            .collect();
        run(&mut w, 5.0);
        assert!(
            min_pair_distance(&w, &ids) > 0.5,
            "min distance {}",
            min_pair_distance(&w, &ids)
        );
    }

    #[test]
    fn pushing_never_enters_blocked_tiles() {
        let mut w = world();
        for y in 0..40 {
            w.map
                .set_terrain(TilePos::new(12, y), crate::map::Terrain::Water);
        }
        w.spawn_building(0, BuildingKind::House, TilePos::new(8, 8), true)
            .unwrap();
        let ids: Vec<_> = (0..12)
            .map(|_| w.spawn_unit(0, UnitKind::Soldier, Vec2::new(11.5, 10.5)))
            .collect();
        run(&mut w, 10.0);
        for id in ids {
            assert!(
                w.map.terrain(w.entities[&id].tile()) == crate::map::Terrain::Grass
                    && w.map.occupant(w.entities[&id].tile()).is_none(),
                "unit ended on a blocked tile"
            );
        }
    }

    #[test]
    fn group_move_ends_separated_and_idle() {
        let mut w = world();
        let ids: Vec<_> = (0..10)
            .map(|i| w.spawn_unit(0, UnitKind::Soldier, Vec2::new(5.5, 5.5 + i as f32 * 0.1)))
            .collect();
        w.issue(
            0,
            Command::Move {
                units: ids.clone(),
                target: Vec2::new(25.5, 20.5),
            },
        )
        .unwrap();
        run(&mut w, 30.0);
        assert!(ids.iter().all(|id| w.entities[id].order == Order::Idle));
        assert!(
            min_pair_distance(&w, &ids) > 0.5,
            "min distance {}",
            min_pair_distance(&w, &ids)
        );
    }

    #[test]
    fn moving_unit_pushes_idle_unit_aside() {
        let mut w = world();
        let idle = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(15.5, 10.5));
        let walker = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 10.5));
        w.issue(
            0,
            Command::Move {
                units: vec![walker],
                target: Vec2::new(15.5, 10.5),
            },
        )
        .unwrap();
        run(&mut w, 10.0);
        assert_eq!(w.entities[&walker].order, Order::Idle);
        // The walker reached the target area and the two ended up apart.
        assert!(w.entities[&walker].pos.distance(Vec2::new(15.5, 10.5)) < 1.2);
        assert!(w.entities[&walker].pos.distance(w.entities[&idle].pos) > 0.5);
    }

    #[test]
    fn crowded_gatherers_do_not_livelock() {
        let mut w = world();
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(14, 6)).unwrap();
        let workers: Vec<_> = (0..6)
            .map(|i| w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 6.5 + i as f32 * 0.2)))
            .collect();
        w.issue(
            0,
            Command::Gather {
                units: workers,
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 60.0);
        assert!(
            w.players[0].stock.wood >= 230,
            "wood = {}",
            w.players[0].stock.wood
        );
    }

    // ------------------------------------------------------------------
    // Ages, technologies and combat modifiers
    // ------------------------------------------------------------------

    fn rich(w: &mut World, player: PlayerId) {
        w.players[player as usize].stock = Stock::new(5000, 5000, 5000, 5000);
    }

    fn complete(w: &mut World, kind: BuildingKind, x: i32, y: i32) -> EntityId {
        w.spawn_building(0, kind, TilePos::new(x, y), true).unwrap()
    }

    #[test]
    fn units_and_buildings_are_age_gated() {
        let mut w = world();
        rich(&mut w, 0);
        let barracks = complete(&mut w, BuildingKind::Barracks, 5, 5);
        let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(12.5, 12.5));
        assert_eq!(
            w.issue(
                0,
                Command::Train {
                    building: barracks,
                    unit: UnitKind::Pikeman
                }
            ),
            Err(CommandError::RequirementsNotMet)
        );
        assert!(w
            .issue(
                0,
                Command::Train {
                    building: barracks,
                    unit: UnitKind::Soldier
                }
            )
            .is_ok());
        assert_eq!(
            w.issue(
                0,
                Command::Build {
                    units: vec![worker],
                    kind: BuildingKind::Smithy,
                    tile: TilePos::new(20, 20)
                }
            ),
            Err(CommandError::RequirementsNotMet)
        );
        w.players[0].age = Age::Iron;
        assert!(w
            .issue(
                0,
                Command::Train {
                    building: barracks,
                    unit: UnitKind::Pikeman
                }
            )
            .is_ok());
    }

    #[test]
    fn advancing_an_age_needs_buildings_and_resources() {
        let mut w = world();
        let th = complete(&mut w, BuildingKind::TownHall, 5, 5);
        let advance = Command::Research {
            building: th,
            research: Research::Age(Age::Iron),
        };
        w.players[0].stock = Stock::new(1000, 1000, 1000, 1000);
        // Only the Town Hall so far: not enough different buildings.
        assert_eq!(
            w.issue(0, advance.clone()),
            Err(CommandError::RequirementsNotMet)
        );
        complete(&mut w, BuildingKind::House, 12, 5);
        complete(&mut w, BuildingKind::Mill, 15, 5);
        w.players[0].stock = Stock::new(100, 0, 0, 0);
        assert_eq!(
            w.issue(0, advance.clone()),
            Err(CommandError::NotEnoughResources)
        );
        w.players[0].stock = Stock::new(1000, 0, 1000, 0);
        assert!(w.issue(0, advance.clone()).is_ok());
        assert_eq!(w.players[0].stock.food, 600);
        // Busy, and cannot skip ahead.
        assert_eq!(w.issue(0, advance), Err(CommandError::Busy));
        assert_eq!(
            w.issue(
                0,
                Command::Research {
                    building: th,
                    research: Research::Age(Age::Crown)
                }
            ),
            Err(CommandError::Busy)
        );
        run(&mut w, 39.0);
        assert_eq!(w.players[0].age, Age::Dawn);
        run(&mut w, 2.0);
        assert_eq!(w.players[0].age, Age::Iron);
        assert!(w.entities[&th].research.is_none());
        // Already there.
        assert_eq!(
            w.issue(
                0,
                Command::Research {
                    building: th,
                    research: Research::Age(Age::Iron)
                }
            ),
            Err(CommandError::AlreadyResearched)
        );
    }

    #[test]
    fn crown_age_needs_smithy_and_stable() {
        let mut w = world();
        let th = complete(&mut w, BuildingKind::TownHall, 5, 5);
        rich(&mut w, 0);
        w.players[0].age = Age::Iron;
        let advance = Command::Research {
            building: th,
            research: Research::Age(Age::Crown),
        };
        complete(&mut w, BuildingKind::Smithy, 12, 5);
        assert_eq!(
            w.issue(0, advance.clone()),
            Err(CommandError::RequirementsNotMet)
        );
        complete(&mut w, BuildingKind::Stable, 16, 5);
        assert!(w.issue(0, advance).is_ok());
    }

    #[test]
    fn tech_research_applies_modifiers_and_respects_prerequisites() {
        let mut w = world();
        rich(&mut w, 0);
        let camp = complete(&mut w, BuildingKind::LumberCamp, 5, 5);
        let research = |t| Command::Research {
            building: camp,
            research: Research::Tech(t),
        };
        // BowSaw needs the Iron Age and Iron Axes first.
        assert_eq!(
            w.issue(0, research(Tech::BowSaw)),
            Err(CommandError::RequirementsNotMet)
        );
        // A tech from another building cannot be researched here.
        assert_eq!(
            w.issue(0, research(Tech::Plough)),
            Err(CommandError::InvalidTarget)
        );
        assert!(w.issue(0, research(Tech::IronAxes)).is_ok());
        assert_eq!(w.players[0].stock.food, 4900);
        // Cancelling refunds everything.
        w.issue(0, Command::CancelResearch { building: camp })
            .unwrap();
        assert_eq!(w.players[0].stock.food, 5000);
        assert!(w.issue(0, research(Tech::IronAxes)).is_ok());
        run(&mut w, 21.0);
        assert!(w.players[0].techs.contains(&Tech::IronAxes));
        assert!((w.players[0].mods.gather_multiplier(ResourceKind::Wood) - 1.2).abs() < 1e-5);
        assert_eq!(
            w.issue(0, research(Tech::IronAxes)),
            Err(CommandError::AlreadyResearched)
        );
        w.players[0].age = Age::Iron;
        assert!(w.issue(0, research(Tech::BowSaw)).is_ok());
    }

    #[test]
    fn researched_wood_upgrade_speeds_up_gathering() {
        let wood_after = |upgrade: bool| {
            let mut w = world();
            w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
                .unwrap();
            if upgrade {
                w.players[0].techs.insert(Tech::IronAxes);
                w.players[0].techs.insert(Tech::HandCart);
                w.players[0].mods = Modifiers::from_techs(&w.players[0].techs);
            }
            let tree = w.spawn_node(NodeKind::Tree, TilePos::new(12, 6)).unwrap();
            let worker = w.spawn_unit(0, UnitKind::Worker, Vec2::new(9.5, 6.5));
            w.issue(
                0,
                Command::Gather {
                    units: vec![worker],
                    node: tree,
                },
            )
            .unwrap();
            run(&mut w, 60.0);
            w.players[0].stock.wood
        };
        assert!(wood_after(true) > wood_after(false));
    }

    /// Damage one hit from `attacker` deals to `target` in an isolated duel.
    fn one_hit(attacker: UnitKind, target: UnitKind, setup: impl Fn(&mut World)) -> f32 {
        let mut w = bare_world();
        setup(&mut w);
        let a = w.spawn_unit(0, attacker, Vec2::new(10.5, 10.5));
        let t = w.spawn_unit(1, target, Vec2::new(11.5, 10.5));
        let before = w.entities[&t].hp;
        w.issue(
            0,
            Command::Attack {
                units: vec![a],
                target: t,
            },
        )
        .unwrap();
        for _ in 0..3 {
            w.step();
        }
        before - w.entities[&t].hp
    }

    #[test]
    fn bonus_damage_and_armor_follow_the_counter_rules() {
        let none = |_: &mut World| {};
        // Pikemen are strong against cavalry, weak against infantry.
        assert_eq!(
            one_hit(UnitKind::Pikeman, UnitKind::Rider, none),
            3.0 + 9.0 - 1.0
        );
        assert_eq!(
            one_hit(UnitKind::Pikeman, UnitKind::Soldier, none),
            3.0 - 1.0 + 0.0
        );
        // Riders trample archers.
        assert_eq!(one_hit(UnitKind::Rider, UnitKind::Archer, none), 8.0 + 6.0);
        // Archers (pierce) barely scratch rams but still do at least 1.
        assert_eq!(one_hit(UnitKind::Archer, UnitKind::Ram, none), 1.0);
        // Rams hit buildings hard but units softly.
        assert_eq!(one_hit(UnitKind::Ram, UnitKind::Worker, none), 2.0);
        // An upgrade on the attacker's side raises damage, on the defender's lowers it.
        let forged = |w: &mut World| {
            w.players[0].techs.insert(Tech::ForgedBlades);
            w.players[0].mods = Modifiers::from_techs(&w.players[0].techs);
        };
        assert_eq!(one_hit(UnitKind::Soldier, UnitKind::Worker, forged), 8.0);
        let chain = |w: &mut World| {
            w.players[1].techs.insert(Tech::ChainMail);
            w.players[1].mods = Modifiers::from_techs(&w.players[1].techs);
        };
        assert_eq!(one_hit(UnitKind::Soldier, UnitKind::Soldier, none), 6.0);
        assert_eq!(one_hit(UnitKind::Soldier, UnitKind::Soldier, chain), 5.0);
    }

    #[test]
    fn bracers_extend_archer_range_and_rams_only_seek_buildings() {
        let mut w = bare_world();
        assert_eq!(w.unit_range(0, UnitKind::Archer), 4);
        w.players[0].techs.insert(Tech::Bracers);
        w.players[0].mods = Modifiers::from_techs(&w.players[0].techs);
        assert_eq!(w.unit_range(0, UnitKind::Archer), 5);
        assert_eq!(w.unit_attack(0, UnitKind::Archer), 6.0);

        // An idle ram ignores nearby soldiers but attacks a house.
        let ram = w.spawn_unit(0, UnitKind::Ram, Vec2::new(10.5, 10.5));
        let soldier = w.spawn_unit(1, UnitKind::Soldier, Vec2::new(12.5, 10.5));
        w.spawn_unit(1, UnitKind::Soldier, Vec2::new(35.5, 35.5));
        w.step();
        assert_eq!(w.entities[&ram].order, Order::Idle);
        let house = w
            .spawn_building(1, BuildingKind::House, TilePos::new(11, 13), true)
            .unwrap();
        w.entities.get_mut(&soldier).unwrap().pos = Vec2::new(30.5, 30.5);
        w.step();
        assert!(matches!(
            w.entities[&ram].order,
            Order::Attack { target, .. } if target == house
        ));
    }

    // ------------------------------------------------------------------
    // Towers, walls and garrisons
    // ------------------------------------------------------------------

    #[test]
    fn towers_shoot_enemies_and_garrisons_add_arrows() {
        let hp_after = |garrisoned: usize| {
            let mut w = world();
            w.spawn_building(0, BuildingKind::Tower, TilePos::new(10, 10), true)
                .unwrap();
            let tower = w
                .entities
                .values()
                .find(|e| e.building_kind() == Some(BuildingKind::Tower))
                .map(|e| e.id)
                .unwrap();
            for _ in 0..garrisoned {
                let u = w.spawn_unit(0, UnitKind::Archer, Vec2::new(12.5, 12.5));
                w.issue(
                    0,
                    Command::Garrison {
                        units: vec![u],
                        building: tower,
                    },
                )
                .unwrap();
            }
            run(&mut w, 4.0);
            assert_eq!(w.entities[&tower].garrison.len(), garrisoned);
            let enemy = w.spawn_unit(1, UnitKind::Soldier, Vec2::new(15.5, 11.5));
            w.entities.get_mut(&enemy).unwrap().order = Order::Idle;
            run(&mut w, 2.5);
            w.entities.get(&enemy).map_or(0.0, |e| e.hp)
        };
        let alone = hp_after(0);
        assert!(alone < UnitKind::Soldier.stats().hp);
        assert!(hp_after(3) < alone);
    }

    #[test]
    fn garrison_counts_for_population_and_comes_out_again() {
        let mut w = world();
        let tower = w
            .spawn_building(0, BuildingKind::Tower, TilePos::new(10, 10), true)
            .unwrap();
        let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(13.5, 10.5));
        let before = w.pop_used(0);
        w.issue(
            0,
            Command::Garrison {
                units: vec![u],
                building: tower,
            },
        )
        .unwrap();
        run(&mut w, 4.0);
        assert!(!w.entities.contains_key(&u));
        assert_eq!(w.pop_used(0), before);
        assert_eq!(
            w.issue(1, Command::Ungarrison { building: tower }),
            Err(CommandError::InvalidTarget)
        );
        w.issue(0, Command::Ungarrison { building: tower }).unwrap();
        assert!(w.entities.contains_key(&u));
        assert!(w.entities[&tower].garrison.is_empty());
    }

    #[test]
    fn garrisoned_units_count_while_their_building_trains() {
        // The training building is out of `entities` while it updates, so its
        // own garrison used to go missing from the population count and let
        // the player train past the cap.
        let mut w = world();
        w.set_fog(false);
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        for i in 0..5 {
            let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5 + i as f32, 6.5));
            w.issue(
                0,
                Command::Garrison {
                    units: vec![u],
                    building: th,
                },
            )
            .unwrap();
        }
        run(&mut w, 6.0);
        assert_eq!(w.entities[&th].garrison.len(), 5);
        assert_eq!(w.pop_used(0), 5);
        w.players[0].stock.food = 1000;
        w.issue(
            0,
            Command::Train {
                building: th,
                unit: UnitKind::Worker,
            },
        )
        .unwrap();
        run(&mut w, 20.0);
        assert_eq!(w.pop_used(0), 5, "population must stay at the cap");
        assert!(w.pop_used(0) <= w.pop_cap(0));
    }

    #[test]
    fn sheltering_at_a_drop_off_hands_in_the_cargo() {
        let mut w = world();
        w.set_fog(false);
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(10.5, 6.5));
        w.entities.get_mut(&u).unwrap().carrying = Some((ResourceKind::Wood, 10.0));
        let wood = w.players[0].stock.wood;
        w.issue(
            0,
            Command::Garrison {
                units: vec![u],
                building: th,
            },
        )
        .unwrap();
        run(&mut w, 6.0);
        assert!(!w.entities.contains_key(&u));
        assert_eq!(w.players[0].stock.wood, wood + 10);
        assert_eq!(w.entities[&th].garrison[0].carrying, None);
    }

    #[test]
    fn deposit_hands_in_the_load_and_resumes_gathering() {
        let mut w = world();
        w.set_fog(false);
        let th = w
            .spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(20, 6)).unwrap();
        let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(19.5, 8.5));
        w.issue(
            0,
            Command::Gather {
                units: vec![u],
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 3.0);
        let carried = w.entities[&u].carrying.expect("gathering").1;
        assert!(carried > 0.0);
        let wood = w.players[0].stock.wood;
        w.issue(
            0,
            Command::Deposit {
                units: vec![u],
                building: th,
            },
        )
        .unwrap();
        run(&mut w, 15.0);
        assert!(w.entities.contains_key(&u), "worker must stay in the world");
        assert!(w.entities[&th].garrison.is_empty());
        assert!(w.players[0].stock.wood >= wood + carried.round() as u32);
        assert!(matches!(
            w.entities[&u].order,
            Order::Gather { node, .. } if node == tree
        ));
        // An empty worker has nothing to deposit.
        let idle = w.spawn_unit(0, UnitKind::Worker, Vec2::new(12.5, 6.5));
        assert_eq!(
            w.issue(
                0,
                Command::Deposit {
                    units: vec![idle],
                    building: th,
                },
            ),
            Err(CommandError::NoValidUnits)
        );
    }

    #[test]
    fn gatherers_stand_right_next_to_the_resource() {
        let mut w = world();
        w.set_fog(false);
        w.spawn_building(0, BuildingKind::TownHall, TilePos::new(5, 5), true)
            .unwrap();
        let tree = w.spawn_node(NodeKind::Tree, TilePos::new(20, 6)).unwrap();
        let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(19.5, 9.5));
        w.issue(
            0,
            Command::Gather {
                units: vec![u],
                node: tree,
            },
        )
        .unwrap();
        run(&mut w, 8.0);
        let (pos, rect) = (w.entities[&u].pos, w.entities[&tree].rect);
        let dx = (rect.x as f32 - pos.x)
            .max(pos.x - (rect.x + rect.w) as f32)
            .max(0.0);
        let dy = (rect.y as f32 - pos.y)
            .max(pos.y - (rect.y + rect.h) as f32)
            .max(0.0);
        let gap = (dx * dx + dy * dy).sqrt();
        assert!(w.entities[&u].carrying.is_some(), "worker is gathering");
        assert!(
            gap < WORK_STANDOFF + 0.05,
            "worker stands {gap} tiles from the tree"
        );
    }

    #[test]
    fn builders_stand_right_next_to_the_site() {
        let mut w = world();
        w.set_fog(false);
        let site = w
            .spawn_building(0, BuildingKind::House, TilePos::new(20, 6), false)
            .unwrap();
        let u = w.spawn_unit(0, UnitKind::Worker, Vec2::new(17.5, 9.5));
        w.issue(
            0,
            Command::Construct {
                units: vec![u],
                site,
            },
        )
        .unwrap();
        run(&mut w, 6.0);
        let (pos, rect) = (w.entities[&u].pos, w.entities[&site].rect);
        let dx = (rect.x as f32 - pos.x)
            .max(pos.x - (rect.x + rect.w) as f32)
            .max(0.0);
        let dy = (rect.y as f32 - pos.y)
            .max(pos.y - (rect.y + rect.h) as f32)
            .max(0.0);
        assert!(w.entities[&site].progress > 0.0, "worker is building");
        assert!((dx * dx + dy * dy).sqrt() < WORK_STANDOFF + 0.05);
    }

    #[test]
    fn destroyed_buildings_release_their_garrison() {
        let mut w = world();
        let tower = w
            .spawn_building(0, BuildingKind::Tower, TilePos::new(10, 10), true)
            .unwrap();
        let u = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(13.5, 10.5));
        w.issue(
            0,
            Command::Garrison {
                units: vec![u],
                building: tower,
            },
        )
        .unwrap();
        run(&mut w, 4.0);
        w.entities.get_mut(&tower).unwrap().hp = 0.0;
        w.step();
        assert!(!w.entities.contains_key(&tower));
        assert!(w.entities.contains_key(&u));
    }

    #[test]
    fn walls_block_movement_until_destroyed() {
        let mut w = world();
        for y in 0..w.map.height {
            w.spawn_building(1, BuildingKind::Wall, TilePos::new(20, y), true);
        }
        let u = w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 10.5));
        w.issue(
            0,
            Command::Move {
                units: vec![u],
                target: Vec2::new(30.5, 10.5),
            },
        )
        .unwrap();
        run(&mut w, 30.0);
        assert!(w.entities[&u].pos.x < 20.0);
    }

    // ------------------------------------------------------------------
    // Line of sight
    // ------------------------------------------------------------------

    #[test]
    fn dense_forest_blocks_sight_but_lone_trees_do_not() {
        let seen_behind = |trees: &[(i32, i32)]| {
            let mut w = world();
            w.set_fog(true);
            for &(x, y) in trees {
                w.spawn_node(NodeKind::Tree, TilePos::new(x, y)).unwrap();
            }
            w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 20.5));
            w.update_vision();
            w.vision[0].is_visible(TilePos::new(15, 20))
        };
        assert!(seen_behind(&[]));
        // One lone tree in the way casts no shadow.
        assert!(seen_behind(&[(12, 20)]));
        // A thick wall of trees does.
        let forest: Vec<(i32, i32)> = (12..15)
            .flat_map(|x| (16..25).map(move |y| (x, y)))
            .collect();
        assert!(!seen_behind(&forest));
        // The first row of trees themselves can still be seen.
        let mut w = world();
        w.set_fog(true);
        for &(x, y) in &forest {
            w.spawn_node(NodeKind::Tree, TilePos::new(x, y)).unwrap();
        }
        w.spawn_unit(0, UnitKind::Soldier, Vec2::new(10.5, 20.5));
        w.update_vision();
        assert!(w.vision[0].is_visible(TilePos::new(12, 20)));
    }

    // ------------------------------------------------------------------
    // Formations
    // ------------------------------------------------------------------

    #[test]
    fn group_marches_in_a_line_with_infantry_in_front() {
        let mut w = world();
        let mut ids = Vec::new();
        for i in 0..4 {
            ids.push(w.spawn_unit(0, UnitKind::Archer, Vec2::new(5.5, 10.5 + i as f32)));
            ids.push(w.spawn_unit(0, UnitKind::Soldier, Vec2::new(6.5, 10.5 + i as f32)));
        }
        let target = Vec2::new(30.5, 12.5);
        w.issue(
            0,
            Command::Move {
                units: ids.clone(),
                target,
            },
        )
        .unwrap();
        let slot = |id: &EntityId| match w.entities[id].order {
            Order::Move { target } => target,
            _ => panic!("not moving"),
        };
        // Marching east: soldiers' slots are further east (in front) than archers'.
        let front = ids
            .iter()
            .filter(|i| w.entities[i].unit_kind() == Some(UnitKind::Soldier));
        let back = ids
            .iter()
            .filter(|i| w.entities[i].unit_kind() == Some(UnitKind::Archer));
        let avg = |it: &mut dyn Iterator<Item = &EntityId>| {
            let v: Vec<f32> = it.map(|i| slot(i).x).collect();
            v.iter().sum::<f32>() / v.len() as f32
        };
        assert!(avg(&mut front.clone()) > avg(&mut back.clone()) + 0.5);
        // All slots are distinct tiles.
        let mut tiles: Vec<TilePos> = ids.iter().map(|i| TilePos::from_vec(slot(i))).collect();
        tiles.sort();
        tiles.dedup();
        assert_eq!(tiles.len(), ids.len());
    }

    #[test]
    fn mixed_group_walks_at_the_slowest_pace() {
        let mut w = world();
        let rider = w.spawn_unit(0, UnitKind::Rider, Vec2::new(5.5, 10.5));
        let ram = w.spawn_unit(0, UnitKind::Ram, Vec2::new(5.5, 12.5));
        w.issue(
            0,
            Command::Move {
                units: vec![rider, ram],
                target: Vec2::new(30.5, 11.5),
            },
        )
        .unwrap();
        run(&mut w, 5.0);
        let (a, b) = (w.entities[&rider].pos.x, w.entities[&ram].pos.x);
        assert!((a - b).abs() < 1.0, "rider {a} vs ram {b}");
        // A lone rider is not slowed.
        let mut w = world();
        let lone = w.spawn_unit(0, UnitKind::Rider, Vec2::new(5.5, 10.5));
        w.issue(
            0,
            Command::Move {
                units: vec![lone],
                target: Vec2::new(30.5, 11.5),
            },
        )
        .unwrap();
        run(&mut w, 5.0);
        assert!(w.entities[&lone].pos.x > a + 3.0);
    }
}
