use super::*;
/// Explicit opt-in CPU diagnostic; never part of game startup or the test gate.
/// Not a graphics throughput benchmark. Run isolated with --release --ignored.
#[test]
#[ignore]
fn isolated_motion_cpu_profile() {
    use std::hint::black_box;
    use std::time::Instant;
    struct Sink;
    impl SaveStorage for Sink {
        fn save(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn load(&mut self) -> Result<String, String> {
            Err("no save".into())
        }
    }
    let mut s = Session::new(World::demo(), HudConfig::maximal(), 1100, 820);
    let mut sink = Sink;
    let input = FrameInput::default();
    let mut scene = Vec::new();
    let mut update = std::time::Duration::ZERO;
    let mut pack = update;
    for i in 0..1200 {
        let t = Instant::now();
        s.update(TICK_DT, 1100, 820, &input, &mut sink);
        if i >= 200 {
            update += t.elapsed();
        }
        let t = Instant::now();
        s.pack_3d_scene(2048., &mut scene);
        if i >= 200 {
            pack += t.elapsed();
        }
        black_box(&scene);
    }
    eprintln!(
        "MOTION_CPU_PROFILE update_us={:.3} pack3d_us={:.3} frames=1000",
        update.as_secs_f64() * 1000.,
        pack.as_secs_f64() * 1000.
    );
    // Microprofile the history alone, with no world stepping cost included.
    for loaded in [false, true] {
        let mut w = World::new();
        for y in 0..40 {
            for x in 0..50 {
                let id = w.spawn_belt(x, y, Dir::East);
                if loaded {
                    let b = w.belts.get_mut(id).unwrap();
                    b.item = Some(ItemType::Ore);
                    b.progress = 0.5;
                }
            }
        }
        let before = w.save_to_string();
        let mut m = factory_motion::BeltMotion::default();
        let t = Instant::now();
        for _ in 0..500 {
            m.before_step(black_box(&w));
            m.after_step(black_box(&w));
        }
        eprintln!(
            "MOTION_CPU_PROFILE history_2000_loaded={} tick_us={:.3}",
            loaded,
            t.elapsed().as_secs_f64() * 2000.
        );
        assert_eq!(before, w.save_to_string());
    }
}
