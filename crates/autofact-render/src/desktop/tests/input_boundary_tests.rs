use super::*;
use crate::{HudConfig, World};

fn setup() -> (DesktopUi, Session) {
    let mut w = World::new();
    w.procedural_planet = false;
    w.require_power = false;
    let id = w.spawn_smelter(8, 8, Dir::East, 60.);
    w.smelters.get_mut(id).unwrap().output_plates = 3;
    let mut s = Session::new(w, HudConfig::immersive(), 1100, 820);
    s.canvas_hotbar_enabled = false;
    s.paused = true;
    (DesktopUi::default(), s)
}
fn shortcuts() -> FrameInput {
    FrameInput {
        toggle_first_person_pressed: true,
        rotate_pressed: true,
        collect_pressed: true,
        reset_fuse_pressed: true,
        center_cam_pressed: true,
        reset_zoom_pressed: true,
        cycle_hud_pressed: true,
        toggle_night_pressed: true,
        toggle_pause_pressed: true,
        tech_tree_pressed: true,
        toggle_flow_overlay_pressed: true,
        ..FrameInput::default()
    }
}
fn assert_no_world_shortcuts(f: &FrameInput) {
    assert!(!f.toggle_first_person_pressed);
    assert!(
        !f.rotate_pressed,
        "rotation leaks into the selected machine"
    );
    assert!(
        !f.collect_pressed,
        "collection leaks into the selected machine"
    );
    assert!(!f.reset_fuse_pressed);
    assert!(!f.center_cam_pressed && !f.reset_zoom_pressed);
    assert!(!f.cycle_hud_pressed && !f.toggle_night_pressed);
    assert!(!f.toggle_pause_pressed && !f.toggle_flow_overlay_pressed && !f.tech_tree_pressed);
}
#[test]
fn every_modal_and_system_menu_own_world_shortcuts() {
    for kind in 0..5 {
        let (mut ui, mut s) = setup();
        match kind {
            0 => ui.inventory = true,
            1 => ui.settings = true,
            2 => s.selected_cell = Some((8, 8)),
            3 => ui.system = true,
            _ => ui.atlas.open = true,
        }
        let mut f = shortcuts();
        ui.input(&mut s, &mut f, Keys::default());
        assert_no_world_shortcuts(&f);
    }
}
#[test]
fn closing_modal_does_not_leak_other_keys_in_the_same_frame() {
    let (mut ui, mut s) = setup();
    ui.inventory = true;
    let mut f = shortcuts();
    f.escape_pressed = true;
    f.move_x = 1.;
    ui.input(
        &mut s,
        &mut f,
        Keys {
            escape: true,
            ..Keys::default()
        },
    );
    assert!(!ui.inventory);
    assert_no_world_shortcuts(&f);
    assert_eq!(f.move_x, 0.);
}
#[test]
fn masked_shortcuts_do_not_rotate_or_pause_simulation() {
    let (mut ui, mut s) = setup();
    s.selected_cell = Some((8, 8));
    let before = s.world.save_to_string();
    let mut f = shortcuts();
    f.collect_pressed = false; // G now explicitly routes the selected inspector button.
    ui.input(&mut s, &mut f, Keys::default());
    struct Unused;
    impl SaveStorage for Unused {
        fn save(&mut self, _: &str) -> Result<(), String> {
            panic!("unexpected save")
        }
        fn load(&mut self) -> Result<String, String> {
            panic!("unexpected load")
        }
    }
    ui.update_native(&mut s, 0., 1100, 820, &f, &mut Unused);
    assert_eq!(s.world.save_to_string(), before);
    assert!(s.paused);
}

#[test]
fn save_load_remain_available_except_in_text_entry_or_lifecycle_routing() {
    let (mut ui, mut s) = setup();
    ui.inventory = true;
    let mut f = shortcuts();
    f.save_pressed = true;
    f.load_pressed = true;
    ui.input(&mut s, &mut f, Keys::default());
    assert!(f.save_pressed && f.load_pressed);
    assert_no_world_shortcuts(&f);
    ui.atlas.open = true;
    ui.atlas.editing = true;
    let mut f = FrameInput {
        save_pressed: true,
        load_pressed: true,
        ..shortcuts()
    };
    ui.input(
        &mut s,
        &mut f,
        Keys {
            text: ['r'; 32],
            text_len: 1,
            inventory: true,
            ..Keys::default()
        },
    );
    assert_eq!(ui.atlas.name, "r");
    assert!(ui.atlas.editing);
    assert!(!f.save_pressed && !f.load_pressed);
    assert_no_world_shortcuts(&f);
}
#[test]
fn world_shortcuts_and_research_ui_toggle_still_work_when_appropriate() {
    let (mut ui, mut s) = setup();
    let mut f = shortcuts();
    f.tech_tree_pressed = false;
    ui.input(&mut s, &mut f, Keys::default());
    assert!(
        f.rotate_pressed && f.collect_pressed && f.center_cam_pressed && f.toggle_pause_pressed
    );
    for expected in [true, false] {
        let mut f = FrameInput {
            tech_tree_pressed: true,
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut f, Keys::default());
        assert_eq!(is_research(&s), expected);
        assert!(!f.tech_tree_pressed);
    }
}
#[test]
fn middle_gesture_started_in_ui_is_owned_through_close_and_release() {
    let (mut ui, mut s) = setup();
    ui.inventory = true;
    for closing in [false, true, false] {
        let mut f = FrameInput {
            mouse_pos: Some((600., 400.)),
            orbit_yaw_delta: 0.5,
            ..FrameInput::default()
        };
        assert!(ui.input(
            &mut s,
            &mut f,
            Keys {
                orbit_drag: true,
                escape: closing,
                ..Keys::default()
            }
        ));
        assert_eq!(f.orbit_yaw_delta, 0.);
    }
    assert!(!ui.inventory);
    let mut released = FrameInput {
        pipette_pressed: true,
        mouse_pos: Some((600., 400.)),
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut released, Keys::default());
    assert!(
        !released.pipette_pressed,
        "release is not a fresh middle click"
    );
    let mut fresh = FrameInput {
        orbit_yaw_delta: 0.5,
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut fresh, Keys::default());
    assert_eq!(fresh.orbit_yaw_delta, 0.5, "a new world gesture must work");
}
#[test]
fn resize_discards_old_click_and_keyboard_focus_then_uses_new_geometry() {
    for scale in UI_SCALES {
        let (mut ui, mut s) = setup();
        ui.ui_scale = scale;
        ui.draw(&s, &mut vec![0; 1100 * 820], 1100, 820);
        let idx = ui
            .hits
            .iter()
            .position(|h| h.action == Action::Inventory)
            .unwrap();
        ui.focused = Some(idx);
        let old = ui.physical_rect(ui.hits[idx].rect);
        let mut f = FrameInput {
            left_down: true,
            left_pressed: true,
            mouse_pos: Some(((old.x + 2) as f32, (old.y + 2) as f32)),
            ..FrameInput::default()
        };
        ui.input_at_viewport(
            &mut s,
            &mut f,
            Keys {
                activate: true,
                ..Keys::default()
            },
            800,
            600,
        );
        assert!(
            !ui.inventory,
            "old geometry/focus must not dispatch after resize"
        );
        assert!(ui.focused.is_none());
        assert!(f.mouse_pos.is_none());
        ui.draw(&s, &mut vec![0; 800 * 600], 800, 600);
        ui.input_at_viewport(
            &mut s,
            &mut FrameInput::default(),
            Keys::default(),
            800,
            600,
        ); // release
        let hit = ui
            .hits
            .iter()
            .find(|h| h.action == Action::Inventory)
            .unwrap();
        let r = ui.physical_rect(hit.rect);
        let mut f = FrameInput {
            left_down: true,
            left_pressed: true,
            mouse_pos: Some(((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32)),
            ..FrameInput::default()
        };
        ui.input_at_viewport(&mut s, &mut f, Keys::default(), 800, 600);
        assert!(ui.inventory, "fresh hit at new scale must work");
    }
}
#[test]
fn interrupted_world_gestures_cannot_demolish_or_pan_on_modal_release() {
    let (mut ui, mut s) = setup();
    s.was_right_down = true;
    s.was_left_down = true;
    s.cam_vx = 100.;
    s.cam_vy = 50.;
    ui.inventory = true;
    let mut f = FrameInput::default();
    ui.input(
        &mut s,
        &mut f,
        Keys {
            escape: true,
            ..Keys::default()
        },
    );
    assert!(!s.was_right_down && !s.was_left_down);
    assert_eq!((s.cam_vx, s.cam_vy), (0., 0.));
    assert!(s.world.smelter_at(8, 8).is_some());
}
#[test]
fn ui_buttons_remain_intentional_commands_while_shortcuts_are_filtered() {
    let (mut ui, mut s) = setup();
    ui.system = true;
    ui.draw(&s, &mut vec![0; 1100 * 820], 1100, 820);
    // Explicit UI actions remain authoritative, rather than locking the whole Session.
    ui.dispatch(&mut s, Action::Pause);
    assert!(!s.paused);
    s.selected_cell = Some((8, 8));
    ui.dispatch(&mut s, Action::Command(21));
    assert_eq!(s.world.backpack.get(ItemType::Plate), 3);
}

#[test]
fn new_game_does_not_bypass_modal_boundary_via_lifecycle_router() {
    let (mut ui, mut s) = setup();
    ui.enable_native_lifecycle();
    ui.lifecycle.as_mut().unwrap().screen = Screen::Playing;
    ui.inventory = true;
    let before = s.world.save_to_string();
    let mut f = FrameInput {
        new_starter_pressed: true,
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert_eq!(ui.lifecycle.as_ref().unwrap().screen, Screen::Playing);
    assert!(ui.lifecycle.as_ref().unwrap().pending_replace.is_none());
    assert!(!f.new_starter_pressed);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn camera_focus_survives_resize_without_factory_mutation() {
    let (mut ui, mut s) = setup();
    s.enable_3d_camera(1100, 820);
    s.cam_follow = false;
    let before = s.world.save_to_string();
    let focus = s.cam.focus_world_px();
    struct Memory;
    impl SaveStorage for Memory {
        fn save(&mut self, _: &str) -> Result<(), String> {
            unreachable!()
        }
        fn load(&mut self) -> Result<String, String> {
            unreachable!()
        }
    }
    for (w, h) in [(800, 600), (1600, 1200), (641, 481), (1100, 820)] {
        let mut f = FrameInput::default();
        s.was_right_down = true;
        assert!(ui.input_at_viewport(&mut s, &mut f, Keys::default(), w, h));
        assert!(!s.was_right_down);
        ui.update_native(&mut s, 0., w, h, &f, &mut Memory);
        let now = s.cam.focus_world_px();
        assert!((now.0 - focus.0).abs() < 0.001 && (now.1 - focus.1).abs() < 0.001);
        assert_eq!(before, s.world.save_to_string());
    }
}

#[test]
fn new_game_shortcut_remains_available_on_start_screen() {
    let (mut ui, mut s) = setup();
    ui.enable_native_lifecycle();
    let mut f = FrameInput {
        new_starter_pressed: true,
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert_eq!(ui.lifecycle.as_ref().unwrap().screen, Screen::Playing);
    assert!(!f.new_starter_pressed);
}

#[test]
fn buffered_route_cancellation_cannot_start_a_new_world_behind_lifecycle() {
    let (mut ui, mut s) = setup();
    ui.enable_native_lifecycle();
    ui.lifecycle.as_mut().unwrap().screen = Screen::Playing;
    s.tool = Tool::Build(BuildKind::Belt);
    ui.construction.route = Some(BeltGesture {
        start: (40, 40),
        end: (42, 40),
        direction: Dir::East,
        vertical_first: false,
        mode: s.build_mode,
        viewport: ui.physical_viewport,
        lan_guest: false,
        removal: None,
    });
    let before = s.world.save_to_string();
    let mut f = FrameInput {
        new_starter_pressed: true,
        left_down: true,
        mouse_pos: Some((500., 400.)),
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert!(ui.construction.route.is_none());
    assert!(!f.new_starter_pressed && !f.left_down);
    assert_eq!(ui.lifecycle.as_ref().unwrap().screen, Screen::Playing);
    assert_eq!(before, s.world.save_to_string());
}

#[test]
fn buffered_route_keeps_its_held_gesture_and_commits_only_on_real_release() {
    let (mut ui, mut s) = setup();
    s.tool = Tool::Build(BuildKind::Belt);
    s.pan_to_cell(41., 40., 1100, 820);
    ui.construction.route = Some(BeltGesture {
        start: (40, 40),
        end: (42, 40),
        direction: Dir::East,
        vertical_first: false,
        mode: s.build_mode,
        viewport: ui.physical_viewport,
        lan_guest: false,
        removal: None,
    });
    let point = s
        .cam
        .world_to_screen(42.5 * crate::CELL as f32, 40.5 * crate::CELL as f32);
    for _ in 0..3 {
        let mut f = FrameInput {
            left_down: true,
            mouse_pos: Some(point),
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut f, Keys::default());
        assert!(ui.construction.route.is_some());
        assert_eq!(s.world.belts.iter().count(), 0);
    }
    let mut f = FrameInput {
        mouse_pos: Some(point),
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert!(ui.construction.route.is_none());
    assert_eq!(s.world.belts.iter().count(), 3);
}

#[test]
fn middle_drag_started_on_hud_does_not_resume_after_leaving_hit_rectangle() {
    let (mut ui, mut s) = setup();
    ui.draw(&s, &mut vec![0; 1100 * 820], 1100, 820);
    let r = ui.physical_rect(
        ui.hits
            .iter()
            .find(|h| h.action == Action::Inventory)
            .unwrap()
            .rect,
    );
    let mut f = FrameInput {
        mouse_pos: Some(((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32)),
        orbit_yaw_delta: 0.3,
        ..FrameInput::default()
    };
    ui.input(
        &mut s,
        &mut f,
        Keys {
            orbit_drag: true,
            ..Keys::default()
        },
    );
    assert_eq!(f.orbit_yaw_delta, 0.);
    let mut f = FrameInput {
        mouse_pos: Some((500., 400.)),
        orbit_yaw_delta: 0.3,
        ..FrameInput::default()
    };
    ui.input(
        &mut s,
        &mut f,
        Keys {
            orbit_drag: true,
            ..Keys::default()
        },
    );
    assert_eq!(
        f.orbit_yaw_delta, 0.,
        "leaving HUD must not transfer a held gesture to world"
    );
}
