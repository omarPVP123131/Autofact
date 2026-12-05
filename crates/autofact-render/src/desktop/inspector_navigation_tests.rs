use super::*;
use crate::{HudConfig, World};
fn setup() -> (DesktopUi, Session) {
    let mut w = World::new();
    w.spawn_assembler(20, 20, Dir::East, autofact_core::RecipeId::CopperWire);
    w.spawn_assembler(30, 20, Dir::South, autofact_core::RecipeId::IronGear);
    w.spawn_assembler(10, 30, Dir::West, autofact_core::RecipeId::CopperWire);
    w.spawn_silo(40, 20);
    let mut s = Session::new(w, HudConfig::immersive(), 1100, 820);
    s.selected_cell = Some((21, 21));
    (DesktopUi::default(), s)
}
#[test]
fn inspector_neighbors_are_same_kind_unique_anchors_in_row_order_with_wraparound() {
    let (mut ui, mut s) = setup();
    let n = neighbors(&s).unwrap();
    assert_eq!(
        (n.index, n.count, n.previous, n.next),
        (0, 3, (10, 30), (30, 20))
    );
    for cell in [(30, 20), (10, 30), (20, 20)] {
        ui.dispatch(&mut s, Action::InspectorNeighbor(true));
        assert_eq!(s.selected_cell, Some(cell));
    }
    ui.dispatch(&mut s, Action::InspectorNeighbor(false));
    assert_eq!(s.selected_cell, Some((10, 30)));
}
#[test]
fn inspector_switch_preserves_factory_clipboard_player_camera_and_pending_commands_even_for_guest()
{
    for guest in [false, true] {
        let (mut ui, mut s) = setup();
        s.copy_machine_configuration();
        s.lan_client = guest;
        let saved = s.world.save_to_string();
        let clip = s.machine_clipboard;
        let camera = format!("{:?}", s.cam);
        let player = (s.player_x, s.player_y);
        let tool = s.tool;
        ui.scroll = 200;
        ui.focused = Some(1);
        ui.depot_choosing = true;
        ui.dispatch(&mut s, Action::InspectorNeighbor(true));
        assert_eq!(s.world.save_to_string(), saved);
        assert_eq!(s.machine_clipboard, clip);
        assert_eq!(format!("{:?}", s.cam), camera);
        assert_eq!((s.player_x, s.player_y), player);
        assert_eq!(s.tool, tool);
        assert!(s.lan_commands.is_empty());
        assert_eq!(ui.scroll, 0);
        assert!(ui.focused.is_none() && !ui.depot_choosing);
        assert_eq!(selected_dir(&s), 1);
    }
}
#[test]
fn inspector_switch_resolves_live_world_not_cached_ids_and_ignores_other_modals() {
    let (mut ui, mut s) = setup();
    let gone = s.world.entity_at(30, 20).unwrap();
    s.world.despawn(gone);
    ui.inspector_neighbor(&mut s, true);
    assert_eq!(s.selected_cell, Some((10, 30)));
    let selected = s.selected_cell;
    ui.inventory = true;
    ui.inspector_neighbor(&mut s, true);
    assert_eq!(s.selected_cell, selected);
    ui.inventory = false;
    let gone = s.selected_entity_id().unwrap();
    s.world.despawn(gone);
    ui.inspector_neighbor(&mut s, true);
    assert_eq!(s.selected_cell, selected);
    assert!(neighbors(&s).is_none());
    s.selected_cell = Some((40, 20));
    let n = neighbors(&s).unwrap();
    assert_eq!(n.count, 1);
    ui.inspector_neighbor(&mut s, true);
    assert_eq!(s.selected_cell, Some((40, 20)));
}
#[test]
fn inspector_navigation_hitboxes_do_not_overlap_controls_or_escape_viewport() {
    let (mut ui, mut s) = setup();
    s.world.spawn_smelter(50, 20, Dir::East, 1.);
    s.world.spawn_smelter(60, 20, Dir::East, 1.);
    let mut shown = 0;
    for (w, h) in [(1100, 820), (800, 600)] {
        for scale in [100, 150, 200] {
            ui.ui_scale = scale;
            for cell in [(20, 20), (40, 20), (50, 20)] {
                s.selected_cell = Some(cell);
                let mut pixels = vec![0; w * h];
                ui.draw(&s, &mut pixels, w, h);
                let nav: Vec<_> = ui
                    .hits
                    .iter()
                    .filter(|h| matches!(h.action, Action::InspectorNeighbor(_)))
                    .collect();
                if cell == (40, 20) {
                    assert!(nav.is_empty());
                    continue;
                }
                for hit in nav {
                    shown += 1;
                    let a = hit.rect;
                    assert!(
                        a.x >= 0
                            && a.y >= 0
                            && a.x + a.w <= ui.viewport.0
                            && a.y + a.h <= ui.viewport.1
                    );
                    for other in &ui.hits {
                        if other.action != hit.action {
                            let b = other.rect;
                            assert!(
                                !(a.x < b.x + b.w
                                    && a.x + a.w > b.x
                                    && a.y < b.y + b.h
                                    && a.y + a.h > b.y),
                                "{:?} overlaps {:?}",
                                hit.action,
                                other.action
                            );
                        }
                    }
                }
            }
        }
    }
    assert!(shown > 0);
}
