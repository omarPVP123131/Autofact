//! Render y sesión interactiva de Autofact.
//!
//! Arquitectura desacoplada (lección Factorio):
//! - La **simulación** y reglas económicas viven en `autofact-core` (0 deps).
//! - `Session` gestiona herramientas de construcción (`1..5`, `Q`, `X`, `R`, `M`, `N`),
//!   arrastre inteligente de cintas, previsualización *ghost* (`1×1` y `2×2`),
//!   cámara libre, acumulador determinista (`TICK_DT`), meta de `30 placas/min` y HUD.
//! - Tanto el ejecutable nativo (`minifb`) como WebAssembly (`autofact-web`)
//!   usan exactamente la misma `Session` y el mismo pipeline gráfico.

mod camera;
mod controls;
#[cfg(not(target_arch = "wasm32"))]
pub mod desktop_ui;
mod draw;
mod factory_motion;
#[cfg(feature = "gpu-window")]
pub mod gpu_gl;
mod hud;
#[cfg(feature = "gpu-window")]
mod render_profile;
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
    pub world: World,
    pub cam: Camera,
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

impl Session {
    pub fn new(world: World, hud: HudConfig, view_w: usize, view_h: usize) -> Self {
        let player_x = 11.5 * CELL as f32;
        let player_y = 9.5 * CELL as f32;
        let mut cam = Camera::new(0.0, 0.0, DEFAULT_ZOOM);
        cam.center_on(
            12.8 * CELL as f32,
            9.6 * CELL as f32,
            view_w as f32,
            view_h as f32,
        );

        let prev_any_tripped = world.power.any_tripped();
        Session {
            world,
            cam,
            hud,
            tool: Tool::Inspect,
            build_dir: Dir::East,
            build_mode: BuildMode::Sandbox,
            goal_reached: false,
            player_x,
            player_y,
            player_vx: 0.0,
            player_vy: 0.0,
            player_angle: 0.0,
            walk_phase: 0.0,
            footstep_acc: 0.0,
            player_facing: Dir::East,
            vfx: VfxState::new(),
            paused: false,
            flow_overlay: false,
            night_mode: false,
            solar_mode: SolarMode::AutoCycle,
            solar_phase: 0.4375, // 10:30 AM industrial de alto contraste al arrancar
            sim_time: 0.0,
            fps: 60.0,
            cam_follow: false,
            canvas_hotbar_enabled: true,
            selected_cell: None,
            prev_any_tripped,
            sfx_seq: 0,
            sfx_kind: 0,
            cam_vx: 0.0,
            cam_vy: 0.0,
            target_zoom: DEFAULT_ZOOM,
            target_yaw: DEFAULT_ORBIT_YAW,
            target_pitch: DEFAULT_ORBIT_PITCH,
            zoom_anchor: (view_w as f32 * 0.5, view_h as f32 * 0.5),
            acc: 0.0,
            last_mouse: (0.0, 0.0),
            left_pan_last: (0.0, 0.0),
            left_press_origin: (0.0, 0.0),
            left_dragged: false,
            mouse_screen: None,
            was_left_down: false,
            left_consumed_by_ui: false,
            last_drag_cell: None,
            was_right_down: false,
            right_press_origin: (0.0, 0.0),
            right_dragged: false,
            hover_cell: None,
            hover_world: None,
            flash_aim: [0.97, 0.0, -0.24],
            laser_lock_cell: None,
            laser_active_cell: None,
            laser_timer: 0.0,
            laser_progress_norm: 0.0,
            laser_active_kind: 0,
            last_hand_craft_seq: 0,
            loot_popup_seq: 0,
            loot_popup_gx: 0.0,
            loot_popup_gy: 0.0,
            loot_popup_item: 0,
            loot_popup_count: 0,
            status: String::new(),
            status_timer: 0.0,
            total_plates_produced: 0,
            plate_history: VecDeque::new(),
            plates_per_min: 0.0,
            silo_snap_buf: Vec::with_capacity(16),
            active_smelters_buf: Vec::with_capacity(32),
            active_miners_buf: Vec::with_capacity(32),
            belt_motion: Default::default(),
            belt_transfers: Vec::with_capacity(32),
            machine_motion: Default::default(),
            mesh_buckets_buf: std::array::from_fn(|_| Vec::new()),
            bg_cache: Vec::new(),
            bg_cache_key: None,
        }
    }

    /// Activa la cámara 3D orbital con perspectiva teleobjetivo y ray-picking exacto al suelo `z = 0`.
    pub fn enable_3d_camera(&mut self, view_w: usize, view_h: usize) {
        self.cam.enable_orbit_3d(view_w as f32, view_h as f32);
        self.target_yaw = self.cam.yaw;
        self.target_pitch = self.cam.pitch;
    }

    /// Rota/inclina suavemente la cámara 3D alrededor del punto focal sobre el suelo.
    pub fn orbit_camera(&mut self, dyaw: f32, dpitch: f32) {
        self.target_yaw += dyaw;
        self.target_pitch = (self.target_pitch + dpitch).clamp(MIN_ORBIT_PITCH, MAX_ORBIT_PITCH);
    }

    /// Restablece el ángulo clásico `45°` tres-cuartos (`yaw = 12.6°`, `pitch = 47°`) y zoom estándar.
    pub fn reset_camera_3d(&mut self, view_w: usize, view_h: usize) {
        self.target_yaw = DEFAULT_ORBIT_YAW;
        self.target_pitch = DEFAULT_ORBIT_PITCH;
        self.target_zoom = DEFAULT_ZOOM;
        self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
        self.set_status("Vista 3D restablecida (47° industrial)");
    }

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_timer = STATUS_DURATION;
    }

    pub fn reset_metrics(&mut self) {
        self.sim_time = 0.0;
        self.acc = 0.0;
        self.belt_motion.clear();
        self.belt_transfers.clear();
        self.machine_motion.clear();
        self.total_plates_produced = 0;
        self.plate_history.clear();
        self.plates_per_min = 0.0;
        self.goal_reached = false;
        self.bg_cache_key = None;
        self.vfx.clear();
    }

    /// Inicia una partida limpia de progresión con una nueva semilla planetaria procedural.
    pub fn start_new_progression(&mut self, view_w: usize, view_h: usize) {
        let next_seed = if self.world.planet_seed == 0 {
            DEFAULT_PLANET_SEED
        } else {
            let mut z = self.world.planet_seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        self.start_planet_with_seed(next_seed, view_w, view_h);
    }

    /// Inicia una partida limpia sobre un planeta abierto generado determinísticamente por `seed`.
    pub fn start_planet_with_seed(&mut self, seed: u64, view_w: usize, view_h: usize) {
        self.world = World::starter_with_seed(seed);
        self.build_mode = BuildMode::Cost;
        self.tool = Tool::Build(BuildKind::Miner);
        self.build_dir = Dir::East;
        self.paused = false;
        self.selected_cell = None;
        self.reset_metrics();
        self.player_x = 11.5 * CELL as f32;
        self.player_y = 10.5 * CELL as f32;
        self.cam.zoom = DEFAULT_ZOOM;
        self.target_zoom = DEFAULT_ZOOM;
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        self.cam_follow = false;
        self.cam.center_on(
            12.8 * CELL as f32,
            10.2 * CELL as f32,
            view_w as f32,
            view_h as f32,
        );
        self.set_status(format!(
            "Nuevo Planeta [Semilla {:06X}] · Explora cuencas de Fe, Cu y Carbón · Losa FICSIT [B] = +35% vel!",
            seed & 0xFF_FFFF
        ));
    }

    /// Ajusta suavemente el zoom objetivo (p. ej. vista orbital lejana `0.58x` o primer plano 3D `2.90x`).
    pub fn set_zoom_preset(&mut self, zoom: f32, view_w: usize, view_h: usize) {
        self.target_zoom = zoom.clamp(0.38, 4.50);
        self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
    }

    /// Enfoca la cámara sobre la Cápsula de Evacuación Estrellada `EV-07` al Oeste de la base.
    pub fn focus_escape_pod(&mut self, view_w: usize, view_h: usize) {
        self.cam_follow = false;
        self.cam.zoom = 2.35;
        self.target_zoom = 2.35;
        self.cam.center_on(
            ESCAPE_POD_WORLD_X,
            ESCAPE_POD_WORLD_Y - 8.0,
            view_w as f32,
            view_h as f32,
        );
        self.selected_cell = Some((-3, 9));
        self.set_status(
            "Cápsula EV-07 seleccionada · Transceptor de rescate esperando suministro industrial",
        );
    }

    /// Vista general de la instalación inicial, no primer plano de la cápsula.
    /// El área física útil ya excluye el HUD; la cámara nunca teletransporta al ingeniero.
    pub fn frame_home_factory(&mut self, view_w: usize, view_h: usize, safe: [f32; 4]) {
        self.cam_follow = false;
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        let c = CELL as f32;
        // Include nearby built annexes (demo power/coal branch), never resource deposits
        // or arbitrary remote outposts that would shrink the entire base to a dot.
        let mut bounds = [-4.5f32, -1.0, 31.5, 21.0];
        for (id, p) in self.world.positions.iter() {
            if (-8..=48).contains(&p.x) && (-8..=30).contains(&p.y) {
                let fp = self.world.footprint_of(id);
                bounds[0] = bounds[0].min(p.x as f32 - 0.75);
                bounds[1] = bounds[1].min(p.y as f32 - 0.75);
                bounds[2] = bounds[2].max((p.x + fp.w as i32) as f32 + 0.75);
                bounds[3] = bounds[3].max((p.y + fp.h as i32) as f32 + 0.75);
            }
        }
        self.cam.fit_world_box(
            bounds.map(|v| v * c),
            3.0 * c,
            safe,
            [view_w as f32, view_h as f32],
        );
        self.target_zoom = self.cam.zoom;
        self.selected_cell = None;
        self.set_status("Vista general de fábrica EV-07 · El ingeniero no se ha movido");
    }

    pub fn clear_selection(&mut self) {
        self.selected_cell = None;
    }

    pub fn pipette_selected(&mut self) {
        if let Some((sx, sy)) = self.selected_cell {
            let saved_hover = self.hover_cell;
            self.hover_cell = Some((sx, sy));
            self.pipette_action();
            self.hover_cell = saved_hover;
        }
    }

    pub fn demolish_selected(&mut self) {
        if let Some((sx, sy)) = self.selected_cell {
            if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
                self.set_status("La Cápsula EV-07 es vital para el rescate y no puede demolerse");
                return;
            }
            self.perform_demolish(sx, sy, false);
            self.selected_cell = None;
        }
    }

    pub fn select_at_cell(&mut self, cx: i32, cy: i32) {
        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
            self.selected_cell = Some((-3, 9));
            self.emit_sfx(5);
            return;
        }
        if let Some(id) = self.world.entity_at(cx, cy) {
            if let Some(&pos) = self.world.positions.get(id) {
                self.selected_cell = Some((pos.x, pos.y));
                self.emit_sfx(5);
                return;
            }
        }
        self.selected_cell = None;
    }

    /// Configura el filtro de ítem (`None` o cualquiera de las 7 variantes) del Brazo o Splitter seleccionado.
    pub fn set_selected_filter(&mut self, filter: Option<ItemType>) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
        let flt_name = match filter {
            None => "Sin filtro (Todo)",
            Some(it) => it.label_es(),
        };
        if let Some(ins) = self.world.inserters.get_mut(id) {
            ins.filter = filter;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            self.set_status(format!("Brazo Insertador · Filtro: {}", flt_name));
        } else if let Some(sp) = self.world.splitters.get_mut(id) {
            sp.filter_left = filter;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            let msg = match filter {
                None => "Splitter · Balanceo equitativo 1:1:1".to_string(),
                Some(_) => format!("Splitter · Rama izquierda filtrada a: {}", flt_name),
            };
            self.set_status(msg);
        }
    }

    /// Conmuta el modo metalúrgico (`Auto`, `Solo Fe`, `Solo Cu`) de la Fundición seleccionada.
    pub fn set_selected_smelter_mode(&mut self, mode: SmelterMode) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.smelter_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        self.world.set_smelter_mode(id, mode);
        self.vfx.trigger_wrench_fx(
            (anchor.x as f32 + 1.0) * CELL as f32,
            (anchor.y as f32 + 1.0) * CELL as f32,
            (anchor.x, anchor.y),
        );
        self.emit_sfx(6);
        self.set_status(format!("Fundición 2×2 · Modo: {}", mode.label_es()));
    }

    /// Selecciona la receta activa (`Bobina Cu`, `Engranaje Fe`, `Módulo Telemetría Mk.1`) en una Ensambladora.
    pub fn set_selected_assembler_recipe(&mut self, recipe: RecipeId) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.assembler_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        let fp = self.world.footprint_of(id);
        self.world.set_assembler_recipe(id, recipe);
        self.vfx.trigger_wrench_fx(
            (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
            (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
            (anchor.x, anchor.y),
        );
        self.emit_sfx(6);
        self.set_status(format!(
            "Ensambladora configurada: {}",
            recipe.def().name_es
        ));
    }

    /// Recoge a la Mochila los productos almacenados en la máquina/Silo actualmente seleccionado.
    pub fn collect_selected_to_backpack(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            self.collect_nearby_action();
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
        let moved = self.world.collect_entity_to_backpack(id);
        if moved > 0 {
            let anchor = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: sx, y: sy });
            let fp = self.world.footprint_of(id);
            self.vfx.trigger_wrench_fx(
                (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                (anchor.x, anchor.y),
            );
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} ítems recogidos a la Mochila (Fe: {}, Cu: {}, Mod: {})",
                moved,
                self.world.backpack.get(ItemType::Plate),
                self.world.backpack.get(ItemType::CopperPlate),
                self.world.backpack.get(ItemType::Circuit)
            ));
        } else {
            self.emit_sfx(7);
            self.set_status("No hay productos listos para recoger en esta estructura");
        }
    }

    /// Acción rápida `[G]`: recoge de la máquina/Silo seleccionado o bajo el cursor, o barre alrededor del Ingeniero.
    pub fn collect_nearby_action(&mut self) {
        if let Some((cx, cy)) = self.selected_cell.or(self.hover_cell) {
            if let Some(id) = self.world.entity_at(cx, cy) {
                let moved = self.world.collect_entity_to_backpack(id);
                if moved > 0 {
                    self.emit_sfx(3);
                    self.set_status(format!(
                        "+{} ítems recogidos a la Mochila (Fe: {}, Cu: {}, Mod: {})",
                        moved,
                        self.world.backpack.get(ItemType::Plate),
                        self.world.backpack.get(ItemType::CopperPlate),
                        self.world.backpack.get(ItemType::Circuit)
                    ));
                    return;
                }
            }
        }
        let pgx = (self.player_x / CELL as f32).floor() as i32;
        let pgy = (self.player_y / CELL as f32).floor() as i32;
        let moved = self.world.collect_nearby_to_backpack(pgx, pgy, 3);
        if moved > 0 {
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} ítems recogidos a la Mochila cerca del Ingeniero (Fe: {}, Cu: {})",
                moved,
                self.world.backpack.get(ItemType::Plate),
                self.world.backpack.get(ItemType::CopperPlate)
            ));
        } else {
            self.emit_sfx(7);
            self.set_status(
                "Acércate a un Silo/máquina o selecciónalo con Clic Izq para recoger [G]",
            );
        }
    }

    /// Conmuta entre Entrada (`false`) y Salida (`true`) en una Cinta Subterránea seleccionada.
    pub fn set_selected_underground_exit(&mut self, is_exit: bool) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.underground_at(sx, sy) else {
            return;
        };
        if let Some(ug) = self.world.undergrounds.get_mut(id) {
            ug.is_exit = is_exit;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            self.set_status(if is_exit {
                "Cinta Subterránea configurada como SALIDA (Subida ↑)"
            } else {
                "Cinta Subterránea configurada como ENTRADA (Bajada ↓)"
            });
        }
    }

    /// Cicla rápidamente (`F`) el filtro del Brazo/Splitter, modo de Fundición, receta de Ensambladora
    /// o Entrada/Salida de Subterránea sobre la máquina seleccionada (o bajo el cursor).
    pub fn cycle_selected_filter(&mut self) {
        let target = self.selected_cell.or(self.hover_cell);
        let Some((cx, cy)) = target else {
            return;
        };
        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
            self.selected_cell = Some((-3, 9));
            if let Some(nt) = self.world.research.cycle_active_tech() {
                self.emit_sfx(6);
                self.set_status(format!("Investigación activa: {}", nt.def().name_es));
            }
            return;
        }
        let Some(id) = self.world.entity_at(cx, cy) else {
            return;
        };
        if let Some(&pos) = self.world.positions.get(id) {
            self.selected_cell = Some((pos.x, pos.y));
        }
        if let Some(ins) = self.world.inserters.get(id) {
            let nf = ItemType::cycle_filter(ins.filter);
            self.set_selected_filter(nf);
        } else if let Some(sp) = self.world.splitters.get(id) {
            let nf = ItemType::cycle_filter(sp.filter_left);
            self.set_selected_filter(nf);
        } else if let Some(ug) = self.world.undergrounds.get(id) {
            let nx = !ug.is_exit;
            self.set_selected_underground_exit(nx);
        } else if let Some(sm) = self.world.smelters.get(id) {
            let nm = sm.mode.next();
            self.set_selected_smelter_mode(nm);
        } else if let Some(asm) = self.world.assemblers.get(id) {
            let nr = asm.recipe.next();
            self.set_selected_assembler_recipe(nr);
        } else if let Some(lab) = self.world.labs.get(id) {
            let current = lab.project;
            let next = TechId::ALL
                .into_iter()
                .filter(|&t| self.world.research.can_research(t))
                .find(|&t| current.map_or(true, |c| t.index() > c.index()))
                .or_else(|| self.world.research.next_available_tech());
            if let Some(nt) = next {
                self.world.set_lab_project(id, Some(nt));
                self.emit_sfx(6);
                self.set_status(format!("Investigación activa: {}", nt.def().name_es));
            }
        }
    }

    /// Alterna el Panel del Árbol Tecnológico (`[T]`): abre `EV-07` si estaba cerrado o lo cierra si ya estaba abierto.
    pub fn toggle_tech_tree_ui(&mut self) {
        let is_research_open = match self.selected_cell {
            Some((sx, sy)) if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) => true,
            Some((sx, sy)) => self.world.lab_at(sx, sy).is_some(),
            None => false,
        };
        if is_research_open {
            self.clear_selection();
            self.emit_sfx(5);
        } else {
            self.selected_cell = Some((-3, 9));
            self.emit_sfx(6);
            self.set_status(
                "Árbol Tecnológico EV-07 abierto [T] · Elige nodo o alimenta Módulos Mk.1",
            );
        }
    }

    /// Selecciona una tecnología objetivo del Árbol Tecnológico (`EV-07` / `Lab 2×2`).
    pub fn set_research_tech(&mut self, tech: TechId) {
        if self.world.research.is_unlocked(tech) {
            self.emit_sfx(6);
            self.set_status(format!("✓ {} ya está desbloqueada", tech.def().name_es));
            return;
        }
        let selected_lab = self
            .selected_entity_id()
            .filter(|&id| self.world.labs.get(id).is_some());
        let ok = if let Some(id) = selected_lab {
            self.world.set_lab_project(id, Some(tech))
        } else {
            self.world.research.select_tech(tech)
        };
        if ok {
            self.emit_sfx(6);
            let p = self.world.research.progress[tech.index()];
            self.set_status(format!(
                "Investigando: {} ({}/{} Módulos Mk.1)",
                tech.def().name_es,
                p,
                tech.def().module_cost
            ));
        } else if let Some(pre) = tech.def().prereq {
            self.emit_sfx(7);
            self.set_status(format!(
                "Bloqueada: investiga primero '{}'",
                pre.def().name_es
            ));
        }
    }

    /// Transfiere `Módulos de Telemetría Mk.1` desde la Mochila hacia `EV-07` o el `Laboratorio` seleccionado.
    pub fn deposit_selected_research_modules(&mut self) {
        let moved = match self.selected_cell {
            Some((sx, sy)) if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) => {
                self.world.deposit_backpack_to_pod()
            }
            Some((sx, sy)) => {
                if let Some(lid) = self.world.lab_at(sx, sy) {
                    self.world.deposit_backpack_to_lab(lid)
                } else {
                    self.world.deposit_backpack_to_pod()
                }
            }
            None => self.world.deposit_backpack_to_pod(),
        };
        if moved > 0 {
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} Módulo(s) Mk.1 cargados en cámara de análisis (restan {} en Mochila)",
                moved,
                self.world.backpack.get(ItemType::Circuit)
            ));
        } else if self.world.backpack.get(ItemType::Circuit) == 0 {
            self.emit_sfx(7);
            self.set_status(
                "No llevas Módulos Mk.1 en la Mochila (recoge con [G] de un Silo o conecta una cinta)",
            );
        } else {
            self.emit_sfx(7);
            self.set_status("La cámara de análisis ya está llena (8/8 Módulos)");
        }
    }

    /// Amplía la Ensambladora seleccionada de `Mk.1 (2×2)` a `Mk.2 (3×3 · 1.5× velocidad)`.
    pub fn upgrade_selected_assembler_mk2(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.assembler_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        match self.world.upgrade_assembler_mk2(id, self.build_mode) {
            Ok(()) => {
                self.emit_build_fx(anchor.x, anchor.y, Footprint::THREE, false);
                self.emit_sfx(8);
                self.set_status(
                    "★ Ensambladora ampliada a Mk.2 (3x3 · 1.5x velocidad · 3 puertos)!",
                );
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    /// Línea sintética de estado tecnológico para el HUD superior.
    pub fn research_hud_line(&self) -> String {
        if let Some(t) = self.world.research.active_tech {
            let p = self.world.research.progress[t.index()];
            let c = t.def().module_cost;
            format!(
                "{} {}/{} ({}/4 ✓)",
                t.def().short_es,
                p,
                c,
                self.world.research.unlocked_count()
            )
        } else if self.world.research.all_unlocked() {
            "Fase 2 Completa ✓ (Baliza EV-07 Activa)".to_string()
        } else {
            format!("{} / 4 completadas", self.world.research.unlocked_count())
        }
    }

    /// Línea sintética de estado eléctrico para el HUD superior.
    pub fn power_hud_line(&self) -> (String, bool) {
        if !self.world.require_power {
            return ("Modo Libre (Energia ∞)".to_string(), false);
        }
        if let Some(net) = self.world.power.main_network() {
            if net.tripped {
                (
                    format!(
                        "FUSIBLE SALTADO! {:.1}/{:.1} MW — Rearmar [E]",
                        net.demand_mw, net.capacity_mw
                    ),
                    true,
                )
            } else {
                let pct = if net.capacity_mw > 0.01 {
                    ((net.demand_mw / net.capacity_mw) * 100.0)
                        .round()
                        .clamp(0.0, 999.0) as u32
                } else {
                    0
                };
                (
                    format!(
                        "{:.1} / {:.1} MW ({}% · pico {:.1} MW)",
                        net.demand_mw, net.capacity_mw, pct, net.peak_mw
                    ),
                    false,
                )
            }
        } else {
            ("0.0 / 15.0 MW (Reactor EV-07)".to_string(), false)
        }
    }

    /// Rearma el disyuntor eléctrico de la máquina/poste seleccionado, bajo cursor o global (`[E]` o botón HUD).
    pub fn reset_power_fuse_action(&mut self) {
        let mut reset_ok = false;
        if let Some((sx, sy)) = self.selected_cell {
            reset_ok = self.world.reset_power_fuse_at(sx, sy);
        }
        if !reset_ok {
            if let Some((hx, hy)) = self.hover_cell {
                reset_ok = self.world.reset_power_fuse_at(hx, hy);
            }
        }
        if !reset_ok {
            reset_ok = self.world.reset_all_power_fuses();
        }
        self.prev_any_tripped = self.world.power.any_tripped();
        if reset_ok {
            self.emit_sfx(10);
            self.set_status(
                "⚡ Disyuntor rearmado [E] · Comprobando carga activa frente a capacidad MW...",
            );
        } else {
            self.emit_sfx(6);
            self.set_status("Red eléctrica estable — ningún disyuntor está saltado");
        }
    }

    #[inline]
    pub fn trigger_loot_popup(&mut self, gx: f32, gy: f32, item_code: u8, count: u32) {
        if count == 0 {
            return;
        }
        self.loot_popup_seq = self.loot_popup_seq.wrapping_add(1);
        if self.loot_popup_seq == 0 {
            self.loot_popup_seq = 1;
        }
        self.loot_popup_gx = gx;
        self.loot_popup_gy = gy;
        self.loot_popup_item = item_code;
        self.loot_popup_count = count;
    }

    /// Reclama la Bodega de Emergencia de `EV-07` hacia la Mochila del Pionero.
    pub fn claim_pod_cargo_action(&mut self) -> u32 {
        let claimed = self.world.claim_pod_cargo();
        if claimed > 0 {
            self.emit_sfx(8);
            self.trigger_loot_popup(-2.0, 9.5, 99, claimed);
            self.set_status(format!(
                "★ Bodega de Emergencia EV-07 recuperada: +{} suministros en tu Mochila [I]",
                claimed
            ));
        } else {
            self.emit_sfx(7);
            self.set_status("La Bodega de Emergencia de EV-07 ya fue reclamada");
        }
        claimed
    }

    /// Encola `qty` unidades de `recipe_idx` (`0..=5`) en el Taller Portátil del Pionero (`[I]`).
    pub fn enqueue_hand_craft_action(&mut self, recipe_idx: u8, qty: u16) -> u16 {
        let Some(recipe) = HandRecipeId::from_index(recipe_idx as usize) else {
            return 0;
        };
        let added = self.world.enqueue_hand_craft_smart(recipe, qty);
        if added > 0 {
            self.emit_sfx(1);
            self.set_status(format!(
                "Taller Portátil: encolado ×{} {} ({})",
                added,
                recipe.def().short_es,
                recipe.def().formula_es
            ));
        } else {
            self.emit_sfx(7);
            self.set_status(format!(
                "Faltan materiales en Mochila para '{}' ({})",
                recipe.def().short_es,
                recipe.def().formula_es
            ));
        }
        added
    }

    /// Cancela `1` o todo un lote (`cancel_all`) de la cola del Taller Portátil, reembolsando los materiales.
    pub fn cancel_hand_craft_action(&mut self, slot_idx: usize, cancel_all: bool) -> u16 {
        let refunded = self.world.cancel_hand_craft(slot_idx, cancel_all);
        if refunded > 0 {
            self.emit_sfx(2);
            self.set_status(format!(
                "Lote cancelado (×{} reembolsado al 100 % en Mochila)",
                refunded
            ));
        }
        refunded
    }

    /// Transfiere `Carbón` (o `Xeno-Madera` auxiliar) desde la Mochila hacia el `Generador Térmico` seleccionado.
    pub fn deposit_selected_coal(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(gid) = self.world.coal_generator_at(sx, sy) else {
            return;
        };
        let had_coal = self.world.backpack.get(ItemType::Coal) > 0;
        let moved = self.world.deposit_backpack_to_generator(gid);
        if moved > 0 {
            self.emit_sfx(3);
            if had_coal {
                self.set_status(format!(
                    "+{} Carbón cargado en Generador Térmico (produce {:.0} MW · restan {} en Mochila)",
                    moved,
                    COAL_GEN_OUTPUT_MW,
                    self.world.backpack.get(ItemType::Coal)
                ));
            } else {
                self.set_status(format!(
                    "+{} Xeno-Madera cargada en Generador Térmico (produce {:.0} MW · restan {} en Mochila)",
                    moved,
                    COAL_GEN_OUTPUT_MW,
                    self.world.backpack.get(ItemType::Wood)
                ));
            }
        } else if self.world.backpack.get(ItemType::Coal) == 0
            && self.world.backpack.get(ItemType::Wood) == 0
        {
            self.emit_sfx(7);
            self.set_status(
                "No llevas Carbón ni Xeno-Madera en la Mochila (corta árboles/vetas con el Láser [Q] o pulsa [G])",
            );
        } else {
            self.emit_sfx(7);
            self.set_status(format!(
                "La tolva del Generador Térmico ya está llena ({}/{} Carbón · {}/{} Madera)",
                self.world
                    .coal_generators
                    .get(gid)
                    .map(|g| g.coal)
                    .unwrap_or(0),
                COAL_GEN_MAX_COAL,
                self.world
                    .coal_generators
                    .get(gid)
                    .map(|g| g.wood)
                    .unwrap_or(0),
                COAL_GEN_MAX_WOOD,
            ));
        }
    }

    /// Rota 90° en sentido horario la estructura actualmente seleccionada en el Panel de Maquinaria.
    pub fn rotate_selected(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
        let mut rotated_name: Option<(&str, Dir)> = None;
        if let Some(b) = self.world.belts.get_mut(id) {
            b.dir = b.dir.cw();
            rotated_name = Some(("Cinta", b.dir));
        } else if let Some(ug) = self.world.undergrounds.get_mut(id) {
            ug.dir = ug.dir.cw();
            rotated_name = Some(("Cinta Subterránea", ug.dir));
        } else if let Some(ins) = self.world.inserters.get_mut(id) {
            ins.dir = ins.dir.cw();
            rotated_name = Some(("Brazo Insertador", ins.dir));
        } else if let Some(m) = self.world.miners.get_mut(id) {
            m.dir = m.dir.cw();
            rotated_name = Some(("Minero", m.dir));
        } else if let Some(sm) = self.world.smelters.get_mut(id) {
            sm.dir = sm.dir.cw();
            rotated_name = Some(("Fundición 2x2", sm.dir));
        } else if let Some(asm) = self.world.assemblers.get_mut(id) {
            asm.dir = asm.dir.cw();
            rotated_name = Some(("Ensambladora CNC", asm.dir));
        } else if let Some(lab) = self.world.labs.get_mut(id) {
            lab.dir = lab.dir.cw();
            rotated_name = Some(("Laboratorio 2x2", lab.dir));
        } else if let Some(d) = self.world.depots.get_mut(id) {
            d.dir = d.dir.cw();
            rotated_name = Some(("Estación de Camiones", d.dir));
        } else if let Some(cg) = self.world.coal_generators.get_mut(id) {
            cg.dir = cg.dir.cw();
            rotated_name = Some(("Generador Térmico", cg.dir));
        } else if let Some(sp) = self.world.splitters.get_mut(id) {
            sp.dir = sp.dir.cw();
            rotated_name = Some(("Splitter", sp.dir));
        }
        if let Some((name, new_d)) = rotated_name {
            let anchor = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: sx, y: sy });
            let fp = self.world.footprint_of(id);
            self.vfx.trigger_wrench_fx(
                (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                (anchor.x, anchor.y),
            );
            self.emit_sfx(6);
            self.build_dir = new_d;
            self.set_status(format!("{} rotado hacia {}", name, dir_es(new_d)));
        }
    }

    pub fn apply_machine_ui_action(&mut self, action: MachineUiAction) {
        match action {
            MachineUiAction::Close => self.clear_selection(),
            MachineUiAction::SetFilter(flt) => self.set_selected_filter(flt),
            MachineUiAction::SetUndergroundExit(ex) => self.set_selected_underground_exit(ex),
            MachineUiAction::SetSmelterMode(m) => self.set_selected_smelter_mode(m),
            MachineUiAction::SetAssemblerRecipe(r) => self.set_selected_assembler_recipe(r),
            MachineUiAction::UpgradeAssemblerMk2 => self.upgrade_selected_assembler_mk2(),
            MachineUiAction::SetResearchTech(t) => self.set_research_tech(t),
            MachineUiAction::DepositResearchModules => self.deposit_selected_research_modules(),
            MachineUiAction::ResetPowerFuse => self.reset_power_fuse_action(),
            MachineUiAction::DepositCoal => self.deposit_selected_coal(),
            MachineUiAction::CollectToBackpack => self.collect_selected_to_backpack(),
            MachineUiAction::Rotate => self.rotate_selected(),
            MachineUiAction::Pipette => self.pipette_selected(),
            MachineUiAction::Demolish => self.demolish_selected(),
        }
    }

    /// Construye el modelo de datos del Panel Interactivo de Maquinaria para la entidad seleccionada.
    pub fn compute_machine_ui(&self) -> Option<MachineUiData> {
        let (sx, sy) = self.selected_cell?;
        if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
            let active = self.world.research.active_tech;
            let working = active.is_some() && self.world.pod_lab.modules > 0;
            let prog = if working {
                (self.world.pod_lab.timer / POD_RESEARCH_TIME).clamp(0.0, 1.0)
            } else {
                self.world.research.active_progress_ratio()
            };
            let active_txt = match active {
                Some(t) => format!(
                    "Activa: {} ({}/{})",
                    t.def().short_es,
                    self.world.research.progress[t.index()],
                    t.def().module_cost
                ),
                None => "Sin proyecto: elige una investigacion".to_string(),
            };
            return Some(MachineUiData {
                title: "CAPSULA EV-07 (I+D)".to_string(),
                coords: "[-3, 9] · Admision x=0".to_string(),
                state_badge: if self.world.research.all_unlocked() {
                    "ORBITAL".to_string()
                } else if working {
                    "ANALISIS".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if self.world.research.all_unlocked() || working {
                    0x35F29B
                } else {
                    0x2CE8F5
                },
                progress: prog,
                detail_a: format!(
                    "Camara EV-07: {}/{} Mod (40/min)",
                    self.world.pod_lab.modules, LAB_MAX_MODULES
                ),
                detail_b: active_txt,
                control: MachineControlKind::ResearchTree {
                    unlocked_mask: self.world.research.unlocked_mask,
                    active_tech: self.world.research.active_tech,
                    progress: self.world.research.progress,
                    backpack_modules: self.world.backpack.get(ItemType::Circuit),
                    buffer_full: self.world.pod_lab.modules >= LAB_MAX_MODULES,
                },
                collectable_count: 0,
                rotatable: false,
                demolishable: false,
            });
        }

        let eid = self.world.entity_at(sx, sy)?;
        let anchor = self
            .world
            .positions
            .get(eid)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });

        if let Some(d) = self.world.depots.get(eid) {
            return Some(MachineUiData {
                title: "Estación de Camiones".into(),
                coords: format!("({}, {})", anchor.x, anchor.y),
                state_badge: if self.world.disabled_entities.contains(&eid) {
                    "Pausada por ti"
                } else if d.role == autofact_core::DepotRole::Receive {
                    "Recibiendo carga"
                } else {
                    "Enviando carga"
                }
                .into(),
                state_col: 0x35f29b,
                progress: 0.0,
                detail_a: format!("{} materiales", d.storage.total()),
                detail_b: "Transporte automático".into(),
                control: MachineControlKind::None,
                collectable_count: d.storage.total(),
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(lab) = self.world.labs.get(eid) {
            let active = lab.project;
            let working = active.map_or(false, |t| self.world.research.can_research(t))
                && lab.modules > 0
                && self.world.entity_can_operate(eid);
            let active_txt = match active {
                Some(t) => format!(
                    "Activa: {} ({}/{})",
                    t.def().short_es,
                    self.world.research.progress[t.index()],
                    t.def().module_cost
                ),
                None => "Sin proyecto: elige una investigacion".to_string(),
            };
            return Some(MachineUiData {
                title: "LABORATORIO MODULAR 2x2".to_string(),
                coords: format!("[{}, {}] · 60 Mod/min", anchor.x, anchor.y),
                state_badge: if working {
                    "INVESTIG.".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if working { 0x35F29B } else { 0x2CE8F5 },
                progress: (lab.timer / lab.research_time.max(0.1)).clamp(0.0, 1.0),
                detail_a: format!("Modulos internos: {}/{}", lab.modules, LAB_MAX_MODULES),
                detail_b: active_txt,
                control: MachineControlKind::ResearchTree {
                    unlocked_mask: self.world.research.unlocked_mask,
                    active_tech: lab.project,
                    progress: self.world.research.progress,
                    backpack_modules: self.world.backpack.get(ItemType::Circuit),
                    buffer_full: lab.modules >= LAB_MAX_MODULES,
                },
                collectable_count: lab.modules as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(asm) = self.world.assemblers.get(eid) {
            let def = asm.recipe.def();
            let jammed = asm.out_count >= 10;
            let working = asm.timer > 0.001 && !jammed;
            let in_summary = match def.inputs {
                &[(ia, _)] => format!("Insumo {}: {}/10", ia.short_es(), asm.in_a),
                &[(ia, _), (ib, _)] => format!(
                    "{}:{}/10 · {}:{}/10",
                    ia.short_es(),
                    asm.in_a,
                    ib.short_es(),
                    asm.in_b
                ),
                _ => String::new(),
            };
            let out_rate =
                (60.0 / def.craft_time.max(0.05)) * (def.output.1 as f32) * asm.speed_multiplier();
            let mk2_unlocked = self.build_mode == BuildMode::Sandbox
                || self.world.research.is_unlocked(TechId::AssemblerMk2);
            return Some(MachineUiData {
                title: format!("ENSAMBLADORA CNC Mk.{}", asm.tier),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(asm.dir)),
                state_badge: if jammed {
                    "SATURADA".to_string()
                } else if working {
                    "ENSAMBL.".to_string()
                } else {
                    "INSUMOS".to_string()
                },
                state_col: if jammed {
                    0xFF525E
                } else if working {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: (asm.timer / def.craft_time.max(0.01)).clamp(0.0, 1.0),
                detail_a: in_summary,
                detail_b: format!(
                    "Salida {}: {}/10 ({:.0}/min)",
                    def.output.0.short_es(),
                    asm.out_count,
                    out_rate
                ),
                control: MachineControlKind::AssemblerRecipe {
                    current: asm.recipe,
                    tier: asm.tier,
                    mk2_unlocked,
                },
                collectable_count: asm.out_count as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(ins) = self.world.inserters.get(eid) {
            let held_txt = match ins.held {
                None => "Pinza libre",
                Some(it) => it.short_es(),
            };
            return Some(MachineUiData {
                title: "BRAZO INSERTADOR 3D".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(ins.dir)),
                state_badge: if ins.held.is_some() {
                    "GIRANDO".to_string()
                } else {
                    "LISTO".to_string()
                },
                state_col: if ins.held.is_some() {
                    0x35F29B
                } else {
                    0x2CE8F5
                },
                progress: ins.swing.clamp(0.0, 1.0),
                detail_a: format!("Pinza: {} ({:.0}%)", held_txt, ins.swing * 100.0),
                detail_b: format!("Cadencia: {:.0} ciclos/min", ins.speed * 60.0),
                control: MachineControlKind::ItemFilter {
                    current: ins.filter,
                    label: "FILTRO DE EXTRACCION [F / Clic]:",
                },
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(ug) = self.world.undergrounds.get(eid) {
            let pair = if ug.is_exit {
                self.world.find_underground_entrance(anchor, ug.dir)
            } else {
                self.world.find_underground_exit(anchor, ug.dir)
            };
            let pair_txt = match pair {
                Some((_, dist)) => format!("Conectada · Tramo {} celdas", dist),
                None => format!("Sin pareja (rango <= {})", UNDERGROUND_MAX_SPAN),
            };
            return Some(MachineUiData {
                title: "CINTA SUBTERRANEA".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(ug.dir)),
                state_badge: if pair.is_some() {
                    "TUNEL OK".to_string()
                } else {
                    "ABIERTA".to_string()
                },
                state_col: if pair.is_some() { 0x35F29B } else { 0xF5B841 },
                progress: ug.progress.clamp(0.0, 1.0),
                detail_a: pair_txt,
                detail_b: format!(
                    "Carga: {}",
                    ug.item.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                control: MachineControlKind::UndergroundMode {
                    is_exit: ug.is_exit,
                },
                collectable_count: ug.item.is_some() as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(sp) = self.world.splitters.get(eid) {
            return Some(MachineUiData {
                title: "SPLITTER LOGISTICO".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(sp.dir)),
                state_badge: if sp.buffer.is_some() {
                    "RETENIDO".to_string()
                } else {
                    "ACTIVO".to_string()
                },
                state_col: if sp.buffer.is_some() {
                    0xF5B841
                } else {
                    0x35F29B
                },
                progress: (sp.rr_index as f32) / 3.0,
                detail_a: format!(
                    "Buffer interno: {}",
                    sp.buffer.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                detail_b: "Cinta 120 items/min · 3 bocas".to_string(),
                control: MachineControlKind::ItemFilter {
                    current: sp.filter_left,
                    label: "FILTRO SALIDA IZQUIERDA [F]:",
                },
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(sm) = self.world.smelters.get(eid) {
            let jammed = sm.output_plates >= 8;
            let working = sm.timer > 0.001 && !jammed;
            let prod_lbl = sm.current_output_item().short_es();
            return Some(MachineUiData {
                title: "FUNDICION 2x2".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(sm.dir)),
                state_badge: if jammed {
                    "SATURADA".to_string()
                } else if working {
                    "COLADA".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if jammed {
                    0xFF525E
                } else if working {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: (sm.timer / sm.craft_time.max(0.01)).clamp(0.0, 1.0),
                detail_a: format!(
                    "Mena: {}/8 | {}: {}/8",
                    sm.input_ore, prod_lbl, sm.output_plates
                ),
                detail_b: format!(
                    "Modo {} · {:.0}/min",
                    sm.mode.label_es(),
                    60.0 / sm.craft_time.max(0.05)
                ),
                control: MachineControlKind::SmelterMode { current: sm.mode },
                collectable_count: sm.output_plates as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(m) = self.world.miners.get(eid) {
            let vein = self.world.resource_at(anchor.x, anchor.y);
            let has_vein = !self.world.require_veins || vein.is_some();
            let jammed = has_vein && m.timer >= m.interval * 0.99;
            let ore_lbl = vein.unwrap_or(m.output).label_es();
            return Some(MachineUiData {
                title: "MINERO DE PERCUSION".to_string(),
                coords: format!("[{}, {}] · Boca {}", anchor.x, anchor.y, dir_es(m.dir)),
                state_badge: if !has_vein {
                    "SIN VETA".to_string()
                } else if jammed {
                    "ATASCO".to_string()
                } else {
                    "OK".to_string()
                },
                state_col: if !has_vein || jammed {
                    0xFF525E
                } else {
                    0x35F29B
                },
                progress: if has_vein {
                    (m.timer / m.interval.max(0.01)).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                detail_a: if has_vein {
                    format!("Extrayendo {}", ore_lbl)
                } else {
                    "Sin veta mineral bajo cabezal".to_string()
                },
                detail_b: format!("Cadencia: {:.1} mena/min", 60.0 / m.interval.max(0.05)),
                control: MachineControlKind::None,
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(silo) = self.world.silos.get(eid) {
            let tot = silo.total();
            return Some(MachineUiData {
                title: "SILO MULTI-RECURSO".to_string(),
                coords: format!("[{}, {}] · 4 bocas E/S", anchor.x, anchor.y),
                state_badge: "ACTIVO".to_string(),
                state_col: 0x35F29B,
                progress: ((tot as f32) / 100.0).clamp(0.0, 1.0),
                detail_a: format!(
                    "Fe: {} | Cu: {} | Mod: {} | Carb: {}",
                    silo.plate_count,
                    silo.count_of(ItemType::CopperPlate),
                    silo.count_of(ItemType::Circuit),
                    silo.count_of(ItemType::Coal)
                ),
                detail_b: format!(
                    "Bob: {} | Eng: {} | Mena: {}",
                    silo.count_of(ItemType::CopperWire),
                    silo.count_of(ItemType::IronGear),
                    silo.ore_count + silo.count_of(ItemType::CopperOre)
                ),
                control: MachineControlKind::SiloCollect { total_items: tot },
                collectable_count: tot,
                rotatable: false,
                demolishable: true,
            });
        }
        if let Some(b) = self.world.belts.get(eid) {
            let jammed = b.item.is_some() && b.progress >= 0.96;
            return Some(MachineUiData {
                title: "CINTA TRANSPORTADORA".to_string(),
                coords: format!("[{}, {}] · Hacia {}", anchor.x, anchor.y, dir_es(b.dir)),
                state_badge: if jammed {
                    "DETENIDA".to_string()
                } else {
                    "FLUIDA".to_string()
                },
                state_col: if jammed { 0xFF525E } else { 0x35F29B },
                progress: b.progress.clamp(0.0, 1.0),
                detail_a: format!(
                    "Carga: {}",
                    b.item.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                detail_b: "Velocidad nominal: 120 items/min".to_string(),
                control: MachineControlKind::None,
                collectable_count: b.item.is_some() as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if self.world.power_poles.get(eid).is_some() {
            let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
            let (cap, dem, peak, tripped) = net
                .map(|n| (n.capacity_mw, n.demand_mw, n.peak_mw, n.tripped))
                .unwrap_or((0.0, 0.0, 0.0, false));
            let ratio = if cap > 0.01 {
                (dem / cap).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Some(MachineUiData {
                title: "POSTE ELECTRICO 3D".to_string(),
                coords: format!("[{}, {}] · Zona 7x7", anchor.x, anchor.y),
                state_badge: if tripped {
                    "DISYUNTOR!".to_string()
                } else if cap > 0.01 {
                    "EN LINEA".to_string()
                } else {
                    "SIN GEN".to_string()
                },
                state_col: if tripped {
                    0xFF525E
                } else if cap > 0.01 {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: ratio,
                detail_a: format!("Red: {:.1} / {:.1} MW activos", dem, cap),
                detail_b: format!("Demanda pico conectada: {:.1} MW", peak),
                control: MachineControlKind::PowerNode {
                    tripped,
                    is_coal_gen: false,
                    coal_count: 0,
                    backpack_coal: self.world.backpack.get(ItemType::Coal),
                },
                collectable_count: 0,
                rotatable: false,
                demolishable: true,
            });
        }
        if let Some(cg) = self.world.coal_generators.get(eid) {
            let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
            let (cap, dem, tripped) = net
                .map(|n| (n.capacity_mw, n.demand_mw, n.tripped))
                .unwrap_or((0.0, 0.0, false));
            let burning = cg.has_fuel() && !tripped && !self.world.disabled_entities.contains(&eid);
            return Some(MachineUiData {
                title: "GENERADOR TERMICO 2x2".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(cg.dir)),
                state_badge: if tripped {
                    "DISYUNTOR!".to_string()
                } else if burning {
                    "15.0 MW".to_string()
                } else {
                    "SIN CARBON".to_string()
                },
                state_col: if tripped {
                    0xFF525E
                } else if burning {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: cg.burn_progress(COAL_GEN_BURN_TIME),
                detail_a: format!("Tolva Carbon: {}/{} (15 C/min)", cg.coal, COAL_GEN_MAX_COAL),
                detail_b: format!("Red conectada: {:.1} / {:.1} MW", dem, cap),
                control: MachineControlKind::PowerNode {
                    tripped,
                    is_coal_gen: true,
                    coal_count: cg.coal,
                    backpack_coal: self.world.backpack.get(ItemType::Coal),
                },
                collectable_count: cg.coal as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        None
    }

    /// Centra suavemente la cámara en la celda `(cx, cy)` (usado por clic/arrastre en el Minimapa).
    pub fn pan_to_cell(&mut self, cx: f32, cy: f32, view_w: usize, view_h: usize) {
        self.cam_follow = false;
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        self.cam.center_on(
            cx * CELL as f32,
            cy * CELL as f32,
            view_w as f32,
            view_h as f32,
        );
    }

    /// Origen mundial `(x0, y0)` del Radar Planetario centrado en el foco actual de cámara (alineado a `2` celdas).
    #[inline]
    pub fn minimap_origin(&self) -> (i32, i32) {
        let cell_f = CELL as f32;
        let (fx, fy) = self.cam.focus_world_px();
        let focus_cx = (fx / cell_f).round() as i32;
        let focus_cy = (fy / cell_f).round() as i32;
        let half_w = (MINIMAP_W as i32 * MINIMAP_CELL_STEP) / 2;
        let half_h = (MINIMAP_H as i32 * MINIMAP_CELL_STEP) / 2;
        let x0 = (focus_cx - half_w).div_euclid(MINIMAP_CELL_STEP) * MINIMAP_CELL_STEP;
        let y0 = (focus_cy - half_h).div_euclid(MINIMAP_CELL_STEP) * MINIMAP_CELL_STEP;
        (x0, y0)
    }

    /// Empaqueta la rejilla exploratoria `64×44` (`128×88` celdas planetarias) sin asignaciones dinámicas.
    pub fn pack_minimap(&self, out: &mut [u8]) {
        #[cfg(all(test, not(target_arch = "wasm32")))]
        if desktop_ui::hud_ab_tests::use_reference() {
            return self.pack_minimap_reference(out);
        }
        let total = MINIMAP_W * MINIMAP_H;
        if out.len() < total {
            return;
        }
        let (x0, y0) = self.minimap_origin();

        // Ephemeral per-call lookup, never cached across frames/world edits.
        // ChunkData::prop_at linearly scans props; the radar used to repeat that
        // scan for each sampled cell. Preserve FIRST matching prop semantics,
        // including ignored kinds and cleared coordinates.
        const RW: usize = MINIMAP_W * MINIMAP_CELL_STEP as usize;
        const RH: usize = MINIMAP_H * MINIMAP_CELL_STEP as usize;
        let mut props = [0u8; RW * RH];
        let first = ChunkCoord::from_cell(x0, y0);
        let last = ChunkCoord::from_cell(x0 + RW as i32 - 1, y0 + RH as i32 - 1);
        for cy in first.cy..=last.cy {
            for cx in first.cx..=last.cx {
                let coord = ChunkCoord::new(cx, cy);
                if !self.world.is_chunk_explored(coord) {
                    continue;
                }
                if let Some(chunk) = self.world.chunks.get(&coord) {
                    let (ox, oy) = coord.origin_cell();
                    for p in &chunk.props {
                        if p.lx as i32 >= CHUNK_SIZE
                            || p.ly as i32 >= CHUNK_SIZE
                            || chunk.cleared_props.contains(&(p.lx, p.ly))
                        {
                            continue;
                        }
                        let x = ox + p.lx as i32 - x0;
                        let y = oy + p.ly as i32 - y0;
                        if x < 0 || y < 0 || x >= RW as i32 || y >= RH as i32 {
                            continue;
                        }
                        let code = &mut props[y as usize * RW + x as usize];
                        if *code == 0 {
                            *code = match p.kind {
                                PropKind::OrbitalWreck => 2,
                                PropKind::MineralBoulder => 3,
                                PropKind::XenoTree => 4,
                                PropKind::BioShrub | PropKind::RockOutcrop => 1,
                            };
                        }
                    }
                }
            }
        }

        #[inline]
        fn cell_radar_code(world: &World, gx: i32, gy: i32, prop: u8) -> (u8, u8) {
            // Devuelve `(codigo, prioridad)` para que una máquina o veta nunca quede oculta en muestreo 2×2!
            if (-4..=-1).contains(&gx) && (8..=11).contains(&gy) {
                return (20, 100); // Baliza Orbital EV-07
            }
            if world.procedural_planet && !world.is_chunk_explored(ChunkCoord::from_cell(gx, gy)) {
                return (0, 0); // Niebla no explorada
            }
            if let Some(id) = world.entity_at(gx, gy) {
                if let Some(b) = world.belts.get(id) {
                    let c = match b.item {
                        None => 3,
                        Some(ItemType::Ore) | Some(ItemType::CopperOre) | Some(ItemType::Coal) => 4,
                        _ => 4,
                    };
                    return (c, 45);
                } else if world.undergrounds.get(id).is_some() {
                    return (13, 55);
                } else if world.inserters.get(id).is_some() {
                    return (14, 50);
                } else if let Some(m) = world.miners.get(id) {
                    let has_vein = !world.require_veins || world.resource_at(gx, gy).is_some();
                    let jammed = m.timer >= m.interval * 0.99;
                    return (if has_vein && !jammed { 6 } else { 7 }, 80);
                } else if let Some(sm) = world.smelters.get(id) {
                    let working = sm.timer > 0.001 && sm.output_plates < 6;
                    return (if working { 8 } else { 9 }, 85);
                } else if world.assemblers.get(id).is_some() {
                    return (16, 85);
                } else if world.labs.get(id).is_some() {
                    return (12, 90);
                } else if world.power_poles.get(id).is_some() {
                    return (21, 70);
                } else if world.depots.get(id).is_some() {
                    return (26, 95);
                } else if world.coal_generators.get(id).is_some() {
                    return (22, 92);
                } else if world.splitters.get(id).is_some() {
                    return (10, 75);
                } else if world.silos.get(id).is_some() {
                    return (11, 88);
                }
            }
            if let Some(v) = world.resource_at(gx, gy) {
                let c = match v {
                    ItemType::CopperOre => 15,
                    ItemType::Coal => 19,
                    _ => 5,
                };
                return (c, 65);
            }
            if prop > 1 && !world.is_occupied(gx, gy) && !world.has_slab(gx, gy) {
                match prop {
                    2 => return (23, 84),
                    3 => return (25, 42),
                    4 => return (24, 24),
                    _ => unreachable!(),
                }
            }
            if world.has_slab(gx, gy) {
                return (2, 20);
            }
            let bc = match world.biome_at(gx, gy) {
                BiomeKind::BasaltSteppe => 1,
                BiomeKind::OchreBadlands => 17,
                BiomeKind::CarbonBasin => 18,
            };
            (bc, 10)
        }

        for my in 0..MINIMAP_H {
            let base_gy = y0 + (my as i32) * MINIMAP_CELL_STEP;
            for mx in 0..MINIMAP_W {
                let base_gx = x0 + (mx as i32) * MINIMAP_CELL_STEP;
                let mut best_code = 0u8;
                let mut best_prio = 0u8;
                for sy in 0..MINIMAP_CELL_STEP {
                    for sx in 0..MINIMAP_CELL_STEP {
                        let (code, prio) = cell_radar_code(
                            &self.world,
                            base_gx + sx,
                            base_gy + sy,
                            props[(my * MINIMAP_CELL_STEP as usize + sy as usize) * RW
                                + mx * MINIMAP_CELL_STEP as usize
                                + sx as usize],
                        );
                        if prio >= best_prio {
                            best_prio = prio;
                            best_code = code;
                        }
                    }
                }
                out[my * MINIMAP_W + mx] = best_code;
            }
        }
        for (_, tr) in self.world.trucks.iter() {
            let mx = (tr.x.floor() as i32 - x0).div_euclid(MINIMAP_CELL_STEP);
            let my = (tr.y.floor() as i32 - y0).div_euclid(MINIMAP_CELL_STEP);
            if mx >= 0 && my >= 0 && mx < MINIMAP_W as i32 && my < MINIMAP_H as i32 {
                out[my as usize * MINIMAP_W + mx as usize] = 27;
            }
        }
    }

    pub fn selected_entity_id(&self) -> Option<autofact_core::EntityId> {
        self.selected_cell
            .and_then(|(x, y)| self.world.entity_at(x, y))
    }
    pub fn selected_project(&self) -> Option<TechId> {
        if let Some(id) = self.selected_entity_id() {
            return self.world.labs.get(id).and_then(|l| l.project);
        }
        self.world.research.active_tech
    }
    pub fn clear_selected_project(&mut self) {
        if let Some(id) = self.selected_entity_id() {
            self.world.set_lab_project(id, None);
        } else {
            self.world.research.active_tech = None;
            self.world.pod_lab.timer = 0.0;
        }
    }

    pub fn selected_depot(&self) -> Option<autofact_core::EntityId> {
        self.selected_cell
            .and_then(|(x, y)| self.world.depot_at(x, y))
    }

    pub fn status_text(&self) -> &str {
        &self.status
    }

    /// Resuelve colisiones circulares con deslizamiento suave contra estructuras sólidas
    /// (`Minero`, `Fundición 2×2`, `Splitter`, `Silo` y la Cápsula Estrellada), dejando libres las Cintas.
    fn resolve_player_collisions(&mut self) {
        let cell_f = CELL as f32;
        for _ in 0..3 {
            let cgx = (self.player_x / cell_f).floor() as i32;
            let cgy = (self.player_y / cell_f).floor() as i32;
            let mut visited = [None; 16];
            let mut v_len = 0usize;

            for gy in (cgy - 2)..=(cgy + 2) {
                for gx in (cgx - 2)..=(cgx + 2) {
                    let Some(id) = self.world.entity_at(gx, gy) else {
                        continue;
                    };
                    // Las cintas, bocas subterráneas y brazos 1×1 nunca bloquean el paso del ingeniero
                    if self.world.belts.get(id).is_some()
                        || self.world.undergrounds.get(id).is_some()
                        || self.world.inserters.get(id).is_some()
                    {
                        continue;
                    }
                    if visited[..v_len].contains(&Some(id)) {
                        continue;
                    }
                    if v_len < visited.len() {
                        visited[v_len] = Some(id);
                        v_len += 1;
                    }
                    let Some(&anchor) = self.world.positions.get(id) else {
                        continue;
                    };
                    let fp = self.world.footprint_of(id);
                    let inset = 2.2;
                    let min_x = anchor.x as f32 * cell_f + inset;
                    let min_y = anchor.y as f32 * cell_f + inset;
                    let max_x = (anchor.x + fp.w as i32) as f32 * cell_f - inset;
                    let max_y = (anchor.y + fp.h as i32) as f32 * cell_f - inset;
                    Self::push_circle_out_of_aabb(
                        &mut self.player_x,
                        &mut self.player_y,
                        &mut self.player_vx,
                        &mut self.player_vy,
                        PLAYER_RADIUS,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    );
                }
            }

            // Casco sólido de la Cápsula de Evacuación Estrellada al Oeste de la plataforma
            Self::push_circle_out_of_aabb(
                &mut self.player_x,
                &mut self.player_y,
                &mut self.player_vx,
                &mut self.player_vy,
                PLAYER_RADIUS,
                ESCAPE_POD_WORLD_X - 30.0,
                ESCAPE_POD_WORLD_Y - 26.0,
                ESCAPE_POD_WORLD_X + 30.0,
                ESCAPE_POD_WORLD_Y + 26.0,
            );

            // Planeta abierto continuo: solo cota de seguridad numérica IEEE-754 (±32,768 celdas)
            self.player_x = self.player_x.clamp(-32_768.0 * cell_f, 32_768.0 * cell_f);
            self.player_y = self.player_y.clamp(-32_768.0 * cell_f, 32_768.0 * cell_f);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn push_circle_out_of_aabb(
        px: &mut f32,
        py: &mut f32,
        vx: &mut f32,
        vy: &mut f32,
        radius: f32,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
    ) {
        let closest_x = px.clamp(min_x, max_x);
        let closest_y = py.clamp(min_y, max_y);
        let dx = *px - closest_x;
        let dy = *py - closest_y;
        let dist2 = dx * dx + dy * dy;

        if dist2 > 0.0001 {
            if dist2 < radius * radius {
                let dist = dist2.sqrt();
                let nx = dx / dist;
                let ny = dy / dist;
                let pen = radius - dist;
                *px += nx * pen;
                *py += ny * pen;
                let vn = *vx * nx + *vy * ny;
                if vn < 0.0 {
                    *vx -= vn * nx;
                    *vy -= vn * ny;
                }
            }
        } else {
            // Centro exactamente dentro del AABB (ej. recién colocado encima del jugador): expulsar por la cara más cercana
            let left = *px - min_x;
            let right = max_x - *px;
            let top = *py - min_y;
            let bottom = max_y - *py;
            let m = left.min(right).min(top).min(bottom);
            if (m - left).abs() < 0.001 {
                *px = min_x - radius;
                *vx = vx.min(0.0);
            } else if (m - right).abs() < 0.001 {
                *px = max_x + radius;
                *vx = vx.max(0.0);
            } else if (m - top).abs() < 0.001 {
                *py = min_y - radius;
                *vy = vy.min(0.0);
            } else {
                *py = max_y + radius;
                *vy = vy.max(0.0);
            }
        }
    }

    /// Calcula la esquina superior-izquierda `(x, y)` de colocación centrando suavemente huellas multi-celda (`2×2`, `3×3`, `4×4`).
    fn placement_anchor(&self, fp: Footprint) -> Option<Position> {
        let (wx, wy) = self.hover_world?;
        let cell_f = CELL as f32;
        if fp.w >= 2 || fp.h >= 2 {
            let hw = (fp.w as f32 - 1.0) * 0.5;
            let hh = (fp.h as f32 - 1.0) * 0.5;
            Some(Position {
                x: (wx / cell_f - hw).round() as i32,
                y: (wy / cell_f - hh).round() as i32,
            })
        } else {
            Some(Position {
                x: (wx / cell_f).floor() as i32,
                y: (wy / cell_f).floor() as i32,
            })
        }
    }

    fn apply_hotbar_action(&mut self, action: HotbarAction) {
        match action {
            HotbarAction::SelectTool(t) => {
                self.tool = t;
                let msg = match t {
                    Tool::Inspect => "Herramienta: Cursor de inspección".to_string(),
                    Tool::Build(k) => match self.build_mode {
                        BuildMode::Sandbox => {
                            format!("Construir: {} [R para rotar]", k.label_es())
                        }
                        BuildMode::Cost => format!(
                            "Construir: {} (costo Mochila: {})",
                            k.label_es(),
                            k.cost_badge_es()
                        ),
                    },
                    Tool::Slab => match self.build_mode {
                        BuildMode::Sandbox => {
                            "Pavimentar: Losa Industrial FICSIT (+35% velocidad · Clic Der retira)".to_string()
                        }
                        BuildMode::Cost => format!(
                            "Pavimentar: Losa Industrial FICSIT (costo: {} Placa Fe · +35% velocidad)",
                            SLAB_PLATE_COST
                        ),
                    },
                    Tool::Demolish => "Herramienta: Demoler estructuras o losas".to_string(),
                };
                self.set_status(msg);
            }
            HotbarAction::Rotate => self.rotate_action(),
            HotbarAction::ToggleMode => {
                self.build_mode = self.build_mode.toggle();
                self.set_status(format!("Modo cambiado a: {}", self.build_mode.label_es()));
            }
        }
    }

    #[inline]
    fn emit_sfx(&mut self, kind: u8) {
        self.sfx_seq = self.sfx_seq.wrapping_add(1) & 0x0FFF;
        if self.sfx_seq == 0 {
            self.sfx_seq = 1;
        }
        self.sfx_kind = kind;
    }

    /// Calcula `(night_factor, twilight_factor, solar_hours, sun_dir)` para el reloj planetario actual.
    pub fn solar_state(&self) -> (f32, f32, f32, [f32; 3]) {
        #[inline]
        fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
            let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        }

        match self.solar_mode {
            SolarMode::FixedDay => (0.0, 0.0, 12.5, [0.38, 0.52, 0.765]),
            SolarMode::FixedNight => (1.0, 0.0, 0.0, [-0.42, 0.48, 0.76]),
            SolarMode::AutoCycle => {
                let ph = self.solar_phase.rem_euclid(1.0);
                let hours = ph * 24.0;
                // Amanecer: 05:30..07:45 · Día industrial largo: 07:45..18:00 · Atardecer: 18:00..20:15 · Noche: 20:15..05:30
                let day_rise = smoothstep(5.5, 7.6, hours);
                let day_fall = 1.0 - smoothstep(18.1, 20.3, hours);
                let daylight = (day_rise * day_fall).clamp(0.0, 1.0);
                let night = 1.0 - daylight;

                let dawn_bell = smoothstep(5.2, 6.6, hours) * (1.0 - smoothstep(6.6, 8.2, hours));
                let dusk_bell =
                    smoothstep(17.2, 18.7, hours) * (1.0 - smoothstep(18.7, 20.4, hours));
                let twilight = (dawn_bell + dusk_bell).clamp(0.0, 1.0);

                // Arco solar suave Este (+X) -> Mediodía Sur (+Y/+Z) -> Oeste (-X)
                let day_u = ((hours - 5.8) / 14.2).clamp(0.0, 1.0);
                let sun_ang = (0.5 - day_u) * 2.05; // +1.02 rad (Este) -> 0 (Sur) -> -1.02 rad (Oeste)
                let sx = sun_ang.sin() * 0.74;
                let sy = 0.44 + 0.14 * sun_ang.cos();
                let sz = (0.36 + 0.50 * (day_u * std::f32::consts::PI).sin().max(0.0)).max(0.36);
                (night, twilight, hours, [sx, sy, sz])
            }
        }
    }

    /// Alterna `AutoCycle -> FixedDay -> FixedNight -> AutoCycle` (`L` o botón de reloj solar).
    pub fn cycle_solar_mode(&mut self) {
        self.solar_mode = self.solar_mode.next();
        let (night, _, hours, _) = self.solar_state();
        self.night_mode = night > 0.45;
        let hh = (hours.floor() as u32) % 24;
        let mm = ((hours.fract() * 60.0).floor() as u32) % 60;
        let msg = match self.solar_mode {
            SolarMode::AutoCycle => format!(
                "Ciclo Solar AUTO ({:02}:{:02}) · Amanecer, día industrial, atardecer y noche",
                hh, mm
            ),
            SolarMode::FixedDay => {
                "Sol Fijo · Mediodía industrial (12:30) de máximo contraste".to_string()
            }
            SolarMode::FixedNight => {
                "Noche Fija · Oscuridad estilo Factorio con linterna frontal activa".to_string()
            }
        };
        self.emit_sfx(6);
        self.set_status(msg);
    }

    /// Pipeta contextual estilo Factorio (`Q` o clic central corto):
    /// - Sobre máquina existente: equipa su `BuildKind` + `Dir` exacta (o limpia a `Inspect` si ya estaba equipada idéntica).
    /// - Sobre veta libre: equipa `Minero`.
    /// - Sobre suelo vacío: limpia la herramienta activa y vuelve a `Inspect`.
    pub fn pipette_action(&mut self) {
        if let Some((cx, cy)) = self.hover_cell {
            if let Some(id) = self.world.entity_at(cx, cy) {
                let sampled = if let Some(b) = self.world.belts.get(id) {
                    Some((BuildKind::Belt, b.dir, true))
                } else if let Some(ug) = self.world.undergrounds.get(id) {
                    Some((BuildKind::Underground, ug.dir, true))
                } else if let Some(ins) = self.world.inserters.get(id) {
                    Some((BuildKind::Inserter, ins.dir, true))
                } else if let Some(m) = self.world.miners.get(id) {
                    Some((BuildKind::Miner, m.dir, true))
                } else if let Some(sm) = self.world.smelters.get(id) {
                    Some((BuildKind::Smelter, sm.dir, true))
                } else if let Some(asm) = self.world.assemblers.get(id) {
                    Some((BuildKind::Assembler, asm.dir, true))
                } else if let Some(lab) = self.world.labs.get(id) {
                    Some((BuildKind::Lab, lab.dir, true))
                } else if self.world.power_poles.get(id).is_some() {
                    Some((BuildKind::PowerPole, self.build_dir, false))
                } else if let Some(d) = self.world.depots.get(id) {
                    Some((BuildKind::Depot, d.dir, true))
                } else if let Some(cg) = self.world.coal_generators.get(id) {
                    Some((BuildKind::CoalGenerator, cg.dir, true))
                } else if let Some(sp) = self.world.splitters.get(id) {
                    Some((BuildKind::Splitter, sp.dir, true))
                } else if self.world.silos.get(id).is_some() {
                    Some((BuildKind::Silo, self.build_dir, false))
                } else {
                    None
                };

                if let Some((kind, ent_dir, has_dir)) = sampled {
                    if self.tool == Tool::Build(kind) && (!has_dir || self.build_dir == ent_dir) {
                        self.tool = Tool::Inspect;
                        self.emit_sfx(5);
                        self.set_status("Cursor libre [Q]");
                        return;
                    }
                    self.tool = Tool::Build(kind);
                    if has_dir {
                        self.build_dir = ent_dir;
                    }
                    let anchor = self
                        .world
                        .positions
                        .get(id)
                        .copied()
                        .unwrap_or(Position { x: cx, y: cy });
                    let fp = self.world.footprint_of(id);
                    self.vfx.trigger_wrench_fx(
                        (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                        (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                        (anchor.x, anchor.y),
                    );
                    self.emit_sfx(5);
                    let msg = if has_dir {
                        format!(
                            "Pipeta [Q]: {} · {}",
                            kind.label_es(),
                            dir_es(self.build_dir)
                        )
                    } else {
                        format!("Pipeta [Q]: {}", kind.label_es())
                    };
                    self.set_status(msg);
                    return;
                }
            } else if let Some(vein_it) = self.world.resource_at(cx, cy) {
                if self.tool == Tool::Build(BuildKind::Miner) {
                    self.tool = Tool::Inspect;
                    self.emit_sfx(5);
                    self.set_status("Cursor libre [Q]");
                } else {
                    self.tool = Tool::Build(BuildKind::Miner);
                    self.vfx.trigger_wrench_fx(
                        (cx as f32 + 0.5) * CELL as f32,
                        (cy as f32 + 0.5) * CELL as f32,
                        (cx, cy),
                    );
                    self.emit_sfx(5);
                    self.set_status(format!(
                        "Pipeta [Q]: Veta de {} -> Minero seleccionado",
                        vein_it.label_es()
                    ));
                }
                return;
            }
        }

        if self.tool != Tool::Inspect {
            self.tool = Tool::Inspect;
            self.emit_sfx(5);
            self.set_status("Cursor libre [Q]");
        } else {
            self.clear_selection();
        }
    }

    pub fn rotate_action(&mut self) {
        self.build_dir = self.build_dir.cw();
        // Si estamos en modo Cursor con una máquina seleccionada o bajo el cursor, la rotamos en el sitio
        if self.tool == Tool::Inspect {
            if let Some((cx, cy)) = self.selected_cell.or(self.hover_cell) {
                if let Some(id) = self.world.entity_at(cx, cy) {
                    let mut rotated_name: Option<(&str, Dir)> = None;
                    if let Some(b) = self.world.belts.get_mut(id) {
                        b.dir = b.dir.cw();
                        rotated_name = Some(("Cinta", b.dir));
                    } else if let Some(ug) = self.world.undergrounds.get_mut(id) {
                        ug.dir = ug.dir.cw();
                        rotated_name = Some(("Cinta Subterránea", ug.dir));
                    } else if let Some(ins) = self.world.inserters.get_mut(id) {
                        ins.dir = ins.dir.cw();
                        rotated_name = Some(("Brazo Insertador", ins.dir));
                    } else if let Some(m) = self.world.miners.get_mut(id) {
                        m.dir = m.dir.cw();
                        rotated_name = Some(("Minero", m.dir));
                    } else if let Some(sm) = self.world.smelters.get_mut(id) {
                        sm.dir = sm.dir.cw();
                        rotated_name = Some(("Fundición 2x2", sm.dir));
                    } else if let Some(asm) = self.world.assemblers.get_mut(id) {
                        asm.dir = asm.dir.cw();
                        rotated_name = Some(("Ensambladora CNC", asm.dir));
                    } else if let Some(lab) = self.world.labs.get_mut(id) {
                        lab.dir = lab.dir.cw();
                        rotated_name = Some(("Laboratorio 2x2", lab.dir));
                    } else if let Some(cg) = self.world.coal_generators.get_mut(id) {
                        cg.dir = cg.dir.cw();
                        rotated_name = Some(("Generador Térmico", cg.dir));
                    } else if let Some(sp) = self.world.splitters.get_mut(id) {
                        sp.dir = sp.dir.cw();
                        rotated_name = Some(("Divisor", sp.dir));
                    }
                    if let Some((name, new_d)) = rotated_name {
                        let anchor = self
                            .world
                            .positions
                            .get(id)
                            .copied()
                            .unwrap_or(Position { x: cx, y: cy });
                        let fp = self.world.footprint_of(id);
                        self.vfx.trigger_wrench_fx(
                            (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                            (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                            (anchor.x, anchor.y),
                        );
                        self.emit_sfx(6);
                        self.build_dir = new_d;
                        self.set_status(format!("{} rotado hacia {}", name, dir_es(new_d)));
                        return;
                    }
                }
            }
        }
        self.emit_sfx(6);
        self.set_status(format!("Orientación: {}", dir_es(self.build_dir)));
    }

    fn format_place_error(&self, err: PlaceError) -> String {
        match err {
            PlaceError::Occupied(_) => "Espacio ocupado por otra estructura".to_string(),
            PlaceError::ReservedByPod => {
                "Área de la cápsula EV-07 (conecta cintas en x=0, y=9..10 apuntando al Oeste)"
                    .to_string()
            }
            PlaceError::BlockedByProp(pk) => format!(
                "Usa el Láser Extractor [Q] (mantener clic) o [V] para recolectar '{}'",
                pk.label_es()
            ),
            PlaceError::TechLocked(tech) => format!(
                "Requiere investigar '{}' en EV-07 [T] ({} Módulos Mk.1)",
                tech.def().name_es,
                tech.def().module_cost
            ),
            PlaceError::MissingResourceVein => {
                "El Minero debe colocarse sobre una veta de mineral".to_string()
            }
            PlaceError::CannotPaveVein => {
                "No se puede pavimentar sobre una veta mineral activa".to_string()
            }
            PlaceError::InsufficientPlates { needed, available } => {
                if !self.world.logistic_network_unlocked && self.world.total_plates_in_silos() > 0 {
                    format!(
                        "Mochila: tienes {}/{} Placas Fe (hay {} en Silos -> pulsa [G] o Clic Izq para recoger!)",
                        available,
                        needed,
                        self.world.total_plates_in_silos()
                    )
                } else {
                    format!(
                        "Placas Fe insuficientes: necesitas {}, tienes {}",
                        needed, available
                    )
                }
            }
            PlaceError::InsufficientResource {
                item,
                needed,
                available,
            } => {
                let in_silos = self.world.total_item_in_silos(item);
                if !self.world.logistic_network_unlocked && in_silos > 0 {
                    format!(
                        "Mochila: {}/{} {} (hay {} en Silos -> pulsa [G] para recoger!)",
                        available,
                        needed,
                        item.short_es(),
                        in_silos
                    )
                } else {
                    format!(
                        "Material insuficiente ({}): necesitas {}, tienes {}",
                        item.label_es(),
                        needed,
                        available
                    )
                }
            }
        }
    }

    fn emit_build_fx(&mut self, anchor_x: i32, anchor_y: i32, fp: Footprint, is_demolish: bool) {
        let tx = (anchor_x as f32 + fp.w as f32 * 0.5) * CELL as f32;
        let ty = (anchor_y as f32 + fp.h as f32 * 0.5) * CELL as f32;
        let dy = ty - self.player_y;
        let dx = tx - self.player_x;
        if dx.abs() > 1.0 || dy.abs() > 1.0 {
            self.player_angle = dy.atan2(dx);
        }
        // Origen desde el guantelete derecho del ingeniero
        let side_x = -self.player_angle.sin();
        let side_y = self.player_angle.cos();
        let gx = self.player_x + self.player_angle.cos() * 9.0 + side_x * 9.0;
        let gy = self.player_y + self.player_angle.sin() * 9.0 + side_y * 9.0;
        self.vfx
            .trigger_build_fx(gx, gy, tx, ty, (anchor_x, anchor_y), is_demolish);
    }

    fn try_place_single(
        &mut self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        quiet_occupied: bool,
    ) {
        if !quiet_occupied {
            if let Some((hx, hy)) = self.hover_cell {
                if (-4..=-1).contains(&hx) && (8..=11).contains(&hy) {
                    self.select_at_cell(hx, hy);
                    return;
                }
            }
        }

        let prev_same_dir = match kind {
            BuildKind::Belt => self
                .world
                .belt_at(x, y)
                .and_then(|bid| self.world.belts.get(bid).map(|b| b.dir)),
            BuildKind::Underground => self
                .world
                .underground_at(x, y)
                .and_then(|uid| self.world.undergrounds.get(uid).map(|u| u.dir)),
            BuildKind::Inserter => self
                .world
                .inserter_at(x, y)
                .and_then(|iid| self.world.inserters.get(iid).map(|ins| ins.dir)),
            _ => None,
        };

        match self.world.build_structure(kind, x, y, dir, self.build_mode) {
            Ok(placed_id) => {
                if let Some(old_d) = prev_same_dir {
                    if old_d != dir {
                        self.vfx.trigger_wrench_fx(
                            (x as f32 + 0.5) * CELL as f32,
                            (y as f32 + 0.5) * CELL as f32,
                            (x, y),
                        );
                        self.emit_sfx(2);
                        self.set_status(format!(
                            "{} reorientado hacia {} (sin costo)",
                            kind.label_es(),
                            dir_es(dir)
                        ));
                    }
                } else {
                    self.emit_build_fx(x, y, kind.footprint(), false);
                    self.emit_sfx(if kind == BuildKind::Belt { 1 } else { 3 });
                    if kind != BuildKind::Belt {
                        let extra = if kind == BuildKind::Underground {
                            if self
                                .world
                                .undergrounds
                                .get(placed_id)
                                .map(|u| u.is_exit)
                                .unwrap_or(false)
                            {
                                " (Salida ↑ emparejada)"
                            } else {
                                " (Entrada ↓)"
                            }
                        } else {
                            ""
                        };
                        let msg = match self.build_mode {
                            BuildMode::Sandbox => {
                                format!(
                                    "{}{} colocado ✓ · Clic Izq para configurar",
                                    kind.label_es(),
                                    extra
                                )
                            }
                            BuildMode::Cost => format!(
                                "{}{} colocado (-{}, Mochila: {} Fe / {} Cu)",
                                kind.label_es(),
                                extra,
                                kind.cost_badge_es(),
                                self.world.backpack.get(ItemType::Plate),
                                self.world.backpack.get(ItemType::CopperPlate)
                            ),
                        };
                        self.set_status(msg);
                    }
                }
            }
            Err(PlaceError::Occupied(_)) if quiet_occupied => {}
            Err(PlaceError::Occupied(occ_id)) => {
                // Clic Izquierdo sobre una máquina ya construida abre directamente su Interfaz de Maquinaria!
                let (sx, sy) = self
                    .hover_cell
                    .filter(|&(hx, hy)| self.world.entity_at(hx, hy).is_some())
                    .or_else(|| self.world.positions.get(occ_id).map(|p| (p.x, p.y)))
                    .unwrap_or((x, y));
                self.select_at_cell(sx, sy);
                if let Some(k) = self.world.kind_of(occ_id) {
                    self.set_status(format!(
                        "Interfaz abierta: {} [{}, {}]",
                        k.label_es(),
                        sx,
                        sy
                    ));
                }
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    fn try_place_slab(&mut self, cx: i32, cy: i32, quiet_already: bool) {
        match self.world.place_slab(cx, cy, self.build_mode) {
            Ok(true) => {
                self.bg_cache_key = None;
                self.emit_build_fx(cx, cy, Footprint::ONE, false);
                self.emit_sfx(1);
                if !quiet_already {
                    let msg = match self.build_mode {
                        BuildMode::Sandbox => {
                            format!("Losa FICSIT colocada [{}, {}] (+35% velocidad)", cx, cy)
                        }
                        BuildMode::Cost => format!(
                            "Losa FICSIT colocada (-{} Fe · quedan {} Fe)",
                            SLAB_PLATE_COST,
                            self.world.available_for_build(ItemType::Plate)
                        ),
                    };
                    self.set_status(msg);
                }
            }
            Ok(false) => {
                if !quiet_already {
                    if let Some(eid) = self.world.entity_at(cx, cy) {
                        let (sx, sy) = self
                            .world
                            .positions
                            .get(eid)
                            .map(|p| (p.x, p.y))
                            .unwrap_or((cx, cy));
                        self.select_at_cell(sx, sy);
                    } else {
                        self.set_status(
                            "Esa celda ya tiene Losa Industrial FICSIT (Clic Der retira)",
                        );
                    }
                }
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    fn try_remove_slab(&mut self, cx: i32, cy: i32, quiet_empty: bool) {
        let removed = self.world.remove_slab(cx, cy, self.build_mode);
        if removed {
            self.bg_cache_key = None;
            self.emit_build_fx(cx, cy, Footprint::ONE, true);
            self.emit_sfx(4);
            if self.build_mode == BuildMode::Cost {
                self.set_status(format!(
                    "Losa FICSIT retirada (+{} Placa Fe a Mochila)",
                    SLAB_PLATE_COST
                ));
            } else {
                self.set_status("Losa FICSIT retirada ✓");
            }
        } else if !quiet_empty {
            self.set_status("No hay losa FICSIT en esa celda");
        }
    }

    fn perform_demolish(&mut self, cx: i32, cy: i32, quiet_empty: bool) {
        let prev_info = self.world.entity_at(cx, cy).map(|id| {
            let pos = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: cx, y: cy });
            (pos, self.world.footprint_of(id))
        });
        match self.world.demolish_at(cx, cy, self.build_mode) {
            Some((kind, refunded)) => {
                self.emit_sfx(4);
                if let Some((pos, fp)) = prev_info {
                    self.emit_build_fx(pos.x, pos.y, fp, true);
                    if self.selected_cell == Some((pos.x, pos.y)) {
                        self.selected_cell = None;
                    }
                }
                if refunded > 0 {
                    self.set_status(format!(
                        "{} demolido (+{} uds reembolsadas a Mochila)",
                        kind.label_es(),
                        refunded
                    ));
                } else {
                    self.set_status(format!("{} demolido ✓", kind.label_es()));
                }
            }
            None if self.tool == Tool::Demolish && self.world.has_slab(cx, cy) => {
                if self.world.remove_slab(cx, cy, self.build_mode) {
                    self.bg_cache_key = None;
                    self.emit_build_fx(cx, cy, Footprint::ONE, true);
                    self.emit_sfx(4);
                    if self.build_mode == BuildMode::Cost {
                        self.set_status(format!(
                            "Losa FICSIT retirada (+{} Placa Fe a Mochila)",
                            SLAB_PLATE_COST
                        ));
                    } else {
                        self.set_status("Losa FICSIT retirada ✓");
                    }
                }
            }
            None if !quiet_empty => {
                self.set_status("No hay estructura en esa celda");
            }
            None => {}
        }
    }

    fn handle_belt_drag(&mut self, cx: i32, cy: i32) {
        match self.last_drag_cell {
            None => {
                self.try_place_single(BuildKind::Belt, cx, cy, self.build_dir, true);
                self.last_drag_cell = Some((cx, cy));
            }
            Some((lx, ly)) if (lx, ly) == (cx, cy) => {}
            Some((mut lx, mut ly)) => {
                // Traza pasos cardinales consecutivos, sobre-orienta cintas existentes sin demoler y curva esquinas automáticamente
                let max_steps = 24;
                let mut steps = 0;
                while (lx, ly) != (cx, cy) && steps < max_steps {
                    steps += 1;
                    let dx = cx - lx;
                    let dy = cy - ly;
                    let (sx, sy, step_dir) = if dx.abs() >= dy.abs() {
                        if dx > 0 {
                            (1, 0, Dir::East)
                        } else {
                            (-1, 0, Dir::West)
                        }
                    } else if dy > 0 {
                        (0, 1, Dir::South)
                    } else {
                        (0, -1, Dir::North)
                    };

                    self.build_dir = step_dir;
                    // Orienta la cinta previa hacia la dirección de salida del trazo (auto-curva L-corner + chispas de trinquete!)
                    if let Some(prev_id) = self.world.belt_at(lx, ly) {
                        if let Some(pb) = self.world.belts.get_mut(prev_id) {
                            if pb.dir != step_dir {
                                pb.dir = step_dir;
                                self.vfx.trigger_wrench_fx(
                                    (lx as f32 + 0.5) * CELL as f32,
                                    (ly as f32 + 0.5) * CELL as f32,
                                    (lx, ly),
                                );
                                self.emit_sfx(2);
                            }
                        }
                    }

                    lx += sx;
                    ly += sy;
                    let prev_next_dir = self
                        .world
                        .belt_at(lx, ly)
                        .and_then(|bid| self.world.belts.get(bid).map(|b| b.dir));
                    match self.world.build_structure(
                        BuildKind::Belt,
                        lx,
                        ly,
                        step_dir,
                        self.build_mode,
                    ) {
                        Ok(_) => {
                            if prev_next_dir.is_some() {
                                self.vfx.trigger_wrench_fx(
                                    (lx as f32 + 0.5) * CELL as f32,
                                    (ly as f32 + 0.5) * CELL as f32,
                                    (lx, ly),
                                );
                                self.emit_sfx(2);
                            } else {
                                self.emit_build_fx(lx, ly, Footprint::ONE, false);
                                self.emit_sfx(1);
                            }
                        }
                        Err(e) if !matches!(e, PlaceError::Occupied(_)) => {
                            self.emit_sfx(7);
                            self.set_status(self.format_place_error(e));
                            break;
                        }
                        Err(_) => {}
                    }
                    self.last_drag_cell = Some((lx, ly));
                }
            }
        }
    }

    /// Avanza input, herramientas de construcción, cámara y simulación (`raw_dt` en segundos).
    pub fn update<S: SaveStorage>(
        &mut self,
        raw_dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
        storage: &mut S,
    ) {
        if raw_dt > 0.0001 {
            let inst_fps = (1.0 / raw_dt).clamp(1.0, 999.0);
            self.fps = self.fps * 0.90 + inst_fps * 0.10;
        }
        let dt = raw_dt.clamp(0.0, 0.10);

        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
            if self.status_timer == 0.0 {
                self.status.clear();
            }
        }

        // Sincronizar viewport y suavizar rotación/inclinación 3D (`yaw`, `pitch`)
        if (self.cam.view_w - view_w as f32).abs() > 0.5
            || (self.cam.view_h - view_h as f32).abs() > 0.5
        {
            self.cam.set_viewport(view_w as f32, view_h as f32);
        }
        if input.orbit_yaw_delta.abs() > 0.0001 || input.orbit_pitch_delta.abs() > 0.0001 {
            self.orbit_camera(input.orbit_yaw_delta, input.orbit_pitch_delta);
        }
        let ang_blend = (1.0 - (-dt * 18.0).exp()).clamp(0.18, 1.0);
        if (self.cam.yaw - self.target_yaw).abs() > 0.0002 {
            self.cam.yaw += (self.target_yaw - self.cam.yaw) * ang_blend;
        } else {
            self.cam.yaw = self.target_yaw;
        }
        if (self.cam.pitch - self.target_pitch).abs() > 0.0002 {
            self.cam.pitch = (self.cam.pitch + (self.target_pitch - self.cam.pitch) * ang_blend)
                .clamp(MIN_ORBIT_PITCH, MAX_ORBIT_PITCH);
        } else {
            self.cam.pitch = self.target_pitch;
        }

        // --- Cinemática suave 360° e inercia del ingeniero (+35% velocidad sobre Losa FICSIT!) ---
        let foot_gx_pre = (self.player_x / CELL as f32).floor() as i32;
        let foot_gy_pre = (self.player_y / CELL as f32).floor() as i32;
        let slab_mult = if self.world.has_slab(foot_gx_pre, foot_gy_pre) {
            SLAB_SPEED_MULTIPLIER
        } else {
            1.0
        };
        let eff_player_speed = PLAYER_SPEED * slab_mult;

        let (target_vx, target_vy) = if input.move_x != 0.0 || input.move_y != 0.0 {
            let len = (input.move_x * input.move_x + input.move_y * input.move_y).sqrt();
            let mag = len.min(1.0);
            let ux = input.move_x / len;
            let uy = input.move_y / len;
            let (wx_dir, wy_dir) = if self.cam.projection == Projection::Orbit3D {
                let (sy, cy) = self.cam.yaw.sin_cos();
                (ux * cy - uy * sy, ux * sy + uy * cy)
            } else {
                (ux, uy)
            };
            (
                wx_dir * eff_player_speed * mag,
                wy_dir * eff_player_speed * mag,
            )
        } else {
            (0.0, 0.0)
        };
        let accel_rate = if target_vx != 0.0 || target_vy != 0.0 {
            15.0
        } else {
            11.5
        };
        let blend_k = (dt * accel_rate).min(1.0);
        self.player_vx += (target_vx - self.player_vx) * blend_k;
        self.player_vy += (target_vy - self.player_vy) * blend_k;
        if self.player_vx.hypot(self.player_vy) < 1.5 && target_vx == 0.0 && target_vy == 0.0 {
            self.player_vx = 0.0;
            self.player_vy = 0.0;
        }

        self.player_x += self.player_vx * dt;
        self.player_y += self.player_vy * dt;

        // Empuje clásico estilo Factorio al pisar cintas transportadoras en movimiento
        if !self.paused {
            let foot_gx = (self.player_x / CELL as f32).floor() as i32;
            let foot_gy = (self.player_y / CELL as f32).floor() as i32;
            if let Some(bid) = self.world.belt_at(foot_gx, foot_gy) {
                if let Some(b) = self.world.belts.get(bid) {
                    let (bdx, bdy) = b.dir.delta();
                    self.player_x += bdx as f32 * BELT_PUSH_SPEED * dt;
                    self.player_y += bdy as f32 * BELT_PUSH_SPEED * dt;
                }
            }
        }

        // Colisión física sólida con deslizamiento suave contra fábricas grandes y la cápsula estrellada
        self.resolve_player_collisions();

        // Exploración continua por chunks `32×32` alrededor del Ingeniero
        if self.world.procedural_planet {
            let pgx = (self.player_x / CELL as f32).floor() as i32;
            let pgy = (self.player_y / CELL as f32).floor() as i32;
            self.world.ensure_chunks_around(pgx, pgy, 3);
            self.world.explore_chunks_around(pgx, pgy, 1);
            // Camera navigation is observational; only the engineer reveals fog.
        }

        let cur_spd = self.player_vx.hypot(self.player_vy);
        let speed_norm = (cur_spd / PLAYER_SPEED).clamp(0.0, 1.0);
        if speed_norm > 0.04 {
            let desired_ang = self.player_vy.atan2(self.player_vx);
            self.player_angle = lerp_angle(self.player_angle, desired_ang, (dt * 16.0).min(1.0));
            self.walk_phase =
                (self.walk_phase + dt * (5.5 + 8.5 * speed_norm)).rem_euclid(std::f32::consts::TAU);

            self.footstep_acc += dt * speed_norm * 4.2;
            if self.footstep_acc >= 1.0 {
                self.footstep_acc -= 1.0;
                let dir_x = self.player_angle.cos();
                let dir_y = self.player_angle.sin();
                self.vfx.spawn_footstep_dust(
                    self.player_x - dir_x * 6.0,
                    self.player_y - dir_y * 6.0 + 4.0,
                    dir_x,
                    dir_y,
                );
            }

            if self.player_vx.abs() >= self.player_vy.abs() {
                self.player_facing = if self.player_vx >= 0.0 {
                    Dir::East
                } else {
                    Dir::West
                };
            } else {
                self.player_facing = if self.player_vy >= 0.0 {
                    Dir::South
                } else {
                    Dir::North
                };
            }
        }

        // --- Atajos de teclado de herramientas (`Q`, `1..9`, `0`, `V`, `B`, `X`, `R`, `F`, `G`, `E`, `Esc`, `M`, `N`) ---
        if let Some(hk) = input.tool_hotkey {
            let chosen = match hk {
                0 => Some(Tool::Inspect),
                1 => Some(Tool::Build(BuildKind::Belt)),
                2 => Some(Tool::Build(BuildKind::Underground)),
                3 => Some(Tool::Build(BuildKind::Inserter)),
                4 => Some(Tool::Build(BuildKind::Splitter)),
                5 => Some(Tool::Build(BuildKind::Miner)),
                6 => Some(Tool::Build(BuildKind::Smelter)),
                7 => Some(Tool::Build(BuildKind::Assembler)),
                8 => Some(Tool::Build(BuildKind::Silo)),
                9 => Some(Tool::Build(BuildKind::Lab)),
                10 => Some(Tool::Build(BuildKind::PowerPole)),
                11 => Some(Tool::Build(BuildKind::CoalGenerator)),
                14 => Some(Tool::Build(BuildKind::Depot)),
                12 => Some(Tool::Slab),
                13 => Some(Tool::Demolish),
                _ => None,
            };
            if let Some(t) = chosen {
                self.apply_hotbar_action(HotbarAction::SelectTool(t));
            }
        }
        if input.rotate_pressed {
            self.rotate_action();
        }
        if input.cycle_filter_pressed {
            self.cycle_selected_filter();
        }
        if input.collect_pressed {
            self.collect_nearby_action();
        }
        if input.tech_tree_pressed {
            self.toggle_tech_tree_ui();
        }
        if input.reset_fuse_pressed {
            self.reset_power_fuse_action();
        }
        if input.escape_pressed {
            if self.selected_cell.is_some() {
                self.clear_selection();
                self.emit_sfx(5);
            } else if self.tool != Tool::Inspect {
                self.tool = Tool::Inspect;
                self.emit_sfx(5);
                self.set_status("Cursor libre [Esc]");
            }
        }
        if input.toggle_mode_pressed {
            self.apply_hotbar_action(HotbarAction::ToggleMode);
        }
        if input.new_starter_pressed {
            self.start_new_progression(view_w, view_h);
        }

        // --- Cursor y coordenadas de mundo ---
        let hotbar_on = self.canvas_hotbar_enabled;
        let has_machine_panel = hotbar_on && self.selected_cell.is_some();
        let over_ui = move |mx: f32, my: f32| {
            hotbar_on
                && (is_over_hotbar(mx, my, view_w, view_h)
                    || is_over_machine_ui(mx, my, view_w, view_h, has_machine_panel))
        };
        self.mouse_screen = input.mouse_pos;
        if let Some((mx, my)) = input.mouse_pos {
            if over_ui(mx, my) {
                self.hover_cell = None;
                self.hover_world = None;
            } else {
                self.hover_world = Some(self.cam.screen_to_world(mx, my));
                self.hover_cell = Some(self.cam.screen_to_cell(mx, my, CELL as f32));
            }
        } else {
            self.hover_cell = None;
            self.hover_world = None;
        }
        if input.pipette_pressed {
            self.pipette_action();
        }

        // --- Zoom libre suave anclado al cursor / pellizco (`0.38x` orbital .. `4.50x` macro 3D) ---
        if input.scroll_y.abs() > 0.001 {
            let (mxp, myp) = input
                .mouse_pos
                .unwrap_or((view_w as f32 * 0.5, view_h as f32 * 0.5));
            let factor = (1.0 + input.scroll_y * 0.13).clamp(0.75, 1.32);
            self.target_zoom = (self.target_zoom * factor).clamp(0.38, 4.50);
            self.zoom_anchor = (mxp, myp);
        }
        if (self.cam.zoom - self.target_zoom).abs() > 0.0005 {
            let (ax, ay) = self.zoom_anchor;
            let (world_x, world_y) = self.cam.screen_to_world(ax, ay);
            let z_blend = (1.0 - (-dt * 18.0).exp()).clamp(0.15, 1.0);
            self.cam.zoom += (self.target_zoom - self.cam.zoom) * z_blend;
            if (self.cam.zoom - self.target_zoom).abs() < 0.001 {
                self.cam.zoom = self.target_zoom;
            }
            let (after_x, after_y) = self.cam.screen_to_world(ax, ay);
            self.cam.x += world_x - after_x;
            self.cam.y += world_y - after_y;
            if let Some((mxp, myp)) = input.mouse_pos {
                if !over_ui(mxp, myp) {
                    self.hover_world = Some(self.cam.screen_to_world(mxp, myp));
                    self.hover_cell = Some(self.cam.screen_to_cell(mxp, myp, CELL as f32));
                }
            }
        }

        let mut actively_panning = false;

        // --- Botón secundario (o 2 dedos táctiles): arrastre = cámara libre con inercia; clic corto = demoler ---
        if input.right_down {
            if let Some((mxp, myp)) = input.mouse_pos {
                if !self.was_right_down {
                    self.right_press_origin = (mxp, myp);
                    self.right_dragged = false;
                    self.last_mouse = (mxp, myp);
                    self.cam_vx = 0.0;
                    self.cam_vy = 0.0;
                } else {
                    let dist =
                        (mxp - self.right_press_origin.0).hypot(myp - self.right_press_origin.1);
                    if dist > 5.0 {
                        self.right_dragged = true;
                    }
                    let (wx_delta, wy_delta) = self.cam.screen_delta_to_world(
                        -(mxp - self.last_mouse.0),
                        -(myp - self.last_mouse.1),
                    );
                    if wx_delta.abs() > 0.01 || wy_delta.abs() > 0.01 {
                        self.cam.x += wx_delta;
                        self.cam.y += wy_delta;
                        if dt > 0.001 {
                            let inst_vx = wx_delta / dt;
                            let inst_vy = wy_delta / dt;
                            self.cam_vx = self.cam_vx * 0.45 + inst_vx * 0.55;
                            self.cam_vy = self.cam_vy * 0.45 + inst_vy * 0.55;
                        }
                        self.cam_follow = false;
                        actively_panning = true;
                    }
                    self.last_mouse = (mxp, myp);
                }
            }
        } else if self.was_right_down && !self.right_dragged {
            if let Some((cx, cy)) = self.hover_cell {
                if self.tool == Tool::Slab {
                    self.try_remove_slab(cx, cy, false);
                } else {
                    self.perform_demolish(cx, cy, true);
                }
            }
        }
        self.was_right_down = input.right_down;

        // --- Botón primario: barra inferior + Interfaz de Maquinaria + cámara libre en Inspect + construcción ---
        let left_just_pressed = input.left_pressed || (input.left_down && !self.was_left_down);
        if left_just_pressed {
            self.last_drag_cell = None;
            if let Some((mx, my)) = input.mouse_pos {
                let desk_ui = if self.canvas_hotbar_enabled {
                    self.compute_machine_ui()
                } else {
                    None
                };
                if self.canvas_hotbar_enabled && hotbar_action_at(mx, my, view_w, view_h).is_some()
                {
                    if let Some(act) = hotbar_action_at(mx, my, view_w, view_h) {
                        self.apply_hotbar_action(act);
                    }
                    self.left_consumed_by_ui = true;
                } else if let Some(ref ui_data) = desk_ui {
                    if is_over_machine_ui(mx, my, view_w, view_h, true) {
                        if let Some(act) = machine_ui_action_at(mx, my, view_w, view_h, ui_data) {
                            self.apply_machine_ui_action(act);
                        }
                        self.left_consumed_by_ui = true;
                    } else if over_ui(mx, my) {
                        self.left_consumed_by_ui = true;
                    } else {
                        self.left_consumed_by_ui = false;
                        self.left_pan_last = (mx, my);
                        self.left_press_origin = (mx, my);
                        self.left_dragged = false;
                        match self.tool {
                            Tool::Inspect => {
                                self.cam_vx = 0.0;
                                self.cam_vy = 0.0;
                                self.laser_lock_cell = self.hover_cell.filter(|&(cx, cy)| {
                                    self.world.laser_target_at(cx, cy).is_some()
                                });
                            }
                            Tool::Build(BuildKind::Belt) => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.handle_belt_drag(cx, cy);
                                }
                            }
                            Tool::Build(kind) => {
                                if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                                    self.try_place_single(
                                        kind,
                                        anchor.x,
                                        anchor.y,
                                        self.build_dir,
                                        false,
                                    );
                                }
                            }
                            Tool::Slab => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.try_place_slab(cx, cy, false);
                                    self.last_drag_cell = Some((cx, cy));
                                }
                            }
                            Tool::Demolish => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.perform_demolish(cx, cy, false);
                                    self.last_drag_cell = Some((cx, cy));
                                }
                            }
                        }
                    }
                } else if over_ui(mx, my) {
                    self.left_consumed_by_ui = true;
                } else {
                    self.left_consumed_by_ui = false;
                    self.left_pan_last = (mx, my);
                    self.left_press_origin = (mx, my);
                    self.left_dragged = false;
                    match self.tool {
                        Tool::Inspect => {
                            self.cam_vx = 0.0;
                            self.cam_vy = 0.0;
                            self.laser_lock_cell = self
                                .hover_cell
                                .filter(|&(cx, cy)| self.world.laser_target_at(cx, cy).is_some());
                        }
                        Tool::Build(BuildKind::Belt) => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.handle_belt_drag(cx, cy);
                            }
                        }
                        Tool::Build(kind) => {
                            if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                                self.try_place_single(
                                    kind,
                                    anchor.x,
                                    anchor.y,
                                    self.build_dir,
                                    false,
                                );
                            }
                        }
                        Tool::Slab => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.try_place_slab(cx, cy, false);
                                self.last_drag_cell = Some((cx, cy));
                            }
                        }
                        Tool::Demolish => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.perform_demolish(cx, cy, false);
                                self.last_drag_cell = Some((cx, cy));
                            }
                        }
                    }
                }
            }
        } else if input.left_down && !self.left_consumed_by_ui {
            if let Some((mx, my)) = input.mouse_pos {
                if (mx - self.left_press_origin.0).hypot(my - self.left_press_origin.1) > 7.5 {
                    self.left_dragged = true;
                }
            }
            if self.tool == Tool::Inspect {
                if self.laser_lock_cell.is_some() {
                    // Barrido fluido del Láser Extractor: si el cursor pasa sobre otro nodo cosechable, cambia de objetivo sin mover la cámara
                    if let Some((hx, hy)) = self.hover_cell {
                        if self.laser_lock_cell != Some((hx, hy))
                            && self.world.laser_target_at(hx, hy).is_some()
                        {
                            self.laser_lock_cell = Some((hx, hy));
                            self.laser_timer = 0.0;
                        }
                    }
                } else if let Some((mx, my)) = input.mouse_pos {
                    let (wx_delta, wy_delta) = self.cam.screen_delta_to_world(
                        -(mx - self.left_pan_last.0),
                        -(my - self.left_pan_last.1),
                    );
                    if wx_delta.abs() > 0.01 || wy_delta.abs() > 0.01 {
                        self.cam.x += wx_delta;
                        self.cam.y += wy_delta;
                        if dt > 0.001 {
                            let inst_vx = wx_delta / dt;
                            let inst_vy = wy_delta / dt;
                            self.cam_vx = self.cam_vx * 0.45 + inst_vx * 0.55;
                            self.cam_vy = self.cam_vy * 0.45 + inst_vy * 0.55;
                        }
                        self.cam_follow = false;
                        actively_panning = true;
                    }
                    self.left_pan_last = (mx, my);
                }
            } else if let Some((cx, cy)) = self.hover_cell {
                match self.tool {
                    Tool::Build(BuildKind::Belt) => self.handle_belt_drag(cx, cy),
                    Tool::Slab => {
                        if self.last_drag_cell != Some((cx, cy)) {
                            self.try_place_slab(cx, cy, true);
                            self.last_drag_cell = Some((cx, cy));
                        }
                    }
                    Tool::Demolish => {
                        if self.last_drag_cell != Some((cx, cy)) {
                            self.perform_demolish(cx, cy, true);
                            self.last_drag_cell = Some((cx, cy));
                        }
                    }
                    _ => {}
                }
            }
        } else if !input.left_down {
            let was_laser = self.laser_lock_cell.take().is_some();
            if self.was_left_down && !self.left_consumed_by_ui && !self.left_dragged && !was_laser {
                if self.tool == Tool::Inspect {
                    if let Some((cx, cy)) = self.hover_cell {
                        self.select_at_cell(cx, cy);
                    }
                } else if self.tool == Tool::Build(BuildKind::Belt) {
                    if let Some((cx, cy)) = self.hover_cell {
                        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
                            self.select_at_cell(cx, cy);
                        } else if let Some(eid) = self.world.entity_at(cx, cy) {
                            if self.world.belts.get(eid).is_none() {
                                self.select_at_cell(cx, cy);
                            }
                        }
                    }
                }
            }
            self.left_consumed_by_ui = false;
            self.last_drag_cell = None;
            self.left_dragged = false;
        }
        self.was_left_down = input.left_down;

        // --- Láser Extractor 3D del Pionero (`[Q]` mantener clic sobre nodo/veta O mantener tecla Láser en cualquier herramienta) ---
        let desired_laser_cell = if input.laser_held {
            self.hover_cell.or_else(|| {
                let pgx = (self.player_x / CELL as f32).floor() as i32;
                let pgy = (self.player_y / CELL as f32).floor() as i32;
                let mut best: Option<(i32, (i32, i32))> = None;
                for dy in -3..=3 {
                    for dx in -3..=3 {
                        let cx = pgx + dx;
                        let cy = pgy + dy;
                        if self.world.laser_target_at(cx, cy).is_some() {
                            let d2 = dx * dx + dy * dy;
                            if best.map_or(true, |(bd2, _)| d2 < bd2) {
                                best = Some((d2, (cx, cy)));
                            }
                        }
                    }
                }
                best.map(|(_, c)| c)
            })
        } else if input.left_down && !self.left_consumed_by_ui && self.tool == Tool::Inspect {
            self.laser_lock_cell
        } else {
            None
        };
        if let Some((lx, ly)) = desired_laser_cell {
            if let Some(target) = self.world.laser_target_at(lx, ly) {
                let tx_px = (lx as f32 + 0.5) * CELL as f32;
                let ty_px = (ly as f32 + 0.5) * CELL as f32;
                let dist_cells = (tx_px - self.player_x).hypot(ty_px - self.player_y) / CELL as f32;
                if dist_cells <= 11.5 {
                    if self.laser_active_cell != Some((lx, ly)) {
                        self.laser_active_cell = Some((lx, ly));
                        self.laser_timer = 0.0;
                    }
                    // Girar al Pionero suavemente hacia el objetivo de corte láser
                    let target_ang = (ty_px - self.player_y).atan2(tx_px - self.player_x);
                    self.player_angle =
                        lerp_angle(self.player_angle, target_ang, (dt * 16.0).min(1.0));
                    let dur = target.laser_time().max(0.15);
                    self.laser_timer += dt;
                    self.laser_progress_norm = (self.laser_timer / dur).clamp(0.0, 1.0);
                    self.laser_active_kind = match target {
                        LaserTarget::Vein(_) => 1,
                        LaserTarget::Prop(PropKind::XenoTree | PropKind::BioShrub) => 2,
                        LaserTarget::Prop(PropKind::MineralBoulder | PropKind::RockOutcrop) => 3,
                        LaserTarget::Prop(PropKind::OrbitalWreck) => 4,
                    };
                    if self.laser_timer >= dur {
                        self.laser_timer = 0.0;
                        if let Some((harvested_kind, loot)) =
                            self.world.harvest_laser_target(lx, ly)
                        {
                            self.vfx.trigger_wrench_fx(tx_px, ty_px, (lx, ly));
                            self.emit_sfx(match harvested_kind {
                                LaserTarget::Prop(PropKind::OrbitalWreck) => 8,
                                _ => 11,
                            });
                            // Elegir ítem principal (o código 99 si dio múltiples tipos como Peñasco / Resto Orbital)
                            let mut distinct = 0u8;
                            let mut primary_item = ItemType::Ore;
                            let mut primary_cnt = 0u32;
                            let mut total_cnt = 0u32;
                            for it in ItemType::ALL {
                                let c = loot.get(it);
                                if c > 0 {
                                    distinct += 1;
                                    total_cnt += c;
                                    if c >= primary_cnt {
                                        primary_cnt = c;
                                        primary_item = it;
                                    }
                                }
                            }
                            let popup_code = if distinct > 1 {
                                99
                            } else {
                                primary_item.index() as u8
                            };
                            let popup_qty = if distinct > 1 { total_cnt } else { primary_cnt };
                            self.trigger_loot_popup(
                                lx as f32 + 0.5,
                                ly as f32 + 0.5,
                                popup_code,
                                popup_qty,
                            );
                            if distinct > 1 {
                                let mut parts = Vec::new();
                                for it in ItemType::ALL {
                                    let c = loot.get(it);
                                    if c > 0 {
                                        parts.push(format!("+{} {}", c, it.short_es()));
                                    }
                                }
                                self.set_status(format!(
                                    "⚡ {} cosechado: {} (en Mochila [I])",
                                    harvested_kind.label_es(),
                                    parts.join(" · ")
                                ));
                            } else {
                                self.set_status(format!(
                                    "⚡ +{} {} extraído a Mochila (total: {})",
                                    primary_cnt,
                                    primary_item.short_es(),
                                    self.world.backpack.get(primary_item)
                                ));
                            }
                            // Si era un prop finito, ya se limpió; soltar `laser_active_cell` hasta apuntar a otro
                            if matches!(harvested_kind, LaserTarget::Prop(_)) {
                                self.laser_active_cell = None;
                                self.laser_progress_norm = 0.0;
                            }
                        }
                    }
                } else {
                    self.laser_active_cell = None;
                    self.laser_timer = 0.0;
                    self.laser_progress_norm = 0.0;
                    self.laser_active_kind = 5;
                    self.set_status(format!(
                        "Acércate con WASD a '{}' ({:.0} m > 11 m alcance del Láser)",
                        target.label_es(),
                        dist_cells
                    ));
                }
            } else {
                self.laser_active_cell = None;
                self.laser_timer = 0.0;
                self.laser_progress_norm = 0.0;
                self.laser_active_kind = 0;
            }
        } else {
            self.laser_active_cell = None;
            self.laser_timer = 0.0;
            self.laser_progress_norm = 0.0;
            self.laser_active_kind = 0;
        }

        // --- Dirección suave del haz cónico de la linterna (apunta hacia el cursor o hacia el frente) ---
        let (aim_tx, aim_ty, aim_tz) = if let Some((hwx, hwy)) = self.hover_world {
            let dx = hwx - self.player_x;
            let dy = hwy - self.player_y;
            let dist_px = dx.hypot(dy);
            if dist_px > 12.0 {
                let ux = dx / dist_px;
                let uy = dy / dist_px;
                // Si el ingeniero está quieto de noche, gira suavemente el casco hacia donde apunta su linterna
                if self.night_mode && speed_norm <= 0.04 {
                    self.player_angle =
                        lerp_angle(self.player_angle, dy.atan2(dx), (dt * 10.0).min(1.0));
                }
                let dist_cells = (dist_px / CELL as f32).clamp(1.2, 14.0);
                let dz = (-1.04 / dist_cells).clamp(-0.55, -0.11);
                (ux, uy, dz)
            } else {
                (self.player_angle.cos(), self.player_angle.sin(), -0.22)
            }
        } else {
            (self.player_angle.cos(), self.player_angle.sin(), -0.22)
        };
        let aim_len = (aim_tx * aim_tx + aim_ty * aim_ty + aim_tz * aim_tz)
            .sqrt()
            .max(0.001);
        let aim_blend = (1.0 - (-dt * 15.0).exp()).clamp(0.15, 1.0);
        self.flash_aim[0] += (aim_tx / aim_len - self.flash_aim[0]) * aim_blend;
        self.flash_aim[1] += (aim_ty / aim_len - self.flash_aim[1]) * aim_blend;
        self.flash_aim[2] += (aim_tz / aim_len - self.flash_aim[2]) * aim_blend;
        let fl = (self.flash_aim[0] * self.flash_aim[0]
            + self.flash_aim[1] * self.flash_aim[1]
            + self.flash_aim[2] * self.flash_aim[2])
            .sqrt()
            .max(0.001);
        self.flash_aim[0] /= fl;
        self.flash_aim[1] /= fl;
        self.flash_aim[2] /= fl;

        // --- Inercia sedosa de Cámara Libre o seguimiento elástico del ingeniero ---
        if !actively_panning {
            if self.cam_follow {
                let target_cx = self.player_x - (view_w as f32 * 0.5) / self.cam.zoom;
                let target_cy = self.player_y - (view_h as f32 * 0.5) / self.cam.zoom;
                let follow_k = (1.0 - (-dt * 7.5).exp()).clamp(0.0, 1.0);
                self.cam.x += (target_cx - self.cam.x) * follow_k;
                self.cam.y += (target_cy - self.cam.y) * follow_k;
                self.cam_vx = 0.0;
                self.cam_vy = 0.0;
            } else if self.cam_vx.hypot(self.cam_vy) > 1.5 {
                self.cam.x += self.cam_vx * dt;
                self.cam.y += self.cam_vy * dt;
                let damp = (-dt * 8.2).exp();
                self.cam_vx *= damp;
                self.cam_vy *= damp;
                if self.cam_vx.hypot(self.cam_vy) <= 1.5 {
                    self.cam_vx = 0.0;
                    self.cam_vy = 0.0;
                }
            }
        }

        // --- Atajos de cámara, HUD y pausa ---
        if input.center_cam_pressed {
            self.cam_follow = !self.cam_follow;
            self.cam_vx = 0.0;
            self.cam_vy = 0.0;
            if self.cam_follow {
                self.set_status(
                    "Cámara: siguiendo suavemente al ingeniero (arrastra para Cámara Libre)",
                );
            } else {
                self.cam
                    .center_on(self.player_x, self.player_y, view_w as f32, view_h as f32);
                self.set_status("Cámara Libre centrada en el ingeniero");
            }
        }
        if input.reset_zoom_pressed {
            self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
            self.target_zoom = DEFAULT_ZOOM;
            self.set_status("Zoom restablecido (1.68x)");
        }
        if input.cycle_hud_pressed {
            self.hud.cycle();
            self.set_status(format!("HUD cambiado a modo {}", self.hud.mode.label()));
        }
        if input.toggle_pause_pressed {
            self.paused = !self.paused;
            let msg = if self.paused {
                "Simulación en pausa"
            } else {
                "Simulación reanudada"
            };
            self.set_status(msg);
        }
        if input.toggle_flow_overlay_pressed {
            self.flow_overlay = !self.flow_overlay;
            let msg = if self.flow_overlay {
                "Diagnóstico de Flujo activo: Verde = fluido · Rojo = atasco · Ámbar/Verde = puertos E/S"
            } else {
                "Diagnóstico de Flujo oculto"
            };
            self.set_status(msg);
        }
        if input.toggle_night_pressed {
            self.cycle_solar_mode();
        }
        if !self.paused && self.solar_mode == SolarMode::AutoCycle {
            self.solar_phase = (self.solar_phase + dt / SOLAR_CYCLE_SECS).rem_euclid(1.0);
        }
        self.night_mode = self.solar_state().0 > 0.45;

        // --- Guardado / Carga ---
        if input.save_pressed {
            let data = self.world.save_to_string();
            match storage.save(&data) {
                Ok(()) => self.set_status("Mapa guardado ✓"),
                Err(e) => self.set_status(format!("Error al guardar: {}", e)),
            }
        }
        if input.load_pressed {
            match storage
                .load()
                .and_then(|txt| self.world.load_from_str(&txt))
            {
                Ok(()) => {
                    self.reset_metrics();
                    self.set_status("Mapa cargado ✓");
                }
                Err(e) => self.set_status(format!("Error al cargar: {}", e)),
            }
        }

        // --- Simulación determinista a timestep fijo (TICK_DT = 1/20 s) ---
        if !self.paused {
            self.acc += dt;
            while self.acc >= TICK_DT {
                self.silo_snap_buf.clear();
                for (p, id) in self.world.spatial_entries() {
                    if let Some(s) = self.world.silos.get(id) {
                        self.silo_snap_buf.push(((p.x, p.y), s.total()));
                    }
                }

                let plates_before = self.world.total_plates_in_silos();
                self.belt_motion.before_step(&self.world);
                self.world
                    .step_with_belt_transfers(TICK_DT, &mut self.belt_transfers);
                self.belt_motion
                    .after_step_with_transfers(&self.world, &self.belt_transfers);
                self.machine_motion
                    .retain(|id, _| self.world.positions.get(*id).is_some());
                for (_, id) in self.world.spatial_entries() {
                    if (self.world.miners.get(id).is_some()
                        || self.world.smelters.get(id).is_some()
                        || self.world.assemblers.get(id).is_some()
                        || self.world.labs.get(id).is_some())
                        && factory_motion::machine_state(&self.world, id)
                            == factory_motion::MachineState::Ready
                    {
                        *self.machine_motion.entry(id).or_insert(0.0) += TICK_DT;
                    }
                }
                if self.world.hand_craft.completed_seq != self.last_hand_craft_seq {
                    self.last_hand_craft_seq = self.world.hand_craft.completed_seq;
                    if let Some((out_it, out_cnt)) = self.world.hand_craft.last_completed {
                        self.emit_sfx(12);
                        self.trigger_loot_popup(
                            self.player_x / CELL as f32,
                            self.player_y / CELL as f32,
                            out_it.index() as u8,
                            out_cnt as u32,
                        );
                    }
                }
                let now_tripped = self.world.power.any_tripped();
                if now_tripped && !self.prev_any_tripped {
                    self.emit_sfx(9);
                    self.set_status(
                        "⚡ ¡DISYUNTOR SALTADO! Sobrecarga o falta de Carbón — amplía generadores y pulsa [E] para rearmar",
                    );
                }
                self.prev_any_tripped = now_tripped;
                if let Some(unlocked) = self.world.research.last_unlocked.take() {
                    self.emit_sfx(8);
                    self.set_status(format!(
                        "★ Tecnología completada: {} — {}!",
                        unlocked.def().name_es,
                        unlocked.def().effect_es
                    ));
                }
                let plates_after = self.world.total_plates_in_silos();
                if plates_after > plates_before {
                    self.total_plates_produced += (plates_after - plates_before) as u64;
                }
                for i in 0..self.silo_snap_buf.len() {
                    let ((sx, sy), old_cnt) = self.silo_snap_buf[i];
                    if let Some(sid) = self.world.silo_at(sx, sy) {
                        if let Some(s) = self.world.silos.get(sid) {
                            if s.total() > old_cnt {
                                self.vfx.trigger_silo_delivery(sx, sy, CELL as f32);
                            }
                        }
                    }
                }
                self.sim_time += TICK_DT;
                self.acc -= TICK_DT;
                self.record_throughput_sample();
            }

            // Partículas ambientales cálidas (pavesas/humo en hornos 2×2 y chispas mineras) sin reservar Vec
            self.active_smelters_buf.clear();
            self.active_miners_buf.clear();
            for (pos, id) in self.world.spatial_entries() {
                if self.world.smelters.get(id).is_some() {
                    if smelter_visual_active(&self.world, id) {
                        self.active_smelters_buf.push((
                            (pos.x as f32 + 1.0) * CELL as f32,
                            (pos.y as f32 + 1.0) * CELL as f32,
                        ));
                    }
                } else if self.world.miners.get(id).is_some()
                    && factory_motion::machine_state(&self.world, id)
                        == factory_motion::MachineState::Ready
                {
                    self.active_miners_buf.push((
                        (pos.x as f32 + 0.5) * CELL as f32,
                        (pos.y as f32 + 0.5) * CELL as f32,
                    ));
                }
            }
            self.vfx
                .emit_machine_ambient(dt, &self.active_smelters_buf, &self.active_miners_buf);
        }

        self.vfx.update(dt);
    }

    fn record_throughput_sample(&mut self) {
        self.plate_history
            .push_back((self.sim_time, self.total_plates_produced));
        let window_secs = 12.0;
        while let Some(&(t_old, _)) = self.plate_history.front() {
            if self.sim_time - t_old > window_secs && self.plate_history.len() > 2 {
                self.plate_history.pop_front();
            } else {
                break;
            }
        }
        if let (Some(&(t0, c0)), Some(&(t1, c1))) =
            (self.plate_history.front(), self.plate_history.back())
        {
            let elapsed = t1 - t0;
            if elapsed >= 0.5 && c1 >= c0 {
                self.plates_per_min = ((c1 - c0) as f32 / elapsed) * 60.0;
                if !self.goal_reached
                    && elapsed >= 4.0
                    && self.plates_per_min >= PHASE1_GOAL_PLATES_PER_MIN
                {
                    self.goal_reached = true;
                    self.set_status("★ ¡Meta de Fase 1 lograda (30+ placas/min sostenidas)! ★");
                }
            }
        }
    }

    fn compute_ghost(&self) -> Option<GhostSpec> {
        match self.tool {
            Tool::Inspect => None,
            Tool::Build(kind) => {
                let anchor = self.placement_anchor(kind.footprint())?;
                let valid = self
                    .world
                    .can_build(kind, anchor.x, anchor.y, self.build_dir, self.build_mode)
                    .is_ok();
                Some(GhostSpec::Build {
                    kind,
                    anchor,
                    dir: self.build_dir,
                    valid,
                })
            }
            Tool::Slab => {
                let (cx, cy) = self.hover_cell?;
                let pos = Position { x: cx, y: cy };
                let already_paved = self.world.has_slab(cx, cy);
                let valid = self.world.can_place_slab(cx, cy, self.build_mode).is_ok();
                Some(GhostSpec::Slab {
                    anchor: pos,
                    valid,
                    already_paved,
                })
            }
            Tool::Demolish => {
                let (cx, cy) = self.hover_cell?;
                if let Some(id) = self.world.entity_at(cx, cy) {
                    let anchor = self
                        .world
                        .positions
                        .get(id)
                        .copied()
                        .unwrap_or(Position { x: cx, y: cy });
                    let fp = self.world.footprint_of(id);
                    Some(GhostSpec::Demolish {
                        anchor,
                        fp,
                        has_target: true,
                    })
                } else {
                    Some(GhostSpec::Demolish {
                        anchor: Position { x: cx, y: cy },
                        fp: Footprint::ONE,
                        has_target: self.world.has_slab(cx, cy),
                    })
                }
            }
        }
    }

    /// Renderiza el mundo completo + previsualización *ghost* + personaje + HUD + hotbar.
    pub fn render(
        &mut self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        sprites: &Sprites,
        palette: &Palette,
    ) {
        let key = (
            self.cam.x.to_bits(),
            self.cam.y.to_bits(),
            self.cam.zoom.to_bits(),
            self.world.resources.len(),
            width,
            height,
        );
        let need_len = width * height;
        if self.bg_cache_key != Some(key) || self.bg_cache.len() != need_len {
            self.bg_cache.resize(need_len, palette.bg);
            self.bg_cache.fill(palette.bg);
            draw::draw_ground(
                &mut self.bg_cache,
                &self.world,
                sprites,
                &self.cam,
                width,
                height,
            );
            draw::draw_resources(
                &mut self.bg_cache,
                &self.world,
                sprites,
                &self.cam,
                width,
                height,
            );
            draw::draw_grid_lines(&mut self.bg_cache, &self.cam, width, height);
            self.bg_cache_key = Some(key);
        }
        buffer[..need_len].copy_from_slice(&self.bg_cache);

        if self.tool == Tool::Inspect {
            draw::draw_hover_reticle(
                buffer,
                &self.world,
                &self.cam,
                self.hover_cell,
                width,
                height,
            );
        }

        draw::draw_world(
            buffer,
            &self.world,
            sprites,
            &self.cam,
            &self.vfx,
            self.sim_time,
            width,
            height,
        );

        if let Some(ghost) = self.compute_ghost() {
            draw::draw_ghost(
                buffer,
                sprites,
                &self.cam,
                ghost,
                self.sim_time,
                width,
                height,
            );
        }

        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);
        let pose = EngineerPose {
            x: self.player_x,
            y: self.player_y,
            angle: self.player_angle,
            walk_phase: self.walk_phase,
            speed_norm,
            sim_time: self.sim_time,
        };
        draw::draw_player(buffer, sprites, pose, &self.cam, width, height);
        draw::draw_vfx(buffer, &self.vfx, &self.cam, width, height);

        let hover_info = self.compute_hover_label();

        if self.canvas_hotbar_enabled {
            let stats = self.build_hud_stats(hover_info);
            hud::draw_hud(buffer, width, height, &self.hud, &stats, sprites);
            if let Some(ui) = self.compute_machine_ui() {
                hud::draw_machine_ui(buffer, width, height, &ui);
            }
        }
    }

    fn build_hud_stats(&self, hover_info: String) -> HudStats {
        let pgx = (self.player_x / CELL as f32).floor() as i32;
        let pgy = (self.player_y / CELL as f32).floor() as i32;
        let (power_line, power_tripped) = self.power_hud_line();
        HudStats {
            fps: self.fps,
            entities: self.world.entities.alive,
            plates_in_silos: self.world.total_plates_in_silos(),
            copper_in_silos: self.world.total_item_in_silos(ItemType::CopperPlate),
            circuits_in_silos: self.world.total_item_in_silos(ItemType::Circuit),
            coal_in_silos: self.world.total_item_in_silos(ItemType::Coal),
            plates_per_min: self.plates_per_min,
            ore_in_silos: self.world.total_ore_in_silos(),
            bag_plates: self.world.backpack.get(ItemType::Plate),
            bag_copper: self.world.backpack.get(ItemType::CopperPlate),
            bag_circuits: self.world.backpack.get(ItemType::Circuit),
            bag_coal: self.world.backpack.get(ItemType::Coal),
            avail_plates: self.world.available_for_build(ItemType::Plate),
            avail_copper: self.world.available_for_build(ItemType::CopperPlate),
            logistic_net: self.world.logistic_network_unlocked,
            lab_unlocked: self.world.research.is_unlocked(TechId::ModularLabs),
            planet_seed: self.world.planet_seed,
            explored_chunks: self.world.explored_chunk_count() as u32,
            on_slab: self.world.has_slab(pgx, pgy),
            power_line,
            power_tripped,
            research_line: self.research_hud_line(),
            goal_reached: self.goal_reached,
            tool: self.tool,
            build_dir: self.build_dir,
            build_mode: self.build_mode,
            zoom: self.cam.zoom,
            hover_info,
            paused: self.paused,
            solar_label: self.compute_solar_label(),
            status: self.status.clone(),
        }
    }

    /// Etiqueta compacta del reloj solar para el HUD de escritorio y depuración.
    pub fn compute_solar_label(&self) -> String {
        let (_, _, hours, _) = self.solar_state();
        let hh = (hours.floor() as u32) % 24;
        let mm = ((hours.fract() * 60.0).floor() as u32) % 60;
        match self.solar_mode {
            SolarMode::AutoCycle => format!("SOL {:02}:{:02} AUTO [L]", hh, mm),
            SolarMode::FixedDay => "DIA FIJO [L]".to_string(),
            SolarMode::FixedNight => "NOCHE FIJA [L]".to_string(),
        }
    }

    /// Dibuja únicamente el HUD vectorial sobre un buffer transparente `0x00000000`
    /// para superposición acelerada por GPU en el cliente nativo OpenGL 3.3 Core.
    pub fn render_hud_only(
        &self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        sprites: &Sprites,
    ) {
        let stats = self.build_hud_stats(self.compute_hover_label());
        hud::draw_hud(buffer, width, height, &self.hud, &stats, sprites);
        if self.hud.mode != HudMode::Minimal {
            let mut mm = [0u8; MINIMAP_W * MINIMAP_H];
            self.pack_minimap(&mut mm);
            let (mm_x0, mm_y0) = self.minimap_origin();
            let step_f = MINIMAP_CELL_STEP as f32;
            let p_col = ((self.player_x / CELL as f32) - mm_x0 as f32) / step_f;
            let p_row = ((self.player_y / CELL as f32) - mm_y0 as f32) / step_f;
            let c_col = (((self.cam.x + width as f32 * 0.5 / self.cam.zoom.max(0.1))
                / CELL as f32)
                - mm_x0 as f32)
                / step_f;
            let c_row = (((self.cam.y + height as f32 * 0.5 / self.cam.zoom.max(0.1))
                / CELL as f32)
                - mm_y0 as f32)
                / step_f;
            hud::draw_minimap_overlay(
                buffer, width, height, &mm, MINIMAP_W, MINIMAP_H, p_col, p_row, c_col, c_row,
            );
        }
        if let Some(ui) = self.compute_machine_ui() {
            hud::draw_machine_ui(buffer, width, height, &ui);
        }
    }

    /// Genera la etiqueta diagnóstica contextual de la celda bajo el cursor (1:1 en CPU, OpenGL 3.3 y WebGL2).
    pub fn compute_hover_label(&self) -> String {
        match self.hover_cell {
            Some((cx, cy)) => {
                // 1) Cápsula de evacuación estrellada `EV-07` al Oeste (`(-4..-1, 8..11)`)
                if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
                    return "EV-07 · Baliza SOS activa · Desviada del rumbo · Escala producción para triangular a la tripulación".to_string();
                }

                let detail = if let Some(mid) = self.world.miner_at(cx, cy) {
                    if let Some(m) = self.world.miners.get(mid) {
                        let vein_opt = self.world.resource_at(cx, cy);
                        let has_vein = !self.world.require_veins || vein_opt.is_some();
                        if has_vein {
                            let pct = ((m.timer / m.interval.max(0.01)) * 100.0).clamp(0.0, 100.0);
                            let rate = 60.0 / m.interval.max(0.05);
                            let ore_name = vein_opt.unwrap_or(m.output).short_es();
                            Some(format!(
                                "Minero {} · {} {:.0}/min ({:.0}%)",
                                dir_es(m.dir),
                                ore_name,
                                rate,
                                pct
                            ))
                        } else {
                            Some(format!("Minero {} · SIN VETA (inactivo)", dir_es(m.dir)))
                        }
                    } else {
                        Some("Minero".to_string())
                    }
                } else if let Some(smid) = self.world.smelter_at(cx, cy) {
                    if let Some(sm) = self.world.smelters.get(smid) {
                        let rate = 60.0 / sm.craft_time.max(0.05);
                        let prod = sm.current_output_item().short_es();
                        if sm.timer > 0.001 {
                            let pct =
                                ((sm.timer / sm.craft_time.max(0.01)) * 100.0).clamp(0.0, 100.0);
                            Some(format!(
                                "Fundición 2×2 {} [{}] · {} {:.0}% · Mena:{} Sal:{} ({:.0}/min)",
                                dir_es(sm.dir),
                                sm.mode.label_es(),
                                prod,
                                pct,
                                sm.input_ore,
                                sm.output_plates,
                                rate
                            ))
                        } else {
                            Some(format!(
                                "Fundición 2×2 {} [{}] · Espera · Mena:{} Sal:{} ({:.0}/min)",
                                dir_es(sm.dir),
                                sm.mode.label_es(),
                                sm.input_ore,
                                sm.output_plates,
                                rate
                            ))
                        }
                    } else {
                        Some("Fundición 2×2".to_string())
                    }
                } else if let Some(aid) = self.world.assembler_at(cx, cy) {
                    if let Some(asm) = self.world.assemblers.get(aid) {
                        let def = asm.recipe.def();
                        let pct =
                            ((asm.timer / def.craft_time.max(0.01)) * 100.0).clamp(0.0, 100.0);
                        Some(format!(
                            "Ensambladora Mk.{} {} · {} ({:.0}%) · Sal: {}/6 [Clic Izq / F]",
                            asm.tier,
                            dir_es(asm.dir),
                            def.name_es,
                            pct,
                            asm.out_count
                        ))
                    } else {
                        Some("Ensambladora CNC".to_string())
                    }
                } else if let Some(lid) = self.world.lab_at(cx, cy) {
                    if let Some(lab) = self.world.labs.get(lid) {
                        Some(format!(
                            "Laboratorio 2x2 · Módulos: {}/{} [Clic Izq / T]",
                            lab.modules, LAB_MAX_MODULES
                        ))
                    } else {
                        Some("Laboratorio 2x2".to_string())
                    }
                } else if self.world.power_pole_at(cx, cy).is_some() {
                    if let Some(net) = self.world.power_network_info_at_cell(cx, cy) {
                        if net.tripped {
                            Some(format!(
                                "Poste Eléctrico · ¡DISYUNTOR SALTADO! ({:.1}/{:.1} MW) [E]",
                                net.demand_mw, net.capacity_mw
                            ))
                        } else {
                            Some(format!(
                                "Poste Eléctrico · Red {:.1}/{:.1} MW · Zona 7×7",
                                net.demand_mw, net.capacity_mw
                            ))
                        }
                    } else {
                        Some("Poste Eléctrico 3D · Zona 7×7".to_string())
                    }
                } else if let Some(gid) = self.world.coal_generator_at(cx, cy) {
                    if let Some(cg) = self.world.coal_generators.get(gid) {
                        Some(format!(
                            "Generador Térmico 2x2 · Carbón: {}/{} (+{:.0} MW) [Clic Izq]",
                            cg.coal, COAL_GEN_MAX_COAL, COAL_GEN_OUTPUT_MW
                        ))
                    } else {
                        Some("Generador Térmico 2x2".to_string())
                    }
                } else if let Some(spid) = self.world.splitter_at(cx, cy) {
                    if let Some(sp) = self.world.splitters.get(spid) {
                        let buf_txt = sp.buffer.map(|it| it.short_es()).unwrap_or("Libre");
                        let flt_txt = match sp.filter_left {
                            None => "1:1:1".to_string(),
                            Some(it) => format!("Izq:{}", it.short_es()),
                        };
                        Some(format!(
                            "Splitter {} · {} · Buffer: {} [Clic Izq]",
                            dir_es(sp.dir),
                            flt_txt,
                            buf_txt
                        ))
                    } else {
                        Some("Splitter".to_string())
                    }
                } else if let Some(uid) = self.world.underground_at(cx, cy) {
                    if let Some(ug) = self.world.undergrounds.get(uid) {
                        let mode_t = if ug.is_exit {
                            "Salida ↑"
                        } else {
                            "Entrada ↓"
                        };
                        Some(format!(
                            "Subterránea {} ({}) · Clic Izq para configurar",
                            dir_es(ug.dir),
                            mode_t
                        ))
                    } else {
                        Some("Cinta Subterránea".to_string())
                    }
                } else if let Some(iid) = self.world.inserter_at(cx, cy) {
                    if let Some(ins) = self.world.inserters.get(iid) {
                        let flt = ins.filter.map(|it| it.short_es()).unwrap_or("Todo");
                        Some(format!(
                            "Brazo 3D {} · Filtro: {} [Clic Izq / F]",
                            dir_es(ins.dir),
                            flt
                        ))
                    } else {
                        Some("Brazo Insertador".to_string())
                    }
                } else if let Some(bid) = self.world.belt_at(cx, cy) {
                    if let Some(b) = self.world.belts.get(bid) {
                        let item_txt = match b.item {
                            Some(it) => {
                                format!(
                                    "{} {:.0}%",
                                    it.short_es(),
                                    (b.progress * 100.0).clamp(0.0, 100.0)
                                )
                            }
                            None => "Libre".to_string(),
                        };
                        Some(format!("Cinta {} · {}", dir_es(b.dir), item_txt))
                    } else {
                        Some("Cinta".to_string())
                    }
                } else if let Some(sid) = self.world.silo_at(cx, cy) {
                    if let Some(s) = self.world.silos.get(sid) {
                        Some(format!(
                            "Silo · Fe:{} Cu:{} Mod:{} [G recoger]",
                            s.plate_count,
                            s.count_of(ItemType::CopperPlate),
                            s.count_of(ItemType::Circuit)
                        ))
                    } else {
                        Some("Silo".to_string())
                    }
                } else {
                    None
                };

                let vein = self.world.resource_at(cx, cy).map(|v| match v {
                    ItemType::CopperOre => "Veta de Malaquita/Cobre [Cu]",
                    ItemType::Coal => "Veta de Carbón Antracita [Carb]",
                    _ => "Veta de Hierro [Fe]",
                });
                let prop_desc = self.world.prop_at_cell(cx, cy).map(|p| match p.kind {
                    PropKind::XenoTree => "Xeno-Árbol · Láser [Q/V]: +4 Xeno-Madera",
                    PropKind::BioShrub => "Matorral Alienígena · Láser [Q/V]: +2 Xeno-Madera",
                    PropKind::RockOutcrop => "Afloramiento · Láser [Q/V]: +1 Mena Fe",
                    PropKind::MineralBoulder => {
                        "Peñasco Rico · Láser [Q/V]: +3 Mena Fe, +2 Mena Cu, +2 Carbón"
                    }
                    PropKind::OrbitalWreck => {
                        "Resto Orbital EV · Láser [Q/V]: +Placas, +Engranajes y +Bobinas"
                    }
                });
                let surface_tag = if self.world.has_slab(cx, cy) {
                    "Losa FICSIT (+35%)"
                } else {
                    self.world.biome_at(cx, cy).label_es()
                };
                let base = match (detail, vein, prop_desc) {
                    (Some(b), _, _) => format!("({}, {}) · {}", cx, cy, b),
                    (None, Some(v), _) => {
                        format!(
                            "({}, {}) · {} · Quedan {} · Láser o extractor",
                            cx,
                            cy,
                            v,
                            self.world.vein_remaining(cx, cy)
                        )
                    }
                    (None, None, Some(pr)) => format!("({}, {}) · {}", cx, cy, pr),
                    (None, None, None) => format!("({}, {}) · {}", cx, cy, surface_tag),
                };

                if let Tool::Build(kind) = self.tool {
                    if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                        if let Err(err) = self.world.can_build(
                            kind,
                            anchor.x,
                            anchor.y,
                            self.build_dir,
                            self.build_mode,
                        ) {
                            let src_lbl = if self.world.logistic_network_unlocked {
                                "Red"
                            } else {
                                "Mochila"
                            };
                            let hint = match err {
                                PlaceError::Occupied(_) => "ocupado".to_string(),
                                PlaceError::BlockedByProp(_) => "usar Láser [Q]".to_string(),
                                PlaceError::MissingResourceVein => "requiere veta".to_string(),
                                PlaceError::CannotPaveVein => "veta activa".to_string(),
                                PlaceError::ReservedByPod => "zona EV-07".to_string(),
                                PlaceError::TechLocked(tech) => {
                                    format!("bloqueado [T: {}]", tech.def().short_es)
                                }
                                PlaceError::InsufficientPlates { needed, available } => {
                                    format!("{} Fe {}/{} [G]", src_lbl, available, needed)
                                }
                                PlaceError::InsufficientResource {
                                    item,
                                    needed,
                                    available,
                                } => format!(
                                    "{} {} {}/{} [G]",
                                    src_lbl,
                                    item.short_es(),
                                    available,
                                    needed
                                ),
                            };
                            format!("{} · {}", base, hint)
                        } else if self.build_mode == BuildMode::Cost {
                            format!("{} · listo (-{})", base, kind.cost_badge_es())
                        } else {
                            format!("{} · listo", base)
                        }
                    } else {
                        base
                    }
                } else {
                    base
                }
            }
            None => String::new(),
        }
    }

    /// Empaqueta toda la escena visible y telemetría en un stream contiguo `f32` sin reservas de heap
    /// para el pipeline WebGL2 con shaders 2.5D PBR (`< 0.05 ms` por fotograma).
    pub fn pack_gpu_scene(&self, out: &mut Vec<f32>) {
        out.clear();
        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);
        let tool_idx = match self.tool {
            Tool::Inspect => 0.0,
            Tool::Build(BuildKind::Belt) => 1.0,
            Tool::Build(BuildKind::Underground) => 2.0,
            Tool::Build(BuildKind::Inserter) => 3.0,
            Tool::Build(BuildKind::Splitter) => 4.0,
            Tool::Build(BuildKind::Miner) => 5.0,
            Tool::Build(BuildKind::Smelter) => 6.0,
            Tool::Build(BuildKind::Assembler) => 7.0,
            Tool::Build(BuildKind::Silo) => 8.0,
            Tool::Build(BuildKind::Lab) => 9.0,
            Tool::Build(BuildKind::PowerPole) => 10.0,
            Tool::Build(BuildKind::CoalGenerator) => 11.0,
            Tool::Build(BuildKind::Depot) => 14.0,
            Tool::Slab => 12.0,
            Tool::Demolish => 13.0,
        };
        let build_dir_f = self.build_dir.quarter_turns_from_east() as f32;
        let hud_mode_f = match self.hud.mode {
            HudMode::Maximal => 0.0,
            HudMode::Immersive => 1.0,
            HudMode::Minimal => 2.0,
        };
        let (hx, hy) = match self.hover_cell {
            Some((cx, cy)) => (cx as f32, cy as f32),
            None => (-999.0, -999.0),
        };
        let (g_state, g_x, g_y, g_kind, g_dir) = match self.compute_ghost() {
            None => (0.0, 0.0, 0.0, 0.0, 0.0),
            Some(GhostSpec::Build {
                kind,
                anchor,
                dir,
                valid,
            }) => {
                let k = match kind {
                    BuildKind::Belt | BuildKind::Underground => 0.0,
                    BuildKind::Miner => 1.0,
                    BuildKind::Smelter
                    | BuildKind::Assembler
                    | BuildKind::Lab
                    | BuildKind::CoalGenerator
                    | BuildKind::Depot => 2.0,
                    BuildKind::Splitter | BuildKind::Inserter => 3.0,
                    BuildKind::Silo | BuildKind::PowerPole => 4.0,
                };
                (
                    if valid { 1.0 } else { 2.0 },
                    anchor.x as f32,
                    anchor.y as f32,
                    k,
                    dir.quarter_turns_from_east() as f32,
                )
            }
            Some(GhostSpec::Slab { anchor, valid, .. }) => (
                if valid { 1.0 } else { 2.0 },
                anchor.x as f32,
                anchor.y as f32,
                0.0,
                0.0,
            ),
            Some(GhostSpec::Demolish {
                anchor,
                fp,
                has_target,
            }) => (
                if has_target { 3.0 } else { 4.0 },
                anchor.x as f32,
                anchor.y as f32,
                if fp.w >= 2 { 6.0 } else { 5.0 },
                0.0,
            ),
        };

        // Reservar preámbulo fijo de 46 floats (`0..46`)
        out.resize(46, 0.0);
        out[0] = self.cam.x;
        out[1] = self.cam.y;
        out[2] = self.cam.zoom;
        out[3] = 30.0; // ancho de plataforma industrial
        out[4] = 20.0; // alto de plataforma industrial
        out[5] = CELL as f32;
        out[6] = self.sim_time;
        out[7] = if self.paused { 1.0 } else { 0.0 };
        out[8] = self.player_x;
        out[9] = self.player_y;
        out[10] = self.player_vx;
        out[11] = self.player_vy;
        out[12] = self.player_angle;
        out[13] = self.walk_phase;
        out[14] = speed_norm;
        out[15] = tool_idx;
        out[16] = build_dir_f;
        out[17] = if self.build_mode == BuildMode::Cost {
            1.0
        } else {
            0.0
        };
        out[18] = if self.goal_reached { 1.0 } else { 0.0 };
        out[19] = self.world.total_plates_in_silos() as f32;
        out[20] = self.plates_per_min;
        out[21] = PHASE1_GOAL_PLATES_PER_MIN;
        out[22] = hud_mode_f;
        out[23] = if self.cam_follow { 1.0 } else { 0.0 };
        out[24] = hx;
        out[25] = hy;
        out[26] = g_state;
        out[27] = g_x;
        out[28] = g_y;
        out[29] = g_kind;
        out[30] = g_dir;
        out[31] = self.world.entities.alive as f32;

        if let Some(beam) = self.vfx.beam {
            let t = (beam.age / beam.duration).clamp(0.0, 1.0);
            let is_demolish = if ((beam.color >> 16) & 0xFF) > 200 {
                1.0
            } else {
                0.0
            };
            out[39] = 1.0;
            out[40] = beam.x0;
            out[41] = beam.y0;
            out[42] = beam.x1;
            out[43] = beam.y1;
            out[44] = t;
            out[45] = is_demolish;
        }

        // 1) Vetas de mineral (`4` floats por veta: gx, gy, res_kind, rot_quarters)
        let mut vein_count = 0u32;
        for (&(gx, gy), &rk) in &self.world.resources {
            let rk_id = rk.index() as f32;
            let h =
                ((gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663)) & 3;
            out.extend_from_slice(&[gx as f32, gy as f32, rk_id, h as f32]);
            vein_count += 1;
        }

        // 2) Cintas transportadoras (`6` floats: gx, gy, shape_id, rot_quarters, pop_scale, 0.0)
        let mut belt_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            let Some(b) = self.world.belts.get(id) else {
                continue;
            };
            let (shape, _) = infer_belt_shape(&self.world, pos, b.dir);
            let shape_id = match shape {
                BeltShape::Straight => 0.0,
                BeltShape::CornerFromNorth => 1.0,
                BeltShape::CornerFromSouth => 2.0,
            };
            let rot = b.dir.quarter_turns_from_east() as f32;
            let scale = self.vfx.building_scale(pos.x, pos.y);
            out.extend_from_slice(&[pos.x as f32, pos.y as f32, shape_id, rot, scale, 0.0]);
            belt_count += 1;
        }

        // 3) Máquinas (`8` floats: gx, gy, cells_w, kind_id, rot_quarters, pop_scale, active, state_val)
        let mut machine_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            if self.world.belts.get(id).is_some() {
                continue;
            }
            let scale = self.vfx.building_scale(pos.x, pos.y);
            if let Some(m) = self.world.miners.get(id) {
                let has_vein =
                    !self.world.require_veins || self.world.resource_at(pos.x, pos.y).is_some();
                let ratio = if m.interval > 0.01 {
                    (m.timer / m.interval).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    0.0, // Miner
                    m.dir.quarter_turns_from_east() as f32,
                    scale,
                    if has_vein { 1.0 } else { 0.0 },
                    ratio,
                ]);
                machine_count += 1;
            } else if let Some(sm) = self.world.smelters.get(id) {
                let active = sm.input_ore > 0 || sm.output_plates > 0;
                let ratio = if sm.craft_time > 0.01 {
                    (sm.timer / sm.craft_time).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    2.0,
                    1.0, // Smelter 2×2
                    sm.dir.quarter_turns_from_east() as f32,
                    scale,
                    if active { 1.0 } else { 0.0 },
                    ratio,
                ]);
                machine_count += 1;
            } else if let Some(sp) = self.world.splitters.get(id) {
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    2.0, // Splitter
                    sp.dir.quarter_turns_from_east() as f32,
                    scale,
                    if sp.buffer.is_some() { 1.0 } else { 0.0 },
                    (sp.rr_index & 1) as f32,
                ]);
                machine_count += 1;
            } else if let Some(silo) = self.world.silos.get(id) {
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    3.0, // Silo
                    0.0,
                    scale,
                    if silo.plate_count > 0 { 1.0 } else { 0.0 },
                    silo.plate_count as f32,
                ]);
                machine_count += 1;
            }
        }

        // Cápsula de Evacuación Estrellada (`EV-07`) al Oeste de la plataforma (`kind_id = 4.0`, `cells_w = 2.0`)
        out.extend_from_slice(&[
            (ESCAPE_POD_WORLD_X / CELL as f32) - 1.0,
            (ESCAPE_POD_WORLD_Y / CELL as f32) - 1.0,
            2.0,
            4.0, // EscapePod EV-07
            0.0,
            1.0,
            1.0,
            0.0,
        ]);
        machine_count += 1;

        // 4) Ítems sobre cintas siguiendo curvas polares suaves (`4` floats: wx, wy, item_kind, progress)
        let mut item_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            let Some(b) = self.world.belts.get(id) else {
                continue;
            };
            let Some((ik, in_side, progress)) =
                self.belt_motion
                    .sample(&self.world, id, pos, self.acc / TICK_DT, self.paused)
            else {
                continue;
            };
            let (wx, wy) = belt_item_world_center(pos, in_side, b.dir, progress);
            let kind_f = ik.index() as f32;
            out.extend_from_slice(&[wx, wy, kind_f, progress]);
            item_count += 1;
        }

        // 5) Partículas VFX (`7` floats: wx, wy, vx, vy, age_norm, size, kind_id)
        let mut particle_count = 0u32;
        for p in &self.vfx.particles {
            let t = (p.age / p.lifetime.max(0.01)).clamp(0.0, 1.0);
            let k_id = match p.kind {
                ParticleKind::Dust => 0.0,
                ParticleKind::Spark => 1.0,
                ParticleKind::Ember => 2.0,
                ParticleKind::Smoke => 3.0,
            };
            out.extend_from_slice(&[p.x, p.y, p.vx, p.vy, t, p.size, k_id]);
            particle_count += 1;
        }

        // 6) Pulsos de entrega en Silos (`3` floats: wx, wy, t_norm)
        let mut pulse_count = 0u32;
        for (&(gx, gy), &t) in &self.vfx.silo_pulses {
            let wx = (gx as f32 + 0.5) * CELL as f32;
            let wy = (gy as f32 + 0.5) * CELL as f32;
            out.extend_from_slice(&[wx, wy, t.clamp(0.0, 1.0)]);
            pulse_count += 1;
        }

        // 7) Etiquetas flotantes `+1` (`3` floats: wx, wy, t_norm)
        let mut tag_count = 0u32;
        for tag in &self.vfx.floating_tags {
            if !tag.plus_one {
                continue;
            }
            let t = (tag.age / tag.duration.max(0.01)).clamp(0.0, 1.0);
            out.extend_from_slice(&[tag.wx, tag.wy, t]);
            tag_count += 1;
        }

        out[32] = vein_count as f32;
        out[33] = belt_count as f32;
        out[34] = machine_count as f32;
        out[35] = item_count as f32;
        out[36] = particle_count as f32;
        out[37] = pulse_count as f32;
        out[38] = tag_count as f32;
    }

    /// Empaqueta la escena 3D completa basada en mallas poligonales hard-surface (`MeshLibrary`)
    /// en un único buffer plano `Vec<f32>` sin reservas dinámicas por fotograma, compartido 1:1
    /// entre el ejecutable nativo OpenGL 3.3 Core (`gpu_gl.rs`) y WebGL2 (`autofact-web`).
    pub fn pack_3d_scene(&mut self, shadow_map_res: f32, out: &mut Vec<f32>) {
        use std::f32::consts::{FRAC_PI_2, TAU};

        out.clear();
        for b in &mut self.mesh_buckets_buf {
            b.clear();
        }

        let (night_f, twilight_f, solar_hours, orbital_sun) = self.solar_state();
        self.night_mode = night_f > 0.45;
        let mats = self.cam.matrices_3d_with_sun(shadow_map_res, orbital_sun);
        let cell_f = CELL as f32;
        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);

        let tool_idx = match self.tool {
            Tool::Inspect => 0.0,
            Tool::Build(BuildKind::Belt) => 1.0,
            Tool::Build(BuildKind::Underground) => 2.0,
            Tool::Build(BuildKind::Inserter) => 3.0,
            Tool::Build(BuildKind::Splitter) => 4.0,
            Tool::Build(BuildKind::Miner) => 5.0,
            Tool::Build(BuildKind::Smelter) => 6.0,
            Tool::Build(BuildKind::Assembler) => 7.0,
            Tool::Build(BuildKind::Silo) => 8.0,
            Tool::Build(BuildKind::Lab) => 9.0,
            Tool::Build(BuildKind::PowerPole) => 10.0,
            Tool::Build(BuildKind::CoalGenerator) => 11.0,
            Tool::Build(BuildKind::Depot) => 14.0,
            Tool::Slab => 12.0,
            Tool::Demolish => 13.0,
        };
        let build_dir_f = self.build_dir.quarter_turns_from_east() as f32;
        let hud_mode_f = match self.hud.mode {
            HudMode::Maximal => 0.0,
            HudMode::Immersive => 1.0,
            HudMode::Minimal => 2.0,
        };

        #[inline]
        fn item_mesh_id(ik: ItemType) -> MeshId {
            match ik {
                ItemType::Ore => MeshId::ItemOre,
                ItemType::Plate => MeshId::ItemIngot,
                ItemType::CopperOre => MeshId::ItemCopperOre,
                ItemType::CopperPlate => MeshId::ItemCopperPlate,
                ItemType::CopperWire => MeshId::ItemWire,
                ItemType::IronGear => MeshId::ItemGear,
                ItemType::Circuit => MeshId::ItemCircuit,
                ItemType::Coal => MeshId::ItemCoal,
                ItemType::Wood => MeshId::ItemWood,
            }
        }

        #[inline]
        fn item_filter_tint(ik: ItemType) -> (f32, f32, f32) {
            match ik {
                ItemType::Ore => (1.00, 0.52, 0.16),
                ItemType::Plate => (0.42, 0.86, 1.00),
                ItemType::CopperOre => (0.18, 0.92, 0.68),
                ItemType::CopperPlate => (0.96, 0.54, 0.28),
                ItemType::CopperWire => (1.00, 0.64, 0.22),
                ItemType::IronGear => (0.72, 0.82, 0.96),
                ItemType::Circuit => (0.20, 0.98, 0.72),
                ItemType::Coal => (0.56, 0.68, 0.84),
                ItemType::Wood => (0.86, 0.58, 0.28),
            }
        }

        /// Frustum Culling 3D exacto en espacio de recorte (`mats.view_proj` column-major)
        /// con margen horizontal de sombra solar (`pad = 5.0` celdas) para evitar popping de sombras.
        #[inline]
        fn aabb_in_frustum(
            vp: &[f32; 16],
            min_x: f32,
            min_y: f32,
            max_x: f32,
            max_y: f32,
            max_z: f32,
        ) -> bool {
            let pad = 5.0f32;
            let xs = [min_x - pad, max_x + pad];
            let ys = [min_y - pad, max_y + pad];
            let zs = [-0.25f32, max_z];
            let mut out_left = 0u8;
            let mut out_right = 0u8;
            let mut out_bottom = 0u8;
            let mut out_top = 0u8;
            let mut out_behind = 0u8;
            for &x in &xs {
                for &y in &ys {
                    for &z in &zs {
                        let cx = vp[0] * x + vp[4] * y + vp[8] * z + vp[12];
                        let cy = vp[1] * x + vp[5] * y + vp[9] * z + vp[13];
                        let cw = vp[3] * x + vp[7] * y + vp[11] * z + vp[15];
                        let lim = cw.abs() * 1.06 + 0.05;
                        if cw <= 0.001 {
                            out_behind += 1;
                        }
                        if cx < -lim {
                            out_left += 1;
                        }
                        if cx > lim {
                            out_right += 1;
                        }
                        if cy < -lim {
                            out_bottom += 1;
                        }
                        if cy > lim {
                            out_top += 1;
                        }
                    }
                }
            }
            out_left < 8 && out_right < 8 && out_bottom < 8 && out_top < 8 && out_behind < 8
        }

        // Rendering must not generate persistent terrain or resource records.
        // Materialization follows the engineer in update(), never camera-only navigation.

        let (mm_x0, mm_y0) = self.minimap_origin();
        let pgx_hdr = (self.player_x / cell_f).floor() as i32;
        let pgy_hdr = (self.player_y / cell_f).floor() as i32;
        let player_on_slab = self.world.has_slab(pgx_hdr, pgy_hdr);

        out.resize(SCENE3D_HEADER_FLOATS, 0.0);
        out[0..16].copy_from_slice(&mats.view_proj);
        out[16..32].copy_from_slice(&mats.sun_view_proj);
        out[32..35].copy_from_slice(&mats.eye_cells);
        out[35..38].copy_from_slice(&mats.sun_dir);
        out[38..41].copy_from_slice(&mats.focus_cells);
        out[41] = self.sim_time;
        out[42] = self.cam.zoom;
        out[43] = self.cam.yaw;
        out[44] = self.cam.pitch;
        out[45] = self.world.total_plates_in_silos() as f32;
        out[46] = self.plates_per_min;
        out[47] = PHASE1_GOAL_PLATES_PER_MIN;
        out[48] = if self.goal_reached { 1.0 } else { 0.0 };
        out[49] = tool_idx;
        out[50] = build_dir_f;
        out[51] = if self.build_mode == BuildMode::Cost {
            1.0
        } else {
            0.0
        };
        out[52] = if self.paused { 1.0 } else { 0.0 };
        out[53] = hud_mode_f;
        out[54] = (if self.cam_follow { 1.0 } else { 0.0 })
            + (if self.flow_overlay { 2.0 } else { 0.0 })
            + (if self.night_mode { 4.0 } else { 0.0 })
            + (self.solar_mode.code() as f32) * 8.0;
        out[55] = self.world.entities.alive as f32;
        out[112] = night_f;
        out[113] = twilight_f;
        out[114] = solar_hours;
        out[115] = (self.sfx_seq as f32) * 16.0 + (self.sfx_kind as f32);

        // Telemetría global de Mochila, I+D y Planeta Abierto (`out[121..=152]`)
        out[121] = self.world.backpack.get(ItemType::Plate) as f32;
        out[122] = self.world.backpack.get(ItemType::CopperPlate) as f32;
        out[123] = self.world.backpack.get(ItemType::CopperWire) as f32;
        out[124] = self.world.backpack.get(ItemType::IronGear) as f32;
        out[125] = self.world.backpack.get(ItemType::Circuit) as f32;
        out[126] = self.world.total_item_in_silos(ItemType::CopperPlate) as f32;
        out[127] = self.world.total_item_in_silos(ItemType::Circuit) as f32;
        out[128] = if self.world.logistic_network_unlocked {
            1.0
        } else {
            0.0
        };
        out[129] = self.world.available_for_build(ItemType::Plate) as f32;
        out[130] = self.world.available_for_build(ItemType::CopperPlate) as f32;
        out[136] = self.world.research.unlocked_mask as f32;
        out[137] =
            self.world
                .research
                .active_tech
                .or_else(|| {
                    self.world.labs.iter().find_map(|(_, l)| {
                        l.project.filter(|&t| self.world.research.can_research(t))
                    })
                })
                .map(|t| t.index() as f32)
                .unwrap_or(-1.0);
        for ti in 0..TechId::COUNT {
            out[138 + ti] = self.world.research.progress[ti] as f32;
        }
        out[142] = self.world.pod_lab.modules as f32;
        out[143] = self.world.backpack.get(ItemType::Coal) as f32;
        out[144] = self.world.total_item_in_silos(ItemType::Coal) as f32;
        out[146] = (self.world.planet_seed & 0xFF_FFFF) as f32;
        out[147] = self.world.explored_chunk_count() as f32;
        out[148] = mm_x0 as f32;
        out[149] = mm_y0 as f32;
        out[150] = MINIMAP_CELL_STEP as f32;
        out[151] = if player_on_slab { 1.0 } else { 0.0 };

        // Telemetría global de Red Eléctrica Industrial 3D (`out[153..=159]`)
        if !self.world.require_power {
            out[156] = 0.0; // Modo Libre sin consumo obligatorio
        } else if let Some(net) = self.world.power.main_network() {
            out[153] = net.capacity_mw;
            out[154] = net.demand_mw;
            out[155] = net.peak_mw;
            out[156] = if net.tripped {
                3.0
            } else if net.capacity_mw <= 0.005 {
                4.0
            } else if net.demand_mw > net.capacity_mw * 0.80 {
                2.0
            } else {
                1.0
            };
        } else {
            out[153] = EV07_REACTOR_MW;
            out[156] = 1.0;
        }

        // Telemetría Fase 3.5: Xeno-Madera, Mena en Mochila, Bodega EV-07, Taller Portátil y Láser (`out[160..=183]`)
        out[160] = self.world.backpack.get(ItemType::Ore) as f32;
        out[161] = self.world.backpack.get(ItemType::CopperOre) as f32;
        out[162] = self.world.backpack.get(ItemType::Wood) as f32;
        out[163] = self.world.total_item_in_silos(ItemType::Wood) as f32;
        out[164] = self.world.total_item_in_silos(ItemType::CopperWire) as f32;
        out[165] = self.world.total_item_in_silos(ItemType::IronGear) as f32;
        out[166] = self.world.total_item_in_silos(ItemType::CopperOre) as f32;
        out[167] = self.world.pod_cargo.total() as f32;
        out[168] = self.world.hand_craft.total_queued() as f32;
        out[169] = self
            .world
            .hand_craft
            .queue
            .first()
            .map(|j| j.recipe.index() as f32)
            .unwrap_or(-1.0);
        out[170] = self.world.hand_craft.active_progress();
        out[171] = self.laser_active_kind as f32;
        out[172] = self.laser_progress_norm;
        out[173] = self.loot_popup_seq as f32;
        out[174] = self.loot_popup_gx;
        out[175] = self.loot_popup_gy;
        out[176] = self.loot_popup_item as f32;
        out[177] = self.loot_popup_count as f32;
        for qi in 0..4 {
            out[179 + qi] = if let Some(job) = self.world.hand_craft.queue.get(qi) {
                (job.recipe.index() as u32 * 1000 + (job.count.min(999) as u32)) as f32
            } else {
                -1.0
            };
        }
        out[183] = if let Some((hx, hy)) = self.hover_cell {
            match self.world.laser_target_at(hx, hy) {
                Some(LaserTarget::Vein(ItemType::Ore)) => 1.0,
                Some(LaserTarget::Vein(ItemType::CopperOre)) => 2.0,
                Some(LaserTarget::Vein(ItemType::Coal)) => 3.0,
                Some(LaserTarget::Vein(_)) => 1.0,
                Some(LaserTarget::Prop(pk)) => (10 + pk as u8) as f32,
                None => 0.0,
            }
        } else {
            0.0
        };

        #[inline]
        #[allow(clippy::too_many_arguments)]
        fn push_inst(
            buckets: &mut [Vec<f32>; MESH_COUNT],
            id: MeshId,
            tx: f32,
            ty: f32,
            tz: f32,
            yaw: f32,
            sx: f32,
            sy: f32,
            sz: f32,
            pitch: f32,
            tr: f32,
            tg: f32,
            tb: f32,
            glow: f32,
        ) {
            buckets[id as usize]
                .extend_from_slice(&[tx, ty, tz, yaw, sx, sy, sz, pitch, tr, tg, tb, glow]);
        }

        #[inline]
        #[allow(clippy::too_many_arguments)]
        fn push_laser_beam(
            buckets: &mut [Vec<f32>; MESH_COUNT],
            a: [f32; 3],
            b: [f32; 3],
            radius: f32,
            tr: f32,
            tg: f32,
            tb: f32,
            alpha: f32,
        ) {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let dz = b[2] - a[2];
            let horiz = dx.hypot(dy);
            let dist3d = (horiz * horiz + dz * dz).sqrt();
            if dist3d < 0.04 {
                return;
            }
            let yaw = dy.atan2(dx);
            let pitch = (-dz).atan2(horiz.max(1e-4));
            push_inst(
                buckets,
                MeshId::LaserBeam,
                a[0],
                a[1],
                a[2],
                yaw,
                dist3d,
                radius,
                radius,
                pitch,
                tr,
                tg,
                tb,
                -alpha.clamp(0.08, 0.98),
            );
        }

        #[inline]
        #[allow(clippy::too_many_arguments)]
        fn push_cable(
            buckets: &mut [Vec<f32>; MESH_COUNT],
            a: [f32; 3],
            b: [f32; 3],
            radius: f32,
            tr: f32,
            tg: f32,
            tb: f32,
            glow: f32,
        ) {
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let dz = b[2] - a[2];
            let horiz = dx.hypot(dy);
            let dist3d = (horiz * horiz + dz * dz).sqrt();
            if dist3d < 0.08 {
                return;
            }
            let yaw = dy.atan2(dx);
            let pitch = (-dz).atan2(horiz.max(1e-4));
            let sag = (0.14 + 0.032 * dist3d).clamp(0.18, 0.56);
            push_inst(
                buckets,
                MeshId::PowerCable,
                a[0],
                a[1],
                a[2],
                yaw,
                dist3d,
                radius,
                sag,
                pitch,
                tr,
                tg,
                tb,
                glow,
            );
        }

        // 1) Torres esquineras de Zona Cero `EV-07` + Chunks Planetarios `32×32` con Frustum Culling jerárquico
        if aabb_in_frustum(&mats.view_proj, -2.0, -1.0, 31.0, 21.0, 2.4) {
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::FoundationPad,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.0,
            );
        }

        let mut visible_chunks = 0u32;
        if self.world.procedural_planet {
            for (&coord, chunk) in &self.world.chunks {
                let wx0 = (coord.cx * CHUNK_SIZE) as f32;
                let wy0 = (coord.cy * CHUNK_SIZE) as f32;
                if !aabb_in_frustum(
                    &mats.view_proj,
                    wx0,
                    wy0,
                    wx0 + CHUNK_SIZE as f32,
                    wy0 + CHUNK_SIZE as f32,
                    1.2,
                ) {
                    continue;
                }
                visible_chunks += 1;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::AlienTerrain,
                    wx0,
                    wy0,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );

                // Emisión O(losas activas) por escaneo hardware de bits `trailing_zeros()`
                if chunk.any_slab() {
                    let base_gx = coord.cx * CHUNK_SIZE;
                    let base_gy = coord.cy * CHUNK_SIZE;
                    for (word_idx, &word) in chunk.slabs.iter().enumerate() {
                        let mut bits = word;
                        while bits != 0 {
                            let bit = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let cell_idx = word_idx * 64 + bit;
                            let lx = (cell_idx & 31) as i32;
                            let ly = (cell_idx >> 5) as i32;
                            let gx = base_gx + lx;
                            let gy = base_gy + ly;
                            if aabb_in_frustum(
                                &mats.view_proj,
                                gx as f32,
                                gy as f32,
                                gx as f32 + 1.0,
                                gy as f32 + 1.0,
                                0.2,
                            ) {
                                push_inst(
                                    &mut self.mesh_buckets_buf,
                                    MeshId::SlabTile,
                                    gx as f32 + 0.5,
                                    gy as f32 + 0.5,
                                    0.0,
                                    0.0,
                                    1.0,
                                    1.0,
                                    1.0,
                                    0.0,
                                    1.0,
                                    1.0,
                                    1.0,
                                    0.0,
                                );
                            }
                        }
                    }
                }

                // Flora xeno-botánica, peñascos minerales y restos orbitales (Fase 3.5)
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for prop in &chunk.props {
                    if chunk.cleared_props.contains(&(prop.lx, prop.ly))
                        || chunk.has_slab(prop.lx as usize, prop.ly as usize)
                    {
                        continue;
                    }
                    let gx = base_gx + prop.lx as i32;
                    let gy = base_gy + prop.ly as i32;
                    if self.world.entity_at(gx, gy).is_some()
                        || self.world.resource_at(gx, gy).is_some()
                        || ((-5..=0).contains(&gx) && (7..=12).contains(&gy))
                    {
                        continue;
                    }
                    let max_h = match prop.kind {
                        PropKind::XenoTree => 1.8,
                        PropKind::OrbitalWreck | PropKind::MineralBoulder => 1.1,
                        _ => 0.8,
                    };
                    if !aabb_in_frustum(
                        &mats.view_proj,
                        gx as f32,
                        gy as f32,
                        gx as f32 + 1.0,
                        gy as f32 + 1.0,
                        max_h,
                    ) {
                        continue;
                    }
                    let var = prop.variant;
                    let yaw = (var as f32) * (TAU / 8.0);
                    // Vibración táctil si el Láser Extractor está cortando exactamente esta celda!
                    let being_cut = self.laser_active_cell == Some((gx, gy));
                    let jitter_x = if being_cut {
                        (self.sim_time * 48.0).sin() * 0.025
                    } else {
                        0.0
                    };
                    let jitter_y = if being_cut {
                        (self.sim_time * 57.0).cos() * 0.025
                    } else {
                        0.0
                    };
                    let cut_glow = if being_cut {
                        0.55 + 0.45 * self.laser_progress_norm
                    } else {
                        0.0
                    };
                    let biome = self.world.biome_at(gx, gy);
                    match prop.kind {
                        PropKind::RockOutcrop => {
                            let sc = 0.82 + ((var & 3) as f32) * 0.14;
                            let (tr, tg, tb) = match biome {
                                BiomeKind::BasaltSteppe => (0.96, 0.98, 1.06),
                                BiomeKind::OchreBadlands => (1.18, 0.96, 0.82),
                                BiomeKind::CarbonBasin => (0.72, 0.76, 0.86),
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::RockOutcrop,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                tr,
                                tg,
                                tb,
                                cut_glow,
                            );
                        }
                        PropKind::XenoTree => {
                            let sway = (self.sim_time * 1.15 + (gx * 7 + gy * 13) as f32 * 0.37)
                                .sin()
                                * 0.028;
                            let sc_xy = 0.86 + ((var & 3) as f32) * 0.13;
                            let sc_z = 0.88 + (((var >> 1) & 3) as f32) * 0.15;
                            let (tr, tg, tb) = match biome {
                                BiomeKind::BasaltSteppe => (0.95, 1.06, 1.04),
                                BiomeKind::OchreBadlands => (1.16, 0.92, 0.86),
                                BiomeKind::CarbonBasin => (0.86, 1.08, 1.12),
                            };
                            let night_bio = (0.28 + night_f * 1.35).max(cut_glow);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::XenoTree,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc_xy,
                                sc_xy,
                                sc_z,
                                sway,
                                tr,
                                tg,
                                tb,
                                night_bio,
                            );
                        }
                        PropKind::BioShrub => {
                            let sc = 0.84 + ((var & 3) as f32) * 0.14;
                            let pulse = 0.78 + 0.22 * (self.sim_time * 2.4 + var as f32).sin();
                            let night_bio = ((0.45 + night_f * 1.65) * pulse).max(cut_glow);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BioShrub,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                night_bio,
                            );
                        }
                        PropKind::MineralBoulder => {
                            let sc = 0.90 + ((var & 3) as f32) * 0.12;
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MineralBoulder,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                1.02,
                                1.02,
                                1.04,
                                cut_glow,
                            );
                        }
                        PropKind::OrbitalWreck => {
                            let beacon_blink: f32 =
                                if ((self.sim_time * 2.6 + var as f32 * 0.7).sin()) > 0.15 {
                                    1.65
                                } else {
                                    0.35
                                };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::OrbitalWreck,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                1.04,
                                1.04,
                                1.04,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                beacon_blink.max(cut_glow),
                            );
                        }
                    }
                }
            }
        } else {
            // Mundo sintético mínimo (tests): emitir suelo local + cualquier losa explícita
            for cy in -2..=2 {
                for cx in -2..=2 {
                    let wx0 = (cx * CHUNK_SIZE) as f32;
                    let wy0 = (cy * CHUNK_SIZE) as f32;
                    if aabb_in_frustum(
                        &mats.view_proj,
                        wx0,
                        wy0,
                        wx0 + CHUNK_SIZE as f32,
                        wy0 + CHUNK_SIZE as f32,
                        1.0,
                    ) {
                        visible_chunks += 1;
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::AlienTerrain,
                            wx0,
                            wy0,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                        );
                    }
                }
            }
            for (&coord, chunk) in &self.world.chunks {
                if !chunk.any_slab() {
                    continue;
                }
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for (word_idx, &word) in chunk.slabs.iter().enumerate() {
                    let mut bits = word;
                    while bits != 0 {
                        let bit = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let cell_idx = word_idx * 64 + bit;
                        let gx = base_gx + (cell_idx & 31) as i32;
                        let gy = base_gy + (cell_idx >> 5) as i32;
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::SlabTile,
                            gx as f32 + 0.5,
                            gy as f32 + 0.5,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                        );
                    }
                }
            }
        }
        out[152] = visible_chunks as f32;

        // 2) Vetas minerales 3D (Hierro, Malaquita/Cobre y Antracita/Carbón) con Frustum Culling
        let miner_tool_active = self.tool == Tool::Build(BuildKind::Miner);
        let vein_pulse = if miner_tool_active {
            1.14 + 0.16 * (self.sim_time * 4.8).sin()
        } else {
            1.0
        };
        for (&(gx, gy), &rk) in &self.world.resources {
            if !aabb_in_frustum(
                &mats.view_proj,
                gx as f32,
                gy as f32,
                gx as f32 + 1.0,
                gy as f32 + 1.0,
                0.5,
            ) {
                continue;
            }
            let hash = (gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663);
            let yaw = ((hash & 7) as f32) * (TAU / 8.0);
            let richness = self.world.vein_remaining(gx, gy) as f32
                / self.world.initial_vein_amount(gx, gy).max(1) as f32;
            let sc = (0.94 + (((hash >> 3) & 7) as f32 / 7.0) * 0.13)
                * (0.60 + 0.40 * richness.min(1.0));
            let free_vein = self.world.entity_at(gx, gy).is_none();
            let boost = if miner_tool_active && free_vein {
                vein_pulse
            } else {
                1.0
            };
            let (vein_mesh, tr, tg, tb) = match rk {
                ItemType::CopperOre => {
                    (MeshId::CopperVein, 0.96 * boost, 1.06 * boost, 1.02 * boost)
                }
                ItemType::Coal => (MeshId::CoalVein, 1.02 * boost, 1.05 * boost, 1.12 * boost),
                ItemType::Ore => (MeshId::OreVein, 1.04 * boost, 1.00 * boost, 0.96 * boost),
                _ => (MeshId::OreVein, 1.08 * boost, 0.94 * boost, 0.84 * boost),
            };
            push_inst(
                &mut self.mesh_buckets_buf,
                vein_mesh,
                gx as f32 + 0.5,
                gy as f32 + 0.5,
                0.0,
                yaw,
                sc,
                sc,
                sc,
                0.0,
                tr,
                tg,
                tb,
                0.0,
            );
        }

        // Luz puntual reusable en stack (`MAX_LIGHTS = 24`)
        const MAX_LIGHTS: usize = 24;
        let mut lights = [[0.0f32; SCENE3D_LIGHT_FLOATS]; MAX_LIGHTS];
        let mut light_len = 0usize;
        let mut add_light =
            |lx: f32, ly: f32, lz: f32, rad: f32, r: f32, g: f32, b: f32, inten: f32| {
                if light_len < MAX_LIGHTS {
                    lights[light_len] = [lx, ly, lz, rad, r, g, b, inten];
                    light_len += 1;
                }
            };

        for (id, d) in self.world.depots.iter() {
            if let Some(p) = self.world.positions.get(id) {
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::DepotBase,
                    p.x as f32 + 1.0,
                    p.y as f32 + 1.0,
                    0.0,
                    d.dir.quarter_turns_from_east() as f32 * FRAC_PI_2,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.2,
                );
            }
        }
        for (_, tr) in self.world.trucks.iter() {
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::TruckChassis,
                tr.x,
                tr.y,
                0.0,
                tr.yaw,
                1.0,
                1.0,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.6,
            );
            if let Some(it) = tr.primary_cargo_item() {
                let mesh = match it {
                    ItemType::Ore => MeshId::ItemOre,
                    ItemType::Plate => MeshId::ItemIngot,
                    ItemType::CopperOre => MeshId::ItemCopperOre,
                    ItemType::CopperPlate => MeshId::ItemCopperPlate,
                    ItemType::CopperWire => MeshId::ItemWire,
                    ItemType::IronGear => MeshId::ItemGear,
                    ItemType::Circuit => MeshId::ItemCircuit,
                    ItemType::Coal => MeshId::ItemCoal,
                    ItemType::Wood => MeshId::ItemWood,
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    mesh,
                    tr.x - 0.25 * tr.yaw.cos(),
                    tr.y - 0.25 * tr.yaw.sin(),
                    0.46,
                    tr.yaw,
                    1.1,
                    1.1,
                    1.1,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
            }
            for lx in [-0.50, -0.10, 0.48] {
                for ly in [-0.475, 0.475] {
                    let x = tr.x + lx * tr.yaw.cos() - ly * tr.yaw.sin();
                    let y = tr.y + lx * tr.yaw.sin() + ly * tr.yaw.cos();
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::MinerGear,
                        x,
                        y,
                        0.19,
                        tr.yaw,
                        0.60,
                        0.50,
                        0.60,
                        tr.wheel_spin,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            }
            if night_f > 0.05 {
                add_light(
                    tr.x + tr.yaw.cos(),
                    tr.y + tr.yaw.sin(),
                    0.5,
                    3.0,
                    1.0,
                    0.92,
                    0.65,
                    1.4 * night_f,
                );
            }
            let selected_route = self
                .selected_cell
                .and_then(|(x, y)| self.world.depot_at(x, y))
                .map_or(false, |id| id == tr.home_depot || id == tr.target_depot);
            if self.flow_overlay || selected_route {
                for (i, &(x, y)) in tr.waypoints.iter().enumerate().skip(tr.wp_index).step_by(3) {
                    let yaw = tr
                        .waypoints
                        .get(i + 1)
                        .map(|&(nx, ny)| (ny - y).atan2(nx - x))
                        .unwrap_or(tr.yaw);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        x,
                        y,
                        0.05,
                        yaw,
                        0.55,
                        0.55,
                        1.0,
                        0.0,
                        0.25,
                        0.85,
                        1.0,
                        -0.8,
                    );
                }
            }
        }

        // 3) Cintas mecánicas 3D (bastidor C + rodillos giratorios + tablillas 3D articuladas móviles)
        //    + Máquinas industriales con sub-piezas mecánicas animadas
        let slat_phase = (self.sim_time * 1.60).rem_euclid(1.0);
        let roller_spin = self.sim_time * 7.2;
        let alert_pulse = 0.5 + 0.5 * (self.sim_time * 7.5).sin();

        // Comprueba si una cinta en `pos` orientada hacia `dir` descarga en un receptor válido
        let belt_has_receiver = |pos: Position, dir: Dir| -> bool {
            let (dx, dy) = dir.delta();
            let (tx, ty) = (pos.x + dx, pos.y + dy);
            if self.world.silo_at(tx, ty).is_some() || self.world.depot_at(tx, ty).is_some() {
                return true;
            }
            if let Some(bid) = self.world.belt_at(tx, ty) {
                if let Some(nb) = self.world.belts.get(bid) {
                    return nb.dir != dir.opposite();
                }
            }
            if let Some(uid) = self.world.underground_at(tx, ty) {
                if let Some(ug) = self.world.undergrounds.get(uid) {
                    return !ug.is_exit && ug.dir == dir;
                }
            }
            if let Some(smid) = self.world.smelter_at(tx, ty) {
                if let Some(sm) = self.world.smelters.get(smid) {
                    return dir != sm.dir.opposite();
                }
            }
            if let Some(aid) = self.world.assembler_at(tx, ty) {
                if let Some(asm) = self.world.assemblers.get(aid) {
                    return dir == asm.dir;
                }
            }
            if let Some(spid) = self.world.splitter_at(tx, ty) {
                if let Some(sp) = self.world.splitters.get(spid) {
                    return dir == sp.dir;
                }
            }
            false
        };

        for (pos, id) in self.world.spatial_entries() {
            if !aabb_in_frustum(
                &mats.view_proj,
                pos.x as f32,
                pos.y as f32,
                (pos.x + 4) as f32,
                (pos.y + 4) as f32,
                3.2,
            ) {
                continue;
            }
            let s = self.vfx.building_scale(pos.x, pos.y);
            let inst_hash = ((pos.x as u32).wrapping_mul(2_654_435_761)
                ^ (pos.y as u32).wrapping_mul(2_246_822_519))
                & 15;
            let patina = 0.93 + (inst_hash as f32 / 15.0) * 0.14;

            if let Some(b) = self.world.belts.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = b.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };

                let is_jammed = b.item.is_some() && b.progress >= 0.94;
                let (b_tr, b_tg, b_tb) = if self.flow_overlay && is_jammed {
                    (1.35, 0.68, 0.64)
                } else {
                    (1.0, 1.0, 1.0)
                };

                let (shape, _) = infer_belt_shape(&self.world, pos, b.dir);
                let feed_mask = draw::belt_side_feed_mask(&self.world, pos, b.dir);
                match shape {
                    BeltShape::Straight => {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::BeltStraightFrame,
                            cx,
                            cy,
                            0.0,
                            yaw,
                            s,
                            s,
                            s,
                            0.0,
                            b_tr,
                            b_tg,
                            b_tb,
                            8.0 + feed_mask as f32,
                        );
                        for &rx in &[-0.32f32, 0.0f32, 0.32f32] {
                            let (wx_r, wy_r) = rot_local(rx, 0.0);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltRoller,
                                wx_r,
                                wy_r,
                                0.135 * s,
                                yaw,
                                s,
                                s,
                                s,
                                if is_jammed {
                                    rx * 2.4
                                } else {
                                    roller_spin + rx * 2.4
                                },
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                        let eff_phase = if is_jammed { 0.0 } else { slat_phase };
                        for k in 0..7 {
                            let u = -0.5 + (k as f32 + eff_phase) / 7.0;
                            let (wx_s, wy_s) = rot_local(u, 0.0);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltSlat,
                                wx_s,
                                wy_s,
                                0.172 * s,
                                yaw,
                                s,
                                s,
                                s,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                    }
                    BeltShape::CornerFromNorth | BeltShape::CornerFromSouth => {
                        let from_north = matches!(shape, BeltShape::CornerFromNorth);
                        let frame_id = if from_north {
                            MeshId::BeltCurveCCWFrame
                        } else {
                            MeshId::BeltCurveCWFrame
                        };
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            frame_id,
                            cx,
                            cy,
                            0.0,
                            yaw,
                            s,
                            s,
                            s,
                            0.0,
                            b_tr,
                            b_tg,
                            b_tb,
                            0.0,
                        );
                        // Rodillos radiales giratorios también bajo las curvas de 90°
                        for &deg in &[0.36f32, 0.785f32, 1.21f32] {
                            let rx = 0.5 - 0.5 * deg.cos();
                            let (ry, ryaw) = if from_north {
                                (-0.5 + 0.5 * deg.sin(), FRAC_PI_2 - deg)
                            } else {
                                (0.5 - 0.5 * deg.sin(), -(FRAC_PI_2 - deg))
                            };
                            let (wx_r, wy_r) = rot_local(rx, ry);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltRoller,
                                wx_r,
                                wy_r,
                                0.135 * s,
                                yaw + ryaw,
                                0.88 * s,
                                0.92 * s,
                                s,
                                if is_jammed {
                                    deg * 2.1
                                } else {
                                    roller_spin + deg * 2.1
                                },
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                        let eff_phase = if is_jammed { 0.0 } else { slat_phase };
                        for k in 0..6 {
                            let theta = ((k as f32 + eff_phase) / 6.0) * FRAC_PI_2;
                            let lx = 0.5 - 0.5 * theta.cos();
                            let (ly, local_yaw) = if from_north {
                                (-0.5 + 0.5 * theta.sin(), FRAC_PI_2 - theta)
                            } else {
                                (0.5 - 0.5 * theta.sin(), -(FRAC_PI_2 - theta))
                            };
                            let (wx_s, wy_s) = rot_local(lx, ly);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltSlat,
                                wx_s,
                                wy_s,
                                0.172 * s,
                                yaw + local_yaw,
                                0.72 * s,
                                0.94 * s,
                                s,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                    }
                }

                // Tope mecánico físico 3D al final de cintas sin salida conectada (evita que parezca derrame!)
                if !belt_has_receiver(pos, b.dir) {
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::BeltEndStop,
                        cx,
                        cy,
                        0.0,
                        yaw,
                        s,
                        s,
                        s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }

                // Overlay `Alt` de salud de flujo sobre cada cinta (Verde = fluido, Rojo = atasco, Azul = vacía)
                if self.flow_overlay {
                    let (fr, fg, fb, fglow) = if is_jammed {
                        (1.00, 0.20, 0.16, -0.92)
                    } else if b.item.is_some() {
                        (0.22, 0.98, 0.54, -0.82)
                    } else {
                        (0.46, 0.74, 0.96, -0.45)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        cx,
                        cy,
                        0.165 * s,
                        yaw,
                        0.66 * s,
                        0.66 * s,
                        s,
                        0.0,
                        fr,
                        fg,
                        fb,
                        fglow,
                    );
                }

                // Delayed belt cargo + observed machine emission. Portal clipping
                // uses existing instance fields; no extra buffer format or pass.
                for visual in [
                    self.belt_motion
                        .visual(&self.world, id, pos, self.acc / TICK_DT, self.paused),
                    self.belt_motion.arrival_visual(
                        &self.world,
                        id,
                        pos,
                        self.acc / TICK_DT,
                        self.paused,
                    ),
                ]
                .into_iter()
                .flatten()
                {
                    let in_yaw =
                        visual.entry.opposite().quarter_turns_from_east() as f32 * FRAC_PI_2;
                    let item_yaw = lerp_angle(in_yaw, yaw, visual.progress.clamp(0., 1.));
                    let (plane, code) = visual
                        .clip
                        .map(|g| (g.distance, g.instance_code()))
                        .unwrap_or((0., 0.));
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        item_mesh_id(visual.item),
                        visual.x,
                        visual.y,
                        0.190 * s,
                        item_yaw,
                        0.92 * s,
                        0.92 * s,
                        0.92 * s,
                        plane,
                        1.,
                        1.,
                        1.,
                        code,
                    );
                }
                continue;
            }

            if let Some(m) = self.world.miners.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = m.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let miner_running = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_id = (pos.x * 7 + pos.y * 13) as f32;
                let drill_spin = motion * 9.5 + phase_id;
                let ram_z = 0.035 + 0.045 * (motion * 8.0 + phase_id).sin().abs();
                let gear_spin = motion * 4.5 + phase_id;

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerBase,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    if miner_running { 0.85 } else { 0.08 },
                );
                let (ax, ay) = rot_local(-0.04, 0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerAuger,
                    ax,
                    ay,
                    0.0,
                    yaw + drill_spin,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerRam,
                    ax,
                    ay,
                    ram_z * s,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                let (gx_w, gy_w) = rot_local(-0.04, 0.36);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerGear,
                    gx_w,
                    gy_w,
                    0.62 * s,
                    yaw,
                    s,
                    s,
                    s,
                    gear_spin,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre el techo del Minero (Verde = extrayendo, Rojo = bloqueado o sin veta)
                let (bx_m, by_m) = rot_local(-0.18, -0.22);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_m,
                    by_m,
                    0.78 * s,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if miner_running {
                    let (lx, ly) = rot_local(0.42, 0.18);
                    add_light(lx, ly, 0.72, 2.2, 1.0, 0.76, 0.42, 0.55);
                }
            } else if let Some(sm) = self.world.smelters.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = sm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let active = smelter_visual_active(&self.world, id);
                let is_copper = sm.current_output_item() == ItemType::CopperPlate;
                let pulse = 0.88 + 0.12 * (self.sim_time * 5.2 + pos.x as f32).sin();

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterHall,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina * 0.99,
                    2.0 - patina,
                    if active { 0.95 * pulse } else { 0.0 },
                );
                let (cr_r, cr_g, cr_b, cr_glow) = if active {
                    if is_copper {
                        (1.06, 0.72, 0.52, 1.42 * pulse)
                    } else {
                        (1.0, 0.94, 0.80, 1.35 * pulse)
                    }
                } else {
                    // Apagado visual: sin combustible de entrada / energía / permiso de funcionamiento.
                    (0.20, 0.12, 0.09, 0.0)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterCrucible,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    cr_r,
                    cr_g,
                    cr_b,
                    cr_glow,
                );
                // r7: full-size rotor above cargo height and outside the catwalk.
                let (fx, fy) = rot_local(0.15, 0.96);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterFan,
                    fx,
                    fy,
                    0.78 * s,
                    yaw,
                    s,
                    s,
                    s,
                    motion * 10.0 + pos.y as f32,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre la cumbrera de la Fundición 2×2:
                // Verde = fundiendo Fe, Turquesa-Cobre = fundiendo Cu, Ámbar = esperando mineral, Rojo pulsante = salida saturada!
                let (bx_s, by_s) = rot_local(0.02, 0.0);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_s,
                    by_s,
                    1.38 * s,
                    0.0,
                    1.25 * s,
                    1.25 * s,
                    1.25 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                let (flx, fly) = rot_local(0.38, 0.0);
                if active {
                    let (lr, lg, lb) = if is_copper {
                        (1.0, 0.46, 0.24)
                    } else {
                        (1.0, 0.54, 0.18)
                    };
                    add_light(flx, fly, 0.88, 4.4, lr, lg, lb, 1.40 * pulse);
                }
            } else if let Some(asm) = self.world.assemblers.get(id) {
                let fp = asm.footprint();
                let fp_sc = (fp.w as f32 / 2.0) * s;
                let cx = pos.x as f32 + fp.w as f32 * 0.5;
                let cy = pos.y as f32 + fp.h as f32 * 0.5;
                let yaw = asm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * fp_sc,
                        cy + (lx * sy_a + ly * cy_a) * fp_sc,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let asm_working = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_seed = (pos.x * 11 + pos.y * 19) as f32 * 0.41;
                let arc_pulse = 0.78 + 0.22 * (self.sim_time * 18.0 + phase_seed).sin();

                push_inst(
                    &mut self.mesh_buckets_buf,
                    match fp.w {
                        3 => MeshId::AssemblerBodyMk2,
                        4 => MeshId::AssemblerBodyMk3,
                        _ => MeshId::AssemblerBody,
                    },
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    if asm_working { 1.10 * arc_pulse } else { 0.0 },
                );

                // Pórtico X-Y con cabezal de soldadura CNC animado sobre trayectoria Lissajous cuando ensambla!
                let t_cnc = motion * 5.6 + phase_seed;
                let (wx_l, wy_l, wz_l, w_glow) = (
                    (t_cnc * 1.3).sin() * 0.24,
                    (t_cnc * 2.1).cos() * 0.22,
                    -0.025 * (t_cnc * 6.0).sin().abs(),
                    if asm_working { 1.45 * arc_pulse } else { 0.0 },
                );
                let (wx_w, wy_w) = rot_local(wx_l, wy_l);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::AssemblerWelder,
                    wx_w,
                    wy_w,
                    wz_l * fp_sc,
                    yaw,
                    fp_sc,
                    fp_sc,
                    fp_sc,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    w_glow,
                );

                // Holograma/muestra física 3D de la receta activa sobre la mesa CNC!
                let out_item = asm.recipe.def().output.0;
                let (rx_w, ry_w) = rot_local(0.06, 0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    item_mesh_id(out_item),
                    rx_w,
                    ry_w,
                    0.50 * fp_sc,
                    yaw + motion * 1.4,
                    1.15 * fp_sc,
                    1.15 * fp_sc,
                    1.15 * fp_sc,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );

                // Semáforo LED 3D sobre el pórtico superior de la Ensambladora
                let (bx_a, by_a) = rot_local(-0.42, 0.0);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_a,
                    by_a,
                    1.18 * fp_sc,
                    0.0,
                    1.10 * fp_sc,
                    1.10 * fp_sc,
                    1.10 * fp_sc,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                if asm_working {
                    add_light(
                        wx_w,
                        wy_w,
                        0.76 * fp_sc,
                        3.5,
                        0.26,
                        0.88,
                        1.00,
                        1.15 * arc_pulse,
                    );
                }
            } else if let Some(sp) = self.world.splitters.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = sp.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let gx_w = cx + (-0.12 * cy_a) * s;
                let gy_w = cy + (-0.12 * sy_a) * s;
                let gate_off = if (sp.rr_index & 1) == 0 { -0.28 } else { 0.38 };

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SplitterFrame,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SplitterGate,
                    gx_w,
                    gy_w,
                    0.0,
                    yaw + gate_off,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre el puente del Splitter (Rojo si el buffer interno está retenido)
                let (sr, sg, sb, sglow) = if sp.buffer.is_some() {
                    (1.00, 0.62, 0.16, 0.65 + 0.55 * alert_pulse)
                } else {
                    (0.18, 0.96, 0.42, 0.82)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    gx_w,
                    gy_w,
                    0.62 * s,
                    0.0,
                    0.78 * s,
                    0.78 * s,
                    0.78 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                // Distintivo 3D de filtro inteligente sobre la rama izquierda (`dir.ccw()`)
                if let Some(flt) = sp.filter_left {
                    let lx_w = cx + (0.14 * cy_a + 0.31 * sy_a) * s;
                    let ly_w = cy + (0.14 * sy_a - 0.31 * cy_a) * s;
                    let (fr, fg, fb) = item_filter_tint(flt);
                    let badge_mesh = item_mesh_id(flt);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        lx_w,
                        ly_w,
                        0.50 * s,
                        0.0,
                        0.72 * s,
                        0.72 * s,
                        0.62 * s,
                        0.0,
                        fr,
                        fg,
                        fb,
                        1.05,
                    );
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        badge_mesh,
                        lx_w,
                        ly_w,
                        0.62 * s,
                        yaw,
                        0.48 * s,
                        0.48 * s,
                        0.48 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(ug) = self.world.undergrounds.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let base_yaw = ug.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                // Entrada mira hacia `base_yaw` (rampa abierta en `-dir`, capota en `+dir`);
                // Salida rota 180° para que la rampa abierta emerja en `+dir`!
                let hood_yaw = if ug.is_exit {
                    base_yaw + std::f32::consts::PI
                } else {
                    base_yaw
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::UndergroundHood,
                    cx,
                    cy,
                    0.0,
                    hood_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );

                // Baliza superior sobre el dintel: Verde = túnel emparejado, Ámbar = sin pareja
                let paired = if ug.is_exit {
                    self.world.find_underground_entrance(pos, ug.dir).is_some()
                } else {
                    self.world.find_underground_exit(pos, ug.dir).is_some()
                };
                let (h_sy, h_cy) = hood_yaw.sin_cos();
                let bx = cx + (-0.04 * h_cy) * s;
                let by = cy + (-0.04 * h_sy) * s;
                let (sr, sg, sb, sglow) = if paired {
                    if ug.is_exit {
                        (0.24, 0.98, 0.62, 0.92)
                    } else {
                        (0.32, 0.88, 1.00, 0.88)
                    }
                } else {
                    (1.00, 0.68, 0.16, 0.55 + 0.55 * alert_pulse)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx,
                    by,
                    0.66 * s,
                    0.0,
                    0.76 * s,
                    0.76 * s,
                    0.76 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                // Ítem 3D sumergiéndose en la Entrada o emergiendo en la Salida!
                if let Some(ik) = ug.item {
                    let (f_sy, f_cy) = base_yaw.sin_cos();
                    let p = ug.progress.clamp(0.0, 1.0);
                    let (along, iz) = if ug.is_exit {
                        // Emerge desde la garganta (`0.02`) hacia el borde delantero (`+0.48`) subiendo de `0.07` a `0.19`
                        (0.02 + p * 0.46, 0.07 + p * 0.12)
                    } else {
                        // Entra por `-0.48` a nivel cinta (`0.19`) y se hunde hacia `0.02` (`0.07`)
                        (-0.48 + p * 0.50, 0.19 - p * 0.12)
                    };
                    let ix = cx + along * f_cy * s;
                    let iy = cy + along * f_sy * s;
                    let mesh_id = item_mesh_id(ik);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        mesh_id,
                        ix,
                        iy,
                        iz * s,
                        base_yaw,
                        0.88 * s,
                        0.88 * s,
                        0.88 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(ins) = self.world.inserters.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let base_yaw = ins.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                // Curva cinemática S-curve: `swing = 0` apunta a `-dir` (`base_yaw + PI`), `swing = 1` apunta a `+dir` (`base_yaw`)
                let sw = ins.swing.clamp(0.0, 1.0);
                let smooth_sw = sw * sw * (3.0 - 2.0 * sw);
                let arm_yaw = base_yaw + std::f32::consts::PI * (1.0 - smooth_sw);
                let lift_z = (sw * std::f32::consts::PI).sin() * 0.065;

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::InserterBase,
                    cx,
                    cy,
                    0.0,
                    base_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                let (arm_r, arm_g, arm_b) = match ins.filter {
                    None => (1.0, 1.0, 1.0),
                    Some(ik) => {
                        let (fr, fg, fb) = item_filter_tint(ik);
                        (0.75 + fr * 0.35, 0.75 + fg * 0.35, 0.75 + fb * 0.35)
                    }
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::InserterArm,
                    cx,
                    cy,
                    lift_z * s,
                    arm_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    arm_r,
                    arm_g,
                    arm_b,
                    0.0,
                );

                // Insignia luminosa de filtro sobre la torreta giratoria del Brazo Insertador
                let (sr, sg, sb, sglow) = match ins.filter {
                    None => {
                        if ins.held.is_some() {
                            (0.22, 0.96, 0.48, 0.88)
                        } else {
                            (0.95, 0.76, 0.24, 0.58)
                        }
                    }
                    Some(ik) => {
                        let (fr, fg, fb) = item_filter_tint(ik);
                        (fr, fg, fb, 1.05)
                    }
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    (0.41 + lift_z) * s,
                    0.0,
                    0.68 * s,
                    0.68 * s,
                    0.62 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                // Ítem 3D real sujetado entre las mordazas de la pinza robótica durante el giro de 180°!
                if let Some(ik) = ins.held {
                    let (a_sy, a_cy) = arm_yaw.sin_cos();
                    let ix = cx + a_cy * 0.77 * s;
                    let iy = cy + a_sy * 0.77 * s;
                    let mesh_id = item_mesh_id(ik);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        mesh_id,
                        ix,
                        iy,
                        (0.215 + lift_z) * s,
                        arm_yaw + FRAC_PI_2,
                        0.82 * s,
                        0.82 * s,
                        0.82 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(silo) = self.world.silos.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let pulse_boost = self
                    .vfx
                    .silo_pulses
                    .get(&(pos.x, pos.y))
                    .map(|&t| (1.0 - t).clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SiloBase,
                    cx,
                    cy,
                    0.0,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.55 + pulse_boost * 1.1,
                );
                // Medidor individual real de inventario (`0..4` segmentos luminosos en la mirilla frontal!)
                let total_stored = silo.total();
                let lit_bars = if total_stored == 0 {
                    0
                } else if total_stored < 10 {
                    1
                } else if total_stored < 25 {
                    2
                } else if total_stored < 50 {
                    3
                } else {
                    4
                };
                for b_idx in 0..lit_bars {
                    let bz = (0.29 + b_idx as f32 * 0.13) * s;
                    let (br, bg, bb) = if b_idx == 3 {
                        (1.00, 0.78, 0.22)
                    } else {
                        (0.20, 0.96, 0.48)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        cx,
                        cy + 0.365 * s,
                        bz,
                        0.0,
                        0.72 * s,
                        0.32 * s,
                        0.56 * s,
                        0.0,
                        br,
                        bg,
                        bb,
                        0.92 + pulse_boost * 0.85,
                    );
                }

                let dish_spd = 0.28 + (inst_hash as f32) * 0.022;
                let dish_yaw = (self.sim_time * dish_spd + (pos.x * 5 + pos.y * 11) as f32) % TAU;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SiloDish,
                    cx,
                    cy,
                    1.25 * s,
                    dish_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                if total_stored > 0 || pulse_boost > 0.01 {
                    add_light(
                        cx,
                        cy + 0.45,
                        0.75,
                        2.6 + pulse_boost * 1.8,
                        0.45,
                        0.92,
                        0.68,
                        0.42 + pulse_boost * 0.95,
                    );
                }
            } else if let Some(lab) = self.world.labs.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = lab.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let state = factory_motion::machine_state(&self.world, id);
                let lab_working = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_seed = (pos.x * 13 + pos.y * 23) as f32 * 0.37;
                let core_pulse = 0.78 + 0.22 * (self.sim_time * 9.5 + phase_seed).sin();
                let core_yaw = (motion * 3.4 + phase_seed) % TAU;
                let body_glow = if lab_working {
                    1.05 * core_pulse
                } else if self.world.entity_can_operate(id) && lab.modules > 0 {
                    0.42
                } else {
                    0.18
                };
                let core_glow = if lab_working {
                    1.65 * core_pulse
                } else if self.world.entity_can_operate(id) && lab.modules > 0 {
                    0.62
                } else {
                    0.22
                };

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::LabBody,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    body_glow,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::LabCore,
                    cx,
                    cy,
                    0.0,
                    core_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    core_glow,
                );

                // Semáforo LED en la corona superior del Laboratorio Modular 2×2
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.48 * s,
                    0.0,
                    0.92 * s,
                    0.92 * s,
                    0.92 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                if self.world.entity_can_operate(id) && (lab_working || lab.modules > 0) {
                    let li = if lab_working { 1.38 * core_pulse } else { 0.46 };
                    add_light(cx, cy, 1.04, 4.0, 0.22, 0.92, 1.00, li);
                }
            } else if self.world.power_poles.get(id).is_some() {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::PowerPole,
                    cx,
                    cy,
                    0.0,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let trip_blink = 0.35 + 0.65 * ((self.sim_time * 9.0).sin() * 0.5 + 0.5);
                let (sr, sg, sb, sglow) = match net {
                    Some(n) if n.tripped => (1.00, 0.16, 0.22, 1.55 * trip_blink),
                    Some(n) if n.capacity_mw > 0.01 && n.demand_mw > n.capacity_mw * 0.80 => {
                        (1.00, 0.72, 0.18, 0.95)
                    }
                    Some(n) if n.capacity_mw > 0.01 => (0.20, 0.94, 1.00, 0.88),
                    _ => (0.95, 0.64, 0.20, 0.55),
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.69 * s,
                    0.0,
                    0.56 * s,
                    0.56 * s,
                    0.56 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if net.map(|n| n.tripped).unwrap_or(false) {
                    add_light(cx, cy, 1.65, 3.0, 1.0, 0.18, 0.22, 0.85 * trip_blink);
                }
            } else if let Some(cg) = self.world.coal_generators.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = cg.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let tripped = net.map(|n| n.tripped).unwrap_or(false);
                let burning =
                    cg.has_fuel() && !tripped && !self.world.disabled_entities.contains(&id);
                let phase_seed = (pos.x * 17 + pos.y * 29) as f32 * 0.31;
                let fire_pulse = 0.76 + 0.24 * (self.sim_time * 11.0 + phase_seed).sin();
                let body_glow = if burning { 1.32 * fire_pulse } else { 0.0 };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::CoalGenBody,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    body_glow,
                );
                // Rueda volante lateral giratoria (`local (0.18, 0.81, 0.50)` rotado por `yaw`)
                let rx_w = cx + (0.18 * cy_a - 0.81 * sy_a) * s;
                let ry_w = cy + (0.18 * sy_a + 0.81 * cy_a) * s;
                let rotor_spin = if burning {
                    (self.sim_time * 9.4 + phase_seed) % TAU
                } else {
                    phase_seed
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::CoalGenRotor,
                    rx_w,
                    ry_w,
                    0.50 * s,
                    yaw,
                    s,
                    s,
                    s,
                    rotor_spin,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                let trip_blink = 0.35 + 0.65 * ((self.sim_time * 9.0).sin() * 0.5 + 0.5);
                let (sr, sg, sb, sglow) = if tripped {
                    (1.00, 0.16, 0.22, 1.55 * trip_blink)
                } else if burning {
                    (0.24, 0.96, 0.64, 0.95)
                } else {
                    (1.00, 0.68, 0.18, 0.78)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.60 * s,
                    0.0,
                    0.76 * s,
                    0.76 * s,
                    0.76 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if burning {
                    add_light(cx, cy, 0.56, 4.2, 1.00, 0.46, 0.14, 1.35 * fire_pulse);
                } else if tripped {
                    add_light(cx, cy, 1.50, 3.2, 1.0, 0.18, 0.22, 0.85 * trip_blink);
                }
            }

            // Baliza superior de alerta eléctrica cuando una máquina requiere energía pero está sin red o con fusible saltado
            if self.world.require_power {
                let pstat = self.world.entity_power_status(id);
                if matches!(
                    pstat,
                    EntityPowerStatus::FuseTripped
                        | EntityPowerStatus::NoGrid
                        | EntityPowerStatus::NoGeneration
                ) {
                    let fp = self.world.footprint_of(id);
                    let mcx = pos.x as f32 + fp.w as f32 * 0.5;
                    let mcy = pos.y as f32 + fp.h as f32 * 0.5;
                    let blink = 0.32 + 0.68 * ((self.sim_time * 8.5).sin() * 0.5 + 0.5);
                    let (ar, ag, ab) = if pstat == EntityPowerStatus::FuseTripped {
                        (1.00, 0.14, 0.20)
                    } else {
                        (1.00, 0.62, 0.14)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        mcx,
                        mcy,
                        (fp.w as f32 * 0.45 + 0.82) * s,
                        0.0,
                        0.78 * s,
                        0.78 * s,
                        0.78 * s,
                        0.0,
                        ar,
                        ag,
                        ab,
                        1.45 * blink,
                    );
                }
            }
        }

        // 3B) Cables Catenarios 3D Colgantes (`PowerCable`) entre EV-07, Postes Eléctricos y Generadores Térmicos
        let wire_blink = 0.55 + 0.45 * ((self.sim_time * 8.5).sin() * 0.5 + 0.5);
        for wseg in &self.world.power.wires {
            let min_wx = wseg.a[0].min(wseg.b[0]);
            let max_wx = wseg.a[0].max(wseg.b[0]);
            let min_wy = wseg.a[1].min(wseg.b[1]);
            let max_wy = wseg.a[1].max(wseg.b[1]);
            if !aabb_in_frustum(&mats.view_proj, min_wx, min_wy, max_wx, max_wy, 2.1) {
                continue;
            }
            let net = self.world.power.networks.get(wseg.network_index);
            let (wr, wg, wb, wglow) = match net {
                Some(n) if n.tripped => (1.85, 0.42, 0.42, 0.45 * wire_blink),
                Some(n) if n.capacity_mw > 0.01 => (0.95, 1.12, 1.24, 0.08),
                _ => (0.85, 0.85, 0.85, 0.0),
            };
            push_cable(
                &mut self.mesh_buckets_buf,
                wseg.a,
                wseg.b,
                0.024,
                wr,
                wg,
                wb,
                wglow,
            );
        }

        // 4) Cápsula de Evacuación Estrellada `EV-07` al Oeste + Bahía Receptora `PodDockBay` + Transpondedor Orbital
        let pod_cx = ESCAPE_POD_WORLD_X / cell_f;
        let pod_cy = ESCAPE_POD_WORLD_Y / cell_f;
        let sos_blink = 0.45 + 0.55 * ((self.sim_time * 3.4).sin() * 0.5 + 0.5);
        let pod_working =
            self.world.research.active_tech.is_some() && self.world.pod_lab.modules > 0;
        let orbital_on = self.world.research.is_unlocked(TechId::OrbitalTransponder);
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EscapePod,
            pod_cx,
            pod_cy,
            0.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.85 * sos_blink,
        );
        // Bahía receptora gemela en el borde Oeste de la losa (`x = 0, y = 9..10`)
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::PodDockBay,
            0.0,
            10.0,
            0.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.0,
            1.0,
            1.0,
            1.0,
            if pod_working { 1.35 } else { 0.48 },
        );
        if pod_working {
            add_light(-0.35, 10.0, 0.62, 3.2, 0.22, 0.94, 1.00, 1.05);
        }
        if orbital_on {
            let orb_pulse = 0.82 + 0.18 * (self.sim_time * 6.0).sin();
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::LabCore,
                pod_cx - 0.12,
                pod_cy + 0.04,
                0.32,
                (self.sim_time * 2.8) % TAU,
                1.35,
                1.35,
                1.35,
                0.0,
                0.35,
                0.98,
                1.00,
                1.95 * orb_pulse,
            );
            // Haz continuo translúcido sin sombras de enlace orbital hacia el cielo
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.35,
                (self.sim_time * 1.4) % TAU,
                0.11,
                0.11,
                14.0,
                0.0,
                0.42,
                0.98,
                1.00,
                -0.92 * orb_pulse,
            );
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.35,
                (-self.sim_time * 0.9) % TAU,
                0.28,
                0.28,
                14.0,
                0.0,
                0.18,
                0.88,
                1.00,
                -0.36 * orb_pulse,
            );
            add_light(
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.95,
                6.8,
                0.24,
                0.94,
                1.00,
                2.15 * orb_pulse,
            );
        } else {
            add_light(
                pod_cx - 0.14,
                pod_cy + 0.08,
                1.05,
                3.6,
                1.0,
                0.66,
                0.26,
                0.95 * sos_blink,
            );
        }

        // 5) Ingeniero Pionero HUMANO articulado (camina sobre losas FICSIT +35%, roca planetaria o cintas 3D!)
        let px_c = self.player_x / cell_f;
        let py_c = self.player_y / cell_f;
        let foot_gx = px_c.floor() as i32;
        let foot_gy = py_c.floor() as i32;
        let base_z = if self.world.belt_at(foot_gx, foot_gy).is_some() {
            0.176
        } else if self.world.has_slab(foot_gx, foot_gy) {
            0.004
        } else {
            -0.012
        };

        let stride = self.walk_phase.sin() * 0.62 * speed_norm;
        let bob = self.walk_phase.cos().abs() * 0.035 * speed_norm;
        let pyaw = self.player_angle;
        let (psy, pcy) = pyaw.sin_cos();
        let prot = |lx: f32, ly: f32| -> (f32, f32) {
            (px_c + lx * pcy - ly * psy, py_c + lx * psy + ly * pcy)
        };
        let welding_pose = if self.vfx.beam.is_some() || self.laser_active_cell.is_some() {
            -0.64
        } else {
            stride * 0.78
        };

        let headlamp_glow = if self.night_mode { 1.35 } else { 0.04 };
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EngTorsoHead,
            px_c,
            py_c,
            base_z + 0.45 + bob,
            pyaw,
            1.0,
            1.0,
            1.0,
            0.0,
            1.0,
            1.0,
            1.0,
            headlamp_glow,
        );
        let (llx, lly) = prot(0.0, -0.09);
        let (rlx, rly) = prot(0.0, 0.09);
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EngLeg,
            llx,
            lly,
            base_z + 0.45 + bob,
            pyaw,
            1.0,
            1.0,
            1.0,
            stride,
            1.0,
            1.0,
            1.0,
            0.0,
        );
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EngLeg,
            rlx,
            rly,
            base_z + 0.45 + bob,
            pyaw,
            1.0,
            1.0,
            1.0,
            -stride,
            1.0,
            1.0,
            1.0,
            0.0,
        );
        let (lax, lay) = prot(0.0, -0.20);
        let (rax, ray) = prot(0.0, 0.20);
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EngArmL,
            lax,
            lay,
            base_z + 0.76 + bob,
            pyaw,
            1.0,
            1.0,
            1.0,
            -stride * 0.85,
            1.0,
            1.0,
            1.0,
            0.0,
        );
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EngArmR,
            rax,
            ray,
            base_z + 0.76 + bob,
            pyaw,
            1.0,
            1.0,
            1.0,
            welding_pose,
            1.0,
            1.0,
            1.0,
            0.0,
        );
        // Haz cónico óptico real de la linterna frontal del ingeniero (`out[96..103]`)
        // Se enciende progresivamente al caer el crepúsculo y alcanza potencia completa en la noche Factorio
        let (flx, fly) = prot(0.16, 0.0);
        out[96] = flx;
        out[97] = fly;
        out[98] = base_z + 1.08 + bob;
        out[99] = self.flash_aim[0];
        out[100] = self.flash_aim[1];
        out[101] = self.flash_aim[2];
        out[102] = ((night_f - 0.28) / 0.44).clamp(0.0, 1.0);

        // Haz 3D de soldadura / corte cuando se construye, demuele o se usa el Láser Extractor del Pionero!
        if let Some((lx, ly)) = self.laser_active_cell {
            let (wx0, wy0) = prot(0.45, 0.17);
            let tx1 = lx as f32 + 0.5;
            let ty1 = ly as f32 + 0.5;
            let hit_z = match self.laser_active_kind {
                2 => 0.52, // XenoTree / BioShrub
                3 => 0.36, // MineralBoulder / RockOutcrop
                4 => 0.42, // OrbitalWreck
                _ => 0.16, // Veta geológica
            };
            let pulse = 0.88 + 0.12 * (self.sim_time * 36.0).sin();
            push_laser_beam(
                &mut self.mesh_buckets_buf,
                [wx0, wy0, base_z + 0.64 + bob],
                [tx1, ty1, hit_z],
                0.042 * pulse,
                0.24,
                0.96,
                1.00,
                0.92,
            );
            out[56] = 1.0;
            out[57] = wx0;
            out[58] = wy0;
            out[59] = base_z + 0.64 + bob;
            out[60] = tx1;
            out[61] = ty1;
            out[62] = hit_z;
            out[63] = 0.95;
            add_light(tx1, ty1, hit_z + 0.32, 4.4, 0.22, 0.92, 1.00, 1.95 * pulse);
        } else if let Some(beam) = self.vfx.beam {
            let t = (beam.age / beam.duration).clamp(0.0, 1.0);
            let is_demolish = ((beam.color >> 16) & 0xFF) > 200;
            let (wx0, wy0) = prot(0.45, 0.17);
            let tx1 = beam.x1 / cell_f;
            let ty1 = beam.y1 / cell_f;
            let (br, bg, bb) = if is_demolish {
                (1.00, 0.36, 0.22)
            } else {
                (0.28, 0.94, 1.00)
            };
            push_laser_beam(
                &mut self.mesh_buckets_buf,
                [wx0, wy0, base_z + 0.62],
                [tx1, ty1, 0.28],
                0.032 * (1.0 - t * 0.4),
                br,
                bg,
                bb,
                (1.0 - t) * 0.88,
            );
            out[56] = 1.0;
            out[57] = wx0;
            out[58] = wy0;
            out[59] = base_z + 0.62;
            out[60] = tx1;
            out[61] = ty1;
            out[62] = 0.28;
            out[63] = if is_demolish { -(1.0 - t) } else { 1.0 - t };
            if is_demolish {
                add_light(tx1, ty1, 0.55, 3.2, 1.0, 0.35, 0.18, (1.0 - t) * 1.5);
            } else {
                add_light(tx1, ty1, 0.55, 3.2, 1.0, 0.76, 0.32, (1.0 - t) * 1.5);
            }
        }

        // 6) Plano técnico CAD 3D real + Chevrons 3D de puertos de Entrada/Salida al construir o inspeccionar
        let chev_slide = ((self.sim_time * 2.2).fract() - 0.5) * 0.12;
        let emit_ports =
            |buckets: &mut [Vec<f32>; MESH_COUNT], kind: BuildKind, ax: i32, ay: i32, dir: Dir| {
                let fp = kind.footprint();
                let cx = ax as f32 + fp.w as f32 * 0.5;
                let cy = ay as f32 + fp.h as f32 * 0.5;
                let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot = |lx: f32, ly: f32| -> (f32, f32) {
                    (cx + lx * cy_a - ly * sy_a, cy + lx * sy_a + ly * cy_a)
                };
                // Colores de ingeniería claros: Ámbar cálido = ENTRADA, Verde esmeralda = SALIDA
                let in_col = (1.00, 0.70, 0.22);
                let out_col = (0.26, 0.98, 0.58);

                match kind {
                    BuildKind::Belt => {
                        let (ox, oy) = rot(0.56 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.72,
                            0.72,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.82,
                        );
                    }
                    BuildKind::Underground => {
                        let (ix, iy) = rot(-0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.0,
                            yaw,
                            0.78,
                            0.78,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.84,
                        );
                        let (ox, oy) = rot(0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.78,
                            0.78,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.84,
                        );
                    }
                    BuildKind::Inserter => {
                        // Toma detrás (`-X` Ámbar) -> Entrega delante (`+X` Esmeralda)
                        let (ix, iy) = rot(-0.82 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.05,
                            yaw,
                            0.82,
                            0.82,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.88,
                        );
                        let (ox, oy) = rot(0.82 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.05,
                            yaw,
                            0.86,
                            0.86,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.90,
                        );
                    }
                    BuildKind::Miner => {
                        let (ox, oy) = rot(0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.92,
                            0.92,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.88,
                        );
                    }
                    BuildKind::Smelter | BuildKind::Assembler => {
                        // Soporta tanto huella 2×2 (Mk.1) como 3×3 (Assembler Mk.2)!
                        let fp_actual = if kind == BuildKind::Assembler {
                            self.world
                                .entity_at(ax, ay)
                                .map(|eid| self.world.footprint_of(eid))
                                .unwrap_or(fp)
                        } else {
                            fp
                        };
                        let cx_m = ax as f32 + fp_actual.w as f32 * 0.5;
                        let cy_m = ay as f32 + fp_actual.h as f32 * 0.5;
                        let half_ext = fp_actual.w as f32 * 0.5;
                        let rot_m = |lx: f32, ly: f32| -> (f32, f32) {
                            (cx_m + lx * cy_a - ly * sy_a, cy_m + lx * sy_a + ly * cy_a)
                        };
                        let offsets: &[f32] = if fp_actual.w >= 3 {
                            &[-0.95, 0.0, 0.95]
                        } else {
                            &[-0.50, 0.50]
                        };
                        for &ly in offsets {
                            let (ix, iy) = rot_m(-(half_ext + 0.28) + chev_slide, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ix,
                                iy,
                                0.0,
                                yaw,
                                0.88,
                                0.88,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.86,
                            );
                            let (ox, oy) = rot_m((half_ext + 0.26) + chev_slide, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ox,
                                oy,
                                0.0,
                                yaw,
                                0.88,
                                0.88,
                                1.0,
                                0.0,
                                out_col.0,
                                out_col.1,
                                out_col.2,
                                -0.88,
                            );
                        }
                    }
                    BuildKind::Splitter => {
                        // 1 entrada trasera (`-X`) + 3 salidas (`+X`, `-Y`, `+Y`)
                        let (ix, iy) = rot(-0.74 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.0,
                            yaw,
                            0.82,
                            0.82,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.86,
                        );
                        for &(lx, ly, dyaw) in &[
                            (0.72 + chev_slide, 0.0f32, 0.0f32),
                            (0.0, -0.72 - chev_slide, -FRAC_PI_2),
                            (0.0, 0.72 + chev_slide, FRAC_PI_2),
                        ] {
                            let (ox, oy) = rot(lx, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ox,
                                oy,
                                0.0,
                                yaw + dyaw,
                                0.80,
                                0.80,
                                1.0,
                                0.0,
                                out_col.0,
                                out_col.1,
                                out_col.2,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::Silo => {
                        // 4 bocas receptoras omnidireccionales apuntando hacia el interior del Silo
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 0.76 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.78,
                                0.78,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.84,
                            );
                        }
                    }
                    BuildKind::Lab => {
                        // 4 bocas receptoras omnidireccionales apuntando hacia el Laboratorio 2×2
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 1.24 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.84,
                                0.84,
                                1.0,
                                0.0,
                                0.28,
                                0.94,
                                1.00,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::CoalGenerator | BuildKind::Depot => {
                        // 4 bocas omnidireccionales de admisión de Carbón por Brazo Insertador hacia el hogar 2×2
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 1.24 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.84,
                                0.84,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::PowerPole => {}
                }
            };

        // Helper para dibujar el área iluminada 7×7 de cobertura eléctrica alrededor de todos los Postes + EV-07
        let show_power_zones = self.flow_overlay
            || matches!(
                self.tool,
                Tool::Build(BuildKind::PowerPole) | Tool::Build(BuildKind::CoalGenerator)
            )
            || self
                .hover_cell
                .and_then(|(hx, hy)| self.world.entity_at(hx, hy))
                .map(|eid| {
                    self.world.power_poles.get(eid).is_some()
                        || self.world.coal_generators.get(eid).is_some()
                })
                .unwrap_or(false)
            || self
                .selected_cell
                .and_then(|(sx, sy)| self.world.entity_at(sx, sy))
                .map(|eid| {
                    self.world.power_poles.get(eid).is_some()
                        || self.world.coal_generators.get(eid).is_some()
                })
                .unwrap_or(false);
        if show_power_zones {
            // Zona de arranque del Micro-Reactor EV-07 (`-10..=5, 2..=17` -> centro `-2.0, 10.0`, lado `16.0`)
            let ev_trip = self
                .world
                .power
                .ev07_network
                .and_then(|nid| self.world.power.networks.get(nid))
                .map(|n| n.tripped)
                .unwrap_or(false);
            let (zr, zg, zb) = if ev_trip {
                (1.00, 0.24, 0.30)
            } else {
                (0.20, 0.88, 1.00)
            };
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                -2.0,
                10.0,
                0.0,
                0.0,
                16.0,
                16.0,
                0.10,
                0.0,
                zr,
                zg,
                zb,
                -0.38,
            );
            let zone_w = (POLE_SUPPLY_RADIUS * 2 + 1) as f32;
            for (pos, id) in self.world.spatial_entries() {
                if self.world.power_poles.get(id).is_none() {
                    continue;
                }
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let (pr, pg, pb) = match net {
                    Some(n) if n.tripped => (1.00, 0.24, 0.30),
                    Some(n) if n.capacity_mw > 0.01 => (0.22, 0.92, 1.00),
                    _ => (1.00, 0.72, 0.24),
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    pos.x as f32 + 0.5,
                    pos.y as f32 + 0.5,
                    0.0,
                    0.0,
                    zone_w,
                    zone_w,
                    0.12,
                    0.0,
                    pr,
                    pg,
                    pb,
                    -0.44,
                );
            }
        }

        // Helper para dibujar los chevrons cian/ámbar del tramo subterráneo conectado entre dos bocas
        let emit_tunnel_span =
            |buckets: &mut [Vec<f32>; MESH_COUNT], start: Position, dir: Dir, dist: i32| {
                let (dx, dy) = dir.delta();
                let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                for step in 1..dist {
                    let tx = (start.x + dx * step) as f32 + 0.5 + dx as f32 * chev_slide;
                    let ty = (start.y + dy * step) as f32 + 0.5 + dy as f32 * chev_slide;
                    push_inst(
                        buckets,
                        MeshId::PortChevron,
                        tx,
                        ty,
                        0.32,
                        yaw,
                        0.76,
                        0.76,
                        1.0,
                        0.0,
                        0.30,
                        0.92,
                        1.00,
                        -0.86,
                    );
                }
            };

        // Si el modo `Alt` (`flow_overlay`) está activo, mostrar simultáneamente los puertos E/S de todas las máquinas!
        if self.flow_overlay {
            for (pos, id) in self.world.spatial_entries() {
                if let Some(m) = self.world.miners.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Miner,
                        pos.x,
                        pos.y,
                        m.dir,
                    );
                } else if let Some(ins) = self.world.inserters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Inserter,
                        pos.x,
                        pos.y,
                        ins.dir,
                    );
                } else if let Some(ug) = self.world.undergrounds.get(id) {
                    if !ug.is_exit {
                        if let Some((_, dist)) = self.world.find_underground_exit(pos, ug.dir) {
                            emit_tunnel_span(&mut self.mesh_buckets_buf, pos, ug.dir, dist);
                        }
                    }
                } else if let Some(sm) = self.world.smelters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Smelter,
                        pos.x,
                        pos.y,
                        sm.dir,
                    );
                } else if let Some(asm) = self.world.assemblers.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Assembler,
                        pos.x,
                        pos.y,
                        asm.dir,
                    );
                } else if let Some(lab) = self.world.labs.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Lab,
                        pos.x,
                        pos.y,
                        lab.dir,
                    );
                } else if let Some(sp) = self.world.splitters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Splitter,
                        pos.x,
                        pos.y,
                        sp.dir,
                    );
                } else if self.world.silos.get(id).is_some() {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Silo,
                        pos.x,
                        pos.y,
                        Dir::East,
                    );
                }
            }
            // Chevrons cian sobre las 2 bocas físicas de acoplamiento Este de la cápsula `EV-07` (`x=0, y=9..10`)
            for &py in &[9.5f32, 10.5f32] {
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::PortChevron,
                    0.34 - chev_slide,
                    py,
                    0.0,
                    std::f32::consts::PI,
                    0.86,
                    0.86,
                    1.0,
                    0.0,
                    0.28,
                    0.94,
                    1.00,
                    -0.88,
                );
            }
        }

        match self.tool {
            Tool::Build(kind) => {
                let fp = kind.footprint();
                if let Some(anchor) = self.placement_anchor(fp) {
                    let valid = self
                        .world
                        .can_build(kind, anchor.x, anchor.y, self.build_dir, self.build_mode)
                        .is_ok();
                    let (tr, tg, tb) = if valid {
                        (0.28, 0.94, 0.64)
                    } else {
                        (1.00, 0.30, 0.24)
                    };
                    let gcx = anchor.x as f32 + fp.w as f32 * 0.5;
                    let gcy = anchor.y as f32 + fp.h as f32 * 0.5;
                    let gyaw = self.build_dir.quarter_turns_from_east() as f32 * FRAC_PI_2;

                    // Modelo 3D técnico CAD real de la máquina (`glow = -2.0` -> dither 2×2 con sombreado CAD)
                    match kind {
                        BuildKind::Belt => {
                            let (bshape, _) = infer_belt_shape(&self.world, anchor, self.build_dir);
                            let ghost_belt_mesh = match bshape {
                                BeltShape::Straight => MeshId::BeltStraightFrame,
                                BeltShape::CornerFromNorth => MeshId::BeltCurveCCWFrame,
                                BeltShape::CornerFromSouth => MeshId::BeltCurveCWFrame,
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                ghost_belt_mesh,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Underground => {
                            let will_be_exit = self.world.infer_underground_is_exit(
                                anchor.x,
                                anchor.y,
                                self.build_dir,
                            );
                            let hyaw = if will_be_exit {
                                gyaw + std::f32::consts::PI
                            } else {
                                gyaw
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::UndergroundHood,
                                gcx,
                                gcy,
                                0.0,
                                hyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            if will_be_exit {
                                if let Some((_, dist)) =
                                    self.world.find_underground_entrance(anchor, self.build_dir)
                                {
                                    let (dx, dy) = self.build_dir.delta();
                                    let ent_pos = Position {
                                        x: anchor.x - dx * dist,
                                        y: anchor.y - dy * dist,
                                    };
                                    emit_tunnel_span(
                                        &mut self.mesh_buckets_buf,
                                        ent_pos,
                                        self.build_dir,
                                        dist,
                                    );
                                }
                            }
                        }
                        BuildKind::Inserter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::InserterBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let preview_sw = (self.sim_time * 1.8).sin() * 0.5 + 0.5;
                            let arm_yaw = gyaw + std::f32::consts::PI * (1.0 - preview_sw);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::InserterArm,
                                gcx,
                                gcy,
                                0.0,
                                arm_yaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Miner => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MinerBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MinerAuger,
                                gcx,
                                gcy,
                                0.0,
                                gyaw + self.sim_time * 3.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Smelter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SmelterHall,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Assembler => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::AssemblerBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::AssemblerWelder,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Splitter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SplitterFrame,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Silo => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SiloBase,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SiloDish,
                                gcx,
                                gcy,
                                1.25,
                                self.sim_time * 0.4,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Lab => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::LabBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::LabCore,
                                gcx,
                                gcy,
                                0.0,
                                self.sim_time * 2.2,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::PowerPole => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::PowerPole,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let zone_w = (POLE_SUPPLY_RADIUS * 2 + 1) as f32;
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::GhostBox,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                zone_w,
                                zone_w,
                                0.16,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -0.62,
                            );
                            // Vista previa en vivo de los cables catenarios 3D que se tenderán al colocar este Poste!
                            let new_top = [gcx, gcy, 1.62];
                            if pole_can_link_ev07(anchor) {
                                push_cable(
                                    &mut self.mesh_buckets_buf,
                                    new_top,
                                    EV07_WIRE_ANCHOR,
                                    0.022,
                                    0.35,
                                    1.45,
                                    1.65,
                                    0.25,
                                );
                            }
                            for (ppos, pid) in self.world.spatial_entries() {
                                if self.world.power_poles.get(pid).is_some()
                                    && poles_within_wire_range(anchor, ppos)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        new_top,
                                        [ppos.x as f32 + 0.5, ppos.y as f32 + 0.5, 1.62],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                } else if self.world.coal_generators.get(pid).is_some()
                                    && pole_can_link_generator(anchor, ppos)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        new_top,
                                        [ppos.x as f32 + 1.0, ppos.y as f32 + 1.0, 1.54],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                }
                            }
                        }
                        BuildKind::Depot => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::DepotBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::CoalGenerator => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::CoalGenBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let (sy_g, cy_g) = gyaw.sin_cos();
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::CoalGenRotor,
                                gcx + 0.18 * cy_g - 0.81 * sy_g,
                                gcy + 0.18 * sy_g + 0.81 * cy_g,
                                0.50,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                self.sim_time * 4.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            // Vista previa de conexión aérea al Poste Eléctrico más cercano (`<= 6` celdas)
                            let gen_top = [gcx, gcy, 1.54];
                            for (ppos, pid) in self.world.spatial_entries() {
                                if self.world.power_poles.get(pid).is_some()
                                    && pole_can_link_generator(ppos, anchor)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        gen_top,
                                        [ppos.x as f32 + 0.5, ppos.y as f32 + 0.5, 1.62],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                }
                            }
                        }
                    }

                    // Marco base esquinero + flechas 3D de puertos de Entrada/Salida
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::GhostBox,
                        gcx,
                        gcy,
                        0.0,
                        gyaw,
                        fp.w as f32,
                        fp.h as f32,
                        1.0,
                        0.0,
                        tr,
                        tg,
                        tb,
                        -0.70,
                    );
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        kind,
                        anchor.x,
                        anchor.y,
                        self.build_dir,
                    );
                }
            }
            Tool::Slab => {
                if let Some((hx, hy)) = self.hover_cell {
                    let already = self.world.has_slab(hx, hy);
                    let valid = self.world.can_place_slab(hx, hy, self.build_mode).is_ok();
                    let (gr, gg, gb, galpha) = if !valid {
                        (1.0, 0.24, 0.22, -0.76)
                    } else if already {
                        (0.32, 0.90, 1.00, -0.45)
                    } else {
                        (0.24, 0.96, 0.62, -0.68)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::GhostBox,
                        hx as f32 + 0.5,
                        hy as f32 + 0.5,
                        0.0,
                        0.0,
                        0.98,
                        0.98,
                        0.16,
                        0.0,
                        gr,
                        gg,
                        gb,
                        galpha,
                    );
                }
            }
            Tool::Demolish => {
                if let Some((hx, hy)) = self.hover_cell {
                    if let Some(eid) = self.world.entity_at(hx, hy) {
                        let anchor = self
                            .world
                            .positions
                            .get(eid)
                            .copied()
                            .unwrap_or(Position { x: hx, y: hy });
                        let fp = self.world.footprint_of(eid);
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            anchor.x as f32 + fp.w as f32 * 0.5,
                            anchor.y as f32 + fp.h as f32 * 0.5,
                            0.0,
                            0.0,
                            fp.w as f32 * 1.04,
                            fp.h as f32 * 1.04,
                            1.35,
                            0.0,
                            1.0,
                            0.28,
                            0.22,
                            -0.78,
                        );
                    } else if self.world.has_slab(hx, hy) {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            hx as f32 + 0.5,
                            hy as f32 + 0.5,
                            0.0,
                            0.0,
                            0.98,
                            0.98,
                            0.18,
                            0.0,
                            1.0,
                            0.36,
                            0.24,
                            -0.62,
                        );
                    }
                }
            }
            Tool::Inspect => {
                if let Some((hx, hy)) = self.hover_cell {
                    if let Some(eid) = self.world.entity_at(hx, hy) {
                        let anchor = self
                            .world
                            .positions
                            .get(eid)
                            .copied()
                            .unwrap_or(Position { x: hx, y: hy });
                        let fp = self.world.footprint_of(eid);
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            anchor.x as f32 + fp.w as f32 * 0.5,
                            anchor.y as f32 + fp.h as f32 * 0.5,
                            0.0,
                            0.0,
                            fp.w as f32 * 1.02,
                            fp.h as f32 * 1.02,
                            0.45,
                            0.0,
                            0.94,
                            0.82,
                            0.48,
                            -0.55,
                        );
                        // Al inspeccionar una máquina existente, mostrar también sus puertos de Entrada/Salida o tramo subterráneo!
                        if let Some(m) = self.world.miners.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Miner,
                                anchor.x,
                                anchor.y,
                                m.dir,
                            );
                        } else if let Some(ins) = self.world.inserters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Inserter,
                                anchor.x,
                                anchor.y,
                                ins.dir,
                            );
                        } else if let Some(ug) = self.world.undergrounds.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Underground,
                                anchor.x,
                                anchor.y,
                                ug.dir,
                            );
                            if ug.is_exit {
                                if let Some((_, dist)) =
                                    self.world.find_underground_entrance(anchor, ug.dir)
                                {
                                    let (dx, dy) = ug.dir.delta();
                                    emit_tunnel_span(
                                        &mut self.mesh_buckets_buf,
                                        Position {
                                            x: anchor.x - dx * dist,
                                            y: anchor.y - dy * dist,
                                        },
                                        ug.dir,
                                        dist,
                                    );
                                }
                            } else if let Some((_, dist)) =
                                self.world.find_underground_exit(anchor, ug.dir)
                            {
                                emit_tunnel_span(&mut self.mesh_buckets_buf, anchor, ug.dir, dist);
                            }
                        } else if let Some(sm) = self.world.smelters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Smelter,
                                anchor.x,
                                anchor.y,
                                sm.dir,
                            );
                        } else if let Some(asm) = self.world.assemblers.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Assembler,
                                anchor.x,
                                anchor.y,
                                asm.dir,
                            );
                        } else if let Some(sp) = self.world.splitters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Splitter,
                                anchor.x,
                                anchor.y,
                                sp.dir,
                            );
                        } else if self.world.silos.get(eid).is_some() {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Silo,
                                anchor.x,
                                anchor.y,
                                Dir::East,
                            );
                        } else if let Some(lab) = self.world.labs.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Lab,
                                anchor.x,
                                anchor.y,
                                lab.dir,
                            );
                        }
                    } else {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            hx as f32 + 0.5,
                            hy as f32 + 0.5,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            0.20,
                            0.0,
                            0.85,
                            0.74,
                            0.46,
                            -0.28,
                        );
                    }
                }
            }
        }

        // Marco 3D FICSIT ámbar + telemetría en tiempo real (`out[103..112]`) para la máquina seleccionada
        if let Some((sx, sy)) = self.selected_cell {
            if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
                let pod_working =
                    self.world.research.active_tech.is_some() && self.world.pod_lab.modules > 0;
                out[103] = 6.0; // Cápsula EV-07 (Núcleo I+D Fase 2)
                out[104] = -3.0;
                out[105] = 9.0;
                out[106] = 0.0;
                out[107] = if self.world.research.all_unlocked() || pod_working {
                    1.0
                } else {
                    2.0
                };
                out[108] = if pod_working {
                    (self.world.pod_lab.timer / POD_RESEARCH_TIME).clamp(0.0, 1.0)
                } else {
                    self.world.research.active_progress_ratio()
                };
                out[109] = self.world.pod_lab.modules as f32;
                out[110] = LAB_MAX_MODULES as f32;
                out[111] = 60.0 / POD_RESEARCH_TIME;
                out[118] = self.world.pod_lab.modules as f32;
                if let Some(net) = self
                    .world
                    .power
                    .ev07_network
                    .and_then(|nid| self.world.power.networks.get(nid))
                {
                    out[157] = net.capacity_mw;
                    out[158] = net.demand_mw;
                    out[159] = if net.tripped { 1.0 } else { 0.0 };
                }
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    ESCAPE_POD_WORLD_X / cell_f,
                    ESCAPE_POD_WORLD_Y / cell_f,
                    0.0,
                    0.0,
                    2.6,
                    2.2,
                    0.85,
                    0.0,
                    0.96,
                    0.56,
                    0.14,
                    -0.78,
                );
                // Chevrons cian mostrando claramente los puertos Oeste (`x=0, y=8..=11`) hacia EV-07
                for ry in 8..=11 {
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        0.32 - chev_slide,
                        ry as f32 + 0.5,
                        0.02,
                        std::f32::consts::PI,
                        0.82,
                        0.82,
                        1.0,
                        0.0,
                        0.28,
                        0.94,
                        1.00,
                        -0.86,
                    );
                }
            } else if let Some(eid) = self.world.entity_at(sx, sy) {
                let anchor = self
                    .world
                    .positions
                    .get(eid)
                    .copied()
                    .unwrap_or(Position { x: sx, y: sy });
                let fp = self.world.footprint_of(eid);
                out[104] = anchor.x as f32;
                out[105] = anchor.y as f32;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    anchor.x as f32 + fp.w as f32 * 0.5,
                    anchor.y as f32 + fp.h as f32 * 0.5,
                    0.0,
                    0.0,
                    fp.w as f32 * 1.05,
                    fp.h as f32 * 1.05,
                    0.68,
                    0.0,
                    0.98,
                    0.56,
                    0.14,
                    -0.82,
                );
                if let Some(b) = self.world.belts.get(eid) {
                    out[103] = 1.0;
                    out[106] = b.dir.quarter_turns_from_east() as f32;
                    let jammed = b.item.is_some() && b.progress >= 0.98;
                    out[107] = if jammed { 3.0 } else { 1.0 };
                    out[108] = b.progress.clamp(0.0, 1.0);
                    out[109] = b.item.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = 0.0;
                    out[111] = 120.0;
                    out[118] = b.item.is_some() as u32 as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Belt,
                        anchor.x,
                        anchor.y,
                        b.dir,
                    );
                } else if let Some(m) = self.world.miners.get(eid) {
                    out[103] = 2.0;
                    out[106] = m.dir.quarter_turns_from_east() as f32;
                    let vein_it = self.world.resource_at(anchor.x, anchor.y);
                    let has_vein = !self.world.require_veins || vein_it.is_some();
                    let jammed = m.timer >= m.interval * 0.99;
                    out[107] = if !has_vein || jammed { 3.0 } else { 1.0 };
                    out[108] = if has_vein {
                        (m.timer / m.interval.max(0.01)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    out[109] = if has_vein { 1.0 } else { 0.0 };
                    out[110] = if jammed { 1.0 } else { 0.0 };
                    out[111] = if has_vein {
                        60.0 / m.interval.max(0.05)
                    } else {
                        0.0
                    };
                    out[116] = vein_it.unwrap_or(m.output).index() as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Miner,
                        anchor.x,
                        anchor.y,
                        m.dir,
                    );
                } else if let Some(sm) = self.world.smelters.get(eid) {
                    out[103] = 3.0;
                    out[106] = sm.dir.quarter_turns_from_east() as f32;
                    out[107] = if sm.output_plates >= 6 {
                        3.0
                    } else if sm.timer > 0.001 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = (sm.timer / sm.craft_time.max(0.01)).clamp(0.0, 1.0);
                    out[109] = sm.input_ore as f32;
                    out[110] = sm.output_plates as f32;
                    out[111] = 60.0 / sm.craft_time.max(0.05);
                    out[116] = sm.mode as u8 as f32;
                    out[117] = sm
                        .active_ore
                        .map(|it| (it.index() + 1) as f32)
                        .unwrap_or(0.0);
                    out[118] = sm.output_plates as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Smelter,
                        anchor.x,
                        anchor.y,
                        sm.dir,
                    );
                } else if let Some(asm) = self.world.assemblers.get(eid) {
                    let def = asm.recipe.def();
                    let out_rate = (60.0 / def.craft_time.max(0.05))
                        * (def.output.1 as f32)
                        * asm.speed_multiplier();
                    out[103] = 9.0; // Ensambladora CNC
                    out[106] = asm.dir.quarter_turns_from_east() as f32;
                    out[107] = if asm.out_count >= 6 {
                        3.0
                    } else if asm.timer > 0.001 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = (asm.timer / def.craft_time.max(0.01)).clamp(0.0, 1.0);
                    out[109] = asm.in_a as f32;
                    out[110] = asm.in_b as f32;
                    out[111] = out_rate;
                    out[116] = asm.recipe.index() as f32;
                    out[117] = asm.out_count as f32;
                    out[118] = asm.out_count as f32;
                    out[119] = asm.tier as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Assembler,
                        anchor.x,
                        anchor.y,
                        asm.dir,
                    );
                } else if let Some(lab) = self.world.labs.get(eid) {
                    let working = lab
                        .project
                        .map_or(false, |t| self.world.research.can_research(t))
                        && lab.modules > 0;
                    out[103] = 10.0; // Laboratorio Modular 2×2
                    out[106] = lab.dir.quarter_turns_from_east() as f32;
                    out[107] = if working { 1.0 } else { 2.0 };
                    out[108] = (lab.timer / lab.research_time.max(0.1)).clamp(0.0, 1.0);
                    out[109] = lab.modules as f32;
                    out[110] = LAB_MAX_MODULES as f32;
                    out[111] = 60.0 / lab.research_time.max(0.1);
                    out[118] = lab.modules as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Lab,
                        anchor.x,
                        anchor.y,
                        lab.dir,
                    );
                } else if let Some(sp) = self.world.splitters.get(eid) {
                    out[103] = 4.0;
                    out[106] = sp.dir.quarter_turns_from_east() as f32;
                    out[107] = if sp.buffer.is_some() { 2.0 } else { 1.0 };
                    out[108] = (sp.rr_index as f32) / 3.0;
                    out[109] = sp.buffer.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = sp.rr_index as f32;
                    out[111] = 120.0;
                    out[116] = sp
                        .filter_left
                        .map(|it| (it.index() + 1) as f32)
                        .unwrap_or(0.0);
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Splitter,
                        anchor.x,
                        anchor.y,
                        sp.dir,
                    );
                } else if let Some(ug) = self.world.undergrounds.get(eid) {
                    out[103] = 7.0; // Cinta Subterránea
                    out[106] = ug.dir.quarter_turns_from_east() as f32;
                    let pair = if ug.is_exit {
                        self.world.find_underground_entrance(anchor, ug.dir)
                    } else {
                        self.world.find_underground_exit(anchor, ug.dir)
                    };
                    out[107] = if pair.is_some() { 1.0 } else { 2.0 };
                    out[108] = ug.progress.clamp(0.0, 1.0);
                    out[109] = ug.item.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = pair.map(|(_, d)| d as f32).unwrap_or(0.0);
                    out[111] = 120.0;
                    out[117] = if ug.is_exit { 1.0 } else { 0.0 };
                    out[118] = ug.item.is_some() as u32 as f32;
                    if let Some((pid, dist)) = pair {
                        out[118] = dist as f32;
                        if let Some(ppos) = self.world.positions.get(pid) {
                            out[119] = ppos.x as f32;
                            out[120] = ppos.y as f32;
                        }
                        if ug.is_exit {
                            let (dx, dy) = ug.dir.delta();
                            emit_tunnel_span(
                                &mut self.mesh_buckets_buf,
                                Position {
                                    x: anchor.x - dx * dist,
                                    y: anchor.y - dy * dist,
                                },
                                ug.dir,
                                dist,
                            );
                        } else {
                            emit_tunnel_span(&mut self.mesh_buckets_buf, anchor, ug.dir, dist);
                        }
                    }
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Underground,
                        anchor.x,
                        anchor.y,
                        ug.dir,
                    );
                } else if let Some(ins) = self.world.inserters.get(eid) {
                    out[103] = 8.0; // Brazo Insertador 3D
                    out[106] = ins.dir.quarter_turns_from_east() as f32;
                    out[107] = if ins.held.is_some() { 1.0 } else { 2.0 };
                    out[108] = ins.swing.clamp(0.0, 1.0);
                    out[109] = ins.held.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = ins.speed * 60.0;
                    out[111] = ins.speed * 30.0; // ciclo completo ida+vuelta items/min aprox
                    out[116] = ins.filter.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Inserter,
                        anchor.x,
                        anchor.y,
                        ins.dir,
                    );
                } else if let Some(silo) = self.world.silos.get(eid) {
                    out[103] = 5.0;
                    out[106] = 0.0;
                    out[107] = 1.0;
                    out[108] = ((silo.total() as f32) / 100.0).clamp(0.0, 1.0);
                    out[109] = silo.ore_count as f32;
                    out[110] = silo.plate_count as f32;
                    out[111] = self.plates_per_min;
                    out[118] = silo.total() as f32;
                    out[131] = silo.count_of(ItemType::CopperPlate) as f32;
                    out[132] = silo.count_of(ItemType::CopperWire) as f32;
                    out[133] = silo.count_of(ItemType::IronGear) as f32;
                    out[134] = silo.count_of(ItemType::Circuit) as f32;
                    out[135] = silo.count_of(ItemType::CopperOre) as f32;
                    out[145] = silo.count_of(ItemType::Coal) as f32;
                    out[178] = silo.count_of(ItemType::Wood) as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Silo,
                        anchor.x,
                        anchor.y,
                        Dir::East,
                    );
                } else if self.world.power_poles.get(eid).is_some() {
                    out[103] = 11.0; // Poste Eléctrico 3D
                    out[106] = 0.0;
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    let (cap, dem, peak, tripped) = net
                        .map(|n| (n.capacity_mw, n.demand_mw, n.peak_mw, n.tripped))
                        .unwrap_or((0.0, 0.0, 0.0, false));
                    out[107] = if tripped {
                        3.0
                    } else if cap > 0.01 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = if cap > 0.01 {
                        (dem / cap).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    out[109] = dem;
                    out[110] = cap;
                    out[111] = peak;
                } else if let Some(d) = self.world.depots.get(eid) {
                    out[103] = 13.0;
                    out[106] = d.dir.quarter_turns_from_east() as f32;
                    out[107] = 1.0;
                    out[109] = d.storage.total() as f32;
                    out[110] = autofact_core::DEPOT_MAX_ITEMS as f32;
                    out[117] = if d.role == autofact_core::DepotRole::Send {
                        0.0
                    } else {
                        1.0
                    };
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Depot,
                        anchor.x,
                        anchor.y,
                        d.dir,
                    );
                } else if let Some(cg) = self.world.coal_generators.get(eid) {
                    out[103] = 12.0; // Generador Térmico de Carbón 2×2
                    out[106] = cg.dir.quarter_turns_from_east() as f32;
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    let tripped = net.map(|n| n.tripped).unwrap_or(false);
                    let burning =
                        cg.has_fuel() && !tripped && !self.world.disabled_entities.contains(&eid);
                    out[107] = if tripped {
                        3.0
                    } else if burning {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = cg.burn_progress(COAL_GEN_BURN_TIME);
                    out[109] = cg.coal as f32;
                    out[110] = COAL_GEN_MAX_COAL as f32;
                    out[111] = if burning { COAL_GEN_OUTPUT_MW } else { 0.0 };
                    out[118] = cg.coal as f32;
                    out[178] = cg.wood as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::CoalGenerator,
                        anchor.x,
                        anchor.y,
                        cg.dir,
                    );
                }

                // Telemetría eléctrica dedicada de la entidad seleccionada (`out[157..=159]`)
                if self.world.require_power {
                    let pstat = self.world.entity_power_status(eid);
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    if let Some(n) = net {
                        out[157] = n.capacity_mw;
                        out[158] = n.demand_mw;
                        let mut flags = 0u32;
                        if n.tripped {
                            flags |= 1;
                        }
                        if pstat == EntityPowerStatus::NoGrid {
                            flags |= 2;
                        }
                        if pstat == EntityPowerStatus::NoGeneration {
                            flags |= 4;
                        }
                        out[159] = flags as f32;
                    } else if pstat == EntityPowerStatus::NoGrid {
                        out[157] = 0.0;
                        out[158] = 0.0;
                        out[159] = 2.0;
                    }
                }
            } else {
                self.selected_cell = None;
            }
        }

        // Volcar conteos e instancias contiguas por `MeshId` (`0..MESH_COUNT` -> `out[SCENE3D_COUNTS_OFFSET..]`)
        let mut total_inst_floats = 0usize;
        for (i, b) in self.mesh_buckets_buf.iter().enumerate() {
            out[SCENE3D_COUNTS_OFFSET + i] = (b.len() / SCENE3D_INST_FLOATS) as f32;
            total_inst_floats += b.len();
        }
        out.reserve(
            total_inst_floats
                + light_len * SCENE3D_LIGHT_FLOATS
                + self.vfx.particles.len() * SCENE3D_PARTICLE_FLOATS
                + 256,
        );
        for b in &self.mesh_buckets_buf {
            out.extend_from_slice(b);
        }

        // Volcar luces puntuales físicas cálidas (`out[94]`)
        out[94] = light_len as f32;
        for l in &lights[..light_len] {
            out.extend_from_slice(l);
        }

        // Volcar partículas 3D reales (con Frustum Culling para escalar a mega-fábricas planetarias):
        // (a) Columnas continuas de humo y pavesas saliendo exactamente de las 2 chimeneas reales 3D de cada Fundición y Generador Térmico,
        //     más chispas vivas 3D del Láser Extractor y penachos de humo en Restos Orbitales!
        let mut p_count = 0u32;
        if let Some((lx, ly)) = self.laser_active_cell {
            let cx = lx as f32 + 0.5;
            let cy = ly as f32 + 0.5;
            let hz = match self.laser_active_kind {
                2 => 0.52,
                3 => 0.36,
                4 => 0.42,
                _ => 0.16,
            };
            for k in 0..10 {
                let ph = (self.sim_time * 3.8 + k as f32 * 0.137).fract();
                let ang = k as f32 * 2.399 + self.sim_time * 7.5;
                let r = ph * 0.42;
                let px = cx + ang.cos() * r;
                let py = cy + ang.sin() * r;
                let pz = hz + ph * (1.0 - ph) * 0.85;
                let sz = 0.048 * (1.0 - ph * 0.55);
                let (sr, sg, sb) = if (k & 1) == 0 {
                    (0.25, 0.96, 1.00)
                } else {
                    (1.00, 0.72, 0.24)
                };
                out.extend_from_slice(&[px, py, pz, sz, sr, sg, sb, (1.0 - ph) * 0.95]);
                p_count += 1;
            }
        }
        if self.world.procedural_planet {
            for (&coord, chunk) in &self.world.chunks {
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for prop in &chunk.props {
                    if prop.kind != PropKind::OrbitalWreck
                        || chunk.cleared_props.contains(&(prop.lx, prop.ly))
                    {
                        continue;
                    }
                    let gx = base_gx + prop.lx as i32;
                    let gy = base_gy + prop.ly as i32;
                    if !aabb_in_frustum(
                        &mats.view_proj,
                        gx as f32,
                        gy as f32,
                        gx as f32 + 1.0,
                        gy as f32 + 1.0,
                        2.8,
                    ) {
                        continue;
                    }
                    let wx = gx as f32 + 0.5;
                    let wy = gy as f32 + 0.5;
                    for k in 0..3 {
                        let ph =
                            (self.sim_time * 0.48 + prop.variant as f32 * 0.19 + k as f32 * 0.33)
                                .fract();
                        let drift = ph * ph * 0.45;
                        out.extend_from_slice(&[
                            wx + drift * 0.42,
                            wy - drift * 0.24,
                            0.55 + ph * 1.35,
                            0.09 + ph * 0.20,
                            0.18,
                            0.20,
                            0.24,
                            (1.0 - ph) * 0.36,
                        ]);
                        p_count += 1;
                    }
                }
            }
        }
        for (pos, id) in self.world.spatial_entries() {
            if let Some(cg) = self.world.coal_generators.get(id) {
                let tripped = self
                    .world
                    .power_network_info_at_cell(pos.x, pos.y)
                    .map(|n| n.tripped)
                    .unwrap_or(false);
                if cg.has_fuel()
                    && !self.world.disabled_entities.contains(&id)
                    && !tripped
                    && aabb_in_frustum(
                        &mats.view_proj,
                        pos.x as f32,
                        pos.y as f32,
                        (pos.x + 2) as f32,
                        (pos.y + 2) as f32,
                        4.2,
                    )
                {
                    let cx = pos.x as f32 + 1.0;
                    let cy = pos.y as f32 + 1.0;
                    let yaw = cg.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                    let (sy_a, cy_a) = yaw.sin_cos();
                    let seed = (pos.x * 19 + pos.y * 31) as f32 * 0.29;
                    for (si, &ly) in [-0.34f32, 0.34f32].iter().enumerate() {
                        let sx0 = cx - 0.58 * cy_a - ly * sy_a;
                        let sy0 = cy - 0.58 * sy_a + ly * cy_a;
                        for k in 0..4 {
                            let ph =
                                (self.sim_time * 0.72 + seed + si as f32 * 0.41 + k as f32 * 0.25)
                                    .fract();
                            let drift = ph * ph * 0.52;
                            let px = sx0
                                + drift * 0.55
                                + (self.sim_time * 2.1 + k as f32).sin() * 0.04 * ph;
                            let py = sy0 - drift * 0.28;
                            let pz = 1.94 + ph * 1.45;
                            let sz = 0.11 + ph * 0.24;
                            let alpha = (1.0 - ph) * 0.48;
                            out.extend_from_slice(&[px, py, pz, sz, 0.16, 0.17, 0.20, alpha]);
                            p_count += 1;
                        }
                        let e_ph = (self.sim_time * 1.65 + seed + si as f32 * 0.5).fract();
                        out.extend_from_slice(&[
                            sx0 + (self.sim_time * 5.0 + si as f32).sin() * 0.05,
                            sy0,
                            1.92 + e_ph * 0.75,
                            0.046 * (1.0 - e_ph * 0.5),
                            1.0,
                            0.56,
                            0.16,
                            (1.0 - e_ph) * 0.88,
                        ]);
                        p_count += 1;
                    }
                }
            }
            let Some(sm) = self.world.smelters.get(id) else {
                continue;
            };
            if !aabb_in_frustum(
                &mats.view_proj,
                pos.x as f32,
                pos.y as f32,
                (pos.x + 2) as f32,
                (pos.y + 2) as f32,
                3.8,
            ) {
                continue;
            }
            let cx = pos.x as f32 + 1.0;
            let cy = pos.y as f32 + 1.0;
            let yaw = sm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
            let (sy_a, cy_a) = yaw.sin_cos();
            let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                (cx + lx * cy_a - ly * sy_a, cy + lx * sy_a + ly * cy_a)
            };
            let active = smelter_visual_active(&self.world, id);
            if !active {
                continue;
            }
            let seed = (pos.x * 13 + pos.y * 29) as f32 * 0.37;

            let puffs_per_stack = if active { 5 } else { 2 };
            for (st_idx, &sy_local) in [-0.44f32, 0.44f32].iter().enumerate() {
                if !active && st_idx == 1 {
                    continue;
                }
                let (sx0, sy0) = rot_local(-0.46, sy_local);
                for k in 0..puffs_per_stack {
                    let phase = (self.sim_time * (if active { 0.72 } else { 0.34 })
                        + seed
                        + st_idx as f32 * 0.43
                        + k as f32 / puffs_per_stack as f32)
                        .fract();
                    // Deriva suave de viento hacia el Noreste al ganar altura
                    let wx =
                        sx0 + phase * 0.34 + (self.sim_time * 2.1 + k as f32).sin() * 0.035 * phase;
                    let wy =
                        sy0 - phase * 0.22 + (self.sim_time * 1.7 + k as f32).cos() * 0.030 * phase;
                    let wz = 2.08 + phase * (if active { 1.48 } else { 0.85 });
                    let sz = if active {
                        0.10 + phase * 0.26
                    } else {
                        0.07 + phase * 0.14
                    };
                    let alpha = (1.0 - phase) * phase.sqrt() * (if active { 0.56 } else { 0.22 });
                    let warm =
                        (1.0 - phase * 1.8).clamp(0.0, 1.0) * (if active { 0.35 } else { 0.08 });
                    out.extend_from_slice(&[
                        wx,
                        wy,
                        wz,
                        sz,
                        0.28 + warm * 0.45,
                        0.26 + warm * 0.18,
                        0.27,
                        alpha,
                    ]);
                    p_count += 1;
                }
            }

            // Pavesas incandescentes ascendiendo sobre el crisol frontal abierto cuando está fundiendo
            if active {
                let (hx0, hy0) = rot_local(0.24, 0.0);
                for k in 0..3 {
                    let phase = (self.sim_time * 1.35 + seed * 1.7 + k as f32 * 0.333).fract();
                    let swirl = self.sim_time * 4.2 + k as f32 * 2.1;
                    let ex = hx0 + swirl.cos() * 0.11 * phase + phase * 0.12;
                    let ey = hy0 + swirl.sin() * 0.11 * phase - phase * 0.08;
                    let ez = 1.06 + phase * 1.15;
                    out.extend_from_slice(&[
                        ex,
                        ey,
                        ez,
                        0.048 * (1.0 - phase * 0.45),
                        1.0,
                        0.62 - phase * 0.28,
                        0.16,
                        (1.0 - phase) * 0.92,
                    ]);
                    p_count += 1;
                }
            }
        }

        // Chispas cian/eléctricas de arco CNC sobre Ensambladoras activas!
        for (pos, id) in self.world.spatial_entries() {
            let Some(asm) = self.world.assemblers.get(id) else {
                continue;
            };
            if asm.timer <= 0.001 || asm.out_count >= 6 {
                continue;
            }
            let fp = asm.footprint();
            let fp_sc = fp.w as f32 / 2.0;
            let cx = pos.x as f32 + fp.w as f32 * 0.5;
            let cy = pos.y as f32 + fp.h as f32 * 0.5;
            let yaw = asm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
            let (sy_a, cy_a) = yaw.sin_cos();
            let seed = (pos.x * 11 + pos.y * 19) as f32 * 0.41;
            let t_cnc = self.sim_time * 5.6 + seed;
            let wx_l = (t_cnc * 1.3).sin() * 0.24 * fp_sc;
            let wy_l = (t_cnc * 2.1).cos() * 0.22 * fp_sc;
            let ax0 = cx + wx_l * cy_a - wy_l * sy_a;
            let ay0 = cy + wx_l * sy_a + wy_l * cy_a;
            for k in 0..3 {
                let ph = (self.sim_time * 2.6 + seed + k as f32 * 0.333).fract();
                let ang = seed * 3.1 + k as f32 * 2.09 + self.sim_time * 3.0;
                let rad = 0.05 + ph * 0.22;
                let sx = ax0 + ang.cos() * rad;
                let sy = ay0 + ang.sin() * rad;
                let sz_z = (0.56 + ph * 0.26 * (1.0 - ph)) * fp_sc;
                out.extend_from_slice(&[
                    sx,
                    sy,
                    sz_z,
                    0.042 * (1.0 - ph * 0.5),
                    0.26,
                    0.92,
                    1.0,
                    (1.0 - ph) * 0.90,
                ]);
                p_count += 1;
            }
        }

        // (b) Partículas transitorias de juego (chispas mineras, polvo de construcción, pulsos de Silo)
        for p in &self.vfx.particles {
            if matches!(p.kind, ParticleKind::Smoke | ParticleKind::Ember) {
                continue;
            }
            let t = (p.age / p.lifetime.max(0.01)).clamp(0.0, 1.0);
            let px = p.x / cell_f;
            let py = p.y / cell_f;
            let (pz, sz, r, g, b, alpha) = match p.kind {
                ParticleKind::Smoke | ParticleKind::Ember => unreachable!(),
                ParticleKind::Spark => (
                    0.34 + (1.0 - (2.0 * t - 1.0).powi(2)) * 0.42,
                    0.048 * (1.0 - t * 0.5),
                    1.0,
                    0.82,
                    0.42,
                    1.0 - t,
                ),
                ParticleKind::Dust => (
                    0.06 + t * 0.18,
                    0.08 + t * 0.11,
                    0.52,
                    0.49,
                    0.44,
                    (1.0 - t) * 0.36,
                ),
            };
            out.extend_from_slice(&[px, py, pz, sz, r, g, b, alpha]);
            p_count += 1;
        }
        // Si hay arco de soldadura activo, añadir destellos brillantes en la punta y a lo largo del haz
        if out[56] > 0.5 {
            let x0 = out[57];
            let y0 = out[58];
            let z0 = out[59];
            let x1 = out[60];
            let y1 = out[61];
            let z1 = out[62];
            let raw_t = out[63];
            let fade = raw_t.abs().clamp(0.0, 1.0);
            let (br, bg, bb) = if raw_t < 0.0 {
                (1.0, 0.38, 0.20)
            } else {
                (1.0, 0.86, 0.48)
            };
            for step in 0..=8 {
                let u = step as f32 / 8.0;
                let jx = ((self.sim_time * 43.0 + step as f32 * 3.1).sin())
                    * 0.025
                    * (1.0 - (2.0 * u - 1.0).abs());
                out.extend_from_slice(&[
                    x0 + (x1 - x0) * u + jx,
                    y0 + (y1 - y0) * u - jx,
                    z0 + (z1 - z0) * u + (u * (1.0 - u)) * 0.14,
                    if step == 8 { 0.14 } else { 0.065 },
                    br,
                    bg,
                    bb,
                    fade * 0.92,
                ]);
                p_count += 1;
            }
        }
        out[95] = p_count as f32;
    }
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
    let mut ui_pixels = vec![0u32; WIDTH * HEIGHT];
    let mut storage = native_storage::FileSaveStorage::new(&paths.save);
    let mut last_instant = Instant::now();
    let mut prev_left_down = false;

    loop {
        let (width, height) = window.get_size();
        buffer.resize(width * height, 0);
        ui_pixels.resize(width * height, 0);
        if window.take_close_request() {
            native_ui.request_native_exit(&session);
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
        native_ui.input(
            &mut session,
            &mut input,
            desktop_ui::Keys {
                inventory: window.is_key_pressed(Key::I, KeyRepeat::No),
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
            },
        );
        native_ui.update_native(&mut session, raw_dt, width, height, &input, &mut storage);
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
mod tests {
    use super::*;
    fn instance_glow(scene: &[f32], mesh: MeshId) -> f32 {
        let offset = SCENE3D_HEADER_FLOATS
            + (0..mesh as usize)
                .map(|i| scene[SCENE3D_COUNTS_OFFSET + i] as usize * SCENE3D_INST_FLOATS)
                .sum::<usize>();
        assert!(scene[SCENE3D_COUNTS_OFFSET + mesh as usize] > 0.0);
        scene[offset + 11]
    }
    #[test]
    fn furnace_heat_lights_and_smoke_follow_real_prerequisites_without_mutating_world() {
        let mut w = World::new();
        w.require_power = false;
        let id = w.spawn_smelter(8, 8, Dir::East, 1.0);
        w.smelters.get_mut(id).unwrap().input_ore = 3;
        let mut s = Session::new(w, HudConfig::maximal(), 1600, 1200);
        s.cam.enable_orbit_3d(1600.0, 1200.0);
        s.cam.center_on(9.0 * 32.0, 9.0 * 32.0, 1600.0, 1200.0);
        let mut scene = Vec::new();
        for state in 0..5 {
            s.world.disabled_entities.remove(&id);
            s.world.require_power = false;
            let sm = s.world.smelters.get_mut(id).unwrap();
            sm.input_ore = 3;
            sm.output_plates = 0;
            match state {
                1 => {
                    s.world.disabled_entities.insert(id);
                }
                2 => {
                    s.world.smelters.get_mut(id).unwrap().input_ore = 0;
                }
                3 => {
                    s.world.smelters.get_mut(id).unwrap().output_plates =
                        autofact_core::systems::SMELTER_MAX_OUTPUT;
                }
                4 => {
                    s.world.require_power = true;
                }
                _ => {}
            }
            let before = s.world.save_to_string();
            s.pack_3d_scene(2048.0, &mut scene);
            assert_eq!(before, s.world.save_to_string());
            if state == 0 {
                assert!(instance_glow(&scene, MeshId::SmelterCrucible) > 0.5);
                assert!(scene[94] > 0.0 && scene[95] > 0.0);
            } else {
                assert_eq!(
                    instance_glow(&scene, MeshId::SmelterCrucible),
                    0.0,
                    "state {state}"
                );
                assert_eq!(scene[95], 0.0, "smoke still emitted in state {state}");
            }
        }
    }
    #[test]
    fn generator_fire_turns_off_when_disabled_or_out_of_fuel() {
        let mut w = World::new();
        w.require_power = false;
        let id = w.spawn_coal_generator(8, 8, Dir::East);
        w.coal_generators.get_mut(id).unwrap().coal = 5;
        let mut s = Session::new(w, HudConfig::maximal(), 1600, 1200);
        s.cam.enable_orbit_3d(1600.0, 1200.0);
        s.cam.center_on(9.0 * 32.0, 9.0 * 32.0, 1600.0, 1200.0);
        let mut scene = Vec::new();
        s.pack_3d_scene(2048.0, &mut scene);
        assert!(instance_glow(&scene, MeshId::CoalGenBody) > 0.5);
        s.world.disabled_entities.insert(id);
        s.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(instance_glow(&scene, MeshId::CoalGenBody), 0.0);
        s.world.disabled_entities.remove(&id);
        s.world.coal_generators.get_mut(id).unwrap().coal = 0;
        s.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(instance_glow(&scene, MeshId::CoalGenBody), 0.0);
    }
    #[test]
    fn junction_connection_morph_is_identical_in_color_and_shadow_passes() {
        let extract = |s: &'static str| {
            s.split("vec3 connectedBeltPosition")
                .nth(1)
                .unwrap()
                .split("void main()")
                .next()
                .unwrap()
        };
        assert_eq!(
            extract(include_str!("../shaders/mesh3d.vert.glsl")),
            extract(include_str!("../shaders/shadow3d.vert.glsl"))
        );
    }

    #[test]
    fn v09_lab_inspector_and_selection_are_local_not_global() {
        let mut w = World::new();
        w.research.unlock(TechId::ModularLabs);
        w.research.active_tech = Some(TechId::LogisticNetwork);
        let a = w.spawn_lab(4, 4, Dir::East);
        let b = w.spawn_lab(8, 4, Dir::East);
        let mut s = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
        s.selected_cell = Some((4, 4));
        assert_eq!(s.selected_project(), None);
        assert!(s
            .compute_machine_ui()
            .unwrap()
            .detail_b
            .contains("Sin proyecto"));
        s.set_research_tech(TechId::AssemblerMk2);
        assert_eq!(
            s.world.labs.get(a).unwrap().project,
            Some(TechId::AssemblerMk2)
        );
        assert_eq!(s.world.labs.get(b).unwrap().project, None);
        assert_eq!(s.world.research.active_tech, Some(TechId::LogisticNetwork));
        match s.compute_machine_ui().unwrap().control {
            MachineControlKind::ResearchTree { active_tech, .. } => {
                assert_eq!(active_tech, Some(TechId::AssemblerMk2))
            }
            _ => panic!("expected research controls"),
        }
        s.clear_selected_project();
        assert_eq!(s.selected_project(), None);
        assert_eq!(s.world.research.active_tech, Some(TechId::LogisticNetwork));
        s.selected_cell = Some((-3, 9));
        s.clear_selected_project();
        assert_eq!(s.world.research.active_tech, None);
    }

    struct MemSave(String);
    impl SaveStorage for MemSave {
        fn save(&mut self, s: &str) -> Result<(), String> {
            self.0 = s.to_string();
            Ok(())
        }
        fn load(&mut self) -> Result<String, String> {
            Ok(self.0.clone())
        }
    }

    #[test]
    fn phase4_station_truck_cargo_ports_and_radar_emit() {
        let mut w = World::new();
        let h = w.spawn_depot(2, 2, Dir::East);
        let d = w.spawn_depot(14, 2, Dir::East);
        w.depots
            .get_mut(h)
            .unwrap()
            .storage
            .add(ItemType::CopperPlate, 24);
        w.set_depot_target(h, d);
        for _ in 0..28 {
            w.step(0.05);
        }
        let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
        session.enable_3d_camera(WIDTH, HEIGHT);
        session.selected_cell = Some((2, 2));
        let mut scene = Vec::new();
        session.pack_3d_scene(1024.0, &mut scene);
        assert_eq!(scene[103], 13.0);
        assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::DepotBase as usize] >= 2.0);
        assert_eq!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::TruckChassis as usize],
            1.0
        );
        assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::ItemCopperPlate as usize] >= 1.0);
        assert!(scene[SCENE3D_COUNTS_OFFSET + MeshId::PortChevron as usize] > 0.0);
        let mut radar = vec![0; MINIMAP_W * MINIMAP_H];
        session.pack_minimap(&mut radar);
        assert!(radar.contains(&26));
        assert!(radar.contains(&27));
        let meshes = mesh3d::MeshLibrary::build();
        assert!(meshes.ranges[MeshId::DepotBase as usize].index_count > 0);
        assert!(meshes.ranges[MeshId::TruckChassis as usize].index_count > 0);
    }

    #[test]
    fn smart_belt_drag_orients_corners_and_hotbar_selects_tools() {
        let mut session = Session::new(World::starter(), HudConfig::maximal(), WIDTH, HEIGHT);
        let mut save = MemSave(String::new());

        // Activar modo Costos y seleccionar Cinta [1]
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                toggle_mode_pressed: true,
                tool_hotkey: Some(1),
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.build_mode, BuildMode::Cost);
        assert_eq!(session.tool, Tool::Build(BuildKind::Belt));

        // Arrastrar cinta de (7,10) -> (8,10) -> (8,11) formando una esquina Este -> Sur
        let p0 = session.cam.world_to_screen(7.5 * 32.0, 10.5 * 32.0);
        let p1 = session.cam.world_to_screen(8.5 * 32.0, 10.5 * 32.0);
        let p2 = session.cam.world_to_screen(8.5 * 32.0, 11.5 * 32.0);

        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(p0),
                left_down: true,
                left_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(p1),
                left_down: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(p2),
                left_down: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);

        // 3 cintas colocadas (-3 placas de la Mochila inicial de 36 -> quedan 33), y la esquina (8,10) apuntando al Sur
        assert_eq!(session.world.backpack.get(ItemType::Plate), 33);
        assert_eq!(
            session
                .world
                .belts
                .get(session.world.belt_at(7, 10).unwrap())
                .unwrap()
                .dir,
            Dir::East
        );
        assert_eq!(
            session
                .world
                .belts
                .get(session.world.belt_at(8, 10).unwrap())
                .unwrap()
                .dir,
            Dir::South
        );
        assert_eq!(
            session
                .world
                .belts
                .get(session.world.belt_at(8, 11).unwrap())
                .unwrap()
                .dir,
            Dir::South
        );

        // Clic derecho corto (sin arrastrar) sobre (8,11) demuele y reembolsa +1 placa a Mochila -> 34
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(p2),
                right_down: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(p2),
                right_down: false,
                ..Default::default()
            },
            &mut save,
        );
        assert!(session.world.belt_at(8, 11).is_none());
        assert_eq!(session.world.backpack.get(ItemType::Plate), 34);
    }

    #[test]
    fn phase1_goal_triggers_without_false_spike_on_refund() {
        let mut session = Session::new(World::demo(), HudConfig::maximal(), WIDTH, HEIGHT);
        let mut save = MemSave(String::new());
        assert!(!session.goal_reached);

        // Avanzar 10 segundos a 60 FPS -> la fábrica demo supera ampliamente las 30 placas/min
        for _ in 0..600 {
            session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        }
        assert!(session.goal_reached);
        assert!(session.plates_per_min >= PHASE1_GOAL_PLATES_PER_MIN);
    }

    #[test]
    fn solid_factories_collide_and_belts_push_player() {
        let mut w = World::new();
        w.require_veins = false;
        w.spawn_smelter(10, 10, Dir::East, 1.2);
        w.spawn_belt(6, 10, Dir::East);

        let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
        let mut save = MemSave(String::new());

        // 1) Pararse quieto sobre la cinta (6,10) empuja suavemente al jugador hacia el Este (+X)
        session.player_x = 6.2 * CELL as f32;
        session.player_y = 10.5 * CELL as f32;
        let x_start = session.player_x;
        for _ in 0..10 {
            session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        }
        assert!(
            session.player_x > x_start + 5.0,
            "la cinta debe empujar suavemente al ingeniero"
        );

        // 2) Caminar directo hacia la Fundición 2×2 en (10..12, 10..12) detiene la penetración física
        session.player_x = 9.4 * CELL as f32;
        session.player_y = 10.8 * CELL as f32;
        for _ in 0..45 {
            session.update(
                1.0 / 60.0,
                WIDTH,
                HEIGHT,
                &FrameInput {
                    move_x: 1.0,
                    ..Default::default()
                },
                &mut save,
            );
        }
        let smelter_left_wall = 10.0 * CELL as f32 + 2.2;
        assert!(
            session.player_x <= smelter_left_wall - PLAYER_RADIUS + 0.5,
            "el ingeniero no debe atravesar la pared de la Fundición 2x2 (player_x={}, wall={})",
            session.player_x,
            smelter_left_wall
        );
    }

    #[test]
    fn pipette_smart_belt_overwrite_and_solar_cycle_work_deterministically() {
        let mut w = World::starter();
        w.spawn_smelter(10, 6, Dir::South, 1.2);
        let b0 = w.spawn_belt(7, 12, Dir::East);
        let b1 = w.spawn_belt(8, 12, Dir::East);
        w.belts.get_mut(b1).unwrap().item = Some(ItemType::Plate);

        let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
        session.build_mode = BuildMode::Cost;
        let mut save = MemSave(String::new());
        let plates_before = session.world.total_plates_in_silos();

        // 1) Pipeta [Q] sobre Fundición 2×2 orientada al Sur copia tipo + rotación
        let sm_screen = session.cam.world_to_screen(10.5 * 32.0, 6.5 * 32.0);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(sm_screen),
                pipette_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.tool, Tool::Build(BuildKind::Smelter));
        assert_eq!(session.build_dir, Dir::South);

        // Segunda pulsación de [Q] sobre la misma máquina limpia el cursor a Inspect
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(sm_screen),
                pipette_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.tool, Tool::Inspect);

        // Pipeta [Q] sobre veta libre en (4, 6) equipa automáticamente Minero
        let vein_screen = session.cam.world_to_screen(4.5 * 32.0, 6.5 * 32.0);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(vein_screen),
                pipette_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.tool, Tool::Build(BuildKind::Miner));

        // 2) Smart Belt Overwrite: arrastrar Cinta de (8,12) -> (7,12) invierte ambas al Oeste con 0 costo y conserva ítem
        let s8 = session.cam.world_to_screen(8.5 * 32.0, 12.5 * 32.0);
        let s7 = session.cam.world_to_screen(7.5 * 32.0, 12.5 * 32.0);
        session.tool = Tool::Build(BuildKind::Belt);
        session.build_dir = Dir::West;
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(s8),
                left_down: true,
                left_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(s7),
                left_down: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        assert_eq!(session.world.total_plates_in_silos(), plates_before);
        assert_eq!(session.world.belts.get(b1).unwrap().dir, Dir::West);
        assert_eq!(
            session.world.belts.get(b1).unwrap().item,
            Some(ItemType::Plate)
        );
        assert_eq!(session.world.belts.get(b0).unwrap().dir, Dir::West);

        // 3) Ciclo Solar dinámico + alternancia con [L]
        assert_eq!(session.solar_mode, SolarMode::AutoCycle);
        session.solar_phase = 18.6 / 24.0; // Atardecer dorado
        let (_, twi_dusk, _, _) = session.solar_state();
        assert!(
            twi_dusk > 0.65,
            "el atardecer debe activar tinte dorado uTwilight"
        );

        session.cycle_solar_mode();
        assert_eq!(session.solar_mode, SolarMode::FixedDay);
        session.cycle_solar_mode();
        assert_eq!(session.solar_mode, SolarMode::FixedNight);
        let mut buf = Vec::new();
        session.enable_3d_camera(WIDTH, HEIGHT);
        session.pack_3d_scene(2048.0, &mut buf);
        assert!(buf[112] > 0.99 && buf[102] > 0.99);
    }

    #[test]
    fn left_click_opens_machine_ui_and_configures_inserter_and_splitter_filters() {
        let mut w = World::starter();
        let ins_id = w.spawn_inserter(9, 9, Dir::East, None);
        let sp_id = w.spawn_splitter(11, 9, Dir::East);

        let mut session = Session::new(w, HudConfig::maximal(), WIDTH, HEIGHT);
        let mut save = MemSave(String::new());

        // 1) Incluso teniendo una herramienta de construcción activa (`Tool::Build(Smelter)`),
        //    hacer Clic Izquierdo sobre un Brazo Insertador ya colocado abre su Interfaz de Maquinaria!
        session.tool = Tool::Build(BuildKind::Smelter);
        let ins_screen = session.cam.world_to_screen(9.5 * 32.0, 9.5 * 32.0);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(ins_screen),
                left_down: true,
                left_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        assert_eq!(session.selected_cell, Some((9, 9)));

        // 2) Hacer Clic Izquierdo en la píldora "MenaFe" (col 1, fila 0 de la matriz 3×3) configura el filtro!
        let (ux0, uy0, _, _) = hud::machine_ui_rect(WIDTH, HEIGHT).unwrap();
        let mena_btn = ((ux0 + 10 + 97 + 24) as f32, (uy0 + 108) as f32);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(mena_btn),
                left_down: true,
                left_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(1.0 / 60.0, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        assert_eq!(
            session.world.inserters.get(ins_id).unwrap().filter,
            Some(ItemType::Ore)
        );

        // 3) En modo Cursor (`Inspect`), Clic Izquierdo sobre el Splitter (11,9) abre su interfaz y `F` cicla su filtro izquierdo!
        session.tool = Tool::Inspect;
        let sp_screen = session.cam.world_to_screen(11.5 * 32.0, 9.5 * 32.0);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(sp_screen),
                left_down: true,
                left_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                mouse_pos: Some(sp_screen),
                left_down: false,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.selected_cell, Some((11, 9)));

        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                cycle_filter_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(
            session.world.splitters.get(sp_id).unwrap().filter_left,
            Some(ItemType::Ore)
        );

        // 4) Ensambladora CNC: cambiar receta vía Machine UI y recoger con `[G]` desde un Silo cercano
        let asm_id = session
            .world
            .spawn_assembler(13, 9, Dir::East, RecipeId::CopperWire);
        session.select_at_cell(13, 9);
        session.apply_machine_ui_action(MachineUiAction::SetAssemblerRecipe(
            RecipeId::TelemetryModule,
        ));
        assert_eq!(
            session.world.assemblers.get(asm_id).unwrap().recipe,
            RecipeId::TelemetryModule
        );

        let silo_id = session.world.spawn_silo(16, 9);
        session
            .world
            .silos
            .get_mut(silo_id)
            .unwrap()
            .add_item(ItemType::CopperPlate, 12);
        session.select_at_cell(16, 9);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                collect_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.world.backpack.get(ItemType::CopperPlate), 12);
        assert_eq!(
            session
                .world
                .silos
                .get(silo_id)
                .unwrap()
                .count_of(ItemType::CopperPlate),
            0
        );

        // 5) Tecla `[T]` abre el Árbol Tecnológico de EV-07 y carga Módulos desde la Mochila
        session.world.backpack.add(ItemType::Circuit, 5);
        session.update(
            1.0 / 60.0,
            WIDTH,
            HEIGHT,
            &FrameInput {
                tech_tree_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert_eq!(session.selected_cell, Some((-3, 9)));
        session.apply_machine_ui_action(MachineUiAction::DepositResearchModules);
        assert_eq!(session.world.pod_lab.modules, 5);
        assert_eq!(session.world.backpack.get(ItemType::Circuit), 0);
    }

    #[test]
    fn open_planet_exploration_ficsit_slab_speed_and_frustum_culling() {
        let mut session = Session::new(
            World::starter_with_seed(0xC0A1_2026),
            HudConfig::maximal(),
            WIDTH,
            HEIGHT,
        );
        let mut save = MemSave(String::new());
        session.cam.projection = Projection::Orbit3D;
        session.cam.set_viewport(WIDTH as f32, HEIGHT as f32);

        // 1) Velocidad sobre Losa FICSIT (`+35%`) vs suelo planetario natural sin pavimentar
        session.player_x = 10.5 * CELL as f32;
        session.player_y = 10.5 * CELL as f32;
        session.player_vx = 0.0;
        session.player_vy = 0.0;
        assert!(session.world.has_slab(10, 10));
        let x0_slab = session.player_x;
        for _ in 0..12 {
            session.update(
                1.0 / 60.0,
                WIDTH,
                HEIGHT,
                &FrameInput {
                    move_x: 1.0,
                    ..Default::default()
                },
                &mut save,
            );
        }
        let dist_on_slab =
            (session.player_x - x0_slab).hypot(session.player_y - 10.5 * CELL as f32);

        // Teletransportar al Ingeniero a Estepa Basáltica natural lejos de la zona cero (`x = 75, y = 10`)
        session.player_x = 75.5 * CELL as f32;
        session.player_y = 10.5 * CELL as f32;
        session.player_vx = 0.0;
        session.player_vy = 0.0;
        assert!(!session.world.has_slab(75, 10));
        let x0_raw = session.player_x;
        for _ in 0..12 {
            session.update(
                1.0 / 60.0,
                WIDTH,
                HEIGHT,
                &FrameInput {
                    move_x: 1.0,
                    ..Default::default()
                },
                &mut save,
            );
        }
        let dist_on_raw = (session.player_x - x0_raw).hypot(session.player_y - 10.5 * CELL as f32);
        assert!(
            dist_on_slab > dist_on_raw * 1.28,
            "Losa FICSIT debe acelerar al Ingeniero ~+35% (slab={:.2}, raw={:.2})",
            dist_on_slab,
            dist_on_raw
        );
        // Al caminar en x=75 (chunk cx=2), ese chunk queda explorado automáticamente!
        assert!(session.world.is_chunk_explored(ChunkCoord::new(2, 0)));

        // 2) Frustum Culling 3D: generar 49 chunks (`7×7`), pero al empaquetar escena 3D solo se emiten los visibles!
        session.world.ensure_chunks_around(0, 0, 3);
        assert!(session.world.chunks.len() >= 49);
        let mut scene = Vec::new();
        session.pack_3d_scene(2048.0, &mut scene);
        let visible_terrain_chunks =
            scene[SCENE3D_COUNTS_OFFSET + MeshId::AlienTerrain as usize] as usize;
        assert!(
            visible_terrain_chunks > 0 && visible_terrain_chunks < 20,
            "Frustum culling debe descartar chunks fuera de cámara (visibles={} de {})",
            visible_terrain_chunks,
            session.world.chunks.len()
        );
        assert_eq!(scene[136] as u8, session.world.research.unlocked_mask);
    }

    #[test]
    fn power_pole_catenary_coal_generator_rotation_and_breaker_ui_work() {
        let mut session = Session::new(World::demo(), HudConfig::maximal(), WIDTH, HEIGHT);
        session.enable_3d_camera(WIDTH, HEIGHT);
        let mut save = MemSave(String::new());

        // 1) World::demo() incluye 45.0 MW activos (15.0 EV-07 + 2 × 15.0 Generadores Térmicos) + Postes + Catenarias 3D
        let mut scene = Vec::new();
        session.pack_3d_scene(2048.0, &mut scene);
        assert!(
            (scene[153] - 45.0).abs() < 0.05,
            "Demo debe reportar 45.0 MW de capacidad en out[153], obtuvo {}",
            scene[153]
        );
        assert!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::PowerPole as usize] >= 3.0,
            "Deben renderizarse Postes Eléctricos 3D"
        );
        assert!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::PowerCable as usize] >= 4.0,
            "Deben renderizarse catenarias 3D colgantes (`PowerCable`)"
        );

        // 2) Localizar uno de los Generadores Térmicos demo, centrar cámara y verificar malla + rotación `[R]` + `out[103] == 12`
        let gen_pos = session
            .world
            .spatial_entries()
            .find(|&(_, id)| session.world.coal_generators.get(id).is_some())
            .map(|(p, _)| p)
            .expect("debe existir al menos un Generador Térmico en demo");
        session.selected_cell = Some((gen_pos.x, gen_pos.y));
        session.cam.center_on(
            (gen_pos.x as f32 + 1.0) * CELL as f32,
            (gen_pos.y as f32 + 1.0) * CELL as f32,
            WIDTH as f32,
            HEIGHT as f32,
        );
        session.pack_3d_scene(2048.0, &mut scene);
        assert!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::CoalGenBody as usize] >= 1.0
                && scene[SCENE3D_COUNTS_OFFSET + MeshId::CoalGenRotor as usize] >= 1.0,
            "Debe renderizarse Generador Térmico 2x2 + Rueda Volante"
        );
        assert_eq!(scene[103] as i32, 12);
        let dir0 = scene[106] as i32;
        session.rotate_selected();
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(scene[106] as i32, (dir0 + 1) % 4);

        // 3) Provocar sobrecarga > 15.0 MW en una partida starter (`15.0 MW` de EV-07) y rearmar con `reset_fuse_pressed`
        session.world = World::starter();
        for i in 0..8 {
            let sx = (i % 4) * 2;
            let sy = if i < 4 { 6 } else { 11 };
            let gid = session.world.spawn_smelter(sx, sy, Dir::East, 1.6);
            session.world.smelters.get_mut(gid).unwrap().input_ore = 2;
        }
        session.world.refresh_power();
        // 8 hornos activos en la red de EV-07 + poste (6,9) = 20.0 MW > 15.0 MW -> salta disyuntor!
        session.update(0.25, WIDTH, HEIGHT, &FrameInput::default(), &mut save);
        assert!(session.world.power.any_tripped());
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(
            scene[156] as i32, 3,
            "out[156] debe reportar 3 (disyuntor saltado)"
        );

        // Demoler 3 hornos (12.5 MW <= 15.0 MW) y pulsar `reset_fuse_pressed` (`[E]`)
        assert!(session
            .world
            .demolish_at(2, 6, BuildMode::Sandbox)
            .is_some());
        assert!(session
            .world
            .demolish_at(4, 6, BuildMode::Sandbox)
            .is_some());
        assert!(session
            .world
            .demolish_at(6, 6, BuildMode::Sandbox)
            .is_some());
        session.update(
            0.10,
            WIDTH,
            HEIGHT,
            &FrameInput {
                reset_fuse_pressed: true,
                ..Default::default()
            },
            &mut save,
        );
        assert!(!session.world.power.any_tripped());
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(
            scene[156] as i32, 2,
            "out[156] debe reportar 2 (carga alta >80% a 12.5/15 MW)"
        );
        assert!(session
            .world
            .demolish_at(0, 6, BuildMode::Sandbox)
            .is_some());
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(
            scene[156] as i32, 1,
            "out[156] debe volver a 1 (red sana <=80% a 10.0/15 MW)"
        );
    }

    #[test]
    fn phase35_laser_extraction_and_handcraft_scene3d() {
        let mut session = Session::new(World::starter(), HudConfig::maximal(), WIDTH, HEIGHT);
        session.enable_3d_camera(WIDTH, HEIGHT);
        let mut save = MemSave(String::new());
        let mut scene = Vec::new();

        // 1) Al encuadrar el borde Sur (`(4, 21)`), `SCENE3D` emite Xeno-Bosques (`XenoTree`) y el Resto Orbital (`OrbitalWreck`)
        session.player_x = 4.5 * CELL as f32;
        session.player_y = 19.5 * CELL as f32;
        session.cam.center_on(
            4.5 * CELL as f32,
            21.0 * CELL as f32,
            WIDTH as f32,
            HEIGHT as f32,
        );
        session.pack_3d_scene(2048.0, &mut scene);
        assert!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::OrbitalWreck as usize] >= 1.0,
            "debe emitirse la malla 3D del Resto Orbital cercano"
        );
        assert!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::XenoTree as usize] >= 1.0
                || scene[SCENE3D_COUNTS_OFFSET + MeshId::BioShrub as usize] >= 1.0,
            "debe emitirse flora xeno-botánica en el perímetro"
        );

        // 2) Disparar Láser Extractor (`laser_held = true`) sobre el Resto Orbital `(5, 21)`:
        //    emite `MeshId::LaserBeam` durante el corte y al completar deposita piezas en Mochila + dispara popup!
        session.player_x = 5.5 * CELL as f32;
        session.player_y = 20.2 * CELL as f32;
        for _ in 0..4 {
            session.update(
                0.09,
                WIDTH,
                HEIGHT,
                &FrameInput {
                    laser_held: true,
                    ..Default::default()
                },
                &mut save,
            );
        }
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(
            scene[SCENE3D_COUNTS_OFFSET + MeshId::LaserBeam as usize],
            1.0,
            "debe emitirse el haz 3D `LaserBeam` mientras corta"
        );
        assert!(scene[172] > 0.25 && scene[172] < 0.99);

        for _ in 0..10 {
            session.update(
                0.09,
                WIDTH,
                HEIGHT,
                &FrameInput {
                    laser_held: true,
                    ..Default::default()
                },
                &mut save,
            );
        }
        assert!(session.world.backpack.get(ItemType::IronGear) >= 2);
        assert!(session.loot_popup_seq >= 1);

        // 3) Reclamar Bodega `EV-07` y encolar Taller Portátil (`CraftWire` ×2)
        assert!(session.claim_pod_cargo_action() >= 40);
        assert_eq!(session.enqueue_hand_craft_action(3, 2), 2);
        session.pack_3d_scene(2048.0, &mut scene);
        assert_eq!(scene[168] as u32, 2);
        assert_eq!(scene[169] as i32, 3);
    }
}

#[cfg(test)]
mod factory_motion_regression {
    use super::*;
    #[test]
    fn fresh_cost_mode_first_chain_and_expansion_work_without_free_materials() {
        let mut w = World::starter();
        for (kind, x, y, dir) in [
            (BuildKind::Miner, 6, 8, Dir::East),
            (BuildKind::Smelter, 8, 8, Dir::East),
            (BuildKind::Belt, 7, 8, Dir::East),
            (BuildKind::Belt, 10, 8, Dir::South),
            (BuildKind::Belt, 10, 9, Dir::East),
            (BuildKind::Belt, 11, 9, Dir::East),
            (BuildKind::Belt, 12, 9, Dir::South),
            (BuildKind::Belt, 12, 10, Dir::East),
        ] {
            assert!(
                w.build_structure(kind, x, y, dir, BuildMode::Cost).is_ok(),
                "{:?} {},{}",
                kind,
                x,
                y
            );
        }
        assert_eq!(w.backpack.get(ItemType::Plate), 10);
        for _ in 0..1200 {
            w.step(TICK_DT);
        }
        let silo = w.silo_at(13, 10).unwrap();
        assert!(w.silos.get(silo).unwrap().plate_count >= 8);
        for (kind, x, y, dir) in [
            (BuildKind::Miner, 6, 6, Dir::East),
            (BuildKind::Belt, 7, 6, Dir::South),
            (BuildKind::Belt, 7, 7, Dir::South),
        ] {
            assert!(w.build_structure(kind, x, y, dir, BuildMode::Cost).is_ok());
        }
        assert_eq!(w.backpack.get(ItemType::Plate), 0);
        let before = w.silos.get(silo).unwrap().plate_count;
        for _ in 0..600 {
            w.step(TICK_DT);
        }
        assert!(w.silos.get(silo).unwrap().plate_count > before);
    }
    #[test]
    fn machine_visual_clocks_freeze_on_manual_stop_and_reset_on_new_world() {
        let mut w = World::new();
        let id = w.spawn_smelter(8, 8, Dir::East, 100.0);
        w.smelters.get_mut(id).unwrap().input_ore = 20;
        let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1100, 820);
        struct Sink;
        impl SaveStorage for Sink {
            fn save(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn load(&mut self) -> Result<String, String> {
                Err("no save".into())
            }
        }
        let mut storage = Sink;
        for _ in 0..10 {
            s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
        }
        let t = s.machine_motion[&id];
        assert!(t > 0.0);
        s.world.disabled_entities.insert(id);
        for _ in 0..10 {
            s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
        }
        assert_eq!(t, s.machine_motion[&id]);
        s.world.disabled_entities.remove(&id);
        s.update(TICK_DT, 1100, 820, &FrameInput::default(), &mut storage);
        assert!(s.machine_motion[&id] > t);
        s.reset_metrics();
        assert!(s.machine_motion.is_empty());
    }
}

#[cfg(test)]
mod motion_cpu_profile {
    use super::*;
    /// Explicit opt-in CPU diagnostic; never part of game startup or the test gate.
    /// Not a graphics throughput benchmark. Run isolated with --release --ignored.
    #[test]
    #[ignore]
    fn isolated_motion_cpu_profile() {
        use std::hint::black_box;
        use std::time::Instant;
        struct Sink;
        impl SaveStorage for Sink {
            fn save(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn load(&mut self) -> Result<String, String> {
                Err("no save".into())
            }
        }
        let mut s = Session::new(World::demo(), HudConfig::maximal(), 1100, 820);
        let mut sink = Sink;
        let input = FrameInput::default();
        let mut scene = Vec::new();
        let mut update = std::time::Duration::ZERO;
        let mut pack = update;
        for i in 0..1200 {
            let t = Instant::now();
            s.update(TICK_DT, 1100, 820, &input, &mut sink);
            if i >= 200 {
                update += t.elapsed();
            }
            let t = Instant::now();
            s.pack_3d_scene(2048., &mut scene);
            if i >= 200 {
                pack += t.elapsed();
            }
            black_box(&scene);
        }
        eprintln!(
            "MOTION_CPU_PROFILE update_us={:.3} pack3d_us={:.3} frames=1000",
            update.as_secs_f64() * 1000.,
            pack.as_secs_f64() * 1000.
        );
        // Microprofile the history alone, with no world stepping cost included.
        for loaded in [false, true] {
            let mut w = World::new();
            for y in 0..40 {
                for x in 0..50 {
                    let id = w.spawn_belt(x, y, Dir::East);
                    if loaded {
                        let b = w.belts.get_mut(id).unwrap();
                        b.item = Some(ItemType::Ore);
                        b.progress = 0.5;
                    }
                }
            }
            let before = w.save_to_string();
            let mut m = factory_motion::BeltMotion::default();
            let t = Instant::now();
            for _ in 0..500 {
                m.before_step(black_box(&w));
                m.after_step(black_box(&w));
            }
            eprintln!(
                "MOTION_CPU_PROFILE history_2000_loaded={} tick_us={:.3}",
                loaded,
                t.elapsed().as_secs_f64() * 2000.
            );
            assert_eq!(before, w.save_to_string());
        }
    }
}

#[cfg(test)]
mod r3_pause_session_tests {
    use super::*;
    struct Sink;
    impl SaveStorage for Sink {
        fn save(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn load(&mut self) -> Result<String, String> {
            Err("unused".into())
        }
    }
    #[test]
    fn real_pause_input_preserves_accumulator_and_both_portal_cargo_samples() {
        let mut w = World::new();
        let sm = w.spawn_smelter(8, 8, Dir::East, 100.);
        w.smelters.get_mut(sm).unwrap().output_plates = 1;
        let id = w.spawn_belt(10, 8, Dir::East);
        let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1100, 820);
        let p = autofact_core::Position { x: 10, y: 8 };
        s.belt_motion.before_step(&s.world);
        s.world
            .step_with_belt_transfers(TICK_DT, &mut s.belt_transfers);
        s.belt_motion
            .after_step_with_transfers(&s.world, &s.belt_transfers);
        for phase in [0., 0.25, 0.5, 0.75, 0.99] {
            s.acc = phase * TICK_DT;
            let expected = s
                .belt_motion
                .arrival_visual(&s.world, id, p, phase, false)
                .unwrap();
            let saved = s.world.save_to_string();
            s.update(
                0.,
                1100,
                820,
                &FrameInput {
                    toggle_pause_pressed: true,
                    ..Default::default()
                },
                &mut Sink,
            );
            assert!(s.paused);
            for _ in 0..4 {
                s.update(0.02, 1100, 820, &FrameInput::default(), &mut Sink);
            }
            assert_eq!(s.acc, phase * TICK_DT);
            assert_eq!(saved, s.world.save_to_string());
            let frozen = s
                .belt_motion
                .arrival_visual(&s.world, id, p, s.acc / TICK_DT, true)
                .unwrap();
            assert!((expected.x - frozen.x).abs() < 0.00001);
            assert_eq!(expected.y, frozen.y);
            s.update(
                0.,
                1100,
                820,
                &FrameInput {
                    toggle_pause_pressed: true,
                    ..Default::default()
                },
                &mut Sink,
            );
            assert!(!s.paused);
            let resumed = s
                .belt_motion
                .arrival_visual(&s.world, id, p, s.acc / TICK_DT, false)
                .unwrap();
            assert_eq!((resumed.x, resumed.y), (frozen.x, frozen.y));
        }
    }
}

#[cfg(test)]
mod r7_assembled_clearance_tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::f32::consts::FRAC_PI_2;
    // Mirror the shared main/shadow vertex transform, including pitch and yaw.
    fn transformed(v: &[f32], i: &[f32], cx: f32, cy: f32, yaw: f32) -> [f32; 3] {
        let p = [v[0] * i[4], v[1] * i[5], v[2] * i[6]];
        let (sp, cp) = i[7].sin_cos();
        let (s, c) = i[3].sin_cos();
        let q = [p[0] * cp + p[2] * sp, p[1], -p[0] * sp + p[2] * cp];
        let x = q[0] * c - q[1] * s + i[0] - cx;
        let y = q[0] * s + q[1] * c + i[1] - cy;
        let (s, c) = yaw.sin_cos();
        [x * c + y * s, -x * s + y * c, q[2] + i[2]]
    }
    #[test]
    fn r7_actual_assembled_parts_clear_sampled_port_throats() {
        use mesh3d::{MeshId, MeshLibrary, VERT_FLOATS};
        let lib = MeshLibrary::build();
        let mut hits: BTreeMap<String, u64> = BTreeMap::new();
        let mut poses = 0;
        let mut examples = Vec::new();
        for kind in 0..5 {
            for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
                let mut w = World::new();
                let size = if kind == 0 {
                    1
                } else if kind == 1 {
                    2
                } else {
                    kind
                };
                let id = match kind {
                    0 => w.spawn_miner_dir(8, 8, dir, 0.2, ItemType::Ore),
                    1 => w.spawn_smelter(8, 8, dir, 100.),
                    _ => w.spawn_assembler_tier(
                        8,
                        8,
                        kind as u8 - 1,
                        dir,
                        autofact_core::RecipeId::IronGear,
                    ),
                };
                let size = if kind >= 2 { kind } else { size };
                let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1920, 1080);
                s.enable_3d_camera(1920, 1080);
                let mut scene = Vec::new();
                let half = size as f32 / 2.;
                let (cx, cy) = (8. + half, 8. + half);
                let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let parts: &[MeshId] = match kind {
                    0 => &[
                        MeshId::MinerBase,
                        MeshId::MinerAuger,
                        MeshId::MinerRam,
                        MeshId::MinerGear,
                    ],
                    1 => &[
                        MeshId::SmelterHall,
                        MeshId::SmelterCrucible,
                        MeshId::SmelterFan,
                    ],
                    2 => &[MeshId::AssemblerBody, MeshId::AssemblerWelder],
                    3 => &[MeshId::AssemblerBodyMk2, MeshId::AssemblerWelder],
                    _ => &[MeshId::AssemblerBodyMk3, MeshId::AssemblerWelder],
                };
                for phase in 0..16 {
                    s.machine_motion.insert(id, phase as f32 * 0.137);
                    s.pack_3d_scene(2048., &mut scene);
                    poses += 1;
                    for &mesh in parts {
                        let key = format!("{mesh:?}");
                        hits.entry(key.clone()).or_default();
                        let r = lib.ranges[mesh as usize];
                        let insts = &s.mesh_buckets_buf[mesh as usize];
                        assert_eq!(insts.len(), 12, "missing/culled part {mesh:?}");
                        for tri in lib.indices
                            [r.index_offset as usize..(r.index_offset + r.index_count) as usize]
                            .chunks_exact(3)
                        {
                            let pts: Vec<_> = tri
                                .iter()
                                .map(|&j| {
                                    transformed(
                                        &lib.verts[j as usize * VERT_FLOATS..],
                                        insts,
                                        cx,
                                        cy,
                                        yaw,
                                    )
                                })
                                .collect();
                            if pts.iter().all(|p| p[2] <= 0.181 + 1e-5)
                                || pts.iter().all(|p| p[2] >= 0.419 - 1e-5)
                            {
                                continue;
                            }
                            for (axis, sign) in [(0, 1.0f32), (0, -1.), (1, 1.), (1, -1.)] {
                                if kind == 0 && (axis != 0 || sign < 0.) {
                                    continue;
                                }
                                for k in 0..size {
                                    let t = k as f32 + 0.5 - half;
                                    let mut lo = [0.; 3];
                                    let mut hi = [0.; 3];
                                    lo[axis] = ((half - 0.39) * sign).min((half + 0.001) * sign);
                                    hi[axis] = ((half - 0.39) * sign).max((half + 0.001) * sign);
                                    lo[1 - axis] = t - 0.245;
                                    hi[1 - axis] = t + 0.245;
                                    lo[2] = 0.181;
                                    hi[2] = 0.419;
                                    let separated = (0..3).any(|j| {
                                        pts.iter().all(|p| p[j] <= lo[j] + 1e-5)
                                            || pts.iter().all(|p| p[j] >= hi[j] - 1e-5)
                                    });
                                    if !separated {
                                        *hits.get_mut(&key).unwrap() += 1;
                                        if examples.len() < 12 {
                                            examples.push(format!("{mesh:?} dir={dir:?} phase={phase} axis={axis} sign={sign} cell_port={k} {pts:?}"));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let total: u64 = hits.values().sum();
        let json = format!(
            "{{\"poses\":{poses},\"overlap_candidates\":{total},\"by_part\":{{{}}}}}\n",
            hits.iter()
                .map(|(k, v)| format!("\"{k}\":{v}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        if let Ok(path) = std::env::var("AUTOFACT_R7_AUDIT") {
            std::fs::write(path, &json).unwrap();
        }
        println!("R7_ASSEMBLED {json}");
        assert_eq!(
            total, 0,
            "conservative triangle/throat overlap candidates: {examples:#?}"
        );
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod minimap_profile_tests;
