//! Observation must be behavior-neutral against the pre-r4 source, not merely
//! against a second wrapper of the new observed implementation.
use autofact_core::*;
pub use autofact_core::{components, ecs, grid, power, world};
#[allow(dead_code)]
#[path = "support/systems_r3.rs"]
mod reference;
fn original_step(w: &mut World, dt: f32) {
    w.hand_craft_tick(dt);
    w.power_tick(dt);
    reference::belt_system(w, dt);
    reference::underground_system(w, dt);
    reference::inserter_system(w, dt);
    reference::splitter_system(w);
    reference::assembler_system(w, dt);
    reference::research_system(w, dt);
    reference::smelter_system(w, dt);
    reference::miner_system(w, dt);
    reference::depot_and_truck_system(w, dt);
}
fn load(s: &str) -> World {
    let mut w = World::new();
    w.load_from_str(s).unwrap();
    w
}
fn custom() -> World {
    let mut w = World::new();
    let a = w.spawn_miner_dir(40, 40, Dir::East, 0.05, ItemType::Ore);
    w.resources.insert((40, 40), ItemType::Ore);
    w.vein_stock.insert((40, 40), 40);
    let _b = w.spawn_miner_dir(41, 39, Dir::South, 0.05, ItemType::CopperOre);
    w.resources.insert((41, 39), ItemType::CopperOre);
    w.vein_stock.insert((41, 39), 35);
    w.spawn_belt(41, 40, Dir::East);
    w.spawn_belt(42, 40, Dir::East);
    w.spawn_silo(43, 40);
    let s = w.spawn_smelter(50, 50, Dir::East, 0.10);
    w.smelters.get_mut(s).unwrap().input_ore = 8;
    w.spawn_belt(52, 50, Dir::East);
    w.spawn_belt(52, 51, Dir::East);
    w.spawn_silo(53, 50);
    w.spawn_silo(53, 51);
    let s = w.spawn_smelter(52, 48, Dir::South, 0.10);
    let m = w.smelters.get_mut(s).unwrap();
    m.input_ore = 8;
    m.output_plates = 2;
    for tier in [1, 2, 3] {
        let x = 60 + tier as i32 * 10;
        let a = w.spawn_assembler_tier(x, 60, tier, Dir::East, RecipeId::IronGear);
        let m = w.assemblers.get_mut(a).unwrap();
        m.in_a = 10;
        m.out_count = 3;
        let width = Footprint::for_tier(tier).w as i32;
        for y in 0..width {
            w.spawn_belt(x + width, 60 + y, Dir::East);
            w.spawn_silo(x + width + 1, 60 + y);
        }
    }
    let i = w.spawn_inserter(41, 41, Dir::North, None);
    let ins = w.inserters.get_mut(i).unwrap();
    ins.held = Some(ItemType::Ore);
    ins.swing = 1.;
    w.disabled_entities.insert(a);
    w
}
#[test]
fn observed_and_plain_step_match_original_r3_every_tick_across_worlds_and_edits() {
    for (case, initial) in [World::demo(), World::starter(), custom()]
        .into_iter()
        .enumerate()
    {
        let s = initial.save_to_string();
        let (mut old, mut observed, mut plain) = (load(&s), load(&s), load(&s));
        let mut events = Vec::new();
        for tick in 0..400 {
            for w in [&mut old, &mut observed, &mut plain] {
                if tick == 35 {
                    w.require_power = true;
                }
                if tick == 60 {
                    w.require_power = false;
                }
                if tick == 80 {
                    w.disabled_entities.clear();
                }
                if tick == 110 {
                    if let Some(id) = w.belt_at(41, 40) {
                        let b = w.belts.get_mut(id).unwrap();
                        b.item = Some(ItemType::Ore);
                        b.progress = 0.95;
                    }
                }
                if tick == 150 {
                    if let Some(id) = w.belt_at(41, 40) {
                        w.belts.get_mut(id).unwrap().dir = Dir::South;
                    }
                }
                if tick == 210 {
                    if let Some(id) = w.belt_at(41, 40) {
                        w.belts.get_mut(id).unwrap().dir = Dir::East;
                    }
                }
            }
            let dt = if tick % 17 == 0 { 0.10 } else { TICK_DT };
            original_step(&mut old, dt);
            observed.step_with_belt_transfers(dt, &mut events);
            plain.step(dt);
            assert_eq!(
                old.save_to_string(),
                observed.save_to_string(),
                "observer changed rules case={case} tick={tick}"
            );
            assert_eq!(
                old.save_to_string(),
                plain.save_to_string(),
                "plain wrapper changed rules case={case} tick={tick}"
            );
            for e in &events {
                assert_eq!(
                    observed.belts.get(e.destination).unwrap().item,
                    Some(e.item)
                );
                assert_eq!(observed.positions.get(e.destination), Some(&e.target));
                assert!(observed.positions.get(e.source).is_some());
            }
        }
    }
}
#[test]
fn two_miners_emit_one_fact_from_actual_winner_and_blocked_tick_emits_none() {
    for reverse_creation in [false, true] {
        let mut w = World::new();
        let p = if reverse_creation {
            [(6, 4, Dir::South), (5, 5, Dir::East)]
        } else {
            [(5, 5, Dir::East), (6, 4, Dir::South)]
        };
        for (x, y, d) in p {
            w.spawn_miner_dir(x, y, d, 0.05, ItemType::Ore);
        }
        let dst = w.spawn_belt(6, 5, Dir::East);
        let mut e = Vec::new();
        w.step_with_belt_transfers(TICK_DT, &mut e);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].destination, dst);
        assert_eq!(w.positions.get(e[0].source), Some(&Position { x: 5, y: 5 }));
        assert_eq!(e[0].direction, Dir::East);
        w.step_with_belt_transfers(TICK_DT, &mut e);
        assert!(
            e.is_empty(),
            "ledger must clear; full belt isn't a new transfer"
        );
    }
}
#[test]
fn disabled_first_source_yields_to_other_and_items_are_conserved() {
    let mut w = World::new();
    let a = w.spawn_miner_dir(5, 5, Dir::East, 0.05, ItemType::Ore);
    let b = w.spawn_miner_dir(6, 4, Dir::South, 0.05, ItemType::Ore);
    w.resources.insert((5, 5), ItemType::Ore);
    w.resources.insert((6, 4), ItemType::Ore);
    w.vein_stock.insert((5, 5), 4);
    w.vein_stock.insert((6, 4), 4);
    let dst = w.spawn_belt(6, 5, Dir::East);
    w.disabled_entities.insert(a);
    let mut e = Vec::new();
    w.step_with_belt_transfers(TICK_DT, &mut e);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].source, b);
    assert_eq!(e[0].destination, dst);
    assert_eq!(
        w.vein_stock[&(5, 5)]
            + w.vein_stock[&(6, 4)]
            + u32::from(w.belts.get(dst).unwrap().item.is_some()),
        8
    );
}
#[test]
fn both_furnace_ports_and_all_assembler_tiers_report_only_successful_destinations() {
    for tier in 0..4 {
        let mut w = World::new();
        let (id, width, item) = if tier == 0 {
            let id = w.spawn_smelter(10, 10, Dir::East, 20.);
            w.smelters.get_mut(id).unwrap().output_plates = 2;
            (id, 2, ItemType::Plate)
        } else {
            let id = w.spawn_assembler_tier(10, 10, tier, Dir::East, RecipeId::IronGear);
            w.assemblers.get_mut(id).unwrap().out_count = 4;
            (id, Footprint::for_tier(tier).w as i32, ItemType::IronGear)
        };
        for j in 0..width {
            w.spawn_belt(10 + width, 10 + j, Dir::East);
        }
        let mut e = Vec::new();
        let before = if tier == 0 { 2 } else { 4 };
        w.step_with_belt_transfers(TICK_DT, &mut e);
        let left = if tier == 0 {
            w.smelters.get(id).unwrap().output_plates
        } else {
            w.assemblers.get(id).unwrap().out_count
        };
        assert!(!e.is_empty());
        assert_eq!(e.len() + left as usize, before);
        assert!(e.iter().all(|v| v.source == id && v.item == item));
        let mut unique = e.iter().map(|v| v.destination).collect::<Vec<_>>();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), e.len());
    }
}
#[test]
fn no_events_for_non_belt_destinations_or_a_belt_filled_earlier_by_an_inserter() {
    let mut w = World::new();
    w.spawn_miner_dir(5, 5, Dir::East, 0.05, ItemType::Ore);
    w.spawn_silo(6, 5);
    let mut e = Vec::new();
    w.step_with_belt_transfers(TICK_DT, &mut e);
    assert!(e.is_empty());
    let mut w = World::new();
    w.spawn_miner_dir(5, 5, Dir::East, 0.05, ItemType::Ore);
    w.spawn_belt(6, 5, Dir::East);
    let id = w.spawn_inserter(6, 4, Dir::South, None);
    let i = w.inserters.get_mut(id).unwrap();
    i.held = Some(ItemType::Ore);
    i.swing = 1.;
    w.step_with_belt_transfers(TICK_DT, &mut e);
    assert!(e.is_empty());
}
