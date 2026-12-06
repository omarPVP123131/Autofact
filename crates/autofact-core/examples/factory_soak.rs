//! Bounded synthetic endurance/conservation probe. Not GUI time, FPS or physical certification.
use autofact_core::{Dir, ItemType as I, RecipeId, World, TICK_DT};
use std::{fs, path::PathBuf, time::Instant};
const LINES: i32 = 32;
const TICKS: usize = 12_000;
fn units_item(item: I) -> u64 {
    match item {
        I::Ore | I::Plate => 1,
        I::IronGear => 2,
        _ => panic!("unexpected item in iron-only fixture"),
    }
}
fn units(w: &World) -> u64 {
    let mut n = 0;
    for item in [I::Ore, I::Plate, I::IronGear] {
        n += units_item(item)
            * (w.backpack.get(item) as u64
                + w.silos
                    .iter()
                    .map(|(_, s)| s.count_of(item) as u64)
                    .sum::<u64>());
    }
    for (_, b) in w.belts.iter() {
        if let Some(item) = b.item {
            n += units_item(item);
        }
    }
    for (_, s) in w.smelters.iter() {
        n += s.input_ore as u64 + s.output_plates as u64;
    }
    for (_, a) in w.assemblers.iter() {
        n += a.in_a as u64 + 2 * a.out_count as u64;
    }
    n
}
fn factory() -> World {
    let mut w = World::new();
    w.procedural_planet = false;
    w.require_power = false;
    w.require_veins = false;
    w.logistic_network_unlocked = false;
    for i in 0..LINES {
        let y = 4 + i * 4;
        w.spawn_miner(6, y, 0.25, I::Ore);
        w.spawn_belt(7, y, Dir::East);
        w.spawn_smelter(8, y, Dir::East, 1.25);
        w.spawn_belt(10, y, Dir::East);
        w.spawn_belt(11, y, Dir::East);
        w.spawn_assembler(12, y, Dir::East, RecipeId::IronGear);
        w.spawn_belt(14, y, Dir::East);
        if i > 0 {
            w.spawn_silo(15, y);
        }
    }
    w.spawn_assembler(20, 4, Dir::East, RecipeId::IronGear); // Deliberate missing-input case.
    w
}
fn main() {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("explicit fresh output directory"),
    );
    assert!(!dir.exists(), "never overwrite evidence");
    fs::create_dir_all(&dir).unwrap();
    let start = Instant::now();
    let mut w = factory();
    fs::write(dir.join("initial.map"), w.save_to_string()).unwrap();
    let initial = units(&w);
    let mut mined = 0u64;
    let mut events = Vec::new();
    let mut reloads = 0;
    let mut checkpoints = Vec::new();
    let mut recovered = false;
    for tick in 1..=TICKS {
        w.step_with_belt_transfers(TICK_DT, &mut events);
        mined += events
            .iter()
            .filter(|e| w.miners.get(e.source).is_some())
            .map(|e| {
                assert_eq!(e.item, I::Ore);
                1u64
            })
            .sum::<u64>();
        assert_eq!(
            units(&w),
            initial + mined,
            "material conservation at tick {tick}"
        );
        if tick == 3000 {
            let a = w.assemblers.get(w.assembler_at(12, 4).unwrap()).unwrap();
            assert_eq!(a.out_count, 10, "first lane must really back up");
            fs::write(dir.join("blocked.map"), w.save_to_string()).unwrap();
            w.spawn_silo(15, 4);
            recovered = true;
        }
        if tick % 1200 == 0 {
            let saved = w.save_to_string();
            let mut loaded = World::new();
            loaded.load_from_str(&saved).unwrap();
            assert_eq!(
                loaded.save_to_string(),
                saved,
                "immediate roundtrip at {tick}"
            );
            assert_eq!(units(&loaded), initial + mined);
            w = loaded;
            reloads += 1;
            let stored: u64 = w
                .silos
                .iter()
                .map(|(_, s)| s.count_of(I::IronGear) as u64)
                .sum();
            checkpoints.push(format!(
                "{{\"tick\":{tick},\"iron_units\":{},\"mined\":{mined},\"stored_gears\":{stored}}}",
                units(&w)
            ));
        }
    }
    assert!(recovered);
    let id = w.entity_at(15, 4).unwrap();
    assert!(
        w.silos.get(id).unwrap().count_of(I::IronGear) > 0,
        "repaired lane delivers"
    );
    let starved = w.assemblers.get(w.assembler_at(20, 4).unwrap()).unwrap();
    assert_eq!((starved.in_a, starved.out_count), (0, 0));
    assert!(
        w.silos.iter().all(|(_, s)| s.count_of(I::IronGear) > 0),
        "every productive lane delivers"
    );
    fs::write(dir.join("final.map"), w.save_to_string()).unwrap();
    let report=format!("{{\"passed\":true,\"scenario\":\"synthetic iron-only factory, power/veins off\",\"lines\":{LINES},\"entities_final\":{},\"ticks\":{TICKS},\"simulated_seconds\":600,\"wall_seconds\":{:.3},\"reloads\":{reloads},\"material_checks\":{TICKS},\"mined_iron_units\":{mined},\"final_iron_units\":{},\"repaired_lane_delivers\":true,\"starved_lane_stays_empty\":true,\"checkpoints\":[{}],\"limits\":[\"not 10 minutes of human play or native wall time\",\"not physical GPU/FPS/audio/Windows or LAN validation\",\"conservation ledger assumes miners deliver directly onto belts in this fixture\"]}}\n",w.positions.iter().count(),start.elapsed().as_secs_f64(),units(&w),checkpoints.join(","));
    fs::write(dir.join("resultados.json"), &report).unwrap();
    print!("{report}");
}
