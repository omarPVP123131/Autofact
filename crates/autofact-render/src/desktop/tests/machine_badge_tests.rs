use super::*;
#[test]
fn inspector_distinguishes_global_pause_manual_off_and_ready() {
    let mut w = autofact_core::World::new();
    let id = w.spawn_smelter(8, 8, crate::Dir::East, 60.);
    w.smelters.get_mut(id).unwrap().input_ore = 10;
    let working = machine_badge_color(&w, id, false);
    let global = machine_badge_color(&w, id, true);
    assert_ne!(working, global);
    assert_eq!(
        machine_pause_caption(true),
        Some("Pausa global: no produce")
    );
    assert!(machine_pause_caption(false).is_none());
    w.disabled_entities.insert(id);
    let manual = machine_badge_color(&w, id, true);
    assert_ne!(manual, global);
    assert_ne!(manual, working);
    assert_eq!(manual, machine_badge_color(&w, id, false));
}
