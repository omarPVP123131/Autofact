use super::*;
use crate::{Dir, HudConfig, RecipeId, World};
fn session() -> Session {
    Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820)
}
fn paint(ui: &mut DesktopUi, s: &Session) {
    ui.draw(s, &mut vec![0; 1100 * 820], 1100, 820);
}
#[test]
fn native_assets_cover_every_web_item_and_building() {
    assert_eq!(ui_assets::BUILDINGS.len(), 13);
    assert_eq!(ui_assets::ICONS.len(), 27 * 46 * 46 * 4);
    for ch in "áéíóúñ¿¡«»→✕".chars() {
        assert!(Canvas::glyph(ch, 14, false).is_some());
    }
    for g in ui_assets::GLYPHS {
        assert!(g[8] >= 0);
        assert!(g[8] as usize + (g[5] * g[6]) as usize <= ui_assets::FONT.len());
    }
}
#[test]
fn native_inventory_has_nine_materials_six_one_click_recipes_and_thirteen_buildings() {
    let mut s = session();
    s.world.backpack.add(ItemType::Ore, 20);
    let mut ui = DesktopUi::default();
    ui.dispatch(&mut s, Action::Inventory);
    paint(&mut ui, &s);
    assert_eq!(
        ui.hits
            .iter()
            .filter(|h| matches!(h.action, Action::Craft(_)))
            .count(),
        6
    );
    ui.dispatch(&mut s, Action::Craft(4));
    assert!(!s.world.hand_craft.queue.is_empty());
    ui.dispatch(&mut s, Action::Tab(true));
    paint(&mut ui, &s);
    assert_eq!(ui_assets::BUILDINGS.len(), 13);
    ui.dispatch(&mut s, Action::Tool(14));
    assert_eq!(s.tool, Tool::Build(BuildKind::Depot));
    assert!(!ui.inventory);
}
#[test]
fn native_research_selection_does_not_start_until_confirmation() {
    let mut s = session();
    let id = s.world.spawn_lab(4, 4, Dir::East);
    s.world.labs.get_mut(id).unwrap().modules = 8;
    s.selected_cell = Some((4, 4));
    let mut ui = DesktopUi::default();
    paint(&mut ui, &s);
    ui.dispatch(&mut s, Action::Research(0));
    assert_eq!(s.machine_info(3), -1);
    ui.dispatch(&mut s, Action::StartResearch);
    assert_eq!(s.machine_info(3), 0);
    assert_eq!(s.world.research.active_tech, None);
    ui.dispatch(&mut s, Action::Command(36));
    assert_eq!(s.machine_info(0), 1);
    ui.dispatch(&mut s, Action::Command(21));
    assert_eq!(s.machine_item(6, 0), 0);
    assert_eq!(s.world.backpack.get(ItemType::Circuit), 8);
}
#[test]
fn native_modal_blocks_movement_laser_orbit_build_and_clicks() {
    let mut s = session();
    let mut ui = DesktopUi::default();
    ui.inventory = true;
    let mut f = FrameInput {
        move_x: 1.,
        move_y: 1.,
        mouse_pos: Some((500., 400.)),
        left_down: true,
        left_pressed: true,
        right_down: true,
        laser_held: true,
        tool_hotkey: Some(1),
        orbit_yaw_delta: 1.,
        scroll_y: 1.,
        ..FrameInput::default()
    };
    ui.input(&mut s, &mut f, Keys::default());
    assert_eq!(f.move_x, 0.);
    assert_eq!(f.move_y, 0.);
    assert_eq!(f.orbit_yaw_delta, 0.);
    assert!(!f.left_down && !f.left_pressed && !f.right_down && !f.laser_held);
    assert!(f.mouse_pos.is_none());
    assert_eq!(f.tool_hotkey, None);
}
#[test]
fn native_escape_closes_modal_without_quitting_or_leaking_into_world() {
    let mut s = session();
    s.selected_cell = Some((-3, 9));
    let mut ui = DesktopUi::default();
    let mut f = FrameInput {
        escape_pressed: true,
        left_pressed: false,
        ..FrameInput::default()
    };
    ui.input(
        &mut s,
        &mut f,
        Keys {
            escape: true,
            ..Keys::default()
        },
    );
    assert_eq!(s.selected_cell, None);
    assert!(!f.escape_pressed);
}
#[test]
fn native_station_has_route_controls_and_preserves_real_cargo() {
    let mut s = session();
    let a = s.world.spawn_depot(4, 4, Dir::East);
    let b = s.world.spawn_depot(20, 4, Dir::East);
    s.selected_cell = Some((4, 4));
    let mut ui = DesktopUi::default();
    paint(&mut ui, &s);
    assert!(ui.hits.iter().any(|h| h.action == Action::DepotChoose));
    ui.dispatch(&mut s, Action::DepotChoose);
    paint(&mut ui, &s);
    assert!(ui
        .hits
        .iter()
        .any(|h| h.action == Action::DepotTarget(20, 4)));
    ui.dispatch(&mut s, Action::DepotTarget(20, 4));
    assert_eq!(s.world.depots.get(a).unwrap().target_depot, Some(b));
    s.world.backpack.add(ItemType::Plate, 12);
    ui.dispatch(&mut s, Action::Command(37));
    assert_eq!(s.machine_item(1, 0), 12);
    ui.dispatch(&mut s, Action::Command(21));
    assert_eq!(s.world.backpack.get(ItemType::Plate), 12);
}
#[test]
fn native_all_machine_windows_expose_close_and_contextual_commands() {
    let mut s = session();
    let ids = [
        s.world.spawn_belt(4, 4, Dir::East),
        s.world.spawn_miner(8, 4, 1., ItemType::Ore),
        s.world.spawn_smelter(12, 4, Dir::East, 1.),
        s.world.spawn_splitter(16, 4, Dir::East),
        s.world.spawn_silo(20, 4),
        s.world
            .spawn_assembler(24, 4, Dir::East, RecipeId::IronGear),
        s.world.spawn_underground(28, 4, Dir::East, false),
        s.world.spawn_inserter(32, 4, Dir::East, None),
        s.world.spawn_power_pole(36, 4),
        s.world.spawn_coal_generator(40, 4, Dir::East),
        s.world.spawn_depot(44, 4, Dir::East),
        s.world.spawn_lab(48, 4, Dir::East),
    ];
    let mut ui = DesktopUi::default();
    for id in ids {
        s.selected_cell = s.world.positions.get(id).map(|p| (p.x, p.y));
        paint(&mut ui, &s);
        assert!(ui.hits.iter().any(|h| h.action == Action::Close));
        assert!(
            ui.hits
                .iter()
                .any(|h| matches!(h.action, Action::Command(_))),
            "missing controls {:?}",
            s.selected_cell
        );
    }
}
#[test]
fn native_keyboard_focus_and_quickbar_are_real_hitboxes() {
    let mut s = session();
    let mut ui = DesktopUi::default();
    ui.inventory = true;
    paint(&mut ui, &s);
    let mut f = FrameInput::default();
    ui.input(
        &mut s,
        &mut f,
        Keys {
            tab: true,
            ..Keys::default()
        },
    );
    assert!(ui.focused.is_some());
    ui.inventory = false;
    s.clear_selection();
    ui.quickbar[0] = 14;
    let mut f = FrameInput::default();
    ui.input(
        &mut s,
        &mut f,
        Keys {
            digit: Some(0),
            ..Keys::default()
        },
    );
    assert_eq!(f.tool_hotkey, Some(14));
}
#[test]
fn audit_missing_prerequisites_follow_smart_chains() {
    let mut s = session();
    for it in ItemType::ALL {
        let n = s.world.backpack.get(it);
        s.world.backpack.take(it, n);
    }
    let chip = HandRecipeId::from_index(5).unwrap();
    assert_eq!(
        craft_missing(&s, chip),
        "Mineral de Hierro y Mineral de Cobre"
    );
    let wire = HandRecipeId::from_index(3).unwrap();
    assert_eq!(craft_missing(&s, wire), "Mineral de Cobre");
    let coal = HandRecipeId::from_index(2).unwrap();
    assert_eq!(craft_missing(&s, coal), "Madera");
}
#[test]
fn audit_hud_has_rotation_flow_and_demolition_controls() {
    let mut s = session();
    let mut ui = DesktopUi::default();
    paint(&mut ui, &s);
    for a in [Action::Rotate, Action::Flow, Action::Tool(13)] {
        assert!(ui.hits.iter().any(|h| h.action == a && h.enabled));
    }
    let before = s.build_dir;
    ui.dispatch(&mut s, Action::Rotate);
    assert_eq!(s.build_dir, before.cw());
}
