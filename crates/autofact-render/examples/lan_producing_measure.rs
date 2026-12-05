//! Headless producing-factory CPU/network-payload probe, not GUI FPS certification.
use autofact_core::{Dir, ItemType, World};
use autofact_net::{delta::Patch, protocol::encode, Packet, Pose};
use std::time::Instant;
fn percentile(v: &mut [u128], p: usize) -> u128 {
    v.sort_unstable();
    v[(v.len() - 1) * p / 100]
}
fn main() {
    let optimized = std::env::args().nth(1).as_deref() != Some("baseline");
    for lines in [16, 128, 1024] {
        let mut w = World::new();
        w.procedural_planet = false;
        w.require_power = false;
        w.require_veins = false;
        for i in 0..lines {
            let (x, y) = (100 + (i % 32) * 10, 100 + (i / 32) * 4);
            w.spawn_miner(x, y, 0.2, ItemType::Ore);
            w.spawn_belt(x + 1, y, Dir::East);
            w.spawn_smelter(x + 2, y, Dir::East, 0.25);
            w.spawn_belt(x + 4, y, Dir::East);
            w.spawn_belt(x + 5, y, Dir::East);
            w.spawn_silo(x + 6, y);
        }
        for _ in 0..200 {
            w.step(0.05);
        }
        let initial: u32 = w.silos.iter().map(|(_, s)| s.plate_count).sum();
        let decoder = autofact_render::native_replica::Decoder::new();
        let mut replica = World::new();
        let mut encoder = autofact_core::world::ReplicaEncoder::default();
        let mut handoff = vec![];
        let mut old = w.save_to_string();
        let mut parse = vec![];
        let mut serial = vec![];
        let mut sync = vec![];
        let mut tick = vec![];
        let mut bytes = 0;
        let mut full_bytes = 0;
        for i in 0..24 {
            for _ in 0..2 {
                let t = Instant::now();
                w.step(0.05);
                tick.push(t.elapsed().as_micros());
            }
            let t = Instant::now();
            let world = if optimized {
                encoder.encode(&w)
            } else {
                w.save_to_string()
            };
            serial.push(t.elapsed().as_micros());
            let start = Instant::now();
            full_bytes = if optimized {
                autofact_net::protocol::snapshot_size(world.len()).unwrap()
            } else {
                encode(&Packet::Snapshot {
                    topology: 1,
                    tick: i,
                    host: Pose::default(),
                    guest: Pose::default(),
                    paused: false,
                    costs: false,
                    world: world.clone(),
                })
                .unwrap()
                .len()
            };
            let patch = Patch::between(&old, &world).unwrap();
            let patched = patch.apply(&old).unwrap();
            assert_eq!(patched, world);
            let delta = encode(&Packet::Delta {
                topology: 1,
                base_tick: i,
                tick: i + 1,
                host: Pose::default(),
                guest: Pose::default(),
                paused: false,
                costs: false,
                patch,
            })
            .unwrap();
            bytes += if i % 20 != 0 && delta.len() * 5 < full_bytes * 4 {
                delta.len() + 4
            } else {
                full_bytes + 4
            };
            if optimized {
                assert!(decoder.submit(autofact_render::native_replica::Frame {
                    topology: 1,
                    tick: i + 1,
                    host: Pose::default(),
                    guest: Pose::default(),
                    paused: false,
                    costs: false,
                    text: patched.into()
                }));
                sync.push(start.elapsed().as_micros());
                let waited = Instant::now();
                let result = loop {
                    if let Some(v) = decoder.poll() {
                        break v.unwrap();
                    }
                    assert!(waited.elapsed().as_secs() < 10);
                    std::thread::yield_now();
                };
                parse.push(result.parse_us);
                let t = Instant::now();
                if let Some(w) = result.world {
                    replica = w;
                } else if let Some(edits) = result.edits {
                    edits.apply(&mut replica).unwrap();
                }
                handoff.push(t.elapsed().as_micros());
            } else {
                let t = Instant::now();
                replica.load_from_str(&patched).unwrap();
                parse.push(t.elapsed().as_micros());
                sync.push(start.elapsed().as_micros());
                handoff.push(0);
            }
            assert_eq!(replica.save_to_string(), world);
            old = world;
        }
        let plates: u32 = w.silos.iter().map(|(_, s)| s.plate_count).sum();
        assert!(
            plates > initial,
            "factory must produce and deliver plates during samples"
        );
        println!("{{\"optimized\":{optimized},\"lines\":{lines},\"entities\":{},\"delivered_during_samples\":{},\"full_bytes\":{full_bytes},\"modeled_payload_bps\":{},\"tick_p95_us\":{},\"serialize_p95_us\":{},\"parse_p95_us\":{},\"sync_cpu_p95_us\":{},\"handoff_p95_us\":{}}}",w.positions.iter().count(),plates-initial,bytes*10/24,percentile(&mut tick,95),percentile(&mut serial,95),percentile(&mut parse,95),percentile(&mut sync,95),percentile(&mut handoff,95));
    }
}
