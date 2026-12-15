//! Two peers on localhost play the same scripted game and must stay in sync.

use std::net::TcpListener;
use std::thread;

use realms_net::{Session, Step, NAMES};
use realms_sim::data::{BuildingKind, UnitKind};
use realms_sim::mapgen;
use realms_sim::world::{Command, EntityKind};
use realms_sim::{EntityId, Vec2, World};

fn world_for(seed: u64) -> World {
    mapgen::skirmish(seed, mapgen::DEFAULT_SIZE, NAMES)
}

/// Plays `ticks` ticks, issuing a few commands for `me` along the way, and
/// returns the final state hash plus whether a desync was flagged.
fn play(mut session: Session, ticks: u64) -> (u64, Option<u64>, Session) {
    let me = session.local;
    let mut world = world_for(session.seed);
    while world.tick < ticks {
        if world.tick.is_multiple_of(40) {
            // Train workers and send them roaming, from our own town hall.
            let hall = world
                .entities
                .values()
                .find(|e| e.owner == Some(me) && e.building_kind() == Some(BuildingKind::TownHall))
                .map(|e| e.id)
                .unwrap();
            session.queue(Command::Train {
                building: hall,
                unit: UnitKind::Worker,
            });
            let workers: Vec<EntityId> = world
                .entities
                .values()
                .filter(|e| {
                    e.owner == Some(me) && matches!(e.kind, EntityKind::Unit(UnitKind::Worker))
                })
                .map(|e| e.id)
                .collect();
            let t = world.tick as f32;
            session.queue(Command::Move {
                units: workers,
                target: Vec2::new(20.0 + (t / 8.0) % 20.0, 20.0 + (t / 5.0) % 20.0),
            });
        }
        match session.update(&mut world) {
            Step::Ready => world.step(),
            Step::Waiting => thread::yield_now(),
        }
    }
    (world.state_hash(), session.desync, session)
}

#[test]
fn two_peers_stay_in_sync() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let host = thread::spawn(move || Session::host_on(listener, 11).unwrap());
    let guest = Session::join(addr).unwrap();
    let host = host.join().unwrap();
    assert_eq!((host.local, guest.local, guest.seed), (0, 1, 11));

    let a = thread::spawn(move || play(host, 800));
    let b = thread::spawn(move || play(guest, 800));
    // Keep both sessions open until both peers have finished.
    let (hash_a, desync_a, _keep_a) = a.join().unwrap();
    let (hash_b, desync_b, _keep_b) = b.join().unwrap();
    assert_eq!(desync_a, None);
    assert_eq!(desync_b, None);
    assert_eq!(hash_a, hash_b);
}

#[test]
fn a_diverging_peer_is_detected() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let host = thread::spawn(move || Session::host_on(listener, 12).unwrap());
    let guest = Session::join(addr).unwrap();
    let host = host.join().unwrap();

    // The guest secretly changes its own world: hashes can no longer match.
    let cheat = |mut s: Session, cheating: bool| {
        thread::spawn(move || {
            let mut world = world_for(s.seed);
            while world.tick < 200 {
                if cheating && world.tick == 60 {
                    world.players[1].stock.food += 1;
                }
                match s.update(&mut world) {
                    Step::Ready => world.step(),
                    Step::Waiting => thread::yield_now(),
                }
            }
            (s.desync, s)
        })
    };
    let a = cheat(host, false);
    let b = cheat(guest, true);
    let ((da, _ka), (db, _kb)) = (a.join().unwrap(), b.join().unwrap());
    assert!(da.is_some() || db.is_some());
}
