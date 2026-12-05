use super::*;
use crate::{BuildMode, Dir, HudConfig, World};
fn setup(guest: bool) -> (DesktopUi, Session) {
    let mut s = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
    for x in 40..43 {
        s.world.spawn_belt(x, 40, Dir::East);
    }
    s.build_mode = BuildMode::Cost;
    s.tool = Tool::Demolish;
    s.lan_client = guest;
    if guest {
        s.remote_engineer = Some([0.; 4]);
        s.lan_topology = 99;
    }
    s.pan_to_cell(41., 40., 1100, 820);
    let mut ui = DesktopUi::default();
    ui.prepare_ui_viewport(1100, 820);
    ui.dispatch(&mut s, Action::BeltRemovalMode);
    (ui, s)
}
fn point(s: &Session, x: i32) -> (f32, f32) {
    s.cam.world_to_screen(
        (x as f32 + 0.5) * crate::CELL as f32,
        40.5 * crate::CELL as f32,
    )
}
fn frame(ui: &mut DesktopUi, s: &mut Session, x: i32, down: bool, pressed: bool, keys: Keys) {
    let mut f = FrameInput {
        mouse_pos: Some(point(s, x)),
        left_down: down,
        left_pressed: pressed,
        ..Default::default()
    };
    ui.input(s, &mut f, keys);
    assert!(!f.left_down && !f.left_pressed && f.mouse_pos.is_none());
}
#[test]
fn local_removal_opt_in_preview_release_and_exact_refund() {
    let (mut ui, mut s) = setup(false);
    let before = s.world.save_to_string();
    frame(&mut ui, &mut s, 40, true, true, Keys::default());
    frame(&mut ui, &mut s, 42, true, false, Keys::default());
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(
        ui.construction
            .route
            .as_ref()
            .unwrap()
            .removal
            .as_ref()
            .unwrap()
            .observed
            .len(),
        3
    );
    frame(&mut ui, &mut s, 42, false, false, Keys::default());
    assert_eq!(s.world.belts.iter().count(), 0);
    assert_eq!(s.world.backpack.get(ItemType::Plate), 3);
    assert_eq!(ui.receipt.title, "TRAMO RETIRADO");
    assert!(ui.suppress_pointer);
}
#[test]
fn guest_release_one_intent_no_predicted_demolition_or_refund() {
    let (mut ui, mut s) = setup(true);
    let before = s.world.save_to_string();
    frame(&mut ui, &mut s, 40, true, true, Keys::default());
    frame(&mut ui, &mut s, 42, true, false, Keys::default());
    frame(&mut ui, &mut s, 42, false, false, Keys::default());
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(s.lan_commands.len(), 1);
    let autofact_net::Command::BeltRemoval(r) = s.lan_commands[0] else {
        panic!()
    };
    assert_eq!(r.revision, 99);
    assert_eq!(&r.expected[..3], &[2; 3]);
    assert_eq!(ui.receipt.title, "RETIRADA ENVIADA");
}
#[test]
fn loaded_changed_replaced_and_queue_full_reject_without_single_demolition_leak() {
    for case in 0..6 {
        let (mut ui, mut s) = setup(case >= 3);
        frame(&mut ui, &mut s, 40, true, true, Keys::default());
        frame(&mut ui, &mut s, 42, true, false, Keys::default());
        let id = s.world.belt_at(42, 40).unwrap();
        match case {
            0 => s.world.belts.get_mut(id).unwrap().item = Some(ItemType::Plate),
            1 => s.world.belts.get_mut(id).unwrap().dir = Dir::West,
            2 => {
                s.world.despawn(id);
                s.world.spawn_belt(42, 40, Dir::East);
            }
            3 => s.lan_topology = 100,
            4 => {
                s.lan_commands = vec![autofact_net::Command::ClaimCargo; 8];
            }
            _ => {
                s.build_mode = BuildMode::Sandbox;
            }
        }
        let before = s.world.save_to_string();
        let count = s.lan_commands.len();
        frame(&mut ui, &mut s, 42, false, false, Keys::default());
        assert_eq!(s.world.save_to_string(), before, "case {case}");
        assert_eq!(s.lan_commands.len(), count);
        assert!(ui.construction.route.is_none());
    }
}
#[test]
fn removal_cancellation_escape_focus_ui_resize_tool_and_disconnect() {
    for case in 0..7 {
        let (mut ui, mut s) = setup(true);
        frame(&mut ui, &mut s, 40, true, true, Keys::default());
        let before = s.world.save_to_string();
        match case {
            0 => frame(
                &mut ui,
                &mut s,
                42,
                false,
                false,
                Keys {
                    escape: true,
                    ..Default::default()
                },
            ),
            1 => ui.cancel_native_gestures(&mut s),
            2 => {
                ui.system = true;
                frame(&mut ui, &mut s, 42, true, false, Keys::default());
            }
            3 => {
                ui.physical_viewport = (800, 600);
                frame(&mut ui, &mut s, 42, true, false, Keys::default());
            }
            4 => {
                s.tool = Tool::Build(BuildKind::Belt);
                frame(&mut ui, &mut s, 42, false, false, Keys::default());
            }
            5 => {
                s.lan_client = false;
                frame(&mut ui, &mut s, 42, false, false, Keys::default());
            }
            _ => {
                s.remote_engineer = None;
                frame(&mut ui, &mut s, 42, false, false, Keys::default());
            }
        }
        assert!(ui.construction.route.is_none(), "case {case}");
        assert!(s.lan_commands.is_empty());
        assert_eq!(s.world.save_to_string(), before);
    }
}
#[test]
fn removal_card_exposes_opt_in_and_order_without_changing_legacy_default() {
    let (mut ui, mut s) = setup(false);
    ui.dispatch(&mut s, Action::BeltRemovalMode);
    assert!(!ui.construction.removal_mode);
    assert!(!ui.construction.route_mode);
    let mut pixels = vec![0; 1100 * 820];
    let mut c = Canvas::new(&mut pixels, 1100, 820);
    ui.construction_feedback(&s, &mut c, 15, 700, 400);
    assert!(ui.hits.iter().any(|h| h.action == Action::BeltRemovalMode));
    ui.dispatch(&mut s, Action::BeltRemovalMode);
    ui.construction_feedback(&s, &mut c, 15, 700, 400);
    assert!(ui.hits.iter().any(|h| h.action == Action::BeltRouteOrder));
}

#[test]
fn real_card_click_reaches_button_above_inert_card_hit() {
    let (mut ui, mut s) = setup(false);
    ui.dispatch(&mut s, Action::BeltRemovalMode);
    let mut pixels = vec![0; 1100 * 820];
    let mut c = Canvas::new(&mut pixels, 1100, 820);
    ui.construction_feedback(&s, &mut c, 15, 700, 834);
    let h = ui
        .hits
        .iter()
        .find(|h| h.action == Action::BeltRemovalMode)
        .unwrap();
    let mut f = FrameInput {
        mouse_pos: Some((
            (h.rect.x + h.rect.w / 2) as f32,
            (h.rect.y + h.rect.h / 2) as f32,
        )),
        left_down: true,
        left_pressed: true,
        ..Default::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert!(ui.construction.removal_mode);
    assert!(!f.left_pressed);
    assert!(ui.construction.route.is_none());
}
