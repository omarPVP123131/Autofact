use super::*;
use crate::{factory_motion, hud_feedback, production_diagnosis, HudConfig, Session};
use autofact_core::{Dir, ItemType};

fn source() -> (World, EntityId) {
    let mut w = World::new();
    w.require_power = true;
    w.require_veins = false;
    let id = w.spawn_coal_generator(80, 80, Dir::East);
    w.refresh_power();
    (w, id)
}
fn state(w: &World, id: EntityId) -> GeneratorState {
    inspect(w, id).unwrap().state
}
#[test]
fn coal_wood_and_live_ember_are_alternatives_not_and_requirements() {
    let (mut w, id) = source();
    assert_eq!(state(&w, id), GeneratorState::NoFuel);
    for (coal, wood, timer, expected) in [
        (1, 0, 0., GeneratorState::WaitingDemand),
        (0, 1, 0., GeneratorState::WaitingDemand),
        (0, 0, 1., GeneratorState::Burning),
        (0, 0, 0.0001, GeneratorState::NoFuel),
        (1, 1, 1., GeneratorState::Burning),
    ] {
        let g = w.coal_generators.get_mut(id).unwrap();
        g.coal = coal;
        g.wood = wood;
        g.burn_timer = timer;
        w.refresh_power();
        assert_eq!(state(&w, id), expected);
        let d = production_diagnosis::inspect(&w, id).unwrap();
        assert!(d.needs.is_empty(), "OR fuel must not become two AND needs");
        assert!(d.output.is_none(), "MW capacity is not a stored item");
        assert_eq!(
            d.issue,
            (expected == GeneratorState::NoFuel).then_some(hud_feedback::IssueKind::Input)
        );
    }
}
#[test]
fn manual_pause_precedes_fuse_but_retains_fuel_and_fuse_remedies() {
    let (mut w, id) = source();
    let anchor = inspect(&w, id).unwrap().network.unwrap().anchor_key;
    w.power.tripped_anchors.insert(anchor);
    w.refresh_power();
    assert_eq!(state(&w, id), GeneratorState::Tripped);
    assert_eq!(
        hud_feedback::condition(&w, id).unwrap().issue,
        Some(hud_feedback::IssueKind::Power)
    );
    w.disabled_entities.insert(id);
    w.refresh_power();
    assert_eq!(state(&w, id), GeneratorState::Paused);
    let d = production_diagnosis::inspect(&w, id).unwrap();
    assert!(d.manual_pause && d.issue.is_none());
    let text = d.details.join("\n");
    assert!(text.contains("Carbón O Xeno-Madera"));
    assert!(text.contains("Rearmar la red eléctrica"));
    assert!(hud_feedback::groups(&w)
        .iter()
        .all(|g| !g.cells.contains(&(80, 80))));
}
#[test]
fn source_does_not_use_consumer_status_or_main_network() {
    let (mut w, id) = source();
    w.coal_generators.get_mut(id).unwrap().wood = 2;
    let other = w.spawn_coal_generator(120, 120, Dir::West);
    w.refresh_power();
    let other_anchor = inspect(&w, other).unwrap().network.unwrap().anchor_key;
    w.power.tripped_anchors.insert(other_anchor);
    w.refresh_power();
    assert_eq!(
        w.entity_power_status(id),
        autofact_core::EntityPowerStatus::NoGrid
    );
    assert_eq!(state(&w, id), GeneratorState::WaitingDemand);
    assert_eq!(state(&w, other), GeneratorState::Tripped);
    let text = production_diagnosis::inspect(&w, id)
        .unwrap()
        .details
        .join("\n");
    assert!(text.contains("Red de ESTE generador (80, 80)"));
    assert!(!text.contains("Fuera de la red"));
}
#[test]
fn unrefreshed_network_is_unknown_not_false_generation() {
    let (mut w, id) = source();
    w.coal_generators.get_mut(id).unwrap().coal = 1;
    w.power.node_network.remove(&id);
    assert_eq!(state(&w, id), GeneratorState::NetworkUnknown);
}
#[test]
fn real_wood_burn_load_removal_and_exhaustion_match_core() {
    let (mut w, id) = source();
    w.coal_generators.get_mut(id).unwrap().wood = 1;
    w.spawn_power_pole(82, 80);
    let furnace = w.spawn_smelter(83, 80, Dir::East, 60.);
    w.smelters.get_mut(furnace).unwrap().input_ore = 2;
    w.refresh_power();
    assert_eq!(state(&w, id), GeneratorState::FuelReady);
    w.power_tick(0.25);
    assert_eq!(state(&w, id), GeneratorState::Burning);
    let g = w.coal_generators.get(id).unwrap();
    assert_eq!(g.wood, 0);
    assert_eq!(g.burn_max, 2.);
    let remaining = g.burn_timer;
    w.smelters.get_mut(furnace).unwrap().input_ore = 0;
    w.power_tick(0.25);
    assert!(w.coal_generators.get(id).unwrap().burn_timer < remaining);
    assert_eq!(state(&w, id), GeneratorState::Burning);
    w.power_tick(3.);
    assert_eq!(state(&w, id), GeneratorState::NoFuel);
}
#[test]
fn power_not_required_allows_ignition_without_demand() {
    let (mut w, id) = source();
    w.require_power = false;
    w.coal_generators.get_mut(id).unwrap().wood = 1;
    w.refresh_power();
    assert_eq!(state(&w, id), GeneratorState::FuelReady);
    w.power_tick(0.25);
    assert_eq!(state(&w, id), GeneratorState::Burning);
}
#[test]
fn inspector_alerts_and_status_light_share_diagnosis_without_writing_save() {
    let (mut w, id) = source();
    let before = w.save_to_string();
    for _ in 0..3 {
        assert_eq!(state(&w, id), GeneratorState::NoFuel);
        assert_eq!(
            factory_motion::machine_state(&w, id),
            factory_motion::MachineState::Input
        );
        assert!(hud_feedback::groups(&w)
            .iter()
            .any(|g| g.kind == hud_feedback::IssueKind::Input && g.cells.contains(&(80, 80))));
        assert!(production_diagnosis::inspect(&w, id)
            .unwrap()
            .details
            .join("\n")
            .contains("brasa ya encendida"));
    }
    assert_eq!(w.save_to_string(), before);
    w.coal_generators.get_mut(id).unwrap().wood = 3;
    w.backpack.add(ItemType::Wood, 4);
    w.refresh_power();
    let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1100, 820);
    s.selected_cell = Some((81, 81)); // any footprint cell must resolve the same source
    let before = s.world.save_to_string();
    let ui = s.compute_machine_ui().unwrap();
    assert_eq!(ui.state_badge, "En espera de demanda");
    assert!(ui.detail_a.contains("Madera 3/"));
    assert!(!ui.state_badge.contains("15.0 MW"));
    assert_eq!(s.world.save_to_string(), before);
}
