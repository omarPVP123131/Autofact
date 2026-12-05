use super::*;
// Read-only flow inspection. Geometry comes from simulation output-cell helpers.
// Acceptance is an instantaneous capacity/material preview, NOT a throughput promise.
pub(super) use autofact_core::systems::{
    machine_output_cells, smelter_output_cells, try_feed_assembler_slot, SMELTER_MAX_INPUT,
};
pub(super) use autofact_core::{Dir, EntityId, World};
#[derive(Clone, Debug)]
pub(super) struct FlowExit {
    pub(super) cell: (i32, i32),
    pub(super) accepts: Option<bool>,
}
#[derive(Clone, Debug)]
pub(super) struct FlowInspection {
    pub(super) title: String,
    pub(super) input: String,
    pub(super) diagnosis: String,
    pub(super) outputs: Vec<FlowExit>,
    pub(super) inputs: Vec<(i32, i32)>,
}
pub(super) fn cardinal(d: Dir) -> &'static str {
    match d {
        Dir::North => "N",
        Dir::East => "E",
        Dir::South => "S",
        Dir::West => "O",
    }
}
// This intentionally only certifies receivers whose rules are represented here.
// Other occupied targets are UNKNOWN, never advertised as compatible.
pub(super) fn receiver_accepts(
    w: &World,
    x: i32,
    y: i32,
    d: Dir,
    item: ItemType,
    arm: bool,
) -> Option<bool> {
    if autofact_core::is_ev07_cell(x, y) {
        return Some(
            item == ItemType::Circuit && w.pod_lab.modules < autofact_core::LAB_MAX_MODULES,
        );
    }
    let Some(id) = w.entity_at(x, y) else {
        return Some(false);
    };
    if let Some(b) = w.belts.get(id) {
        return Some(b.item.is_none());
    }
    if let Some(m) = w.smelters.get(id) {
        return Some(
            (arm || d != m.dir.opposite())
                && m.input_ore < SMELTER_MAX_INPUT
                && m.accepts_ore(item),
        );
    }
    if let Some(a) = w.assemblers.get(id) {
        let mut copy = *a;
        return Some((arm || d != a.dir.opposite()) && try_feed_assembler_slot(&mut copy, item));
    }
    if w.silos.get(id).is_some() {
        return Some(true);
    }
    if let Some(l) = w.labs.get(id) {
        return Some(item == ItemType::Circuit && l.modules < autofact_core::LAB_MAX_MODULES);
    }
    if let Some(sp) = w.splitters.get(id) {
        return Some(d == sp.dir && sp.buffer.is_none());
    }
    if let Some(u) = w.undergrounds.get(id) {
        return Some(!u.is_exit && d == u.dir && u.item.is_none());
    }
    None
}
pub(super) fn inspect_flow(w: &World, id: EntityId) -> Option<FlowInspection> {
    let p = *w.positions.get(id)?;
    let mut cells = Vec::new();
    let mut arm = false;
    let (name, dir, item, input) = if let Some(m) = w.smelters.get(id) {
        cells.extend(smelter_output_cells(p, m.dir));
        (
            "Horno",
            m.dir,
            Some(m.current_output_item()),
            format!(
                "ENTRADA: {} / {} / {}. Brazos: cualquier cara.",
                cardinal(m.dir.opposite()),
                cardinal(m.dir.ccw()),
                cardinal(m.dir.cw())
            ),
        )
    } else if let Some(a) = w.assemblers.get(id) {
        let mut out = [(0, 0); 4];
        let n = machine_output_cells(p, a.footprint(), a.dir, &mut out);
        cells.extend_from_slice(&out[..n]);
        (
            "Ensambladora",
            a.dir,
            Some(a.recipe.def().output.0),
            format!(
                "ENTRADA: {} / {} / {}. Brazos: cualquier cara.",
                cardinal(a.dir.opposite()),
                cardinal(a.dir.ccw()),
                cardinal(a.dir.cw())
            ),
        )
    } else if let Some(m) = w.miners.get(id) {
        let (dx, dy) = m.dir.delta();
        cells.push((p.x + dx, p.y + dy));
        (
            "Extractor",
            m.dir,
            Some(m.output),
            "ENTRADA: veta bajo el extractor; no recibe objetos.".into(),
        )
    } else if let Some(b) = w.belts.get(id) {
        let (dx, dy) = b.dir.delta();
        cells.push((p.x + dx, p.y + dy));
        (
            "Cinta",
            b.dir,
            b.item,
            "ENTRADA: cualquier cara si la cinta está vacía.".into(),
        )
    } else if let Some(i) = w.inserters.get(id) {
        arm = true;
        let (dx, dy) = i.dir.delta();
        cells.push((p.x + dx, p.y + dy));
        (
            "Brazo",
            i.dir,
            i.held,
            format!(
                "RECOGE: ({}, {}). Filtro: {}.",
                p.x - dx,
                p.y - dy,
                i.filter
                    .map(|it| ITEM_NAMES[it.index()])
                    .unwrap_or("cualquiera")
            ),
        )
    } else {
        return None;
    };
    let mut inputs = Vec::new();
    let footprint = w
        .smelters
        .get(id)
        .map(|_| BuildKind::Smelter.footprint())
        .or_else(|| w.assemblers.get(id).map(|a| a.footprint()));
    if let Some(fp) = footprint {
        for face in [dir.opposite(), dir.ccw(), dir.cw()] {
            let mut side = [(0, 0); 4];
            let n = machine_output_cells(p, fp, face, &mut side);
            inputs.extend_from_slice(&side[..n]);
        }
    }
    let outputs = cells
        .into_iter()
        .map(|(x, y)| FlowExit {
            cell: (x, y),
            accepts: item.and_then(|it| receiver_accepts(w, x, y, dir, it, arm)),
        })
        .collect::<Vec<_>>();
    let mut diagnosis = production_explanation(w, id)
        .unwrap_or_else(|| "Inspección logística; no cambia el estado de la máquina.".into());
    if let Some(it) = item {
        diagnosis.push_str(&format!(" Salida prevista: {}.", ITEM_NAMES[it.index()]));
    } else {
        diagnosis.push_str(" Sin objeto: compatibilidad de salida aún no evaluada.");
    }
    Some(FlowInspection {
        title: format!("{} ({}, {}) · SALIDA {}", name, p.x, p.y, cardinal(dir)),
        input,
        diagnosis,
        outputs,
        inputs,
    })
}
pub(super) fn exit_status(e: &FlowExit) -> &'static str {
    match e.accepts {
        Some(true) => "ACEPTA ahora",
        Some(false) => "NO acepta ahora",
        None => "SIN evaluar",
    }
}
pub(super) fn flow_help(s: &Session) -> Option<String> {
    let d = inspect_flow(&s.world, s.selected_entity_id()?)?;
    Some(format!(
        "{}\n{}\n{}\n{}",
        d.title,
        d.input,
        d.diagnosis,
        d.outputs
            .iter()
            .enumerate()
            .map(|(i, e)| format!(
                "S{} ({}, {}): {}.",
                i + 1,
                e.cell.0,
                e.cell.1,
                format!("{} · {}", exit_status(e), receiver_description(&s.world, e))
            ))
            .collect::<Vec<_>>()
            .join("\n")
    ))
}
impl DesktopUi {
    pub(super) fn visible_flow(&self, s: &Session) -> Option<FlowInspection> {
        if self.modal(s) || !matches!(s.tool, Tool::Inspect) {
            return None;
        }
        if let Some(d) = self
            .construction
            .pinned_flow
            .and_then(|id| inspect_flow(&s.world, id))
        {
            return Some(d);
        }
        let (x, y) = s.hover_cell?;
        inspect_flow(&s.world, s.world.entity_at(x, y)?)
    }
    pub(super) fn draw_flow_ports(&self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        let Some(d) = self.visible_flow(s) else {
            return;
        };
        for &(ix, iy) in &d.inputs {
            let (x, y) = self.ui_project(
                s,
                (ix as f32 + 0.5) * crate::CELL as f32,
                (iy as f32 + 0.5) * crate::CELL as f32,
            );
            if x < 20. || x > (w - 270) as f32 || y < 170. || y > (h - 255) as f32 {
                continue;
            }
            c.outline(
                Rect::new(x as i32 - 10, y as i32 - 10, 20, 20),
                0xff8ed9ff,
                2,
            );
            c.text("E", x as i32 - 4, y as i32 + 4, 10, true, 0xff8ed9ff);
        }
        for (i, e) in d.outputs.iter().enumerate() {
            let (x, y) = self.ui_project(
                s,
                (e.cell.0 as f32 + 0.5) * crate::CELL as f32,
                (e.cell.1 as f32 + 0.5) * crate::CELL as f32,
            );
            if x < 20. || x > (w - 270) as f32 || y < 170. || y > (h - 255) as f32 {
                continue;
            }
            let color = match e.accepts {
                Some(true) => GREEN,
                Some(false) => AMBER,
                None => MUTED,
            };
            c.outline(Rect::new(x as i32 - 14, y as i32 - 14, 28, 28), color, 3);
            c.rect(
                Rect::new(x as i32 - 14, y as i32 - 34, 32, 18),
                0xf0101923,
                2,
            );
            c.text(
                &format!("S{}", i + 1),
                x as i32 - 9,
                y as i32 - 21,
                11,
                true,
                color,
            );
        }
        let x = 20;
        let width = (w - 300).clamp(260, 700);
        let rows = d
            .outputs
            .iter()
            .enumerate()
            .map(|(i, e)| {
                format!(
                    "S{} ({}, {}): {}",
                    i + 1,
                    e.cell.0,
                    e.cell.1,
                    format!("{} · {}", exit_status(e), receiver_description(&s.world, e))
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let status = self
            .construction
            .pinned_flow
            .or_else(|| s.hover_cell.and_then(|(x, y)| s.world.entity_at(x, y)))
            .and_then(|id| hud_feedback::condition(&s.world, id))
            .map(|d| format!("ESTADO: {} · clic para cantidades y causas", d.label))
            .unwrap_or_default();
        let footer = if self.construction.pinned_flow.is_some() {
            "CONEXIONES FIJADAS · E entrada / S salida · Esc: quitar. No garantiza caudal."
        } else {
            "E azul: entrada · S: salida. Estado instantáneo. Clic: diagnóstico."
        };
        let specs = [
            (d.title.as_str(), 13, 19, true, GREEN),
            (d.input.as_str(), 11, 17, false, TEXT),
            (status.as_str(), 11, 17, true, TEXT),
            (rows.as_str(), 11, 17, true, AMBER),
            (footer, 10, 15, false, MUTED),
        ];
        let total = specs
            .iter()
            .map(|(t, size, line, bold, _)| {
                text_line_count(t, (width - 24) as f32, *size, *bold) as i32 * line + 6
            })
            .sum::<i32>()
            + 20;
        let y = h - 110 - total;
        c.rect(Rect::new(x, y, width, total), 0xf2111b25, 6);
        c.outline(Rect::new(x, y, width, total), EDGE, 6);
        let saved = c.clip;
        c.clip = Some(Rect::new(x + 8, y + 4, width - 16, total - 8));
        let mut baseline = y + 22;
        for (text, size, line, bold, color) in specs {
            baseline = c.wrap(text, x + 12, baseline, width - 24, size, line, bold, color) + 6;
        }
        c.clip = saved;
    }
}
#[cfg(test)]
mod flow_port_tests {
    use super::*;
    #[test]
    fn output_geometry_matches_simulation_all_directions_and_tiers() {
        for dir in ["N", "E", "S", "W"] {
            for tier in [1, 2, 3] {
                let mut w = World::new();
                w.load_from_str(&format!(
                    "# Autofact save v11\nASSEMBLER 4 4 {tier} {dir} wire 0 0 0 0 0 0\n"
                ))
                .unwrap();
                assert_eq!(w.assemblers.iter().count(), 1);
                for (id, a) in w.assemblers.iter() {
                    let d = inspect_flow(&w, id).unwrap();
                    let mut out = [(0, 0); 4];
                    let n = machine_output_cells(
                        *w.positions.get(id).unwrap(),
                        a.footprint(),
                        a.dir,
                        &mut out,
                    );
                    assert_eq!(
                        d.outputs.iter().map(|e| e.cell).collect::<Vec<_>>(),
                        out[..n]
                    );
                }
            }
        }
    }
    #[test]
    fn inspection_preserves_world_and_reports_empty_targets() {
        let mut w = World::new();
        w.load_from_str("# Autofact save v11\nSMELTER2 4 4 E auto ore 1 0 0 8 0\n")
            .unwrap();
        let before = w.save_to_string();
        let id = w.smelter_at(4, 4).unwrap();
        let d = inspect_flow(&w, id).unwrap();
        assert_eq!(
            d.outputs.iter().map(|e| e.cell).collect::<Vec<_>>(),
            vec![(6, 4), (6, 5)]
        );
        assert!(d.outputs.iter().all(|e| e.accepts == Some(false)));
        assert!(d.input.contains("O / N / S"));
        assert_eq!(before, w.save_to_string());
    }

    #[test]
    fn capacity_preview_matches_real_delivery_for_known_receivers() {
        use autofact_core::{RecipeId, SmelterMode};
        for kind in 0..8 {
            for dir in [Dir::North, Dir::East, Dir::South, Dir::West] {
                for item in ItemType::ALL {
                    for full in [false, true] {
                        let mut w = World::new();
                        let id = match kind {
                            0 => w.spawn_belt(20, 20, dir),
                            1 => w.spawn_smelter(20, 20, dir, 1.),
                            2 => w.spawn_assembler(20, 20, dir, RecipeId::TelemetryModule),
                            3 => w.spawn_silo(20, 20),
                            4 => w.spawn_lab(20, 20, dir),
                            5 => w.spawn_splitter(20, 20, dir),
                            6 => w.spawn_underground(20, 20, dir, false),
                            _ => w.spawn_underground(20, 20, dir, true),
                        };
                        if full {
                            if let Some(mut b) = w.belts.get(id).copied() {
                                b.item = Some(ItemType::Ore);
                                w.belts.insert(id, b);
                            }
                            if let Some(mut m) = w.smelters.get(id).copied() {
                                m.input_ore = SMELTER_MAX_INPUT;
                                m.mode = SmelterMode::Copper;
                                w.smelters.insert(id, m);
                            }
                            if let Some(mut a) = w.assemblers.get(id).copied() {
                                a.in_a = 10;
                                a.in_b = 10;
                                a.in_c = 10;
                                w.assemblers.insert(id, a);
                            }
                            if let Some(mut l) = w.labs.get(id).copied() {
                                l.modules = autofact_core::LAB_MAX_MODULES;
                                w.labs.insert(id, l);
                            }
                            if let Some(mut sp) = w.splitters.get(id).copied() {
                                sp.buffer = Some(ItemType::Ore);
                                w.splitters.insert(id, sp);
                            }
                            if let Some(mut u) = w.undergrounds.get(id).copied() {
                                u.item = Some(ItemType::Ore);
                                w.undergrounds.insert(id, u);
                            }
                        }
                        let baseline = w.save_to_string();
                        for incoming in [Dir::North, Dir::East, Dir::South, Dir::West] {
                            let preview =
                                receiver_accepts(&w, 20, 20, incoming, item, false).unwrap();
                            assert_eq!(baseline, w.save_to_string());
                            let mut actual = World::new();
                            actual.load_from_str(&baseline).unwrap();
                            assert_eq!(preview,autofact_core::systems::try_accept_item(&mut actual,20,20,incoming,item),"kind {kind}, dir {dir:?}, incoming {incoming:?}, item {item:?}, full {full}");
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn arm_exception_unknown_receivers_and_empty_belt_are_not_lied_about() {
        let mut w = World::new();
        let id = w.spawn_smelter(20, 20, Dir::East, 1.);
        assert_eq!(
            receiver_accepts(&w, 20, 20, Dir::West, ItemType::Ore, false),
            Some(false)
        );
        assert_eq!(
            receiver_accepts(&w, 20, 20, Dir::West, ItemType::Ore, true),
            Some(true)
        );
        let generator = w.spawn_coal_generator(25, 20, Dir::East);
        assert_eq!(
            receiver_accepts(&w, 25, 20, Dir::East, ItemType::Coal, false),
            None
        );
        let belt = w.spawn_belt(19, 20, Dir::East);
        assert!(inspect_flow(&w, belt).unwrap().outputs[0].accepts.is_none());
        assert_eq!(inspect_flow(&w, id).unwrap().inputs.len(), 6);
        assert!(inspect_flow(&w, generator).is_none());
    }
}
