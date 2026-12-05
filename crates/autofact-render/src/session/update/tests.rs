//! Regression contracts for observable ordering of the frame pipeline.
use super::*;

#[derive(Default)]
struct Memory {
    slot: Option<String>,
    events: Vec<&'static str>,
    fail: bool,
}
impl SaveStorage for Memory {
    fn save(&mut self, data: &str) -> Result<(), String> {
        self.events.push("save");
        if self.fail {
            return Err("synthetic write failure".into());
        }
        self.slot = Some(data.into());
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        self.events.push("load");
        if self.fail {
            return Err("synthetic read failure".into());
        }
        self.slot.clone().ok_or("empty slot".into())
    }
}
fn session() -> Session {
    // Isolate tick/storage ordering from procedural exploration, which also runs at dt=0.
    let mut world = World::demo();
    world.procedural_planet = false;
    Session::new(world, HudConfig::immersive(), 800, 600)
}

#[test]
fn save_happens_before_fixed_ticks() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut memory = Memory::default();
    s.update(
        0.1,
        800,
        600,
        &FrameInput {
            save_pressed: true,
            ..FrameInput::default()
        },
        &mut memory,
    );
    assert_eq!(memory.slot.as_deref(), Some(before.as_str()));
    assert_ne!(s.world.save_to_string(), before);
    assert_eq!(s.sim_time, TICK_DT * 2.0);
}

#[test]
fn simultaneous_save_load_keeps_command_order_then_ticks() {
    let mut s = session();
    let mut memory = Memory::default();
    let mut expected = World::demo();
    expected.procedural_planet = false;
    expected.step(TICK_DT);
    expected.step(TICK_DT);
    s.update(
        0.1,
        800,
        600,
        &FrameInput {
            save_pressed: true,
            load_pressed: true,
            ..FrameInput::default()
        },
        &mut memory,
    );
    assert_eq!(memory.events, ["save", "load"]);
    assert_eq!(s.world.save_to_string(), expected.save_to_string());
}

#[test]
fn frame_delta_is_clamped_before_accumulating_ticks() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut memory = Memory::default();
    s.update(-0.25, 800, 600, &FrameInput::default(), &mut memory);
    assert_eq!(s.world.save_to_string(), before);
    assert_eq!(s.sim_time, 0.0);
    s.update(0.5, 800, 600, &FrameInput::default(), &mut memory);
    assert_eq!(s.sim_time, TICK_DT * 2.0);
}

#[test]
fn pause_command_precedes_ticks_but_not_engineer_movement() {
    let mut s = session();
    let before = s.world.save_to_string();
    let mut memory = Memory::default();
    s.update(
        0.1,
        800,
        600,
        &FrameInput {
            move_x: 1.0,
            toggle_pause_pressed: true,
            ..FrameInput::default()
        },
        &mut memory,
    );
    assert!(s.paused);
    assert!(s.player_vx > 0.0);
    assert_eq!(s.sim_time, 0.0);
    assert_eq!(s.world.save_to_string(), before);
    s.update(
        0.05,
        800,
        600,
        &FrameInput {
            toggle_pause_pressed: true,
            ..FrameInput::default()
        },
        &mut memory,
    );
    assert!(!s.paused);
    assert_eq!(s.sim_time, TICK_DT);
}

#[test]
fn storage_errors_and_invalid_load_do_not_replace_world() {
    for (fail, data) in [(true, ""), (false, "SILO 0 0 7\nUNKNOWN 1\n")] {
        let mut s = session();
        let before = s.world.save_to_string();
        let mut memory = Memory {
            fail,
            slot: Some(data.into()),
            ..Memory::default()
        };
        s.update(
            0.0,
            800,
            600,
            &FrameInput {
                load_pressed: true,
                ..FrameInput::default()
            },
            &mut memory,
        );
        assert_eq!(s.world.save_to_string(), before);
        assert!(s.status.starts_with("Error al cargar:"));
        assert_eq!(memory.events, ["load"]);
    }
}

#[test]
fn successful_load_resets_metrics_before_advancing_loaded_world() {
    let mut s = session();
    let mut memory = Memory::default();
    s.update(0.1, 800, 600, &FrameInput::default(), &mut memory);
    let mut loaded = World::new();
    loaded.load_from_str("SILO 2 0 7\n").unwrap();
    memory.slot = Some(loaded.save_to_string());
    loaded.step(TICK_DT);
    s.update(
        0.05,
        800,
        600,
        &FrameInput {
            load_pressed: true,
            ..FrameInput::default()
        },
        &mut memory,
    );
    assert_eq!(s.sim_time, TICK_DT);
    assert_eq!(s.world.save_to_string(), loaded.save_to_string());
}
