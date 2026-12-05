//! Actual TCP cuts around authoritative execution. Not physical-PC validation.
use super::*;
use autofact_net::Command;
use std::thread;
fn session() -> Session {
    let mut w = crate::World::new();
    w.procedural_planet = false;
    Session::new(w, HudConfig::immersive(), 800, 600)
}
fn pump(h: &mut NativeLan, hs: &mut Session, c: &mut NativeLan, cs: &mut Session) {
    h.before_frame(hs, 0.016);
    h.after_frame(hs, &FrameInput::default());
    c.before_frame(cs, 0.016);
    c.after_frame(cs, &FrameInput::default());
    thread::sleep(Duration::from_millis(2));
}
fn wait(
    h: &mut NativeLan,
    hs: &mut Session,
    c: &mut NativeLan,
    cs: &mut Session,
    condition: impl Fn(&NativeLan, &Session) -> bool,
) {
    let t = Instant::now();
    while !condition(c, cs) {
        assert!(
            t.elapsed() < Duration::from_secs(12),
            "{} / {}",
            h.status,
            c.status
        );
        pump(h, hs, c, cs);
    }
}
fn host() -> NativeLan {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    l.set_nonblocking(true).unwrap();
    NativeLan {
        listener: Some(l),
        ..Default::default()
    }
}
#[test]
fn cuts_before_execution_and_before_ack_never_replay_build_craft_or_transfer() {
    for executed in [false, true] {
        for command in [
            Command::Build {
                kind: 1,
                x: 10,
                y: 10,
                dir: 1,
            },
            Command::Craft { recipe: 0 },
            Command::Inventory {
                kind: 6,
                x: 20,
                y: 20,
                deposit: false,
            },
        ] {
            let mut hs = session();
            hs.paused = true;
            hs.world.backpack.add(crate::ItemType::Ore, 100);
            hs.world.backpack.add(crate::ItemType::Plate, 100);
            let id = hs.world.spawn_smelter(20, 20, crate::Dir::East, 1.);
            hs.world.smelters.get_mut(id).unwrap().output_plates = 3;
            let mut cs = session();
            let local = cs.world.save_to_string();
            let mut h = host();
            let mut c = NativeLan::default();
            c.join(&mut cs, h.listener.as_ref().unwrap().local_addr().unwrap())
                .unwrap();
            assert_eq!(c.sync_state(), "Conectando");
            wait(&mut h, &mut hs, &mut c, &mut cs, |c, _| {
                c.sync_state() == "Listo"
            });
            let before = hs.world.save_to_string();
            cs.lan_commands.push(command);
            c.send_client(&mut cs, &FrameInput::default());
            assert_eq!(c.pending.len(), 1);
            let start = Instant::now();
            let packet = loop {
                if let Some(Ok(p @ Packet::Request { .. })) = h.peer.as_ref().unwrap().poll() {
                    break p;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            };
            if executed {
                h.host_packet(&mut hs, packet).unwrap();
                assert_ne!(hs.world.save_to_string(), before);
            } else {
                assert_eq!(hs.world.save_to_string(), before);
            }
            let at_cut = hs.world.save_to_string();
            c.leave(&mut cs);
            assert_eq!(c.unconfirmed, 1);
            assert!(c.pending.is_empty());
            assert_eq!(cs.world.save_to_string(), local);
            let t = Instant::now();
            while h.peer.is_some() {
                assert!(t.elapsed() < Duration::from_secs(5));
                h.before_frame(&mut hs, 0.016);
                thread::sleep(Duration::from_millis(2));
            }
            c.retry(&mut cs).unwrap();
            wait(&mut h, &mut hs, &mut c, &mut cs, |c, _| {
                c.sync_state() == "Listo"
            });
            for _ in 0..20 {
                pump(&mut h, &mut hs, &mut c, &mut cs);
            }
            assert_eq!(hs.world.save_to_string(), at_cut);
            assert_eq!(cs.world.save_to_string(), at_cut);
            assert!(cs.lan_commands.is_empty());
            assert!(c.pending.is_empty());
        }
    }
}
#[test]
fn oversized_factory_explains_rejection_to_guest_and_preserves_both_local_worlds() {
    let mut hs = session();
    hs.paused = true;
    for i in 0..40000 {
        hs.world.spawn_belt(100000 + i, 100000, crate::Dir::East);
    }
    let before = hs.world.save_to_string();
    assert!(before.len() > autofact_net::MAX_FRAME);
    let mut cs = session();
    let local = cs.world.save_to_string();
    let mut h = host();
    let mut c = NativeLan::default();
    c.join(&mut cs, h.listener.as_ref().unwrap().local_addr().unwrap())
        .unwrap();
    wait(&mut h, &mut hs, &mut c, &mut cs, |c, _| !c.active());
    assert!(c.status.contains("supera el máximo"), "{}", c.status);
    assert!(c.can_retry());
    assert_eq!(cs.world.save_to_string(), local);
    assert_eq!(hs.world.save_to_string(), before);
    assert!(h.hosting());
}
