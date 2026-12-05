use super::*;
use crate::{HudConfig, World};
fn session() -> Session {
    Session::new(World::new(), HudConfig::immersive(), 1100, 820)
}
#[test]
fn startup_panel_toggle_focus_and_hide_do_not_mutate_or_teleport() {
    let mut s = session();
    s.world.resources.insert((40, 40), ItemType::Ore);
    let mut ui = DesktopUi::default();
    let before = s.world.save_to_string();
    let player = (s.player_x, s.player_y);
    ui.dispatch(&mut s, Action::StartupToggle);
    assert!(ui.startup.expanded);
    let camera = format!("{:?}", s.cam);
    ui.dispatch(&mut s, Action::StartupFocus);
    assert_ne!(format!("{:?}", s.cam), camera);
    assert_eq!((s.player_x, s.player_y), player);
    assert_eq!(s.world.save_to_string(), before);
    let mut pixels = vec![0; 1100 * 820];
    ui.draw(&s, &mut pixels, 1100, 820);
    let focus = ui
        .hits
        .iter()
        .find(|h| h.action == Action::StartupFocus)
        .unwrap()
        .rect;
    let hit = ui
        .hits
        .iter()
        .rev()
        .find(|h| {
            h.rect.contains(
                (focus.x + focus.w / 2) as f32,
                (focus.y + focus.h / 2) as f32,
            )
        })
        .unwrap();
    assert_eq!(hit.action, Action::StartupFocus);
    assert!(hit.enabled);
    ui.dispatch(&mut s, Action::StartupToggle);
    ui.draw(&s, &mut pixels, 1100, 820);
    assert!(!ui.hits.iter().any(|h| h.action == Action::StartupFocus));
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn startup_guest_controls_are_local_and_context_switch_clears_progress() {
    let mut s = session();
    let mut ui = DesktopUi::default();
    ui.observe_startup(&s);
    ui.startup.tracker.done = [true, false, true, false];
    s.lan_client = true;
    ui.observe_startup(&s);
    assert_eq!(ui.startup.tracker.done, [false; 4]);
    assert!(DesktopUi::lan_guest_action_allowed(Action::StartupToggle));
    assert!(DesktopUi::lan_guest_action_allowed(Action::StartupFocus));
    let before = s.world.save_to_string();
    ui.dispatch(&mut s, Action::StartupToggle);
    ui.dispatch(&mut s, Action::StartupFocus);
    assert!(s.lan_commands.is_empty());
    assert_eq!(s.world.save_to_string(), before);
    ui.startup.tracker.done = [true; 4];
    ui.reset_navigation_world();
    assert_eq!(ui.startup.tracker.done, [false; 4]);
}
#[test]
fn startup_no_target_modal_and_small_viewport_have_no_invisible_focus_hit() {
    let mut s = session();
    let mut ui = DesktopUi::default();
    ui.startup.expanded = true;
    let camera = format!("{:?}", s.cam);
    ui.focus_startup(&mut s);
    assert_eq!(format!("{:?}", s.cam), camera);
    for (w, h, modal) in [(800, 600, false), (640, 400, false), (800, 600, true)] {
        ui.inventory = modal;
        let mut pixels = vec![0; w * h];
        let mut canvas = Canvas::new(&mut pixels, w, h);
        ui.hits.clear();
        ui.draw_startup(&s, &mut canvas, w as i32, h as i32);
        assert!(!ui
            .hits
            .iter()
            .any(|hit| hit.action == Action::StartupFocus && hit.enabled));
        if modal {
            assert!(!ui.hits.iter().any(|h| h.action == Action::StartupToggle));
        }
    }
}
