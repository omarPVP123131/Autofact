//! Compatibility and transactional-failure contracts, independent of parser layout.
use super::*;

#[test]
fn unknown_record_preserves_line_number_message_and_original_world() {
    let mut world = World::demo();
    let before = world.save_to_string();
    let error = world
        .load_from_str("# comment\n\nSILO 0 0 7\nUNKNOWN 1\n")
        .unwrap_err();
    assert_eq!(error, "línea 4: instrucción desconocida 'UNKNOWN 1'");
    assert_eq!(world.save_to_string(), before);
}

#[test]
fn invalid_scalar_rejects_the_entire_staged_world() {
    let mut world = World::demo();
    let before = world.save_to_string();
    let error = world
        .load_from_str("SILO 0 0 7\nBELT 8 0 Z none 0\n")
        .unwrap_err();
    assert_eq!(error, "línea 2: dirección inválida 'Z'");
    assert_eq!(world.save_to_string(), before);
}

#[test]
fn incomplete_deferred_truck_does_not_commit_valid_records() {
    let mut world = World::demo();
    let before = world.save_to_string();
    assert_eq!(
        world.load_from_str("SILO 0 0 7\nTRUCK\n").unwrap_err(),
        "TRUCK incompleto"
    );
    assert_eq!(world.save_to_string(), before);
}

#[test]
fn depot_links_resolve_after_all_depots_are_decoded() {
    let mut world = World::new();
    world
        .load_from_str("DEPOT 0 0 E send none 8 0\nDEPOT 8 0 W recv none 0 0\n")
        .unwrap();
    let a = world.depot_at(0, 0).unwrap();
    let b = world.depot_at(8, 0).unwrap();
    assert_eq!(world.depots.get(a).unwrap().target_depot, Some(b));
    assert_eq!(world.depots.get(b).unwrap().target_depot, Some(a));
}

#[test]
fn v11_serialization_and_continued_simulation_remain_canonical() {
    let mut original = World::demo();
    for _ in 0..160 {
        original.step(0.05);
    }
    let text = original.save_to_string();
    assert!(text.starts_with("# Autofact save v11\n"));
    let mut restored = World::new();
    restored.load_from_str(&text).unwrap();
    assert_eq!(restored.save_to_string(), text);
    for _ in 0..20 {
        original.step(0.05);
        restored.step(0.05);
    }
    assert_eq!(restored.save_to_string(), original.save_to_string());
}

#[test]
fn legacy_header_keeps_the_existing_idle_research_policy() {
    let mut source = World::starter_with_seed(4127);
    source.research.active_tech = Some(TechId::ModularLabs);
    source.pod_lab.timer = 2.0;
    let text = source.save_to_string();
    let mut restored = World::new();
    restored.load_from_str(&text).unwrap();
    assert_eq!(restored.research.active_tech, Some(TechId::ModularLabs));
    assert_eq!(restored.pod_lab.timer, 2.0);
    restored
        .load_from_str(&text.replace("save v11", "save v10"))
        .unwrap();
    assert_eq!(restored.research.active_tech, None);
    assert_eq!(restored.pod_lab.timer, 0.0);
}

#[test]
fn truncated_known_record_keeps_the_unknown_instruction_error() {
    let mut world = World::new();
    assert_eq!(
        world.load_from_str("BELT 0\n").unwrap_err(),
        "línea 1: instrucción desconocida 'BELT 0'"
    );
}
