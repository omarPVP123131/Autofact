use super::*;
use crate::{Dir, HudConfig, World};
fn session() -> Session {
    Session::new(World::new(), HudConfig::immersive(), 800, 600)
}
#[test]
fn guest_queues_one_atomic_command_without_speculative_world_edit() {
    let mut s = session();
    s.lan_client = true;
    s.remote_engineer = Some([0.; 4]);
    s.world
        .spawn_inserter(30, 30, Dir::East, Some(ItemType::Coal));
    s.world.spawn_inserter(32, 30, Dir::West, None);
    s.selected_cell = Some((30, 30));
    s.control_action(38);
    s.selected_cell = Some((32, 30));
    let before = s.world.save_to_string();
    s.control_action(39);
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(s.lan_commands.len(), 1);
    let c = s.lan_commands[0];
    // Host resolves coordinates even if local generational IDs differ.
    let mut h = session();
    h.world.spawn_belt(50, 50, Dir::East);
    let id = h.world.spawn_inserter(32, 30, Dir::West, None);
    h.selected_cell = Some((50, 50));
    assert!(super::super::authority::apply_command(&mut h, c));
    assert_eq!(
        h.world.inserters.get(id).unwrap().filter,
        Some(ItemType::Coal)
    );
    assert_eq!(h.selected_cell, Some((50, 50)));
    let after = h.world.save_to_string();
    assert!(!super::super::authority::apply_command(&mut h, c));
    assert_eq!(h.world.save_to_string(), after);
    for _ in 0..20 {
        s.control_action(39);
    }
    assert_eq!(s.lan_commands.len(), 8);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn host_busy_stale_wrong_kind_missing_and_malformed_reject_atomically() {
    let mut s = session();
    let id = s
        .world
        .spawn_assembler(30, 30, Dir::North, RecipeId::CopperWire);
    s.world.assemblers.get_mut(id).unwrap().in_a = 1;
    let expected = encode(s.world.machine_configuration(id).unwrap());
    let value = M::Assembler {
        recipe: 1,
        enabled: false,
        direction: 1,
    };
    let command = Command::Paste {
        x: 30,
        y: 30,
        expected,
        value,
    };
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, command));
    assert_eq!(s.world.save_to_string(), before);
    for command in [
        Command::Paste {
            x: 30,
            y: 30,
            expected,
            value: M::Assembler {
                recipe: 255,
                enabled: false,
                direction: 1,
            },
        },
        Command::Paste {
            x: 30,
            y: 30,
            expected,
            value: M::Smelter {
                mode: 0,
                enabled: true,
                direction: 0,
            },
        },
        Command::Paste {
            x: 100,
            y: 100,
            expected,
            value,
        },
    ] {
        assert!(!apply(&mut s, command));
        assert_eq!(s.world.save_to_string(), before);
    }
    s.world.assemblers.get_mut(id).unwrap().in_a = 0;
    s.world.disabled_entities.insert(id);
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, command));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn every_valid_wire_value_converts_losslessly() {
    for kind in [3, 4, 6, 7] {
        for v in 0..=if kind < 5 { 9 } else { 2 } {
            for enabled in [0, 1] {
                for direction in 0..4 {
                    let m = M::from_wire([kind, v, enabled, direction]).unwrap();
                    assert_eq!(encode(decode(m).unwrap()), m);
                }
            }
        }
    }
}
#[test]
fn guest_without_sync_cannot_queue() {
    let mut s = session();
    s.lan_client = true;
    s.world.spawn_inserter(30, 30, Dir::North, None);
    s.selected_cell = Some((30, 30));
    s.control_action(38);
    s.control_action(39);
    assert!(s.lan_commands.is_empty());
}

#[test]
fn tcp_paste_and_duplicate_sequence_apply_only_once_and_old_version_rejects() {
    use super::super::NativeLan;
    use autofact_net::{Packet, Peer, VERSION};
    use std::{
        net::{TcpListener, TcpStream},
        thread,
        time::{Duration, Instant},
    };
    fn receive(p: &Peer) -> Packet {
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(result) = p.poll() {
                return result.unwrap();
            }
            assert!(Instant::now() < end, "TCP packet timed out");
            thread::sleep(Duration::from_millis(2));
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Peer::accepted(TcpStream::connect(listener.local_addr().unwrap()).unwrap());
    let host = Peer::accepted(listener.accept().unwrap().0);
    let mut lan = NativeLan::default();
    lan.peer = Some(host);
    let mut s = session();
    let id = s.world.spawn_inserter(30, 30, Dir::West, None);
    let before = s.world.save_to_string();
    assert!(lan.host_packet(&mut s, Packet::Hello(VERSION - 1)).is_err());
    assert_eq!(s.world.save_to_string(), before);
    assert!(!lan.ready);
    lan.host_packet(&mut s, Packet::Hello(VERSION)).unwrap();
    assert_eq!(receive(&client), Packet::Hello(VERSION));
    let expected = encode(s.world.machine_configuration(id).unwrap());
    let packet = Packet::Request {
        seq: 5,
        command: Command::Paste {
            x: 30,
            y: 30,
            expected,
            value: M::Inserter {
                filter: 9,
                enabled: false,
                direction: 1,
            },
        },
    };
    assert!(client.send(packet.clone()));
    let p = receive(lan.peer.as_ref().unwrap());
    lan.host_packet(&mut s, p).unwrap();
    assert_eq!(receive(&client), Packet::Ack { seq: 5, ok: true });
    assert_eq!(
        s.world.inserters.get(id).unwrap().filter,
        Some(ItemType::Wood)
    );
    assert!(s.world.disabled_entities.contains(&id));
    // Restore the expected settings: CAS alone would now permit replay. The
    // authority sequence guard must still reject the already executed request.
    s.world.inserters.get_mut(id).unwrap().filter = None;
    s.world.disabled_entities.remove(&id);
    let before = s.world.save_to_string();
    assert!(client.send(packet));
    let p = receive(lan.peer.as_ref().unwrap());
    lan.host_packet(&mut s, p).unwrap();
    assert_eq!(s.world.save_to_string(), before);
}
