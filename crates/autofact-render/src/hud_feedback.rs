//! Read-only diagnostics shared by native alerts and inspectors. No game rules changed.
use autofact_core::systems::{ASSEMBLER_MAX_OUTPUT, SMELTER_MAX_OUTPUT};
use autofact_core::{EntityId, EntityPowerStatus, World};
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueKind {
    Power,
    Exhausted,
    Output,
    Input,
    Project,
    Science,
}
impl IssueKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Power => "Sin energía",
            Self::Exhausted => "Sin mineral",
            Self::Output => "Salida llena",
            Self::Input => "Faltan insumos",
            Self::Project => "Sin proyecto",
            Self::Science => "Sin módulos científicos",
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Condition {
    pub label: &'static str,
    pub hint: &'static str,
    pub issue: Option<IssueKind>,
}
fn state(label: &'static str, hint: &'static str, issue: Option<IssueKind>) -> Condition {
    Condition { label, hint, issue }
}
pub fn condition(w: &World, id: EntityId) -> Option<Condition> {
    if let Some(g) = crate::generator_status::inspect(w, id) {
        use crate::generator_status::GeneratorState;
        let issue = match g.state {
            GeneratorState::Tripped => Some(IssueKind::Power),
            GeneratorState::NoFuel => Some(IssueKind::Input),
            _ => None,
        };
        return Some(state(g.state.label(), g.state.hint(), issue));
    }
    let production = w.miners.get(id).is_some()
        || w.smelters.get(id).is_some()
        || w.assemblers.get(id).is_some()
        || w.labs.get(id).is_some();
    if !production {
        return None;
    }
    if w.disabled_entities.contains(&id) {
        return Some(state(
            "Pausada por ti",
            "Reactiva esta máquina cuando quieras continuar.",
            None,
        ));
    }
    match w.entity_power_status(id) {
        EntityPowerStatus::NoGrid => {
            return Some(state(
                "Fuera de la red",
                "Acerca un poste conectado a una fuente de energía.",
                Some(IssueKind::Power),
            ))
        }
        EntityPowerStatus::NoGeneration => {
            return Some(state(
                "Red sin generación",
                "Revisa el combustible y las conexiones de esta red.",
                Some(IssueKind::Power),
            ))
        }
        EntityPowerStatus::FuseTripped => {
            return Some(state(
                "Disyuntor saltado",
                "Reduce la demanda o aumenta generación y rearma la red.",
                Some(IssueKind::Power),
            ))
        }
        EntityPowerStatus::Powered => {}
    }
    if let Some(m) = w.miners.get(id) {
        let p = w.positions.get(id)?;
        if w.vein_stock.get(&(p.x, p.y)) == Some(&0)
            || (w.require_veins && w.resource_at(p.x, p.y).is_none())
        {
            return Some(state(
                "Veta agotada o ausente",
                "Mueve el extractor a una veta con reservas.",
                Some(IssueKind::Exhausted),
            ));
        }
        if m.timer >= m.interval {
            return Some(state(
                "Salida bloqueada",
                "Revisa el destino del extractor y deja espacio en la salida.",
                Some(IssueKind::Output),
            ));
        }
    }
    if let Some(m) = w.smelters.get(id) {
        if m.output_plates >= SMELTER_MAX_OUTPUT {
            return Some(state(
                "Salida llena",
                "Retira placas o conecta una salida con espacio libre.",
                Some(IssueKind::Output),
            ));
        }
        if m.input_ore == 0 {
            return Some(state(
                "Falta mineral de entrada",
                "Alimenta la entrada del horno con mineral compatible.",
                Some(IssueKind::Input),
            ));
        }
    }
    if let Some(a) = w.assemblers.get(id) {
        let recipe = a.recipe.def();
        if a.out_count.saturating_add(recipe.output.1 as u8) > ASSEMBLER_MAX_OUTPUT {
            return Some(state(
                "Salida llena",
                "Retira productos o conecta una salida con espacio libre.",
                Some(IssueKind::Output),
            ));
        }
        let counts = [a.in_a, a.in_b, a.in_c];
        if recipe
            .inputs
            .iter()
            .enumerate()
            .any(|(i, (_, n))| counts.get(i).copied().unwrap_or(0) < *n as u8)
        {
            return Some(state(
                "Faltan insumos de receta",
                "Revisa los materiales y cantidades indicados en la receta.",
                Some(IssueKind::Input),
            ));
        }
    }
    if let Some(l) = w.labs.get(id) {
        let Some(t) = l.project else {
            return Some(state(
                "Sin proyecto asignado",
                "Abre investigación y elige un proyecto para este laboratorio.",
                Some(IssueKind::Project),
            ));
        };
        if !w.research.can_research(t) {
            return Some(state(
                "Proyecto no disponible",
                "El proyecto está completado o le faltan requisitos. Elige otro.",
                Some(IssueKind::Project),
            ));
        }
        if l.modules == 0 {
            return Some(state(
                "Sin módulos científicos",
                "Introduce chips en este laboratorio para investigar.",
                Some(IssueKind::Science),
            ));
        }
    }
    Some(state(
        "Lista según requisitos",
        "Puede procesar según los requisitos actuales; no garantiza transferencia de salida ni caudal.",
        None,
    ))
}
#[derive(Clone, Debug)]
pub struct IssueGroup {
    pub kind: IssueKind,
    pub cells: Vec<(i32, i32)>,
}
pub fn groups(w: &World) -> Vec<IssueGroup> {
    let mut result: Vec<IssueGroup> = Vec::new();
    for (id, p) in w.positions.iter() {
        if let Some(kind) = condition(w, id).and_then(|s| s.issue) {
            if let Some(g) = result.iter_mut().find(|g| g.kind == kind) {
                g.cells.push((p.x, p.y))
            } else {
                result.push(IssueGroup {
                    kind,
                    cells: vec![(p.x, p.y)],
                })
            }
        }
    }
    result.sort_by_key(|g| g.kind);
    for g in &mut result {
        g.cells.sort_unstable();
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    use autofact_core::{Dir, ItemType, RecipeId};
    #[test]
    fn paused_machines_are_not_alarms() {
        let mut w = World::new();
        let id = w.spawn_smelter(10, 10, Dir::East, 1.0);
        w.disabled_entities.insert(id);
        assert_eq!(condition(&w, id).unwrap().label, "Pausada por ti");
        assert!(groups(&w).is_empty());
    }
    #[test]
    fn blocked_output_has_same_cause_as_inspector() {
        let mut w = World::new();
        let id = w.spawn_smelter(10, 10, Dir::East, 1.0);
        w.smelters.get_mut(id).unwrap().output_plates = SMELTER_MAX_OUTPUT;
        let g = groups(&w);
        assert_eq!(g[0].kind, IssueKind::Output);
        assert_eq!(g[0].cells, vec![(10, 10)]);
        assert_eq!(condition(&w, id).unwrap().issue, Some(g[0].kind));
        w.smelters.get_mut(id).unwrap().output_plates = 0;
        assert_eq!(groups(&w)[0].kind, IssueKind::Input);
    }
    #[test]
    fn no_project_does_not_assign_research() {
        let mut w = World::new();
        let id = w.spawn_lab(10, 10, Dir::East);
        let before = w.save_to_string();
        assert_eq!(condition(&w, id).unwrap().issue, Some(IssueKind::Project));
        assert_eq!(w.save_to_string(), before);
    }
    #[test]
    fn exhausted_miner_and_negative_coordinates() {
        let mut w = World::new();
        w.require_veins = true;
        let id = w.spawn_miner(-20, -20, 1.0, ItemType::Ore);
        assert_eq!(condition(&w, id).unwrap().issue, Some(IssueKind::Exhausted));
        assert_eq!(groups(&w)[0].cells, vec![(-20, -20)]);
    }
    #[test]
    fn assembler_batch_capacity_not_arbitrary_threshold() {
        let mut w = World::new();
        let id = w.spawn_assembler(10, 10, Dir::East, RecipeId::CopperWire);
        let a = w.assemblers.get_mut(id).unwrap();
        a.out_count = ASSEMBLER_MAX_OUTPUT - 1;
        assert_eq!(condition(&w, id).unwrap().issue, Some(IssueKind::Output));
    }
    #[test]
    fn exhausted_stock_is_detected_even_in_free_resource_mode() {
        let mut w = World::new();
        let id = w.spawn_miner(20, 20, 1.0, ItemType::Ore);
        w.require_veins = false;
        w.vein_stock.insert((20, 20), 0);
        assert_eq!(condition(&w, id).unwrap().issue, Some(IssueKind::Exhausted));
    }
    #[test]
    fn power_cause_is_read_from_the_entity_network() {
        let mut w = World::new();
        let id = w.spawn_smelter(50, 50, Dir::East, 1.0);
        w.require_power = true;
        assert_eq!(condition(&w, id).unwrap().label, "Fuera de la red");
        w.power
            .entity_status
            .insert(id, (EntityPowerStatus::FuseTripped, None));
        assert_eq!(condition(&w, id).unwrap().label, "Disyuntor saltado");
        w.disabled_entities.insert(id);
        assert_eq!(condition(&w, id).unwrap().issue, None);
    }
}
