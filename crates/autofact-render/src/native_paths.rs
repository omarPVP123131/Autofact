//! Stable native user data paths. Resolution is pure; only prepare/import write.
use crate::{native_storage::FileSaveStorage, SaveStorage};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativePaths {
    pub directory: PathBuf,
    pub save: PathBuf,
    pub preferences: PathBuf,
}
impl NativePaths {
    pub fn discover() -> Result<Self, String> {
        let cwd = std::env::current_dir().map_err(|e| format!("Directorio actual: {e}"))?;
        Self::resolve(std::env::consts::OS, |key| std::env::var_os(key), &cwd)
    }
    fn resolve(
        os: &str,
        get: impl Fn(&str) -> Option<OsString>,
        cwd: &Path,
    ) -> Result<Self, String> {
        let absolute = |name| get(name).map(PathBuf::from).filter(|p| p.is_absolute());
        let directory = if let Some(value) = get("AUTOFACT_DATA_DIR").filter(|v| !v.is_empty()) {
            let path = PathBuf::from(value);
            if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            }
        } else {
            match os {
                "windows" => absolute("LOCALAPPDATA")
                    .or_else(|| absolute("APPDATA"))
                    .map(|p| p.join("Autofact")),
                "macos" => absolute("HOME").map(|p| p.join("Library/Application Support/Autofact")),
                _ => absolute("XDG_DATA_HOME")
                    .map(|p| p.join("autofact"))
                    .or_else(|| absolute("HOME").map(|p| p.join(".local/share/autofact"))),
            }
            .ok_or("No se puede determinar la carpeta de usuario; configura AUTOFACT_DATA_DIR")?
        };
        Ok(Self {
            save: directory.join("autofact.map"),
            preferences: directory.join("autofact-ui.cfg"),
            directory,
        })
    }
    pub fn prepare(&self) -> Result<(), String> {
        std::fs::create_dir_all(&self.directory)
            .map_err(|e| format!("No se pudo preparar {}: {e}", self.directory.display()))
    }
    /// Explicit migration: validate before creating a destination; never replace it.
    /// Original source remains untouched. No implicit load or world reset.
    pub fn import_legacy(&self, source: &Path) -> Result<(), String> {
        let text = FileSaveStorage::new(source).load()?;
        let mut world = autofact_core::World::new();
        world.load_from_str(&text)?;
        self.prepare()?;
        FileSaveStorage::new(&self.save).save_if_absent(&world.save_to_string())
    }
    pub fn legacy_hint(&self, cwd: &Path) -> Option<PathBuf> {
        let old = cwd.join("autofact.map");
        if old != self.save && old.is_file() && !self.save.exists() {
            Some(old)
        } else {
            None
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn paths(os: &str, vars: &[(&str, &str)], cwd: &str) -> Result<NativePaths, String> {
        NativePaths::resolve(
            os,
            |k| {
                vars.iter()
                    .find(|(key, _)| *key == k)
                    .map(|(_, v)| OsString::from(v))
            },
            Path::new(cwd),
        )
    }
    #[cfg(unix)]
    #[test]
    fn xdg_and_home_fallback_are_absolute_and_stable() {
        let a = paths(
            "linux",
            &[("HOME", "/users/test"), ("XDG_DATA_HOME", "/data")],
            "/one",
        )
        .unwrap();
        let b = paths(
            "linux",
            &[("HOME", "/users/test"), ("XDG_DATA_HOME", "/data")],
            "/two",
        )
        .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.save, Path::new("/data/autofact/autofact.map"));
        assert_eq!(
            paths(
                "linux",
                &[("HOME", "/users/test"), ("XDG_DATA_HOME", "relative")],
                "/one"
            )
            .unwrap()
            .directory,
            Path::new("/users/test/.local/share/autofact")
        );
    }
    #[test]
    fn explicit_override_supports_portable_installations() {
        let cwd = std::env::temp_dir().join("launch space");
        let relative = NativePaths::resolve(
            std::env::consts::OS,
            |key| {
                if key == "AUTOFACT_DATA_DIR" {
                    Some("portable".into())
                } else {
                    None
                }
            },
            &cwd,
        )
        .unwrap();
        assert_eq!(relative.directory, cwd.join("portable"));
        assert!(relative.directory.is_absolute());
        let absolute = std::env::temp_dir().join("exact data");
        let explicit = NativePaths::resolve(
            std::env::consts::OS,
            |key| {
                if key == "AUTOFACT_DATA_DIR" {
                    Some(absolute.clone().into_os_string())
                } else {
                    None
                }
            },
            &cwd,
        )
        .unwrap();
        assert_eq!(explicit.directory, absolute);
    }
    #[cfg(unix)]
    #[test]
    fn macos_location_and_missing_home_are_explicit() {
        assert_eq!(
            paths("macos", &[("HOME", "/Users/test")], "/")
                .unwrap()
                .directory,
            Path::new("/Users/test/Library/Application Support/Autofact")
        );
        assert!(paths("linux", &[], "/cwd").is_err());
    }
    #[test]
    fn empty_override_is_ignored_and_relative_home_rejected() {
        assert!(paths(
            "linux",
            &[("AUTOFACT_DATA_DIR", ""), ("HOME", "relative")],
            "/cwd"
        )
        .is_err());
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;
    fn resolve(vars: &[(&str, &str)]) -> Result<NativePaths, String> {
        NativePaths::resolve(
            "windows",
            |key| {
                vars.iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| OsString::from(v))
            },
            Path::new(r"C:\Launch Folder"),
        )
    }
    #[test]
    fn localappdata_takes_priority_over_roaming() {
        let p = resolve(&[
            ("LOCALAPPDATA", r"C:\Users\Ana\AppData\Local"),
            ("APPDATA", r"D:\Roaming"),
        ])
        .unwrap();
        assert_eq!(
            p.save,
            Path::new(r"C:\Users\Ana\AppData\Local\Autofact\autofact.map")
        );
    }
    #[test]
    fn roaming_is_fallback_not_working_directory() {
        let p = resolve(&[("APPDATA", r"D:\Roaming")]).unwrap();
        assert_eq!(p.directory, Path::new(r"D:\Roaming\Autofact"));
        assert!(resolve(&[]).is_err());
    }
    #[test]
    fn relative_or_drive_relative_appdata_is_not_accepted() {
        for bad in [r"relative", r"C:relative", r"\rooted-no-drive"] {
            let p = resolve(&[("LOCALAPPDATA", bad), ("APPDATA", r"C:\Valid")]).unwrap();
            assert_eq!(p.directory, Path::new(r"C:\Valid\Autofact"));
        }
    }
    #[test]
    fn unicode_and_spaces_survive_resolution() {
        let p = resolve(&[("LOCALAPPDATA", r"C:\Usuarios\José García\Datos locales")]).unwrap();
        assert_eq!(
            p.directory,
            Path::new(r"C:\Usuarios\José García\Datos locales\Autofact")
        );
    }
    #[test]
    fn explicit_drive_and_unc_overrides_remain_absolute() {
        for path in [r"D:\Games\My Saves", r"\\server\share\Autofact"] {
            let p = resolve(&[("AUTOFACT_DATA_DIR", path)]).unwrap();
            assert_eq!(p.directory, Path::new(path));
            assert!(p.save.is_absolute());
        }
    }
    #[test]
    fn relative_override_retains_the_launch_drive() {
        let p = resolve(&[("AUTOFACT_DATA_DIR", "portable")]).unwrap();
        assert_eq!(p.directory, Path::new(r"C:\Launch Folder\portable"));
    }
}

#[cfg(test)]
mod migration_tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };
    static SEQ: AtomicU64 = AtomicU64::new(0);
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "autofact-paths-{}-{}",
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
    fn target(t: &Temp) -> NativePaths {
        let directory = t.0.join("user data");
        NativePaths {
            save: directory.join("autofact.map"),
            preferences: directory.join("autofact-ui.cfg"),
            directory,
        }
    }
    #[test]
    fn import_preserves_source_and_upgrades_to_integrity() {
        let t = Temp::new();
        let p = target(&t);
        let source = t.0.join("old.map");
        let text = "# Autofact save v11\nBACKPACK 0 12 0 0 0 0 0 0 0\n";
        fs::write(&source, text).unwrap();
        p.import_legacy(&source).unwrap();
        assert_eq!(fs::read_to_string(&source).unwrap(), text);
        assert!(fs::read_to_string(&p.save)
            .unwrap()
            .starts_with("# AUTOFACT_NATIVE_INTEGRITY 1"));
        let raw = FileSaveStorage::new(&p.save).load().unwrap();
        let mut w = autofact_core::World::new();
        w.load_from_str(&raw).unwrap();
        assert_eq!(w.backpack.get(autofact_core::ItemType::Plate), 12);
    }
    #[test]
    fn import_never_replaces_an_existing_destination() {
        let t = Temp::new();
        let p = target(&t);
        p.prepare().unwrap();
        fs::write(&p.save, "existing, even if invalid").unwrap();
        let source = t.0.join("old.map");
        fs::write(&source, "BACKPACK 0 12 0 0 0 0 0 0 0\n").unwrap();
        assert!(p.import_legacy(&source).is_err());
        assert_eq!(
            fs::read_to_string(&p.save).unwrap(),
            "existing, even if invalid"
        );
        assert_eq!(fs::read_dir(&p.directory).unwrap().count(), 1);
    }
    #[test]
    fn invalid_or_missing_import_does_not_create_destination() {
        let t = Temp::new();
        let p = target(&t);
        let source = t.0.join("old.map");
        assert!(p.import_legacy(&source).is_err());
        for invalid in ["", "# comments\n", "UNKNOWN record\n"] {
            fs::write(&source, invalid).unwrap();
            assert!(p.import_legacy(&source).is_err());
            assert!(!p.save.exists());
        }
        assert!(!p.directory.exists());
    }
    #[test]
    fn simultaneous_imports_cannot_clobber_each_other() {
        let t = Temp::new();
        let p = target(&t);
        p.prepare().unwrap();
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let handles: Vec<_> = (0..2)
            .map(|i| {
                let path = p.save.clone();
                let b = barrier.clone();
                std::thread::spawn(move || {
                    b.wait();
                    FileSaveStorage::new(path)
                        .save_if_absent(&format!("BACKPACK 0 {} 0 0 0 0 0 0 0\n", i + 1))
                        .is_ok()
                })
            })
            .collect();
        assert_eq!(
            handles
                .into_iter()
                .map(|h| usize::from(h.join().unwrap()))
                .sum::<usize>(),
            1
        );
        assert_eq!(fs::read_dir(&p.directory).unwrap().count(), 1);
        assert!(FileSaveStorage::new(&p.save)
            .load()
            .unwrap()
            .starts_with("BACKPACK"));
    }
}
