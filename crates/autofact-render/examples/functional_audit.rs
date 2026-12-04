//! Functional audit harness: real DesktopUi hit-testing/input -> shared Session.
//! No OS window is created. Fixtures and ordered actions live outside game code.
use autofact_core::{BuildKind, World};
use autofact_render::{
    desktop_ui::{DesktopUi, Keys},
    FrameInput, HudConfig, SaveStorage, Session, Tool,
};
use std::{fs, path::Path};
struct Memory;
impl SaveStorage for Memory {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("not used: explicit in-memory roundtrip".into())
    }
}
fn advance(s: &mut Session, dt: f32, input: FrameInput) {
    s.update(dt, 1100, 820, &input, &mut Memory);
}
fn paint(ui: &mut DesktopUi, s: &Session, p: &mut [u32]) {
    ui.draw(s, p, 1100, 820);
}
fn project(s: &mut Session, x: f32, y: f32) -> (f32, f32) {
    s.pan_to_cell(x, y, 1100, 820);
    advance(s, 0., FrameInput::default());
    let mut a = Vec::new();
    s.pack_3d_scene(1024., &mut a);
    let cx = a[0] * x + a[4] * y + a[12];
    let cy = a[1] * x + a[5] * y + a[13];
    let cw = a[3] * x + a[7] * y + a[15];
    ((cx / cw * 0.5 + 0.5) * 1100., (0.5 - cy / cw * 0.5) * 820.)
}
fn click(ui: &mut DesktopUi, s: &mut Session, action: &str, p: &mut [u32]) -> String {
    for attempt in 0..20 {
        paint(ui, s, p);
        if let Some(hit) = ui
            .hits
            .iter()
            .find(|h| format!("{:?}", h.action) == action)
            .cloned()
        {
            if !hit.enabled {
                return "disabled".into();
            }
            let mut f = FrameInput {
                mouse_pos: Some((
                    hit.rect.x as f32 + hit.rect.w as f32 / 2.,
                    hit.rect.y as f32 + hit.rect.h as f32 / 2.,
                )),
                left_down: true,
                left_pressed: true,
                ..FrameInput::default()
            };
            // Separate physical clicks include a release frame. Without it the harness
            // models a continuously held button and now correctly gets suppressed.
            ui.input(s, &mut FrameInput::default(), Keys::default());
            ui.input(s, &mut f, Keys::default());
            advance(s, 0., f);
            ui.input(s, &mut FrameInput::default(), Keys::default());
            return "ok".into();
        }
        if attempt < 19 {
            let mut f = FrameInput {
                mouse_pos: Some((150., 600.)),
                scroll_y: -4.,
                ..FrameInput::default()
            };
            ui.input(s, &mut f, Keys::default());
        }
    }
    "missing".into()
}
fn tool(s: &Session) -> u8 {
    match s.tool {
        Tool::Inspect => 0,
        Tool::Build(k) => match k {
            BuildKind::Belt => 1,
            BuildKind::Underground => 2,
            BuildKind::Inserter => 3,
            BuildKind::Splitter => 4,
            BuildKind::Miner => 5,
            BuildKind::Smelter => 6,
            BuildKind::Assembler => 7,
            BuildKind::Silo => 8,
            BuildKind::Lab => 9,
            BuildKind::PowerPole => 10,
            BuildKind::CoalGenerator => 11,
            BuildKind::Depot => 14,
        },
        Tool::Slab => 12,
        Tool::Demolish => 13,
    }
}
fn observation(s: &mut Session, ui: &DesktopUi) -> String {
    let mut a = Vec::new();
    s.pack_3d_scene(1024., &mut a);
    let kind = a[103] as i32;
    let info: Vec<_> = (0..8).map(|i| s.machine_info(i)).collect();
    let items: Vec<_> = (0..2)
        .flat_map(|f| (0..9).map(move |i| (i, f)))
        .map(|(i, f)| s.machine_item(i, f))
        .collect();
    let bag: Vec<_> = autofact_core::ItemType::ALL
        .iter()
        .map(|&i| s.world.backpack.get(i))
        .collect();
    let choice = if kind == 6 || kind == 10 {
        ui.research_choice.map_or(-1, |v| v as i32)
    } else {
        -2
    };
    format!("{{\"kind\":{kind},\"info\":{info:?},\"items\":{items:?},\"bag\":{bag:?},\"tool\":{},\"paused\":{},\"inventory\":{},\"modal\":{},\"choice\":{choice}}}",tool(s),s.paused,ui.inventory,ui.modal(s))
}
fn main() {
    let arg = std::env::args()
        .nth(1)
        .unwrap_or("auditoria-funcional".into());
    let root = Path::new(&arg);
    fs::create_dir_all(root.join("native")).unwrap();
    let manifest = fs::read_to_string(root.join("casos.tsv")).unwrap();
    let mut current = String::new();
    let mut records = String::new();
    let mut s = Session::new(
        World::demo(),
        HudConfig::from_preset("immersive"),
        1100,
        820,
    );
    let mut ui = DesktopUi::default();
    let mut pixels = vec![0; 1100 * 820];
    for line in manifest.lines() {
        let f: Vec<_> = line.split('\t').collect();
        let (case, index, op, arg, action) = (f[0], f[1], f[2], f[3], f[4]);
        if current != case {
            current = case.into();
            s = Session::new(
                World::demo(),
                HudConfig::from_preset("immersive"),
                1100,
                820,
            );
            s.enable_3d_camera(1100, 820);
            s.canvas_hotbar_enabled = false;
            s.world
                .load_from_str(
                    &fs::read_to_string(root.join("fixtures").join(format!("{case}.map"))).unwrap(),
                )
                .unwrap();
            s.reset_metrics();
            ui = DesktopUi::default();
            let save_path = root.join(format!("{case}.slot.map"));
            let _ = fs::remove_file(&save_path);
            ui.set_save_path(save_path);
            advance(&mut s, 0., FrameInput::default());
            paint(&mut ui, &s, &mut pixels);
        }
        let status = match op {
            "noop" => "ok".into(),
            "key" => {
                let mut input = FrameInput::default();
                match arg {
                    "F5" => input.save_pressed = true,
                    "F9" => input.load_pressed = true,
                    "q" => input.pipette_pressed = true,
                    "g" => input.collect_pressed = true,
                    "t" => input.tech_tree_pressed = true,
                    "r" => input.rotate_pressed = true,
                    _ => panic!("Unknown audit key {arg}"),
                }
                ui.input(&mut s, &mut input, Keys::default());
                let mut storage = autofact_render::native_storage::FileSaveStorage::new(
                    root.join(format!("{case}.slot.map")),
                );
                s.update(0., 1100, 820, &input, &mut storage);
                "ok".into()
            }
            "absent" => {
                paint(&mut ui, &s, &mut pixels);
                if ui.hits.iter().any(|h| format!("{:?}", h.action) == action) {
                    "present".into()
                } else {
                    "absent".into()
                }
            }
            "click" => click(&mut ui, &mut s, action, &mut pixels),
            "inventory" | "escape" => {
                let mut input = FrameInput::default();
                ui.input(
                    &mut s,
                    &mut input,
                    Keys {
                        inventory: op == "inventory",
                        escape: op == "escape",
                        ..Keys::default()
                    },
                );
                advance(&mut s, 0., input);
                "ok".into()
            }
            "select" | "world_click" => {
                if op == "select" {
                    s.control_action(0);
                    s.tool = Tool::Inspect;
                }
                let v: Vec<f32> = arg.split(',').map(|x| x.parse().unwrap()).collect();
                let pos = project(&mut s, v[0], v[1]);
                advance(
                    &mut s,
                    0.,
                    FrameInput {
                        mouse_pos: Some(pos),
                        left_down: true,
                        left_pressed: true,
                        ..FrameInput::default()
                    },
                );
                advance(
                    &mut s,
                    0.,
                    FrameInput {
                        mouse_pos: Some(pos),
                        ..FrameInput::default()
                    },
                );
                "ok".into()
            }
            "tick" => {
                for _ in 0..arg.parse::<usize>().unwrap() {
                    advance(&mut s, 0.05, FrameInput::default());
                }
                "ok".into()
            }
            "reload" => {
                let text = s.world.save_to_string();
                s.world.load_from_str(&text).unwrap();
                s.reset_metrics();
                "ok".into()
            }
            _ => panic!("Unknown op {op}"),
        };
        paint(&mut ui, &s, &mut pixels);
        let obs = observation(&mut s, &ui);
        fs::write(
            root.join("native").join(format!("{case}-{index}.map")),
            s.world.save_to_string(),
        )
        .unwrap();
        records.push_str(&format!("{case}\t{index}\t{status}\t{obs}\n"));
        println!("{case}/{index}: {op} {action}: {status}");
    }
    fs::write(root.join("native.tsv"), records).unwrap();
}
