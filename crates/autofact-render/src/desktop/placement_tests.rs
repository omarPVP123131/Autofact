use super::*;
use crate::{HudConfig, World};
fn setup() -> (DesktopUi, Session) {
    let mut s = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
    s.tool = Tool::Build(BuildKind::Smelter);
    s.hover_world = Some((20.25 * crate::CELL as f32, 20.25 * crate::CELL as f32));
    s.pan_to_cell(21., 21., 1100, 820);
    (DesktopUi::default(), s)
}
#[test]
fn placement_short_reasons_use_canonical_counts_not_tutorial_paragraphs() {
    let (_, mut s) = setup();
    s.build_mode = crate::BuildMode::Cost;
    let p = placement_preview::inspect(
        &s.world,
        BuildKind::Smelter,
        (20, 20),
        Dir::East,
        s.build_mode,
    );
    assert_eq!(short_reason(p), "Placas Fe: 0/12");
    s.world.spawn_silo(21, 21);
    let p = placement_preview::inspect(
        &s.world,
        BuildKind::Smelter,
        (20, 20),
        Dir::North,
        s.build_mode,
    );
    assert_eq!(short_reason(p), "Ocupado (21,21)");
    s.world.spawn_belt(25, 25, Dir::East);
    let p =
        placement_preview::inspect(&s.world, BuildKind::Belt, (25, 25), Dir::West, s.build_mode);
    assert_eq!(short_reason(p), "Girar sin coste");
}
#[test]
fn placement_chip_is_readonly_not_a_hit_and_avoids_reserved_hud_rectangles() {
    let (mut ui, mut s) = setup();
    let before = s.world.save_to_string();
    let player = (s.player_x, s.player_y);
    let mut shown = 0;
    for (w, h) in [(1100, 820), (800, 600)] {
        for scale in [100, 150, 200] {
            ui.ui_scale = scale;
            ui.prepare_ui_viewport(w, h);
            s.pan_to_cell(21., 21., w, h);
            for projection in [crate::Projection::TopDown, crate::Projection::Orbit3D] {
                s.cam.projection = projection;
                ui.hits.clear();
                ui.hit(
                    Rect::new(16, 112, 180, 32),
                    Action::Radar,
                    "Existing UI",
                    false,
                );
                let p = placement_preview::inspect(
                    &s.world,
                    BuildKind::Smelter,
                    (20, 20),
                    s.build_dir,
                    s.build_mode,
                );
                let chip = ui.placement_chip(&s, p);
                if let Some(r) = chip {
                    shown += 1;
                    let corners = [(20, 20), (22, 20), (22, 22), (20, 22)].map(|(x, y)| {
                        ui.ui_project(
                            &s,
                            x as f32 * crate::CELL as f32,
                            y as f32 * crate::CELL as f32,
                        )
                    });
                    let left = corners.iter().map(|p| p.0.floor() as i32).min().unwrap();
                    let right = corners.iter().map(|p| p.0.ceil() as i32).max().unwrap();
                    let top = corners.iter().map(|p| p.1.floor() as i32).min().unwrap();
                    let bottom = corners.iter().map(|p| p.1.ceil() as i32).max().unwrap();
                    assert!(!intersects(
                        r,
                        Rect::new(left - 30, top - 30, right - left + 60, bottom - top + 60)
                    ));
                    assert!(!ui.hits.iter().any(|h| intersects(r, h.rect)));
                    let r = ui.physical_rect(r);
                    assert!(r.x >= 0 && r.y >= 0 && r.x + r.w <= w as i32 && r.y + r.h <= h as i32);
                }
                let mut pixels = vec![0; ui.viewport.0 as usize * ui.viewport.1 as usize];
                let mut c =
                    Canvas::new(&mut pixels, ui.viewport.0 as usize, ui.viewport.1 as usize);
                let count = ui.hits.len();
                ui.draw_placement(&s, &mut c, p);
                assert_eq!(ui.hits.len(), count);
            }
        }
    }
    assert!(shown > 0);
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!((s.player_x, s.player_y), player);
}
#[test]
fn placement_preview_hidden_over_ui_modals_and_system_and_identical_on_guest_replica() {
    let (mut ui, mut s) = setup();
    let p = ui.visible_placement(&s).unwrap();
    s.lan_client = true;
    assert_eq!(ui.visible_placement(&s), Some(p));
    assert!(s.lan_commands.is_empty());
    ui.system = true;
    assert!(ui.visible_placement(&s).is_none());
    ui.system = false;
    ui.inventory = true;
    assert!(ui.visible_placement(&s).is_none());
    ui.inventory = false;
    ui.hover = Some((20., 20.));
    ui.hit(Rect::new(0, 0, 50, 50), Action::System, "HUD", true);
    assert!(ui.visible_placement(&s).is_none());
}
