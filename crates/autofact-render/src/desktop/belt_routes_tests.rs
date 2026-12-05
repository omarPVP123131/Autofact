//! Guest uses the same real gesture/input boundary as local planned construction.
use super::*;
use crate::{BuildMode, Dir, HudConfig, World};
fn setup() -> (DesktopUi, Session) {
    let mut s = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
    s.lan_client = true;
    s.remote_engineer = Some([0.; 4]);
    s.tool = Tool::Build(BuildKind::Belt);
    s.pan_to_cell(41., 40., 1100, 820);
    let mut ui = DesktopUi::default();
    ui.prepare_ui_viewport(1100, 820);
    ui.dispatch(&mut s, Action::BeltRouteMode);
    (ui, s)
}
fn point(s: &Session, x: i32, y: i32) -> (f32, f32) {
    s.cam.world_to_screen(
        (x as f32 + 0.5) * crate::CELL as f32,
        (y as f32 + 0.5) * crate::CELL as f32,
    )
}
fn start(ui: &mut DesktopUi, s: &mut Session) {
    let mut f = FrameInput {
        left_down: true,
        left_pressed: true,
        mouse_pos: Some(point(s, 40, 40)),
        ..Default::default()
    };
    assert!(ui.input(s, &mut f, Keys::default()));
    assert!(ui.construction.route.is_some());
    assert!(!f.left_down && !f.left_pressed);
}
#[test]
fn guest_drag_preview_is_read_only_and_release_queues_exactly_one_bounded_intent() {
    let (mut ui, mut s) = setup();
    let before = s.world.save_to_string();
    start(&mut ui, &mut s);
    for shift in [false, true, true] {
        let mut f = FrameInput {
            left_down: true,
            mouse_pos: Some(point(&s, 43, 42)),
            ..Default::default()
        };
        assert!(ui.input(
            &mut s,
            &mut f,
            Keys {
                shift,
                ..Default::default()
            }
        ));
        assert!(!f.left_down);
        assert_eq!(s.world.save_to_string(), before);
        assert!(s.lan_commands.is_empty());
    }
    let mut f = FrameInput {
        mouse_pos: Some(point(&s, 43, 42)),
        ..Default::default()
    };
    assert!(ui.input(
        &mut s,
        &mut f,
        Keys {
            shift: true,
            ..Default::default()
        }
    ));
    assert!(ui.construction.route.is_none());
    assert_eq!(s.lan_commands.len(), 1);
    assert_eq!(s.world.save_to_string(), before);
    let autofact_net::Command::BeltRoute(r) = s.lan_commands[0] else {
        panic!()
    };
    assert_eq!(
        (r.start, r.end, r.vertical_first, r.costs),
        ((40, 40), (43, 42), true, false)
    );
    assert_eq!(ui.receipt.title, "TRAMO ENVIADO");
    assert!(!f.left_pressed);
}
#[test]
fn guest_cancellations_never_apply_or_enqueue_in_restored_local_world() {
    for case in 0..6 {
        let (mut ui, mut s) = setup();
        let before = s.world.save_to_string();
        start(&mut ui, &mut s);
        let mut f = FrameInput {
            left_down: true,
            mouse_pos: Some(point(&s, 43, 40)),
            ..Default::default()
        };
        match case {
            0 => {
                ui.input(
                    &mut s,
                    &mut f,
                    Keys {
                        escape: true,
                        ..Default::default()
                    },
                );
            }
            1 => {
                ui.cancel_native_gestures(&mut s);
            }
            2 => {
                ui.input_at_viewport(&mut s, &mut f, Keys::default(), 800, 600);
            }
            3 => {
                s.lan_client = false;
                s.remote_engineer = None;
                ui.input(&mut s, &mut f, Keys::default());
            }
            4 => {
                s.build_mode = BuildMode::Cost;
                ui.input(&mut s, &mut f, Keys::default());
            }
            _ => {
                s.remote_engineer = None;
                ui.input(&mut s, &mut f, Keys::default());
            }
        }
        assert!(ui.construction.route.is_none(), "case {case}");
        assert!(s.lan_commands.is_empty());
        assert_eq!(s.world.save_to_string(), before);
    }
}
#[test]
fn preview_rejection_and_full_queue_never_fall_through_to_single_build() {
    for blocked in [true, false] {
        let (mut ui, mut s) = setup();
        if blocked {
            s.world.spawn_belt(42, 40, Dir::North);
        } else {
            s.lan_commands = vec![autofact_net::Command::ClaimCargo; 8];
        }
        let count = s.lan_commands.len();
        let before = s.world.save_to_string();
        start(&mut ui, &mut s);
        let mut f = FrameInput {
            left_down: true,
            mouse_pos: Some(point(&s, 43, 40)),
            ..Default::default()
        };
        ui.input(&mut s, &mut f, Keys::default());
        f = FrameInput {
            mouse_pos: Some(point(&s, 43, 40)),
            ..Default::default()
        };
        ui.input(&mut s, &mut f, Keys::default());
        assert_eq!(s.lan_commands.len(), count);
        assert_eq!(s.world.save_to_string(), before);
        assert!(!f.left_down && !f.left_pressed && f.mouse_pos.is_none());
    }
}
#[test]
fn guest_cannot_start_a_buffered_route_before_first_snapshot() {
    let (mut ui, mut s) = setup();
    s.remote_engineer = None;
    let mut f = FrameInput {
        left_down: true,
        left_pressed: true,
        mouse_pos: Some(point(&s, 40, 40)),
        ..Default::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert!(ui.construction.route.is_none());
    assert!(s.lan_commands.is_empty());
}
