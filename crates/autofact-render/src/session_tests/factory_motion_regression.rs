use super::*;
#[test]
fn fresh_cost_mode_first_chain_and_expansion_work_without_free_materials() {
    let mut w = World::starter();
    for (kind, x, y, dir) in [
        (BuildKind::Miner, 6, 8, Dir::East),
        (BuildKind::Smelter, 8, 8, Dir::East),
        (BuildKind::Belt, 7, 8, Dir::East),
        (BuildKind::Belt, 10, 8, Dir::South),
        (BuildKind::Belt, 10, 9, Dir::East),
        (BuildKind::Belt, 11, 9, Dir::East),
        (BuildKind::Belt, 12, 9, Dir::South),
        (BuildKind::Belt, 12, 10, Dir::East),
    ] {
        assert!(
            w.build_structure(kind, x, y, dir, BuildMode::Cost).is_ok(),
            "{:?} {},{}",
            kind,
            x,
            y
        );
    }
    assert_eq!(w.backpack.get(ItemType::Plate), 10);
    for _ in 0..1200 {
        w.step(TICK_DT);
    }
    let silo = w.silo_at(13, 10).unwrap();
    assert!(w.silos.get(silo).unwrap().plate_count >= 8);
    for (kind, x, y, dir) in [
        (BuildKind::Miner, 6, 6, Dir::East),
        (BuildKind::Belt, 7, 6, Dir::South),
        (BuildKind::Belt, 7, 7, Dir::South),
    ] {
        assert!(w.build_structure(kind, x, y, dir, BuildMode::Cost).is_ok());
    }
    assert_eq!(w.backpack.get(ItemType::Plate), 0);
    let before = w.silos.get(silo).unwrap().plate_count;
    for _ in 0..600 {
        w.step(TICK_DT);
    }
    assert!(w.silos.get(silo).unwrap().plate_count > before);
}
#[test]
fn machine_visual_clocks_freeze_on_manual_stop_and_reset_on_new_world() {
    let mut w = World::new();
    let id = w.spawn_smelter(8, 8, Dir::East, 100.0);
    w.smelters.get_mut(id).unwrap().input_ore = 20;
    let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1100, 820);
    struct Sink;
    impl SaveStorage for Sink {
        fn save(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn load(&mut self) -> Result<String, String> {
            Err("no save".into())
        }
    }
    let mut storage = Sink;
    for _ in 0..10 {
        s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
    }
    let t = s.machine_motion[&id];
    assert!(t > 0.0);
    s.world.disabled_entities.insert(id);
    for _ in 0..10 {
        s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
    }
    assert_eq!(t, s.machine_motion[&id]);
    s.world.disabled_entities.remove(&id);
    s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
    assert!(s.machine_motion[&id] > t);
    s.reset_metrics();
    assert!(s.machine_motion.is_empty());
}
