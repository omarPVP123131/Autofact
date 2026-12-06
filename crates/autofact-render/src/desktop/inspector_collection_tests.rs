use super::*;
use crate::{HudConfig, World};
use autofact_core::RecipeId;
fn setup(kind: u8) -> (DesktopUi, Session) {
    let mut w = World::new();
    w.procedural_planet = false;
    w.require_power = false;
    let _id = match kind {
        0 => {
            let id = w.spawn_smelter(8, 8, Dir::East, 60.);
            let a = w.smelters.get_mut(id).unwrap();
            a.output_plates = 3;
            a.active_ore = Some(ItemType::Ore);
            a.input_ore = 2;
            id
        }
        1 => {
            let id = w.spawn_assembler(8, 8, Dir::East, RecipeId::IronGear);
            let a = w.assemblers.get_mut(id).unwrap();
            a.out_count = 4;
            a.in_a = 2;
            id
        }
        _ => {
            let id = w.spawn_silo(8, 8);
            w.silos.get_mut(id).unwrap().add_item(ItemType::IronGear, 5);
            id
        }
    };
    let mut s = Session::new(w, HudConfig::immersive(), 1100, 820);
    s.canvas_hotbar_enabled = false;
    s.paused = true;
    s.selected_cell = Some((8, 8));
    (DesktopUi::default(), s)
}
fn g(ui: &mut DesktopUi, s: &mut Session) {
    let mut f = FrameInput {
        collect_pressed: true,
        ..FrameInput::default()
    };
    ui.input(s, &mut f, Keys::default());
    assert!(!f.collect_pressed);
}
#[test]
fn g_matches_selected_button_with_no_hitbox_no_sweep_and_no_duplicate_refund() {
    for kind in 0..3 {
        let (mut ui, mut s) = setup(kind);
        let (mut button, mut expected) = setup(kind);
        let other = s.world.spawn_silo(9, 8);
        s.world
            .silos
            .get_mut(other)
            .unwrap()
            .add_item(ItemType::CopperPlate, 7);
        let other = expected.world.spawn_silo(9, 8);
        expected
            .world
            .silos
            .get_mut(other)
            .unwrap()
            .add_item(ItemType::CopperPlate, 7);
        let player = (s.player_x, s.player_y);
        let camera = format!("{:?}", s.cam);
        assert!(ui.hits.is_empty());
        button.dispatch(&mut expected, Action::Command(21));
        g(&mut ui, &mut s);
        assert_eq!(s.world.save_to_string(), expected.world.save_to_string());
        assert_eq!(s.selected_cell, Some((8, 8)));
        assert_eq!((s.player_x, s.player_y), player);
        assert_eq!(format!("{:?}", s.cam), camera);
        assert!(s.paused);
        assert_eq!(s.world.backpack.get(ItemType::CopperPlate), 0);
        let after = s.world.save_to_string();
        g(&mut ui, &mut s);
        assert_eq!(after, s.world.save_to_string());
    }
}
#[test]
fn g_does_not_collect_input_only_or_empty_producers() {
    for kind in 0..2 {
        let (mut ui, mut s) = setup(kind);
        let id = s.selected_entity_id().unwrap();
        if kind == 0 {
            s.world.smelters.get_mut(id).unwrap().output_plates = 0;
        } else {
            s.world.assemblers.get_mut(id).unwrap().out_count = 0;
        }
        assert!(!inspector_collectable(&s));
        let before = s.world.save_to_string();
        g(&mut ui, &mut s);
        assert_eq!(before, s.world.save_to_string());
    }
}
#[test]
fn other_modals_and_transitions_do_not_collect_hidden_selection() {
    for case in 0..14 {
        let (mut ui, mut s) = setup(0);
        let mut keys = Keys::default();
        let mut f = FrameInput {
            collect_pressed: true,
            ..FrameInput::default()
        };
        match case {
            0 => ui.inventory = true,
            1 => ui.settings = true,
            2 => ui.system = true,
            3 => ui.atlas.open = true,
            4 => keys.escape = true,
            5 => keys.inventory = true,
            6 => keys.map = true,
            7 => keys.activate = true,
            8 => f.pipette_pressed = true,
            9 => f.left_pressed = true,
            11 => ui.enable_native_lifecycle(),
            12 => {
                let id = s.world.spawn_lab(20, 20, Dir::East);
                s.world.labs.get_mut(id).unwrap().modules = 3;
                s.selected_cell = Some((20, 20));
            }
            13 => s.selected_cell = Some((-4, 8)),
            _ => {
                ui.inventory = true;
                keys.escape = true;
            }
        }
        let before = s.world.save_to_string();
        ui.input(&mut s, &mut f, keys);
        assert_eq!(before, s.world.save_to_string(), "case{case}");
        assert!(!f.collect_pressed);
    }
}
#[test]
fn g_never_falls_back_to_nearby_sweep_for_stale_selection() {
    let (mut ui, mut s) = setup(2);
    s.selected_cell = Some((100, 100));
    let before = s.world.save_to_string();
    g(&mut ui, &mut s);
    assert_eq!(before, s.world.save_to_string());
}
#[test]
fn guest_g_matches_existing_button_request_without_speculative_world_edit() {
    let (mut ui, mut s) = setup(1);
    let (mut button, mut expected) = setup(1);
    for session in [&mut s, &mut expected] {
        session.lan_client = true;
        session.remote_engineer = Some([0.; 4]);
    }
    let before = s.world.save_to_string();
    button.dispatch(&mut expected, Action::Command(21));
    g(&mut ui, &mut s);
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(s.lan_commands.len(), 1);
    assert_eq!(
        format!("{:?}", s.lan_commands),
        format!("{:?}", expected.lan_commands)
    );
    s.remote_engineer = None;
    s.lan_commands.clear();
    g(&mut ui, &mut s);
    assert!(s.lan_commands.is_empty());
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn g_is_available_when_collect_button_is_scrolled_out_at_supported_scales() {
    for scale in [100, 125, 150] {
        let (mut ui, mut s) = setup(1);
        ui.ui_scale = scale;
        let mut pixels = vec![0; 1100 * 820];
        ui.draw(&s, &mut pixels, 1100, 820);
        g(&mut ui, &mut s);
        assert_eq!(s.world.backpack.get(ItemType::IronGear), 4);
        assert!(s.selected_cell.is_some());
    }
}
