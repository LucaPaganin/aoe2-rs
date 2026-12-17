//! A simple scripted opponent. It reads the world and issues ordinary
//! [`Command`]s, exactly like the human player does.

use crate::data::{BuildingKind, ResourceKind, UnitKind};
use crate::math::{Rect, TilePos, Vec2};
use crate::tech::{Age, Research, Tech};
use crate::world::{
    Command, Entity, Order, PlayerId, World, MAX_QUEUE, POP_LIMIT, TICKS_PER_SECOND,
};
use crate::EntityId;

/// Enemy units closer than this to the Town Hall trigger a defence.
const DEFENSE_RADIUS: f32 = 22.0;

/// How well the scripted opponent plays. Harder levels think more often, keep
/// a bigger economy and attack sooner; they never get free resources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "easy" => Some(Self::Easy),
            "normal" => Some(Self::Normal),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }

    fn think_every(self) -> u64 {
        let t = TICKS_PER_SECOND as u64;
        match self {
            Self::Easy => t * 5,
            Self::Normal => t / 2,
            Self::Hard => t / 4,
        }
    }

    fn max_workers(self) -> usize {
        match self {
            Self::Easy => 12,
            Self::Normal => 22,
            Self::Hard => 28,
        }
    }

    /// Army size that triggers the first attack.
    fn first_wave(self) -> usize {
        match self {
            Self::Easy => 30,
            Self::Normal => 12,
            Self::Hard => 12,
        }
    }

    /// Workers needed before the AI starts the next age.
    fn age_up_workers(self, next: Age) -> usize {
        match (self, next) {
            (Self::Easy, _) => 99,
            (_, Age::Iron) => 14,
            _ => 18,
        }
    }

    /// Easy never researches technologies or builds towers.
    fn advanced(self) -> bool {
        self != Self::Easy
    }
}

/// Order in which the AI researches technologies. Economy first, then
/// military upgrades once it has an army worth upgrading.
const TECH_PRIORITY: [Tech; 15] = [
    Tech::IronAxes,
    Tech::Plough,
    Tech::HandCart,
    Tech::GoldPicks,
    Tech::ForgedBlades,
    Tech::LeatherVests,
    Tech::BarbedArrows,
    Tech::Wheelbarrow,
    Tech::BowSaw,
    Tech::CropRotation,
    Tech::StonePicks,
    Tech::ChainMail,
    Tech::Bracers,
    Tech::PlateMail,
    Tech::HorseArmor,
];

pub struct AiController {
    pub player: PlayerId,
    pub difficulty: Difficulty,
    next_think: u64,
    wave_size: usize,
    next_military: usize,
}

impl AiController {
    pub fn new(player: PlayerId) -> Self {
        Self::with_difficulty(player, Difficulty::Normal)
    }

    pub fn with_difficulty(player: PlayerId, difficulty: Difficulty) -> Self {
        Self {
            player,
            difficulty,
            next_think: 0,
            wave_size: difficulty.first_wave(),
            next_military: 0,
        }
    }

    /// Call once per simulation tick.
    pub fn update(&mut self, world: &mut World) {
        if world.tick < self.next_think || world.players[self.player as usize].defeated {
            return;
        }
        self.next_think = world.tick + self.difficulty.think_every();
        for cmd in self.think(world) {
            let _ = world.issue(self.player, cmd);
        }
    }

    fn think(&mut self, w: &World) -> Vec<Command> {
        let me = self.player;
        let mut stock = w.players[me as usize].stock;
        let mut cmds = Vec::new();

        let mine: Vec<&Entity> = w
            .entities
            .values()
            .filter(|e| e.owner == Some(me))
            .collect();
        let workers: Vec<&Entity> = mine
            .iter()
            .copied()
            .filter(|e| e.unit_kind() == Some(UnitKind::Worker))
            .collect();
        let army: Vec<&Entity> = mine
            .iter()
            .copied()
            .filter(|e| {
                // The starting scout explores; it is not part of the army.
                e.unit_kind()
                    .is_some_and(|k| k.is_military() && k != UnitKind::Scout)
            })
            .collect();
        let count = |k: BuildingKind| mine.iter().filter(|e| e.building_kind() == Some(k)).count();
        let pending = |k: BuildingKind| {
            mine.iter()
                .filter(|e| e.building_kind() == Some(k) && !e.is_complete())
                .count()
        };
        let Some(home) = mine
            .iter()
            .find(|e| e.building_kind() == Some(BuildingKind::TownHall))
            .map(|e| e.pos)
            .or_else(|| mine.first().map(|e| e.pos))
        else {
            return cmds;
        };

        let age = w.players[me as usize].age;
        let researching = |r: Research| {
            mine.iter()
                .any(|e| e.research.is_some_and(|(cur, _)| cur == r))
        };

        // Ages: head for the next one once the economy is established, and
        // stop spending on the army while saving for it.
        let mut saving = false;
        if let Some(next) = age.next() {
            let ready = match next {
                Age::Iron => {
                    workers.len() >= self.difficulty.age_up_workers(next) && army.len() >= 8
                }
                _ => workers.len() >= self.difficulty.age_up_workers(next) && army.len() >= 14,
            };
            if ready && !researching(Research::Age(next)) && w.can_advance(me, next) {
                let town_hall = mine.iter().find(|e| {
                    e.building_kind() == Some(BuildingKind::TownHall)
                        && e.is_complete()
                        && e.research.is_none()
                });
                if let Some(th) = town_hall {
                    if stock.pay(&next.cost()) {
                        cmds.push(Command::Research {
                            building: th.id,
                            research: Research::Age(next),
                        });
                    } else {
                        saving = true;
                    }
                }
            }
        }

        let mut busy: Vec<EntityId> = Vec::new();
        let take_builder = |busy: &mut Vec<EntityId>| -> Option<EntityId> {
            // Prefer a worker that is not in the middle of building.
            let w = workers
                .iter()
                .filter(|e| !busy.contains(&e.id) && !matches!(e.order, Order::Build { .. }))
                .min_by(|a, b| a.pos.distance(home).total_cmp(&b.pos.distance(home)))?;
            busy.push(w.id);
            Some(w.id)
        };

        let try_build = |kind: BuildingKind,
                         near: Vec2,
                         margin: i32,
                         stock: &mut crate::data::Stock,
                         busy: &mut Vec<EntityId>,
                         cmds: &mut Vec<Command>| {
            let cost = kind.stats().cost;
            if !stock.covers(&cost) {
                return;
            }
            let Some(tile) = find_spot(w, me, kind, near, margin) else {
                return;
            };
            let Some(builder) = take_builder(busy) else {
                return;
            };
            stock.pay(&cost);
            cmds.push(Command::Build {
                units: vec![builder],
                kind,
                tile,
            });
        };

        // Economy buildings.
        let pop_used = w.pop_used(me);
        let pop_cap = w.pop_cap(me);
        if pop_cap < POP_LIMIT && pop_used + 3 >= pop_cap && pending(BuildingKind::House) == 0 {
            try_build(
                BuildingKind::House,
                home,
                1,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }
        if workers.len() >= 5 && count(BuildingKind::LumberCamp) == 0 {
            if let Some(tree) = w.find_node_known(me, ResourceKind::Wood, home, 40.0) {
                try_build(
                    BuildingKind::LumberCamp,
                    w.entities[&tree].pos,
                    0,
                    &mut stock,
                    &mut busy,
                    &mut cmds,
                );
            }
        }
        if workers.len() >= 10 && count(BuildingKind::Barracks) == 0 {
            try_build(
                BuildingKind::Barracks,
                home,
                1,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }
        if workers.len() >= 12 && count(BuildingKind::MiningCamp) == 0 {
            if let Some(gold) = w.find_node_known(me, ResourceKind::Gold, home, 40.0) {
                try_build(
                    BuildingKind::MiningCamp,
                    w.entities[&gold].pos,
                    0,
                    &mut stock,
                    &mut busy,
                    &mut cmds,
                );
            }
        }
        // Nodes run dry: open a new camp where unclaimed resources remain.
        for (res, camp, low) in [
            (ResourceKind::Gold, BuildingKind::MiningCamp, 60),
            (ResourceKind::Wood, BuildingKind::LumberCamp, 60),
        ] {
            let short = match res {
                ResourceKind::Gold => stock.gold,
                _ => stock.wood,
            } < low;
            if workers.len() >= 14 && short && count(camp) < 4 && pending(camp) == 0 {
                let camps: Vec<Vec2> = mine
                    .iter()
                    .filter(|e| e.building_kind() == Some(camp))
                    .map(|e| e.pos)
                    .collect();
                let spot = w
                    .entities
                    .values()
                    .filter(|e| e.alive() && e.node_kind().map(|k| k.resource()) == Some(res))
                    .filter(|e| w.vision[me as usize].is_explored(e.tile()))
                    .filter(|e| e.pos.distance(home) <= 70.0)
                    .filter(|e| camps.iter().all(|c| c.distance(e.pos) > 9.0))
                    .min_by(|a, b| a.pos.distance(home).total_cmp(&b.pos.distance(home)))
                    .map(|e| e.pos);
                if let Some(pos) = spot {
                    try_build(camp, pos, 0, &mut stock, &mut busy, &mut cmds);
                }
            }
        }
        if workers.len() >= 18 && count(BuildingKind::Barracks) == 1 && stock.wood >= 300 {
            try_build(
                BuildingKind::Barracks,
                home,
                1,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }

        // Advanced buildings unlock with the ages.
        if age >= Age::Iron && !saving && workers.len() >= 16 {
            for (kind, min_workers) in [(BuildingKind::Smithy, 16), (BuildingKind::Stable, 18)] {
                if count(kind) == 0 && workers.len() >= min_workers {
                    try_build(kind, home, 1, &mut stock, &mut busy, &mut cmds);
                }
            }
        }
        if age >= Age::Iron
            && !saving
            && workers.len() >= 18
            && count(BuildingKind::Tower) < 2
            && self.difficulty.advanced()
            && stock.stone >= 200
        {
            try_build(
                BuildingKind::Tower,
                home,
                2,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }
        if age >= Age::Crown && workers.len() >= 20 && count(BuildingKind::SiegeWorkshop) == 0 {
            try_build(
                BuildingKind::SiegeWorkshop,
                home,
                1,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }

        // Farms once wild food near home is gone.
        let wild_food_near = w
            .find_node_known(me, ResourceKind::Food, home, 18.0)
            .is_some();
        let food_workers = workers
            .iter()
            .filter(|e| {
                matches!(
                    e.order,
                    Order::Gather {
                        resource: ResourceKind::Food,
                        ..
                    }
                )
            })
            .count();
        let want_food = (workers.len() as f32 * 0.45).ceil() as usize;
        if !wild_food_near
            && food_workers < want_food
            && pending(BuildingKind::Farm) < 3
            && w.find_free_farm(me, home, 30.0).is_none()
        {
            try_build(
                BuildingKind::Farm,
                home,
                1,
                &mut stock,
                &mut busy,
                &mut cmds,
            );
        }

        let enemy_riders = w
            .entities
            .values()
            .filter(|e| {
                e.unit_kind() == Some(UnitKind::Rider)
                    && e.owner.is_some_and(|o| o != me)
                    && w.is_seen_by(me, e)
            })
            .count();

        // Technologies, from whichever building is free to research.
        if !saving && self.difficulty.advanced() {
            for b in mine
                .iter()
                .filter(|e| e.is_complete() && e.research.is_none() && e.building_kind().is_some())
            {
                let kind = b.building_kind().unwrap();
                let techs = &w.players[me as usize].techs;
                let pick = TECH_PRIORITY.iter().copied().find(|t| {
                    let info = t.info();
                    let military = info.building != BuildingKind::LumberCamp
                        && info.building != BuildingKind::Mill
                        && info.building != BuildingKind::MiningCamp;
                    info.building == kind
                        && !techs.contains(t)
                        && age >= info.age
                        && info.requires.is_none_or(|r| techs.contains(&r))
                        && !researching(Research::Tech(*t))
                        && (!military || army.len() >= 4)
                });
                if let Some(t) = pick {
                    if stock.pay(&t.info().cost) {
                        cmds.push(Command::Research {
                            building: b.id,
                            research: Research::Tech(t),
                        });
                    }
                }
            }
        }

        // Training.
        for b in mine.iter().filter(|e| e.is_complete()) {
            match b.building_kind() {
                Some(BuildingKind::TownHall)
                    if workers.len() < self.difficulty.max_workers()
                        && b.queue.is_empty()
                        // Past the basic economy, keep the army growing alongside it.
                        && (workers.len() < 16 || army.len() * 2 >= workers.len()) =>
                {
                    if stock.pay(&UnitKind::Worker.stats().cost) {
                        cmds.push(Command::Train {
                            building: b.id,
                            unit: UnitKind::Worker,
                        });
                    }
                }
                Some(BuildingKind::Barracks)
                    if !saving
                        && b.queue.len() < 2.min(MAX_QUEUE)
                        && (self.difficulty != Difficulty::Easy || army.len() < 10) =>
                {
                    let unit = if age < Age::Iron {
                        UnitKind::Soldier
                    } else if enemy_riders >= 2 && self.next_military % 2 == 1 {
                        // Spears answer a cavalry-heavy enemy.
                        UnitKind::Pikeman
                    } else {
                        [
                            UnitKind::Soldier,
                            UnitKind::Archer,
                            UnitKind::Soldier,
                            UnitKind::Rider,
                            UnitKind::Archer,
                        ][self.next_military % 5]
                    };
                    if stock.pay(&unit.stats().cost) {
                        self.next_military += 1;
                        cmds.push(Command::Train {
                            building: b.id,
                            unit,
                        });
                    }
                }
                Some(BuildingKind::Stable) if !saving && b.queue.len() < 2.min(MAX_QUEUE) => {
                    if stock.pay(&UnitKind::Rider.stats().cost) {
                        cmds.push(Command::Train {
                            building: b.id,
                            unit: UnitKind::Rider,
                        });
                    }
                }
                Some(BuildingKind::SiegeWorkshop) if !saving && b.queue.is_empty() => {
                    let rams = army
                        .iter()
                        .filter(|e| e.unit_kind() == Some(UnitKind::Ram))
                        .count();
                    if rams < 3 && stock.pay(&UnitKind::Ram.stats().cost) {
                        cmds.push(Command::Train {
                            building: b.id,
                            unit: UnitKind::Ram,
                        });
                    }
                }
                _ => {}
            }
        }

        // Put idle workers to work where we are shortest.
        let has_barracks = count(BuildingKind::Barracks) > 0;
        let stone_share = if age >= Age::Iron { 0.1 } else { 0.0 };
        let shares: [(ResourceKind, f32); 4] = if has_barracks || workers.len() >= 10 {
            [
                (ResourceKind::Food, 0.45 - stone_share / 2.0),
                (ResourceKind::Wood, 0.30 - stone_share / 2.0),
                (ResourceKind::Gold, 0.25),
                (ResourceKind::Stone, stone_share),
            ]
        } else {
            [
                (ResourceKind::Food, 0.55),
                (ResourceKind::Wood, 0.45),
                (ResourceKind::Gold, 0.0),
                (ResourceKind::Stone, 0.0),
            ]
        };
        // Stop piling up what we do not spend: damp a share by its stockpile.
        let mut shares = shares;
        for (r, sh) in shares.iter_mut() {
            let have = match r {
                ResourceKind::Food => stock.food,
                ResourceKind::Wood => stock.wood,
                ResourceKind::Gold => stock.gold,
                ResourceKind::Stone => stock.stone,
            } as f32;
            *sh /= 1.0 + have / 400.0;
        }
        let norm: f32 = shares.iter().map(|(_, sh)| sh).sum();
        for (_, sh) in shares.iter_mut() {
            *sh /= norm.max(0.01);
        }
        let assigned = |r: ResourceKind| {
            workers
                .iter()
                .filter(|e| matches!(e.order, Order::Gather { resource, .. } if resource == r))
                .count() as f32
        };
        let mut counts: Vec<f32> = shares.iter().map(|(r, _)| assigned(*r)).collect();
        let total = workers.len() as f32;
        for wk in workers
            .iter()
            .filter(|e| e.order == Order::Idle && !busy.contains(&e.id))
        {
            let mut order: Vec<usize> = (0..shares.len()).collect();
            order.sort_by(|&a, &b| {
                let da = shares[a].1 * total - counts[a];
                let db = shares[b].1 * total - counts[b];
                db.total_cmp(&da)
            });
            for i in order {
                let r = shares[i].0;
                let farm = if r == ResourceKind::Food {
                    w.find_free_farm(me, wk.pos, 30.0)
                } else {
                    None
                };
                if let Some(node) = farm.or_else(|| w.find_node_known(me, r, wk.pos, 45.0)) {
                    counts[i] += 1.0;
                    cmds.push(Command::Gather {
                        units: vec![wk.id],
                        node,
                    });
                    break;
                }
            }
        }

        // Defend: enemy units in sight near home pull the whole army back to fight.
        let threat = w
            .entities
            .values()
            .filter(|e| {
                e.unit_kind().is_some()
                    && e.owner.is_some_and(|o| o != me)
                    && e.alive()
                    && w.is_seen_by(me, e)
                    && e.pos.distance(home) < DEFENSE_RADIUS
            })
            .min_by(|a, b| a.pos.distance(home).total_cmp(&b.pos.distance(home)))
            .map(|e| e.pos);
        if let Some(pos) = threat {
            let defenders: Vec<EntityId> = army
                .iter()
                .filter(|e| !matches!(e.order, Order::Attack { .. }))
                .map(|e| e.id)
                .collect();
            if !defenders.is_empty() {
                cmds.push(Command::AttackMove {
                    units: defenders,
                    target: pos,
                });
            }
            return cmds;
        }

        // Attack when the idle army is large enough.
        let idle_army: Vec<EntityId> = army
            .iter()
            .filter(|e| matches!(e.order, Order::Idle))
            .map(|e| e.id)
            .collect();
        if idle_army.len() >= self.wave_size {
            if let Some(target) = enemy_target(w, me, home) {
                cmds.push(Command::AttackMove {
                    units: idle_army,
                    target,
                });
                self.wave_size = (self.wave_size + 4).min(30);
            }
        }

        cmds
    }
}

/// Where to send an attack wave. Only enemies the AI can see, or remembers
/// seeing, count; with no information it scouts the mirrored corner of the map
/// (the usual start layout for a 1v1).
fn enemy_target(w: &World, me: PlayerId, home: Vec2) -> Option<Vec2> {
    let vision = &w.vision[me as usize];
    let seen = w
        .entities
        .values()
        .filter(|e| e.owner.is_some_and(|o| o != me) && e.alive() && w.is_seen_by(me, e));
    let remembered = vision
        .ghosts
        .values()
        .filter(|g| g.owner.is_some_and(|o| o != me));
    let mut best: Option<(bool, f32, Vec2)> = None;
    for e in seen.chain(remembered) {
        let key = (
            e.building_kind() != Some(BuildingKind::TownHall),
            e.pos.distance(home),
            e.pos,
        );
        if best.is_none_or(|b| (key.0, key.1) < (b.0, b.1)) {
            best = Some(key);
        }
    }
    Some(best.map(|b| b.2).unwrap_or(Vec2::new(
        w.map.width as f32 - home.x,
        w.map.height as f32 - home.y,
    )))
}

/// Searches rings around `near` for a free spot, keeping `margin` free tiles
/// around the footprint so buildings do not wall each other in.
fn find_spot(
    w: &World,
    me: PlayerId,
    kind: BuildingKind,
    near: Vec2,
    margin: i32,
) -> Option<TilePos> {
    let size = kind.stats().size;
    let c = TilePos::from_vec(near);
    for r in 2i32..20 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() != r && dy.abs() != r {
                    continue;
                }
                let t = TilePos::new(c.x + dx - size / 2, c.y + dy - size / 2);
                let rect = Rect::new(t.x, t.y, size, size);
                let clear = if margin > 0 {
                    w.map.is_area_free(rect.expand(margin))
                } else {
                    w.map.is_area_free(rect)
                };
                if clear && w.can_place_for(me, kind, t) {
                    return Some(t);
                }
            }
        }
    }
    None
}
