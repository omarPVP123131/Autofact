use super::*;
#[test]
fn startup_exposes_only_lifecycle_hits_and_eats_world_input() {
    assert!(
        Canvas::glyph('A', 22, true).is_some(),
        "Lifecycle heading font must exist"
    );
    let mut ui = DesktopUi::default();
    ui.enable_native_lifecycle();
    let mut s = Session::new(crate::World::demo(), crate::HudConfig::maximal(), 1100, 820);
    let mut pixels = vec![0; 1100 * 820];
    ui.draw(&s, &mut pixels, 1100, 820);
    assert_eq!(ui.hits.len(), 4);
    assert!(ui
        .hits
        .iter()
        .all(|h| matches!(h.action, Action::Lifecycle(_))));
    let before = s.world.save_to_string();
    let mut input = FrameInput {
        left_pressed: true,
        save_pressed: true,
        move_x: 1.,
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut input, Keys::default());
    assert!(!input.save_pressed && !input.left_pressed);
    assert_eq!(s.world.save_to_string(), before);
}
#[test]
fn save_menu_and_load_menu_record_clean_baseline() {
    let mut ui = DesktopUi::default();
    ui.enable_native_lifecycle();
    let path =
        std::env::temp_dir().join(format!("autofact-lifecycle-ui-{}.map", std::process::id()));
    ui.set_save_path(&path);
    let mut s = Session::new(crate::World::demo(), crate::HudConfig::maximal(), 1100, 820);
    ui.dispatch(&mut s, Action::Lifecycle(Choice::Demo));
    ui.dispatch(&mut s, Action::Save);
    assert!(!ui.lifecycle.as_ref().unwrap().dirty(&s));
    s.world.backpack.add(ItemType::Plate, 7);
    assert!(ui.lifecycle.as_ref().unwrap().dirty(&s));
    ui.dispatch(&mut s, Action::Load);
    assert!(!ui.lifecycle.as_ref().unwrap().dirty(&s));
    let _ = std::fs::remove_file(path);
}
