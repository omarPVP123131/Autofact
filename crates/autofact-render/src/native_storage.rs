//! Shared native save adapter: menu, GPU hotkeys and CPU hotkeys use one path.
//! Same-directory temporary + sync + rename avoids truncating the prior save.
//! This is not a guarantee against every filesystem or sudden power failure.
use crate::SaveStorage;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
static SEQ: AtomicU64 = AtomicU64::new(0);
// Comment-only metadata keeps the map readable by legacy/core/web parsers.
// CRC32 detects accidental damage; it is NOT a signature/authenticity check.
const MAGIC: &str = "# AUTOFACT_NATIVE_INTEGRITY";
const RESERVED: &str = "# AUTOFACT_NATIVE_";
const END: &str = "\n# AUTOFACT_NATIVE_END\n";
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}
fn has_records(text: &str) -> bool {
    text.lines().any(|line| {
        let line = line.trim();
        !line.is_empty() && !line.starts_with('#')
    })
}
fn encode(text: &str) -> Result<String, String> {
    if !has_records(text) {
        return Err("Archivo vacío o sin registros de mapa".into());
    }
    if text.lines().any(|l| l.trim_start().starts_with(RESERVED)) {
        return Err("Metadatos nativos reservados dentro del mapa".into());
    }
    Ok(format!(
        "{MAGIC} 1 {} {:08x}\n{text}{END}",
        text.len(),
        crc32(text.as_bytes())
    ))
}
fn decode(text: &str) -> Result<&str, String> {
    let error = || {
        "Integridad de partida inválida: archivo dañado, truncado o versión no compatible"
            .to_string()
    };
    if text.starts_with(MAGIC) {
        let (header, rest) = text.split_once('\n').ok_or_else(error)?;
        let fields: Vec<_> = header.split_whitespace().collect();
        if fields.len() != 5
            || fields[0] != "#"
            || fields[1] != "AUTOFACT_NATIVE_INTEGRITY"
            || fields[2] != "1"
        {
            return Err(error());
        }
        let expected_len = fields[3].parse::<usize>().map_err(|_| error())?;
        if fields[4].len() != 8 || !fields[4].bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(error());
        }
        let expected_crc = u32::from_str_radix(fields[4], 16).map_err(|_| error())?;
        let payload = rest.strip_suffix(END).ok_or_else(error)?;
        if payload.len() != expected_len
            || crc32(payload.as_bytes()) != expected_crc
            || !has_records(payload)
            || payload
                .lines()
                .any(|l| l.trim_start().starts_with(RESERVED))
        {
            return Err(error());
        }
        Ok(payload)
    } else {
        // Legacy maps have no completeness proof. Only unambiguously empty maps
        // and dangling/reserved integrity metadata can be rejected here.
        if !has_records(text) {
            return Err("Archivo vacío o sin registros de mapa".into());
        }
        if text.lines().any(|l| l.trim_start().starts_with(RESERVED)) {
            return Err(error());
        }
        Ok(text)
    }
}

pub struct FileSaveStorage {
    path: PathBuf,
}
impl FileSaveStorage {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn backup_path(&self) -> PathBuf {
        let mut path = self.path.as_os_str().to_os_string();
        path.push(".bak");
        PathBuf::from(path)
    }
    fn preserve_previous(&self, next: &str) -> Result<(), String> {
        let previous = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("No se pudo leer la partida anterior: {e}")),
        };
        if previous == next {
            return Ok(());
        }
        // Never rotate a corrupt primary onto a healthy backup. Explicit New+Save
        // may replace a corrupt primary, but the last valid backup stays intact.
        let Ok(payload) = decode(&previous) else {
            return Ok(());
        };
        let mut world = crate::World::new();
        if world.load_from_str(payload).is_err() {
            return Ok(());
        }
        write_atomic_bytes(&self.backup_path(), previous.as_bytes()).map_err(|e| {
            format!("No se pudo proteger la copia anterior; no se reemplazó la partida: {e}")
        })
    }
    /// Create-only publication for explicit import. Hard-link publication is
    /// atomic and refuses an existing destination; unsupported filesystems fail
    /// without replacing anything. Source and temporary live on the same FS.
    pub fn save_if_absent(&self, text: &str) -> Result<(), String> {
        let encoded = encode(text)?;
        self.write_with_mode(|f| f.write_all(encoded.as_bytes()), false)
            .map_err(|e| e.to_string())
    }
    fn write_with(&self, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
        self.write_with_mode(write, true)
    }
    fn write_with_mode(
        &self,
        write: impl FnOnce(&mut File) -> io::Result<()>,
        replace: bool,
    ) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let name = self.path.file_name().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "save path has no file name")
        })?;
        let mut temp = None;
        for _ in 0..32 {
            let mut filename = name.to_os_string();
            filename.push(format!(
                ".{}.{}.tmp",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            let path = parent.join(filename);
            match OpenOptions::new().create_new(true).write(true).open(&path) {
                Ok(file) => {
                    temp = Some((path, file));
                    break;
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        let (path, mut file) = temp.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "no unique save temporary available",
            )
        })?;
        let result = write(&mut file).and_then(|_| file.sync_all());
        drop(file);
        let result = result.and_then(|_| {
            if replace {
                fs::rename(&path, &self.path)
            } else {
                fs::hard_link(&path, &self.path)
            }
        });
        if result.is_err() || !replace {
            let _ = fs::remove_file(&path);
        }
        result
    }
}
/// Shared same-directory publication for small native preferences and backups.
/// Does not apply map encoding and deliberately does not recurse into save().
pub(crate) fn write_atomic_bytes(path: &Path, bytes: &[u8]) -> io::Result<()> {
    FileSaveStorage::new(path).write_with(|file| file.write_all(bytes))
}

impl SaveStorage for FileSaveStorage {
    fn save(&mut self, text: &str) -> Result<(), String> {
        let encoded = encode(text)?;
        self.preserve_previous(&encoded)?;
        self.write_with(|file| file.write_all(encoded.as_bytes()))
            .map_err(|e| e.to_string())
    }
    fn load(&mut self) -> Result<String, String> {
        let text = fs::read_to_string(&self.path).map_err(|e| e.to_string())?;
        decode(&text).map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        desktop_ui::{Action, DesktopUi},
        FrameInput, HudConfig, Session, World,
    };
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "autofact-storage-{}-{}",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn session() -> Session {
        let mut w = World::new();
        w.load_from_str(
            "# Autofact save v11\nBACKPACK 0 12 0 0 0 0 0 0 0\nHAND_CRAFT 0.0000 hand_gear:3\n",
        )
        .unwrap();
        Session::new(w, HudConfig::from_preset("immersive"), 1100, 820)
    }
    #[test]
    fn disk_f5_f9_roundtrip_restores_world_and_pending_batch() {
        let dir = Temp::new();
        let mut disk = FileSaveStorage::new(dir.0.join("partida.map"));
        let mut s = session();
        let before = s.world.save_to_string();
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut disk,
        );
        assert_eq!(disk.load().unwrap(), before);
        assert!(fs::read_to_string(disk.path()).unwrap().starts_with(MAGIC));
        s.world.cancel_hand_craft(0, true);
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
        assert_eq!(s.world.save_to_string(), before);
        assert!(s.status_text().contains("cargado"));
    }
    #[test]
    fn disk_menu_and_hotkeys_share_the_same_adapter_and_bytes() {
        let dir = Temp::new();
        let path = dir.0.join("partida.map");
        let mut ui = DesktopUi::default();
        ui.set_save_path(path.clone());
        let mut s = session();
        let before = s.world.save_to_string();
        // Public UI dispatch is used here; end-to-end menu hit-testing is covered by replay.
        ui.dispatch(&mut s, Action::Save);
        assert_eq!(FileSaveStorage::new(&path).load().unwrap(), before);
        s.world.cancel_hand_craft(0, true);
        let mut disk = FileSaveStorage::new(&path);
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
        assert_eq!(s.world.save_to_string(), before);
        s.world.cancel_hand_craft(0, true);
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut disk,
        );
        let after = s.world.save_to_string();
        s.world.load_from_str(&before).unwrap();
        ui.dispatch(&mut s, Action::Load);
        assert_eq!(s.world.save_to_string(), after);
    }
    #[test]
    fn fresh_session_loads_save_written_by_previous_session() {
        let dir = Temp::new();
        let path = dir.0.join("partida.map");
        let expected;
        {
            let mut disk = FileSaveStorage::new(&path);
            let mut s = session();
            expected = s.world.save_to_string();
            s.update(
                0.,
                1100,
                820,
                &FrameInput {
                    save_pressed: true,
                    ..FrameInput::default()
                },
                &mut disk,
            );
        }
        let mut disk = FileSaveStorage::new(&path);
        let mut next = Session::new(
            World::demo(),
            HudConfig::from_preset("immersive"),
            1100,
            820,
        );
        next.update(
            0.,
            1100,
            820,
            &FrameInput {
                load_pressed: true,
                ..FrameInput::default()
            },
            &mut disk,
        );
        assert_eq!(next.world.save_to_string(), expected);
    }
    #[test]
    fn corrupt_or_missing_files_never_replace_the_running_world() {
        let dir = Temp::new();
        let mut disk = FileSaveStorage::new(dir.0.join("partida.map"));
        let mut s = session();
        let before = s.world.save_to_string();
        for bytes in [
            None,
            Some(b"BACKPACK 0 99 0 0 0 0 0 0 0\nUNKNOWN bad record\n".as_slice()),
            Some(&[0xff, 0xfe, 0x00]),
        ] {
            if let Some(bytes) = bytes {
                fs::write(disk.path(), bytes).unwrap();
            }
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
            assert_eq!(s.world.save_to_string(), before);
            assert!(s.status_text().contains("Error al cargar"));
        }
    }
    #[test]
    fn failed_partial_write_preserves_old_save_and_cleans_temporary() {
        let dir = Temp::new();
        let mut disk = FileSaveStorage::new(dir.0.join("partida.map"));
        disk.save("previous valid save").unwrap();
        let result = disk.write_with(|file| {
            file.write_all(b"partial")?;
            Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "injected partial-write error",
            ))
        });
        assert!(result.is_err());
        assert_eq!(disk.load().unwrap(), "previous valid save");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
    #[test]
    fn actual_rename_failure_preserves_destination_and_cleans_temporary() {
        let dir = Temp::new();
        let target = dir.0.join("partida.map");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("keep"), b"old").unwrap();
        let mut disk = FileSaveStorage::new(&target);
        assert!(disk.save("new save").is_err());
        assert_eq!(fs::read(target.join("keep")).unwrap(), b"old");
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
    #[test]
    fn menu_corrupt_load_keeps_world_and_modal_state_on_error() {
        let dir = Temp::new();
        let target = dir.0.join("partida.map");
        fs::write(&target, "BACKPACK invalid\n").unwrap();
        let mut ui = DesktopUi::default();
        ui.set_save_path(target);
        ui.inventory = true;
        let mut s = session();
        let before = s.world.save_to_string();
        ui.dispatch(&mut s, Action::Load);
        assert_eq!(s.world.save_to_string(), before);
        assert!(ui.inventory);
        assert!(s.status_text().contains("No se pudo cargar"));
    }
    #[test]
    fn legacy_partial_maps_remain_compatible_but_empty_native_loads_are_rejected() {
        // Legacy record prefixes are intentionally accepted; empty/comment-only files
        // are now rejected by the native adapter, not the unchanged core parser.
        for bytes in ["", "# Autofact save v11\n", "BACKPACK 0 99 0 0 0 0 0 0 0\n"] {
            let dir = Temp::new();
            let mut disk = FileSaveStorage::new(dir.0.join("partida.map"));
            fs::write(disk.path(), bytes).unwrap();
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
            if has_records(bytes) {
                assert!(s.status_text().contains("cargado"));
                assert_ne!(s.world.save_to_string(), before);
            } else {
                assert!(s.status_text().contains("Error al cargar"));
                assert_eq!(s.world.save_to_string(), before);
            }
        }
    }
    #[test]
    fn crc32_matches_standard_vectors() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xcbf43926);
    }
    #[test]
    fn integrity_envelope_roundtrips_and_is_a_compatible_map() {
        let text = session().world.save_to_string();
        let encoded = encode(&text).unwrap();
        assert_eq!(decode(&encoded).unwrap(), text);
        let mut world = World::new();
        world.load_from_str(&encoded).unwrap();
        assert_eq!(world.save_to_string(), text);
    }
    #[test]
    fn every_proper_byte_prefix_of_protected_save_is_rejected() {
        let text = session().world.save_to_string();
        let encoded = encode(&text).unwrap();
        for end in 0..encoded.len() {
            assert!(
                decode(&encoded[..end]).is_err(),
                "accepted truncated prefix at {end}"
            );
        }
    }
    #[test]
    fn every_single_bit_payload_change_is_rejected() {
        let encoded = encode(&session().world.save_to_string()).unwrap();
        let start = encoded.find('\n').unwrap() + 1;
        let end = encoded.len() - END.len();
        for i in start..end {
            for bit in 0..8 {
                let mut bytes = encoded.as_bytes().to_vec();
                bytes[i] ^= 1 << bit;
                if let Ok(changed) = std::str::from_utf8(&bytes) {
                    assert!(decode(changed).is_err(), "accepted payload bit {i}:{bit}");
                }
            }
        }
    }
    #[test]
    fn malformed_or_unsupported_integrity_metadata_is_not_legacy() {
        let good = encode("BACKPACK 0 99 0 0 0 0 0 0 0\n").unwrap();
        for changed in [
            good.replacen("INTEGRITY 1", "INTEGRITY 2", 1),
            good.replacen("INTEGRITY 1", "INTEGRITY bad", 1),
            format!("{good}extra"),
            format!(" {good}"),
            good.replace("# AUTOFACT_NATIVE_END", "# missing end"),
            format!("# AUTOFACT_NATIVE_END\nBACKPACK 0 99 0 0 0 0 0 0 0\n"),
            good.replacen("INTEGRITY 1", "INTEGRITY 1 999999999999999999999999999", 1),
        ] {
            assert!(decode(&changed).is_err(), "accepted {changed}");
        }
    }
    #[test]
    fn damaged_protected_disk_load_preserves_world_and_menu_state() {
        let dir = Temp::new();
        let path = dir.0.join("partida.map");
        let mut disk = FileSaveStorage::new(&path);
        let mut saved = session();
        saved.world.cancel_hand_craft(0, true);
        disk.save(&saved.world.save_to_string()).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        let header = raw.find('\n').unwrap() + 1;
        let changes = [
            raw[..header + 10].to_string(),
            raw.replacen("BACKPACK 0", "BACKPACK 1", 1),
            raw.trim_end().to_string(),
            String::new(),
            "# Autofact save v11\n".into(),
        ];
        for changed in changes {
            fs::write(&path, changed).unwrap();
            let mut s = session();
            let before = s.world.save_to_string();
            let mut ui = DesktopUi::default();
            ui.set_save_path(&path);
            ui.inventory = true;
            ui.dispatch(&mut s, Action::Load);
            assert_eq!(s.world.save_to_string(), before);
            assert!(ui.inventory);
            assert!(s.status_text().contains("No se pudo cargar"));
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
            assert_eq!(s.world.save_to_string(), before);
            assert!(s.status_text().contains("Error al cargar"));
        }
    }
    #[test]
    fn refusing_empty_save_preserves_previous_protected_file() {
        let dir = Temp::new();
        let mut disk = FileSaveStorage::new(dir.0.join("partida.map"));
        let text = session().world.save_to_string();
        disk.save(&text).unwrap();
        let before = fs::read(disk.path()).unwrap();
        for empty in ["", "  \n", "# comments only\n"] {
            assert!(disk.save(empty).is_err());
            assert_eq!(fs::read(disk.path()).unwrap(), before);
        }
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }
    #[test]
    fn missing_parent_save_reports_error_without_mutating_world() {
        let dir = Temp::new();
        let mut disk = FileSaveStorage::new(dir.0.join("absent/partida.map"));
        let mut s = session();
        let before = s.world.save_to_string();
        s.update(
            0.,
            1100,
            820,
            &FrameInput {
                save_pressed: true,
                ..FrameInput::default()
            },
            &mut disk,
        );
        assert_eq!(s.world.save_to_string(), before);
        assert!(s.status_text().contains("Error al guardar"));
        assert!(!disk.path().exists());
    }
    #[test]
    fn saves_keep_the_previous_valid_generation_and_unchanged_saves_do_not_rotate() {
        let d = Temp::new();
        let mut disk = FileSaveStorage::new(d.0.join("José partida.map"));

        let a = "BACKPACK 0 10 0 0 0 0 0 0 0\n";
        let b = "BACKPACK 0 20 0 0 0 0 0 0 0\n";
        disk.save(a).unwrap();
        assert!(!disk.backup_path().exists());
        disk.save(b).unwrap();
        assert_eq!(
            decode(&fs::read_to_string(disk.backup_path()).unwrap()).unwrap(),
            a
        );
        disk.save(b).unwrap();
        assert_eq!(
            decode(&fs::read_to_string(disk.backup_path()).unwrap()).unwrap(),
            a
        );
        assert_eq!(disk.load().unwrap(), b);
    }
    #[test]
    fn damaged_primary_never_overwrites_the_valid_backup() {
        let d = Temp::new();
        let mut disk = FileSaveStorage::new(d.0.join("save.map"));
        disk.save("BACKPACK 0 10 0 0 0 0 0 0 0\n").unwrap();
        disk.save("BACKPACK 0 20 0 0 0 0 0 0 0\n").unwrap();
        let before = fs::read(disk.backup_path()).unwrap();
        fs::write(disk.path(), "# AUTOFACT_NATIVE_INTEGRITY broken").unwrap();
        disk.save("BACKPACK 0 30 0 0 0 0 0 0 0\n").unwrap();
        assert_eq!(fs::read(disk.backup_path()).unwrap(), before);
    }
    #[test]
    fn backup_publication_failure_refuses_to_replace_primary() {
        let d = Temp::new();
        let mut disk = FileSaveStorage::new(d.0.join("save.map"));
        disk.save("BACKPACK 0 10 0 0 0 0 0 0 0\n").unwrap();
        let before = fs::read(disk.path()).unwrap();
        fs::create_dir(disk.backup_path()).unwrap();
        assert!(disk
            .save("BACKPACK 0 20 0 0 0 0 0 0 0\n")
            .unwrap_err()
            .contains("copia anterior"));
        assert_eq!(fs::read(disk.path()).unwrap(), before);
    }
    #[test]
    fn explicit_import_does_not_create_a_backup_or_replace_a_slot() {
        let d = Temp::new();
        let disk = FileSaveStorage::new(d.0.join("save.map"));
        disk.save_if_absent("BACKPACK 0 10 0 0 0 0 0 0 0\n")
            .unwrap();
        assert!(!disk.backup_path().exists());
        assert!(disk
            .save_if_absent("BACKPACK 0 20 0 0 0 0 0 0 0\n")
            .is_err());
    }
}
