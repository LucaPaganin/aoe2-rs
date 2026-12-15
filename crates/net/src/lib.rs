//! Two-player lockstep over TCP.
//!
//! Both machines run the full deterministic simulation and only exchange
//! *commands*. Time is cut into turns of [`TURN_TICKS`] ticks. Commands issued
//! locally are scheduled [`INPUT_DELAY`] turns ahead; before simulating a turn
//! both sides must have the other's commands for it, and both apply them in the
//! same order (player 0 first). Every turn message also carries a hash of the
//! sender's state so a divergence is detected at once.
//!
//! Wire format, one line per message:
//! `hello <seed>` (host to guest), then `turn <n> <hash-hex> <cmd>;<cmd>...`.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

use realms_sim::replay::{decode_command, encode_command};
use realms_sim::world::PlayerId;
use realms_sim::{Command, World};

pub const TURN_TICKS: u64 = 4;
pub const INPUT_DELAY: u64 = 2;
/// Player names are part of the shared state, so they must match on both sides.
pub const NAMES: [&str; 2] = ["Host", "Guest"];

/// Whether the simulation may advance this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Ready,
    /// Waiting for the other player's commands.
    Waiting,
}

pub struct Session {
    pub local: PlayerId,
    pub seed: u64,
    stream: TcpStream,
    incoming: Receiver<String>,
    pending: Vec<Command>,
    mine: BTreeMap<u64, Vec<Command>>,
    theirs: BTreeMap<u64, Vec<Command>>,
    my_hashes: BTreeMap<u64, u64>,
    their_hashes: BTreeMap<u64, u64>,
    applied: Option<u64>,
    /// Tick at which the two simulations were first seen to differ.
    pub desync: Option<u64>,
    pub connected: bool,
}

impl Session {
    /// Waits for a guest on `addr` (e.g. `"0.0.0.0:7777"`) and starts the game.
    pub fn host(addr: impl ToSocketAddrs, seed: u64) -> io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        Self::host_on(listener, seed)
    }

    /// Like [`Session::host`] with an already bound listener.
    pub fn host_on(listener: TcpListener, seed: u64) -> io::Result<Self> {
        let (mut stream, _) = listener.accept()?;
        stream.set_nodelay(true)?;
        writeln!(stream, "hello {seed}")?;
        let reader = BufReader::new(stream.try_clone()?);
        Self::start(stream, reader, 0, seed)
    }

    /// Connects to a host and learns the map seed from it.
    pub fn join(addr: impl ToSocketAddrs) -> io::Result<Self> {
        let stream = TcpStream::connect(addr)?;
        stream.set_nodelay(true)?;
        // The same reader must serve the greeting and the game: it may already
        // have buffered the first turn messages.
        let mut reader = BufReader::new(stream.try_clone()?);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let seed = line
            .trim()
            .strip_prefix("hello ")
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad greeting"))?;
        Self::start(stream, reader, 1, seed)
    }

    fn start(
        stream: TcpStream,
        reader: BufReader<TcpStream>,
        local: PlayerId,
        seed: u64,
    ) -> io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in reader.lines() {
                let Ok(line) = line else { break };
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let mut s = Self {
            local,
            seed,
            stream,
            incoming: rx,
            pending: Vec::new(),
            mine: BTreeMap::new(),
            theirs: BTreeMap::new(),
            my_hashes: BTreeMap::new(),
            their_hashes: BTreeMap::new(),
            applied: None,
            desync: None,
            connected: true,
        };
        // The first turns have no input yet; announce them empty.
        for turn in 0..INPUT_DELAY {
            s.mine.insert(turn, Vec::new());
            s.send_turn(turn, 0, &[]);
        }
        Ok(s)
    }

    /// Queues a local command; it takes effect a few turns from now on both sides.
    pub fn queue(&mut self, cmd: Command) {
        self.pending.push(cmd);
    }

    fn send_turn(&mut self, turn: u64, hash: u64, cmds: &[Command]) {
        let body: Vec<String> = cmds.iter().map(encode_command).collect();
        let line = format!("turn {turn} {hash:x} {}\n", body.join(";"));
        if self.stream.write_all(line.as_bytes()).is_err() {
            self.connected = false;
        }
    }

    fn pump(&mut self) {
        loop {
            match self.incoming.try_recv() {
                Ok(line) => self.receive(&line),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.connected = false;
                    break;
                }
            }
        }
    }

    fn receive(&mut self, line: &str) {
        let mut it = line.splitn(4, ' ');
        if it.next() != Some("turn") {
            return;
        }
        let (Some(turn), Some(hash), body) = (
            it.next().and_then(|t| t.parse::<u64>().ok()),
            it.next().and_then(|h| u64::from_str_radix(h, 16).ok()),
            it.next().unwrap_or(""),
        ) else {
            return;
        };
        let cmds: Vec<Command> = body
            .split(';')
            .filter(|c| !c.is_empty())
            .filter_map(decode_command)
            .collect();
        self.theirs.insert(turn, cmds);
        if hash != 0 {
            // The hash describes the state at the start of the turn that was
            // current when it was sent.
            let tick = turn.saturating_sub(INPUT_DELAY) * TURN_TICKS;
            self.their_hashes.insert(tick, hash);
            self.compare(tick);
        }
    }

    fn compare(&mut self, tick: u64) {
        if let (Some(a), Some(b)) = (self.my_hashes.get(&tick), self.their_hashes.get(&tick)) {
            if a != b && self.desync.is_none() {
                self.desync = Some(tick);
            }
        }
    }

    /// Call before every `world.step()`. At turn boundaries it applies both
    /// players' commands, or reports `Waiting` if the other side is behind.
    pub fn update(&mut self, world: &mut World) -> Step {
        self.pump();
        if !self.connected || !world.tick.is_multiple_of(TURN_TICKS) {
            return if self.connected {
                Step::Ready
            } else {
                Step::Waiting
            };
        }
        let turn = world.tick / TURN_TICKS;
        if self.applied == Some(turn) {
            return Step::Ready;
        }
        let Some(theirs) = self.theirs.remove(&turn) else {
            return Step::Waiting;
        };
        let mine = self.mine.remove(&turn).unwrap_or_default();
        let (first, second) = if self.local == 0 {
            (mine, theirs)
        } else {
            (theirs, mine)
        };
        for cmd in first {
            let _ = world.issue(0, cmd);
        }
        for cmd in second {
            let _ = world.issue(1, cmd);
        }
        self.applied = Some(turn);

        // Schedule our queued commands INPUT_DELAY turns ahead.
        let hash = world.state_hash();
        self.my_hashes.insert(world.tick, hash);
        self.compare(world.tick);
        let cmds = std::mem::take(&mut self.pending);
        self.send_turn(turn + INPUT_DELAY, hash, &cmds);
        self.mine.insert(turn + INPUT_DELAY, cmds);
        // Old bookkeeping is no longer needed.
        let keep = world.tick.saturating_sub(TURN_TICKS * 16);
        self.my_hashes.retain(|t, _| *t >= keep);
        self.their_hashes.retain(|t, _| *t >= keep);
        Step::Ready
    }
}
