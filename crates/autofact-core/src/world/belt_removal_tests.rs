use super::*;
fn setup() -> (World, BeltRoute, [u8; 3]) {
    let mut w = World::new();
    for x in 40..43 {
        w.spawn_belt(x, 40, Dir::East);
    }
    (
        w,
        BeltRoute {
            start: (40, 40),
            end: (42, 40),
            last: Dir::North,
            vertical_first: false,
        },
        [2; 3],
    )
}
#[test]
fn removal_refunds_exactly_once_and_saves_as_normal_world() {
    let (mut w, r, e) = setup();
    let rev = w.topology_revision();
    assert_eq!(w.remove_belt_route(r, rev, &e, BuildMode::Cost), Ok(3));
    assert_eq!(w.backpack.get(ItemType::Plate), 3);
    assert!(w.remove_belt_route(r, rev, &e, BuildMode::Cost).is_err());
    assert_eq!(w.backpack.get(ItemType::Plate), 3);
    let text = w.save_to_string();
    let mut loaded = World::new();
    loaded.load_from_str(&text).unwrap();
    assert_eq!(loaded.save_to_string(), text);
}
#[test]
fn all_rejections_preserve_the_entire_world() {
    for case in 0..7 {
        let (mut w, r, mut e) = setup();
        let rev = w.topology_revision();
        let id = w.belt_at(42, 40).unwrap();
        match case {
            0 => w.belts.get_mut(id).unwrap().item = Some(ItemType::Plate),
            1 => {
                w.despawn(id);
                w.spawn_belt(42, 40, Dir::East);
            }
            2 => w.belts.get_mut(id).unwrap().dir = Dir::West,
            3 => {
                w.disabled_entities.insert(id);
            }
            4 => e[2] = 0,
            5 => {
                w.despawn(id);
                w.spawn_silo(42, 40);
            }
            _ => w.backpack.add(ItemType::Plate, u32::MAX),
        }
        let before = w.save_to_string();
        assert!(
            w.remove_belt_route(r, rev, &e, BuildMode::Cost).is_err(),
            "case {case}"
        );
        assert_eq!(w.save_to_string(), before);
    }
}
#[test]
fn canonical_silo_refund_and_sandbox_no_refund() {
    let (mut w, r, e) = setup();
    let silo = w.spawn_silo(50, 50);
    w.logistic_network_unlocked = true;
    let rev = w.topology_revision();
    assert_eq!(w.remove_belt_route(r, rev, &e, BuildMode::Cost), Ok(3));
    assert_eq!(w.silos.get(silo).unwrap().count_of(ItemType::Plate), 3);
    assert_eq!(w.backpack.get(ItemType::Plate), 0);
    let (mut w, r, e) = setup();
    let rev = w.topology_revision();
    w.remove_belt_route(r, rev, &e, BuildMode::Sandbox).unwrap();
    assert_eq!(w.backpack.get(ItemType::Plate), 0);
}
#[test]
fn bounds_empty_cell_and_world_replacement_refuse() {
    let (mut w, r, e) = setup();
    let rev = w.topology_revision();
    assert!(w
        .remove_belt_route(
            BeltRoute {
                end: (104, 40),
                ..r
            },
            rev,
            &e,
            BuildMode::Cost
        )
        .is_err());
    assert!(w
        .remove_belt_route(
            BeltRoute { end: (43, 40), ..r },
            rev,
            &[2; 4],
            BuildMode::Cost
        )
        .is_err());
    let text = w.save_to_string();
    w.load_from_str(&text).unwrap();
    assert_ne!(w.topology_revision(), rev);
    assert!(w.remove_belt_route(r, rev, &e, BuildMode::Cost).is_err());
}
#[test]
fn removal_bounds_elbows_states_and_silo_capacity_are_atomic() {
    for count in [1, 64] {
        for vertical_first in [false, true] {
            let mut w = World::new();
            let r = BeltRoute {
                start: (100, 100),
                end: (100 + (count - 1) / 2, 100 + (count - 1) - (count - 1) / 2),
                last: Dir::North,
                vertical_first,
            };
            for (i, (x, y, _)) in r.cells().unwrap().into_iter().enumerate() {
                let id = w.spawn_belt(x, y, [Dir::North, Dir::East, Dir::South, Dir::West][i % 4]);
                if i % 2 == 0 {
                    w.disabled_entities.insert(id);
                }
            }
            let e: Vec<_> = r
                .cells()
                .unwrap()
                .into_iter()
                .map(|(x, y, _)| w.empty_belt_state(x, y))
                .collect();
            let rev = w.topology_revision();
            assert_eq!(
                w.remove_belt_route(r, rev, &e, BuildMode::Cost),
                Ok(count as usize)
            );
            assert_eq!(w.backpack.get(ItemType::Plate), count as u32);
        }
    }
    let (mut w, r, e) = setup();
    let id = w.spawn_silo(50, 50);
    w.logistic_network_unlocked = true;
    w.silos
        .get_mut(id)
        .unwrap()
        .add_item(ItemType::Plate, u32::MAX);
    let before = w.save_to_string();
    let rev = w.topology_revision();
    assert_eq!(
        w.remove_belt_route(r, rev, &e, BuildMode::Cost),
        Err(BeltRemovalError::RefundOverflow)
    );
    assert_eq!(w.save_to_string(), before);
}
