use super::*;
use crate::factory_motion::{machine_state, MachineState as S};
use autofact_core::{Dir, RecipeId};
#[test]
fn signal_diagnosis_lights_and_inspector_share_priority_without_mutation() {
    let mut w = World::new();
    let id = w.spawn_assembler(20, 20, Dir::East, RecipeId::IronGear);
    for (input, output, disabled, power, state) in [
        (0, 0, false, false, S::Input),
        (2, 0, false, false, S::Ready),
        (2, 20, false, false, S::Output),
        (0, 20, true, true, S::Disabled),
        (0, 20, false, true, S::Power),
    ] {
        w.require_power = power;
        if disabled {
            w.disabled_entities.insert(id);
        } else {
            w.disabled_entities.remove(&id);
        }
        let a = w.assemblers.get_mut(id).unwrap();
        a.in_a = input;
        a.out_count = output;
        w.step(0.);
        let before = w.save_to_string();
        assert_eq!(machine_state(&w, id), state);
        for paused in [false, true] {
            let s = inspect(&w, id, paused).unwrap();
            assert_eq!(s.globally_paused, paused);
            if state == S::Ready {
                assert_eq!(
                    s.label,
                    if paused {
                        "Pausa global"
                    } else {
                        "Lista según requisitos"
                    }
                );
            } else {
                assert_eq!(
                    s.label,
                    crate::hud_feedback::condition(&w, id).unwrap().label
                );
            }
        }
        assert_eq!(w.save_to_string(), before);
    }
}
#[test]
fn signal_supported_entities_and_pause_are_not_fake_production_claims() {
    let mut w = World::new();
    let miner = w.spawn_miner(20, 20, 1., autofact_core::ItemType::Ore);
    let silo = w.spawn_silo(30, 20);
    let belt = w.spawn_belt(32, 20, Dir::East);
    w.require_veins = true;
    assert_eq!(machine_state(&w, miner), S::Resource);
    assert!(inspect(&w, miner, false).unwrap().label.contains("Veta"));
    assert!(inspect(&w, silo, false).is_none() && inspect(&w, belt, false).is_none());
    let a = w.spawn_assembler(40, 20, Dir::East, RecipeId::IronGear);
    w.assemblers.get_mut(a).unwrap().in_a = 2;
    let ready = inspect(&w, a, false).unwrap();
    let paused = inspect(&w, a, true).unwrap();
    assert_ne!(ready.color, paused.color);
    assert_eq!(paused.label, "Pausa global");
    w.disabled_entities.insert(a);
    assert_ne!(inspect(&w, a, false).unwrap().color, ready.color);
}
