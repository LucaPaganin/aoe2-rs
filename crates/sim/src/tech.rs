//! Ages, technologies and the stat modifiers they grant.
//!
//! A player starts in the Dawn Age and can advance at the Town Hall. Each age
//! unlocks buildings, units and technologies. Technologies are researched at
//! buildings and permanently change a player's [`Modifiers`], which the
//! simulation reads whenever it needs an effective stat.

use std::collections::BTreeSet;

use crate::data::{BuildingKind, ResourceKind, Stock, UnitClass};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Age {
    Dawn,
    Iron,
    Crown,
}

impl Age {
    pub const ALL: [Age; 3] = [Age::Dawn, Age::Iron, Age::Crown];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dawn => "Dawn Age",
            Self::Iron => "Iron Age",
            Self::Crown => "Crown Age",
        }
    }

    /// The age reached by advancing from this one.
    pub fn next(self) -> Option<Age> {
        match self {
            Self::Dawn => Some(Self::Iron),
            Self::Iron => Some(Self::Crown),
            Self::Crown => None,
        }
    }

    /// Price of advancing *into* this age.
    pub fn cost(self) -> Stock {
        match self {
            Self::Dawn => Stock::default(),
            Self::Iron => Stock::new(400, 0, 100, 0),
            Self::Crown => Stock::new(600, 0, 300, 0),
        }
    }

    /// Seconds needed to advance *into* this age.
    pub fn research_time(self) -> f32 {
        match self {
            Self::Dawn => 0.0,
            Self::Iron => 40.0,
            Self::Crown => 55.0,
        }
    }

    /// Short description of what must be built before advancing into this age.
    pub fn requirement(self) -> &'static str {
        match self {
            Self::Dawn => "",
            Self::Iron => "Needs 2 different buildings (House, Mill, Camp, Barracks)",
            Self::Crown => "Needs a Smithy and a Stable",
        }
    }
}

/// A stat change granted by a technology.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Gathering speed of a resource, as a fraction (0.2 = +20%).
    Gather(ResourceKind, f32),
    /// Extra carrying capacity for workers.
    Carry(f32),
    /// Extra attack damage against units for a class.
    Attack(UnitClass, f32),
    ArmorMelee(UnitClass, f32),
    ArmorPierce(UnitClass, f32),
    /// Extra attack range in tiles for a class.
    Range(UnitClass, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tech {
    HandCart,
    Wheelbarrow,
    IronAxes,
    BowSaw,
    Plough,
    CropRotation,
    GoldPicks,
    StonePicks,
    ForgedBlades,
    ChainMail,
    LeatherVests,
    BarbedArrows,
    Bracers,
    PlateMail,
    HorseArmor,
}

pub struct TechInfo {
    pub tech: Tech,
    pub name: &'static str,
    pub description: &'static str,
    /// Building where it is researched.
    pub building: BuildingKind,
    /// Age that must have been reached.
    pub age: Age,
    /// Technology that must be researched first.
    pub requires: Option<Tech>,
    pub cost: Stock,
    pub time: f32,
    pub effects: &'static [Effect],
}

use BuildingKind as B;
use ResourceKind as R;
use UnitClass as C;

/// Indexed by `Tech as usize`; a unit test checks the order.
static TECHS: [TechInfo; 15] = [
    TechInfo {
        tech: Tech::HandCart,
        name: "Hand Cart",
        description: "Workers carry 5 more resources.",
        building: B::TownHall,
        age: Age::Dawn,
        requires: None,
        cost: Stock::new(100, 50, 0, 0),
        time: 25.0,
        effects: &[Effect::Carry(5.0)],
    },
    TechInfo {
        tech: Tech::Wheelbarrow,
        name: "Wheelbarrow",
        description: "Workers carry 5 more resources.",
        building: B::TownHall,
        age: Age::Iron,
        requires: Some(Tech::HandCart),
        cost: Stock::new(200, 100, 0, 0),
        time: 35.0,
        effects: &[Effect::Carry(5.0)],
    },
    TechInfo {
        tech: Tech::IronAxes,
        name: "Iron Axes",
        description: "Wood gathering +20%.",
        building: B::LumberCamp,
        age: Age::Dawn,
        requires: None,
        cost: Stock::new(100, 50, 0, 0),
        time: 20.0,
        effects: &[Effect::Gather(R::Wood, 0.2)],
    },
    TechInfo {
        tech: Tech::BowSaw,
        name: "Bow Saw",
        description: "Wood gathering +20%.",
        building: B::LumberCamp,
        age: Age::Iron,
        requires: Some(Tech::IronAxes),
        cost: Stock::new(200, 100, 0, 0),
        time: 30.0,
        effects: &[Effect::Gather(R::Wood, 0.2)],
    },
    TechInfo {
        tech: Tech::Plough,
        name: "Plough",
        description: "Farming and foraging +20%.",
        building: B::Mill,
        age: Age::Dawn,
        requires: None,
        cost: Stock::new(100, 50, 0, 0),
        time: 20.0,
        effects: &[Effect::Gather(R::Food, 0.2)],
    },
    TechInfo {
        tech: Tech::CropRotation,
        name: "Crop Rotation",
        description: "Farming and foraging +20%.",
        building: B::Mill,
        age: Age::Iron,
        requires: Some(Tech::Plough),
        cost: Stock::new(200, 100, 0, 0),
        time: 30.0,
        effects: &[Effect::Gather(R::Food, 0.2)],
    },
    TechInfo {
        tech: Tech::GoldPicks,
        name: "Gold Picks",
        description: "Gold mining +20%.",
        building: B::MiningCamp,
        age: Age::Dawn,
        requires: None,
        cost: Stock::new(100, 50, 0, 0),
        time: 20.0,
        effects: &[Effect::Gather(R::Gold, 0.2)],
    },
    TechInfo {
        tech: Tech::StonePicks,
        name: "Stone Picks",
        description: "Stone mining +20%.",
        building: B::MiningCamp,
        age: Age::Dawn,
        requires: None,
        cost: Stock::new(100, 50, 0, 0),
        time: 20.0,
        effects: &[Effect::Gather(R::Stone, 0.2)],
    },
    TechInfo {
        tech: Tech::ForgedBlades,
        name: "Forged Blades",
        description: "Infantry deal +1 damage.",
        building: B::Smithy,
        age: Age::Iron,
        requires: None,
        cost: Stock::new(100, 0, 75, 0),
        time: 30.0,
        effects: &[Effect::Attack(C::Infantry, 1.0)],
    },
    TechInfo {
        tech: Tech::ChainMail,
        name: "Chain Mail",
        description: "Infantry +1 melee armor.",
        building: B::Smithy,
        age: Age::Iron,
        requires: None,
        cost: Stock::new(100, 0, 75, 0),
        time: 30.0,
        effects: &[Effect::ArmorMelee(C::Infantry, 1.0)],
    },
    TechInfo {
        tech: Tech::LeatherVests,
        name: "Leather Vests",
        description: "Infantry and cavalry +1 pierce armor.",
        building: B::Smithy,
        age: Age::Iron,
        requires: None,
        cost: Stock::new(100, 0, 50, 0),
        time: 30.0,
        effects: &[
            Effect::ArmorPierce(C::Infantry, 1.0),
            Effect::ArmorPierce(C::Cavalry, 1.0),
        ],
    },
    TechInfo {
        tech: Tech::BarbedArrows,
        name: "Barbed Arrows",
        description: "Archers deal +1 damage.",
        building: B::Smithy,
        age: Age::Iron,
        requires: None,
        cost: Stock::new(0, 75, 75, 0),
        time: 30.0,
        effects: &[Effect::Attack(C::Archer, 1.0)],
    },
    TechInfo {
        tech: Tech::Bracers,
        name: "Bracers",
        description: "Archers deal +1 damage and gain +1 range.",
        building: B::Smithy,
        age: Age::Crown,
        requires: Some(Tech::BarbedArrows),
        cost: Stock::new(0, 100, 150, 0),
        time: 40.0,
        effects: &[Effect::Attack(C::Archer, 1.0), Effect::Range(C::Archer, 1)],
    },
    TechInfo {
        tech: Tech::PlateMail,
        name: "Plate Mail",
        description: "Infantry +2 melee armor and +1 pierce armor.",
        building: B::Smithy,
        age: Age::Crown,
        requires: Some(Tech::ChainMail),
        cost: Stock::new(150, 0, 100, 100),
        time: 45.0,
        effects: &[
            Effect::ArmorMelee(C::Infantry, 2.0),
            Effect::ArmorPierce(C::Infantry, 1.0),
        ],
    },
    TechInfo {
        tech: Tech::HorseArmor,
        name: "Horse Armor",
        description: "Cavalry +2 melee armor and +2 pierce armor.",
        building: B::Smithy,
        age: Age::Crown,
        requires: Some(Tech::LeatherVests),
        cost: Stock::new(200, 0, 150, 0),
        time: 40.0,
        effects: &[
            Effect::ArmorMelee(C::Cavalry, 2.0),
            Effect::ArmorPierce(C::Cavalry, 2.0),
        ],
    },
];

impl Tech {
    pub const ALL: [Tech; 15] = [
        Tech::HandCart,
        Tech::Wheelbarrow,
        Tech::IronAxes,
        Tech::BowSaw,
        Tech::Plough,
        Tech::CropRotation,
        Tech::GoldPicks,
        Tech::StonePicks,
        Tech::ForgedBlades,
        Tech::ChainMail,
        Tech::LeatherVests,
        Tech::BarbedArrows,
        Tech::Bracers,
        Tech::PlateMail,
        Tech::HorseArmor,
    ];

    pub fn info(self) -> &'static TechInfo {
        &TECHS[self as usize]
    }
}

/// Something a building can research.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Research {
    /// Advance the owner to this age (researched at the Town Hall).
    Age(Age),
    Tech(Tech),
}

impl Research {
    pub fn name(self) -> &'static str {
        match self {
            Self::Age(a) => a.name(),
            Self::Tech(t) => t.info().name,
        }
    }
    pub fn cost(self) -> Stock {
        match self {
            Self::Age(a) => a.cost(),
            Self::Tech(t) => t.info().cost,
        }
    }
    pub fn time(self) -> f32 {
        match self {
            Self::Age(a) => a.research_time(),
            Self::Tech(t) => t.info().time,
        }
    }
    /// The kind of building it is researched at.
    pub fn building(self) -> BuildingKind {
        match self {
            Self::Age(_) => BuildingKind::TownHall,
            Self::Tech(t) => t.info().building,
        }
    }
}

fn resource_index(r: ResourceKind) -> usize {
    match r {
        ResourceKind::Food => 0,
        ResourceKind::Wood => 1,
        ResourceKind::Gold => 2,
        ResourceKind::Stone => 3,
    }
}

/// Accumulated effect of all researched technologies for one player.
#[derive(Clone, Debug)]
pub struct Modifiers {
    /// Gathering speed multiplier per resource (1.0 = base).
    gather: [f32; 4],
    /// Extra carrying capacity.
    pub carry: f32,
    attack: [f32; UnitClass::COUNT],
    armor_melee: [f32; UnitClass::COUNT],
    armor_pierce: [f32; UnitClass::COUNT],
    range: [i32; UnitClass::COUNT],
}

impl Default for Modifiers {
    fn default() -> Self {
        Self {
            gather: [1.0; 4],
            carry: 0.0,
            attack: [0.0; UnitClass::COUNT],
            armor_melee: [0.0; UnitClass::COUNT],
            armor_pierce: [0.0; UnitClass::COUNT],
            range: [0; UnitClass::COUNT],
        }
    }
}

impl Modifiers {
    pub fn from_techs(techs: &BTreeSet<Tech>) -> Self {
        let mut m = Self::default();
        for tech in techs {
            for effect in tech.info().effects {
                match *effect {
                    Effect::Gather(r, f) => m.gather[resource_index(r)] += f,
                    Effect::Carry(c) => m.carry += c,
                    Effect::Attack(c, v) => m.attack[c.index()] += v,
                    Effect::ArmorMelee(c, v) => m.armor_melee[c.index()] += v,
                    Effect::ArmorPierce(c, v) => m.armor_pierce[c.index()] += v,
                    Effect::Range(c, v) => m.range[c.index()] += v,
                }
            }
        }
        m
    }

    pub fn gather_multiplier(&self, r: ResourceKind) -> f32 {
        self.gather[resource_index(r)]
    }
    pub fn attack_bonus(&self, c: UnitClass) -> f32 {
        self.attack[c.index()]
    }
    pub fn melee_armor_bonus(&self, c: UnitClass) -> f32 {
        self.armor_melee[c.index()]
    }
    pub fn pierce_armor_bonus(&self, c: UnitClass) -> f32 {
        self.armor_pierce[c.index()]
    }
    pub fn range_bonus(&self, c: UnitClass) -> i32 {
        self.range[c.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tech_table_matches_enum_order() {
        for (i, tech) in Tech::ALL.iter().enumerate() {
            assert_eq!(*tech as usize, i);
            assert_eq!(TECHS[i].tech, *tech);
        }
    }

    #[test]
    fn prerequisites_are_researched_earlier_or_in_a_lower_age() {
        for tech in Tech::ALL {
            let info = tech.info();
            if let Some(req) = info.requires {
                assert!(req.info().age <= info.age, "{:?} needs a later tech", tech);
                assert_eq!(req.info().building, info.building);
            }
        }
    }

    #[test]
    fn modifiers_accumulate() {
        let techs: BTreeSet<Tech> = [Tech::IronAxes, Tech::BowSaw, Tech::Bracers, Tech::HandCart]
            .into_iter()
            .collect();
        let m = Modifiers::from_techs(&techs);
        assert!((m.gather_multiplier(ResourceKind::Wood) - 1.4).abs() < 1e-5);
        assert_eq!(m.gather_multiplier(ResourceKind::Gold), 1.0);
        assert_eq!(m.carry, 5.0);
        assert_eq!(m.range_bonus(UnitClass::Archer), 1);
        assert_eq!(m.attack_bonus(UnitClass::Archer), 1.0);
    }
}
