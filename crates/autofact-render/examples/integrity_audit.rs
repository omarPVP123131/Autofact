//! Disk integration evidence; no OS window. Never changes process working directory.
use autofact_core::World;
use autofact_render::{
    desktop_ui::{Action, DesktopUi},
    native_storage::FileSaveStorage,
    FrameInput, HudConfig, SaveStorage, Session,
};
use std::{fs, path::Path};
fn session() -> Session {
    Session::new(
        World::demo(),
        HudConfig::from_preset("immersive"),
        1100,
        820,
    )
}
fn main() {
    let arg = std::env::args()
        .nth(1)
        .unwrap_or("auditoria-integridad".into());
    let root = Path::new(&arg);
    fs::create_dir_all(root.join("fixtures")).unwrap();
    let mut w = World::new();
    w.load_from_str("# Autofact save v11\nBACKPACK 0 12 0 0 0 0 0 0 0\nHAND_CRAFT 0.0000 hand_gear:3\nBELT 4 4 E plate 0\n").unwrap();
    let plain = w.save_to_string();
    fs::write(root.join("canonical.map"), &plain).unwrap();
    FileSaveStorage::new(root.join("protected.map"))
        .save(&plain)
        .unwrap();
    if std::env::args().any(|a| a == "--seed") {
        return;
    }
    let mut records = String::new();
    for line in fs::read_to_string(root.join("casos.tsv")).unwrap().lines() {
        let f: Vec<_> = line.split('\t').collect();
        let id = f[0];
        let path = root.join("fixtures").join(format!("{id}.map"));
        let mut disk = FileSaveStorage::new(&path);
        let accepted = disk.load().is_ok();
        let mut s = session();
        let before = s.world.save_to_string();
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                load_pressed: true,
                ..FrameInput::default()
            },
            &mut disk,
        );
        let native = s.world.save_to_string();
        fs::write(root.join(format!("{id}.native.map")), &native).unwrap();
        let mut menu = session();
        let mut ui = DesktopUi::default();
        ui.inventory = true;
        ui.set_save_path(&path);
        ui.dispatch(&mut menu, Action::Load);
        assert_eq!(menu.world.save_to_string(), native, "menu and F9: {id}");
        assert_eq!(ui.inventory, !accepted, "modal preserved on error: {id}");
        if !accepted {
            assert_eq!(native, before, "transactional reject: {id}");
            assert!(s.status_text().contains("Error al cargar"));
        }
        records.push_str(&format!(
            "{id}\t{accepted}\t{}\t{}\t{}\n",
            native == before,
            ui.inventory,
            s.status_text()
        ));
    }
    fs::write(root.join("native.tsv"), records).unwrap();
    if root.join("web-export.map").exists() {
        let imported = FileSaveStorage::new(root.join("web-export.map"))
            .load()
            .unwrap();
        let mut next = World::new();
        next.load_from_str(&imported).unwrap();
        assert_eq!(next.save_to_string(), plain);
        fs::write(root.join("roundtrip-ok.txt"),"native disk → unchanged published WASM import/export → native disk load: canonical map identical\n").unwrap();
    }
}
