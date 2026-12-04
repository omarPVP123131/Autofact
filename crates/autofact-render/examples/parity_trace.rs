//! Native half of the deterministic web/native replay acceptance test.
use autofact_core::World;
use autofact_render::{FrameInput, HudConfig, SaveStorage, Session};
use std::path::Path;
const INITIAL:&str="# Autofact save v11\nCONFIG require_veins 1\nVEIN 4 4 ore\nVEIN_STOCK 4 4 3\nMINER 4 4 E 0.1 ore 0\nSILO2 5 4 0 0 0 0 0 0 0 0 0\nLAB 8 4 E 8 0 1\nLAB 12 4 E 8 0 1\nPOD_LAB 8 0\nBACKPACK 0 0 0 0 0 0 8 3 5\n";
struct Memory;
impl SaveStorage for Memory {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("empty".into())
    }
}
fn step(s: &mut Session, mouse: Option<(f32, f32)>, click: bool) -> Vec<f32> {
    s.update(
        0.05,
        960,
        640,
        &FrameInput {
            mouse_pos: mouse,
            left_down: click,
            left_pressed: click,
            tool_hotkey: Some(0),
            ..FrameInput::default()
        },
        &mut Memory,
    );
    let mut out = Vec::new();
    s.pack_3d_scene(1024., &mut out);
    out
}
fn select(s: &mut Session, x: f32, y: f32) {
    s.control_action(0);
    s.pan_to_cell(x, y, 960, 640);
    let m = step(s, None, false);
    let cx = m[0] * x + m[4] * y + m[12];
    let cy = m[1] * x + m[5] * y + m[13];
    let cw = m[3] * x + m[7] * y + m[15];
    let p = ((cx / cw * 0.5 + 0.5) * 960., (0.5 - cy / cw * 0.5) * 640.);
    step(s, Some(p), true);
    step(s, Some(p), false);
}
fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or("verification/trace".into());
    let root = Path::new(&path);
    std::fs::create_dir_all(root).unwrap();
    std::fs::write(root.join("input.map"), INITIAL).unwrap();
    let mut s = Session::new(World::demo(), HudConfig::from_preset("immersive"), 960, 640);
    s.enable_3d_camera(960, 640);
    s.canvas_hotbar_enabled = false;
    s.world.load_from_str(INITIAL).unwrap();
    s.reset_metrics();
    let save = |s: &Session, name: &str| {
        std::fs::write(root.join(format!("{name}.map")), s.world.save_to_string()).unwrap()
    };
    save(&s, "00-initial");
    for _ in 0..40 {
        step(&mut s, None, false);
    }
    save(&s, "01-idle");
    s.control_action(29);
    s.control_action(23);
    for _ in 0..260 {
        step(&mut s, None, false);
    }
    save(&s, "02-pod-complete");
    select(&mut s, 8.5, 4.5);
    s.control_action(24);
    for _ in 0..45 {
        step(&mut s, None, false);
    }
    save(&s, "03-local-lab");
    s.control_action(36);
    for _ in 0..40 {
        step(&mut s, None, false);
    }
    save(&s, "04-paused");
    select(&mut s, 12.5, 4.5);
    s.control_action(25);
    s.control_action(37);
    for _ in 0..45 {
        step(&mut s, None, false);
    }
    save(&s, "05-other-project");
    s.control_action(35);
    s.control_action(21);
    save(&s, "06-stop-collect");
    let text = s.world.save_to_string();
    s.world.load_from_str(&text).unwrap();
    save(&s, "07-reload");
    println!("Native trace checkpoints written to {}", root.display());
}
