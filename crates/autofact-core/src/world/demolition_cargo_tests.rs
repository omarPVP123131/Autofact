//! A loaded conveyor/arm/divider must not destroy its carried item when rebuilding.
use super::*;
fn spawn_loaded(w: &mut World, kind: BuildKind, item: Option<ItemType>) -> EntityId {
    match kind {
        BuildKind::Belt => {
            let id = w.spawn_belt(30, 30, Dir::East);
            let b = w.belts.get_mut(id).unwrap();
            b.item = item;
            b.progress = 0.7;
            id
        }
        BuildKind::Underground => {
            let id = w.spawn_underground(30, 30, Dir::South, false);
            let b = w.undergrounds.get_mut(id).unwrap();
            b.item = item;
            b.progress = 0.7;
            id
        }
        BuildKind::Inserter => {
            let id = w.spawn_inserter(30, 30, Dir::West, Some(ItemType::Ore));
            let b = w.inserters.get_mut(id).unwrap();
            b.held = item;
            b.swing = 0.7;
            id
        }
        BuildKind::Splitter => {
            let id = w.spawn_splitter(30, 30, Dir::North);
            let b = w.splitters.get_mut(id).unwrap();
            b.buffer = item;
            b.filter_left = Some(ItemType::Plate);
            id
        }
        _ => panic!("not a single-item transport"),
    }
}
const KINDS: [BuildKind; 4] = [
    BuildKind::Belt,
    BuildKind::Underground,
    BuildKind::Inserter,
    BuildKind::Splitter,
];
fn setup(logistics: bool, silo: bool) -> World {
    let mut w = World::new();
    w.procedural_planet = false;
    w.require_power = false;
    w.logistic_network_unlocked = logistics;
    if silo {
        w.spawn_silo(40, 40);
    }
    w
}
fn balances(w: &World) -> ItemBag {
    let mut bag = w.backpack;
    for it in ItemType::ALL {
        bag.add(it, w.total_item_in_silos(it));
    }
    bag
}
#[test]
fn loaded_transport_demolition_conserves_all_item_types_and_cost_refunds_exactly_once() {
    for kind in KINDS {
        for item in ItemType::ALL {
            for mode in [BuildMode::Cost, BuildMode::Sandbox] {
                for (logistics, silo) in
                    [(false, false), (false, true), (true, false), (true, true)]
                {
                    let mut w = setup(logistics, silo);
                    let id = spawn_loaded(&mut w, kind, Some(item));
                    let mut expected = balances(&w);
                    expected.add(item, 1);
                    let mut refunded = 0;
                    if mode == BuildMode::Cost {
                        for c in kind.build_costs() {
                            expected.add(c.item, c.amount);
                            refunded += c.amount;
                        }
                    }
                    assert_eq!(w.demolish_at(30, 30, mode), Some((kind, refunded)));
                    assert!(!w.entities.is_alive(id));
                    assert!(w.entity_at(30, 30).is_none());
                    assert_eq!(
                        balances(&w),
                        expected,
                        "{kind:?} {item:?} {mode:?} logistics={logistics} silo={silo}"
                    );
                    if logistics && silo {
                        assert_eq!(w.total_item_in_silos(item), expected.get(item));
                    } else {
                        assert_eq!(w.backpack, expected);
                    }
                    assert!(w.demolish_at(30, 30, mode).is_none());
                    assert_eq!(balances(&w), expected);
                }
            }
        }
    }
}
#[test]
fn empty_transport_demolition_refunds_no_phantom_cargo_or_filter_item() {
    for kind in KINDS {
        let mut w = setup(false, false);
        spawn_loaded(&mut w, kind, None);
        let mut expected = balances(&w);
        for c in kind.build_costs() {
            expected.add(c.item, c.amount);
        }
        w.demolish_at(30, 30, BuildMode::Cost).unwrap();
        assert_eq!(balances(&w), expected);
    }
}
#[test]
fn repaired_belt_can_be_rebuilt_without_touching_parallel_line_or_duplicating_cargo() {
    let mut w = setup(false, false);
    let id = spawn_loaded(&mut w, BuildKind::Belt, Some(ItemType::Circuit));
    let neighbor = w.spawn_belt(31, 30, Dir::West);
    w.belts.get_mut(neighbor).unwrap().item = Some(ItemType::CopperWire);
    let before = *w.belts.get(neighbor).unwrap();
    let bag = w.backpack;
    w.demolish_at(30, 30, BuildMode::Cost).unwrap();
    let new = w
        .build_structure(BuildKind::Belt, 30, 30, Dir::South, BuildMode::Cost)
        .unwrap();
    assert_ne!(id, new);
    assert_eq!(*w.belts.get(neighbor).unwrap(), before);
    assert_eq!(w.belts.get(new).unwrap().item, None);
    let mut expected = bag;
    expected.add(ItemType::Circuit, 1);
    assert_eq!(w.backpack, expected);
    w.demolish_at(30, 30, BuildMode::Cost).unwrap();
    assert_eq!(
        w.backpack.get(ItemType::Circuit),
        expected.get(ItemType::Circuit)
    );
}
#[test]
fn recovered_cargo_survives_save_reload_without_new_format_and_direct_despawn_stays_low_level() {
    let mut w = setup(false, false);
    spawn_loaded(&mut w, BuildKind::Underground, Some(ItemType::Coal));
    w.demolish_at(30, 30, BuildMode::Cost).unwrap();
    assert_eq!(w.backpack.get(ItemType::Coal), 1);
    let saved = w.save_to_string();
    let mut restored = World::new();
    restored.load_from_str(&saved).unwrap();
    assert_eq!(restored.backpack, w.backpack);
    assert!(restored.entity_at(30, 30).is_none());
    assert!(restored.demolish_at(30, 30, BuildMode::Cost).is_none());
    let mut w = setup(false, false);
    let id = spawn_loaded(&mut w, BuildKind::Belt, Some(ItemType::Circuit));
    let before = w.backpack;
    w.despawn(id);
    assert_eq!(
        w.backpack, before,
        "low-level despawn is not a second refund path"
    );
}
