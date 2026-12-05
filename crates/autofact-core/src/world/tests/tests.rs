use super::*;
use crate::TICK_DT;
#[test]
fn v09_research_needs_explicit_project_and_never_auto_advances() {
    let mut w = World::new();
    assert_eq!(w.research.active_tech, None);
    let id = w.spawn_lab(4, 4, Dir::East);
    w.labs.get_mut(id).unwrap().modules = 8;
    w.pod_lab.modules = 8;
    for _ in 0..100 {
        w.step(0.05);
    }
    assert_eq!(w.labs.get(id).unwrap().modules, 8);
    assert_eq!(w.pod_lab.modules, 8);
    assert_eq!(w.research.total_modules_consumed, 0);
    assert!(w.set_lab_project(id, Some(TechId::ModularLabs)));
    for _ in 0..200 {
        w.step(0.05);
    }
    assert!(w.research.is_unlocked(TechId::ModularLabs));
    assert_eq!(w.labs.get(id).unwrap().project, None);
    assert_eq!(w.research.active_tech, None);
    assert_eq!(w.pod_lab.modules, 8);
    w.labs.get_mut(id).unwrap().modules = 8;
    for _ in 0..100 {
        w.step(0.05);
    }
    assert_eq!(w.labs.get(id).unwrap().modules, 8);
    assert_eq!(w.research.progress[TechId::LogisticNetwork.index()], 0);
}

#[test]
fn v09_labs_have_independent_assignments_shared_progress_and_save() {
    let mut w = World::new();
    w.research.unlock(TechId::ModularLabs);
    let a = w.spawn_lab(4, 4, Dir::East);
    let b = w.spawn_lab(8, 4, Dir::East);
    let c = w.spawn_lab(12, 4, Dir::East);
    for id in [a, b, c] {
        w.labs.get_mut(id).unwrap().modules = 8;
    }
    assert!(w.set_lab_project(a, Some(TechId::LogisticNetwork)));
    assert!(w.set_lab_project(b, Some(TechId::AssemblerMk2)));
    assert!(!w.set_lab_project(c, Some(TechId::OrbitalTransponder)));
    w.step(1.0);
    assert_eq!(w.research.progress[1], 1);
    assert_eq!(w.research.progress[2], 1);
    assert_eq!(w.labs.get(c).unwrap().modules, 8);
    assert!(w.set_lab_project(b, Some(TechId::LogisticNetwork)));
    w.step(1.0);
    assert_eq!(w.research.progress[1], 3);
    assert_eq!(w.research.progress[2], 1);
    w.disabled_entities.insert(a);
    let save = w.save_to_string();
    let mut loaded = World::new();
    loaded.load_from_str(&save).unwrap();
    assert_eq!(loaded.save_to_string(), save);
    let a2 = loaded.lab_at(4, 4).unwrap();
    assert_eq!(
        loaded.labs.get(a2).unwrap().project,
        Some(TechId::LogisticNetwork)
    );
    assert!(loaded.disabled_entities.contains(&a2));
    assert_eq!(
        loaded
            .labs
            .get(loaded.lab_at(12, 4).unwrap())
            .unwrap()
            .project,
        None
    );
}

#[test]
fn v09_completed_project_clears_other_labs_without_wasting_chips() {
    let mut w = World::new();
    let a = w.spawn_lab(4, 4, Dir::East);
    let b = w.spawn_lab(8, 4, Dir::East);
    w.research.progress[0] = 7;
    for id in [a, b] {
        w.labs.get_mut(id).unwrap().modules = 8;
        assert!(w.set_lab_project(id, Some(TechId::ModularLabs)));
    }
    w.pod_lab.modules = 8;
    w.research.active_tech = Some(TechId::ModularLabs);
    w.step(1.5);
    assert_eq!(w.research.progress[0], 8);
    assert_eq!(w.research.active_tech, None);
    assert_eq!(w.pod_lab.modules, 7);
    for id in [a, b] {
        assert_eq!(w.labs.get(id).unwrap().modules, 8);
        assert_eq!(w.labs.get(id).unwrap().project, None);
    }
}

#[test]
fn v09_manual_and_machine_share_finite_stock_and_blocked_output_is_free() {
    let mut w = World::new();
    w.require_veins = true;
    w.resources.insert((4, 4), ItemType::Ore);
    w.vein_stock.insert((4, 4), 3);
    assert!(w.harvest_laser_target(4, 4).is_some());
    assert_eq!(w.vein_remaining(4, 4), 2);
    let miner = w.spawn_miner(4, 4, 0.1, ItemType::Ore);
    for _ in 0..20 {
        w.step(0.05);
    }
    assert_eq!(w.vein_remaining(4, 4), 2);
    let silo = w.spawn_silo(5, 4);
    w.step(0.1);
    assert_eq!(w.vein_remaining(4, 4), 1);
    w.step(0.1);
    assert_eq!(w.vein_remaining(4, 4), 0);
    assert_eq!(w.resource_at(4, 4), None);
    assert_eq!(w.vein_stock.get(&(4, 4)), Some(&0));
    for _ in 0..20 {
        w.step(0.1);
    }
    assert_eq!(w.silos.get(silo).unwrap().count_of(ItemType::Ore), 2);
    assert_eq!(w.backpack.get(ItemType::Ore), 1);
    assert!(w.miners.get(miner).is_some());
    let save = w.save_to_string();
    let mut loaded = World::new();
    loaded.load_from_str(&save).unwrap();
    assert_eq!(loaded.vein_remaining(4, 4), 0);
    assert_eq!(loaded.resource_at(4, 4), None);
    assert_eq!(loaded.save_to_string(), save);
}

#[test]
fn v09_exhausted_procedural_veins_never_regenerate_and_old_saves_are_idle() {
    let mut w = World::starter();
    let (&(x, y), _) = w.resources.iter().next().unwrap();
    w.vein_stock.insert((x, y), 1);
    assert!(w.extract_vein_unit(x, y).is_some());
    let coord = ChunkCoord::from_cell(x, y);
    w.generated_chunks.remove(&coord);
    w.ensure_chunk_generated(coord);
    assert_eq!(w.resource_at(x, y), None);
    let save = w.save_to_string();
    let mut loaded = World::new();
    loaded.load_from_str(&save).unwrap();
    assert_eq!(loaded.resource_at(x, y), None);
    assert_eq!(loaded.vein_stock.get(&(x, y)), Some(&0));
    loaded.research.active_tech = Some(TechId::ModularLabs);
    let old = loaded
        .save_to_string()
        .replace("# Autofact save v11", "# Autofact save v10");
    loaded.load_from_str(&old).unwrap();
    assert_eq!(loaded.research.active_tech, None);
    let mut legacy = World::new();
    legacy
        .load_from_str("# Autofact save v9\nVEIN 4 4 ore\n")
        .unwrap();
    assert_eq!(
        legacy.vein_remaining(4, 4),
        legacy.initial_vein_amount(4, 4)
    );
    legacy.planet_seed = i64::MAX as u64;
    assert!(legacy.initial_vein_amount(i32::MAX, i32::MIN) > 0);
    legacy.planet_seed = u64::MAX;
    assert!(legacy.initial_vein_amount(10, 10) > 0);
}

#[test]
fn v09_machine_deposit_is_compatible_bounded_and_collection_preserves_items() {
    let mut w = World::new();
    let asm = w.spawn_assembler(4, 4, Dir::East, RecipeId::CopperWire);
    w.backpack.add(ItemType::CopperPlate, 30);
    w.backpack.add(ItemType::Wood, 5);
    assert_eq!(w.deposit_backpack_to_machine(asm), 10);
    assert_eq!(w.backpack.get(ItemType::CopperPlate), 20);
    assert_eq!(w.backpack.get(ItemType::Wood), 5);
    w.set_assembler_recipe(asm, RecipeId::IronGear);
    assert_eq!(w.backpack.get(ItemType::CopperPlate), 30);
    let gen = w.spawn_coal_generator(8, 4, Dir::East);
    w.backpack.add(ItemType::Coal, 3);
    assert_eq!(w.deposit_backpack_to_machine(gen), 8);
    assert_eq!(w.collect_entity_to_backpack(gen), 8);
    assert_eq!(w.backpack.get(ItemType::Wood), 5);
    assert_eq!(w.backpack.get(ItemType::Coal), 3);
    let belt = w.spawn_belt(12, 4, Dir::East);
    w.belts.get_mut(belt).unwrap().item = Some(ItemType::Ore);
    assert_eq!(w.collect_entity_to_backpack(belt), 1);
    assert_eq!(w.collect_entity_to_backpack(belt), 0);
    let splitter = w.spawn_splitter(14, 4, Dir::East);
    w.splitters.get_mut(splitter).unwrap().buffer = Some(ItemType::Plate);
    assert_eq!(w.collect_entity_to_backpack(splitter), 1);
    assert_eq!(w.backpack.get(ItemType::Plate), 1);
}

#[test]
fn v09_standby_freezes_production_transport_and_research() {
    let mut w = World::new();
    let sm = w.spawn_smelter(4, 4, Dir::East, 1.0);
    let dest = w.spawn_silo(6, 4);
    {
        let s = w.smelters.get_mut(sm).unwrap();
        s.input_ore = 3;
        s.active_ore = Some(ItemType::Ore);
        s.output_plates = 2;
    }
    let lab = w.spawn_lab(9, 4, Dir::East);
    w.labs.get_mut(lab).unwrap().modules = 8;
    w.set_lab_project(lab, Some(TechId::ModularLabs));
    let belt = w.spawn_belt(14, 4, Dir::East);
    w.belts.get_mut(belt).unwrap().item = Some(ItemType::Wood);
    for id in [sm, lab, belt] {
        w.disabled_entities.insert(id);
    }
    for _ in 0..100 {
        w.step(0.05);
    }
    let s = w.smelters.get(sm).unwrap();
    assert_eq!(s.input_ore, 3);
    assert_eq!(s.output_plates, 2);
    assert_eq!(w.silos.get(dest).unwrap().count_of(ItemType::Plate), 0);
    assert_eq!(w.labs.get(lab).unwrap().modules, 8);
    assert_eq!(w.research.progress[0], 0);
    assert_eq!(w.belts.get(belt).unwrap().progress, 0.0);
    w.disabled_entities.clear();
    for _ in 0..60 {
        w.step(0.05);
    }
    assert!(w.silos.get(dest).unwrap().count_of(ItemType::Plate) > 0);
    assert!(w.research.progress[0] > 0);
}

#[test]
fn smart_chip_from_raw_ores_reserves_chains_saves_and_cancels() {
    let mut w = World::new();
    w.logistic_network_unlocked = false;
    w.backpack.add(ItemType::Ore, 2);
    w.backpack.add(ItemType::CopperOre, 1);
    assert_eq!(w.max_smart_craftable(HandRecipeId::CraftModule), 1);
    assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 1), 1);
    assert!(w.backpack.is_empty());
    assert_eq!(w.hand_craft.queue.len(), 6);
    assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 1), 0);
    w.step(0.7);
    let save = w.save_to_string();
    let mut loaded = World::new();
    loaded.load_from_str(&save).unwrap();
    assert_eq!(loaded.save_to_string(), save);
    for _ in 0..120 {
        loaded.step(0.05);
    }
    assert_eq!(loaded.backpack.get(ItemType::Circuit), 1);
    assert!(loaded.hand_craft.staging.is_empty());
    assert!(loaded.hand_craft.queue.is_empty());
    w.cancel_hand_craft(0, true);
    assert_eq!(
        w.backpack.get(ItemType::Ore) + w.backpack.get(ItemType::Plate),
        2
    );
    assert_eq!(w.backpack.get(ItemType::CopperOre), 1);
    assert!(w.hand_craft.queue.is_empty());
    // Un plan imposible no descuenta recursos.
    let before = w.backpack;
    assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 2), 1);
    assert_eq!(before.get(ItemType::CopperOre), 1);
    w.cancel_hand_craft(0, true);
    assert_eq!(w.backpack, before);
}

#[test]
fn truck_delivery_roundtrip_belt_unload_and_cargo_rescue_v10() {
    let mut w = World::new();
    let h = w.spawn_depot(2, 2, Dir::East);
    let d = w.spawn_depot(20, 2, Dir::East);
    w.depots.get_mut(h).unwrap().storage.add(ItemType::Ore, 50);
    assert!(w.set_depot_target(h, d));
    assert!(!w.set_depot_target(h, h));
    for _ in 0..30 {
        w.step(0.05);
    }
    assert_eq!(w.trucks.iter().count(), 1);
    assert_eq!(w.trucks.iter().next().unwrap().1.cargo.total(), 24);
    let text = w.save_to_string();
    assert!(text.contains("TRUCK"));
    assert!(text.starts_with("# Autofact save v11"));
    let mut loaded = World::new();
    loaded.load_from_str(&text).unwrap();
    assert_eq!(loaded.save_to_string(), text);
    for _ in 0..700 {
        loaded.step(0.05);
    }
    let dest = loaded.depot_at(20, 2).unwrap();
    assert_eq!(
        loaded.depots.get(dest).unwrap().storage.get(ItemType::Ore),
        50
    );
    // Las cintas frontales NO ocupan el muelle de camiones.
    let b = loaded.spawn_belt(22, 2, Dir::East);
    loaded.spawn_belt(23, 2, Dir::East);
    loaded.step(0.05);
    assert_eq!(loaded.belts.get(b).unwrap().item, Some(ItemType::Ore));
    assert!(loaded.truck_dock(dest).is_some());
    // Quitar el destino durante un viaje rescata cada unidad de la flota.
    w.despawn(d);
    let total = w.depots.get(h).unwrap().storage.total() + w.backpack.total();
    assert_eq!(total, 50);
    assert_eq!(w.trucks.iter().count(), 0);
    w.demolish_at(2, 2, BuildMode::Sandbox).unwrap();
    assert_eq!(w.backpack.total(), 50);
}

#[test]
fn truck_astar_avoids_obstacles_prefers_roads_and_never_teleports() {
    let mut w = World::new();
    for x in 2..=14 {
        w.place_slab(x, 7, BuildMode::Sandbox).unwrap();
    }
    let route = w.compute_truck_route((2, 8), (14, 8));
    assert!(route.iter().any(|&(_, y)| y == 7.5));
    w.spawn_silo(8, 7);
    let route = w.compute_truck_route((2, 8), (14, 8));
    assert!(!route
        .iter()
        .any(|&(x, y)| (x.floor() as i32, y.floor() as i32) == (8, 7)));
    let h = w.spawn_depot(2, 2, Dir::East);
    let d = w.spawn_depot(20, 2, Dir::East);
    for x in 0..=7 {
        w.spawn_silo(x, 0);
        w.spawn_silo(x, 6);
    }
    for y in 1..6 {
        w.spawn_silo(0, y);
        w.spawn_silo(7, y);
    }
    w.depots
        .get_mut(h)
        .unwrap()
        .storage
        .add(ItemType::Plate, 24);
    w.set_depot_target(h, d);
    for _ in 0..120 {
        w.step(0.05);
    }
    assert!(w.depots.get(d).unwrap().storage.is_empty());
    let tr = w.trucks.iter().next().unwrap().1;
    assert_eq!(tr.cargo.total(), 24);
    assert!(tr.x < 7.0);
    w.despawn_at(7, 2);
    for _ in 0..200 {
        w.step(0.05);
    }
    assert_eq!(w.depots.get(d).unwrap().storage.get(ItemType::Plate), 24);
}

#[test]
fn depot_filters_capacity_and_inserter_loading_work() {
    let mut w = World::new();
    let d = w.spawn_depot(4, 4, Dir::East);
    w.depots.get_mut(d).unwrap().filter = Some(ItemType::CopperOre);
    let b = w.spawn_belt(3, 4, Dir::East);
    w.belts.get_mut(b).unwrap().item = Some(ItemType::Ore);
    for _ in 0..30 {
        w.step(0.05);
    }
    assert_eq!(w.belts.get(b).unwrap().item, Some(ItemType::Ore));
    w.belts.get_mut(b).unwrap().item = Some(ItemType::CopperOre);
    for _ in 0..30 {
        w.step(0.05);
    }
    assert_eq!(w.depots.get(d).unwrap().storage.total(), 1);
    // Brazo extrae de estación hacia almacén.
    w.spawn_inserter(3, 5, Dir::West, Some(ItemType::CopperOre));
    let s = w.spawn_silo(2, 5);
    for _ in 0..50 {
        w.step(0.05);
    }
    assert_eq!(w.silos.get(s).unwrap().count_of(ItemType::CopperOre), 1);
    w.despawn_at(3, 5);
    let dep = w.depots.get_mut(d).unwrap();
    dep.storage.add(ItemType::CopperOre, DEPOT_MAX_ITEMS);
    w.belts.get_mut(b).unwrap().item = Some(ItemType::CopperOre);
    for _ in 0..30 {
        w.step(0.05);
    }
    assert!(w.belts.get(b).unwrap().item.is_some());
}

#[test]
fn save_load_roundtrip_v3_and_v1_compat() {
    let mut w = World::demo();
    for _ in 0..160 {
        w.step(TICK_DT);
    }
    let saved = w.save_to_string();
    let mut w2 = World::new();
    w2.load_from_str(&saved).expect("load v3");

    assert_eq!(w2.require_veins, w.require_veins);
    assert_eq!(w2.resources.len(), w.resources.len());
    assert_eq!(w2.entities.alive, w.entities.alive);

    for _ in 0..60 {
        w.step(TICK_DT);
        w2.step(TICK_DT);
    }
    let p1: u32 = w.silos.iter().map(|(_, s)| s.plate_count).sum();
    let p2: u32 = w2.silos.iter().map(|(_, s)| s.plate_count).sum();
    assert!(p1 > 0, "el mundo demo debe producir placas refinadas");
    assert_eq!(
        p1, p2,
        "la simulación post-carga debe ser 100% determinista"
    );

    let v1_text = "# Autofact save v1\nMINER 0 0 0.5 ore\nBELT 1 0 E ore 0.5\nSILO 2 0 7\n";
    let mut w_v1 = World::new();
    w_v1.load_from_str(v1_text).expect("load v1");
    assert_eq!(w_v1.entities.alive, 3);
    let sid = w_v1.silo_at(2, 0).unwrap();
    assert_eq!(w_v1.silos.get(sid).unwrap().total(), 7);
}

#[test]
fn smelter_2x2_footprint_blocks_all_four_cells_and_cleans_up() {
    let mut w = World::new();
    let sm = w
        .try_spawn_smelter(10, 10, Dir::East, 1.0)
        .expect("spawn 2x2");
    assert_eq!(w.entities.alive, 1);
    assert_eq!(w.spatial_entries().count(), 1);

    // Las 4 celdas (10,10), (11,10), (10,11), (11,11) deben apuntar a `sm`
    for dy in 0..2 {
        for dx in 0..2 {
            assert_eq!(w.smelter_at(10 + dx, 10 + dy), Some(sm));
            assert_eq!(
                w.try_spawn_belt(10 + dx, 10 + dy, Dir::East),
                Err(PlaceError::Occupied(sm))
            );
        }
    }
    // Otra fundición 2x2 solapada parcialmente en (9,9) también debe bloquearse
    assert_eq!(
        w.try_spawn_smelter(9, 9, Dir::East, 1.0),
        Err(PlaceError::Occupied(sm))
    );

    // Demoler haciendo clic en la esquina inferior-derecha (11,11) libera las 4 celdas
    assert_eq!(w.despawn_at(11, 11), Some(sm));
    assert_eq!(w.entities.alive, 0);
    for dy in 0..2 {
        for dx in 0..2 {
            assert!(!w.is_occupied(10 + dx, 10 + dy));
        }
    }
}

#[test]
fn smelter_and_directional_splitter_balance_1_to_2_and_1_to_3() {
    let mut w = World::new();
    // Minero -> Cinta -> Fundición 2x2 -> Cinta -> Splitter -> 3 Silos (Izq, Frente, Der)
    w.spawn_miner(0, 0, 0.4, ItemType::Ore);
    w.spawn_belt(1, 0, Dir::East);
    w.spawn_smelter(2, 0, Dir::East, 0.5);
    w.spawn_belt(4, 0, Dir::East);
    w.spawn_belt(4, 1, Dir::North); // reencamina boca inferior hacia (4,0)
    w.spawn_splitter(5, 0, Dir::East);

    let s_left = w.spawn_silo(5, -1);
    let s_front = w.spawn_silo(6, 0);
    let s_right = w.spawn_silo(5, 1);

    for _ in 0..400 {
        w.step(TICK_DT);
    }

    let c_l = w.silos.get(s_left).unwrap().plate_count;
    let c_f = w.silos.get(s_front).unwrap().plate_count;
    let c_r = w.silos.get(s_right).unwrap().plate_count;
    assert!(
        c_l >= 8 && c_f >= 8 && c_r >= 8,
        "debe producir abundantes placas"
    );
    // En reparto round-robin 1:1:1 la diferencia máxima entre ramas nunca supera 1 item
    assert!((c_l as i32 - c_f as i32).abs() <= 1);
    assert!((c_f as i32 - c_r as i32).abs() <= 1);
    assert_eq!(w.silos.get(s_left).unwrap().ore_count, 0);
}

#[test]
fn spatial_index_prevents_overlap_and_cleans_on_despawn() {
    let mut w = World::new();
    w.require_veins = true;
    assert_eq!(
        w.try_spawn_miner(5, 5, Dir::East, 0.5, ItemType::Ore),
        Err(PlaceError::MissingResourceVein)
    );
    w.set_resource(5, 5, ItemType::Ore);
    let m = w
        .try_spawn_miner(5, 5, Dir::South, 0.5, ItemType::Ore)
        .unwrap();
    assert_eq!(
        w.try_spawn_belt(5, 5, Dir::East),
        Err(PlaceError::Occupied(m))
    );
    assert_eq!(w.despawn_at(5, 5), Some(m));
    assert!(w.try_spawn_belt(5, 5, Dir::West).is_ok());
}

#[test]
fn belt_throughput_is_100_percent_independent_of_build_order() {
    let mut w_fwd = World::new();
    w_fwd.spawn_miner(0, 0, 0.5, ItemType::Ore);
    for x in 1..=10 {
        w_fwd.spawn_belt(x, 0, Dir::East);
    }
    w_fwd.spawn_silo(11, 0);

    let mut w_rev = World::new();
    w_rev.spawn_silo(11, 0);
    for x in (1..=10).rev() {
        w_rev.spawn_belt(x, 0, Dir::East);
    }
    w_rev.spawn_miner(0, 0, 0.5, ItemType::Ore);

    for _ in 0..300 {
        w_fwd.step(TICK_DT);
        w_rev.step(TICK_DT);
    }

    let s_fwd = w_fwd
        .silos
        .get(w_fwd.silo_at(11, 0).unwrap())
        .unwrap()
        .total();
    let s_rev = w_rev
        .silos
        .get(w_rev.silo_at(11, 0).unwrap())
        .unwrap()
        .total();
    assert_eq!(s_fwd, s_rev);
    assert!(s_fwd >= 19);
}

#[test]
fn closed_belt_loop_rotates_without_deadlock() {
    let mut w = World::new();
    let b_n = w.spawn_belt(0, 0, Dir::East);
    let b_e = w.spawn_belt(1, 0, Dir::South);
    let b_s = w.spawn_belt(1, 1, Dir::West);
    let b_w = w.spawn_belt(0, 1, Dir::North);

    w.belts.get_mut(b_n).unwrap().item = Some(ItemType::Ore);
    w.belts.get_mut(b_n).unwrap().progress = 1.0;
    w.belts.get_mut(b_e).unwrap().item = Some(ItemType::Plate);
    w.belts.get_mut(b_e).unwrap().progress = 1.0;
    w.belts.get_mut(b_s).unwrap().item = Some(ItemType::Ore);
    w.belts.get_mut(b_s).unwrap().progress = 1.0;
    w.belts.get_mut(b_w).unwrap().item = Some(ItemType::Plate);
    w.belts.get_mut(b_w).unwrap().progress = 1.0;

    w.step(TICK_DT);

    assert_eq!(w.belts.get(b_e).unwrap().item, Some(ItemType::Ore));
    assert_eq!(w.belts.get(b_s).unwrap().item, Some(ItemType::Plate));
    assert_eq!(w.belts.get(b_w).unwrap().item, Some(ItemType::Ore));
    assert_eq!(w.belts.get(b_n).unwrap().item, Some(ItemType::Plate));
}

#[test]
fn miners_extract_in_all_four_directions() {
    for dir in [Dir::North, Dir::East, Dir::South, Dir::West] {
        let mut w = World::new();
        w.require_veins = true;
        w.set_resource(0, 0, ItemType::Ore);
        w.spawn_miner_dir(0, 0, dir, 0.5, ItemType::Ore);
        let (dx, dy) = dir.delta();
        w.spawn_belt(dx, dy, dir);
        w.spawn_silo(dx * 2, dy * 2);

        for _ in 0..60 {
            w.step(TICK_DT);
        }
        let sid = w.silo_at(dx * 2, dy * 2).unwrap();
        assert!(w.silos.get(sid).unwrap().total() >= 3);
    }
}

#[test]
fn cost_mode_spends_rotates_free_and_refunds_plates() {
    let mut w = World::new();
    w.require_veins = true;
    w.set_resource(2, 2, ItemType::Ore);

    let s1 = w.spawn_silo(0, 0);
    let s2 = w.spawn_silo(0, 1);
    w.silos.get_mut(s1).unwrap().plate_count = 6;
    w.silos.get_mut(s2).unwrap().plate_count = 10;
    assert_eq!(w.total_plates_in_silos(), 16);

    // Minero fuera de veta falla sin gastar placas
    assert_eq!(
        w.build_structure(BuildKind::Miner, 5, 5, Dir::East, BuildMode::Cost),
        Err(PlaceError::MissingResourceVein)
    );
    assert_eq!(w.total_plates_in_silos(), 16);

    // Fundición 2×2 cuesta 12 -> quedan 4 placas repartidas limpiamente
    let sm_id = w
        .build_structure(BuildKind::Smelter, 4, 4, Dir::East, BuildMode::Cost)
        .unwrap();
    assert_eq!(w.total_plates_in_silos(), 4);
    assert_eq!(w.kind_of(sm_id), Some(BuildKind::Smelter));

    // Minero cuesta 8 pero solo quedan 4 -> InsufficientPlates
    assert_eq!(
        w.build_structure(BuildKind::Miner, 2, 2, Dir::East, BuildMode::Cost),
        Err(PlaceError::InsufficientPlates {
            needed: 8,
            available: 4
        })
    );

    // Cinta cuesta 1 -> quedan 3 placas; girarla en el sitio cuesta 0 y conserva el ítem
    let b_id = w
        .build_structure(BuildKind::Belt, 6, 4, Dir::East, BuildMode::Cost)
        .unwrap();
    assert_eq!(w.total_plates_in_silos(), 3);
    w.belts.get_mut(b_id).unwrap().item = Some(ItemType::Plate);
    let b_same = w
        .build_structure(BuildKind::Belt, 6, 4, Dir::South, BuildMode::Cost)
        .unwrap();
    assert_eq!(b_id, b_same);
    assert_eq!(w.total_plates_in_silos(), 3);
    assert_eq!(w.belts.get(b_id).unwrap().dir, Dir::South);
    assert_eq!(w.belts.get(b_id).unwrap().item, Some(ItemType::Plate));

    // Demoler cualquier celda de la Fundición 2×2 reembolsa las 12 placas -> 15 placas
    let dem = w.demolish_at(5, 5, BuildMode::Cost);
    assert_eq!(dem, Some((BuildKind::Smelter, 12)));
    assert_eq!(w.total_plates_in_silos(), 15);
}

#[test]
fn starter_world_bootstraps_smelting_line_in_cost_mode() {
    let mut w = World::starter();
    assert!(!w.logistic_network_unlocked);
    assert_eq!(w.backpack.get(ItemType::Plate), 36);
    assert_eq!(w.total_plates_in_silos(), 0);

    // Con las 36 placas iniciales en la Mochila construimos:
    // Minero en (6,7) [8] + cinta (7,7) [1] + Fundición 2×2 en (8,7) [12] + 6 cintas al Silo (13,10) [6]
    w.build_structure(BuildKind::Miner, 6, 7, Dir::East, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 7, 7, Dir::East, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Smelter, 8, 7, Dir::East, BuildMode::Cost)
        .unwrap();
    // Bocas frontales (10,7) y (10,8) bajan hacia (13,10)
    w.build_structure(BuildKind::Belt, 10, 7, Dir::South, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 10, 8, Dir::South, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 10, 9, Dir::South, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 10, 10, Dir::East, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 11, 10, Dir::East, BuildMode::Cost)
        .unwrap();
    w.build_structure(BuildKind::Belt, 12, 10, Dir::East, BuildMode::Cost)
        .unwrap();

    // Gastamos: 8 + 1 + 12 + 6 = 27 placas de la Mochila -> quedan 9 placas en Mochila
    assert_eq!(w.backpack.get(ItemType::Plate), 9);

    // Simulamos 25 segundos (500 ticks): el Silo acumula placas nuevas
    for _ in 0..500 {
        w.step(TICK_DT);
    }
    assert!(w.total_plates_in_silos() >= 12);

    // Con `logistic_network_unlocked == false`, el jugador recoge del Silo a la Mochila (`[G]` / UI)
    let sid = w.silo_at(13, 10).unwrap();
    let collected = w.collect_entity_to_backpack(sid);
    assert!(collected >= 12);
    assert_eq!(w.total_plates_in_silos(), 0);
    assert_eq!(w.backpack.get(ItemType::Plate), 9 + collected);
}

#[test]
fn copper_auto_smelter_and_multi_input_assembler_chain() {
    let mut w = World::new();
    w.require_veins = true;
    w.set_resource(0, 0, ItemType::CopperOre);

    // Minero sobre veta de Cobre (auto-detecta CopperOre al usar build_structure o spawn_miner)
    let m_cu = w
        .build_structure(BuildKind::Miner, 0, 0, Dir::East, BuildMode::Sandbox)
        .unwrap();
    assert_eq!(w.miners.get(m_cu).unwrap().output, ItemType::CopperOre);
    w.miners.get_mut(m_cu).unwrap().interval = 0.40;

    w.spawn_belt(1, 0, Dir::East);
    // Fundición 2×2 en (2,0..3,1) en modo Auto detecta CopperOre -> produce CopperPlate!
    let sm = w.spawn_smelter(2, 0, Dir::East, 0.50);
    w.spawn_belt(4, 0, Dir::East);
    w.spawn_belt(4, 1, Dir::North);

    // Ensambladora #1 en (5,0..6,1): `1 CopperPlate -> 2 CopperWire`
    w.spawn_assembler(5, 0, Dir::East, RecipeId::CopperWire);
    w.spawn_belt(7, 0, Dir::East);
    w.spawn_belt(7, 1, Dir::North);

    // Silo lateral en (8, 3) con IronGear alimentado por Inserter hacia Ensambladora #2 en (8,0..9,1)
    let gear_silo = w.spawn_silo(8, 3);
    w.silos
        .get_mut(gear_silo)
        .unwrap()
        .add_item(ItemType::IronGear, 20);
    w.spawn_inserter(8, 2, Dir::North, Some(ItemType::IronGear));

    // Ensambladora #2 en (8,0..9,1): `1 IronGear + 2 CopperWire -> 1 Circuit (Módulo Mk.1)`
    w.spawn_assembler(8, 0, Dir::East, RecipeId::TelemetryModule);
    w.spawn_belt(10, 0, Dir::East);
    w.spawn_belt(10, 1, Dir::North);
    let tech_silo = w.spawn_silo(11, 0);

    for _ in 0..500 {
        w.step(TICK_DT);
    }

    assert_eq!(
        w.smelters.get(sm).unwrap().active_ore,
        Some(ItemType::CopperOre)
    );
    let circuits = w.silos.get(tech_silo).unwrap().count_of(ItemType::Circuit);
    assert!(
        circuits >= 4,
        "esperaba al menos 4 Módulos Mk.1 ensamblados, obtuvo {}",
        circuits
    );

    // Si bloqueamos la Fundición a Solo Hierro (`SmelterMode::Iron`), devuelve el lote de Cobre a la Mochila y rechaza más Cobre
    w.set_smelter_mode(sm, SmelterMode::Iron);
    assert_eq!(w.smelters.get(sm).unwrap().mode, SmelterMode::Iron);
    assert_eq!(w.smelters.get(sm).unwrap().active_ore, None);
}

#[test]
fn progressive_backpack_economy_and_multi_material_assembler_cost() {
    let mut w = World::new();
    w.logistic_network_unlocked = false;
    let silo = w.spawn_silo(0, 0);
    w.silos.get_mut(silo).unwrap().add_item(ItemType::Plate, 20);
    w.silos
        .get_mut(silo)
        .unwrap()
        .add_item(ItemType::CopperPlate, 10);

    // Sin Red Logística desbloqueada, tener materiales en el Silo NO alcanza si la Mochila está vacía
    assert_eq!(
        w.build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost),
        Err(PlaceError::InsufficientPlates {
            needed: 10,
            available: 0
        })
    );

    // Si cargamos solo Placas Fe en la Mochila, falta Cobre (`InsufficientResource { CopperPlate }`)
    w.backpack.add(ItemType::Plate, 12);
    assert_eq!(
        w.build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost),
        Err(PlaceError::InsufficientResource {
            item: ItemType::CopperPlate,
            needed: 6,
            available: 0
        })
    );

    // Al recoger del Silo cercano (`collect_nearby_to_backpack`), ya podemos construir la Ensambladora Mk.1!
    let moved = w.collect_nearby_to_backpack(1, 1, 2);
    assert_eq!(moved, 30);
    let asm = w
        .build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost)
        .unwrap();
    assert_eq!(w.kind_of(asm), Some(BuildKind::Assembler));
    assert_eq!(w.backpack.get(ItemType::Plate), 22);
    assert_eq!(w.backpack.get(ItemType::CopperPlate), 4);

    // Demoler devuelve `10 Plate + 6 CopperPlate = 16` unidades a la Mochila
    assert_eq!(
        w.demolish_at(2, 2, BuildMode::Cost),
        Some((BuildKind::Assembler, 16))
    );
    assert_eq!(w.backpack.get(ItemType::Plate), 32);
    assert_eq!(w.backpack.get(ItemType::CopperPlate), 10);
}

#[test]
fn demo_world_produces_circuits_and_saves_v5_losslessly() {
    let mut w = World::demo();
    for _ in 0..420 {
        w.step(TICK_DT);
    }
    let tech_silo = w.silo_at(24, 8).unwrap();
    let circuits = w.silos.get(tech_silo).unwrap().count_of(ItemType::Circuit);
    assert!(
        circuits >= 2,
        "World::demo() debe ensamblar Módulos de Telemetría Mk.1 en vivo (obtuvo {})",
        circuits
    );

    let saved = w.save_to_string();
    assert!(saved.starts_with("# Autofact save v11"));
    let mut w2 = World::new();
    w2.load_from_str(&saved).unwrap();
    assert_eq!(w2.save_to_string(), saved);
}

#[test]
fn underground_belt_auto_pairs_and_crosses_under_belts_and_smelter() {
    let mut w = World::new();
    w.spawn_miner(0, 0, 0.35, ItemType::Ore);
    w.spawn_belt(1, 0, Dir::East);

    // Colocamos Entrada en (2,0) con build_structure -> auto-infiere Entrada (!is_exit)
    let ug_in = w
        .build_structure(BuildKind::Underground, 2, 0, Dir::East, BuildMode::Sandbox)
        .unwrap();
    assert!(!w.undergrounds.get(ug_in).unwrap().is_exit);

    // Entre (3,0)..(5,0) cruzamos una cinta perpendicular Y una Fundición 2×2 entera!
    let cross_belt = w.spawn_belt(3, 0, Dir::South);
    w.belts.get_mut(cross_belt).unwrap().item = Some(ItemType::Plate);
    w.spawn_smelter(4, 0, Dir::North, 1.0); // ocupa (4,0), (5,0), (4,1), (5,1)

    // Colocamos segunda Cinta Subterránea en (6,0) (span = 4 <= UNDERGROUND_MAX_SPAN = 5) -> auto-infiere Salida!
    let ug_out = w
        .build_structure(BuildKind::Underground, 6, 0, Dir::East, BuildMode::Sandbox)
        .unwrap();
    assert!(w.undergrounds.get(ug_out).unwrap().is_exit);
    assert_eq!(
        w.find_underground_exit(Position { x: 2, y: 0 }, Dir::East),
        Some((ug_out, 4))
    );

    let silo = w.spawn_silo(7, 0);
    for _ in 0..160 {
        w.step(TICK_DT);
    }
    // El mineral cruzó limpiamente por debajo sin contaminar la fundición superior ni chocar con la cinta perpendicular
    assert!(w.silos.get(silo).unwrap().ore_count >= 10);
    assert_eq!(
        w.smelters
            .get(w.smelter_at(4, 0).unwrap())
            .unwrap()
            .input_ore,
        0
    );
}

#[test]
fn inserter_extracts_with_filter_and_side_loads_smelter() {
    let mut w = World::new();
    // Silo mixto en (0, 2) con 10 minerales y 10 placas
    let src_silo = w.spawn_silo(0, 2);
    w.silos.get_mut(src_silo).unwrap().ore_count = 10;
    w.silos.get_mut(src_silo).unwrap().plate_count = 10;

    // Brazo 1 en (1, 2) mirando al Este con filtro `Ore` carga lateralmente una Fundición 2×2 en (2, 1)..(3, 2)
    w.spawn_inserter(1, 2, Dir::East, Some(ItemType::Ore));
    let sm = w.spawn_smelter(2, 1, Dir::East, 0.4);

    // Brazo 2 en (4, 1) mirando al Este con filtro `Plate` extrae directamente las placas terminadas de la Fundición hacia un Silo en (5, 1)
    w.spawn_inserter(4, 1, Dir::East, Some(ItemType::Plate));
    let dst_silo = w.spawn_silo(5, 1);

    for _ in 0..320 {
        w.step(TICK_DT);
    }

    // El silo fuente perdió mineral (extraído por Brazo 1 con filtro Ore), pero conservó intactas sus 10 placas!
    assert_eq!(w.silos.get(src_silo).unwrap().plate_count, 10);
    assert!(w.silos.get(src_silo).unwrap().ore_count < 5);
    // La fundición fundió el mineral y el Brazo 2 depositó las placas refinadas en `dst_silo`
    let _ = sm;
    assert!(w.silos.get(dst_silo).unwrap().plate_count >= 5);
    assert_eq!(w.silos.get(dst_silo).unwrap().ore_count, 0);
}

#[test]
fn splitter_filter_left_separates_mixed_belt_cleanly() {
    let mut w = World::new();
    let sp = w.spawn_splitter(5, 5, Dir::East);
    w.splitters.get_mut(sp).unwrap().filter_left = Some(ItemType::Plate);

    let s_left = w.spawn_silo(5, 4); // North = dir.ccw() -> solo Placas!
    let s_front = w.spawn_silo(6, 5); // East = dir -> Mineral
    let s_right = w.spawn_silo(5, 6); // South = dir.cw() -> Mineral

    let feed = w.spawn_belt(4, 5, Dir::East);
    for i in 0..20 {
        w.belts.get_mut(feed).unwrap().item = Some(if i % 2 == 0 {
            ItemType::Plate
        } else {
            ItemType::Ore
        });
        w.belts.get_mut(feed).unwrap().progress = 1.0;
        w.step(TICK_DT);
        w.step(TICK_DT);
    }

    assert_eq!(w.silos.get(s_left).unwrap().plate_count, 10);
    assert_eq!(w.silos.get(s_left).unwrap().ore_count, 0);
    assert_eq!(
        w.silos.get(s_front).unwrap().ore_count + w.silos.get(s_right).unwrap().ore_count,
        10
    );
    assert_eq!(w.silos.get(s_front).unwrap().plate_count, 0);
    assert_eq!(w.silos.get(s_right).unwrap().plate_count, 0);
}

#[test]
fn ev07_belt_research_unlocks_modular_labs_and_daisy_chain_unlocks_logistic_net() {
    let mut w = World::starter();
    assert!(!w.research.is_unlocked(TechId::ModularLabs));
    assert!(!w.logistic_network_unlocked);

    // En Cost mode, construir un Lab antes de investigarlo devuelve `TechLocked`
    w.backpack.add(ItemType::CopperPlate, 20);
    assert_eq!(
        w.build_structure(BuildKind::Lab, 10, 4, Dir::East, BuildMode::Cost),
        Err(PlaceError::TechLocked(TechId::ModularLabs))
    );
    // Tampoco se puede construir encima de la cápsula EV-07 (-4..=-1, 8..=11)
    assert_eq!(
        w.build_structure(BuildKind::Belt, -1, 9, Dir::West, BuildMode::Sandbox),
        Err(PlaceError::ReservedByPod)
    );

    assert!(w.research.select_tech(TechId::ModularLabs));
    // Etapa 1: alimentar 8 Módulos de Telemetría Mk.1 por cinta en (0,9) -> EV-07 (-1,9)
    let silo = w.spawn_silo(2, 9);
    w.silos
        .get_mut(silo)
        .unwrap()
        .add_item(ItemType::Circuit, 8);
    w.spawn_inserter(1, 9, Dir::West, Some(ItemType::Circuit));
    w.spawn_belt(0, 9, Dir::West);

    for _ in 0..420 {
        w.step(TICK_DT);
    }

    // EV-07 absorbió los 8 módulos y desbloqueó `ModularLabs`, avanzando automáticamente a `LogisticNetwork`!
    assert!(w.research.is_unlocked(TechId::ModularLabs));
    assert_eq!(w.research.active_tech, None);

    // Etapa 2: ahora `BuildKind::Lab` se puede construir en Cost mode, alimentado con 1 Poste Eléctrico `(12, 6)` desde `EV-07`, y encadenar Lab #1 -> Brazo -> Lab #2!
    w.build_structure(BuildKind::PowerPole, 12, 6, Dir::East, BuildMode::Cost)
        .unwrap();
    let lab1 = w
        .build_structure(BuildKind::Lab, 10, 4, Dir::East, BuildMode::Cost)
        .unwrap();
    w.spawn_inserter(12, 4, Dir::East, Some(ItemType::Circuit));
    let lab2 = w
        .build_structure(BuildKind::Lab, 13, 4, Dir::East, BuildMode::Cost)
        .unwrap();

    assert!(w.set_lab_project(lab1, Some(TechId::LogisticNetwork)));
    assert!(w.set_lab_project(lab2, Some(TechId::LogisticNetwork)));
    // Cargamos módulos en Lab #1 desde la mochila -> el brazo pasará excedentes al Lab #2 y ambos investigarán en paralelo!
    w.backpack.add(ItemType::Circuit, 15);
    assert_eq!(w.deposit_backpack_to_lab(lab1), 8);
    for _ in 0..240 {
        w.step(TICK_DT);
        if w.backpack.get(ItemType::Circuit) > 0 {
            w.deposit_backpack_to_lab(lab1);
        }
    }
    let _ = lab2;
    assert!(w.research.is_unlocked(TechId::LogisticNetwork));
    assert!(w.logistic_network_unlocked);
}

#[test]
fn assembler_mk2_upgrade_expands_3x3_and_saves_v6_losslessly() {
    let mut w = World::demo();
    w.research.unlock(TechId::AssemblerMk2);
    w.backpack.add(ItemType::Plate, 30);
    w.backpack.add(ItemType::CopperPlate, 30);

    let asm_id = w
        .build_structure(BuildKind::Assembler, 2, 0, Dir::East, BuildMode::Cost)
        .unwrap();
    assert_eq!(w.footprint_of(asm_id), Footprint::TWO);
    w.upgrade_assembler_mk2(asm_id, BuildMode::Cost).unwrap();
    assert_eq!(w.footprint_of(asm_id), Footprint::THREE);
    assert_eq!(w.assemblers.get(asm_id).unwrap().tier, 2);
    assert_eq!(w.entity_at(4, 2), Some(asm_id));

    let saved = w.save_to_string();
    assert!(saved.starts_with("# Autofact save v11"));
    let mut loaded = World::new();
    loaded.load_from_str(&saved).unwrap();
    assert!(loaded.research.is_unlocked(TechId::AssemblerMk2));
    let loaded_asm = loaded.assembler_at(4, 2).unwrap();
    assert_eq!(loaded.assemblers.get(loaded_asm).unwrap().tier, 2);
    assert!(loaded.lab_at(26, 7).is_some());
    assert!(loaded.lab_at(26, 10).is_some());
}

#[test]
fn open_planet_chunks_seed_coal_mining_and_ficsit_slabs_work_deterministically() {
    let mut w_a = World::starter_with_seed(0xCAFE_BABE_1234_5678);
    let mut w_b = World::starter_with_seed(0xCAFE_BABE_1234_5678);
    let w_other = World::starter_with_seed(0x9999_1111_2222_3333);

    // 1) Misma semilla produce exactamente el mismo mapa planetario incluso en chunks lejanos `(3, -2)`
    w_a.ensure_chunks_around(3 * 32 + 10, -2 * 32 + 10, 1);
    w_b.ensure_chunks_around(3 * 32 + 10, -2 * 32 + 10, 1);
    assert_eq!(w_a.resources, w_b.resources);
    assert_ne!(w_a.resources, w_other.resources);

    // 2) Existen vetas procedurales de Carbón Antracita accesibles cerca de la Zona Cero
    let coal_cell = w_a
        .resources
        .iter()
        .find(|(_, &it)| it == ItemType::Coal)
        .map(|(&pos, _)| pos)
        .expect("debe existir al menos una veta procedural de Carbón");
    assert_eq!(
        w_a.place_slab(coal_cell.0, coal_cell.1, BuildMode::Cost),
        Err(PlaceError::CannotPaveVein)
    );

    // 3) Extraer Carbón con un Minero -> Cinta -> Brazo con filtro `Coal` -> Silo
    let (cx, cy) = coal_cell;
    // Limpiar posible veta adyacente para colocar cinta/brazo/silo/poste/generador de prueba limpia
    w_a.remove_resource(cx + 1, cy);
    w_a.remove_resource(cx + 2, cy);
    w_a.remove_resource(cx + 3, cy);
    w_a.remove_resource(cx + 1, cy - 1);
    for dy in -3..=-2 {
        for dx in 0..=1 {
            w_a.remove_resource(cx + dx, cy + dy);
        }
    }
    w_a.spawn_miner_dir(cx, cy, Dir::East, 0.4, ItemType::Coal);
    w_a.spawn_belt(cx + 1, cy, Dir::East);
    w_a.spawn_inserter(cx + 2, cy, Dir::East, Some(ItemType::Coal));
    let coal_silo = w_a.spawn_silo(cx + 3, cy);
    // Alimentar el puesto remoto de Carbón con su propio Poste `7×7` + Generador Térmico local
    w_a.spawn_power_pole(cx + 1, cy - 1);
    let local_gen = w_a.spawn_coal_generator(cx, cy - 3, Dir::South);
    w_a.coal_generators.get_mut(local_gen).unwrap().coal = 4;
    w_a.refresh_power();

    // 4) Pavimentar Losa FICSIT gasta 1 Placa Fe (incluso debajo de una cinta ya colocada!) y levantarla reembolsa 1 Placa Fe
    let plates_before = w_a.backpack.get(ItemType::Plate);
    assert_eq!(w_a.place_slab(cx + 1, cy, BuildMode::Cost), Ok(true));
    assert!(w_a.has_slab(cx + 1, cy));
    assert_eq!(w_a.backpack.get(ItemType::Plate), plates_before - 1);
    // Repavimentar la misma celda cuesta 0
    assert_eq!(w_a.place_slab(cx + 1, cy, BuildMode::Cost), Ok(false));
    assert!(w_a.remove_slab(cx + 1, cy, BuildMode::Cost));
    assert!(!w_a.has_slab(cx + 1, cy));
    assert_eq!(w_a.backpack.get(ItemType::Plate), plates_before);

    for _ in 0..160 {
        w_a.step(TICK_DT);
    }
    assert!(w_a.silos.get(coal_silo).unwrap().count_of(ItemType::Coal) >= 3);
}

#[test]
fn power_grid_ev07_poles_coal_generators_and_satisfactory_fuse_work_deterministically() {
    let mut w = World::starter();
    assert!(w.require_power);

    // 1) EV-07 aporta 15.0 MW en la red 0
    assert_eq!(w.power.networks[0].capacity_mw, EV07_REACTOR_MW);
    assert!(!w.power.networks[0].tripped);

    // 2) Un Minero colocado lejos sin poste (`(20, 11)`) queda `NoGrid` y no extrae hasta tender catenarias
    let far_miner = w.spawn_miner_dir(20, 11, Dir::West, 0.5, ItemType::Ore);
    w.spawn_silo(19, 11);
    w.refresh_power();
    assert_eq!(w.entity_power_status(far_miner), EntityPowerStatus::NoGrid);
    for _ in 0..40 {
        w.step(TICK_DT);
    }
    assert_eq!(w.total_ore_in_silos(), 0);

    // Tendemos 2 Postes Eléctricos desde `(6, 9)` -> `(13, 9)` -> `(19, 9)` (`<= 10` celdas c/u)
    w.spawn_power_pole(13, 9);
    w.spawn_power_pole(19, 9);
    w.refresh_power();
    assert_eq!(w.entity_power_status(far_miner), EntityPowerStatus::Powered);
    for _ in 0..40 {
        w.step(TICK_DT);
    }
    assert!(w.total_ore_in_silos() >= 2);

    // 3) Sobrecarga deliberada (> 15.0 MW): 3 Ensambladoras Mk.2 activas (`3 × 7.0 MW = 21.0 MW > 15.0 MW`) disparan el Disyuntor!
    for i in 0..3 {
        let aid = w.spawn_assembler_tier(11 + i * 3, 5, 2, Dir::South, RecipeId::CopperWire);
        w.assemblers.get_mut(aid).unwrap().in_a = 6;
    }
    w.step(TICK_DT);
    assert!(
        w.power.networks[0].tripped,
        "debe saltar el disyuntor al pedir > 15 MW"
    );
    assert_eq!(
        w.entity_power_status(far_miner),
        EntityPowerStatus::FuseTripped
    );

    // 4) Conectamos un Generador Térmico de Carbón (`+15.0 MW` -> `30.0 MW` totales) alimentado por cinta y rearmamos el fusible!
    let gen_id = w.spawn_coal_generator(16, 11, Dir::North);
    let feed_belt = w.spawn_belt(15, 11, Dir::East);
    w.belts.get_mut(feed_belt).unwrap().item = Some(ItemType::Coal);
    w.belts.get_mut(feed_belt).unwrap().progress = 1.0;
    // Las cintas mecánicas (`0 MW`) entregan Carbón al generador incluso durante el apagón!
    w.step(TICK_DT);
    assert_eq!(w.coal_generators.get(gen_id).unwrap().coal, 1);

    assert!(w.reset_power_fuse_at(13, 9));
    assert!(!w.power.networks[0].tripped);
    assert!((w.power.networks[0].capacity_mw - 30.0).abs() < 0.01);

    // 5) Guardado y carga `.map` v9 preserva Postes, Generadores y estado eléctrico sin pérdida
    let saved = w.save_to_string();
    assert!(saved.starts_with("# Autofact save v11\n"));
    let mut w2 = World::new();
    w2.load_from_str(&saved).unwrap();
    assert!(w2.require_power);
    assert!((w2.power.networks[0].capacity_mw - 30.0).abs() < 0.01);
    assert_eq!(w2.power_poles.iter().count(), w.power_poles.iter().count());
    assert_eq!(w2.coal_generators.iter().count(), 1);
}

#[test]
fn phase35_pioneer_laser_flora_wrecks_handcraft_and_v9_save() {
    let mut w = World::starter();
    assert_eq!(w.backpack.get(ItemType::Plate), 36);
    assert!(!w.pod_cargo.is_empty());

    // 1) Láser Extractor sobre veta de Hierro `(4, 6)` y Cobre `(19, 4)` (extracción manual infinita)
    assert_eq!(
        w.laser_target_at(4, 6),
        Some(LaserTarget::Vein(ItemType::Ore))
    );
    let (_, ore_loot) = w.harvest_laser_target(4, 6).unwrap();
    assert_eq!(ore_loot.get(ItemType::Ore), 1);
    assert_eq!(w.backpack.get(ItemType::Ore), 1);
    let _ = w.harvest_laser_target(19, 4).unwrap();
    assert_eq!(w.backpack.get(ItemType::CopperOre), 1);

    // 2) Desmantelar el Resto Orbital cercano `(5, 21)`: bloquea construcción hasta cosecharse con Láser!
    assert_eq!(
        w.laser_target_at(5, 21),
        Some(LaserTarget::Prop(PropKind::OrbitalWreck))
    );
    assert_eq!(
        w.build_structure(BuildKind::Belt, 5, 21, Dir::East, BuildMode::Cost),
        Err(PlaceError::BlockedByProp(PropKind::OrbitalWreck))
    );
    let (_, wreck_loot) = w.harvest_laser_target(5, 21).unwrap();
    assert!(wreck_loot.get(ItemType::Plate) >= 4);
    assert!(wreck_loot.get(ItemType::IronGear) >= 2);
    assert_eq!(w.laser_target_at(5, 21), None);

    // 3) Reclamar Bodega de Emergencia de `EV-07` (`[G]` cerca de `(-1, 9)`)
    let claimed = w.collect_nearby_to_backpack(0, 9, 2);
    assert!(claimed >= 40);
    assert!(w.pod_cargo.is_empty());
    assert!(w.backpack.get(ItemType::Wood) >= 8);

    // 4) Taller Portátil (`HandCraftQueue`): fundir `Mena Fe -> Placa Fe`, cancelar con reembolso y quemar `Xeno-Madera` en Generador Térmico
    let plates_before = w.backpack.get(ItemType::Plate);
    assert_eq!(w.enqueue_hand_craft(HandRecipeId::SmeltIron, 1), 1);
    assert_eq!(w.backpack.get(ItemType::Ore), 0);
    // Cancelar devuelve el mineral al 100 %
    assert_eq!(w.cancel_hand_craft(0, true), 1);
    assert_eq!(w.backpack.get(ItemType::Ore), 1);
    // Re-encolar y completar en ticks deterministas
    assert_eq!(w.enqueue_hand_craft(HandRecipeId::SmeltIron, 1), 1);
    for _ in 0..20 {
        w.step(TICK_DT);
    }
    assert_eq!(w.backpack.get(ItemType::Plate), plates_before + 1);
    assert_eq!(w.hand_craft.completed_seq, 1);

    // 5) Generador Térmico funciona también con `Xeno-Madera` (`15.0 MW`) y Poste acepta `2 Madera + 2 Bobina`
    let gen_id = w.spawn_coal_generator(8, 9, Dir::North);
    w.backpack.set(ItemType::Coal, 0); // forzar carga de Xeno-Madera
    let loaded_wood = w.deposit_backpack_to_generator(gen_id);
    assert!(loaded_wood >= 4);
    assert!((w.power.networks[0].capacity_mw - 30.0).abs() < 0.01);

    // 6) Persistencia `.map` v9 preserva `CLEARED_PROPS`, `POD_CARGO`, `HAND_CRAFT` y `Wood` en generador
    w.backpack.add(ItemType::Wood, 4);
    assert_eq!(w.enqueue_hand_craft(HandRecipeId::CharWood, 1), 1);
    let saved = w.save_to_string();
    assert!(saved.starts_with("# Autofact save v11\n"));
    assert!(saved.contains("CLEARED_PROPS 0 0"));
    assert!(saved.contains("HAND_CRAFT"));
    let mut w2 = World::new();
    w2.load_from_str(&saved).unwrap();
    assert_eq!(w2.laser_target_at(5, 21), None);
    assert_eq!(w2.hand_craft.total_queued(), 1);
    let gen_id2 = w2.coal_generator_at(8, 9).unwrap();
    assert_eq!(
        w2.coal_generators.get(gen_id2).unwrap().wood,
        w.coal_generators.get(gen_id).unwrap().wood
    );
}
