use super::super::NativeLan;
use super::*;
use crate::action_feedback::State;
use crate::{HudConfig, World};
use autofact_net::Packet;
fn session() -> Session {
    Session::new(World::new(), HudConfig::immersive(), 1100, 820)
}
fn build() -> BeltAction {
    BeltAction::Build {
        route: BeltRoute {
            start: (40, 40),
            end: (42, 40),
            last: Dir::East,
            vertical_first: false,
        },
        observed_mode: BuildMode::Cost,
    }
}
fn applied() -> BeltActionResult {
    let mut materials = [0; 9];
    materials[1] = 3;
    Ok(BeltApplied {
        count: 3,
        materials,
    })
}
fn pending(lan: &mut NativeLan, s: &mut Session, seq: u64, a: BeltAction) -> u64 {
    let ticket = s.belt_feedback.start(a.kind());
    lan.pending.insert(seq);
    lan.belt_pending.insert(seq, Pending { ticket, action: a });
    ticket
}
#[test]
fn adapter_preserves_all_error_shapes_and_domain_material_order() {
    assert_eq!(
        autofact_net::RESULT_MATERIALS,
        autofact_core::ItemType::COUNT
    );
    let results = [
        applied(),
        Err(E::Invalid),
        Err(E::ModeChanged),
        Err(E::TooLong),
        Err(E::Occupied { cell: (4, 5) }),
        Err(E::Pod { cell: (-4, 8) }),
        Err(E::Terrain { cell: (3, 7) }),
        Err(E::Materials {
            item: autofact_core::ItemType::Plate,
            needed: 3,
            available: 2,
        }),
        Err(E::Changed),
        Err(E::NotBelt { cell: (4, 5) }),
        Err(E::Loaded { cell: (4, 5) }),
        Err(E::RefundOverflow),
    ];
    for kind in [K::Build, K::Remove] {
        for r in results {
            let wire = to_wire(kind, r);
            let p = Packet::BeltResult {
                seq: 1,
                result: wire,
            };
            let b = autofact_net::protocol::encode(&p).unwrap();
            assert_eq!(autofact_net::protocol::decode(&b).unwrap(), p);
            assert_eq!(from_wire(wire), (kind, r));
        }
    }
    assert_eq!(action(command(build())), Ok(build()));
}
#[test]
fn matching_results_change_only_their_ticket_not_world_or_newer_receipt() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut lan = NativeLan {
        ready: true,
        ..Default::default()
    };
    let a = pending(&mut lan, &mut s, 10, build());
    let b = pending(&mut lan, &mut s, 11, build());
    lan.client_packet(
        &mut s,
        Packet::BeltResult {
            seq: 10,
            result: to_wire(K::Build, Err(E::Occupied { cell: (41, 40) })),
        },
    )
    .unwrap();
    assert_eq!(
        s.belt_feedback.get(a).unwrap().state,
        State::Finished(Err(E::Occupied { cell: (41, 40) }))
    );
    assert_eq!(s.belt_feedback.latest().unwrap().id, b);
    assert_eq!(s.belt_feedback.latest().unwrap().state, State::Pending);
    lan.client_packet(
        &mut s,
        Packet::BeltResult {
            seq: 11,
            result: to_wire(K::Build, applied()),
        },
    )
    .unwrap();
    assert_eq!(
        s.belt_feedback.latest().unwrap().state,
        State::Finished(applied())
    );
    let status = s.status.clone();
    lan.client_packet(
        &mut s,
        Packet::BeltResult {
            seq: 10,
            result: to_wire(K::Build, applied()),
        },
    )
    .unwrap();
    assert_eq!(s.status, status);
    assert!(lan.pending.is_empty());
    assert!(lan.belt_pending.is_empty());
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn wrong_operation_count_or_generic_ack_cannot_confirm_a_route() {
    for case in 0..3 {
        let mut s = session();
        let mut lan = NativeLan {
            ready: true,
            ..Default::default()
        };
        let ticket = pending(&mut lan, &mut s, 1, build());
        let p = match case {
            0 => Packet::BeltResult {
                seq: 1,
                result: to_wire(K::Remove, applied()),
            },
            1 => Packet::BeltResult {
                seq: 1,
                result: to_wire(
                    K::Build,
                    Ok(BeltApplied {
                        count: 2,
                        materials: [0; 9],
                    }),
                ),
            },
            _ => Packet::Ack { seq: 1, ok: true },
        };
        assert!(lan.client_packet(&mut s, p).is_err());
        assert_eq!(s.belt_feedback.get(ticket).unwrap().state, State::Pending);
        lan.leave(&mut s);
        assert_eq!(s.belt_feedback.get(ticket).unwrap().state, State::Unknown);
        assert!(lan.belt_pending.is_empty());
    }
}
#[test]
fn disconnect_retains_unknown_after_local_restore_and_unsent_is_not_unknown() {
    let mut s = session();
    let original = s.world.save_to_string();
    let mut lan = NativeLan {
        ready: true,
        backup: Some(Box::new(session())),
        ..Default::default()
    };
    s.lan_client = true;
    let ticket = pending(&mut lan, &mut s, 1, build());
    s.lan_commands.push(command(build()));
    lan.leave(&mut s);
    assert_eq!(s.world.save_to_string(), original);
    assert!(!s.lan_client);
    assert_eq!(s.belt_feedback.get(ticket).unwrap().state, State::Unknown);
    assert_eq!(s.belt_feedback.latest().unwrap().state, State::NotSent);
    assert!(s.lan_commands.is_empty());
    let latest = s.belt_feedback.latest().unwrap().id;
    let next = s.belt_feedback.start(K::Build);
    assert!(next > latest);
}
#[test]
fn submission_cap_marks_dropped_routes_not_sent_and_keeps_real_pending() {
    let mut s = session();
    s.remote_engineer = Some([0.; 4]);
    let mut lan = NativeLan {
        ready: true,
        ..Default::default()
    };
    let first = pending(&mut lan, &mut s, 1, build());
    for n in 2..=32 {
        lan.pending.insert(n);
    }
    s.lan_commands.extend([command(build()); 8]);
    lan.send_client(&mut s, &Default::default());
    assert_eq!(lan.pending.len(), 32);
    assert!(s.lan_commands.is_empty());
    assert_eq!(s.belt_feedback.get(first).unwrap().state, State::Pending);
    assert_eq!(s.belt_feedback.latest().unwrap().state, State::NotSent);
}
#[test]
fn authority_uses_exact_core_failure_and_success_not_client_prices() {
    let mut s = session();
    let c = command(build());
    let before = s.world.save_to_string();
    assert_eq!(execute(&mut s, c), Err(E::ModeChanged));
    assert_eq!(s.world.save_to_string(), before);
    s.build_mode = BuildMode::Cost;
    assert_eq!(
        execute(&mut s, c),
        Err(E::Materials {
            item: autofact_core::ItemType::Plate,
            needed: 3,
            available: 0
        })
    );
    s.world.backpack.add(autofact_core::ItemType::Plate, 3);
    assert_eq!(execute(&mut s, c), applied());
}
