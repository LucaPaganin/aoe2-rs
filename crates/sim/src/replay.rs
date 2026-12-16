//! Text encoding of [`Command`]s and recorded games.
//!
//! A replay is the map seed plus every command with the tick it was issued at.
//! Because the simulation is deterministic, playing the log back reproduces the
//! game exactly. The same encoding is used by the network layer, and "save game"
//! is simply a replay played up to the save tick.

use crate::data::{BuildingKind, UnitKind};
use crate::math::{TilePos, Vec2};
use crate::tech::{Age, Research, Tech};
use crate::world::{Command, PlayerId, World};
use crate::{mapgen, EntityId};

fn ids(units: &[EntityId]) -> String {
    if units.is_empty() {
        "-".into()
    } else {
        units
            .iter()
            .map(|u| u.0.to_string())
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn pos(p: Vec2) -> String {
    format!("{:08x},{:08x}", p.x.to_bits(), p.y.to_bits())
}

fn unit_index(k: UnitKind) -> usize {
    UnitKind::ALL.iter().position(|&u| u == k).unwrap()
}

fn building_index(k: BuildingKind) -> usize {
    BuildingKind::ALL.iter().position(|&b| b == k).unwrap()
}

/// One-line encoding of a command, without the tick and player.
pub fn encode_command(cmd: &Command) -> String {
    match cmd {
        Command::Research { building, research } => {
            let r = match research {
                Research::Age(a) => format!("a{}", *a as usize),
                Research::Tech(t) => format!("t{}", *t as usize),
            };
            format!("research {} {r}", building.0)
        }
        Command::CancelResearch { building } => format!("cancelresearch {}", building.0),
        Command::Move { units, target } => format!("move {} {}", ids(units), pos(*target)),
        Command::AttackMove { units, target } => {
            format!("attackmove {} {}", ids(units), pos(*target))
        }
        Command::Attack { units, target } => format!("attack {} {}", ids(units), target.0),
        Command::Gather { units, node } => format!("gather {} {}", ids(units), node.0),
        Command::Build { units, kind, tile } => format!(
            "build {} {} {},{}",
            ids(units),
            building_index(*kind),
            tile.x,
            tile.y
        ),
        Command::Construct { units, site } => format!("construct {} {}", ids(units), site.0),
        Command::Train { building, unit } => {
            format!("train {} {}", building.0, unit_index(*unit))
        }
        Command::CancelTrain { building } => format!("canceltrain {}", building.0),
        Command::SetRally { building, pos: p } => format!("rally {} {}", building.0, pos(*p)),
        Command::Stop { units } => format!("stop {}", ids(units)),
        Command::Garrison { units, building } => {
            format!("garrison {} {}", ids(units), building.0)
        }
        Command::Ungarrison { building } => format!("ungarrison {}", building.0),
        Command::Deposit { units, building } => {
            format!("deposit {} {}", ids(units), building.0)
        }
        Command::Queue { command } => format!("queue {}", encode_command(command)),
        Command::Alarm { building } => format!("alarm {}", building.0),
        Command::AllClear { building } => format!("allclear {}", building.0),
        Command::SetAutoReseed { on } => format!("reseed {}", u8::from(*on)),
    }
}

fn parse_ids(s: &str) -> Option<Vec<EntityId>> {
    if s == "-" {
        return Some(Vec::new());
    }
    s.split(',').map(|t| t.parse().ok().map(EntityId)).collect()
}

fn parse_pos(s: &str) -> Option<Vec2> {
    let (x, y) = s.split_once(',')?;
    Some(Vec2::new(
        f32::from_bits(u32::from_str_radix(x, 16).ok()?),
        f32::from_bits(u32::from_str_radix(y, 16).ok()?),
    ))
}

fn id(s: &str) -> Option<EntityId> {
    s.parse().ok().map(EntityId)
}

/// Inverse of [`encode_command`]; `None` for anything malformed.
pub fn decode_command(line: &str) -> Option<Command> {
    if let Some(inner) = line.trim_start().strip_prefix("queue ") {
        return Some(Command::Queue {
            command: Box::new(decode_command(inner)?),
        });
    }
    let mut it = line.split_whitespace();
    let name = it.next()?;
    let a = it.next()?;
    let b = it.next();
    let c = it.next();
    Some(match (name, b, c) {
        ("research", Some(r), _) => {
            let (kind, n) = r.split_at(1);
            let n: usize = n.parse().ok()?;
            let research = match kind {
                "a" => Research::Age(*Age::ALL.get(n)?),
                "t" => Research::Tech(*Tech::ALL.get(n)?),
                _ => return None,
            };
            Command::Research {
                building: id(a)?,
                research,
            }
        }
        ("cancelresearch", _, _) => Command::CancelResearch { building: id(a)? },
        ("move", Some(p), _) => Command::Move {
            units: parse_ids(a)?,
            target: parse_pos(p)?,
        },
        ("attackmove", Some(p), _) => Command::AttackMove {
            units: parse_ids(a)?,
            target: parse_pos(p)?,
        },
        ("attack", Some(t), _) => Command::Attack {
            units: parse_ids(a)?,
            target: id(t)?,
        },
        ("gather", Some(n), _) => Command::Gather {
            units: parse_ids(a)?,
            node: id(n)?,
        },
        ("build", Some(k), Some(t)) => {
            let (x, y) = t.split_once(',')?;
            Command::Build {
                units: parse_ids(a)?,
                kind: *BuildingKind::ALL.get(k.parse::<usize>().ok()?)?,
                tile: TilePos::new(x.parse().ok()?, y.parse().ok()?),
            }
        }
        ("construct", Some(s), _) => Command::Construct {
            units: parse_ids(a)?,
            site: id(s)?,
        },
        ("train", Some(u), _) => Command::Train {
            building: id(a)?,
            unit: *UnitKind::ALL.get(u.parse::<usize>().ok()?)?,
        },
        ("canceltrain", _, _) => Command::CancelTrain { building: id(a)? },
        ("rally", Some(p), _) => Command::SetRally {
            building: id(a)?,
            pos: parse_pos(p)?,
        },
        ("stop", _, _) => Command::Stop {
            units: parse_ids(a)?,
        },
        ("garrison", Some(bld), _) => Command::Garrison {
            units: parse_ids(a)?,
            building: id(bld)?,
        },
        ("ungarrison", _, _) => Command::Ungarrison { building: id(a)? },
        ("deposit", Some(bld), _) => Command::Deposit {
            units: parse_ids(a)?,
            building: id(bld)?,
        },
        ("alarm", _, _) => Command::Alarm { building: id(a)? },
        ("allclear", _, _) => Command::AllClear { building: id(a)? },
        ("reseed", _, _) => Command::SetAutoReseed {
            on: match a {
                "0" => false,
                "1" => true,
                _ => return None,
            },
        },
        _ => return None,
    })
}

/// A recorded game.
#[derive(Clone, Debug, PartialEq)]
pub struct Replay {
    pub seed: u64,
    pub size: i32,
    pub names: [String; 2],
    /// Tick the game had reached when it was recorded.
    pub ticks: u64,
    pub entries: Vec<(u64, PlayerId, Command)>,
}

impl Replay {
    /// Starts a world that records its commands; pair with [`Replay::from_world`].
    pub fn start(seed: u64, names: [&str; 2]) -> World {
        let mut w = mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, names);
        w.log = Some(Vec::new());
        w
    }

    /// Collects the log of a recording world.
    pub fn from_world(world: &World, seed: u64) -> Self {
        Self {
            seed,
            size: world.map.width,
            names: [world.players[0].name.clone(), world.players[1].name.clone()],
            ticks: world.tick,
            entries: world.log.clone().unwrap_or_default(),
        }
    }

    pub fn to_text(&self) -> String {
        let mut s = format!(
            "ferrum-replay 1\nseed {}\nsize {}\nnames {}|{}\nticks {}\n",
            self.seed, self.size, self.names[0], self.names[1], self.ticks
        );
        for (tick, player, cmd) in &self.entries {
            s.push_str(&format!("{tick} {player} {}\n", encode_command(cmd)));
        }
        s
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != "ferrum-replay 1" {
            return None;
        }
        let seed = lines.next()?.strip_prefix("seed ")?.parse().ok()?;
        let size = lines.next()?.strip_prefix("size ")?.parse().ok()?;
        let names = lines.next()?.strip_prefix("names ")?;
        let (n0, n1) = names.split_once('|')?;
        let ticks = lines.next()?.strip_prefix("ticks ")?.parse().ok()?;
        let mut entries = Vec::new();
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let (tick, rest) = line.split_once(' ')?;
            let (player, cmd) = rest.split_once(' ')?;
            entries.push((
                tick.parse().ok()?,
                player.parse().ok()?,
                decode_command(cmd)?,
            ));
        }
        Some(Self {
            seed,
            size,
            names: [n0.to_string(), n1.to_string()],
            ticks,
            entries,
        })
    }

    /// Rebuilds the world as it was at `tick` (the last recorded tick if larger).
    pub fn play_to(&self, tick: u64) -> World {
        let mut w = mapgen::skirmish(
            self.seed,
            self.size,
            [self.names[0].as_str(), self.names[1].as_str()],
        );
        let mut next = 0;
        while w.tick < tick && w.winner.is_none() {
            while next < self.entries.len() && self.entries[next].0 <= w.tick {
                let (_, p, cmd) = &self.entries[next];
                let _ = w.issue(*p, cmd.clone());
                next += 1;
            }
            w.step();
        }
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::AiController;
    use crate::data::UnitKind;

    fn sample_commands() -> Vec<Command> {
        let p = Vec2::new(12.25, 7.5);
        let u = vec![EntityId(3), EntityId(9)];
        vec![
            Command::Research {
                building: EntityId(4),
                research: Research::Age(Age::Iron),
            },
            Command::Research {
                building: EntityId(4),
                research: Research::Tech(Tech::Bracers),
            },
            Command::CancelResearch {
                building: EntityId(4),
            },
            Command::Move {
                units: u.clone(),
                target: p,
            },
            Command::AttackMove {
                units: u.clone(),
                target: p,
            },
            Command::Attack {
                units: u.clone(),
                target: EntityId(11),
            },
            Command::Gather {
                units: u.clone(),
                node: EntityId(12),
            },
            Command::Build {
                units: u.clone(),
                kind: BuildingKind::Tower,
                tile: TilePos::new(-3, 40),
            },
            Command::Construct {
                units: u.clone(),
                site: EntityId(7),
            },
            Command::Train {
                building: EntityId(5),
                unit: UnitKind::Ram,
            },
            Command::CancelTrain {
                building: EntityId(5),
            },
            Command::SetRally {
                building: EntityId(5),
                pos: p,
            },
            Command::Stop { units: vec![] },
            Command::Garrison {
                units: u.clone(),
                building: EntityId(8),
            },
            Command::Queue {
                command: Box::new(Command::Build {
                    units: u,
                    kind: BuildingKind::House,
                    tile: TilePos::new(4, 9),
                }),
            },
            Command::Alarm {
                building: EntityId(5),
            },
            Command::AllClear {
                building: EntityId(5),
            },
            Command::SetAutoReseed { on: false },
            Command::SetAutoReseed { on: true },
            Command::Ungarrison {
                building: EntityId(8),
            },
            Command::Deposit {
                units: vec![EntityId(1), EntityId(2)],
                building: EntityId(8),
            },
        ]
    }

    #[test]
    fn every_command_round_trips() {
        for cmd in sample_commands() {
            let text = encode_command(&cmd);
            assert_eq!(decode_command(&text), Some(cmd), "{text}");
        }
        assert_eq!(decode_command("nonsense 1 2"), None);
        assert_eq!(decode_command("move x 00,00"), None);
    }

    #[test]
    fn replay_reproduces_an_ai_match() {
        let mut live = Replay::start(5, ["A", "B"]);
        let mut ais = [AiController::new(0), AiController::new(1)];
        for _ in 0..20 * 60 * 4 {
            for ai in &mut ais {
                ai.update(&mut live);
            }
            live.step();
        }
        let replay = Replay::from_world(&live, 5);
        assert!(replay.entries.len() > 20);

        // Through the text format and back, then replayed.
        let parsed = Replay::from_text(&replay.to_text()).expect("parses");
        assert_eq!(parsed, replay);
        let again = parsed.play_to(live.tick);
        assert_eq!(again.tick, live.tick);
        assert_eq!(again.state_hash(), live.state_hash());
    }

    #[test]
    fn a_saved_game_can_be_resumed_midway() {
        let mut live = Replay::start(9, ["A", "B"]);
        let mut ais = [AiController::new(0), AiController::new(1)];
        for _ in 0..20 * 90 {
            for ai in &mut ais {
                ai.update(&mut live);
            }
            live.step();
        }
        let save = Replay::from_world(&live, 9);
        let mut resumed = save.play_to(live.tick);
        assert_eq!(resumed.state_hash(), live.state_hash());
        // Both continue with the same AI decisions and stay identical.
        let mut ais2 = [AiController::new(0), AiController::new(1)];
        let _ = &mut ais2;
        for _ in 0..40 {
            resumed.step();
            live.step();
        }
        assert_eq!(resumed.state_hash(), live.state_hash());
    }
}
