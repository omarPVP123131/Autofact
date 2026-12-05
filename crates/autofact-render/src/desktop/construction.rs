use super::*;
// Alpha.13 native-only construction transactions. Core build/recipe rules unchanged.
pub(super) const MAX_ROUTE: usize = 64;
#[derive(Default)]
pub(super) struct ConstructionTools {
    pub(super) route_mode: bool,
    pub(super) vertical_first: bool,
    pub(super) route: Option<BeltGesture>,
    pub(super) copied: Option<MachineConfiguration>,
    pub(super) pinned_flow: Option<EntityId>,
    pub(super) configuration_result: String,
}
pub(super) struct BeltGesture {
    pub(super) start: (i32, i32),
    pub(super) end: (i32, i32),
    pub(super) direction: Dir,
    pub(super) vertical_first: bool,
    pub(super) mode: crate::BuildMode,
    pub(super) viewport: (i32, i32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum MachineConfiguration {
    Assembler(crate::RecipeId, Dir),
    Smelter(autofact_core::SmelterMode, Dir),
}
impl MachineConfiguration {
    pub(super) fn read(s: &Session) -> Option<Self> {
        let id = s.selected_entity_id()?;
        if let Some(a) = s.world.assemblers.get(id) {
            Some(Self::Assembler(a.recipe, a.dir))
        } else {
            s.world
                .smelters
                .get(id)
                .map(|m| Self::Smelter(m.mode, m.dir))
        }
    }
    pub(super) fn label(self) -> String {
        match self {
            Self::Assembler(r, d) => format!("{} · {}", r.def().short_es, cardinal(d)),
            Self::Smelter(m, d) => format!("{} · {}", m.label_es(), cardinal(d)),
        }
    }
    pub(super) fn direction(self) -> Dir {
        match self {
            Self::Assembler(_, d) | Self::Smelter(_, d) => d,
        }
    }
    pub(super) fn rejection(self, s: &Session) -> Option<&'static str> {
        let Some(id) = s.selected_entity_id() else {
            return Some("Selecciona una máquina.");
        };
        match self {
            Self::Assembler(recipe, _) => {
                let Some(a) = s.world.assemblers.get(id) else {
                    return Some("Solo se pega en otra ensambladora.");
                };
                if a.tier < recipe.def().min_tier {
                    return Some("Nivel de ensambladora insuficiente.");
                }
                if a.recipe != recipe
                    && (a.in_a > 0 || a.in_b > 0 || a.in_c > 0 || a.out_count > 0 || a.timer > 0.)
                {
                    return Some("Vacía la máquina y termina el ciclo antes de cambiar receta; no se transfieren inventarios.");
                }
            }
            Self::Smelter(mode, _) => {
                let Some(m) = s.world.smelters.get(id) else {
                    return Some("Solo se pega en otro horno.");
                };
                if m.mode != mode && (m.input_ore > 0 || m.output_plates > 0 || m.timer > 0.) {
                    return Some("Vacía el horno y termina el ciclo antes de cambiar metal; no se transfieren inventarios.");
                }
            }
        }
        None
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
    let distance = (i64::from(start.0) - i64::from(end.0)).abs()
        + (i64::from(start.1) - i64::from(end.1)).abs()
        + 1;
    if distance > MAX_ROUTE as i64 {
        return None;
    }
    let mut points = vec![start];
    let (mut x, mut y) = start;
    // Order is explicit and independent of mouse sampling. Shift temporarily inverts it.
    for vertical in [vertical_first, !vertical_first] {
        if vertical {
            while y != end.1 {
                y += (end.1 - y).signum();
                points.push((x, y));
            }
        } else {
            while x != end.0 {
                x += (end.0 - x).signum();
                points.push((x, y));
            }
        }
    }
    Some(
        points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| {
                let d = points
                    .get(i + 1)
                    .map(|&(nx, ny)| {
                        if nx > x {
                            Dir::East
                        } else if nx < x {
                            Dir::West
                        } else if ny > y {
                            Dir::South
                        } else {
                            Dir::North
                        }
                    })
                    .unwrap_or(last);
                (x, y, d)
            })
            .collect(),
    )
}
pub(super) fn belt_plan(s: &Session, g: &BeltGesture) -> BeltPlan {
    let Some(cells) = belt_path_ordered(g.start, g.end, g.direction, g.vertical_first) else {
        return BeltPlan {
            cells: vec![],
            blocked: vec![],
            cost: "Máximo 64 celdas; acorta el tramo.".into(),
            error: Some("Tramo demasiado largo; no se coloca nada.".into()),
        };
    };
    let mut blocked = vec![];
    for &(x, y, d) in &cells {
        let reason = if s.world.belt_at(x, y).is_some() {
            Some("Cinta existente; el tramo no reorienta cintas.".into())
        } else {
            s.world
                .can_build(BuildKind::Belt, x, y, d, g.mode)
                .err()
                .map(|e| s.format_place_error(e))
        };
        if let Some(reason) = reason {
            blocked.push(((x, y), reason));
        }
    }
    let mut insufficient = false;
    let cost = if g.mode == crate::BuildMode::Sandbox {
        "Sandbox: sin coste".into()
    } else {
        BuildKind::Belt
            .build_costs()
            .iter()
            .map(|c| {
                let total = c.amount * cells.len() as u32;
                let have = s.world.available_for_build(c.item);
                insufficient |= have < total;
                format!("{total} {} (disponible {have})", ITEM_NAMES[c.item.index()])
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let error = if !blocked.is_empty() {
        Some(format!(
            "Bloqueada ({}, {}): {} · {} celdas inválidas. No se coloca nada.",
            blocked[0].0 .0,
            blocked[0].0 .1,
            blocked[0].1,
            blocked.len()
        ))
    } else if insufficient {
        Some("Materiales insuficientes para TODO el tramo. No se coloca nada.".into())
    } else {
        None
    };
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
        let plan = belt_plan(s, g);
        if let Some(error) = plan.error {
            self.construction_notice(s, "TRAMO NO COLOCADO", error, false);
            return;
        }
        // Full preflight (including aggregate budget) before any synchronous core command.
        // No frames/ticks between cells: terrain and budget cannot race this commit.
        for &(x, y, d) in &plan.cells {
            s.try_place_single(BuildKind::Belt, x, y, d, true);
        }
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
        if s.lan_client {
            self.construction.route = None;
            return false;
        }
        if let Some(mut g) = self.construction.route.take() {
            g.vertical_first = self.construction.vertical_first ^ keys.shift;
            let over_ui = self
                .hover
                .is_none_or(|(x, y)| self.hits.iter().any(|h| h.rect.contains(x, y)));
            let cancel = keys.escape
                || keys.inventory
                || keys.map
                || input.right_down
                || input.save_pressed
                || input.load_pressed
                || input.toggle_mode_pressed
                || input.tool_hotkey.is_some()
                || keys.digit.is_some()
                || input.new_starter_pressed
                || self.modal(s)
                || self.system
                || !matches!(s.tool, Tool::Build(BuildKind::Belt))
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
        if self.construction.route_mode
            && !self.suppress_pointer
            && !self.modal(s)
            && !self.system
            && matches!(s.tool, Tool::Build(BuildKind::Belt))
            && input.left_pressed
            && !input.right_down
        {
            let over = self
                .hover
                .is_none_or(|(x, y)| self.hits.iter().any(|h| h.rect.contains(x, y)));
            if !over {
                if let Some((x, y)) = input.mouse_pos {
                    let cell = s.cam.screen_to_cell(x, y, crate::CELL as f32);
                    self.construction.route = Some(BeltGesture {
                        start: cell,
                        end: cell,
                        direction: s.build_dir,
                        vertical_first: self.construction.vertical_first ^ keys.shift,
                        mode: s.build_mode,
                        viewport: self.physical_viewport,
                    });
                    input.left_down = false;
                    input.left_pressed = false;
                    input.mouse_pos = None;
                    return true;
                }
            }
        }
        false
    }
    pub(super) fn configuration_action(&mut self, s: &mut Session, paste: bool) {
        if !paste {
            if let Some(cfg) = MachineConfiguration::read(s) {
                self.construction.copied = Some(cfg);
                self.construction_notice(
                    s,
                    "CONFIGURACIÓN COPIADA",
                    format!(
                        "{} · solo receta/modo y orientación, sin inventarios.",
                        cfg.label()
                    ),
                    true,
                );
            }
            return;
        }
        let Some(cfg) = self.construction.copied else {
            return;
        };
        if let Some(reason) = cfg.rejection(s) {
            self.construction_notice(s, "CONFIGURACIÓN NO APLICADA", reason.into(), false);
            return;
        }
        match cfg {
            MachineConfiguration::Assembler(r, _) => s.set_selected_assembler_recipe(r),
            MachineConfiguration::Smelter(m, _) => s.set_selected_smelter_mode(m),
        }
        let d = match cfg.direction() {
            Dir::East => 0,
            Dir::South => 1,
            Dir::West => 2,
            Dir::North => 3,
        };
        self.dispatch(s, Action::Direction(d));
        self.construction_notice(
            s,
            "CONFIGURACIÓN APLICADA",
            format!(
                "{} · no se transfirieron inventarios ni se cambió pausa/nivel.",
                cfg.label()
            ),
            true,
        );
    }
    pub(super) fn configuration_controls(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        y: i32,
        width: i32,
    ) -> i32 {
        if s.selected_entity_id()
            .and_then(|id| inspect_flow(&s.world, id))
            .is_none()
        {
            return y;
        }
        let bw = ((width - 16) / 3).min(240);
        self.button(
            c,
            Rect::new(x, y, bw, 34),
            "Copiar ajustes",
            Action::CopyConfiguration,
            false,
            MachineConfiguration::read(s).is_some(),
        );
        let enabled = self
            .construction
            .copied
            .is_some_and(|cfg| cfg.rejection(s).is_none());
        self.button(
            c,
            Rect::new(x + bw + 8, y, bw, 34),
            "Pegar ajustes",
            Action::PasteConfiguration,
            false,
            enabled,
        );
        self.button(
            c,
            Rect::new(x + 2 * (bw + 8), y, bw, 34),
            "Ver conexiones",
            Action::ShowConnections,
            false,
            true,
        );
        let mut text = self
            .construction
            .copied
            .map(|cfg| {
                format!(
                    "PEGAR: {}. {}",
                    cfg.label(),
                    cfg.rejection(s)
                        .unwrap_or("Compatible; receta/modo y orientación. Sin inventarios.")
                )
            })
            .unwrap_or(
                "Copia receta/modo y orientación; después selecciona otra máquina del mismo tipo."
                    .into(),
            );
        if !self.construction.configuration_result.is_empty() {
            text.push_str(&format!(
                " Última operación: {}",
                self.construction.configuration_result
            ));
        }
        c.wrap(&text, x, y + 53, width, 11, 16, false, MUTED) + 10
    }
    pub(super) fn configuration_height(&self, s: &Session, width: i32) -> i32 {
        if s.selected_entity_id()
            .and_then(|id| inspect_flow(&s.world, id))
            .is_none()
        {
            return 0;
        }
        let mut text = self
            .construction
            .copied
            .map(|cfg| {
                format!(
                    "PEGAR: {}. {}",
                    cfg.label(),
                    cfg.rejection(s)
                        .unwrap_or("Compatible; receta/modo y orientación. Sin inventarios.")
                )
            })
            .unwrap_or(
                "Copia receta/modo y orientación; después selecciona otra máquina del mismo tipo."
                    .into(),
            );
        if !self.construction.configuration_result.is_empty() {
            text.push_str(&format!(
                " Última operación: {}",
                self.construction.configuration_result
            ));
        }
        63 + text_line_count(&text, width as f32, 11, false) as i32 * 16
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
                let label = if (x, y) == g.end {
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
        }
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
    fn copying_and_pasting_empty_assembler_preserves_source_tier_pause_and_bags() {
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
        assert!(s.world.disabled_entities.contains(&dst));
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
        u.construction.copied = Some(MachineConfiguration::Assembler(
            RecipeId::IronGear,
            Dir::West,
        ));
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
        u.construction.copied = Some(MachineConfiguration::Assembler(
            RecipeId::CopperWire,
            Dir::North,
        ));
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
        u.construction.copied = Some(MachineConfiguration::Smelter(
            autofact_core::SmelterMode::Copper,
            Dir::North,
        ));
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
        s.world.smelters.get_mut(dst).unwrap().output_plates = 0;
        u.configuration_action(&mut s, true);
        assert_eq!(
            s.world.smelters.get(dst).unwrap().mode,
            autofact_core::SmelterMode::Copper
        );
        u.construction.copied = Some(MachineConfiguration::Assembler(
            RecipeId::IronGear,
            Dir::West,
        ));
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
        u.construction.copied = Some(MachineConfiguration::Assembler(
            RecipeId::TelemetryModule,
            Dir::North,
        ));
        let before = s.world.save_to_string();
        u.configuration_action(&mut s, true);
        assert_eq!(before, s.world.save_to_string());
        assert!(u.receipt.detail.contains("Nivel"));
        s.world.assemblers.get_mut(id).unwrap().tier = 1;
        u.construction.copied = Some(MachineConfiguration::Assembler(
            RecipeId::IronGear,
            Dir::South,
        ));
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
