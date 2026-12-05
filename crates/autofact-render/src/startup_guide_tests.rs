use super::*;
use autofact_core::RecipeId;
fn chain() -> World {
    let mut w = World::new();
    w.resources.insert((40, 40), ItemType::Ore);
    w.spawn_miner_dir(40, 40, Dir::East, 0.85, ItemType::Ore);
    w.spawn_belt(41, 40, Dir::East);
    w.spawn_smelter(42, 40, Dir::East, 1.25);
    w.spawn_belt(44, 40, Dir::East);
    w.spawn_belt(45, 40, Dir::East);
    w.spawn_assembler(46, 40, Dir::East, RecipeId::IronGear);
    w
}
#[test]
fn startup_real_chain_completes_only_from_activity_and_never_mutates() {
    let mut w = chain();
    let mut guide = Tracker::default();
    let before = w.save_to_string();
    guide.observe(&w, false, w.topology_revision());
    assert_eq!(guide.done, [false; 4]);
    assert_eq!(w.save_to_string(), before);
    for _ in 0..900 {
        w.step(0.05);
        guide.observe(&w, false, w.topology_revision());
    }
    assert_eq!(guide.done, [true; 4]);
    assert!(guide.current().is_none());
    let before = w.save_to_string();
    for _ in 0..10 {
        guide.observe(&w, false, w.topology_revision());
    }
    assert_eq!(w.save_to_string(), before);
}
#[test]
fn startup_loaded_stock_refunds_static_machines_and_pause_do_not_complete() {
    let mut w = chain();
    let mut t = Tracker::default();
    w.backpack.add(ItemType::Ore, 50);
    w.backpack.add(ItemType::Plate, 50);
    w.backpack.add(ItemType::IronGear, 50);
    t.observe(&w, false, w.topology_revision());
    for _ in 0..10 {
        t.observe(&w, false, w.topology_revision());
    }
    assert_eq!(t.done, [false; 4]);
    w.backpack.add(ItemType::Plate, 64);
    t.observe(&w, false, w.topology_revision());
    assert_eq!(t.done, [false; 4]);
    for _ in 0..100 {
        w.step(0.05);
        t.observe(&w, true, w.topology_revision());
    }
    assert_eq!(t.done, [false; 4]);
}
#[test]
fn startup_topology_change_rebaselines_without_completing_and_progress_is_ephemeral() {
    let mut w = chain();
    let mut t = Tracker::default();
    t.observe(&w, false, w.topology_revision());
    for _ in 0..100 {
        w.step(0.05);
        t.observe(&w, false, w.topology_revision());
    }
    assert!(t.done.iter().any(|v| *v));
    let before = t.done;
    w.spawn_belt(70, 70, Dir::East);
    t.observe(&w, false, w.topology_revision());
    assert_eq!(t.done, before);
    let mut fresh = Tracker::default();
    fresh.observe(&w, false, w.topology_revision());
    assert_eq!(fresh.done, [false; 4]);
}
#[test]
fn startup_replicated_canonical_samples_need_no_commands_or_local_ticks() {
    let mut host = chain();
    let mut replica = World::new();
    let mut t = Tracker::default();
    replica.load_from_str(&host.save_to_string()).unwrap();
    // Full canonical replacement deliberately establishes a fresh baseline.
    t.observe(&replica, false, host.topology_revision());
    assert_eq!(t.done, [false; 4]);
    // Same topology installed with the existing partial-edit contract, as in a guest.
    let mut previous = host.save_to_string();
    let mut layout = autofact_core::world::ReplicaLayout::new(&replica);
    for _ in 0..800 {
        for _ in 0..2 {
            host.step(0.05);
        }
        let next = host.save_to_string();
        if let Some(edits) = autofact_core::world::ReplicaEdits::between(&previous, &next).unwrap()
        {
            edits.bind(&layout).unwrap().apply(&mut replica).unwrap();
        } else {
            replica.load_from_str(&next).unwrap();
            layout = autofact_core::world::ReplicaLayout::new(&replica);
        }
        t.observe(&replica, false, host.topology_revision());
        previous = next;
    }
    assert_eq!(t.done, [true; 4]);
    assert_eq!(replica.save_to_string(), host.save_to_string());
}
