//! Read-only explanation of production prerequisites, not a second simulation.
//! Priority: manual pause, electrical supply, resource/output, inputs, project.
//! All simultaneous unmet prerequisites are retained; fixing one need not resume work.
use crate::hud_feedback::{self, IssueKind};
use autofact_core::systems::{ASSEMBLER_MAX_OUTPUT, SMELTER_MAX_OUTPUT};
use autofact_core::{EntityId, EntityPowerStatus, ItemType, World};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MaterialNeed {
    pub item: ItemType,
    pub available: u32,
    pub required: u32,
}
impl MaterialNeed {
    pub fn missing(&self) -> u32 {
        self.required.saturating_sub(self.available)
    }
}
#[derive(Clone, Debug)]
pub struct ProductionDiagnosis {
    pub primary: &'static str,
    pub issue: Option<IssueKind>,
    pub manual_pause: bool,
    pub needs: Vec<MaterialNeed>,
    pub output: Option<(ItemType, u32, u32, u32)>, // item, stored, capacity, next batch
    pub details: Vec<String>,
}
pub fn inspect(w: &World, id: EntityId) -> Option<ProductionDiagnosis> {
    let condition = hud_feedback::condition(w, id)?;
    let mut d = ProductionDiagnosis {
        primary: condition.label,
        issue: condition.issue,
        manual_pause: w.disabled_entities.contains(&id),
        needs: vec![],
        output: None,
        details: vec![],
    };
    if let Some(g) = crate::generator_status::inspect(w, id) {
        d.details = g.details(w);
        return Some(d);
    }
    if d.manual_pause {
        d.details.push(
            "Pausada por ti: reactiva la máquina. Los requisitos siguientes siguen pendientes."
                .into(),
        );
    }
    if w.require_power {
        let power = w.entity_power_status(id);
        let message=match power {
            EntityPowerStatus::NoGrid=>"Fuera de la red: acerca un poste enlazado a una fuente; un poste aislado no genera energía.",
            EntityPowerStatus::NoGeneration=>"Red sin generación: revisa combustible y conexión con una fuente activa.",
            EntityPowerStatus::FuseTripped=>"Disyuntor saltado: aumenta generación o reduce demanda; después rearma la red con E.",
            EntityPowerStatus::Powered=>"Suministro eléctrico disponible.",
        };
        d.details.push(message.into());
        if let Some(net) = w
            .power
            .entity_status
            .get(&id)
            .and_then(|(_, n)| *n)
            .and_then(|n| w.power.networks.get(n))
        {
            d.details.push(format!("Red de ESTA máquina ({}, {}): demanda {:.1} MW / capacidad {:.1} MW; pico nominal {:.1} MW.",net.anchor_key.0,net.anchor_key.1,net.demand_mw,net.capacity_mw,net.peak_mw));
        }
    } else {
        d.details.push("Energía no exigida en esta partida.".into());
    }
    if let Some(m) = w.miners.get(id) {
        let p = w.positions.get(id)?;
        if w.vein_stock.get(&(p.x, p.y)) == Some(&0) {
            d.details
                .push("Reserva agotada: 0 unidades. Reubica el extractor.".into());
        } else if w.require_veins && w.resource_at(p.x, p.y).is_none() {
            d.details
                .push("No hay veta en esta celda. Reubica el extractor sobre mineral.".into());
        } else if let Some(n) = w.vein_stock.get(&(p.x, p.y)) {
            d.details
                .push(format!("Reserva en esta celda: {n} unidades."));
        }
        if m.timer >= m.interval {
            d.details.push("Ciclo listo para entregar; comprueba el receptor de salida. No se reserva capacidad.".into());
        }
    }
    if let Some(m) = w.smelters.get(id) {
        d.output = Some((
            m.current_output_item(),
            m.output_plates as u32,
            SMELTER_MAX_OUTPUT as u32,
            1,
        ));
        if m.input_ore == 0 {
            // accepts_ore includes active-lot restrictions, not just the selected mode.
            let allowed = [ItemType::Ore, ItemType::CopperOre]
                .into_iter()
                .filter(|&it| m.accepts_ore(it))
                .collect::<Vec<_>>();
            if allowed.len() == 1 {
                d.needs.push(MaterialNeed {
                    item: allowed[0],
                    available: 0,
                    required: 1,
                });
            } else if allowed.len() == 2 {
                d.details.push("Entrada 0/1: falta 1 Mineral de Hierro O 1 Mineral de Cobre (alternativas, no ambos).".into());
            } else {
                d.details.push("Entrada sin mineral: el lote activo no admite otro metal todavía; vacía la salida o revisa el modo.".into());
            }
        }
    }
    if let Some(a) = w.assemblers.get(id) {
        let r = a.recipe.def();
        let counts = [a.in_a, a.in_b, a.in_c];
        for (i, &(item, n)) in r.inputs.iter().enumerate() {
            d.needs.push(MaterialNeed {
                item,
                available: counts.get(i).copied().unwrap_or(0) as u32,
                required: n as u32,
            });
        }
        d.output = Some((
            r.output.0,
            a.out_count as u32,
            ASSEMBLER_MAX_OUTPUT as u32,
            r.output.1 as u32,
        ));
    }
    if let Some(l) = w.labs.get(id) {
        if let Some(t) = l.project {
            if !w.research.can_research(t) {
                d.details.push("Proyecto completado o con requisitos pendientes: elige un proyecto disponible.".into());
            }
        } else {
            d.details
                .push("Sin proyecto asignado: abre investigación y elige uno disponible.".into());
        }
        d.needs.push(MaterialNeed {
            item: ItemType::Circuit,
            available: l.modules as u32,
            required: 1,
        });
    }
    Some(d)
}
#[cfg(test)]
mod tests {
    use super::*;
    use autofact_core::{Dir, RecipeId, SmelterMode};
    #[test]
    fn every_recipe_reports_actual_inventory_and_exact_next_batch() {
        for recipe in RecipeId::ALL {
            let mut w = World::new();
            w.require_power = false;
            let id = w.spawn_assembler(40, 40, Dir::East, recipe);
            for have in 0..=10 {
                let a = w.assemblers.get_mut(id).unwrap();
                a.in_a = have;
                a.in_b = have;
                a.in_c = have;
                let before = w.save_to_string();
                let d = inspect(&w, id).unwrap();
                for (n, &(item, count)) in d.needs.iter().zip(recipe.def().inputs.iter()) {
                    assert_eq!(n.item, item);
                    assert_eq!(n.available, have as u32);
                    assert_eq!(n.required, count as u32);
                    assert_eq!(n.missing(), (count as u32).saturating_sub(have as u32));
                }
                assert_eq!(w.save_to_string(), before);
            }
        }
    }
    #[test]
    fn simultaneous_power_capacity_and_input_failures_remain_visible() {
        let mut w = World::new();
        w.require_power = true;
        let id = w.spawn_assembler(40, 40, Dir::East, RecipeId::CopperWire);
        w.assemblers.get_mut(id).unwrap().out_count = 9;
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.issue, Some(IssueKind::Power));
        assert_eq!(d.needs[0].missing(), 1);
        assert_eq!(d.output.unwrap().1, 9);
        w.disabled_entities.insert(id);
        let d = inspect(&w, id).unwrap();
        assert!(d.manual_pause);
        assert_eq!(d.issue, None);
        assert_eq!(d.needs[0].missing(), 1);
    }
    #[test]
    fn assembler_capacity_boundary_agrees_with_production_system() {
        for recipe in RecipeId::ALL {
            for stored in 0..=10 {
                let mut w = World::new();
                w.require_power = false;
                let id = w.spawn_assembler(40, 40, Dir::East, recipe);
                let a = w.assemblers.get_mut(id).unwrap();
                a.in_a = 10;
                a.in_b = 10;
                a.in_c = 10;
                a.out_count = stored;
                let d = inspect(&w, id).unwrap();
                let blocked = stored.saturating_add(recipe.def().output.1) > ASSEMBLER_MAX_OUTPUT;
                assert_eq!(d.issue == Some(IssueKind::Output), blocked);
                autofact_core::systems::assembler_system(&mut w, 100.);
                assert_eq!(w.assemblers.get(id).unwrap().out_count > stored, !blocked);
            }
        }
    }
    #[test]
    fn smelter_auto_inputs_are_alternatives_and_follow_active_lot() {
        let mut w = World::new();
        w.require_power = false;
        let id = w.spawn_smelter(40, 40, Dir::East, 1.);
        let d = inspect(&w, id).unwrap();
        assert!(d.needs.is_empty());
        assert!(d.details.iter().any(|s| s.contains("alternativas")));
        let m = w.smelters.get_mut(id).unwrap();
        m.active_ore = Some(ItemType::CopperOre);
        m.output_plates = 3;
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.needs[0].item, ItemType::CopperOre);
        assert_eq!(d.output.unwrap().0, ItemType::CopperPlate);
        let m = w.smelters.get_mut(id).unwrap();
        m.mode = SmelterMode::Iron;
        let d = inspect(&w, id).unwrap();
        assert!(d.needs.is_empty());
        assert!(d
            .details
            .iter()
            .any(|s| s.contains("lote activo no admite")));
    }
    #[test]
    fn lab_keeps_project_and_chip_requirement_without_assigning_research() {
        let mut w = World::new();
        w.require_power = false;
        let id = w.spawn_lab(40, 40, Dir::East);
        let before = w.save_to_string();
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.issue, Some(IssueKind::Project));
        assert_eq!(d.needs[0].item, ItemType::Circuit);
        assert_eq!(d.needs[0].missing(), 1);
        assert_eq!(w.save_to_string(), before);
    }
    #[test]
    fn exhausted_and_off_grid_are_both_explained_without_mutation() {
        let mut w = World::new();
        w.require_power = true;
        let id = w.spawn_miner(40, 40, 1., ItemType::Ore);
        w.vein_stock.insert((40, 40), 0);
        let before = w.save_to_string();
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.issue, Some(IssueKind::Power));
        assert!(d.details.iter().any(|s| s.contains("Reserva agotada")));
        assert_eq!(w.save_to_string(), before);
    }
}
#[cfg(test)]
mod power_tests {
    use super::*;
    use autofact_core::Dir;
    #[test]
    fn no_generation_is_diagnosed_from_this_network_not_ev07_main() {
        let mut w = World::new();
        w.require_power = true;
        let id = w.spawn_smelter(40, 40, Dir::East, 1.);
        w.spawn_power_pole(39, 40);
        w.refresh_power();
        let before = w.save_to_string();
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.primary, "Red sin generación");
        assert!(d
            .details
            .iter()
            .any(|t| t.contains("ESTA máquina (39, 40)") && t.contains("capacidad 0.0 MW")));
        assert_eq!(before, w.save_to_string());
    }
    #[test]
    fn tripped_fuse_keeps_own_network_and_does_not_reset_it() {
        let mut w = World::new();
        w.require_power = true;
        let id = w.spawn_smelter(40, 40, Dir::East, 1.);
        w.spawn_power_pole(39, 40);
        w.refresh_power();
        let n = w.power.entity_status[&id].1.unwrap();
        w.power.networks[n].tripped = true;
        w.power
            .entity_status
            .insert(id, (EntityPowerStatus::FuseTripped, Some(n)));
        let d = inspect(&w, id).unwrap();
        assert_eq!(d.primary, "Disyuntor saltado");
        assert!(d.details.iter().any(|t| t.contains("rearma")));
        assert!(w.power.networks[n].tripped);
    }
}
