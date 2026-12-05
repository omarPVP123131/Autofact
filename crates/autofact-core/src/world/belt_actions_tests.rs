use super::*;
fn route() -> BeltRoute {
    BeltRoute {
        start: (40, 40),
        end: (42, 40),
        last: Dir::East,
        vertical_first: false,
    }
}
#[test]
fn local_contract_build_remove_and_exact_typed_materials() {
    let mut w = World::new();
    w.backpack.add(ItemType::Plate, 3);
    let result = w
        .execute_belt_action(
            BeltAction::Build {
                route: route(),
                observed_mode: BuildMode::Cost,
            },
            BuildMode::Cost,
        )
        .unwrap();
    assert_eq!(result.count, 3);
    assert_eq!(result.materials[ItemType::Plate.index()], 3);
    assert_eq!(result.materials.iter().sum::<u32>(), 3);
    let mut expected = [0; 64];
    expected[..3].fill(2);
    let revision = w.topology_revision();
    let a = BeltAction::Remove {
        route: route(),
        observed_mode: BuildMode::Cost,
        revision,
        expected,
    };
    assert_eq!(w.execute_belt_action(a, BuildMode::Cost), Ok(result));
    assert_eq!(w.backpack.get(ItemType::Plate), 3);
    let before = w.save_to_string();
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Cost),
        Err(BeltActionError::Changed)
    );
    assert_eq!(w.save_to_string(), before);
}
#[test]
fn structured_failures_do_not_mutate_world_and_sandbox_reports_zero() {
    let mut w = World::new();
    let a = BeltAction::Build {
        route: route(),
        observed_mode: BuildMode::Cost,
    };
    let before = w.save_to_string();
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Sandbox),
        Err(BeltActionError::ModeChanged)
    );
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Cost),
        Err(BeltActionError::Materials {
            item: ItemType::Plate,
            needed: 3,
            available: 0
        })
    );
    assert_eq!(w.save_to_string(), before);
    let id = w.spawn_belt(42, 40, Dir::West);
    let before = w.save_to_string();
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Cost),
        Err(BeltActionError::Occupied { cell: (42, 40) })
    );
    assert_eq!(w.save_to_string(), before);
    w.despawn(id);
    let a = BeltAction::Build {
        route: route(),
        observed_mode: BuildMode::Sandbox,
    };
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Sandbox)
            .unwrap()
            .materials,
        [0; ItemType::COUNT]
    );
}
#[test]
fn removal_error_keeps_loaded_cell_coordinates() {
    let mut w = World::new();
    for x in 40..43 {
        w.spawn_belt(x, 40, Dir::East);
    }
    let id = w.belt_at(42, 40).unwrap();
    w.belts.get_mut(id).unwrap().item = Some(ItemType::Plate);
    let mut expected = [0; 64];
    expected[..3].fill(2);
    let a = BeltAction::Remove {
        route: route(),
        observed_mode: BuildMode::Cost,
        revision: w.topology_revision(),
        expected,
    };
    let before = w.save_to_string();
    assert_eq!(
        w.execute_belt_action(a, BuildMode::Cost),
        Err(BeltActionError::Loaded { cell: (42, 40) })
    );
    assert_eq!(w.save_to_string(), before);
}
