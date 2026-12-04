#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
//! Native executable. Diagnostics work without a display server.
use autofact_assets::{default_palette, Sprites};
use autofact_core::World;
use autofact_render::{native_paths::NativePaths, run_world, HudConfig};
use std::path::PathBuf;
#[derive(Debug, Default, PartialEq)]
struct Options {
    help: bool,
    version: bool,
    paths: bool,
    import: Option<PathBuf>,
}
fn parse(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Options, String> {
    let mut o = Options::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help" | "-h") => o.help = true,
            Some("--version") => o.version = true,
            Some("--paths") => o.paths = true,
            Some("--hq" | "--cpu") => {}
            Some("--import-legacy") => {
                if o.import.is_some() {
                    return Err("--import-legacy repetido".into());
                }
                o.import = Some(
                    args.next()
                        .ok_or("Falta el archivo de --import-legacy")?
                        .into(),
                );
            }
            _ => {
                return Err(format!(
                    "Opción desconocida: {} (usa --help)",
                    arg.to_string_lossy()
                ))
            }
        }
    }
    if u8::from(o.paths) + u8::from(o.import.is_some()) + u8::from(o.version) + u8::from(o.help) > 1
    {
        return Err("Usa una sola acción: --help, --version, --paths o --import-legacy".into());
    }
    Ok(o)
}
fn execute() -> Result<(), String> {
    let options = parse(std::env::args_os().skip(1))?;
    if options.help {
        println!("Autofact · alfa nativa independiente\n\nUso: autofact [--hq] [--cpu]\n  --hq                 Sombras de alta calidad\n  --cpu                Respaldo de diagnóstico 2D sin OpenGL\n  --paths              Mostrar rutas de datos sin crear archivos ni abrir ventana\n  --import-legacy MAP  Validar y copiar una partida antigua; nunca reemplaza la actual\n  --version            Mostrar versión\n\nAUTOFACT_DATA_DIR cambia la carpeta de datos (también permite modo portable).\nLinux: XDG_DATA_HOME/autofact o HOME/.local/share/autofact.\nmacOS: HOME/Library/Application Support/Autofact.\nWindows: LOCALAPPDATA/Autofact (alternativa APPDATA).\n\nI: inventario · T: investigación · V: láser · Esc: cerrar interfaz\nF5/F9: guardar/cargar en la ruta mostrada con --paths.\nInicio: Continuar / Nueva partida / Fábrica de prueba.\nCerrar solicita confirmación si el mundo tiene cambios; no hay autoguardado.\nLa importación explícita conserva el original y sale sin abrir una ventana.");
        return Ok(());
    }
    if options.version {
        println!("Autofact v0.9-native-alpha.13");
        return Ok(());
    }
    let paths = NativePaths::discover()?;
    if options.paths {
        println!(
            "Datos: {}\nPartida: {}\nPreferencias: {}",
            paths.directory.display(),
            paths.save.display(),
            paths.preferences.display()
        );
        return Ok(());
    }
    if let Some(source) = options.import {
        paths.import_legacy(&source)?;
        println!(
            "Partida importada: {}\nOriginal conservado: {}\nElige Continuar al iniciar para cargarla.",
            paths.save.display(),
            source.display()
        );
        return Ok(());
    }
    eprintln!("[Autofact] Partida: {}", paths.save.display());
    if let Ok(cwd) = std::env::current_dir() {
        if let Some(old) = paths.legacy_hint(&cwd) {
            eprintln!("[Autofact] Partida antigua detectada: {}. Usa --import-legacy ARCHIVO para copiarla sin sobrescribir.",old.display());
        }
    }
    let world = World::demo();
    let sprites = Sprites::load();
    let palette = default_palette();
    let hud = HudConfig::from_preset("immersive");
    run_world(world, &sprites, &palette, &hud)
}
fn main() {
    if let Err(e) = execute() {
        eprintln!("Error: {e}");
        #[cfg(windows)]
        if std::env::args_os()
            .skip(1)
            .all(|a| a == "--cpu" || a == "--hq")
        {
            // A GUI executable has no console when double-clicked. Fatal startup
            // errors must remain visible. CLI diagnostics still use redirected IO.
            #[link(name = "user32")]
            unsafe extern "system" {
                fn MessageBoxW(
                    hwnd: *mut std::ffi::c_void,
                    text: *const u16,
                    title: *const u16,
                    flags: u32,
                ) -> i32;
            }
            let text: Vec<u16> = format!("No se pudo iniciar Autofact.\n\n{e}")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            let title: Vec<u16> = "Autofact".encode_utf16().chain(Some(0)).collect();
            unsafe {
                MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10);
            }
        }
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn args(a: &[&str]) -> Result<Options, String> {
        parse(a.iter().map(std::ffi::OsString::from))
    }
    #[test]
    fn cli_actions_are_unambiguous() {
        assert!(args(&["--paths"]).unwrap().paths);
        assert!(args(&["--cpu", "--hq"]).is_ok());
        assert!(args(&["--paths", "--version"]).is_err());
        assert!(args(&["--bogus"]).is_err());
    }
    #[test]
    fn cli_import_requires_one_source() {
        assert!(args(&["--import-legacy"]).is_err());
        assert!(args(&["--import-legacy", "one", "--import-legacy", "two"]).is_err());
        assert_eq!(
            args(&["--import-legacy", "with spaces.map"])
                .unwrap()
                .import,
            Some(PathBuf::from("with spaces.map"))
        );
    }
}
