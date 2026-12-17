//! Static game data: resources, units, buildings and resource nodes.
//! Balance numbers live here so they are easy to tweak in one place.

use crate::tech::Age;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ResourceKind {
    Food,
    Wood,
    Gold,
    Stone,
}

impl ResourceKind {
    pub const ALL: [ResourceKind; 4] = [Self::Food, Self::Wood, Self::Gold, Self::Stone];

    pub fn index(self) -> usize {
        match self {
            Self::Food => 0,
            Self::Wood => 1,
            Self::Gold => 2,
            Self::Stone => 3,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Food => "Food",
            Self::Wood => "Wood",
            Self::Gold => "Gold",
            Self::Stone => "Stone",
        }
    }
    /// Units gathered per second by one worker.
    pub fn gather_rate(self) -> f32 {
        match self {
            Self::Food => 0.9,
            Self::Wood => 0.8,
            Self::Gold => 0.7,
            Self::Stone => 0.7,
        }
    }
}

/// An amount of each resource: a player's stockpile or a cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stock {
    pub food: u32,
    pub wood: u32,
    pub gold: u32,
    pub stone: u32,
}

impl Stock {
    pub const fn new(food: u32, wood: u32, gold: u32, stone: u32) -> Self {
        Self {
            food,
            wood,
            gold,
            stone,
        }
    }
    pub fn get(&self, r: ResourceKind) -> u32 {
        match r {
            ResourceKind::Food => self.food,
            ResourceKind::Wood => self.wood,
            ResourceKind::Gold => self.gold,
            ResourceKind::Stone => self.stone,
        }
    }
    pub fn get_mut(&mut self, r: ResourceKind) -> &mut u32 {
        match r {
            ResourceKind::Food => &mut self.food,
            ResourceKind::Wood => &mut self.wood,
            ResourceKind::Gold => &mut self.gold,
            ResourceKind::Stone => &mut self.stone,
        }
    }
    pub fn covers(&self, cost: &Stock) -> bool {
        ResourceKind::ALL
            .iter()
            .all(|&r| self.get(r) >= cost.get(r))
    }
    /// Subtracts `cost` if affordable; returns whether it was paid.
    pub fn pay(&mut self, cost: &Stock) -> bool {
        if !self.covers(cost) {
            return false;
        }
        for r in ResourceKind::ALL {
            *self.get_mut(r) -= cost.get(r);
        }
        true
    }
    pub fn refund(&mut self, cost: &Stock) {
        for r in ResourceKind::ALL {
            *self.get_mut(r) += cost.get(r);
        }
    }
    /// Human readable, e.g. "60F 20G".
    pub fn label(&self) -> String {
        let parts: Vec<String> = ResourceKind::ALL
            .iter()
            .filter(|&&r| self.get(r) > 0)
            .map(|&r| format!("{}{}", self.get(r), &r.name()[..1]))
            .collect();
        parts.join(" ")
    }
}

/// Broad unit category: the target of bonus damage and of class-wide upgrades.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UnitClass {
    Worker,
    Infantry,
    Archer,
    Cavalry,
    Siege,
}

impl UnitClass {
    pub const COUNT: usize = 5;

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Worker => "Worker",
            Self::Infantry => "Infantry",
            Self::Archer => "Archer",
            Self::Cavalry => "Cavalry",
            Self::Siege => "Siege",
        }
    }
}

/// Which armor value reduces the damage of an attack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttackType {
    Melee,
    Pierce,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UnitKind {
    Worker,
    Soldier,
    Pikeman,
    Archer,
    Rider,
    Ram,
    /// Fast, fragile explorer; only the starting unit, not trainable.
    Scout,
}

pub struct UnitStats {
    pub name: &'static str,
    pub class: UnitClass,
    pub hp: f32,
    /// Tiles per second.
    pub speed: f32,
    /// Damage dealt to units (before armor).
    pub attack: f32,
    pub attack_type: AttackType,
    /// Extra damage against units of a class.
    pub bonus: &'static [(UnitClass, f32)],
    /// Damage dealt to buildings.
    pub building_attack: f32,
    pub armor_melee: f32,
    pub armor_pierce: f32,
    /// Attack range in tiles (Chebyshev); 1 = melee.
    pub range: i32,
    /// Seconds between attacks.
    pub cooldown: f32,
    /// Auto-acquire radius in tiles.
    pub sight: f32,
    /// Body radius in tiles, used for unit-to-unit collision.
    pub radius: f32,
    pub cost: Stock,
    /// Seconds to train.
    pub train_time: f32,
}

const WORKER: UnitStats = UnitStats {
    name: "Worker",
    class: UnitClass::Worker,
    hp: 25.0,
    speed: 1.8,
    attack: 3.0,
    attack_type: AttackType::Melee,
    bonus: &[],
    building_attack: 1.0,
    armor_melee: 0.0,
    armor_pierce: 0.0,
    range: 1,
    cooldown: 1.5,
    sight: 5.0,
    radius: 0.24,
    cost: Stock::new(50, 0, 0, 0),
    train_time: 8.0,
};
const SOLDIER: UnitStats = UnitStats {
    name: "Soldier",
    class: UnitClass::Infantry,
    hp: 50.0,
    speed: 1.6,
    attack: 7.0,
    attack_type: AttackType::Melee,
    bonus: &[],
    building_attack: 4.0,
    armor_melee: 1.0,
    armor_pierce: 1.0,
    range: 1,
    cooldown: 1.5,
    sight: 6.0,
    radius: 0.30,
    cost: Stock::new(60, 0, 20, 0),
    train_time: 10.0,
};
const PIKEMAN: UnitStats = UnitStats {
    name: "Pikeman",
    class: UnitClass::Infantry,
    hp: 45.0,
    speed: 1.6,
    attack: 3.0,
    attack_type: AttackType::Melee,
    bonus: &[(UnitClass::Cavalry, 9.0)],
    building_attack: 2.0,
    armor_melee: 0.0,
    armor_pierce: 2.0,
    range: 1,
    cooldown: 1.6,
    sight: 6.0,
    radius: 0.30,
    cost: Stock::new(40, 25, 0, 0),
    train_time: 9.0,
};
const ARCHER: UnitStats = UnitStats {
    name: "Archer",
    class: UnitClass::Archer,
    hp: 30.0,
    speed: 1.7,
    attack: 5.0,
    attack_type: AttackType::Pierce,
    bonus: &[],
    building_attack: 1.0,
    armor_melee: 0.0,
    armor_pierce: 0.0,
    range: 4,
    cooldown: 1.8,
    sight: 7.0,
    radius: 0.27,
    cost: Stock::new(0, 25, 45, 0),
    train_time: 12.0,
};
const RIDER: UnitStats = UnitStats {
    name: "Rider",
    class: UnitClass::Cavalry,
    hp: 70.0,
    speed: 2.6,
    attack: 8.0,
    attack_type: AttackType::Melee,
    bonus: &[(UnitClass::Archer, 6.0)],
    building_attack: 3.0,
    armor_melee: 1.0,
    armor_pierce: 2.0,
    range: 1,
    cooldown: 1.6,
    sight: 7.0,
    radius: 0.34,
    cost: Stock::new(70, 0, 50, 0),
    train_time: 14.0,
};
const SCOUT: UnitStats = UnitStats {
    name: "Scout",
    class: UnitClass::Cavalry,
    hp: 45.0,
    speed: 3.4,
    attack: 3.0,
    attack_type: AttackType::Melee,
    bonus: &[],
    building_attack: 1.0,
    armor_melee: 0.0,
    armor_pierce: 1.0,
    range: 1,
    cooldown: 1.5,
    sight: 12.0,
    radius: 0.32,
    cost: Stock::new(80, 0, 0, 0),
    train_time: 12.0,
};
const RAM: UnitStats = UnitStats {
    name: "Ram",
    class: UnitClass::Siege,
    hp: 160.0,
    speed: 1.1,
    attack: 2.0,
    attack_type: AttackType::Melee,
    bonus: &[],
    building_attack: 40.0,
    armor_melee: 1.0,
    armor_pierce: 8.0,
    range: 1,
    cooldown: 3.0,
    sight: 4.0,
    radius: 0.42,
    cost: Stock::new(0, 160, 70, 0),
    train_time: 20.0,
};

impl UnitKind {
    pub const ALL: [UnitKind; 7] = [
        Self::Worker,
        Self::Soldier,
        Self::Pikeman,
        Self::Archer,
        Self::Rider,
        Self::Ram,
        Self::Scout,
    ];

    pub fn stats(self) -> &'static UnitStats {
        match self {
            Self::Worker => &WORKER,
            Self::Soldier => &SOLDIER,
            Self::Pikeman => &PIKEMAN,
            Self::Archer => &ARCHER,
            Self::Rider => &RIDER,
            Self::Ram => &RAM,
            Self::Scout => &SCOUT,
        }
    }

    pub fn is_military(self) -> bool {
        !matches!(self, Self::Worker)
    }

    /// Rams only go after buildings on their own.
    pub fn buildings_only(self) -> bool {
        matches!(self, Self::Ram)
    }

    /// Age that must have been reached to train this unit.
    pub fn age(self) -> Age {
        match self {
            Self::Worker | Self::Soldier | Self::Scout => Age::Dawn,
            Self::Pikeman | Self::Archer | Self::Rider => Age::Iron,
            Self::Ram => Age::Crown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BuildingKind {
    TownHall,
    House,
    Barracks,
    LumberCamp,
    Mill,
    MiningCamp,
    Farm,
    Smithy,
    Stable,
    SiegeWorkshop,
    Tower,
    Wall,
}

/// Food a farm yields before it is exhausted.
pub const FARM_FOOD: f32 = 300.0;

pub struct BuildingStats {
    pub name: &'static str,
    /// Footprint is `size x size` tiles.
    pub size: i32,
    pub hp: f32,
    pub cost: Stock,
    /// Seconds for one worker to build it.
    pub build_time: f32,
    pub pop_provided: u32,
    pub dropoff: &'static [ResourceKind],
    pub trains: &'static [UnitKind],
    /// How many units can shelter inside (0 = none).
    pub garrison: usize,
    /// Arrows shot at enemy units in range, if the building defends itself.
    pub defense: Option<Defense>,
}

/// Ranged self-defence of a building. Each garrisoned unit adds one arrow
/// to every volley.
#[derive(Clone, Copy, Debug)]
pub struct Defense {
    pub range: f32,
    pub damage: f32,
    pub cooldown: f32,
}

impl BuildingKind {
    /// How far a completed building sees, in tiles.
    pub fn sight(self) -> f32 {
        match self {
            Self::TownHall => 10.0,
            Self::Barracks | Self::Stable | Self::SiegeWorkshop => 7.0,
            Self::Smithy => 6.0,
            Self::House | Self::Mill | Self::LumberCamp | Self::MiningCamp => 5.0,
            Self::Farm => 4.0,
            Self::Tower => 10.0,
            Self::Wall => 2.0,
        }
    }

    pub const ALL: [BuildingKind; 12] = [
        Self::House,
        Self::Farm,
        Self::Barracks,
        Self::LumberCamp,
        Self::Mill,
        Self::MiningCamp,
        Self::TownHall,
        Self::Smithy,
        Self::Stable,
        Self::SiegeWorkshop,
        Self::Tower,
        Self::Wall,
    ];

    /// Age that must have been reached to build this.
    pub fn age(self) -> Age {
        match self {
            Self::Smithy | Self::Stable | Self::Tower | Self::Wall => Age::Iron,
            Self::SiegeWorkshop => Age::Crown,
            _ => Age::Dawn,
        }
    }

    pub fn stats(self) -> &'static BuildingStats {
        match self {
            Self::TownHall => &TOWN_HALL,
            Self::House => &HOUSE,
            Self::Barracks => &BARRACKS,
            Self::LumberCamp => &LUMBER_CAMP,
            Self::Mill => &MILL,
            Self::MiningCamp => &MINING_CAMP,
            Self::Farm => &FARM,
            Self::Smithy => &SMITHY,
            Self::Stable => &STABLE,
            Self::SiegeWorkshop => &SIEGE_WORKSHOP,
            Self::Tower => &TOWER,
            Self::Wall => &WALL,
        }
    }
}

static TOWN_HALL: BuildingStats = BuildingStats {
    name: "Town Hall",
    size: 3,
    hp: 1500.0,
    cost: Stock::new(0, 275, 0, 100),
    build_time: 50.0,
    pop_provided: 5,
    dropoff: &ResourceKind::ALL,
    trains: &[UnitKind::Worker],
    garrison: 10,
    defense: Some(Defense {
        range: 6.0,
        damage: 4.0,
        cooldown: 2.0,
    }),
};

static HOUSE: BuildingStats = BuildingStats {
    name: "House",
    size: 2,
    hp: 400.0,
    cost: Stock::new(0, 25, 0, 0),
    build_time: 12.0,
    pop_provided: 5,
    dropoff: &[],
    trains: &[],
    garrison: 0,
    defense: None,
};

static BARRACKS: BuildingStats = BuildingStats {
    name: "Barracks",
    size: 3,
    hp: 900.0,
    cost: Stock::new(0, 175, 0, 0),
    build_time: 25.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[UnitKind::Soldier, UnitKind::Pikeman, UnitKind::Archer],
    garrison: 0,
    defense: None,
};

static LUMBER_CAMP: BuildingStats = BuildingStats {
    name: "Lumber Camp",
    size: 2,
    hp: 500.0,
    cost: Stock::new(0, 100, 0, 0),
    build_time: 15.0,
    pop_provided: 0,
    dropoff: &[ResourceKind::Wood],
    trains: &[],
    garrison: 0,
    defense: None,
};

static MILL: BuildingStats = BuildingStats {
    name: "Mill",
    size: 2,
    hp: 500.0,
    cost: Stock::new(0, 100, 0, 0),
    build_time: 15.0,
    pop_provided: 0,
    dropoff: &[ResourceKind::Food],
    trains: &[],
    garrison: 0,
    defense: None,
};

static MINING_CAMP: BuildingStats = BuildingStats {
    name: "Mining Camp",
    size: 2,
    hp: 500.0,
    cost: Stock::new(0, 100, 0, 0),
    build_time: 15.0,
    pop_provided: 0,
    dropoff: &[ResourceKind::Gold, ResourceKind::Stone],
    trains: &[],
    garrison: 0,
    defense: None,
};

static SMITHY: BuildingStats = BuildingStats {
    name: "Smithy",
    size: 2,
    hp: 700.0,
    cost: Stock::new(0, 150, 0, 50),
    build_time: 25.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[],
    garrison: 0,
    defense: None,
};

static STABLE: BuildingStats = BuildingStats {
    name: "Stable",
    size: 3,
    hp: 900.0,
    cost: Stock::new(0, 175, 0, 0),
    build_time: 25.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[UnitKind::Rider],
    garrison: 0,
    defense: None,
};

static SIEGE_WORKSHOP: BuildingStats = BuildingStats {
    name: "Siege Workshop",
    size: 3,
    hp: 1000.0,
    cost: Stock::new(0, 200, 0, 100),
    build_time: 30.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[UnitKind::Ram],
    garrison: 0,
    defense: None,
};

static FARM: BuildingStats = BuildingStats {
    name: "Farm",
    size: 2,
    hp: 200.0,
    cost: Stock::new(0, 60, 0, 0),
    build_time: 10.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[],
    garrison: 0,
    defense: None,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NodeKind {
    Tree,
    Berries,
    GoldMine,
    StoneMine,
}

impl NodeKind {
    pub fn resource(self) -> ResourceKind {
        match self {
            Self::Tree => ResourceKind::Wood,
            Self::Berries => ResourceKind::Food,
            Self::GoldMine => ResourceKind::Gold,
            Self::StoneMine => ResourceKind::Stone,
        }
    }
    pub fn initial_amount(self) -> f32 {
        match self {
            Self::Tree => 100.0,
            Self::Berries => 150.0,
            Self::GoldMine => 800.0,
            Self::StoneMine => 300.0,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Tree => "Tree",
            Self::Berries => "Berry Bush",
            Self::GoldMine => "Gold Mine",
            Self::StoneMine => "Stone Mine",
        }
    }
}

static TOWER: BuildingStats = BuildingStats {
    name: "Watch Tower",
    size: 2,
    hp: 900.0,
    cost: Stock::new(0, 100, 0, 100),
    build_time: 40.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[],
    garrison: 5,
    defense: Some(Defense {
        range: 7.0,
        damage: 6.0,
        cooldown: 2.0,
    }),
};

static WALL: BuildingStats = BuildingStats {
    name: "Wall",
    size: 1,
    hp: 500.0,
    cost: Stock::new(0, 0, 0, 5),
    build_time: 6.0,
    pop_provided: 0,
    dropoff: &[],
    trains: &[],
    garrison: 0,
    defense: None,
};
