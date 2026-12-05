use super::*;
fn route(start: (i32, i32), end: (i32, i32), vertical_first: bool) -> BeltRoute {
    BeltRoute {
        start,
        end,
        last: Dir::West,
        vertical_first,
    }
}
#[test]
fn bounded_geometry_all_orders_quadrants_endpoints_and_extreme_lengths() {
    for order in [false, true] {
        for x in [-4, 0, 4] {
            for y in [-3, 0, 3] {
                let r = route((40, 40), (40 + x, 40 + y), order);
                let cells = r.cells().unwrap();
                assert_eq!(cells.len(), (x.abs() + y.abs() + 1) as usize);
                assert_eq!((cells[0].0, cells[0].1), r.start);
                assert_eq!(*cells.last().unwrap(), (r.end.0, r.end.1, Dir::West));
                let unique: BTreeSet<_> = cells.iter().map(|&(x, y, _)| (x, y)).collect();
                assert_eq!(unique.len(), cells.len());
                for pair in cells.windows(2) {
                    let (dx, dy) = pair[0].2.delta();
                    assert_eq!((pair[0].0 + dx, pair[0].1 + dy), (pair[1].0, pair[1].1));
                }
            }
        }
    }
    assert_eq!(route((0, 0), (63, 0), false).cells().unwrap().len(), 64);
    for r in [
        route((0, 0), (64, 0), false),
        route((i32::MIN, 0), (i32::MAX, 0), false),
        route((0, i32::MIN), (0, i32::MAX), true),
    ] {
        assert_eq!(r.cells(), Err(BeltRouteError::TooLong));
    }
    for base in [i32::MIN, i32::MAX - 63] {
        assert_eq!(
            route((base, 0), (base + 63, 0), false)
                .cells()
                .unwrap()
                .len(),
            64
        );
    }
}
#[test]
fn aggregate_cost_from_backpack_and_silos_is_reserved_once_and_roundtrips() {
    for order in [false, true] {
        let mut w = World::new();
        let silo = w.spawn_silo(70, 70);
        w.backpack.add(ItemType::Plate, 3);
        w.silos.get_mut(silo).unwrap().add_item(ItemType::Plate, 5);
        let r = route((40, 40), (43, 42), order); // Six cells, two plates remain.
        let before = w.save_to_string();
        assert_eq!(w.validate_belt_route(r, BuildMode::Cost).unwrap().len(), 6);
        assert_eq!(before, w.save_to_string());
        let ids = w.build_belt_route(r, BuildMode::Cost).unwrap();
        assert_eq!(ids.len(), 6);
        assert_eq!(w.backpack.get(ItemType::Plate), 0);
        assert_eq!(w.silos.get(silo).unwrap().count_of(ItemType::Plate), 2);
        for (x, y, dir) in r.cells().unwrap() {
            let id = w.belt_at(x, y).unwrap();
            assert_eq!(w.belts.get(id).unwrap().dir, dir);
        }
        let save = w.save_to_string();
        let mut restored = World::new();
        restored.load_from_str(&save).unwrap();
        assert_eq!(restored.save_to_string(), save);
        // Even a replay with a new sequence cannot reorient/refund/rebuild an occupied route.
        assert!(w.build_belt_route(r, BuildMode::Cost).is_err());
        assert_eq!(w.save_to_string(), save);
    }
}
#[test]
fn insufficient_total_and_locked_silos_reject_before_any_mutation() {
    let mut w = World::new();
    w.backpack.add(ItemType::Plate, 2);
    let r = route((40, 40), (43, 40), false);
    let before = w.save_to_string();
    assert_eq!(
        w.build_belt_route(r, BuildMode::Cost),
        Err(BeltRouteError::Materials {
            item: ItemType::Plate,
            needed: 4,
            available: 2
        })
    );
    assert_eq!(w.save_to_string(), before);
    let silo = w.spawn_silo(70, 70);
    w.silos.get_mut(silo).unwrap().add_item(ItemType::Plate, 20);
    w.logistic_network_unlocked = false;
    let before = w.save_to_string();
    assert!(w.build_belt_route(r, BuildMode::Cost).is_err());
    assert_eq!(w.save_to_string(), before);
}
#[test]
fn blocker_at_every_position_preserves_existing_belt_contents_and_all_resources() {
    let r = route((40, 40), (43, 40), false);
    for x in 40..=43 {
        let mut w = World::new();
        w.backpack.add(ItemType::Plate, 10);
        let id = w.spawn_belt(x, 40, Dir::North);
        let b = w.belts.get_mut(id).unwrap();
        b.item = Some(ItemType::Coal);
        b.progress = 0.37;
        let before = w.save_to_string();
        assert!(w.build_belt_route(r, BuildMode::Cost).is_err());
        assert_eq!(w.save_to_string(), before);
    }
    let mut w = World::new();
    w.spawn_smelter(42, 40, Dir::East, 1.25);
    let before = w.save_to_string();
    assert!(w.build_belt_route(r, BuildMode::Sandbox).is_err());
    assert_eq!(w.save_to_string(), before);
}
fn add_prop(w: &mut World, x: i32, y: i32, kind: PropKind) {
    let (coord, lx, ly) = split_cell_coord(x, y);
    w.chunks
        .entry(coord)
        .or_insert_with(|| ChunkData::new_empty(coord, biome_at_chunk(w.planet_seed, coord)))
        .props
        .push(SurfaceProp {
            lx: lx as u8,
            ly: ly as u8,
            kind,
            variant: 0,
        });
}
#[test]
fn protected_pod_and_hard_props_reject_before_clearing_earlier_flora() {
    for kind in [PropKind::MineralBoulder, PropKind::OrbitalWreck] {
        let mut w = World::new();
        w.backpack.add(ItemType::Plate, 10);
        add_prop(&mut w, 40, 40, PropKind::XenoTree);
        add_prop(&mut w, 43, 40, kind);
        let before = w.save_to_string();
        assert!(w
            .build_belt_route(route((40, 40), (43, 40), false), BuildMode::Cost)
            .is_err());
        assert_eq!(w.save_to_string(), before);
    }
    let mut w = World::new();
    let before = w.save_to_string();
    assert!(w
        .build_belt_route(
            route(
                (EV07_MIN_X - 1, EV07_MIN_Y),
                (EV07_MIN_X, EV07_MIN_Y),
                false
            ),
            BuildMode::Sandbox
        )
        .is_err());
    assert_eq!(w.save_to_string(), before);
}
#[test]
fn batch_matches_canonical_single_placement_including_flora_loot_and_sandbox() {
    for mode in [BuildMode::Cost, BuildMode::Sandbox] {
        let mut batch = World::new();
        batch.backpack.add(ItemType::Plate, 8);
        for (x, k) in [
            (40, PropKind::XenoTree),
            (41, PropKind::BioShrub),
            (42, PropKind::RockOutcrop),
        ] {
            add_prop(&mut batch, x, 40, k);
        }
        let mut single = World::new();
        single.backpack.add(ItemType::Plate, 8);
        // Synthetic raw props are not serialized (saves persist procedural deltas).
        // Seed both worlds identically instead of roundtripping an impossible fixture.
        for (x, k) in [
            (40, PropKind::XenoTree),
            (41, PropKind::BioShrub),
            (42, PropKind::RockOutcrop),
        ] {
            add_prop(&mut single, x, 40, k);
        }
        let r = route((40, 40), (43, 40), false);
        for (x, y, dir) in r.cells().unwrap() {
            single
                .build_structure(BuildKind::Belt, x, y, dir, mode)
                .unwrap();
        }
        batch.build_belt_route(r, mode).unwrap();
        assert_eq!(batch.save_to_string(), single.save_to_string());
        assert_eq!(
            batch.backpack.get(ItemType::Plate),
            if mode == BuildMode::Cost { 4 } else { 8 }
        );
    }
}
#[test]
fn competing_routes_cannot_partially_spend_shared_resources() {
    let mut w = World::new();
    w.backpack.add(ItemType::Plate, 6);
    w.build_belt_route(route((40, 40), (43, 40), false), BuildMode::Cost)
        .unwrap();
    let before = w.save_to_string();
    assert!(w
        .build_belt_route(route((40, 42), (43, 42), true), BuildMode::Cost)
        .is_err());
    assert_eq!(w.save_to_string(), before);
    assert!(w
        .build_belt_route(route((0, 0), (64, 0), true), BuildMode::Sandbox)
        .is_err());
    assert_eq!(w.save_to_string(), before);
}
