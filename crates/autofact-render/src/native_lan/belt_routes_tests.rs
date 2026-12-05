use super::super::{authority::apply_command, NativeLan};
use super::*;
use crate::{Dir, HudConfig, World};
use autofact_net::{Packet, Peer, VERSION};
fn session() -> Session {
    Session::new(World::new(), HudConfig::immersive(), 800, 600)
}
fn request(costs: bool) -> BeltRouteRequest {
    BeltRouteRequest {
        start: (40, 40),
        end: (43, 42),
        dir: 3,
        vertical_first: false,
        costs,
    }
}
#[test]
fn guest_queue_is_bounded_one_request_per_route_and_never_mutates_replica() {
    let mut s = session();
    s.lan_client = true;
    s.build_mode = BuildMode::Cost;
    let r = BeltRoute {
        start: (40, 40),
        end: (43, 42),
        last: Dir::West,
        vertical_first: true,
    };
    let before = s.world.save_to_string();
    assert!(!queue(&mut s, r, BuildMode::Cost));
    assert!(s.lan_commands.is_empty());
    s.remote_engineer = Some([0.; 4]);
    for _ in 0..8 {
        assert!(queue(&mut s, r, BuildMode::Cost));
    }
    assert_eq!(s.lan_commands.len(), 8);
    assert!(!queue(&mut s, r, BuildMode::Cost));
    assert_eq!(s.world.save_to_string(), before);
    assert!(matches!(
        s.lan_commands[0],
        Command::BeltRoute(BeltRouteRequest {
            vertical_first: true,
            costs: true,
            ..
        })
    ));
}
#[test]
fn authority_checks_aggregate_cost_and_mode_preserves_host_controls_and_rejects_replays() {
    let mut s = session();
    s.build_mode = BuildMode::Cost;
    s.world.backpack.add(crate::ItemType::Plate, 5);
    s.selected_cell = Some((1, 2));
    s.tool = crate::Tool::Demolish;
    s.player_angle = 0.7;
    let before = s.world.save_to_string();
    assert!(!apply_command(&mut s, Command::BeltRoute(request(true))));
    assert_eq!(s.world.save_to_string(), before);
    // The client cannot choose Sandbox on a paid host, or pay an unseen free host.
    assert!(!apply_command(&mut s, Command::BeltRoute(request(false))));
    assert_eq!(s.world.save_to_string(), before);
    s.world.backpack.add(crate::ItemType::Plate, 1);
    let position = (s.player_x, s.player_y, s.player_angle);
    let selection = s.selected_cell;
    let tool = s.tool;
    assert!(apply_command(&mut s, Command::BeltRoute(request(true))));
    assert_eq!(s.world.backpack.get(crate::ItemType::Plate), 0);
    assert_eq!(s.world.belts.iter().count(), 6);
    assert_eq!((s.player_x, s.player_y, s.player_angle), position);
    assert_eq!(s.selected_cell, selection);
    assert_eq!(s.tool, tool);
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, request(true)));
    assert_eq!(s.world.save_to_string(), before);
    let mut other = session();
    let before = other.world.save_to_string();
    assert!(!apply(&mut other, request(true)));
    assert_eq!(other.world.save_to_string(), before);
}
#[test]
fn concurrent_crossing_route_cannot_partially_build_or_spend() {
    let mut s = session();
    s.build_mode = BuildMode::Cost;
    s.world.backpack.add(crate::ItemType::Plate, 20);
    assert!(apply(&mut s, request(true)));
    let before = s.world.save_to_string();
    let r = BeltRouteRequest {
        start: (42, 39),
        end: (42, 43),
        ..request(true)
    };
    assert!(!apply(&mut s, r));
    assert_eq!(s.world.save_to_string(), before);
    assert!(s.world.belt_at(42, 39).is_none());
    assert!(s.world.belt_at(42, 43).is_none());
}
#[test]
fn native_domain_validation_matches_wire_and_core_budget() {
    assert_eq!(
        autofact_core::MAX_BELT_ROUTE as i64,
        autofact_net::MAX_ROUTE_CELLS
    );
    let mut s = session();
    for r in [
        BeltRouteRequest {
            dir: 4,
            ..request(false)
        },
        BeltRouteRequest {
            end: (104, 40),
            ..request(false)
        },
        BeltRouteRequest {
            start: (i32::MIN, 0),
            end: (i32::MAX, 0),
            ..request(false)
        },
    ] {
        let before = s.world.save_to_string();
        assert!(!apply(&mut s, r));
        assert_eq!(s.world.save_to_string(), before);
    }
    assert!(apply(
        &mut s,
        BeltRouteRequest {
            end: (103, 40),
            ..request(false)
        }
    ));
    assert_eq!(s.world.belts.iter().count(), 64);
}
#[test]
fn actual_tcp_route_handshake_and_sequence_guard_prevent_duplicate_execution() {
    use std::{
        net::{TcpListener, TcpStream},
        thread,
        time::{Duration, Instant},
    };
    fn receive(p: &Peer) -> Packet {
        let end = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(p) = p.poll() {
                return p.unwrap();
            }
            assert!(Instant::now() < end);
            thread::sleep(Duration::from_millis(2));
        }
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let client = Peer::accepted(TcpStream::connect(listener.local_addr().unwrap()).unwrap());
    let mut lan = NativeLan::default();
    lan.peer = Some(Peer::accepted(listener.accept().unwrap().0));
    let mut s = session();
    let before = s.world.save_to_string();
    assert!(lan.host_packet(&mut s, Packet::Hello(VERSION - 1)).is_err());
    assert_eq!(s.world.save_to_string(), before);
    lan.host_packet(&mut s, Packet::Hello(VERSION)).unwrap();
    assert_eq!(receive(&client), Packet::Hello(VERSION));
    let packet = Packet::Request {
        seq: 9,
        command: Command::BeltRoute(request(false)),
    };
    assert!(client.send(packet.clone()));
    let p = receive(lan.peer.as_ref().unwrap());
    lan.host_packet(&mut s, p).unwrap();
    assert!(matches!(
        receive(&client),
        Packet::BeltResult {
            seq: 9,
            result: autofact_net::BeltResult {
                outcome: autofact_net::BeltOutcome::Applied { count: 6, .. },
                ..
            }
        }
    ));
    assert_eq!(s.world.belts.iter().count(), 6);
    // Vacate the path: occupancy would no longer protect it, but seq must still do so.
    let ids: Vec<_> = s.world.belts.iter().map(|(id, _)| id).collect();
    for id in ids {
        s.world.despawn(id);
    }
    let before = s.world.save_to_string();
    assert!(client.send(packet));
    let p = receive(lan.peer.as_ref().unwrap());
    lan.host_packet(&mut s, p).unwrap();
    assert_eq!(s.world.save_to_string(), before);
}
