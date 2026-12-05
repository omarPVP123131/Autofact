use super::*;
fn loaded(text: &str) -> World {
    let mut w = World::new();
    w.load_from_str(text).unwrap();
    w
}
const MACHINES: &str = "# Autofact save v11\nPLANET 0000000000000001 0\nCONFIG require_power 0\nCONFIG require_veins 0\nMINER 10 10 E 0.2 ore 0\nBELT 11 10 E none 0\nSMELTER2 12 10 E auto none 0.25 0 0 0 0\nBELT 14 10 E none 0\nBELT 15 10 E none 0\nSILO2 16 10 0 0 0 0 0 0 0 0 0\nUNDERGROUND 20 10 E in none 0\nUNDERGROUND 24 10 E exit none 0\nINSERTER 30 10 E none 0 2.2 none\nSPLITTER 32 10 E none 0 none\nASSEMBLER 34 10 1 E wire 0 0 0 0 0 0\nLAB 40 10 E 0 0 10\n";
#[test]
fn cached_writer_is_byte_identical_through_simulation_and_aba() {
    let mut w = loaded(MACHINES);
    let mut cache = ReplicaEncoder::default();
    for _ in 0..120 {
        assert_eq!(cache.encode(&w), w.save_to_string());
        w.step(0.05);
    }
    let old = w.entity_at(11, 10).unwrap();
    w.despawn(old);
    let new = w.spawn_belt(11, 10, Dir::West);
    assert_ne!(old, new);
    assert_eq!(cache.encode(&w), w.save_to_string());
    let _ = cache.encode(&w);
    assert_eq!(cache.formatted, 0);
    assert!(cache.reused > 0);
}
#[test]
fn producing_component_edits_match_full_reader_without_rebuilding_ids() {
    let mut host = loaded(MACHINES);
    let mut old = host.save_to_string();
    let mut guest = loaded(&old);
    let ids: Vec<_> = guest.spatial_entries().map(|(p, id)| (p, id)).collect();
    for _ in 0..160 {
        host.step(0.05);
        let text = host.save_to_string();
        let edits = ReplicaEdits::between(&old, &text)
            .unwrap()
            .expect("stable producing topology");
        edits.apply(&mut guest).unwrap();
        let canonical = loaded(&text);
        assert_eq!(guest.save_to_string(), canonical.save_to_string());
        assert_eq!(guest.spatial_entries().collect::<Vec<_>>(), ids);
        old = text;
    }
    assert!(guest.silos.iter().map(|(_, s)| s.plate_count).sum::<u32>() > 0);
}
#[test]
fn structural_global_or_power_changes_fall_back_without_mutation() {
    let mut w = loaded(MACHINES);
    let old = w.save_to_string();
    w.spawn_belt(50, 50, Dir::North);
    assert!(ReplicaEdits::between(&old, &w.save_to_string())
        .unwrap()
        .is_none());
    let mut w = loaded(MACHINES);
    w.backpack.add(ItemType::Plate, 1);
    assert!(ReplicaEdits::between(&old, &w.save_to_string())
        .unwrap()
        .is_none());
    assert!(
        ReplicaEdits::between(&old, &old.replace("ASSEMBLER 34 10 1", "ASSEMBLER 34 10 2"))
            .unwrap()
            .is_none()
    );
    assert!(
        ReplicaEdits::between("COAL_GEN 0 0 E 1 0 0 0\n", "COAL_GEN 0 0 E 2 0 0 0\n")
            .unwrap()
            .is_none()
    );
}
#[test]
fn batch_validates_all_targets_before_touching_first_component() {
    let old="# Autofact save v11\nPLANET 0000000000000001 0\nBELT 10 10 E none 0\nBELT 11 10 E none 0\n";
    let new = old.replace("E none 0", "W plate 0.5");
    let edits = ReplicaEdits::between(old, &new).unwrap().unwrap();
    let mut w = loaded(old);
    let id = w.entity_at(11, 10).unwrap();
    w.despawn(id);
    let before = w.save_to_string();
    assert!(edits.apply(&mut w).is_err());
    assert_eq!(w.save_to_string(), before);
    assert!(ReplicaEdits::between(old, &new.replace("W plate 0.5", "Z plate 0.5")).is_err());
}
#[test]
fn lab_project_and_standby_survive_component_only_updates() {
    let mut host = loaded("# Autofact save v11\nPLANET 0000000000000001 0\nLAB 10 10 E 2 0 10\n");
    let id = host.entity_at(10, 10).unwrap();
    host.labs.get_mut(id).unwrap().project = Some(TechId::ALL[0]);
    host.disabled_entities.insert(id);
    let old = host.save_to_string();
    let mut guest = loaded(&old);
    host.labs.get_mut(id).unwrap().timer = 0.5;
    let text = host.save_to_string();
    ReplicaEdits::between(&old, &text)
        .unwrap()
        .unwrap()
        .apply(&mut guest)
        .unwrap();
    assert_eq!(guest.save_to_string(), loaded(&text).save_to_string());
}
#[test]
fn cached_globals_terrain_depots_and_power_never_go_stale() {
    let mut w = World::demo();
    let mut cache = ReplicaEncoder::default();
    for _ in 0..8 {
        w.step(0.1);
        assert_eq!(cache.encode(&w), w.save_to_string());
    }
    w.require_power = !w.require_power;
    w.backpack.add(ItemType::Circuit, 3);
    w.spawn_coal_generator(50, 50, Dir::East);
    w.spawn_depot(60, 60, Dir::East);
    assert_eq!(cache.encode(&w), w.save_to_string());
}

#[test]
fn sparse_historical_entity_ids_do_not_allocate_unbounded_cache() {
    let mut w = World::new();
    for _ in 0..MAX_CACHED_SLOTS {
        w.entities.alloc();
    }
    w.spawn_belt(10, 10, Dir::East);
    let mut cache = ReplicaEncoder::default();
    assert_eq!(cache.encode(&w), w.save_to_string());
    assert!(cache.cache.is_empty());
    assert_eq!(cache.formatted, 1);
}

#[test]
fn cache_preserves_signed_zero_canonical_text_identity() {
    let mut w = World::new();
    let id = w.spawn_belt(10, 10, Dir::East);
    let mut cache = ReplicaEncoder::default();
    assert_eq!(cache.encode(&w), w.save_to_string());
    w.belts.get_mut(id).unwrap().progress = -0.0;
    assert_eq!(cache.encode(&w), w.save_to_string());
}
