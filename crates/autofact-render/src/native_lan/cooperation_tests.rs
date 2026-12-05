use super::*;
use autofact_core::{ItemType, RecipeId, TechId};
use autofact_net::Command;
fn session() -> Session {
    let mut w = crate::World::new();
    w.procedural_planet = false;
    w.require_power = false;
    Session::new(w, HudConfig::immersive(), 800, 600)
}
#[test]
fn project_cas_prerequisites_and_host_tick_control_shared_progress() {
    let mut s = session();
    s.selected_cell = Some((70, 80));
    s.world.research.active_tech = None;
    let start = Command::Research {
        kind: 0,
        x: -4,
        y: 8,
        expected: 255,
        tech: 0,
    };
    assert!(cooperation::apply(&mut s, start));
    assert!(!cooperation::apply(&mut s, start));
    let before = s.world.save_to_string();
    assert!(!cooperation::apply(
        &mut s,
        Command::Research {
            kind: 0,
            x: -4,
            y: 8,
            expected: 0,
            tech: 2
        }
    ));
    assert_eq!(s.world.save_to_string(), before);
    s.world.backpack.add(ItemType::Circuit, 8);
    let load = Command::Machine {
        operation: cooperation::MODULES,
        kind: 0,
        x: -4,
        y: 8,
    };
    assert!(cooperation::apply(&mut s, load));
    assert!(!cooperation::apply(&mut s, load));
    assert_eq!(s.world.backpack.get(ItemType::Circuit), 0);
    assert_eq!(s.world.pod_lab.modules, 8);
    assert_eq!(s.world.research.progress[0], 0);
    for _ in 0..1000 {
        s.world.step(0.05);
    }
    assert!(s.world.research.is_unlocked(TechId::ModularLabs));
    assert_eq!(s.selected_cell, Some((70, 80)));
    assert!(!cooperation::apply(
        &mut s,
        Command::Research {
            kind: 0,
            x: 40,
            y: 40,
            expected: 255,
            tech: 0
        }
    ));
}
#[test]
fn lab_project_stop_and_modules_are_targeted_and_conserve_shared_stock() {
    let mut s = session();
    s.world.research.unlock(TechId::ModularLabs);
    let a = s.world.spawn_lab(10, 10, crate::Dir::East);
    let b = s.world.spawn_lab(20, 20, crate::Dir::East);
    let start = Command::Research {
        kind: 9,
        x: 10,
        y: 10,
        expected: 255,
        tech: 1,
    };
    assert!(cooperation::apply(&mut s, start));
    assert!(!cooperation::apply(&mut s, start));
    assert!(s.world.labs.get(b).unwrap().project.is_none());
    s.world.backpack.add(ItemType::Circuit, 9);
    let load = Command::Machine {
        operation: 1,
        kind: 9,
        x: 10,
        y: 10,
    };
    assert!(cooperation::apply(&mut s, load));
    assert!(!cooperation::apply(&mut s, load));
    assert_eq!(s.world.labs.get(a).unwrap().modules, 8);
    assert_eq!(s.world.backpack.get(ItemType::Circuit), 1);
    let stop = Command::Research {
        kind: 9,
        x: 10,
        y: 10,
        expected: 1,
        tech: 255,
    };
    assert!(cooperation::apply(&mut s, stop));
    assert!(!cooperation::apply(&mut s, stop));
    assert!(s.world.labs.get(a).unwrap().project.is_none());
    assert_eq!(s.world.labs.get(a).unwrap().modules, 8);
}
#[test]
fn upgrades_obey_authority_costs_and_fuel_never_spends_twice() {
    let mut s = session();
    s.build_mode = crate::BuildMode::Cost;
    s.world.backpack = Default::default();
    s.world.pod_cargo = Default::default();
    let id = s
        .world
        .spawn_assembler(10, 10, crate::Dir::East, RecipeId::IronGear);
    let upgrade = Command::Machine {
        operation: 2,
        kind: 7,
        x: 10,
        y: 10,
    };
    let before = s.world.save_to_string();
    assert!(!cooperation::apply(&mut s, upgrade));
    assert_eq!(s.world.save_to_string(), before);
    s.world.research.unlock(TechId::AssemblerMk2);
    s.world.backpack.add(ItemType::Plate, 12);
    s.world.backpack.add(ItemType::CopperPlate, 10);
    assert!(cooperation::apply(&mut s, upgrade));
    assert!(!cooperation::apply(&mut s, upgrade));
    assert_eq!(s.world.assemblers.get(id).unwrap().tier, 2);
    assert_eq!(s.world.backpack.get(ItemType::Plate), 0);
    let g = s.world.spawn_coal_generator(30, 30, crate::Dir::East);
    s.world.backpack.add(ItemType::Coal, 8);
    let fuel = Command::Machine {
        operation: 3,
        kind: 11,
        x: 30,
        y: 30,
    };
    assert!(cooperation::apply(&mut s, fuel));
    assert!(!cooperation::apply(&mut s, fuel));
    assert_eq!(s.world.coal_generators.get(g).unwrap().coal, 8);
    assert_eq!(s.world.backpack.get(ItemType::Coal), 0);
    let before = s.world.save_to_string();
    assert!(!cooperation::apply(
        &mut s,
        Command::Machine {
            operation: 3,
            kind: 9,
            x: 30,
            y: 30
        }
    ));
    assert!(!cooperation::apply(
        &mut s,
        Command::Machine {
            operation: 4,
            kind: 6,
            x: 90,
            y: 90
        }
    ));
    assert_eq!(s.world.save_to_string(), before);
}
