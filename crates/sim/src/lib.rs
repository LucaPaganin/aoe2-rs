//! Headless simulation core for Ferrum Realms.
//!
//! The simulation runs at a fixed tick rate ([`world::TICKS_PER_SECOND`]) and is
//! driven exclusively through [`world::Command`]s, so it can be reused by the
//! graphical client, AI players, tests and (later) lockstep networking.

pub mod ai;
pub mod data;
pub mod grid;
pub mod map;
pub mod mapgen;
pub mod math;
pub mod path;
pub mod replay;
pub mod rng;
pub mod tech;
pub mod vision;
pub mod world;

/// Stable identifier of any entity (unit, building or resource node).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntityId(pub u32);

pub use data::{BuildingKind, NodeKind, ResourceKind, Stock, UnitClass, UnitKind};
pub use math::{Rect, TilePos, Vec2};
pub use tech::{Age, Research, Tech};
pub use world::{Command, CommandError, Entity, EntityKind, Order, PlayerId, RallyTarget, World};
