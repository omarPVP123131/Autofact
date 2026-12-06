//! Deterministic mixed-input trace for mechanical update refactors, not a gameplay oracle.
//! Uses only synthetic worlds and in-memory saves. Requires a new empty output directory.
use autofact_core::World;
use autofact_render::{FrameInput, HudConfig, SaveStorage, Session, MINIMAP_H, MINIMAP_W};
use std::{fmt::Write, fs, path::PathBuf};

#[derive(Default)]
struct Memory {
    data: Option<String>,
    fail: bool,
    events: Vec<String>,
}
impl SaveStorage for Memory {
    fn save(&mut self, data: &str) -> Result<(), String> {
        self.events
            .push(format!("save:{}:{}", data.len(), self.fail));
        if self.fail {
            return Err("synthetic write failure".into());
        }
        self.data = Some(data.into());
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        self.events.push(format!("load:{}", self.fail));
        if self.fail {
            return Err("synthetic read failure".into());
        }
        self.data.clone().ok_or("synthetic empty slot".into())
    }
}
fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("explicit empty output directory"),
    );
    fs::create_dir_all(&root).unwrap();
    assert!(
        fs::read_dir(&root).unwrap().next().is_none(),
        "use an empty directory"
    );
    for scenario in 0..3 {
        let world = if scenario == 0 {
            World::demo()
        } else {
            World::starter_with_seed(4127 + scenario)
        };
        let mut s = Session::new(world, HudConfig::from_preset("immersive"), 800, 600);
        if scenario != 1 {
            s.enable_3d_camera(800, 600);
        }
        s.canvas_hotbar_enabled = scenario == 1;
        let mut memory = Memory::default();
        let mut trace = String::new();
        for frame in 0..160 {
            let phase = frame % 40;
            let input = FrameInput {
                toggle_first_person_pressed: false,
                move_x: if phase < 12 {
                    0.7
                } else if phase < 18 {
                    -1.0
                } else {
                    0.0
                },
                move_y: if phase < 8 { 0.4 } else { 0.0 },
                mouse_pos: if phase == 39 {
                    None
                } else {
                    Some((280.0 + phase as f32 * 4.0, 210.0 + (frame % 7) as f32 * 9.0))
                },
                left_down: (8..14).contains(&phase),
                left_pressed: phase == 8,
                right_down: (20..25).contains(&phase) || phase == 28,
                scroll_y: if phase == 5 {
                    1.0
                } else if phase == 15 {
                    -2.0
                } else {
                    0.0
                },
                tool_hotkey: if phase == 2 {
                    Some(((frame / 40 + scenario as usize) % 10) as u8)
                } else {
                    None
                },
                pipette_pressed: phase == 6,
                rotate_pressed: phase == 7,
                toggle_mode_pressed: phase == 3,
                new_starter_pressed: frame == 142,
                save_pressed: matches!(frame, 30 | 90 | 130 | 135),
                load_pressed: matches!(frame, 1 | 32 | 92 | 132 | 136),
                cycle_hud_pressed: phase == 10,
                center_cam_pressed: phase == 26,
                reset_zoom_pressed: phase == 35,
                toggle_pause_pressed: phase == 31,
                toggle_flow_overlay_pressed: phase == 11,
                cycle_filter_pressed: phase == 17,
                collect_pressed: phase == 18,
                tech_tree_pressed: phase == 19,
                reset_fuse_pressed: phase == 36,
                laser_held: (12..20).contains(&phase),
                escape_pressed: phase == 29,
                toggle_night_pressed: phase == 37,
                orbit_yaw_delta: if phase == 4 { 0.12 } else { 0.0 },
                orbit_pitch_delta: if phase == 4 { -0.04 } else { 0.0 },
            };
            memory.fail = (128..134).contains(&frame);
            if frame == 136 {
                memory.data = Some("NOT_A_RECORD\n".into());
            }
            let (w, h) = if frame < 80 { (800, 600) } else { (900, 640) };
            let dt = [0.0, 0.016, 0.05, 0.14, -0.01][frame % 5];
            s.update(dt, w, h, &input, &mut memory);
            writeln!(
                trace,
                "FRAME {frame} {:?} {:?} {:?} {:?} {:?} {:?} {:?} {:?}",
                s.cam,
                s.tool,
                s.paused,
                s.player_x.to_bits(),
                s.player_y.to_bits(),
                s.player_angle.to_bits(),
                s.sim_time.to_bits(),
                s.solar_phase.to_bits()
            )
            .unwrap();
            writeln!(trace, "{}", s.world.save_to_string()).unwrap();
            if frame % 8 == 0 || matches!(frame, 132 | 136 | 142 | 159) {
                let name = format!("{scenario}-{frame:03}");
                let mut packet = Vec::new();
                s.pack_3d_scene(1024.0, &mut packet);
                fs::write(
                    root.join(format!("{name}.scene")),
                    packet
                        .into_iter()
                        .flat_map(f32::to_le_bytes)
                        .collect::<Vec<_>>(),
                )
                .unwrap();
                let mut radar = vec![0; MINIMAP_W * MINIMAP_H * 4];
                s.pack_minimap(&mut radar);
                fs::write(root.join(format!("{name}.radar")), radar).unwrap();
            }
        }
        writeln!(trace, "STORAGE {:?}", memory.events).unwrap();
        fs::write(root.join(format!("{scenario}.trace")), trace).unwrap();
    }
    println!("480 mixed-input frames recorded; synthetic CPU packet/state equivalence only");
}
