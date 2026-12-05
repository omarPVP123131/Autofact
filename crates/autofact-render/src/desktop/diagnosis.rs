use super::*;
// Native presentation of read-only production prerequisites.
pub(super) fn production_explanation(w: &World, id: EntityId) -> Option<String> {
    let d = crate::production_diagnosis::inspect(w, id)?;
    let mut lines = vec![format!(
        "PRIORIDAD: {}. Otros requisitos pueden seguir pendientes.",
        d.primary
    )];
    let missing = d
        .needs
        .iter()
        .filter(|n| n.missing() > 0)
        .map(|n| {
            format!(
                "{} {} (hay {}/{})",
                n.missing(),
                ITEM_NAMES[n.item.index()],
                n.available,
                n.required
            )
        })
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        lines.push(format!("Falta para un ciclo: {}.", missing.join(" + ")));
    } else if !d.needs.is_empty() {
        lines.push("Insumos del próximo ciclo disponibles.".into());
    }
    if let Some((it, stored, capacity, batch)) = d.output {
        lines.push(format!(
            "Salida almacenada: {stored}/{capacity} {}. Próximo lote: {batch}; espacio libre: {}.",
            ITEM_NAMES[it.index()],
            capacity.saturating_sub(stored)
        ));
        if stored.saturating_add(batch) > capacity {
            lines.push("No cabe el próximo lote: retira productos o habilita una salida. Esto es independiente de los insumos que falten.".into());
        }
    }
    lines.extend(d.details);
    if d.issue.is_none() && !d.manual_pause && w.coal_generators.get(id).is_none() {
        lines.push("Lista según requisitos; no garantiza transferencia ni caudal. La pausa global detiene la simulación.".into());
    }
    Some(lines.join("\n"))
}
pub(super) fn receiver_description(w: &World, e: &FlowExit) -> String {
    let (x, y) = e.cell;
    let target = if autofact_core::is_ev07_cell(x, y) {
        "EV-07"
    } else if let Some(id) = w.entity_at(x, y) {
        if w.belts.get(id).is_some() {
            "Cinta"
        } else if w.smelters.get(id).is_some() {
            "Horno"
        } else if w.assemblers.get(id).is_some() {
            "Ensambladora"
        } else if w.silos.get(id).is_some() {
            "Silo"
        } else if w.labs.get(id).is_some() {
            "Laboratorio"
        } else if w.splitters.get(id).is_some() {
            "Divisor"
        } else if w.undergrounds.get(id).is_some() {
            "Subterránea"
        } else {
            "Receptor no cubierto"
        }
    } else {
        return "sin receptor; conecta una cinta/receptor o usa un brazo para recoger.".into();
    };
    let reason = match e.accepts {
        Some(true) => "acepta ahora; capacidad no reservada",
        None => "compatibilidad sin evaluar; no se afirma bloqueo",
        Some(false) => {
            if let Some(id) = w.entity_at(x, y) {
                if w.belts.get(id).is_some_and(|b| b.item.is_some()) {
                    "ocupada; deja avanzar su objeto"
                } else if w
                    .smelters
                    .get(id)
                    .is_some_and(|m| m.input_ore >= SMELTER_MAX_INPUT)
                {
                    "tolva llena; libera entrada"
                } else if w.assemblers.get(id).is_some() {
                    "no admite ahora: revisa receta, cara de entrada y hueco de insumo"
                } else if w.labs.get(id).is_some() {
                    "solo Chip y espacio libre para módulos"
                } else if w.smelters.get(id).is_some() {
                    "no admite ahora: revisa metal/lote activo y cara de entrada"
                } else {
                    "no admite ahora: revisa dirección y espacio del receptor"
                }
            } else {
                "no admite este material o está lleno"
            }
        }
    };
    format!("{target}: {reason}.")
}
pub(super) fn production_badge(
    kind: Option<IssueKind>,
    paused: bool,
) -> (&'static str, &'static str) {
    if paused {
        return ("II", "Pausada por ti");
    }
    match kind {
        Some(IssueKind::Power) => ("E!", "Sin energía"),
        Some(IssueKind::Input) => ("IN", "Faltan insumos"),
        Some(IssueKind::Output) => ("OUT", "Salida bloqueada/llena"),
        Some(IssueKind::Exhausted) => ("V0", "Sin mineral"),
        Some(IssueKind::Project) => ("T?", "Revisar proyecto"),
        Some(IssueKind::Science) => ("C0", "Faltan chips científicos"),
        None => ("OK", "Lista según requisitos; no garantiza caudal"),
    }
}
impl DesktopUi {
    pub(super) fn draw_diagnosis_focus(&self, s: &Session, c: &mut Canvas) {
        if self.atlas.open
            || self.inventory
            || self.settings
            || self.system
            || !matches!(s.tool, Tool::Inspect)
        {
            return;
        }
        let id = s
            .selected_entity_id()
            .or_else(|| s.hover_cell.and_then(|(x, y)| s.world.entity_at(x, y)));
        let Some(id) = id else {
            return;
        };
        let Some(d) = hud_feedback::condition(&s.world, id) else {
            return;
        };
        let Some(p) = s.world.positions.get(id) else {
            return;
        };
        let fp = s.world.footprint_of(id);
        let corners = [
            (p.x, p.y),
            (p.x + fp.w as i32, p.y),
            (p.x + fp.w as i32, p.y + fp.h as i32),
            (p.x, p.y + fp.h as i32),
        ]
        .map(|(x, y)| {
            self.ui_project(
                s,
                x as f32 * crate::CELL as f32,
                y as f32 * crate::CELL as f32,
            )
        });
        let color = if d.issue.is_some() { AMBER } else { GREEN };
        for i in 0..4 {
            let (a, b) = (corners[i], corners[(i + 1) % 4]);
            if [a.0, a.1, b.0, b.1]
                .iter()
                .all(|v| v.is_finite() && v.abs() < 20000.)
            {
                c.line(a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32, color);
            }
        }
    }
}
#[cfg(test)]
mod diagnosis_ui_tests {
    use super::*;
    use crate::HudConfig;
    use autofact_core::{Dir, RecipeId};
    fn setup() -> (DesktopUi, Session) {
        (
            DesktopUi::default(),
            Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820),
        )
    }
    #[test]
    fn primary_precedes_all_other_prerequisites_and_quantity_is_exact() {
        let mut w = World::new();
        w.require_power = true;
        let id = w.spawn_assembler(40, 40, Dir::East, RecipeId::TelemetryModule);
        let a = w.assemblers.get_mut(id).unwrap();
        a.in_b = 1;
        a.out_count = 10;
        let text = production_explanation(&w, id).unwrap();
        assert!(text.starts_with("PRIORIDAD: Fuera de la red"));
        assert!(text.contains("1 Cable (hay 1/2)"));
        assert!(text.contains("1 Engranaje (hay 0/1)"));
        assert!(text.contains("Salida almacenada: 10/10"));
    }
    #[test]
    fn output_receiver_is_named_and_absence_does_not_claim_recipe_failure() {
        let mut w = World::new();
        let id = w.spawn_smelter(40, 40, Dir::East, 1.);
        let d = inspect_flow(&w, id).unwrap();
        assert!(receiver_description(&w, &d.outputs[0]).starts_with("sin receptor"));
        let belt = w.spawn_belt(42, 40, Dir::East);
        w.belts.get_mut(belt).unwrap().item = Some(ItemType::Plate);
        let d = inspect_flow(&w, id).unwrap();
        assert!(receiver_description(&w, &d.outputs[0]).contains("Cinta: ocupada"));
    }
    #[test]
    fn badge_codes_distinguish_causes_without_color() {
        let codes = [
            IssueKind::Power,
            IssueKind::Input,
            IssueKind::Output,
            IssueKind::Exhausted,
            IssueKind::Project,
            IssueKind::Science,
        ]
        .map(|k| production_badge(Some(k), false).0);
        assert_eq!(
            codes
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            6
        );
        assert_eq!(production_badge(None, true).0, "II");
        assert_eq!(production_badge(None, false).0, "OK");
    }
    #[test]
    fn direct_diagnostic_selects_anchor_and_never_teleports_or_changes_factory() {
        let (mut u, mut s) = setup();
        let id = s
            .world
            .spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        let before = s.world.save_to_string();
        let player = (s.player_x, s.player_y);
        s.tool = Tool::Build(BuildKind::Belt);
        u.inspect_machine_at(&mut s, 41, 41);
        assert_eq!(s.selected_entity_id(), Some(id));
        assert_eq!(s.selected_cell, Some((40, 40)));
        assert!(matches!(s.tool, Tool::Inspect));
        assert_eq!(s.world.save_to_string(), before);
        assert_eq!((s.player_x, s.player_y), player);
        u.inspect_machine_at(&mut s, 100, 100);
        assert_eq!(s.world.save_to_string(), before);
    }
    #[test]
    fn healthy_copy_never_promises_actual_motion_or_throughput() {
        let mut w = World::new();
        w.require_power = false;
        let id = w.spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        w.assemblers.get_mut(id).unwrap().in_a = 1;
        let t = production_explanation(&w, id).unwrap();
        assert!(t.contains("Lista según requisitos"));
        assert!(t.contains("pausa global"));
        assert!(!t.contains("En funcionamiento"));
    }
}

// Keep paragraph boundaries in BOTH renderers and in layout measurement.
pub(super) fn diagnosis_height(text: &str, width: f32) -> f32 {
    let rows = text.lines().collect::<Vec<_>>();
    rows.iter()
        .map(|t| text_line_count(t, width, 14, false) as f32 * 23.09375)
        .sum::<f32>()
        + rows.len().saturating_sub(1) as f32 * 5.
}
pub(super) fn draw_diagnosis_text(
    c: &mut Canvas,
    text: &str,
    x: i32,
    mut y: i32,
    width: i32,
) -> i32 {
    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            y += 5;
        }
        let color = if line.starts_with("PRIORIDAD:") {
            TEXT
        } else if line.starts_with("Falta para un ciclo:") {
            AMBER
        } else {
            MUTED
        };
        y = c.wrap(line, x, y, width, 14, 23, false, color);
    }
    y
}
#[cfg(test)]
mod badge_visibility_tests {
    use super::*;
    use crate::HudConfig;
    use autofact_core::Dir;
    #[test]
    fn badges_are_bounded_separated_filtered_and_never_build_controls() {
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        s.world.require_power = false;
        for i in 0..24 {
            s.world
                .spawn_smelter(20 + i % 6 * 3, 20 + i / 6 * 3, Dir::East, 1.);
        }
        s.pan_to_cell(28., 26., 1100, 820);
        let mut u = DesktopUi::default();
        let mut pixels = vec![0; 1100 * 820];
        u.draw(&s, &mut pixels, 1100, 820);
        let badges = u
            .hits
            .iter()
            .filter(|h| matches!(h.action, Action::InspectMachine(..)))
            .collect::<Vec<_>>();
        assert!(!badges.is_empty());
        assert!(badges.len() <= 16);
        for (a, i) in badges.iter().zip(0..) {
            for b in badges.iter().skip(i + 1) {
                assert!(intersection(a.rect, b.rect).w <= 0 || intersection(a.rect, b.rect).h <= 0);
            }
        }
        u.muted_issues = 63;
        u.draw(&s, &mut pixels, 1100, 820);
        assert!(!u
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::InspectMachine(..))));
        u.muted_issues = 0;
        s.tool = Tool::Build(BuildKind::Belt);
        u.draw(&s, &mut pixels, 1100, 820);
        assert!(!u
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::InspectMachine(..))));
    }
}
#[cfg(test)]
mod badge_pick_regression {
    use super::*;
    use crate::HudConfig;
    use autofact_core::Dir;
    #[test]
    fn alert_badge_does_not_steal_adjacent_belt_pick_target_at_any_scale() {
        for (w, h, scale) in [(1100, 820, 100), (1600, 1200, 150), (800, 600, 150)] {
            let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), w, h);
            s.world.require_power = false;
            let sm = s.world.spawn_smelter(4, 4, Dir::East, 1.);
            s.world.smelters.get_mut(sm).unwrap().output_plates = 8;
            s.world.spawn_belt(6, 4, Dir::East);
            s.pan_to_cell(5., 5., w, h);
            let mut u = DesktopUi::default();
            u.ui_scale = scale;
            u.draw(&s, &mut vec![0; w * h], w, h);
            let (x, y) = s
                .cam
                .world_to_screen(6.5 * crate::CELL as f32, 4.5 * crate::CELL as f32);
            let (x, y) = u.ui_pointer(x, y);
            assert!(!u
                .hits
                .iter()
                .any(|hit| matches!(hit.action, Action::InspectMachine(..))
                    && hit.rect.contains(x, y)));
        }
    }
}
