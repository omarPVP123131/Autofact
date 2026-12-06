//! Session: lifecycle responsibility.
use super::*;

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
            #[cfg(not(target_arch = "wasm32"))]
            belt_feedback: Default::default(),
            remote_engineer: None,
            #[cfg(not(target_arch = "wasm32"))]
            lan_client: false,
            #[cfg(not(target_arch = "wasm32"))]
            lan_topology: 0,
            #[cfg(not(target_arch = "wasm32"))]
            lan_commands: Vec::new(),
            world,
            cam,
            camera_return: None,
            camera_pointer_blocked: false,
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
            machine_clipboard: None,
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

    pub fn set_status(&mut self, msg: impl Into<String>) {
        self.status = msg.into();
        self.status_timer = STATUS_DURATION;
    }

    pub fn reset_metrics(&mut self) {
        self.machine_clipboard = None;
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
        self.leave_first_person(view_w, view_h);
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
}
