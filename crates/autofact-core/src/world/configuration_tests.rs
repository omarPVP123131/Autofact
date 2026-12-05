use super::*;

#[test]
fn filter_paste_copies_direction_preserving_held_items_progress_and_backpack() {
    let mut w = World::new();
    let a = w.spawn_inserter(30, 30, Dir::East, Some(ItemType::CopperOre));
    let b = w.spawn_inserter(32, 30, Dir::West, None);
    w.disabled_entities.insert(a);
    let m = w.inserters.get_mut(b).unwrap();
    m.held = Some(ItemType::Plate);
    m.swing = 0.37;
    m.speed = 1.3;
    let mut preserved = *m;
    let bag = format!("{:?}", w.backpack);
    let desired = w.machine_configuration(a).unwrap();
    let expected = w.machine_configuration(b).unwrap();
    assert_eq!(
        w.apply_machine_configuration(b, expected, desired),
        Ok(true)
    );
    preserved.filter = Some(ItemType::CopperOre);
    preserved.dir = Dir::East;
    assert_eq!(*w.inserters.get(b).unwrap(), preserved);
    assert_eq!(format!("{:?}", w.backpack), bag);
    assert_eq!(w.machine_configuration(a), Ok(desired));
    assert_eq!(w.machine_configuration(b), Ok(desired));
    let state = w.save_to_string();
    assert_eq!(
        w.apply_machine_configuration(b, expected, desired),
        Err(ConfigurationError::Stale)
    );
    assert_eq!(
        w.apply_machine_configuration(b, desired, desired),
        Ok(false)
    );
    assert_eq!(w.save_to_string(), state);
}
#[test]
fn splitter_filter_preserves_buffer_and_round_robin() {
    let mut w = World::new();
    let id = w.spawn_splitter(30, 30, Dir::South);
    let m = w.splitters.get_mut(id).unwrap();
    m.buffer = Some(ItemType::Coal);
    m.rr_index = 1;
    let mut preserved = *m;
    let expected = w.machine_configuration(id).unwrap();
    let desired = MachineConfiguration::Splitter {
        filter: Some(ItemType::Plate),
        enabled: true,
        direction: Dir::South,
    };
    assert_eq!(
        w.apply_machine_configuration(id, expected, desired),
        Ok(true)
    );
    preserved.filter_left = Some(ItemType::Plate);
    assert_eq!(*w.splitters.get(id).unwrap(), preserved);
}
#[test]
fn assembler_every_occupied_field_rejects_whole_operation_without_refund() {
    for field in 0..5 {
        let mut w = World::new();
        let id = w.spawn_assembler(30, 30, Dir::North, RecipeId::CopperWire);
        let m = w.assemblers.get_mut(id).unwrap();
        match field {
            0 => m.in_a = 1,
            1 => m.in_b = 1,
            2 => m.in_c = 1,
            3 => m.out_count = 1,
            _ => m.timer = 0.2,
        }
        let expected = w.machine_configuration(id).unwrap();
        let desired = MachineConfiguration::Assembler {
            recipe: RecipeId::IronGear,
            enabled: false,
            direction: Dir::North,
        };
        let before = w.save_to_string();
        assert_eq!(
            w.apply_machine_configuration(id, expected, desired),
            Err(ConfigurationError::Busy)
        );
        assert_eq!(w.save_to_string(), before);
        // Same recipe may pause without touching a running/occupied lot.
        let desired = MachineConfiguration::Assembler {
            recipe: RecipeId::CopperWire,
            enabled: false,
            direction: Dir::North,
        };
        let preserved = *w.assemblers.get(id).unwrap();
        assert_eq!(
            w.apply_machine_configuration(id, expected, desired),
            Ok(true)
        );
        assert_eq!(*w.assemblers.get(id).unwrap(), preserved);
    }
}
#[test]
fn smelter_every_occupied_field_rejects_whole_operation_without_refund() {
    for field in 0..3 {
        let mut w = World::new();
        let id = w.spawn_smelter(30, 30, Dir::North, 1.25);
        let m = w.smelters.get_mut(id).unwrap();
        m.active_ore = Some(ItemType::CopperOre);
        match field {
            0 => m.input_ore = 1,
            1 => m.output_plates = 1,
            _ => m.timer = 0.2,
        }
        let expected = w.machine_configuration(id).unwrap();
        let desired = MachineConfiguration::Smelter {
            mode: SmelterMode::Iron,
            enabled: false,
            direction: Dir::North,
        };
        let before = w.save_to_string();
        assert_eq!(
            w.apply_machine_configuration(id, expected, desired),
            Err(ConfigurationError::Busy)
        );
        assert_eq!(w.save_to_string(), before);
        let preserved = *w.smelters.get(id).unwrap();
        let desired = MachineConfiguration::Smelter {
            mode: SmelterMode::Auto,
            enabled: false,
            direction: Dir::North,
        };
        assert_eq!(
            w.apply_machine_configuration(id, expected, desired),
            Ok(true)
        );
        assert_eq!(*w.smelters.get(id).unwrap(), preserved);
    }
}
#[test]
fn empty_recipe_mode_paste_roundtrips_existing_save_format() {
    let mut w = World::new();
    let a = w.spawn_assembler_tier(30, 30, 2, Dir::West, RecipeId::CopperWire);
    let b = w.spawn_smelter(40, 30, Dir::South, 2.5);
    for (id, desired) in [
        (
            a,
            MachineConfiguration::Assembler {
                recipe: RecipeId::TelemetryModule,
                enabled: false,
                direction: Dir::North,
            },
        ),
        (
            b,
            MachineConfiguration::Smelter {
                mode: SmelterMode::Copper,
                enabled: false,
                direction: Dir::North,
            },
        ),
    ] {
        let expected = w.machine_configuration(id).unwrap();
        assert_eq!(
            w.apply_machine_configuration(id, expected, desired),
            Ok(true)
        );
    }
    assert_eq!(w.assemblers.get(a).unwrap().tier, 2);
    assert_eq!(w.assemblers.get(a).unwrap().dir, Dir::North);
    assert_eq!(w.smelters.get(b).unwrap().craft_time, 2.5);
    let mut restored = World::new();
    restored.load_from_str(&w.save_to_string()).unwrap();
    for (x, y, id) in [(30, 30, a), (40, 30, b)] {
        assert_eq!(
            restored.machine_configuration(restored.entity_at(x, y).unwrap()),
            w.machine_configuration(id)
        );
    }
}
#[test]
fn wrong_kind_unsupported_missing_stale_and_invalid_tier_never_mutate() {
    let mut w = World::new();
    let id = w.spawn_assembler(30, 30, Dir::North, RecipeId::CopperWire);
    let expected = w.machine_configuration(id).unwrap();
    let wrong = MachineConfiguration::Smelter {
        mode: SmelterMode::Copper,
        enabled: false,
        direction: Dir::North,
    };
    let before = w.save_to_string();
    assert_eq!(
        w.apply_machine_configuration(id, expected, wrong),
        Err(ConfigurationError::Incompatible)
    );
    assert_eq!(w.save_to_string(), before);
    // Recipes currently all require Mk.1; defensively reject a malformed lower tier.
    w.assemblers.get_mut(id).unwrap().tier = 0;
    let before = w.save_to_string();
    assert_eq!(
        w.apply_machine_configuration(id, expected, expected),
        Err(ConfigurationError::Tier)
    );
    assert_eq!(w.save_to_string(), before);
    let belt = w.spawn_belt(35, 30, Dir::North);
    assert_eq!(
        w.machine_configuration(belt),
        Err(ConfigurationError::Unsupported)
    );
    w.demolish_at(30, 30, BuildMode::Sandbox);
    assert_eq!(
        w.apply_machine_configuration(id, expected, expected),
        Err(ConfigurationError::Missing)
    );
}
