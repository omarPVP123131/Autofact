use super::*;
use crate::HudConfig;
fn fixture(text: &str) -> (DesktopUi, Session) {
    let mut world = crate::World::new();
    world
        .load_from_str(&format!("# Autofact save v11\n{text}"))
        .unwrap();
    (
        DesktopUi::default(),
        Session::new(world, HudConfig::from_preset("immersive"), 1100, 820),
    )
}
fn hit(ui: &mut DesktopUi, s: &mut Session, action: Action) {
    let mut pixels = vec![0; 1100 * 820];
    for _ in 0..20 {
        ui.draw(s, &mut pixels, 1100, 820);
        if let Some(h) = ui
            .hits
            .iter()
            .find(|h| h.action == action && h.enabled)
            .cloned()
        {
            let mut input = FrameInput {
                mouse_pos: Some((
                    h.rect.x as f32 + h.rect.w as f32 / 2.,
                    h.rect.y as f32 + h.rect.h as f32 / 2.,
                )),
                left_down: true,
                left_pressed: true,
                ..FrameInput::default()
            };
            ui.input(s, &mut input, Keys::default());
            return;
        }
        let mut input = FrameInput {
            mouse_pos: Some((150., 600.)),
            scroll_y: -4.,
            ..FrameInput::default()
        };
        ui.input(s, &mut input, Keys::default());
    }
    panic!("Control not reachable: {action:?}");
}
#[test]
fn persisted_batch_cancel_refunds_every_unit_like_web() {
    let (mut ui, mut s) = fixture("BACKPACK 0 0 0 0 0 0 0 0 0\nHAND_CRAFT 0.0000 hand_gear:3\n");
    ui.inventory = true;
    hit(&mut ui, &mut s, Action::Cancel(0));
    assert_eq!(s.world.backpack.get(ItemType::Plate), 6);
    assert!(s.world.hand_craft.queue.is_empty());
    for _ in 0..80 {
        s.world.step(0.05);
    }
    assert_eq!(s.world.backpack.get(ItemType::IronGear), 0);
    let saved = s.world.save_to_string();
    s.world.load_from_str(&saved).unwrap();
    assert_eq!(s.world.backpack.get(ItemType::Plate), 6);
    assert!(s.world.hand_craft.queue.is_empty());
}
#[test]
fn copying_general_machines_retains_inspector_like_web() {
    for record in [
        "BELT 4 4 E plate 0",
        "MINER 4 4 E 1 ore 0",
        "SMELTER2 4 4 E auto ore 1 0 0 0 0",
        "SPLITTER 4 4 E none 0 none",
        "INSERTER 4 4 E none 0 1 none",
        "UNDERGROUND 4 4 E in none 0",
        "ASSEMBLER 4 4 1 E wire 0 0 0 0 0 0",
        "COAL_GEN 4 4 E 0 0 0 0",
    ] {
        let (mut ui, mut s) = fixture(&format!("{record}\n"));
        s.selected_cell = Some((4, 4));
        hit(&mut ui, &mut s, Action::Command(3));
        assert_eq!(s.selected_cell, Some((4, 4)), "{record}");
        assert!(ui.modal(&s), "{record}");
        assert_ne!(s.tool, Tool::Inspect, "{record}");
    }
}
#[test]
fn keyboard_q_closes_inspector_without_changing_button_copy_behavior() {
    for record in [
        "BELT 4 4 E plate 0",
        "SMELTER2 4 4 E auto ore 1 0 0 0 0",
        "LAB 4 4 E 0 0 1",
    ] {
        let (mut ui, mut s) = fixture(&format!("{record}\n"));
        s.selected_cell = Some((4, 4));
        let mut input = FrameInput {
            pipette_pressed: true,
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut input, Keys::default());
        assert!(!ui.modal(&s), "Q must close inspector: {record}");
        assert_eq!(s.selected_cell, None);
        assert_ne!(s.tool, Tool::Inspect);
        assert!(
            !input.pipette_pressed,
            "do not also pipette the world under the modal"
        );
    }
}
#[test]
fn copying_research_lab_still_closes_its_special_modal_like_web() {
    let (mut ui, mut s) = fixture("LAB 4 4 E 0 0 1\n");
    s.selected_cell = Some((4, 4));
    hit(&mut ui, &mut s, Action::Command(3));
    assert_eq!(s.selected_cell, None);
    assert!(!ui.modal(&s));
    assert_eq!(s.tool, Tool::Build(BuildKind::Lab));
}
#[test]
fn smelter_collect_requires_output_not_just_input_like_web() {
    let (mut ui, mut s) = fixture("SMELTER2 4 4 E auto ore 1 0 8 0 0\n");
    s.selected_cell = Some((4, 4));
    let mut pixels = vec![0; 1100 * 820];
    ui.draw(&s, &mut pixels, 1100, 820);
    assert!(!ui.hits.iter().any(|h| h.action == Action::Command(21)));
    let id = s.selected_entity_id().unwrap();
    s.world.smelters.get_mut(id).unwrap().output_plates = 2;
    hit(&mut ui, &mut s, Action::Command(21));
    assert_eq!(s.world.backpack.get(ItemType::Plate), 2);
    ui.draw(&s, &mut pixels, 1100, 820);
    assert!(!ui.hits.iter().any(|h| h.action == Action::Command(21)));
}
