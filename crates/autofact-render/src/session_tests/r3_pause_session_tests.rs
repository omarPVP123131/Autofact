use super::*;
struct Sink;
impl SaveStorage for Sink {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("unused".into())
    }
}
#[test]
fn real_pause_input_preserves_accumulator_and_both_portal_cargo_samples() {
    let mut w = World::new();
    let sm = w.spawn_smelter(8, 8, Dir::East, 100.);
    w.smelters.get_mut(sm).unwrap().output_plates = 1;
    let id = w.spawn_belt(10, 8, Dir::East);
    let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1100, 820);
    let p = autofact_core::Position { x: 10, y: 8 };
    s.belt_motion.before_step(&s.world);
    s.world
        .step_with_belt_transfers(TICK_DT, &mut s.belt_transfers);
    s.belt_motion
        .after_step_with_transfers(&s.world, &s.belt_transfers);
    for phase in [0., 0.25, 0.5, 0.75, 0.99] {
        s.acc = phase * TICK_DT;
        let expected = s
            .belt_motion
            .arrival_visual(&s.world, id, p, phase, false)
            .unwrap();
        let saved = s.world.save_to_string();
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                toggle_pause_pressed: true,
                ..Default::default()
            },
            &mut Sink,
        );
        assert!(s.paused);
        for _ in 0..4 {
            s.update(0.02, 1100, 820, &FrameInput::default(), &mut Sink);
        }
        assert_eq!(s.acc, phase * TICK_DT);
        assert_eq!(saved, s.world.save_to_string());
        let frozen = s
            .belt_motion
            .arrival_visual(&s.world, id, p, s.acc / TICK_DT, true)
            .unwrap();
        assert!((expected.x - frozen.x).abs() < 0.00001);
        assert_eq!(expected.y, frozen.y);
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                toggle_pause_pressed: true,
                ..Default::default()
            },
            &mut Sink,
        );
        assert!(!s.paused);
        let resumed = s
            .belt_motion
            .arrival_visual(&s.world, id, p, s.acc / TICK_DT, false)
            .unwrap();
        assert_eq!((resumed.x, resumed.y), (frozen.x, frozen.y));
    }
}
