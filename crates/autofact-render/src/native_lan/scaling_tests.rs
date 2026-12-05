//! Real loopback pressure and producing authoritative-world regression, not GUI FPS.
use super::*;
use std::thread;
fn session() -> Session {
    Session::new(crate::World::new(), HudConfig::immersive(), 800, 600)
}
fn pump(h: &mut NativeLan, hs: &mut Session, c: &mut NativeLan, cs: &mut Session) {
    h.before_frame(hs, 0.016);
    h.after_frame(hs, &FrameInput::default());
    c.before_frame(cs, 0.016);
    c.after_frame(cs, &FrameInput::default());
    thread::sleep(Duration::from_millis(2));
}
#[test]
fn pressure_defers_before_serializing_without_advancing_baseline() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let peer = Peer::connect(listener.local_addr().unwrap());
    let (_unread, _) = listener.accept().unwrap();
    let packet = Packet::Snapshot {
        topology: 1,
        tick: 1,
        host: Default::default(),
        guest: Default::default(),
        paused: false,
        costs: false,
        world: "x".repeat(900_000),
    };
    for _ in 0..9 {
        peer.send(packet.clone());
    }
    assert!(peer.traffic().pending >= 2);
    let mut lan = NativeLan {
        peer: Some(peer),
        ..Default::default()
    };
    lan.replication.base = Some((12, "baseline unchanged".into()));
    lan.tick = 12;
    lan.metrics.serialize_us = 1234;
    let mut s = session();
    for _ in 0..100 {
        lan.send_snapshot(&mut s).unwrap();
    }
    assert_eq!(lan.tick, 12);
    assert_eq!(lan.metrics.serialize_us, 1234);
    assert_eq!(
        lan.replication.base.as_ref().unwrap().1.as_ref(),
        "baseline unchanged"
    );
    assert_eq!(lan.metrics.send_deferred, 100);
    assert!(lan.peer.as_ref().unwrap().traffic().pending <= 9);
}
#[test]
fn producing_factory_accepts_shared_actions_and_recovers_after_slow_consumer() {
    let mut hs = session();
    let mut cs = session();
    for i in 0..128 {
        let x = 20 + (i % 32) * 10;
        let y = 20 + (i / 32) * 4;
        hs.world.spawn_miner(x, y, 0.2, crate::ItemType::Ore);
        hs.world.spawn_belt(x + 1, y, crate::Dir::East);
        hs.world.spawn_smelter(x + 2, y, crate::Dir::East, 0.25);
        hs.world.spawn_belt(x + 4, y, crate::Dir::East);
        hs.world.spawn_belt(x + 5, y, crate::Dir::East);
        hs.world.spawn_silo(x + 6, y);
    }
    hs.world.backpack.add(crate::ItemType::Plate, 100);
    hs.world.pod_cargo.add(crate::ItemType::Circuit, 3);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut h = NativeLan {
        listener: Some(listener),
        ..Default::default()
    };
    let mut c = NativeLan::default();
    c.join(&mut cs, addr).unwrap();
    let start = Instant::now();
    while cs.remote_engineer.is_none() {
        assert!(start.elapsed() < Duration::from_secs(10));
        pump(&mut h, &mut hs, &mut c, &mut cs);
    }
    cs.lan_commands.extend([
        autofact_net::Command::ClaimCargo,
        autofact_net::Command::Build {
            kind: 1,
            x: 900,
            y: 900,
            dir: 1,
        },
        autofact_net::Command::Research {
            kind: 0,
            x: -4,
            y: 8,
            expected: 255,
            tech: 0,
        },
        autofact_net::Command::Machine {
            operation: 1,
            kind: 0,
            x: -4,
            y: 8,
        },
    ]);
    for n in 0..220 {
        hs.world.step(0.05);
        h.last_send = Instant::now() - Duration::from_secs(1);
        if (70..150).contains(&n) {
            // Consumer/renderer stops polling; host ticks and authority keep running.
            h.before_frame(&mut hs, 0.016);
            h.after_frame(&mut hs, &FrameInput::default());
            thread::sleep(Duration::from_millis(2));
        } else {
            pump(&mut h, &mut hs, &mut c, &mut cs);
        }
    }
    hs.paused = true;
    let start = Instant::now();
    while cs.world.save_to_string() != hs.world.save_to_string() {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "{} / {}",
            h.status,
            c.status
        );
        pump(&mut h, &mut hs, &mut c, &mut cs);
    }
    assert!(
        hs.world
            .silos
            .iter()
            .map(|(_, s)| s.plate_count)
            .sum::<u32>()
            > 0
    );
    assert!(hs.world.belt_at(900, 900).is_some());
    assert!(hs.world.research.active_tech.is_some());
    assert_eq!(hs.world.pod_cargo.get(crate::ItemType::Circuit), 0);
    assert!(c.metrics.incremental > 0);
    assert!(h.metrics.reused_entities > 0);
    assert!(c.pending.is_empty());
    assert!(h.hosting() && c.active());
    assert!(h.peer.as_ref().unwrap().traffic().pending <= 9);
    c.leave(&mut cs);
    h.leave(&mut hs);
}
