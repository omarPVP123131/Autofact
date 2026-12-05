//! Reproducible byte/timing probe, not a frame-rate or WAN performance certification.
use autofact_core::{Dir, World};
use autofact_net::{delta::Patch, protocol::encode, Packet, Pose};
use std::time::Instant;
fn main() {
    for n in [100, 1000, 5000] {
        let mut w = World::new();
        w.procedural_planet = false;
        let mut ids = Vec::new();
        for i in 0..n {
            ids.push(w.spawn_belt(100 + i % 100, 100 + i / 100, Dir::East));
        }
        let old = w.save_to_string();
        for id in ids.iter().take(10) {
            w.belts.get_mut(*id).unwrap().dir = Dir::North;
        }
        let start = Instant::now();
        let world = w.save_to_string();
        let serialize_us = start.elapsed().as_micros();
        let full = encode(&Packet::Snapshot {
            topology: 1,
            tick: 2,
            host: Pose::default(),
            guest: Pose::default(),
            paused: false,
            costs: false,
            world: world.clone(),
        })
        .unwrap();
        let start = Instant::now();
        let patch = Patch::between(&old, &world).unwrap();
        assert_eq!(patch.apply(&old).unwrap(), world);
        let changes = patch.changes.len();
        let delta = encode(&Packet::Delta {
            topology: 1,
            base_tick: 1,
            tick: 2,
            host: Pose::default(),
            guest: Pose::default(),
            paused: false,
            costs: false,
            patch,
        })
        .unwrap();
        let delta_us = start.elapsed().as_micros();
        assert!(delta.len() * 5 < full.len() * 4);
        println!("{{\"belts\":{n},\"changed_lines\":{changes},\"full_bytes\":{},\"delta_bytes\":{},\"serialize_us\":{serialize_us},\"delta_build_check_us\":{delta_us}}}",full.len(),delta.len());
    }
}
