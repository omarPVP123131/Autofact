//! Deterministic CPU scene packets for before/after refactoring comparisons.
//! Writes only synthetic worlds to the explicit output directory. No personal saves.
use autofact_core::{BuildKind, World};
use autofact_render::{
    FrameInput, HudConfig, SaveStorage, Session, SolarMode, Tool, MINIMAP_H, MINIMAP_W,
};
use std::{fs, path::PathBuf};
struct Memory;
impl SaveStorage for Memory {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("synthetic snapshot".into())
    }
}
fn main() {
    let root = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("explicit output directory required"),
    );
    fs::create_dir_all(&root).unwrap();
    assert!(
        fs::read_dir(&root).unwrap().next().is_none(),
        "use an empty output directory"
    );
    let tools = [
        Tool::Inspect,
        Tool::Build(BuildKind::Belt),
        Tool::Build(BuildKind::Smelter),
        Tool::Build(BuildKind::PowerPole),
        Tool::Slab,
    ];
    let mut cases = 0;
    for world in 0..2 {
        for (solar, mode) in [
            SolarMode::FixedDay,
            SolarMode::FixedNight,
            SolarMode::AutoCycle,
        ]
        .into_iter()
        .enumerate()
        {
            for (tool_index, tool) in tools.into_iter().enumerate() {
                for paused in [false, true] {
                    let w = if world == 0 {
                        World::demo()
                    } else {
                        World::starter_with_seed(4127)
                    };
                    let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1280, 720);
                    s.enable_3d_camera(1280, 720);
                    s.solar_mode = mode;
                    s.tool = tool;
                    s.flow_overlay = true;
                    s.select_at_cell(4, 4);
                    for _ in 0..40 {
                        s.update(0.05, 1280, 720, &FrameInput::default(), &mut Memory);
                    }
                    s.paused = paused;
                    let name = format!("w{world}-s{solar}-t{tool_index}-p{paused}");
                    let before = s.world.save_to_string();
                    #[cfg(not(target_arch = "wasm32"))]
                    {
                        let mut ui = autofact_render::desktop_ui::DesktopUi::default();
                        let mut pixels = vec![0u32; 1280 * 720];
                        ui.draw(&s, &mut pixels, 1280, 720);
                        let bytes: Vec<_> = pixels.into_iter().flat_map(u32::to_le_bytes).collect();
                        fs::write(root.join(format!("{name}.ui")), bytes).unwrap();
                    }
                    let mut packet = Vec::new();
                    s.pack_3d_scene(1024.0, &mut packet);
                    let bytes: Vec<_> = packet.into_iter().flat_map(f32::to_le_bytes).collect();
                    fs::write(root.join(format!("{name}.scene")), bytes).unwrap();
                    let mut radar = vec![0; MINIMAP_W * MINIMAP_H * 4];
                    s.pack_minimap(&mut radar);
                    fs::write(root.join(format!("{name}.radar")), radar).unwrap();
                    assert_eq!(
                        before,
                        s.world.save_to_string(),
                        "scene must not mutate simulation"
                    );
                    fs::write(root.join(format!("{name}.map")), before).unwrap();
                    cases += 1;
                }
            }
        }
    }
    println!("{cases} synthetic scene/radar/save/UI snapshots; not GPU or visual certification");
}
