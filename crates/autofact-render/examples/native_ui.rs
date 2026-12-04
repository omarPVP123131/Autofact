//! Reproducible native HUD fixtures. No window, browser, OpenGL or display required.
//! cargo run -p autofact-render --example native_ui -- /path/to/fixtures
use autofact_core::{Dir, ItemType, RecipeId, World};
use autofact_render::{desktop_ui::DesktopUi, HudConfig, Session};
use std::{io::Write, path::Path};
fn ppm(path: &Path, pixels: &[u32], w: usize, h: usize) {
    let mut file = std::fs::File::create(path).unwrap();
    write!(file, "P6\n{w} {h}\n255\n").unwrap();
    let mut data = Vec::with_capacity(w * h * 3);
    for &p in pixels {
        let a = p >> 24;
        for sh in [16, 8, 0] {
            let c = (p >> sh) & 255;
            let bg = 0x08;
            data.push(((c * a + bg * (255 - a)) / 255) as u8);
        }
    }
    file.write_all(&data).unwrap();
}
fn main() {
    let path = std::env::args().nth(1).unwrap_or("native-fixtures".into());
    std::fs::create_dir_all(&path).unwrap();
    let (w, h) = (1100, 820);
    let mut world = World::new();
    world.logistic_network_unlocked = false;
    let lab = world.spawn_lab(4, 4, Dir::East);
    world.labs.get_mut(lab).unwrap().modules = 8;
    world.backpack.add(ItemType::Circuit, 8);
    world.backpack.add(ItemType::Ore, 12);
    world.backpack.add(ItemType::CopperOre, 8);
    let mut session = Session::new(world, HudConfig::from_preset("immersive"), w, h);
    let mut ui = DesktopUi::default();
    let mut pixels = vec![0u32; w * h];
    for name in [
        "hud",
        "research",
        "inventory",
        "catalog",
        "assembler",
        "station",
    ] {
        ui.close(&mut session);
        ui.system = false;
        match name {
            "research" => {
                session.selected_cell = Some((4, 4));
            }
            "inventory" => {
                ui.inventory = true;
                ui.catalog = false;
            }
            "catalog" => {
                ui.inventory = true;
                ui.catalog = true;
            }
            "assembler" => {
                session
                    .world
                    .spawn_assembler(9, 4, Dir::East, RecipeId::IronGear);
                session.selected_cell = Some((9, 4));
            }
            "station" => {
                session.world.spawn_depot(14, 4, Dir::East);
                session.world.spawn_depot(20, 4, Dir::East);
                session.selected_cell = Some((14, 4));
            }
            _ => {}
        }
        ui.draw(&session, &mut pixels, w, h);
        if name == "research" {
            ui.research_choice = Some(0);
            ui.draw(&session, &mut pixels, w, h);
        }
        ppm(&Path::new(&path).join(format!("{name}.ppm")), &pixels, w, h);
        let boxes = ui
            .hits
            .iter()
            .map(|b| {
                format!(
                    "{:?}\t{}\t{}\t{}\t{}\t{}\t{}",
                    b.action, b.rect.x, b.rect.y, b.rect.w, b.rect.h, b.enabled, b.label
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(Path::new(&path).join(format!("{name}.hitboxes.tsv")), boxes).unwrap();
    }
    println!("Native UI fixtures: {path}");
}
