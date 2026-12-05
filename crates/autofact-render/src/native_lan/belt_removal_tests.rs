use super::*;
use crate::{Dir, HudConfig, ItemType, Tool, World};
fn setup() -> (Session, BeltRoute, [u8; 64]) {
    let mut s = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
    for x in 40..43 {
        s.world.spawn_belt(x, 40, Dir::East);
    }
    let mut e = [0; 64];
    e[..3].fill(2);
    (
        s,
        BeltRoute {
            start: (40, 40),
            end: (42, 40),
            last: Dir::North,
            vertical_first: false,
        },
        e,
    )
}
fn req(s: &Session, r: BeltRoute, e: [u8; 64]) -> BeltRemovalRequest {
    BeltRemovalRequest {
        route: BeltRouteRequest {
            start: r.start,
            end: r.end,
            dir: 0,
            vertical_first: false,
            costs: s.build_mode == BuildMode::Cost,
        },
        revision: s.world.topology_revision(),
        expected: e,
    }
}
#[test]
fn host_authority_all_or_nothing_mode_loaded_race_and_exact_refund() {
    let (mut s, r, e) = setup();
    s.build_mode = BuildMode::Cost;
    let request = req(&s, r, e);
    let id = s.world.belt_at(42, 40).unwrap();
    s.world.belts.get_mut(id).unwrap().item = Some(ItemType::Plate);
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, request));
    assert_eq!(s.world.save_to_string(), before);
    s.world.belts.get_mut(id).unwrap().item = None;
    let mut wrong = request;
    wrong.route.costs = false;
    assert!(!apply(&mut s, wrong));
    s.tool = Tool::Demolish;
    s.selected_cell = Some((1, 2));
    let control = (s.tool, s.selected_cell, s.player_angle);
    assert!(super::super::authority::apply_command(
        &mut s,
        Command::BeltRemoval(request)
    ));
    assert_eq!(s.world.backpack.get(ItemType::Plate), 3);
    assert_eq!((s.tool, s.selected_cell, s.player_angle), control);
    assert!(!apply(&mut s, request));
    for x in 40..43 {
        s.world.spawn_belt(x, 40, Dir::East);
    }
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, request));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn queue_is_one_bounded_intent_with_installed_host_stamp_not_replica_id() {
    let (mut s, r, e) = setup();
    s.lan_client = true;
    s.lan_topology = 99;
    let before = s.world.save_to_string();
    let mode = s.build_mode;
    assert!(!queue(&mut s, r, 99, e, mode));
    s.remote_engineer = Some([0.; 4]);
    assert!(!queue(&mut s, r, 98, e, mode));
    for _ in 0..8 {
        assert!(queue(&mut s, r, 99, e, mode));
    }
    assert!(!queue(&mut s, r, 99, e, mode));
    assert_eq!(s.lan_commands.len(), 8);
    assert_eq!(s.world.save_to_string(), before);
    assert!(matches!(
        s.lan_commands[0],
        Command::BeltRemoval(BeltRemovalRequest { revision: 99, .. })
    ));
}
#[test]
fn loopback_stamp_installed_with_replica_and_stale_aba_request_rejected() {
    use super::super::NativeLan;
    use std::{
        net::TcpListener,
        thread,
        time::{Duration, Instant},
    };
    let (mut hs, r, e) = setup();
    hs.build_mode = BuildMode::Cost;
    let mut cs = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let addr = listener.local_addr().unwrap();
    let mut host = NativeLan {
        listener: Some(listener),
        ..Default::default()
    };
    let mut client = NativeLan::default();
    client.join(&mut cs, addr).unwrap();
    let pump =
        |host: &mut NativeLan, hs: &mut Session, client: &mut NativeLan, cs: &mut Session| {
            host.before_frame(hs, 0.016);
            host.last_send = Instant::now() - Duration::from_secs(1);
            host.after_frame(hs, &Default::default());
            client.before_frame(cs, 0.016);
            client.after_frame(cs, &Default::default());
            thread::sleep(Duration::from_millis(2));
        };
    let start = Instant::now();
    while cs.remote_engineer.is_none() {
        assert!(start.elapsed() < Duration::from_secs(5));
        pump(&mut host, &mut hs, &mut client, &mut cs);
    }
    assert_eq!(cs.lan_topology, hs.world.topology_revision());
    assert_eq!(cs.world.save_to_string(), hs.world.save_to_string());
    assert_ne!(
        cs.world.topology_revision(),
        cs.lan_topology,
        "replica allocator identity is not authority identity"
    );
    let old = req(&hs, r, e);
    // Replace with identical belt before an old request arrives; don't publish replacement first.
    let id = hs.world.belt_at(42, 40).unwrap();
    hs.world.despawn(id);
    hs.world.spawn_belt(42, 40, Dir::East);
    let before = hs.world.save_to_string();
    cs.lan_commands.push(Command::BeltRemoval(old));
    let start = Instant::now();
    loop {
        pump(&mut host, &mut hs, &mut client, &mut cs);
        if matches!(
            cs.belt_feedback.latest().map(|e| e.state),
            Some(crate::action_feedback::State::Finished(Err(
                autofact_core::BeltActionError::Changed
            )))
        ) {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
    }
    assert_eq!(hs.world.save_to_string(), before);
    assert_eq!(hs.world.backpack.get(ItemType::Plate), 0);
    let start = Instant::now();
    while cs.lan_topology != hs.world.topology_revision() {
        assert!(start.elapsed() < Duration::from_secs(5));
        pump(&mut host, &mut hs, &mut client, &mut cs);
    }
    let stamp = cs.lan_topology;
    assert!(queue(&mut cs, r, stamp, e, BuildMode::Cost));
    let start = Instant::now();
    while hs.world.belts.iter().count() != 0 || cs.world.belts.iter().count() != 0 {
        assert!(start.elapsed() < Duration::from_secs(5));
        pump(&mut host, &mut hs, &mut client, &mut cs);
    }
    assert_eq!(hs.world.backpack.get(ItemType::Plate), 3);
    assert_eq!(cs.world.backpack.get(ItemType::Plate), 3);
    // Same intent, fresh sequence, cannot refund twice.
    let before = hs.world.save_to_string();
    cs.lan_commands.push(Command::BeltRemoval(old));
    let start = Instant::now();
    while client.pending.len() > 0 || !cs.lan_commands.is_empty() {
        assert!(start.elapsed() < Duration::from_secs(5));
        pump(&mut host, &mut hs, &mut client, &mut cs);
    }
    assert_eq!(hs.world.save_to_string(), before);
    client.leave(&mut cs);
    host.leave(&mut hs);
}
