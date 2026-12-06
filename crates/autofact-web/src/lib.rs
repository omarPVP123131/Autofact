//! Puente WebAssembly minimalista para Autofact.
//!
//! Reutiliza **exactamente** `autofact-core`, `autofact-assets` y `autofact-render`
//! sin duplicar ni una sola línea de simulación, construcción ni de dibujo.
//! Convierte el framebuffer `0xAARRGGBB` a bytes `[R, G, B, A]` para `ImageData` de HTML5 Canvas.

use autofact_assets::{default_palette, Palette, Sprites};
use autofact_core::{BuildKind, BuildMode, Dir, ItemType, World};
use autofact_render::{
    is_over_hotbar,
    mesh3d::{MeshLibrary, MESH_COUNT},
    FrameInput, HudConfig, Projection, SaveStorage, Session, Tool, HEIGHT, MINIMAP_H, MINIMAP_W,
    WIDTH,
};
use std::cell::RefCell;

struct MemorySaveSlot {
    slot: Option<String>,
    dirty_saved: bool,
}

impl SaveStorage for MemorySaveSlot {
    fn save(&mut self, map_text: &str) -> Result<(), String> {
        self.slot = Some(map_text.to_string());
        self.dirty_saved = true;
        Ok(())
    }

    fn load(&mut self) -> Result<String, String> {
        self.slot
            .clone()
            .ok_or_else(|| "no hay partida guardada todavía (usa F5 primero)".to_string())
    }
}

struct WebApp {
    session: Session,
    sprites: Option<Sprites>,
    palette: Palette,
    argb_buf: Vec<u32>,
    rgba_words: Vec<u32>,
    storage: MemorySaveSlot,
    export_cache: Vec<u8>,
    gpu_stream: Vec<f32>,
    scene3d_stream: Vec<f32>,
    mesh_lib: Option<MeshLibrary>,
    mesh_ranges_flat: [u32; MESH_COUNT * 2],
    hover_cache: Vec<u8>,
    minimap_buf: [u8; MINIMAP_W * MINIMAP_H],
}

impl WebApp {
    fn new() -> Self {
        let palette = default_palette();
        // Arranca en HUD Inmersivo limpio (sin muro de atajos de teclado) para lucir la fábrica; `H` alterna.
        let mut hud = HudConfig::from_preset("immersive");
        hud.show_fps = true;
        let session = Session::new(World::demo(), hud, WIDTH, HEIGHT);
        WebApp {
            session,
            sprites: None,
            palette,
            argb_buf: Vec::new(),
            rgba_words: Vec::new(),
            storage: MemorySaveSlot {
                slot: None,
                dirty_saved: false,
            },
            export_cache: Vec::new(),
            gpu_stream: Vec::with_capacity(4096),
            scene3d_stream: Vec::with_capacity(16384),
            mesh_lib: None,
            mesh_ranges_flat: [0; MESH_COUNT * 2],
            hover_cache: Vec::with_capacity(128),
            minimap_buf: [0; MINIMAP_W * MINIMAP_H],
        }
    }

    fn ensure_mesh_lib(&mut self) {
        if self.mesh_lib.is_none() {
            let lib = MeshLibrary::build();
            for (i, r) in lib.ranges.iter().enumerate() {
                self.mesh_ranges_flat[i * 2] = r.index_offset;
                self.mesh_ranges_flat[i * 2 + 1] = r.index_count;
            }
            self.mesh_lib = Some(lib);
        }
    }
}

thread_local! {
    static APP: RefCell<Option<WebApp>> = const { RefCell::new(None) };
}

#[no_mangle]
pub extern "C" fn autofact_init() {
    APP.with(|cell| {
        *cell.borrow_mut() = Some(WebApp::new());
    });
}

#[no_mangle]
pub extern "C" fn autofact_width() -> usize {
    WIDTH
}

#[no_mangle]
pub extern "C" fn autofact_height() -> usize {
    HEIGHT
}

/// Indica (1/0) si la herramienta activa es `Tool::Inspect` (en táctil: 1 dedo mueve la cámara).
#[no_mangle]
pub extern "C" fn autofact_is_inspect_tool() -> u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        match borrow.as_ref() {
            Some(app) if app.session.tool == Tool::Inspect => 1,
            _ => 0,
        }
    })
}

/// Indica (1/0) si las coordenadas de canvas `(mx, my)` están sobre la barra inferior de herramientas.
#[no_mangle]
pub extern "C" fn autofact_is_over_hotbar(mx: f32, my: f32) -> u32 {
    u32::from(is_over_hotbar(mx, my, WIDTH, HEIGHT))
}

/// Devuelve el índice de herramienta activa (`0`=Cursor, `1..=9`=Edificios, `10`=Poste, `11`=GenCarb, `12`=Losa FICSIT, `13`=Demoler) para sincronizar UI táctil.
#[no_mangle]
pub extern "C" fn autofact_active_tool_index() -> u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        let Some(app) = borrow.as_ref() else {
            return 0;
        };
        match app.session.tool {
            Tool::Inspect => 0,
            Tool::Build(BuildKind::Belt) => 1,
            Tool::Build(BuildKind::Underground) => 2,
            Tool::Build(BuildKind::Inserter) => 3,
            Tool::Build(BuildKind::Splitter) => 4,
            Tool::Build(BuildKind::Miner) => 5,
            Tool::Build(BuildKind::Smelter) => 6,
            Tool::Build(BuildKind::Assembler) => 7,
            Tool::Build(BuildKind::Silo) => 8,
            Tool::Build(BuildKind::Lab) => 9,
            Tool::Build(BuildKind::PowerPole) => 10,
            Tool::Build(BuildKind::CoalGenerator) => 11,
            Tool::Build(BuildKind::Depot) => 14,
            Tool::Slab => 12,
            Tool::Demolish => 13,
        }
    })
}

/// Devuelve `1` si `BuildMode::Cost` está activo, `0` si `BuildMode::Sandbox`.
#[no_mangle]
pub extern "C" fn autofact_is_cost_mode() -> u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        match borrow.as_ref() {
            Some(app) if app.session.build_mode == BuildMode::Cost => 1,
            _ => 0,
        }
    })
}

/// Devuelve la dirección actual de construcción (`0`=Este, `1`=Sur, `2`=Oeste, `3`=Norte).
#[no_mangle]
pub extern "C" fn autofact_build_dir() -> u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        let Some(app) = borrow.as_ref() else {
            return 0;
        };
        match app.session.build_dir {
            Dir::East => 0,
            Dir::South => 1,
            Dir::West => 2,
            Dir::North => 3,
        }
    })
}

/// Reserva un bloque temporal en la memoria lineal de WASM para recibir texto desde JS.
#[no_mangle]
pub extern "C" fn autofact_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let ptr = v.as_mut_ptr();
    std::mem::forget(v);
    ptr
}

/// Libera un bloque reservado previamente con `autofact_alloc`.
///
/// # Safety
/// `ptr` y `len` deben provenir de `autofact_alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn autofact_dealloc(ptr: *mut u8, len: usize) {
    let _ = Vec::from_raw_parts(ptr, 0, len);
}

/// Sincroniza el slot de guardado desde `localStorage` del navegador sin reemplazar el mundo activo.
///
/// # Safety
/// `ptr` debe apuntar a `len` bytes UTF-8 válidos.
#[no_mangle]
pub unsafe extern "C" fn autofact_seed_save_slot(ptr: *const u8, len: usize) {
    let slice = std::slice::from_raw_parts(ptr, len);
    if let Ok(text) = std::str::from_utf8(slice) {
        APP.with(|cell| {
            if let Some(app) = cell.borrow_mut().as_mut() {
                app.storage.slot = Some(text.to_string());
            }
        });
    }
}

/// Importa y carga inmediatamente un archivo `.map` subido desde el navegador.
///
/// # Safety
/// `ptr` debe apuntar a `len` bytes UTF-8 válidos.
#[no_mangle]
pub unsafe extern "C" fn autofact_import_map(ptr: *const u8, len: usize) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(text) = std::str::from_utf8(slice) else {
        return 0;
    };
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(app) = borrow.as_mut() else {
            return 0;
        };
        match app.session.world.load_from_str(text) {
            Ok(()) => {
                app.storage.slot = Some(text.to_string());
                app.session.reset_metrics();
                app.session.set_status("Archivo .map importado ✓");
                1
            }
            Err(e) => {
                app.session.set_status(format!("Mapa inválido: {}", e));
                0
            }
        }
    })
}

/// Prepara una instantánea actual del mundo en formato `.map` y devuelve su longitud en bytes.
#[no_mangle]
pub extern "C" fn autofact_prepare_export() -> usize {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(app) = borrow.as_mut() else {
            return 0;
        };
        app.export_cache = app.session.world.save_to_string().into_bytes();
        app.export_cache.len()
    })
}

#[no_mangle]
pub extern "C" fn autofact_export_ptr() -> *const u8 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        match borrow.as_ref() {
            Some(app) => app.export_cache.as_ptr(),
            None => std::ptr::null(),
        }
    })
}

#[no_mangle]
pub extern "C" fn autofact_take_saved_flag() -> u32 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(app) = borrow.as_mut() else {
            return 0;
        };
        if app.storage.dirty_saved {
            app.storage.dirty_saved = false;
            if let Some(ref s) = app.storage.slot {
                app.export_cache = s.as_bytes().to_vec();
            }
            1
        } else {
            0
        }
    })
}

#[no_mangle]
pub extern "C" fn autofact_export_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow.as_ref().map(|a| a.export_cache.len()).unwrap_or(0)
    })
}

/// Ejecuta un fotograma de simulación + construcción + render y devuelve puntero RGBA (`WIDTH * HEIGHT * 4`).
///
/// Bits de `flags`:
/// - `1`: guardar (`F5`)
/// - `2`: cargar (`F9`)
/// - `4`: cambiar HUD (`H`)
/// - `8`: centrar cámara (`C`)
/// - `16`: restablecer zoom (`0`)
/// - `32`: pausar/reanudar (`Espacio`)
/// - `64`: restaurar fábrica `World::demo()`
/// - `128`: rotar (`R`)
/// - `256`: alternar modo Sandbox/Costos (`M`)
/// - `512`: iniciar nueva partida de progresión `World::starter()` (`N`)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn autofact_frame(
    raw_dt: f32,
    move_x: f32,
    move_y: f32,
    has_mouse: u32,
    mouse_x: f32,
    mouse_y: f32,
    scroll_y: f32,
    left_down: u32,
    left_pressed: u32,
    right_down: u32,
    tool_hotkey: i32,
    flags: u32,
) -> *const u8 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if borrow.is_none() {
            *borrow = Some(WebApp::new());
        }
        let app = borrow.as_mut().unwrap();

        if (flags & 64) != 0 {
            app.session.world = World::demo();
            app.session.build_mode = BuildMode::Sandbox;
            app.session.tool = Tool::Inspect;
            app.session.reset_metrics();
            app.session.set_status("Fábrica demo restaurada ✓");
        }

        let hk = if (0..=14).contains(&tool_hotkey) {
            Some(tool_hotkey as u8)
        } else {
            None
        };

        let input = FrameInput {
            move_x,
            move_y,
            mouse_pos: if has_mouse != 0 {
                Some((mouse_x, mouse_y))
            } else {
                None
            },
            scroll_y,
            left_down: left_down != 0,
            left_pressed: left_pressed != 0,
            right_down: right_down != 0,
            tool_hotkey: hk,
            rotate_pressed: (flags & 128) != 0,
            toggle_mode_pressed: (flags & 256) != 0,
            new_starter_pressed: (flags & 512) != 0,
            save_pressed: (flags & 1) != 0,
            load_pressed: (flags & 2) != 0,
            cycle_hud_pressed: (flags & 4) != 0,
            center_cam_pressed: (flags & 8) != 0,
            reset_zoom_pressed: (flags & 16) != 0,
            toggle_pause_pressed: (flags & 32) != 0,
            tech_tree_pressed: (flags & 1048576) != 0,
            reset_fuse_pressed: (flags & 2097152) != 0,
            ..FrameInput::default()
        };

        if app.session.cam.projection != Projection::TopDown {
            app.session.cam.projection = Projection::TopDown;
        }
        app.session.canvas_hotbar_enabled = true;
        app.session
            .update(raw_dt, WIDTH, HEIGHT, &input, &mut app.storage);

        if app.sprites.is_none() {
            app.sprites = Some(Sprites::load());
            app.argb_buf.resize(WIDTH * HEIGHT, 0);
            app.rgba_words.resize(WIDTH * HEIGHT, 0);
        }
        let sprites = app.sprites.as_ref().unwrap();

        app.session
            .render(&mut app.argb_buf, WIDTH, HEIGHT, sprites, &app.palette);

        // Empaquetado 32-bit little-endian directo (`0xFF_BB_GG_RR` = `[R, G, B, 255]`)
        for (&px, out) in app.argb_buf.iter().zip(app.rgba_words.iter_mut()) {
            *out = 0xFF00_0000 | ((px & 0xFF) << 16) | (px & 0xFF00) | ((px >> 16) & 0xFF);
        }

        app.rgba_words.as_ptr() as *const u8
    })
}

/// Paso ultrarrápido de simulación + empaquetado de escena para el motor WebGL2 2.5D con Shaders (`< 0.08 ms`).
///
/// Soporta tamaño de vista dinámico `(view_w, view_h)` para llenar pantallas móviles/escritorio
/// sin barras negras, más presets de cámara libre:
/// - `flags & 1024`: vista orbital lejana (`0.56x`)
/// - `flags & 2048`: primer plano 3D cercano (`2.95x`)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn autofact_step_gpu(
    raw_dt: f32,
    view_w: usize,
    view_h: usize,
    move_x: f32,
    move_y: f32,
    has_mouse: u32,
    mouse_x: f32,
    mouse_y: f32,
    scroll_y: f32,
    left_down: u32,
    left_pressed: u32,
    right_down: u32,
    tool_hotkey: i32,
    flags: u32,
) -> *const f32 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if borrow.is_none() {
            *borrow = Some(WebApp::new());
        }
        let app = borrow.as_mut().unwrap();
        let vw = view_w.max(240);
        let vh = view_h.max(180);
        app.session.canvas_hotbar_enabled = false;

        if (flags & 64) != 0 {
            app.session.world = World::demo();
            app.session.build_mode = BuildMode::Sandbox;
            app.session.tool = Tool::Inspect;
            app.session.reset_metrics();
            app.session.set_status("Fábrica demo restaurada ✓");
        }
        if (flags & 1024) != 0 {
            app.session.set_zoom_preset(0.58, vw, vh);
            app.session
                .set_status("Cámara Libre · Vista estratégica lejana (0.58x)");
        }
        if (flags & 2048) != 0 {
            app.session.cam.center_on(
                app.session.player_x,
                app.session.player_y,
                vw as f32,
                vh as f32,
            );
            app.session.set_zoom_preset(2.95, vw, vh);
            app.session
                .set_status("Cámara Libre · Primer plano 3D cercano (2.95x)");
        }

        let hk = if (0..=14).contains(&tool_hotkey) {
            Some(tool_hotkey as u8)
        } else {
            None
        };

        let input = FrameInput {
            move_x,
            move_y,
            mouse_pos: if has_mouse != 0 {
                Some((mouse_x, mouse_y))
            } else {
                None
            },
            scroll_y,
            left_down: left_down != 0,
            left_pressed: left_pressed != 0,
            right_down: right_down != 0,
            tool_hotkey: hk,
            rotate_pressed: (flags & 128) != 0,
            toggle_mode_pressed: (flags & 256) != 0,
            new_starter_pressed: (flags & 512) != 0,
            save_pressed: (flags & 1) != 0,
            load_pressed: (flags & 2) != 0,
            cycle_hud_pressed: (flags & 4) != 0,
            center_cam_pressed: (flags & 8) != 0,
            reset_zoom_pressed: (flags & 16) != 0,
            toggle_pause_pressed: (flags & 32) != 0,
            tech_tree_pressed: (flags & 1048576) != 0,
            reset_fuse_pressed: (flags & 2097152) != 0,
            ..FrameInput::default()
        };

        app.session.update(raw_dt, vw, vh, &input, &mut app.storage);
        if (flags & 4096) != 0 {
            app.session.focus_escape_pod(vw, vh);
        }
        app.session.pack_gpu_scene(&mut app.gpu_stream);
        app.hover_cache.clear();
        if has_mouse != 0 {
            app.hover_cache
                .extend_from_slice(app.session.compute_hover_label().as_bytes());
        }
        app.gpu_stream.as_ptr()
    })
}

/// Construye (una sola vez) la biblioteca de mallas 3D CAD (`MeshLibrary`) en memoria lineal WASM.
#[no_mangle]
pub extern "C" fn autofact_mesh3d_init() -> usize {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if borrow.is_none() {
            *borrow = Some(WebApp::new());
        }
        let app = borrow.as_mut().unwrap();
        app.ensure_mesh_lib();
        MESH_COUNT
    })
}

#[no_mangle]
pub extern "C" fn autofact_mesh3d_verts_ptr() -> *const f32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .and_then(|a| a.mesh_lib.as_ref())
            .map(|m| m.verts.as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

#[no_mangle]
pub extern "C" fn autofact_mesh3d_verts_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .and_then(|a| a.mesh_lib.as_ref())
            .map(|m| m.verts.len())
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_mesh3d_indices_ptr() -> *const u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .and_then(|a| a.mesh_lib.as_ref())
            .map(|m| m.indices.as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

#[no_mangle]
pub extern "C" fn autofact_mesh3d_indices_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .and_then(|a| a.mesh_lib.as_ref())
            .map(|m| m.indices.len())
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_mesh3d_ranges_ptr() -> *const u32 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .map(|a| a.mesh_ranges_flat.as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

/// Paso completo del motor 3D de mallas poligonales + cámara orbital con ray-picking a `z = 0`:
/// - `flags & 1024`: vista estratégica lejana (`0.58x`)
/// - `flags & 2048`: primer plano 3D cercano (`2.95x`)
/// - `flags & 4096`: enfocar Cápsula Estrellada `EV-07`
/// - `flags & 8192`: restablecer ángulo clásico `47°` (`reset_camera_3d`)
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn autofact_step_3d(
    raw_dt: f32,
    view_w: usize,
    view_h: usize,
    move_x: f32,
    move_y: f32,
    has_mouse: u32,
    mouse_x: f32,
    mouse_y: f32,
    scroll_y: f32,
    left_down: u32,
    left_pressed: u32,
    right_down: u32,
    tool_hotkey: i32,
    flags: u32,
    orbit_yaw_delta: f32,
    orbit_pitch_delta: f32,
    shadow_res: f32,
) -> *const f32 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if borrow.is_none() {
            *borrow = Some(WebApp::new());
        }
        let app = borrow.as_mut().unwrap();
        let vw = view_w.max(240);
        let vh = view_h.max(180);
        app.session.canvas_hotbar_enabled = false;
        if app.session.cam.projection != Projection::Orbit3D {
            app.session.enable_3d_camera(vw, vh);
        }

        if (flags & 64) != 0 {
            app.session.world = World::demo();
            app.session.build_mode = BuildMode::Sandbox;
            app.session.tool = Tool::Inspect;
            app.session.reset_metrics();
            app.session.set_status("Fábrica demo restaurada ✓");
        }
        if (flags & 1024) != 0 {
            app.session.set_zoom_preset(0.58, vw, vh);
            app.session
                .set_status("Cámara 3D · Vista estratégica lejana (0.58x)");
        }
        if (flags & 2048) != 0 {
            app.session.cam.center_on(
                app.session.player_x,
                app.session.player_y,
                vw as f32,
                vh as f32,
            );
            app.session.set_zoom_preset(2.95, vw, vh);
            app.session
                .set_status("Cámara 3D · Primer plano mecánico (2.95x)");
        }
        if (flags & 8192) != 0 {
            app.session.reset_camera_3d(vw, vh);
        }

        let hk = if (0..=14).contains(&tool_hotkey) {
            Some(tool_hotkey as u8)
        } else {
            None
        };

        let input = FrameInput {
            move_x,
            move_y,
            mouse_pos: if has_mouse != 0 {
                Some((mouse_x, mouse_y))
            } else {
                None
            },
            scroll_y,
            left_down: left_down != 0,
            left_pressed: left_pressed != 0,
            right_down: right_down != 0,
            tool_hotkey: hk,
            pipette_pressed: (flags & 65536) != 0,
            rotate_pressed: (flags & 128) != 0,
            toggle_mode_pressed: (flags & 256) != 0,
            new_starter_pressed: (flags & 512) != 0,
            save_pressed: (flags & 1) != 0,
            load_pressed: (flags & 2) != 0,
            cycle_hud_pressed: (flags & 4) != 0,
            center_cam_pressed: (flags & 8) != 0,
            reset_zoom_pressed: (flags & 16) != 0,
            toggle_pause_pressed: (flags & 32) != 0,
            toggle_flow_overlay_pressed: (flags & 16384) != 0,
            toggle_night_pressed: (flags & 32768) != 0,
            cycle_filter_pressed: (flags & 131072) != 0,
            escape_pressed: (flags & 262144) != 0,
            collect_pressed: (flags & 524288) != 0,
            tech_tree_pressed: (flags & 1048576) != 0,
            reset_fuse_pressed: (flags & 2097152) != 0,
            laser_held: (flags & 4194304) != 0,
            orbit_yaw_delta,
            orbit_pitch_delta,
            toggle_first_person_pressed: (flags & 8388608) != 0,
        };

        app.session.update(raw_dt, vw, vh, &input, &mut app.storage);
        if (flags & 4096) != 0 {
            app.session.focus_escape_pod(vw, vh);
        }
        app.session
            .pack_3d_scene(shadow_res.max(512.0), &mut app.scene3d_stream);
        app.hover_cache.clear();
        if has_mouse != 0 {
            app.hover_cache
                .extend_from_slice(app.session.compute_hover_label().as_bytes());
        }
        app.scene3d_stream.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn autofact_scene3d_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow.as_ref().map(|a| a.scene3d_stream.len()).unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_gpu_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow.as_ref().map(|a| a.gpu_stream.len()).unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_status_ptr() -> *const u8 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .map(|a| a.session.status_text().as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

#[no_mangle]
pub extern "C" fn autofact_status_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .map(|a| a.session.status_text().len())
            .unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_hover_ptr() -> *const u8 {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow
            .as_ref()
            .map(|a| a.hover_cache.as_ptr())
            .unwrap_or(std::ptr::null())
    })
}

#[no_mangle]
pub extern "C" fn autofact_hover_len() -> usize {
    APP.with(|cell| {
        let borrow = cell.borrow();
        borrow.as_ref().map(|a| a.hover_cache.len()).unwrap_or(0)
    })
}

#[no_mangle]
pub extern "C" fn autofact_minimap_ptr() -> *const u8 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(app) = borrow.as_mut() else {
            return std::ptr::null();
        };
        app.session.pack_minimap(&mut app.minimap_buf);
        app.minimap_buf.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn autofact_minimap_pan(cx: f32, cy: f32, view_w: usize, view_h: usize) {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(app) = borrow.as_mut() {
            app.session
                .pan_to_cell(cx, cy, view_w.max(240), view_h.max(180));
        }
    });
}

/// Acciones rápidas del Panel Interactivo de Maquinaria (abierto con Clic Izquierdo):
/// - `0`: cerrar selección
/// - `1`: rotar máquina seleccionada en el sitio (`rotate_selected`)
/// - `2`: demoler máquina seleccionada
/// - `3`: clonar con Pipeta (`Q`)
/// - `4`: filtro = `None` (Todo / Balanceo 1:1:1)
/// - `5`: filtro = `Some(ItemType::Ore)` (Mena Fe)
/// - `6`: filtro = `Some(ItemType::Plate)` (Placa Fe)
/// - `7`: Cinta Subterránea -> `Entrada ↓` (`is_exit = false`)
/// - `8`: Cinta Subterránea -> `Salida ↑` (`is_exit = true`)
/// - `9`: ciclar filtro/modo/receta (`F`)
/// - `10`: filtro = `Some(ItemType::CopperOre)` (Mena Cu)
/// - `11`: filtro = `Some(ItemType::CopperPlate)` (Placa Cu)
/// - `12`: filtro = `Some(ItemType::CopperWire)` (Bobina Cu)
/// - `13`: filtro = `Some(ItemType::IronGear)` (Engranaje Fe)
/// - `14`: filtro = `Some(ItemType::Circuit)` (Módulo Tel.)
/// - `15..=17`: Fundición -> `Auto` / `Iron` / `Copper`
/// - `18..=20`: Ensambladora -> `CopperWire` / `IronGear` / `TelemetryModule`
/// - `21`: recoger salida de la entidad seleccionada a la Mochila (`G`)
/// - `22`: recoger de Silo/máquina cercana a la Mochila (`G`)
#[no_mangle]
pub extern "C" fn autofact_inspector_action(action: u32) {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(app) = borrow.as_mut() {
            app.session.control_action(action);
        }
    });
}

/// Encola `qty` unidades de `recipe_idx` (`0..=5`) en el Taller Portátil del Pionero (`[I]`).
#[no_mangle]
pub extern "C" fn autofact_hand_craft(recipe_idx: u32, qty: u32) -> u32 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(app) = borrow.as_mut() {
            app.session
                .enqueue_hand_craft_action(recipe_idx as u8, qty.min(100) as u16) as u32
        } else {
            0
        }
    })
}

/// Cancela `1` o todo un lote (`cancel_all != 0`) en la cola del Taller Portátil del Pionero.
#[no_mangle]
pub extern "C" fn autofact_cancel_hand_craft(slot_idx: u32, cancel_all: u32) -> u32 {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(app) = borrow.as_mut() {
            app.session
                .cancel_hand_craft_action(slot_idx as usize, cancel_all != 0) as u32
        } else {
            0
        }
    })
}

/// Inicia una partida limpia en un planeta abierto generado determinísticamente por `seed`.
#[no_mangle]
pub extern "C" fn autofact_new_planet_seed(
    seed_lo: u32,
    seed_hi: u32,
    view_w: usize,
    view_h: usize,
) {
    let seed = ((seed_hi as u64) << 32) | (seed_lo as u64);
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(app) = borrow.as_mut() {
            app.session
                .start_planet_with_seed(seed, view_w.max(240), view_h.max(180));
        }
    });
}

/// Consultas compactas sin referencias persistentes a la memoria WASM.
#[no_mangle]
pub extern "C" fn autofact_smart_available(recipe: u32) -> u32 {
    APP.with(|cell| {
        cell.borrow()
            .as_ref()
            .and_then(|a| {
                autofact_core::HandRecipeId::from_index(recipe as usize)
                    .map(|r| a.session.world.max_smart_craftable(r))
            })
            .unwrap_or(0)
    })
}
#[no_mangle]
pub extern "C" fn autofact_depot_count() -> u32 {
    APP.with(|c| {
        c.borrow()
            .as_ref()
            .map(|a| a.session.world.depots.iter().count() as u32)
            .unwrap_or(0)
    })
}
/// field 0=x,1=y,2=selected,3=role,4=target x,5=target y,6=stored,7=trucks.
#[no_mangle]
pub extern "C" fn autofact_depot_info(index: u32, field: u32) -> i32 {
    APP.with(|c| {
        let b = c.borrow();
        let Some(a) = b.as_ref() else {
            return 0;
        };
        let w = &a.session.world;
        let Some((id, d)) = w.depots.iter().nth(index as usize) else {
            return 0;
        };
        let p = w.positions.get(id).unwrap();
        match field {
            0 => p.x,
            1 => p.y,
            2 => i32::from(a.session.selected_depot() == Some(id)),
            3 => i32::from(d.role == autofact_core::DepotRole::Receive),
            4 | 5 => d
                .target_depot
                .and_then(|t| w.positions.get(t))
                .map(|p| if field == 4 { p.x } else { p.y })
                .unwrap_or(i32::MIN),
            6 => d.storage.total() as i32,
            7 => w.trucks.iter().filter(|(_, t)| t.home_depot == id).count() as i32,
            _ => 0,
        }
    })
}
#[no_mangle]
pub extern "C" fn autofact_depot_link(x: i32, y: i32) -> u32 {
    APP.with(|c| {
        let mut b = c.borrow_mut();
        let Some(a) = b.as_mut() else {
            return 0;
        };
        let Some(home) = a.session.selected_depot() else {
            return 0;
        };
        let Some(target) = a.session.world.depot_at(x, y) else {
            return 0;
        };
        u32::from(a.session.world.set_depot_target(home, target))
    })
}
#[no_mangle]
pub extern "C" fn autofact_depot_receive() {
    APP.with(|c| {
        if let Some(a) = c.borrow_mut().as_mut() {
            if let Some(id) = a.session.selected_depot() {
                let d = a.session.world.depots.get_mut(id).unwrap();
                d.role = autofact_core::DepotRole::Receive;
                d.target_depot = None;
            }
        }
    })
}

#[no_mangle]
pub extern "C" fn autofact_available_item(index: u32) -> u32 {
    APP.with(|c| {
        c.borrow()
            .as_ref()
            .and_then(|a| {
                ItemType::from_index(index as usize)
                    .map(|it| a.session.world.available_for_build(it))
            })
            .unwrap_or(0)
    })
}

/// Telemetría contextual sin alterar la cabecera SCENE3D.
#[no_mangle]
pub extern "C" fn autofact_machine_info(field: u32) -> i32 {
    APP.with(|c| {
        let b = c.borrow();
        let Some(a) = b.as_ref() else {
            return -1;
        };
        a.session.machine_info(field)
    })
}
#[no_mangle]
pub extern "C" fn autofact_machine_item(index: u32, flow: u32) -> u32 {
    APP.with(|c| {
        let b = c.borrow();
        let Some(a) = b.as_ref() else {
            return 0;
        };
        a.session.machine_item(index, flow)
    })
}
#[no_mangle]
pub extern "C" fn autofact_factory_issue(field: u32) -> u32 {
    APP.with(|c| {
        c.borrow()
            .as_ref()
            .map(|a| {
                let w = &a.session.world;
                match field {
                    0 => w
                        .miners
                        .iter()
                        .filter(|(id, _)| {
                            w.positions
                                .get(*id)
                                .map_or(false, |p| w.vein_stock.get(&(p.x, p.y)) == Some(&0))
                        })
                        .count() as u32,
                    1 => w.labs.iter().filter(|(_, l)| l.project.is_none()).count() as u32,
                    2 => w.disabled_entities.len() as u32,
                    3 => w
                        .labs
                        .iter()
                        .filter(|(_, l)| l.project.map_or(false, |t| w.research.can_research(t)))
                        .count() as u32,
                    _ => 0,
                }
            })
            .unwrap_or(0)
    })
}
