use super::*;
// Native gesture/feedback only. Route geometry and transactions belong to core.
use autofact_core::{BeltRoute, BeltRouteError};
#[derive(Default)]
pub(super) struct ConstructionTools {
    pub(super) route_mode: bool,
    pub(super) removal_mode: bool,
    pub(super) vertical_first: bool,
    pub(super) route: Option<BeltGesture>,
    pub(super) pinned_flow: Option<EntityId>,
    pub(super) configuration_result: String,
}
pub(super) struct BeltGesture {
    pub(super) removal: Option<super::belt_removal::RemovalSelection>,
    pub(super) start: (i32, i32),
    pub(super) end: (i32, i32),
    pub(super) direction: Dir,
    pub(super) vertical_first: bool,
    pub(super) mode: crate::BuildMode,
    pub(super) viewport: (i32, i32),
    pub(super) lan_guest: bool,
}
impl BeltGesture {
    pub(super) fn intent(&self) -> BeltRoute {
        BeltRoute {
            start: self.start,
            end: self.end,
            last: self.direction,
            vertical_first: self.vertical_first,
        }
    }
}
pub(super) struct BeltPlan {
    pub(super) cells: Vec<(i32, i32, Dir)>,
    pub(super) blocked: Vec<((i32, i32), String)>,
    pub(super) cost: String,
    pub(super) error: Option<String>,
}
#[cfg(test)]
pub(super) fn belt_path(
    start: (i32, i32),
    end: (i32, i32),
    last: Dir,
) -> Option<Vec<(i32, i32, Dir)>> {
    belt_path_ordered(start, end, last, false)
}
pub(super) fn belt_path_ordered(
    start: (i32, i32),
    end: (i32, i32),
    last: Dir,
    vertical_first: bool,
) -> Option<Vec<(i32, i32, Dir)>> {
    BeltRoute {
        start,
        end,
        last,
        vertical_first,
    }
    .cells()
    .ok()
}

pub(super) fn belt_plan(s: &Session, g: &BeltGesture) -> BeltPlan {
    if g.removal.is_some() {
        return super::belt_removal::removal_plan(s, g);
    }
    let Some(cells) = belt_path_ordered(g.start, g.end, g.direction, g.vertical_first) else {
        return BeltPlan {
            cells: vec![],
            blocked: vec![],
            cost: "Máximo 64 celdas; acorta el tramo.".into(),
            error: Some("Tramo demasiado largo; no se coloca nada.".into()),
        };
    };
    let mut blocked = vec![];
    for &(x, y, _) in &cells {
        let reason = s
            .world
            .check_rect_free(x, y, autofact_core::Footprint::ONE)
            .err()
            .map(|e| {
                if s.world.belt_at(x, y).is_some() {
                    "Cinta existente; el tramo no reorienta cintas.".into()
                } else {
                    s.format_place_error(e)
                }
            });
        if let Some(reason) = reason {
            blocked.push(((x, y), reason));
        }
    }
    let cost = if g.mode == crate::BuildMode::Sandbox {
        "Sandbox: sin coste".into()
    } else {
        BuildKind::Belt
            .build_costs()
            .iter()
            .map(|c| {
                let total = c.amount * cells.len() as u32;
                let have = s.world.available_for_build(c.item);
                format!("{total} {} (disponible {have})", ITEM_NAMES[c.item.index()])
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let error = s
        .world
        .validate_belt_route(g.intent(), g.mode)
        .err()
        .map(|e| match e {
            BeltRouteError::TooLong => "Tramo demasiado largo; no se coloca nada.".into(),
            BeltRouteError::Blocked { cell, .. } => format!(
                "Bloqueada ({}, {}): {} · {} celdas inválidas. No se coloca nada.",
                cell.0,
                cell.1,
                blocked[0].1,
                blocked.len()
            ),
            BeltRouteError::Materials { .. } => {
                "Materiales insuficientes para TODO el tramo. No se coloca nada.".into()
            }
        });
    BeltPlan {
        cells,
        blocked,
        cost,
        error,
    }
}
impl DesktopUi {
    pub(super) fn construction_notice(
        &mut self,
        s: &mut Session,
        title: &str,
        detail: String,
        success: bool,
    ) {
        if title.starts_with("CONFIGURACIÓN") {
            self.construction.configuration_result = format!("{title}: {detail}");
        }
        s.set_status(detail.clone());
        self.receipt = ActionReceipt {
            title: title.into(),
            detail,
            color: if success { GREEN } else { AMBER },
            remaining: 3.,
            ..ActionReceipt::default()
        };
    }
    pub(super) fn commit_belt_route(&mut self, s: &mut Session, g: &BeltGesture) {
        if g.removal.is_some() {
            self.commit_belt_removal(s, g);
            return;
        }
        let plan = belt_plan(s, g);
        if let Some(error) = plan.error {
            self.construction_notice(s, "TRAMO NO COLOCADO", error, false);
            return;
        }
        if g.mode != s.build_mode || g.lan_guest != s.lan_client {
            self.construction_notice(
                s,
                "TRAMO NO COLOCADO",
                "Cambió la sesión o el modo; vuelve a revisar el tramo.".into(),
                false,
            );
            return;
        }
        if s.lan_client {
            let ok = matches!(
                s.submit_belt_action(autofact_core::BeltAction::Build {
                    route: g.intent(),
                    observed_mode: g.mode
                }),
                crate::session::belt_actions::Submission::Queued
            );
            let detail = if ok {
                format!("Solicitud de {} cintas enviada; el anfitrión revisa el tramo completo antes de colocarlo.",plan.cells.len())
            } else {
                s.status.clone()
            };
            self.construction_notice(
                s,
                if ok {
                    "TRAMO ENVIADO"
                } else {
                    "TRAMO NO ENVIADO"
                },
                detail,
                ok,
            );
            return;
        }
        if let crate::session::belt_actions::Submission::Finished(Err(e)) =
            s.submit_belt_action(autofact_core::BeltAction::Build {
                route: g.intent(),
                observed_mode: g.mode,
            })
        {
            self.construction_notice(
                s,
                "TRAMO NO COLOCADO",
                format!("No se aplicó el tramo: {e:?}"),
                false,
            );
            return;
        }
        for &(x, y, _) in &plan.cells {
            s.emit_build_fx(x, y, autofact_core::Footprint::ONE, false);
        }
        s.emit_sfx(1);
        self.construction_notice(
            s,
            "TRAMO COLOCADO",
            format!(
                "{} cintas · {} · último extremo {}",
                plan.cells.len(),
                plan.cost,
                cardinal(g.direction)
            ),
            true,
        );
    }
    pub(super) fn construction_gesture(
        &mut self,
        s: &mut Session,
        input: &mut FrameInput,
        keys: Keys,
    ) -> bool {
        if s.lan_client && s.remote_engineer.is_none() {
            self.construction.route = None;
            return false;
        }
        if let Some(mut g) = self.construction.route.take() {
            g.vertical_first = self.construction.vertical_first ^ keys.shift;
            let over_ui = self
                .hover
                .is_none_or(|(x, y)| self.hits.iter().any(|h| h.rect.contains(x, y)));
            let cancel = g.lan_guest != s.lan_client
                || keys.escape
                || keys.inventory
                || keys.map
                || input.right_down
                || input.save_pressed
                || input.load_pressed
                || input.toggle_mode_pressed
                || input.tool_hotkey.is_some()
                || keys.digit.is_some()
                || input.new_starter_pressed
                || input.toggle_first_person_pressed
                || input
                    .mouse_pos
                    .is_some_and(|(x, y)| s.cam.ground_hit(x, y).is_none())
                || self.modal(s)
                || self.system
                || if g.removal.is_some() {
                    s.tool != Tool::Demolish
                } else {
                    !matches!(s.tool, Tool::Build(BuildKind::Belt))
                }
                || s.build_mode != g.mode
                || self.physical_viewport != g.viewport
                || over_ui;
            if cancel {
                self.construction_notice(s,"TRAMO CANCELADO","Sin cambios. El gesto cruzó UI o se canceló; suelta el ratón para empezar otro.".into(),false);
                self.suppress_pointer = true;
            } else {
                if let Some((x, y)) = input.mouse_pos {
                    g.end = s.cam.screen_to_cell(x, y, crate::CELL as f32);
                }
                g.observe_removal(s);
                if input.left_down {
                    self.construction.route = Some(g);
                } else {
                    self.commit_belt_route(s, &g);
                    self.suppress_pointer = true;
                }
            }
            // The buffered gesture never enters Session's legacy immediate drag.
            input.left_down = false;
            input.left_pressed = false;
            input.right_down = false;
            input.mouse_pos = None;
            input.laser_held = false;
            input.scroll_y = 0.;
            input.orbit_yaw_delta = 0.;
            input.orbit_pitch_delta = 0.;
            input.move_x = 0.;
            input.move_y = 0.;
            return true;
        }
        if ((self.construction.route_mode && matches!(s.tool, Tool::Build(BuildKind::Belt)))
            || (self.construction.removal_mode && s.tool == Tool::Demolish))
            && !self.suppress_pointer
            && !self.modal(s)
            && !self.system
            && input.left_pressed
            && !input.right_down
        {
            let over = self
                .hover
                .is_none_or(|(x, y)| self.hits.iter().any(|h| h.rect.contains(x, y)));
            if !over {
                if let Some((wx, wy)) = input.mouse_pos.and_then(|(x, y)| s.cam.ground_hit(x, y)) {
                    let cell = (
                        (wx / crate::CELL as f32).floor() as i32,
                        (wy / crate::CELL as f32).floor() as i32,
                    );
                    let mut gesture = BeltGesture {
                        start: cell,
                        end: cell,
                        direction: s.build_dir,
                        vertical_first: self.construction.vertical_first ^ keys.shift,
                        mode: s.build_mode,
                        viewport: self.physical_viewport,
                        lan_guest: s.lan_client,
                        removal: (s.tool == Tool::Demolish).then(|| {
                            super::belt_removal::RemovalSelection {
                                revision: super::belt_removal::revision(s),
                                observed: vec![],
                            }
                        }),
                    };
                    gesture.observe_removal(s);
                    self.construction.route = Some(gesture);
                    input.left_down = false;
                    input.left_pressed = false;
                    input.mouse_pos = None;
                    return true;
                }
            }
        }
        false
    }
    pub(super) fn draw_belt_route(&self, s: &Session, c: &mut Canvas) {
        let Some(g) = self.construction.route.as_ref() else {
            return;
        };
        let p = belt_plan(s, g);
        for &(x, y, d) in &p.cells {
            let color = if p.blocked.iter().any(|b| b.0 == (x, y)) {
                0xffff8070
            } else if p.error.is_some() {
                AMBER
            } else {
                GREEN
            };
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)].map(|(x, y)| {
                self.ui_project(
                    s,
                    x as f32 * crate::CELL as f32,
                    y as f32 * crate::CELL as f32,
                )
            });
            for i in 0..4 {
                let (a, b) = (corners[i], corners[(i + 1) % 4]);
                if [a.0, a.1, b.0, b.1]
                    .iter()
                    .all(|v| v.is_finite() && v.abs() < 20000.)
                {
                    c.line(a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, color);
                }
            }
            let (px, py) = self.ui_project(
                s,
                (x as f32 + 0.5) * crate::CELL as f32,
                (y as f32 + 0.5) * crate::CELL as f32,
            );
            if px.is_finite()
                && py.is_finite()
                && px >= 0.
                && py >= 0.
                && px < self.viewport.0 as f32
                && py < self.viewport.1 as f32
            {
                let label = if g.removal.is_some() {
                    "X".into()
                } else if (x, y) == g.end {
                    format!("FIN {}", cardinal(d))
                } else {
                    cardinal(d).into()
                };
                c.text(&label, px as i32 - 4, py as i32 + 4, 11, true, color);
            }
        }
    }
}
#[cfg(test)]
mod construction_tests {
    use super::*;
    use crate::{BuildMode, HudConfig, RecipeId};
    fn setup() -> (DesktopUi, Session) {
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        s.world.require_power = false;
        (DesktopUi::default(), s)
    }
    fn gesture(start: (i32, i32), end: (i32, i32), mode: BuildMode) -> BeltGesture {
        BeltGesture {
            start,
            end,
            direction: Dir::East,
            vertical_first: false,
            mode,
            viewport: (1100, 820),
            lan_guest: false,
            removal: None,
        }
    }
    #[test]
    fn first_person_invalid_ground_never_starts_or_commits_a_buffered_route() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        s.enable_3d_camera(1100, 820);
        s.toggle_first_person(1100, 820);
        u.construction.route_mode = true;
        u.hover = Some((550.0, 300.0));
        let before = s.world.save_to_string();
        let mut f = FrameInput {
            left_pressed: true,
            left_down: true,
            mouse_pos: Some((550.0, 300.0)),
            ..Default::default()
        };
        assert!(!u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert!(u.construction.route.is_none());
        u.construction.route = Some(gesture((40, 40), (43, 40), s.build_mode));
        f.left_down = false;
        f.left_pressed = false;
        assert!(u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert!(u.construction.route.is_none());
        assert_eq!(s.world.save_to_string(), before);
    }
    #[test]
    fn camera_toggle_cancels_a_buffered_route_without_partial_build() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.hover = Some((550.0, 500.0));
        u.construction.route = Some(gesture((40, 40), (43, 40), s.build_mode));
        let before = s.world.save_to_string();
        let mut f = FrameInput {
            toggle_first_person_pressed: true,
            mouse_pos: Some((550.0, 500.0)),
            ..Default::default()
        };
        assert!(u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert!(u.construction.route.is_none());
        assert_eq!(s.world.save_to_string(), before);
    }
    #[test]
    fn bounded_elbow_all_quadrants_and_next_cell_directions() {
        for x in [-4, 0, 4] {
            for y in [-3, 0, 3] {
                let p = belt_path((0, 0), (x, y), Dir::West).unwrap();
                assert_eq!(p.len(), (x.abs() + y.abs() + 1) as usize);
                assert_eq!(p.last().unwrap().2, Dir::West);
                for pair in p.windows(2) {
                    let (d0, d1) = pair[0].2.delta();
                    assert_eq!((pair[0].0 + d0, pair[0].1 + d1), (pair[1].0, pair[1].1));
                }
            }
        }
        assert!(belt_path((i32::MIN, 0), (i32::MAX, 0), Dir::East).is_none());
        assert_eq!(belt_path((0, 0), (63, 0), Dir::East).unwrap().len(), 64);
        assert!(belt_path((0, 0), (64, 0), Dir::East).is_none());
    }
    #[test]
    fn aggregate_budget_rejects_whole_route_even_when_each_cell_affordable() {
        let (mut u, mut s) = setup();
        s.world.backpack.add(ItemType::Plate, 2);
        let g = gesture((40, 40), (43, 40), BuildMode::Cost);
        let before = s.world.save_to_string();
        let plan = belt_plan(&s, &g);
        assert!(plan.blocked.is_empty());
        assert!(plan.error.is_some());
        u.commit_belt_route(&mut s, &g);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn occupied_route_is_non_destructive_and_existing_belt_never_rotated() {
        let (mut u, mut s) = setup();
        let id = s.world.spawn_belt(42, 40, Dir::North);
        let before = s.world.save_to_string();
        u.commit_belt_route(&mut s, &gesture((40, 40), (43, 40), BuildMode::Sandbox));
        assert_eq!(before, s.world.save_to_string());
        assert_eq!(s.world.belts.get(id).unwrap().dir, Dir::North);
    }
    #[test]
    fn paid_route_commits_exact_cost_and_geometry_through_core_commands() {
        let (mut u, mut s) = setup();
        s.world.backpack.add(ItemType::Plate, 8);
        let g = gesture((40, 40), (42, 42), BuildMode::Cost);
        s.build_mode = BuildMode::Cost;
        u.commit_belt_route(&mut s, &g);
        assert_eq!(s.world.backpack.get(ItemType::Plate), 3);
        assert_eq!(s.world.belts.iter().count(), 5);
        for (x, y, d) in belt_path(g.start, g.end, g.direction).unwrap() {
            let id = s.world.belt_at(x, y).unwrap();
            assert_eq!(s.world.belts.get(id).unwrap().dir, d);
        }
        assert_eq!(u.receipt.title, "TRAMO COLOCADO");
    }
    #[test]
    fn overlong_route_never_truncates_or_commits() {
        let (mut u, mut s) = setup();
        let before = s.world.save_to_string();
        u.commit_belt_route(&mut s, &gesture((40, 40), (1000, 40), BuildMode::Sandbox));
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn entering_ui_cancels_gesture_until_physical_release() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.construction.route_mode = true;
        u.construction.route = Some(gesture((40, 40), (41, 40), BuildMode::Sandbox));
        u.hover = Some((10., 10.));
        u.hits.push(Hit {
            rect: Rect::new(0, 0, 30, 30),
            action: Action::System,
            enabled: true,
            label: "UI".into(),
        });
        let before = s.world.save_to_string();
        let mut f = FrameInput {
            left_down: true,
            left_pressed: false,
            mouse_pos: Some((10., 10.)),
            ..Default::default()
        };
        assert!(u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert!(u.construction.route.is_none());
        assert!(u.suppress_pointer);
        assert!(!f.left_down);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn release_commits_but_escape_never_commits() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.hover = Some((500., 400.));
        u.construction.route = Some(gesture((40, 40), (40, 40), BuildMode::Sandbox));
        let before = s.world.save_to_string();
        let mut f = FrameInput::default();
        assert!(u.construction_gesture(
            &mut s,
            &mut f,
            Keys {
                escape: true,
                ..Default::default()
            }
        ));
        assert_eq!(before, s.world.save_to_string());
        u.construction.route = Some(gesture((40, 40), (41, 40), BuildMode::Sandbox));
        assert!(u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert_eq!(s.world.belts.iter().count(), 2);
    }
    #[test]
    fn copying_and_pasting_empty_assembler_preserves_source_tier_and_bags_and_copies_enabled() {
        let (mut u, mut s) = setup();
        let src = s
            .world
            .spawn_assembler(40, 40, Dir::South, RecipeId::IronGear);
        let dst = s
            .world
            .spawn_assembler(45, 40, Dir::East, RecipeId::CopperWire);
        s.world.assemblers.get_mut(src).unwrap().in_a = 2;
        s.world.disabled_entities.insert(dst);
        s.selected_cell = Some((40, 40));
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, false);
        assert_eq!(before, s.world.save_to_string());
        s.selected_cell = Some((45, 40));
        let bag = format!("{:?}", s.world.backpack);
        u.configuration_action(&mut s, true);
        let a = s.world.assemblers.get(dst).unwrap();
        assert_eq!(a.recipe, RecipeId::IronGear);
        assert_eq!(a.dir, Dir::South);
        assert_eq!(a.tier, 1);
        assert!(!s.world.disabled_entities.contains(&dst));
        assert_eq!(format!("{:?}", s.world.backpack), bag);
        assert_eq!(s.world.assemblers.get(src).unwrap().in_a, 2);
    }
    #[test]
    fn different_recipe_on_loaded_target_is_rejected_without_refunding() {
        let (mut u, mut s) = setup();
        let dst = s
            .world
            .spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        s.world.assemblers.get_mut(dst).unwrap().in_a = 1;
        s.selected_cell = Some((40, 40));
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Assembler {
            recipe: RecipeId::IronGear,
            direction: Dir::West,
            enabled: true,
        });
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
        assert_eq!(u.receipt.title, "CONFIGURACIÓN NO APLICADA");
    }
    #[test]
    fn same_recipe_can_rotate_loaded_machine_without_transferring_inventory() {
        let (mut u, mut s) = setup();
        let dst = s
            .world
            .spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        let a = s.world.assemblers.get_mut(dst).unwrap();
        a.in_a = 3;
        a.out_count = 2;
        a.timer = 0.25;
        s.selected_cell = Some((40, 40));
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Assembler {
            recipe: RecipeId::CopperWire,
            direction: Dir::North,
            enabled: true,
        });
        u.configuration_action(&mut s, true);
        let a = s.world.assemblers.get(dst).unwrap();
        assert_eq!((a.in_a, a.out_count), (3, 2));
        assert_eq!(a.timer, 0.25);
        assert_eq!(a.dir, Dir::North);
    }
    #[test]
    fn smelter_mode_copy_rejects_active_metal_and_incompatible_types() {
        let (mut u, mut s) = setup();
        let dst = s.world.spawn_smelter(40, 40, Dir::East, 1.);
        s.world.smelters.get_mut(dst).unwrap().output_plates = 1;
        s.selected_cell = Some((40, 40));
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Smelter {
            mode: autofact_core::SmelterMode::Copper,
            direction: Dir::North,
            enabled: true,
        });
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
        s.world.smelters.get_mut(dst).unwrap().output_plates = 0;
        u.configuration_action(&mut s, true);
        assert_eq!(
            s.world.smelters.get(dst).unwrap().mode,
            autofact_core::SmelterMode::Copper
        );
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Assembler {
            recipe: RecipeId::IronGear,
            direction: Dir::West,
            enabled: true,
        });
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn pinned_connections_survive_pointer_moving_and_clear_on_escape() {
        let (mut u, mut s) = setup();
        let id = s.world.spawn_smelter(40, 40, Dir::East, 1.);
        s.selected_cell = Some((40, 40));
        let before = s.world.save_to_string();
        let player = (s.player_x, s.player_y);
        u.dispatch(&mut s, Action::ShowConnections);
        s.hover_cell = None;
        assert_eq!(u.construction.pinned_flow, Some(id));
        assert!(u.visible_flow(&s).is_some());
        u.input(
            &mut s,
            &mut FrameInput::default(),
            Keys {
                escape: true,
                ..Default::default()
            },
        );
        assert!(u.construction.pinned_flow.is_none());
        assert_eq!(before, s.world.save_to_string());
        assert_eq!(player, (s.player_x, s.player_y));
    }
    #[test]
    fn resizing_cancels_even_a_valid_held_route_without_partial_commit() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        let mut g = gesture((40, 40), (43, 40), s.build_mode);
        g.viewport = (1600, 1200);
        u.physical_viewport = (800, 600);
        u.hover = Some((500., 400.));
        u.construction.route = Some(g);
        let before = s.world.save_to_string();
        let mut f = FrameInput {
            left_down: true,
            ..Default::default()
        };
        assert!(u.construction_gesture(&mut s, &mut f, Keys::default()));
        assert!(u.construction.route.is_none() && u.suppress_pointer && !f.left_down);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn below_recipe_minimum_rejection_and_successful_configuration_serializes() {
        let (mut u, mut s) = setup();
        let id = s
            .world
            .spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        // All current recipes allow tier 1; use a synthetic tier 0 to exercise the lower-bound guard.
        s.world.assemblers.get_mut(id).unwrap().tier = 0;
        s.selected_cell = Some((40, 40));
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Assembler {
            recipe: RecipeId::TelemetryModule,
            direction: Dir::North,
            enabled: true,
        });
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
        assert!(u.receipt.detail.contains("nivel"));
        s.world.assemblers.get_mut(id).unwrap().tier = 1;
        s.machine_clipboard = Some(autofact_core::MachineConfiguration::Assembler {
            recipe: RecipeId::IronGear,
            direction: Dir::South,
            enabled: true,
        });
        u.configuration_action(&mut s, true);
        assert_eq!(s.world.assemblers.get(id).unwrap().dir, Dir::South);
        let saved = s.world.save_to_string();
        let mut restored = World::new();
        restored.load_from_str(&saved).unwrap();
        assert_eq!(saved, restored.save_to_string());
    }
    #[test]
    fn ordered_elbows_keep_endpoints_and_every_link_in_all_quadrants() {
        for vertical in [false, true] {
            for x in [-3, 0, 3] {
                for y in [-2, 0, 2] {
                    let p = belt_path_ordered((0, 0), (x, y), Dir::South, vertical).unwrap();
                    assert_eq!(p.len(), (x.abs() + y.abs() + 1) as usize);
                    assert_eq!(p.last(), Some(&(x, y, Dir::South)));
                    if x != 0 && y != 0 {
                        assert!(p
                            .iter()
                            .any(|&(a, b, _)| (a, b) == if vertical { (0, y) } else { (x, 0) }));
                    }
                    for pair in p.windows(2) {
                        let (dx, dy) = pair[0].2.delta();
                        assert_eq!((pair[0].0 + dx, pair[0].1 + dy), (pair[1].0, pair[1].1));
                    }
                }
            }
        }
        assert!(belt_path_ordered((i32::MIN, 0), (i32::MAX, 0), Dir::East, true).is_none());
    }
    #[test]
    fn order_preference_is_read_only_and_survives_mode_toggle() {
        let (mut u, mut s) = setup();
        let before = s.world.save_to_string();
        u.dispatch(&mut s, Action::BeltRouteOrder);
        assert!(u.construction.vertical_first);
        u.dispatch(&mut s, Action::BeltRouteMode);
        u.dispatch(&mut s, Action::BeltRouteMode);
        assert!(u.construction.vertical_first);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn holding_shift_temporarily_inverts_preference_without_building() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.hover = Some((500., 400.));
        u.construction.route = Some(gesture((40, 40), (43, 42), s.build_mode));
        let before = s.world.save_to_string();
        for shift in [false, true, true, false] {
            let mut f = FrameInput {
                left_down: true,
                ..Default::default()
            };
            assert!(u.construction_gesture(
                &mut s,
                &mut f,
                Keys {
                    shift,
                    ..Default::default()
                }
            ));
            assert_eq!(u.construction.route.as_ref().unwrap().vertical_first, shift);
            assert!(!u.construction.vertical_first);
            assert_eq!(before, s.world.save_to_string());
        }
    }
    #[test]
    fn alternate_elbow_avoids_an_obstacle_without_automatic_routing() {
        let (_, mut s) = setup();
        s.world.spawn_power_pole(42, 40);
        let mut g = gesture((40, 40), (43, 42), BuildMode::Sandbox);
        assert!(belt_plan(&s, &g).error.is_some());
        g.vertical_first = true;
        assert!(belt_plan(&s, &g).error.is_none());
        s.world.spawn_power_pole(40, 41);
        assert!(belt_plan(&s, &g).error.is_some());
    }
    #[test]
    fn both_ordered_commits_charge_same_cost_and_preserve_geometry_on_load() {
        for vertical in [false, true] {
            let (mut u, mut s) = setup();
            s.build_mode = BuildMode::Cost;
            s.world.backpack.add(ItemType::Plate, 8);
            let mut g = gesture((40, 40), (43, 42), s.build_mode);
            g.vertical_first = vertical;
            u.commit_belt_route(&mut s, &g);
            assert_eq!(s.world.backpack.get(ItemType::Plate), 2);
            let saved = s.world.save_to_string();
            let mut restored = World::new();
            restored.load_from_str(&saved).unwrap();
            for (x, y, d) in belt_path_ordered(g.start, g.end, g.direction, vertical).unwrap() {
                let id = restored.belt_at(x, y).unwrap();
                assert_eq!(restored.belts.get(id).unwrap().dir, d);
            }
            assert_eq!(saved, restored.save_to_string());
        }
    }
    #[test]
    fn new_order_control_is_inside_owned_card_at_minimum_width() {
        let (mut u, mut s) = setup();
        s.tool = Tool::Build(BuildKind::Belt);
        u.construction.route_mode = true;
        let mut pixels = vec![0; 1100 * 820];
        let mut c = Canvas::new(&mut pixels, 1100, 820);
        u.construction_feedback(&s, &mut c, 15, 700, 400);
        let h = u
            .hits
            .iter()
            .find(|h| h.action == Action::BeltRouteOrder)
            .unwrap();
        assert!(
            h.enabled && h.rect.x >= 15 && h.rect.x + h.rect.w <= 415 && h.rect.y + h.rect.h <= 670
        );
    }
}
