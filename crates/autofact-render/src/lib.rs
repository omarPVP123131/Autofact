//! Render y sesión interactiva de Autofact.
//!
//! Arquitectura desacoplada (lección Factorio):
//! - La **simulación** y reglas económicas viven en `autofact-core` (0 deps).
//! - `Session` gestiona herramientas de construcción (`1..5`, `Q`, `X`, `R`, `M`, `N`),
//!   arrastre inteligente de cintas, previsualización *ghost* (`1×1` y `2×2`),
//!   cámara libre, acumulador determinista (`TICK_DT`), meta de `30 placas/min` y HUD.
//! - Tanto el ejecutable nativo (`minifb`) como WebAssembly (`autofact-web`)
//!   usan exactamente la misma `Session` y el mismo pipeline gráfico.

#[cfg(not(target_arch = "wasm32"))]
mod action_feedback;
mod camera;
mod controls;
#[cfg(not(target_arch = "wasm32"))]
#[path = "desktop/mod.rs"]
pub mod desktop_ui;
mod draw;
mod factory_motion;
mod generator_status;
#[cfg(feature = "gpu-window")]
pub mod gpu_gl;
mod hud;
#[cfg(feature = "gpu-window")]
mod hud_profile;
#[cfg(test)]
mod light_bounds_contract;
mod machine_signal;
#[cfg(feature = "window")]
mod native_audio;
#[cfg(feature = "window")]
mod native_focus;
#[cfg(not(target_arch = "wasm32"))]
mod native_lan;
#[cfg(not(target_arch = "wasm32"))]
pub mod native_replica;
#[cfg(not(target_arch = "wasm32"))]
mod placement_preview;
#[cfg(feature = "gpu-window")]
mod render_profile;
mod session;
#[cfg(not(target_arch = "wasm32"))]
mod startup_guide;
// Read-only diagnostics are also required by production_diagnosis on Wasm.
pub mod hud_feedback;
pub mod mesh3d;
#[cfg(not(target_arch = "wasm32"))]
pub mod native_flow;
#[cfg(not(target_arch = "wasm32"))]
pub mod native_paths;
#[cfg(not(target_arch = "wasm32"))]
pub mod native_storage;
pub mod production_diagnosis;
#[cfg(not(target_arch = "wasm32"))]
mod ui_assets;
pub mod vfx;

pub use camera::{
    Camera, Camera3dMatrices, Projection, DEFAULT_ORBIT_PITCH, DEFAULT_ORBIT_YAW, MAX_ORBIT_PITCH,
    MIN_ORBIT_PITCH,
};
pub use hud::{
    draw_hud, draw_machine_ui, hotbar_action_at, is_over_hotbar, is_over_machine_ui,
    machine_ui_action_at, HotbarAction, HudConfig, HudMode, HudStats, MachineControlKind,
    MachineUiAction, MachineUiData, Tool,
};
use mesh3d::MeshId;
pub use mesh3d::{FIRST_TRANSLUCENT_MESH, MESH_COUNT};

use autofact_assets::{BeltShape, Palette, Sprites};
use autofact_core::{
    pole_can_link_ev07, pole_can_link_generator, poles_within_wire_range, BiomeKind, BuildKind,
    BuildMode, ChunkCoord, Dir, EntityPowerStatus, Footprint, HandRecipeId, ItemType, LaserTarget,
    PlaceError, Position, PropKind, RecipeId, SmelterMode, TechId, World, CHUNK_SIZE,
    COAL_GEN_BURN_TIME, COAL_GEN_MAX_COAL, COAL_GEN_MAX_WOOD, COAL_GEN_OUTPUT_MW,
    DEFAULT_PLANET_SEED, EV07_REACTOR_MW, EV07_WIRE_ANCHOR, LAB_MAX_MODULES,
    PHASE1_GOAL_PLATES_PER_MIN, POD_RESEARCH_TIME, POLE_SUPPLY_RADIUS, SLAB_PLATE_COST,
    SLAB_SPEED_MULTIPLIER, TICK_DT, UNDERGROUND_MAX_SPAN,
};
use draw::{belt_item_world_center, infer_belt_shape, EngineerPose, GhostSpec};
use std::collections::VecDeque;
use vfx::{ParticleKind, VfxState};

pub const CELL: usize = 32;
pub const GRID_W: usize = 32;
pub const GRID_H: usize = 20;
pub const WIDTH: usize = GRID_W * CELL; // 1024 px
pub const HEIGHT: usize = GRID_H * CELL; // 640 px

/// Offset dentro de la cabecera `3D` donde empiezan los conteos por `MeshId` (`0..MESH_COUNT`).
pub const SCENE3D_COUNTS_OFFSET: usize = 184;
/// Cabecera fija (en `f32`) del paquete de escena 3D compartido entre OpenGL 3.3 y WebGL2.
pub const SCENE3D_HEADER_FLOATS: usize = SCENE3D_COUNTS_OFFSET + MESH_COUNT;
pub const SCENE3D_INST_FLOATS: usize = 12;
pub const SCENE3D_LIGHT_FLOATS: usize = 8;
pub const SCENE3D_PARTICLE_FLOATS: usize = 8;

/// Duración de un día planetario completo en modo `SolarMode::AutoCycle` (segundos).
pub const SOLAR_CYCLE_SECS: f32 = 180.0;

/// Modo de iluminación solar planetaria (alternable con `L` o el reloj solar del HUD).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SolarMode {
    /// Ciclo continuo suave: Día industrial -> Atardecer dorado -> Noche Factorio -> Amanecer.
    AutoCycle,
    /// Sol industrial fijo de mediodía (máximo contraste de lectura).
    FixedDay,
    /// Noche profunda fija estilo Factorio con linterna frontal siempre activa.
    FixedNight,
}

impl SolarMode {
    #[inline]
    pub const fn next(self) -> Self {
        match self {
            SolarMode::AutoCycle => SolarMode::FixedDay,
            SolarMode::FixedDay => SolarMode::FixedNight,
            SolarMode::FixedNight => SolarMode::AutoCycle,
        }
    }

    #[inline]
    pub const fn code(self) -> u8 {
        match self {
            SolarMode::AutoCycle => 0,
            SolarMode::FixedDay => 1,
            SolarMode::FixedNight => 2,
        }
    }
}

/// Dimensiones y escala de la rejilla exploratoria del Radar Planetario (`64×44` px × `2` celdas/px = `128×88` celdas).
pub const MINIMAP_X0: i32 = -48;
pub const MINIMAP_Y0: i32 = -34;
pub const MINIMAP_W: usize = 64;
pub const MINIMAP_H: usize = 44;
pub const MINIMAP_CELL_STEP: i32 = 2;

const PLAYER_SPEED: f32 = 210.0;
const PLAYER_RADIUS: f32 = 9.2;
const BELT_PUSH_SPEED: f32 = 56.0;
const DEFAULT_ZOOM: f32 = 1.68;
const STATUS_DURATION: f32 = 3.4;
/// Caja de colisión en píxeles de mundo de la Cápsula de Evacuación Estrellada al Oeste de la base.
pub const ESCAPE_POD_WORLD_X: f32 = -2.65 * CELL as f32;
pub const ESCAPE_POD_WORLD_Y: f32 = 9.55 * CELL as f32;

/// Estado de entrada de un fotograma, independiente del sistema de ventanas o navegador.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameInput {
    pub toggle_first_person_pressed: bool,
    pub move_x: f32,
    pub move_y: f32,
    pub mouse_pos: Option<(f32, f32)>,
    pub scroll_y: f32,
    /// Botón primario mantenido (colocar / arrastrar cintas / barrer demolición).
    pub left_down: bool,
    /// Flanco de subida del botón primario (clic único).
    pub left_pressed: bool,
    /// Botón secundario mantenido (arrastre = paneo de cámara; clic corto = demoler).
    pub right_down: bool,
    /// Atajo directo de herramienta: `0`=Cursor, `1..=5`=Edificios, `6`=Demoler.
    pub tool_hotkey: Option<u8>,
    /// Pulsación única: Pipeta contextual estilo Factorio (`Q` o clic central sin arrastrar).
    pub pipette_pressed: bool,
    /// Pulsación única: rotar orientación (`R`).
    pub rotate_pressed: bool,
    /// Pulsación única: alternar Sandbox Libre / Costos desde Silo (`M`).
    pub toggle_mode_pressed: bool,
    /// Pulsación única: iniciar mapa limpio de progresión (`N`).
    pub new_starter_pressed: bool,
    /// Pulsación única: guardar partida (`F5`).
    pub save_pressed: bool,
    /// Pulsación única: cargar partida (`F9`).
    pub load_pressed: bool,
    /// Pulsación única: alternar modo de HUD (`H`).
    pub cycle_hud_pressed: bool,
    /// Pulsación única: centrar cámara en el ingeniero (`C`).
    pub center_cam_pressed: bool,
    /// Pulsación única: restablecer zoom (`0`).
    pub reset_zoom_pressed: bool,
    /// Pulsación única: pausar/reanudar simulación (`Espacio`).
    pub toggle_pause_pressed: bool,
    /// Pulsación única: alternar overlay diagnóstico de flujo y cuellos de botella (`Tab` / botón `Flujo`).
    pub toggle_flow_overlay_pressed: bool,
    /// Pulsación única: ciclar filtro/modo/receta de la máquina seleccionada o bajo el cursor (`F`).
    pub cycle_filter_pressed: bool,
    /// Pulsación única: recoger materiales de máquina/Silo seleccionado o cercano a la Mochila (`G`).
    pub collect_pressed: bool,
    /// Pulsación única: abrir/cerrar el Árbol Tecnológico de `EV-07` (`T`).
    pub tech_tree_pressed: bool,
    /// Pulsación única: rearmar disyuntor / fusible eléctrico saltado (`E`).
    pub reset_fuse_pressed: bool,
    /// Tecla mantenida: disparar el Láser Extractor del Pionero sobre la celda apuntada (`V`).
    pub laser_held: bool,
    /// Pulsación única: cerrar interfaz de maquinaria activa o soltar herramienta (`Esc`).
    pub escape_pressed: bool,
    /// Pulsación única: ciclar modo solar (`Auto` / `Día fijo` / `Noche fija` con `L`).
    pub toggle_night_pressed: bool,
    /// Delta suave de órbita 3D horizontal (`yaw` en radianes, ej. arrastrar con botón central o `[` / `]`).
    pub orbit_yaw_delta: f32,
    /// Delta suave de inclinación 3D (`pitch` en radianes, ej. `PgUp`/`PgDn` o gesto de inclinación).
    pub orbit_pitch_delta: f32,
}

/// Abstracción mínima de persistencia para compartir guardado entre escritorio y navegador.
pub trait SaveStorage {
    fn save(&mut self, map_text: &str) -> Result<(), String>;
    fn load(&mut self) -> Result<String, String>;
}

/// Sesión interactiva completa (estado de construcción + cámara + mundo simulado).
pub struct Session {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) belt_feedback: crate::action_feedback::Journal,
    pub(crate) remote_engineer: Option<[f32; 4]>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) lan_client: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) lan_topology: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) lan_commands: Vec<autofact_net::Command>,
    pub world: World,
    pub cam: Camera,
    camera_return: Option<session::first_person::CameraReturn>,
    camera_pointer_blocked: bool,
    pub hud: HudConfig,
    pub tool: Tool,
    pub build_dir: Dir,
    pub build_mode: BuildMode,
    pub goal_reached: bool,
    pub player_x: f32,
    pub player_y: f32,
    pub player_vx: f32,
    pub player_vy: f32,
    pub player_angle: f32,
    pub walk_phase: f32,
    footstep_acc: f32,
    pub player_facing: Dir,
    pub vfx: VfxState,
    pub paused: bool,
    /// Si es `true`, muestra en toda la fábrica el overlay `Alt` de flujo, cuellos de botella y puertos E/S.
    pub flow_overlay: bool,
    /// Refleja si la escena está actualmente en penumbra/noche (`night_factor > 0.45`).
    pub night_mode: bool,
    /// Modo solar activo (`AutoCycle`, `FixedDay`, `FixedNight`).
    pub solar_mode: SolarMode,
    /// Fase normalizada del reloj planetario (`0.0..1.0` -> `00:00..24:00`). Arranca a las `10:30` (`0.4375`).
    pub solar_phase: f32,
    pub sim_time: f32,
    pub fps: f32,
    /// Si es `true`, la cámara sigue suavemente al ingeniero hasta que el usuario arrastre la vista.
    pub cam_follow: bool,
    /// Si es `true`, reserva la franja inferior del lienzo para la hotbar dibujada por CPU (`minifb`).
    pub canvas_hotbar_enabled: bool,
    /// Celda ancla seleccionada para el Inspector técnico estilo Satisfactory/Factorio.
    pub selected_cell: Option<(i32, i32)>,
    pub(crate) machine_clipboard: Option<autofact_core::MachineConfiguration>,
    prev_any_tripped: bool,
    sfx_seq: u16,
    sfx_kind: u8,
    cam_vx: f32,
    cam_vy: f32,
    target_zoom: f32,
    target_yaw: f32,
    target_pitch: f32,
    zoom_anchor: (f32, f32),
    acc: f32,
    last_mouse: (f32, f32),
    left_pan_last: (f32, f32),
    left_press_origin: (f32, f32),
    left_dragged: bool,
    mouse_screen: Option<(f32, f32)>,
    was_left_down: bool,
    left_consumed_by_ui: bool,
    last_drag_cell: Option<(i32, i32)>,
    was_right_down: bool,
    right_press_origin: (f32, f32),
    right_dragged: bool,
    hover_cell: Option<(i32, i32)>,
    hover_world: Option<(f32, f32)>,
    flash_aim: [f32; 3],
    /// Celda bloqueada al mantener Clic Izquierdo en modo `Tool::Inspect` sobre un `LaserTarget`.
    laser_lock_cell: Option<(i32, i32)>,
    /// Celda actualmente cortada por el Láser Extractor 3D del Pionero en este fotograma.
    laser_active_cell: Option<(i32, i32)>,
    laser_timer: f32,
    laser_progress_norm: f32,
    laser_active_kind: u8,
    last_hand_craft_seq: u32,
    loot_popup_seq: u16,
    loot_popup_gx: f32,
    loot_popup_gy: f32,
    loot_popup_item: u8,
    loot_popup_count: u32,
    status: String,
    status_timer: f32,
    /// Placas brutas producidas por las fundiciones y entregadas a silos (inmune a gastos/reembolsos).
    total_plates_produced: u64,
    plate_history: VecDeque<(f32, u64)>,
    plates_per_min: f32,
    /// Buffers reutilizables para evitar reservas dinámicas en cada tick.
    silo_snap_buf: Vec<((i32, i32), u32)>,
    active_smelters_buf: Vec<(f32, f32)>,
    active_miners_buf: Vec<(f32, f32)>,
    belt_motion: factory_motion::BeltMotion,
    belt_transfers: Vec<autofact_core::BeltTransfer>,
    machine_motion: std::collections::HashMap<autofact_core::EntityId, f32>,
    mesh_buckets_buf: [Vec<f32>; MESH_COUNT],
    /// Caché del fondo estático (suelo + vetas + rejilla) para el backend por CPU.
    bg_cache: Vec<u32>,
    bg_cache_key: Option<(u32, u32, u32, usize, usize, usize)>,
}

/// Read-only render prerequisite; mirrors existing core conditions, never advances a timer.
fn smelter_visual_active(w: &World, id: autofact_core::EntityId) -> bool {
    w.smelters
        .get(id)
        .map(|sm| {
            w.entity_can_operate(id)
                && sm.input_ore > 0
                && sm.output_plates < autofact_core::systems::SMELTER_MAX_OUTPUT
        })
        .unwrap_or(false)
}

fn dir_es(d: Dir) -> &'static str {
    match d {
        Dir::East => "Este (→)",
        Dir::South => "Sur (↓)",
        Dir::West => "Oeste (←)",
        Dir::North => "Norte (↑)",
    }
}

/// Interpolación angular por el arco más corto (`-PI .. PI`).
#[inline]
fn lerp_angle(from: f32, to: f32, t: f32) -> f32 {
    let mut diff = (to - from).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    (from + diff * t).rem_euclid(std::f32::consts::TAU)
}

// ============================================================================
// Backend de ventana nativa (`minifb`), activo con la feature `window` (default)
// ============================================================================

/// Ejecuta el juego nativo de escritorio:
/// - Por defecto arranca el **motor GPU OpenGL 3.3 Core** (`gpu-window`) compartiendo los mismos
///   shaders `.glsl` y modelos 3D `45°` que la versión WebGL2.
/// - Si se pasa `--cpu` o el entorno no dispone de aceleración OpenGL 3.3, cae automáticamente
///   al respaldo diagnóstico CPU (`minifb`, mundo 2D, no paridad visual con 3D).
#[cfg(any(feature = "gpu-window", feature = "window"))]
pub fn run_world(
    world: World,
    sprites: &Sprites,
    palette: &Palette,
    hud: &HudConfig,
) -> Result<(), String> {
    #[cfg(feature = "gpu-window")]
    let mut world = world;
    #[cfg(feature = "gpu-window")]
    let force_cpu = std::env::args().any(|a| a == "--cpu");

    #[cfg(feature = "gpu-window")]
    if !force_cpu {
        match gpu_gl::run_world_gpu(world, sprites, hud) {
            Ok(()) => return Ok(()),
            Err((recovered_world, err)) => {
                world = recovered_world;
                eprintln!(
                    "[Autofact] Aviso: OpenGL 3.3 no disponible ({}). Activando respaldo CPU minifb...",
                    err
                );
            }
        }
    }

    #[cfg(feature = "window")]
    {
        return run_world_cpu(world, sprites, palette, hud);
    }

    #[cfg(not(feature = "window"))]
    {
        let _ = (world, sprites, palette, hud);
        Err("No hay backend de ventana disponible".to_string())
    }
}

/// Respaldo nativo de escritorio en CPU con `minifb` a 60 FPS y delta-time real.
#[cfg(feature = "window")]
pub fn run_world_cpu(
    world: World,
    sprites: &Sprites,
    palette: &Palette,
    hud: &HudConfig,
) -> Result<(), String> {
    use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
    use std::time::Instant;

    const WIDTH: usize = 1100;
    const HEIGHT: usize = 820;
    let paths = native_paths::NativePaths::discover()?;
    paths.prepare()?;

    let mut window = Window::new(
        "Autofact — diagnóstico CPU 2D",
        WIDTH,
        HEIGHT,
        WindowOptions {
            resize: true,
            ..WindowOptions::default()
        },
    )
    .map_err(|e| format!("no se pudo crear la ventana: {:?}", e))?;

    window.set_target_fps(60);
    let text_input = crate::desktop_ui::NativeTextInput::install(&mut window);
    eprintln!("[Autofact] Renderer: CPU diagnóstico 2D");

    let mut buffer: Vec<u32> = vec![0; WIDTH * HEIGHT];
    let mut session = Session::new(world, *hud, WIDTH, HEIGHT);
    session.canvas_hotbar_enabled = false;
    let mut native_ui = desktop_ui::DesktopUi::default();
    native_ui.set_save_path(&paths.save);
    native_ui.enable_native_lifecycle();
    native_ui.load_preferences(&paths.preferences);
    native_ui.init_native_lan(&mut session);
    let mut ui_pixels = vec![0u32; WIDTH * HEIGHT];
    let mut storage = native_storage::FileSaveStorage::new(&paths.save);
    let mut last_instant = Instant::now();
    let mut prev_left_down = false;
    let mut focus = native_focus::FocusGate::default();
    let mut audio = native_audio::NativeAudio::start();

    loop {
        let (raw_width, raw_height) = window.get_size();
        let (width, height) = native_focus::drawable_size(raw_width, raw_height);
        buffer.resize(width * height, 0);
        ui_pixels.resize(width * height, 0);
        if window.take_close_request() {
            native_ui.request_native_exit(&mut session);
        }
        if native_ui.native_exit_ready() {
            break;
        }
        let now = Instant::now();
        let raw_dt = now.duration_since(last_instant).as_secs_f32();
        last_instant = now;

        let mut mx = 0.0f32;
        let mut my = 0.0f32;
        if window.is_key_down(Key::W) || window.is_key_down(Key::Up) {
            my -= 1.0;
        }
        if window.is_key_down(Key::S) || window.is_key_down(Key::Down) {
            my += 1.0;
        }
        if window.is_key_down(Key::A) || window.is_key_down(Key::Left) {
            mx -= 1.0;
        }
        if window.is_key_down(Key::D) || window.is_key_down(Key::Right) {
            mx += 1.0;
        }

        let scroll_y = window.get_scroll_wheel().map(|(_, y)| y).unwrap_or(0.0);
        let mouse_pos = window.get_mouse_pos(MouseMode::Pass);
        let left_down = window.get_mouse_down(MouseButton::Left);
        let left_pressed = left_down && !prev_left_down;
        prev_left_down = left_down;

        let pipette_pressed = window.is_key_pressed(Key::Q, KeyRepeat::No);
        let tool_hotkey = if window.is_key_pressed(Key::Key1, KeyRepeat::No) {
            Some(1)
        } else if window.is_key_pressed(Key::Key2, KeyRepeat::No) {
            Some(2)
        } else if window.is_key_pressed(Key::Key3, KeyRepeat::No) {
            Some(3)
        } else if window.is_key_pressed(Key::Key4, KeyRepeat::No) {
            Some(4)
        } else if window.is_key_pressed(Key::Key5, KeyRepeat::No) {
            Some(5)
        } else if window.is_key_pressed(Key::Key6, KeyRepeat::No) {
            Some(6)
        } else if window.is_key_pressed(Key::Key7, KeyRepeat::No) {
            Some(7)
        } else if window.is_key_pressed(Key::Key8, KeyRepeat::No) {
            Some(8)
        } else if window.is_key_pressed(Key::Key9, KeyRepeat::No) {
            Some(native_ui.quickbar[8])
        } else if window.is_key_pressed(Key::Key0, KeyRepeat::No) {
            Some(native_ui.quickbar[9])
        } else if window.is_key_pressed(Key::B, KeyRepeat::No) {
            Some(12)
        } else if window.is_key_pressed(Key::X, KeyRepeat::No)
            || window.is_key_pressed(Key::Backspace, KeyRepeat::No)
            || window.is_key_pressed(Key::Delete, KeyRepeat::No)
        {
            Some(13)
        } else {
            None
        };

        let mut input = FrameInput {
            move_x: mx,
            move_y: my,
            mouse_pos,
            scroll_y,
            left_down,
            left_pressed,
            right_down: window.get_mouse_down(MouseButton::Right),
            tool_hotkey,
            pipette_pressed,
            rotate_pressed: window.is_key_pressed(Key::R, KeyRepeat::No),
            toggle_mode_pressed: window.is_key_pressed(Key::M, KeyRepeat::No),
            new_starter_pressed: window.is_key_pressed(Key::N, KeyRepeat::No),
            save_pressed: window.is_key_pressed(Key::F5, KeyRepeat::No),
            load_pressed: window.is_key_pressed(Key::F9, KeyRepeat::No),
            cycle_hud_pressed: window.is_key_pressed(Key::H, KeyRepeat::No),
            center_cam_pressed: window.is_key_pressed(Key::C, KeyRepeat::No),
            reset_zoom_pressed: window.is_key_pressed(Key::Home, KeyRepeat::No),
            toggle_pause_pressed: window.is_key_pressed(Key::Space, KeyRepeat::No),
            toggle_flow_overlay_pressed: window.is_key_pressed(Key::Tab, KeyRepeat::No),
            cycle_filter_pressed: window.is_key_pressed(Key::F, KeyRepeat::No),
            collect_pressed: window.is_key_pressed(Key::G, KeyRepeat::No),
            tech_tree_pressed: window.is_key_pressed(Key::T, KeyRepeat::No),
            reset_fuse_pressed: window.is_key_pressed(Key::E, KeyRepeat::No),
            laser_held: window.is_key_down(Key::V),
            escape_pressed: window.is_key_pressed(Key::Escape, KeyRepeat::No),
            toggle_night_pressed: window.is_key_pressed(Key::L, KeyRepeat::No),
            ..FrameInput::default()
        };

        let digit_keys = [
            Key::Key1,
            Key::Key2,
            Key::Key3,
            Key::Key4,
            Key::Key5,
            Key::Key6,
            Key::Key7,
            Key::Key8,
            Key::Key9,
            Key::Key0,
        ];
        let (text, text_len) = text_input.take();
        let mut ui_keys = desktop_ui::Keys {
            inventory: window.is_key_pressed(Key::I, KeyRepeat::No),
            orbit_drag: false,
            map: window.is_key_pressed(Key::F4, KeyRepeat::No),
            character: None,
            text,
            text_len,
            backspace: window.is_key_pressed(Key::Backspace, KeyRepeat::No),
            escape: window.is_key_pressed(Key::Escape, KeyRepeat::No),
            tab: window.is_key_pressed(Key::Tab, KeyRepeat::No),
            shift: window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift),
            activate: window.is_key_pressed(Key::Enter, KeyRepeat::No),
            digit: digit_keys
                .iter()
                .position(|&k| window.is_key_pressed(k, KeyRepeat::No)),
        };
        focus.apply(
            window.is_active(),
            window.get_keys().is_empty()
                && !left_down
                && !window.get_mouse_down(MouseButton::Right)
                && !window.get_mouse_down(MouseButton::Middle),
            &mut native_ui,
            &mut session,
            &mut input,
            &mut ui_keys,
        );
        native_ui.input_at_viewport(&mut session, &mut input, ui_keys, width, height);
        native_ui.update_native(&mut session, raw_dt, width, height, &input, &mut storage);
        audio.update(&session, window.is_active() && !native_ui.audio_muted);
        session.render(&mut buffer, width, height, sprites, palette);
        native_ui.draw(&session, &mut ui_pixels, width, height);
        native_ui.qa_snapshot(&session);
        for (pixel, &overlay) in buffer.iter_mut().zip(&ui_pixels) {
            let a = overlay >> 24;
            if a == 255 {
                *pixel = overlay & 0xffffff;
            } else if a > 0 {
                let mut rgb = 0;
                for sh in [0, 8, 16] {
                    rgb |= ((((overlay >> sh) & 255) * a + ((*pixel >> sh) & 255) * (255 - a))
                        / 255)
                        << sh;
                }
                *pixel = rgb;
            }
        }

        window
            .update_with_buffer(&buffer, width, height)
            .map_err(|e| format!("update_with_buffer: {:?}", e))?;
    }
    let _ = native_ui.save_preferences(&paths.preferences);
    Ok(())
}

#[cfg(test)]
#[path = "session_tests/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "session_tests/factory_motion_regression.rs"]
mod factory_motion_regression;

#[cfg(test)]
#[path = "session_tests/motion_cpu_profile.rs"]
mod motion_cpu_profile;

#[cfg(test)]
#[path = "session_tests/r3_pause_session_tests.rs"]
mod r3_pause_session_tests;

#[cfg(test)]
#[path = "session_tests/r7_assembled_clearance_tests.rs"]
mod r7_assembled_clearance_tests;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod minimap_profile_tests;
