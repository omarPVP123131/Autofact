use super::configuration::{apply, read, wire_kind};
use super::*;
use autofact_net::{Command, Setting};
fn scene(k: crate::BuildKind) -> Session {
    let mut s = Session::new(crate::World::new(), HudConfig::immersive(), 800, 600);
    s.world.procedural_planet = false;
    s.world.require_veins = false;
    s.world.require_power = false;
    s.world
        .build_structure(k, 10, 10, crate::Dir::East, crate::BuildMode::Sandbox)
        .unwrap();
    s.selected_cell = Some((-3, 9));
    s
}
fn command(s: &Session, k: crate::BuildKind, setting: Setting, value: u8) -> Command {
    Command::Configure {
        kind: wire_kind(k),
        x: 10,
        y: 10,
        setting,
        expected: read(&s.world, 10, 10, setting).unwrap(),
        value,
    }
}
#[test]
fn settings_are_targeted_absolute_and_preserve_host_ui() {
    use crate::BuildKind::*;
    for (k, setting, value) in [
        (Belt, Setting::Direction, 3),
        (Underground, Setting::Direction, 0),
        (Inserter, Setting::Filter, 9),
        (Splitter, Setting::Filter, 7),
        (Smelter, Setting::SmelterMode, 2),
        (Assembler, Setting::Recipe, 1),
        (Underground, Setting::UndergroundExit, 1),
        (Smelter, Setting::Enabled, 0),
        (Depot, Setting::Direction, 2),
    ] {
        let mut s = scene(k);
        let selection = s.selected_cell;
        let player = pose(&s);
        let tool = s.tool;
        let direction = s.build_dir;
        let c = command(&s, k, setting, value);
        assert!(apply(&mut s, c), "{k:?} {setting:?}");
        assert_eq!(read(&s.world, 10, 10, setting), Some(value));
        assert_eq!(s.selected_cell, selection);
        assert_eq!(pose(&s), player);
        assert_eq!(s.tool, tool);
        assert_eq!(s.build_dir, direction);
    }
}
#[test]
fn stale_wrong_kind_and_invalid_setting_leave_world_unchanged() {
    let k = crate::BuildKind::Belt;
    let mut s = scene(k);
    let c = command(&s, k, Setting::Direction, 0);
    assert!(apply(&mut s, c));
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, c)); // stale expected East, actual North
    for c in [
        Command::Configure {
            kind: 7,
            x: 10,
            y: 10,
            setting: Setting::Direction,
            expected: 0,
            value: 2,
        },
        Command::Configure {
            kind: 1,
            x: 10,
            y: 10,
            setting: Setting::Recipe,
            expected: 0,
            value: 1,
        },
        Command::Configure {
            kind: 1,
            x: 10,
            y: 10,
            setting: Setting::Direction,
            expected: 0,
            value: 255,
        },
        Command::Configure {
            kind: 1,
            x: 999,
            y: 10,
            setting: Setting::Direction,
            expected: 0,
            value: 1,
        },
    ] {
        assert!(!apply(&mut s, c));
    }
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn busy_machines_cannot_transfer_or_discard_inventory() {
    for k in [crate::BuildKind::Assembler, crate::BuildKind::Smelter] {
        let mut s = scene(k);
        let id = s.world.entity_at(10, 10).unwrap();
        let setting = if let Some(m) = s.world.assemblers.get_mut(id) {
            m.in_a = 7;
            m.out_count = 3;
            m.timer = 0.2;
            Setting::Recipe
        } else {
            let m = s.world.smelters.get_mut(id).unwrap();
            m.input_ore = 7;
            m.output_plates = 3;
            m.timer = 0.2;
            Setting::SmelterMode
        };
        let before = s.world.save_to_string();
        let c = command(&s, k, setting, 1);
        assert!(!apply(&mut s, c));
        assert_eq!(before, s.world.save_to_string());
    }
}
#[test]
fn recipe_tier_checked_by_authority() {
    let k = crate::BuildKind::Assembler;
    let mut s = scene(k);
    s.world
        .assemblers
        .get_mut(s.world.assembler_at(10, 10).unwrap())
        .unwrap()
        .tier = 0;
    let c = command(&s, k, Setting::Recipe, 2);
    let before = s.world.save_to_string();
    assert!(!apply(&mut s, c));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn queue_requires_first_snapshot_is_bounded_and_never_mutates_replica() {
    let mut s = scene(crate::BuildKind::Belt);
    s.lan_client = true;
    let before = s.world.save_to_string();
    assert!(!super::configuration::queue(
        &mut s,
        (10, 10),
        Setting::Direction,
        0
    ));
    s.remote_engineer = Some([0.; 4]);
    for _ in 0..8 {
        assert!(super::configuration::queue(
            &mut s,
            (10, 10),
            Setting::Direction,
            0
        ));
    }
    assert!(!super::configuration::queue(
        &mut s,
        (10, 10),
        Setting::Direction,
        0
    ));
    assert_eq!(s.lan_commands.len(), 8);
    assert_eq!(s.world.save_to_string(), before);
}

#[test]
fn connecting_guest_cannot_queue_world_clicks_for_later_replay() {
    struct NoDisk;
    impl crate::SaveStorage for NoDisk {
        fn save(&mut self, _: &str) -> Result<(), String> {
            panic!("guest disk")
        }
        fn load(&mut self) -> Result<String, String> {
            panic!("guest disk")
        }
    }
    let mut s = scene(crate::BuildKind::Belt);
    s.lan_client = true;
    s.tool = crate::Tool::Build(crate::BuildKind::Belt);
    let (x, y) = s
        .cam
        .world_to_screen(12.5 * crate::CELL as f32, 12.5 * crate::CELL as f32);
    s.update(
        0.016,
        800,
        600,
        &FrameInput {
            mouse_pos: Some((x, y)),
            left_pressed: true,
            left_down: true,
            ..Default::default()
        },
        &mut NoDisk,
    );
    assert!(s.lan_commands.is_empty());
}
