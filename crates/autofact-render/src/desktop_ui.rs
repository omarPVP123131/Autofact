//! Native, dependency-free reconstruction of the v0.9 web client.
//! No HTML engine at runtime. Assets are exported from the reference at build time.
//! Layout, rendering and hit testing use the same rectangles. The shared Session
//! command/query API is also the WebAssembly API, not a second set of game rules.
use crate::SaveStorage;
use crate::{
    ui_assets, BuildKind, FrameInput, HandRecipeId, HotbarAction, ItemType, Session, TechId, Tool,
};

mod mono_assets {
    include!("ui_mono.rs");
}
include!("desktop_machine.rs");
include!("desktop_composite.rs");
include!("desktop_research.rs");
include!("desktop_shapes.rs");
include!("desktop_lifecycle.rs");
include!("desktop_navigation.rs");
include!("desktop_preferences.rs");
include!("desktop_map.rs");
include!("desktop_qa.rs");
include!("desktop_accessibility.rs");
include!("desktop_text_input.rs");
include!("desktop_ports.rs");
include!("desktop_scaling.rs");
include!("desktop_inventory_compact.rs");
include!("desktop_guidance.rs");
include!("desktop_diagnosis.rs");
include!("desktop_construction.rs");

const TEXT: u32 = 0xffe8f0f5;
const MUTED: u32 = 0xffa3b8c7;
const EDGE: u32 = 0xff304250;
const PANEL: u32 = 0xff111b25;
const CARD: u32 = 0xff182732;
const AMBER: u32 = 0xffefb36e;
const GREEN: u32 = 0xff63d5c7;
pub const ITEM_NAMES: [&str; 9] = [
    "Mineral de Hierro",
    "Placa de Hierro",
    "Mineral de Cobre",
    "Placa de Cobre",
    "Cable",
    "Engranaje",
    "Chip",
    "Carbón",
    "Madera",
];
pub const TECH_NAMES: [&str; 4] = [
    "Laboratorios",
    "Almacenes conectados",
    "Ensambladoras mejoradas",
    "Señal de rescate",
];
const TECH_DESC: [&str; 4] = [
    "Construye laboratorios y distribuye tu trabajo científico.",
    "Usa tus materiales sin ir de un almacén a otro.",
    "Amplía tus ensambladoras para fabricar más rápido.",
    "Reactiva la baliza orbital de la cápsula EV-07.",
];
const TECH_REWARD: [&str; 4] = [
    "Desbloquea el Laboratorio. Cada unidad analiza un Chip por segundo.",
    "La construcción y la creación pueden usar materiales de todos tus almacenes.",
    "Permite mejorar una ensambladora a Mk.2: ocupa 3×3 y trabaja un 50% más rápido.",
    "Activa el haz orbital de rescate de EV-07. No añade nuevas máquinas en esta versión.",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x as f32
            && y >= self.y as f32
            && x < (self.x + self.w) as f32
            && y < (self.y + self.h) as f32
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Lifecycle(crate::native_flow::Choice),
    Close,
    Inventory,
    Catalog,
    Tab(bool),
    Category(u8),
    Tool(u8),
    Command(u32),
    Craft(u8),
    Cancel(usize),
    Research(u8),
    StartResearch,
    Direction(u8),
    DepotChoose,
    DepotTarget(i32, i32),
    DepotReceive,
    Pause,
    Rotate,
    Flow,
    Night,
    System,
    Save,
    Load,
    New,
    Demo,
    Mode,
    Focus,
    Zoom(bool),
    Radar,
    Map,
    MapSurface,
    MapZoom(bool),
    MapCenter(bool),
    MarkerAdd,
    MarkerSelect(usize),
    MarkerPage,
    MarkerGuide,
    MarkerRename,
    MarkerDelete,
    MarkerCommit,
    MapPan(i32, i32),
    FollowEngineer,
    GuideBase,
    FocusDestination,
    ClearDestination,
    LocateIssue(crate::hud_feedback::IssueKind),
    InspectMachine(i32, i32),
    NextIssues,
    PinBuild,
    BeltRouteMode,
    BeltRouteOrder,
    CopyConfiguration,
    PasteConfiguration,
    ShowConnections,
    ClearGoal,
    Settings,
    Quality(bool),
    LargeHudText,
    UiScale(u16),
    ToggleIssue(crate::hud_feedback::IssueKind),
    RestoreAlerts,
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub rect: Rect,
    pub action: Action,
    pub enabled: bool,
    pub label: String,
}
#[derive(Clone, Copy, Default)]
pub struct Keys {
    pub inventory: bool,
    pub map: bool,
    pub character: Option<char>,
    pub text: [char; 32],
    pub text_len: u8,
    pub backspace: bool,
    pub escape: bool,
    pub tab: bool,
    pub shift: bool,
    pub activate: bool,
    pub digit: Option<usize>,
}

pub struct DesktopUi {
    pub inventory: bool,
    pub catalog: bool,
    pub system: bool,
    pub settings: bool,
    pub high_quality: bool,
    pub hits: Vec<Hit>,
    pub research_choice: Option<u8>,
    pub quickbar: [u8; 10],
    pub scroll: i32,
    pub category: u8,
    pub depot_choosing: bool,
    viewport: (i32, i32),
    context: Option<(i32, i32)>,
    hover: Option<(f32, f32)>,
    pub focused: Option<usize>,
    max_scroll: i32,
    depot_scroll: i32,
    depot_max_scroll: i32,
    depot_viewport: Option<Rect>,
    research_tree_scroll: i32,
    research_tree_max_scroll: i32,
    research_tree_viewport: Option<Rect>,
    shadow_cache: Option<ModalShadow>,
    save_path: std::path::PathBuf,
    lifecycle: Option<crate::native_flow::NativeFlow>,
    lifecycle_block_frame: bool,
    navigation: NavigationHud,
    atlas: Atlas,
    qa_tick: u32,
    suppress_pointer: bool,
    large_hud_text: bool,
    muted_issues: u8,
    ui_scale: u16,
    physical_viewport: (i32, i32),
    scale_pixels: Vec<u32>,
    receipt: ActionReceipt,
    construction: ConstructionTools,
}
impl Default for DesktopUi {
    fn default() -> Self {
        Self {
            inventory: false,
            catalog: false,
            system: false,
            settings: false,
            high_quality: false,
            hits: Vec::new(),
            research_choice: None,
            quickbar: [1, 2, 3, 4, 5, 6, 7, 8, 10, 11],
            scroll: 0,
            category: 0,
            depot_choosing: false,
            viewport: (1100, 820),
            context: None,
            hover: None,
            focused: None,
            max_scroll: 0,
            depot_scroll: 0,
            depot_max_scroll: 0,
            depot_viewport: None,
            research_tree_scroll: 0,
            research_tree_max_scroll: 0,
            research_tree_viewport: None,
            shadow_cache: None,
            save_path: "autofact.map".into(),
            lifecycle: None,
            lifecycle_block_frame: false,
            navigation: NavigationHud::default(),
            atlas: Atlas::default(),
            qa_tick: 0,
            suppress_pointer: false,
            large_hud_text: false,
            muted_issues: 0,
            ui_scale: 100,
            physical_viewport: (1100, 820),
            scale_pixels: Vec::new(),
            receipt: ActionReceipt::default(),
            construction: ConstructionTools::default(),
        }
    }
}
impl DesktopUi {
    /// Host-configurable save location; keyboard and menu should use this same path.
    pub fn set_save_path(&mut self, path: impl Into<std::path::PathBuf>) {
        self.save_path = path.into();
    }
    pub fn modal(&self, s: &Session) -> bool {
        self.lifecycle_open()
            || self.atlas.open
            || self.inventory
            || s.selected_cell.is_some()
            || self.settings
    }
    pub fn close(&mut self, s: &mut Session) {
        self.suppress_pointer = true;
        self.inventory = false;
        self.atlas.open = false;
        self.atlas.editing = false;
        self.settings = false;
        self.scroll = 0;
        self.context = None;
        self.focused = None;
        s.clear_selection();
    }
    pub fn dispatch(&mut self, s: &mut Session, a: Action) {
        match a {
            Action::Lifecycle(choice) => self.lifecycle_action(s, choice),
            Action::Close => self.close(s),
            Action::Inventory => {
                let open = !self.inventory;
                self.close(s);
                self.inventory = open;
            }
            Action::Catalog => {
                self.close(s);
                self.inventory = true;
                self.catalog = true;
            }
            Action::Tab(cat) => {
                self.catalog = cat;
                self.scroll = 0;
            }
            Action::Category(c) => {
                self.category = c;
                self.scroll = 0;
            }
            Action::Command(c) => {
                // The reference research window closes on copy; the general
                // machine inspector deliberately remains open and selected.
                let close = c == 2 || (c == 3 && is_research(s));
                s.control_action(c);
                if close {
                    self.close(s);
                }
            }
            Action::Tool(t) => {
                let tool = tool(t);
                s.apply_hotbar_action(HotbarAction::SelectTool(tool));
                self.close(s);
            }
            Action::Craft(r) => {
                s.enqueue_hand_craft_action(r, 1);
            }
            Action::Cancel(i) => {
                // A queue pill represents the whole batch, including imported saves.
                s.cancel_hand_craft_action(i, true);
            }
            Action::Research(t) => self.research_choice = Some(t),
            Action::StartResearch => {
                if let Some(t) = self.research_choice {
                    s.control_action(23 + t as u32);
                }
            }
            Action::Direction(d) => {
                if let Some(data) = s
                    .selected_entity_id()
                    .and_then(|id| s.world.positions.get(id))
                    .copied()
                {
                    let _ = data;
                    let current = selected_dir(s);
                    for _ in 0..((d + 4 - current) % 4) {
                        s.control_action(1);
                    }
                }
            }
            Action::DepotChoose => {
                self.depot_choosing = true;
                self.depot_scroll = 0;
            }
            Action::DepotTarget(x, y) => {
                if let (Some(a), Some(b)) = (s.selected_depot(), s.world.depot_at(x, y)) {
                    s.world.set_depot_target(a, b);
                    self.depot_choosing = false;
                }
            }
            Action::DepotReceive => {
                if let Some(id) = s.selected_depot() {
                    if let Some(d) = s.world.depots.get_mut(id) {
                        d.role = autofact_core::DepotRole::Receive;
                        d.target_depot = None;
                    }
                    self.depot_choosing = false;
                }
            }
            Action::Pause => s.paused = !s.paused,
            Action::Rotate => s.rotate_action(),
            Action::Flow => s.flow_overlay = !s.flow_overlay,
            Action::Night => {
                let mut f = FrameInput::default();
                f.toggle_night_pressed = true;
                let mut disk = NoSave;
                s.update(0.0, crate::WIDTH, crate::HEIGHT, &f, &mut disk);
            }
            Action::System => self.system = !self.system,
            Action::Settings => {
                self.settings = !self.settings;
                self.scroll = 0;
                self.system = false;
            }
            Action::Quality(high) => self.high_quality = high,
            Action::UiScale(percent) => {
                if UI_SCALES.contains(&percent) {
                    self.ui_scale = percent;
                    self.scroll = 0;
                    self.focused = None;
                    self.shadow_cache = None;
                }
            }
            Action::LargeHudText => self.large_hud_text = !self.large_hud_text,
            Action::ToggleIssue(kind) => {
                self.muted_issues ^= issue_bit(kind);
                self.navigation.issue_page = 0;
            }
            Action::RestoreAlerts => {
                self.muted_issues = 0;
                self.navigation.issue_page = 0;
            }
            Action::Save => {
                match crate::native_storage::FileSaveStorage::new(&self.save_path)
                    .save(&s.world.save_to_string())
                {
                    Ok(_) => {
                        if let Some(flow) = &mut self.lifecycle {
                            flow.mark_saved(s.world.save_to_string());
                        }
                        s.set_status(format!("Partida guardada en {}", self.save_path.display()))
                    }
                    Err(e) => s.set_status(format!("No se pudo guardar: {e}")),
                }
                self.system = false;
            }
            Action::Load => {
                self.stage_navigation_reload();
                match crate::native_storage::FileSaveStorage::new(&self.save_path)
                    .load()
                    .and_then(|text| s.world.load_from_str(&text))
                {
                    Ok(_) => {
                        self.close(s);
                        s.reset_metrics();
                        if let Some(flow) = &mut self.lifecycle {
                            flow.mark_loaded(s.world.save_to_string());
                        }
                        self.sync_navigation_world();
                        s.set_status("Partida cargada");
                    }
                    Err(e) => s.set_status(format!("No se pudo cargar: {e}")),
                }
                self.system = false;
            }
            Action::New if self.lifecycle.is_some() => self.request_replace(s, Choice::New),
            Action::Demo if self.lifecycle.is_some() => self.request_replace(s, Choice::Demo),
            Action::New => {
                self.close(s);
                s.start_new_progression(crate::WIDTH, crate::HEIGHT);
                self.reset_navigation_world();
                self.system = false;
            }
            Action::Demo => {
                self.close(s);
                s.world = crate::World::demo();
                s.reset_metrics();
                self.reset_navigation_world();
                self.system = false;
            }
            Action::Mode => {
                s.apply_hotbar_action(HotbarAction::ToggleMode);
                self.system = false;
            }
            Action::Focus => {
                self.close(s);
                // Use the same logical-to-physical transform as HUD/hit testing.
                let sx = self.physical_viewport.0 as f32 / self.viewport.0.max(1) as f32;
                let sy = self.physical_viewport.1 as f32 / self.viewport.1.max(1) as f32;
                let safe = [
                    20.0 * sx,
                    112.0 * sy,
                    (self.viewport.0 as f32 - 256.0) * sx,
                    (self.viewport.1 as f32 - 116.0) * sy,
                ];
                s.frame_home_factory(
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                    safe,
                );
            }
            Action::Zoom(inside) => s.set_zoom_preset(
                if inside { 2.95 } else { 0.58 },
                crate::WIDTH,
                crate::HEIGHT,
            ),
            Action::FollowEngineer => {
                self.close(s);
                s.pan_to_cell(
                    s.player_x / crate::CELL as f32,
                    s.player_y / crate::CELL as f32,
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                );
                s.cam_follow = true;
                s.set_status("Cámara siguiendo al ingeniero. No se ha movido al jugador.");
            }
            Action::FocusDestination => {
                let d = self
                    .navigation
                    .destination
                    .clone()
                    .unwrap_or_else(Destination::base);
                self.close(s);
                s.clear_selection();
                s.pan_to_cell(
                    d.x / crate::CELL as f32,
                    d.y / crate::CELL as f32,
                    self.physical_viewport.0 as usize,
                    self.physical_viewport.1 as usize,
                );
                s.set_status(format!("Vista: {}. El ingeniero no se ha movido.", d.name));
            }
            Action::GuideBase => self.navigation.destination = Some(Destination::base()),
            Action::ClearDestination => self.navigation.destination = None,
            Action::LocateIssue(kind) => self.locate_issue(s, kind),
            Action::InspectMachine(x, y) => self.inspect_machine_at(s, x, y),
            Action::NextIssues => {
                self.navigation.issue_page = self.navigation.issue_page.wrapping_add(1)
            }
            Action::BeltRouteMode => {
                self.construction.route_mode = !self.construction.route_mode;
                self.construction.route = None;
            }
            Action::BeltRouteOrder => {
                self.construction.vertical_first = !self.construction.vertical_first;
                self.construction.route = None;
            }
            Action::CopyConfiguration => self.configuration_action(s, false),
            Action::PasteConfiguration => self.configuration_action(s, true),
            Action::ShowConnections => {
                self.construction.pinned_flow = s.selected_entity_id();
                self.close(s);
                s.tool = Tool::Inspect;
                s.set_status("Conexiones fijadas: E entrada / S salida. Receptor y capacidad son instantáneos. Esc: quitar.");
            }
            Action::PinBuild => {
                if let Tool::Build(k) = s.tool {
                    self.navigation.goal = if self.navigation.goal == Some(k) {
                        None
                    } else {
                        Some(k)
                    };
                }
            }
            Action::ClearGoal => self.navigation.goal = None,
            Action::Map
            | Action::MapSurface
            | Action::MapZoom(_)
            | Action::MapCenter(_)
            | Action::MarkerAdd
            | Action::MarkerPage
            | Action::MarkerSelect(_)
            | Action::MarkerGuide
            | Action::MarkerRename
            | Action::MarkerDelete
            | Action::MarkerCommit
            | Action::MapPan(_, _) => self.map_action(s, a),
            Action::Radar => {}
        }
    }
    /// Returns true when the UI owns the pointer. Modals still advance simulation,
    /// but NEVER leak a pressed/released mouse, movement or laser into the world.
    pub fn input(&mut self, s: &mut Session, input: &mut FrameInput, keys: Keys) -> bool {
        self.hover = input.mouse_pos.map(|(x, y)| self.ui_pointer(x, y));
        if self.suppress_pointer {
            if !input.left_down && !input.right_down {
                self.suppress_pointer = false;
            } else {
                input.left_down = false;
                input.left_pressed = false;
                input.right_down = false;
                input.laser_held = false;
            }
        }
        if self.lifecycle_open() {
            self.lifecycle_input(s, input, keys);
            return true;
        }
        if self.construction_gesture(s, input, keys) {
            return true;
        }
        if keys.escape && !self.modal(s) {
            self.construction.pinned_flow = None;
        }
        if keys.map {
            self.dispatch(s, Action::Map);
            *input = FrameInput::default();
            return true;
        }
        if self.atlas.open {
            self.map_input(s, input, keys);
            return true;
        }
        if input.new_starter_pressed && self.lifecycle.is_some() {
            input.new_starter_pressed = false;
            self.request_replace(s, Choice::New);
            *input = FrameInput::default();
            return true;
        }
        if keys.inventory {
            self.dispatch(s, Action::Inventory);
        }
        if keys.escape && (self.modal(s) || self.system) {
            self.close(s);
            self.system = false;
            input.escape_pressed = false;
        }
        if keys.tab && self.modal(s) {
            let count = self.hits.len();
            if count > 0 {
                let mut idx = self
                    .focused
                    .unwrap_or(if keys.shift { 0 } else { count - 1 });
                for _ in 0..count {
                    idx = if keys.shift {
                        (idx + count - 1) % count
                    } else {
                        (idx + 1) % count
                    };
                    if self.hits[idx].enabled {
                        self.focused = Some(idx);
                        break;
                    }
                }
            }
            input.toggle_flow_overlay_pressed = false;
        }
        if keys.activate {
            if let Some(hit) = self
                .focused
                .and_then(|i| self.hits.get(i))
                .filter(|h| h.enabled)
                .cloned()
            {
                self.dispatch(s, hit.action);
                input.toggle_pause_pressed = false;
            }
        }
        if let Some(slot) = keys.digit.filter(|&d| d < 10) {
            if self.inventory && self.catalog {
                if let Some(a) = self.hover.and_then(|(x, y)| {
                    self.hits
                        .iter()
                        .find(|h| h.rect.contains(x, y))
                        .map(|h| h.action)
                }) {
                    if let Action::Tool(t) = a {
                        self.quickbar[slot] = t;
                    }
                }
            } else if !self.modal(s) {
                input.tool_hotkey = Some(self.quickbar[slot]);
            }
        }
        let was_modal = self.modal(s);
        let clicked = input.left_pressed;
        let under = self.hover.and_then(|(x, y)| {
            self.hits
                .iter()
                .rev()
                .find(|h| h.rect.contains(x, y))
                .cloned()
        });
        let owns = was_modal || under.is_some() || self.system;
        // Capture the whole gesture, even if a transient toast expires or a
        // button closes its panel while the physical mouse is still held.
        if clicked && owns {
            self.suppress_pointer = true;
        }
        if clicked {
            if let Some(h) = &under {
                if h.enabled {
                    if h.action == Action::Radar {
                        if let Some((x, y)) = self.hover {
                            let (ox, oy) = s.minimap_origin();
                            s.pan_to_cell(
                                ox as f32 + (x - h.rect.x as f32) / 3.0 * 2.0,
                                oy as f32 + (y - h.rect.y as f32) / 3.0 * 2.0,
                                self.physical_viewport.0 as usize,
                                self.physical_viewport.1 as usize,
                            );
                        }
                    } else {
                        self.dispatch(s, h.action);
                    }
                }
            } else if was_modal {
                if self.hover.map_or(false, |(x, y)| {
                    !self
                        .panel_rect(s, self.viewport.0, self.viewport.1)
                        .contains(x, y)
                }) {
                    self.close(s);
                }
            }
        }
        if was_modal && input.scroll_y != 0.0 {
            let over_routes = self
                .hover
                .is_some_and(|(x, y)| self.depot_viewport.is_some_and(|r| r.contains(x, y)));
            let over_research = self.hover.is_some_and(|(x, y)| {
                self.research_tree_viewport
                    .is_some_and(|r| r.contains(x, y))
            });
            if over_research {
                self.research_tree_scroll = (self.research_tree_scroll
                    - (input.scroll_y * 45.0) as i32)
                    .clamp(0, self.research_tree_max_scroll);
            } else if over_routes && self.depot_max_scroll > 0 {
                self.depot_scroll = (self.depot_scroll - (input.scroll_y * 45.0) as i32)
                    .clamp(0, self.depot_max_scroll);
            } else {
                self.scroll =
                    (self.scroll - (input.scroll_y * 45.0) as i32).clamp(0, self.max_scroll);
            }
        }
        if owns {
            input.mouse_pos = None;
            input.left_down = false;
            input.left_pressed = false;
            input.right_down = false;
            input.scroll_y = 0.0;
            input.laser_held = false;
        }
        if was_modal && input.pipette_pressed {
            self.dispatch(s, Action::Command(3));
            // Web KeyQ closes machine windows; the copy BUTTON intentionally
            // keeps a general machine inspector open. Do not conflate them.
            self.close(s);
        }
        if was_modal || self.modal(s) {
            input.move_x = 0.0;
            input.move_y = 0.0;
            input.orbit_yaw_delta = 0.0;
            input.orbit_pitch_delta = 0.0;
            input.tool_hotkey = None;
            input.pipette_pressed = false;
            input.cycle_filter_pressed = false;
            input.new_starter_pressed = false;
            input.toggle_mode_pressed = false;
        }
        owns
    }
    fn panel_rect(&self, s: &Session, w: i32, h: i32) -> Rect {
        if !self.inventory && !self.settings && reference_machine(s) {
            let pw = 900.min(w - if w <= 800 { 20 } else { 40 });
            let ph = (self.machine_layout(s, pw).height.round() as i32)
                .min(h - if w <= 800 { 20 } else { 40 });
            return Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph);
        }
        let (pw, ph) = if self.inventory {
            (1056.min(w - 44), 700.min(h - 50))
        } else if self.settings {
            (700.min(w - 40), 700.min(h - 40))
        } else if is_research(s) {
            (1160.min(w - 40), 780.min(h - 40))
        } else {
            (900.min(w - 40), 680.min(h - 40))
        };
        Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph)
    }
    /// CPU diagnostic compositor. OpenGL uses the same two UI layers, with
    /// native GPU blur between them, so modal text never passes through a blur.
    pub fn draw(&mut self, s: &Session, buffer: &mut [u32], width: usize, height: usize) {
        self.draw_background(s, buffer, width, height);
        if self.modal(s) {
            let mut foreground = vec![0; buffer.len()];
            self.draw_foreground(s, &mut foreground, width, height);
            let mut c = Canvas::new(buffer, width, height);
            for (i, &pixel) in foreground.iter().enumerate() {
                if pixel >> 24 > 0 {
                    c.pixel((i % width) as i32, (i / width) as i32, pixel);
                }
            }
        }
    }
    fn draw_background_logical(
        &mut self,
        s: &Session,
        buffer: &mut [u32],
        width: usize,
        height: usize,
    ) {
        self.sync_navigation_world();
        self.observe_action_receipt(s);
        self.viewport = (width as i32, height as i32);
        buffer.fill(0);
        self.hits.clear();
        self.depot_viewport = None;
        self.research_tree_viewport = None;
        self.depot_max_scroll = 0;
        let mut c = Canvas::new(buffer, width, height);
        self.hud(s, &mut c, width as i32, height as i32);
        if !self.modal(s) {
            if let Some(i) = self.focused {
                if let Some(hit) = self.hits.get(i) {
                    c.outline(
                        Rect::new(
                            hit.rect.x - 3,
                            hit.rect.y - 3,
                            hit.rect.w + 6,
                            hit.rect.h + 6,
                        ),
                        0xff80e2d9,
                        7,
                    );
                }
            }
        }
    }
    fn draw_foreground_logical(
        &mut self,
        s: &Session,
        buffer: &mut [u32],
        width: usize,
        height: usize,
    ) {
        self.viewport = (width as i32, height as i32);
        buffer.fill(0);
        self.hits.clear();
        self.depot_viewport = None;
        self.depot_max_scroll = 0;
        let mut c = Canvas::new(buffer, width, height);
        let w = width as i32;
        let h = height as i32;
        if self.lifecycle_open() {
            self.lifecycle_draw(&mut c, w, h);
            return;
        }
        if self.atlas.open {
            self.map_draw(s, &mut c, w, h);
            return;
        }
        if self.settings || self.inventory || s.selected_cell.is_some() {
            if self.context != s.selected_cell {
                self.context = s.selected_cell;
                self.scroll = 0;
                self.research_choice = s.selected_project().map(|t| t.index() as u8);
                self.depot_choosing = false;
                self.depot_scroll = 0;
                self.research_tree_scroll = 0;
                self.focused = None;
            }
            // A modal backdrop owns input: underlying HUD controls must not remain clickable.
            self.hits.clear();
            c.rect(
                Rect::new(0, 0, w, h),
                if self.inventory {
                    0x9e06090e
                } else {
                    0xc7040a10
                },
                0,
            );
            let r = self.panel_rect(s, w, h);
            self.draw_modal_shadow(s, &mut c, r);
            let research_panel = !self.settings && !self.inventory && is_research(s);
            let saved_corners = if research_panel {
                c.research_panel_corners(r)
            } else {
                Vec::new()
            };
            if research_panel {
                c.rect(r, PANEL, 0);
                c.outline(r, 0xff365467, 0);
                c.rect(Rect::new(r.x, r.y, r.w, 3), 0xff62d8cb, 0);
            } else {
                c.panel(r, AMBER);
            }
            if self.settings {
                self.graphics(s, &mut c, r);
            } else if self.inventory {
                self.bag(s, &mut c, r);
            } else if is_research(s) {
                self.research(s, &mut c, r);
                c.research_panel_finish(r, &saved_corners);
            } else {
                if reference_machine(s) {
                    self.reference_machine_draw(s, &mut c, r);
                } else {
                    self.machine(s, &mut c, r);
                }
            }
            if self.settings || self.inventory || (!reference_machine(s) && !is_research(s)) {
                self.button(
                    &mut c,
                    if self.inventory {
                        Rect::new(r.x + r.w - 36, r.y + 24, 21, 19)
                    } else {
                        Rect::new(r.x + r.w - 61, r.y + 24, 35, 35)
                    },
                    "✕",
                    Action::Close,
                    false,
                    true,
                );
            }
        }
        if let Some(i) = self.focused {
            if let Some(hit) = self.hits.get(i) {
                c.outline(
                    Rect::new(
                        hit.rect.x - 3,
                        hit.rect.y - 3,
                        hit.rect.w + 6,
                        hit.rect.h + 6,
                    ),
                    0xff80e2d9,
                    7,
                );
            }
        }
    }
    fn button(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        action: Action,
        selected: bool,
        enabled: bool,
    ) {
        let over = self.hover.map_or(false, |(x, y)| r.contains(x, y));
        let primary = action == Action::StartResearch && enabled;
        let fill = if primary {
            AMBER
        } else if selected {
            0xff3c3023
        } else if over && enabled {
            0xff2d3644
        } else {
            0xff1b242e
        };
        c.rect(r, fill, 6);
        c.outline(
            r,
            if selected {
                AMBER
            } else if over && enabled {
                0xffeeb16b
            } else {
                0xff354250
            },
            6,
        );
        let color = if primary {
            0xff17212a
        } else if !enabled {
            0xff71818c
        } else if selected {
            0xffffdfb5
        } else {
            TEXT
        };
        c.center(
            label,
            r,
            if label.contains('\n') { 10 } else { 13 },
            true,
            color,
        );
        let rr = c.clip.map_or(r, |clip| intersection(r, clip));
        if rr.w > 0 && rr.h > 0 {
            self.hits.push(Hit {
                rect: rr,
                action,
                enabled,
                label: label.into(),
            });
        }
    }
    fn hit(&mut self, r: Rect, a: Action, label: &str, enabled: bool) {
        self.hits.push(Hit {
            rect: r,
            action: a,
            enabled,
            label: label.into(),
        });
    }
    fn hud(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        self.draw_belt_route(s, c);
        self.draw_diagnosis_focus(s, c);
        self.draw_flow_ports(s, c, w, h);
        let compact = w < 1050;
        let stock: u32 = ItemType::ALL
            .into_iter()
            .map(|it| s.world.available_for_build(it))
            .sum();
        self.button(
            c,
            Rect::new(15, 11, 96, 47),
            "☰ SISTEMA",
            Action::System,
            self.system,
            true,
        );
        let bag = Rect::new(119, 16, if compact { 160 } else { 261 }, 37);
        c.rect(bag, 0xef111923, 0);
        c.outline(bag, EDGE, 0);
        c.text("MOCHILA · TALLER [I]", bag.x + 8, 30, 10, true, 0xff8ed9ff);
        c.text(
            &format!("{stock} materiales"),
            bag.x + 8,
            46,
            12,
            true,
            0xff55d7ff,
        );
        if !compact
            && ItemType::ALL
                .iter()
                .any(|it| s.world.pod_cargo.get(*it) > 0)
        {
            c.text("KIT INICIAL GRATIS", bag.x + 137, 30, 10, true, 0xfff8d99c);
        }
        self.hit(bag, Action::Inventory, "Mochila y taller", true);
        let power = Rect::new(if compact { 289 } else { 393 }, 15, 113, 39);
        c.rect(power, 0xef111923, 0);
        c.outline(power, EDGE, 0);
        c.text("RED PRINC.", power.x + 8, 27, 10, true, 0xff75efef);
        let (demand, capacity) = s
            .world
            .power
            .main_network()
            .map_or((0., 15.), |n| (n.demand_mw, n.capacity_mw));
        c.text(
            &format!("{demand:.1} / {capacity:.1} MW"),
            power.x + 8,
            42,
            11,
            true,
            0xffb6f7fb,
        );
        self.hit(power, Action::Command(31), "Red eléctrica", true);
        let tech = Rect::new(if compact { 412 } else { 519 }, 15, 88, 39);
        c.rect(tech, 0xef111923, 0);
        c.outline(tech, EDGE, 0);
        c.text("TECH [T]", tech.x + 7, 27, 10, true, GREEN);
        let labs = s
            .world
            .labs
            .iter()
            .filter(|(_, l)| l.project.is_some())
            .count();
        c.text(
            &format!("{labs} asignados"),
            tech.x + 7,
            42,
            11,
            true,
            0xffb6f7fb,
        );
        self.hit(tech, Action::Command(29), "Investigación", true);
        self.button(
            c,
            Rect::new(if compact { 509 } else { 620 }, 24, 83, 25),
            if s.paused { "PAUSA" } else { "EN MARCHA" },
            Action::Pause,
            false,
            true,
        );
        self.navigation_hud(s, c, w, h);
        self.draw_guide_beacon(s, c, w, h);
        self.draw_action_receipt(s, c, w, h);
        let bw = 795.min(w - 24);
        let x = (w - bw) / 2;
        let y = h - 66;
        c.rect(Rect::new(x, y - 5, bw, 61), 0xf010141c, 0);
        let step = bw / 15;
        self.button(
            c,
            Rect::new(x + 5, y, step - 5, 50),
            "Q\nCursor/Lás",
            Action::Tool(0),
            s.tool == Tool::Inspect,
            true,
        );
        self.button(
            c,
            Rect::new(x + step + 5, y, step - 5, 50),
            "I\nTaller/Cat",
            Action::Inventory,
            self.inventory,
            true,
        );
        for i in 0..10 {
            let t = self.quickbar[i];
            let bx = x + (i as i32 + 2) * step + 10;
            let r = Rect::new(bx, y, step - 5, 50);
            let selected = s.tool == tool(t);
            c.rect(r, if selected { 0xff392b1c } else { 0xeb131c26 }, 0);
            c.outline(r, if selected { AMBER } else { EDGE }, 0);
            if let Some(bi) = ui_assets::BUILDINGS.iter().position(|b| b.0 == t) {
                c.icon(9 + bi, bx + (step - 5) / 2 - 10, y + 13, 20);
            }
            c.text(
                if i == 9 {
                    "0"
                } else {
                    ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i]
                },
                bx + 4,
                y + 11,
                10,
                true,
                MUTED,
            );
            c.center(
                short_tool(t),
                Rect::new(bx, y + 34, step - 5, 15),
                10,
                true,
                TEXT,
            );
            if let Tool::Build(k) = tool(t) {
                let count = if s.build_mode == crate::BuildMode::Sandbox {
                    "Libre".into()
                } else {
                    build_available(s, k).min(999).to_string()
                };
                let tw = Canvas::measure(&count, 10, false) as i32;
                c.text(&count, bx + step - 9 - tw, y + 11, 10, false, GREEN);
            }
            self.hit(r, Action::Tool(t), short_tool(t), true);
        }
        let direction_label = format!("R\n{}", direction_short(s.build_dir));
        for (i, label, action) in [
            (12, direction_label.as_str(), Action::Rotate),
            (13, "ALT\nRed/E/S", Action::Flow),
            (14, "X\nDemoler", Action::Tool(13)),
        ] {
            self.button(
                c,
                Rect::new(x + i * step + 2, y, step - 5, 50),
                label,
                action,
                false,
                true,
            );
        }
        self.construction_feedback(s, c, 15, y, (w - 266).max(400));
        // Keep long diagnostics inside the status lane rather than under other panels.
        c.clip = Some(Rect::new(x, y - 24, bw, 20));
        c.text(&s.status, x + 3, y - 9, 11, false, MUTED);
        c.clip = None;
        self.button(
            c,
            Rect::new(
                w - if compact { 199 } else { 235 },
                12,
                if compact { 184 } else { 220 },
                36,
            ),
            "Mapa ampliado [F4]",
            Action::Map,
            false,
            true,
        );
        if self.muted_issues != 0 {
            self.button(
                c,
                if compact {
                    Rect::new(15, 215, 170, 29)
                } else {
                    Rect::new(715, 20, 140, 29)
                },
                &format!("Avisos ocultos: {}", self.muted_issues.count_ones()),
                Action::RestoreAlerts,
                false,
                true,
            );
        }
        if self.system {
            let mut y = 60;
            for (name, a) in [
                ("Guardar [F5]", Action::Save),
                ("Cargar [F9]", Action::Load),
                ("Nueva partida [N]", Action::New),
                ("Restaurar demo", Action::Demo),
                ("Costos / Sandbox [M]", Action::Mode),
                ("Gráficos de escritorio", Action::Settings),
            ] {
                self.button(c, Rect::new(12, y, 210, 35), name, a, false, true);
                y += 40;
            }
            if self.lifecycle.is_some() {
                self.button(
                    c,
                    Rect::new(12, y, 210, 35),
                    "Salir del juego",
                    Action::Lifecycle(Choice::RequestExit),
                    false,
                    true,
                );
            }
        }
    }

    fn bag(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        if r.w < 1000 || r.h < 650 {
            self.compact_bag(s, c, r);
            return;
        }
        c.rect(Rect::new(r.x + 1, r.y + 3, r.w - 2, 60), 0xff191f28, 0);
        c.text(
            "Inventario y creación [I]",
            r.x + 14,
            r.y + 30,
            19,
            true,
            TEXT,
        );
        c.mono(
            "Elige qué crear. Nosotros preparamos los pasos previos.",
            r.x + 14,
            r.y + 51,
            12.0,
            true,
            MUTED,
        );
        let ly = r.y + 64;
        let lw = r.w * 361 / 1000;
        c.rect(Rect::new(r.x + 1, ly, lw - 1, r.h - 65), 0xff0e131a, 0);
        c.rect(
            Rect::new(r.x + lw, ly, r.w - lw - 1, r.h - 65),
            0xff10161d,
            0,
        );
        c.line(r.x + lw, ly, r.x + lw, r.y + r.h, EDGE);
        c.text("Tus materiales", r.x + 12, ly + 22, 12, true, MUTED);
        c.text(
            "En tu mochila",
            r.x + lw - 106,
            ly + 22,
            12,
            true,
            0xff55d7ff,
        );
        let x = r.x + 12;
        let cardw = (lw - 36) / 3;
        let cargo: u32 = ItemType::ALL
            .iter()
            .map(|it| s.world.pod_cargo.get(*it))
            .sum();
        let grid_y = if cargo > 0 {
            let a = Rect::new(x, ly + 33, lw - 24, 76);
            c.rect(a, 0xff594125, 0);
            c.outline(a, AMBER, 0);
            c.wrap(
                &format!("Recoger kit inicial · {cargo} materiales gratis →"),
                a.x + 17,
                a.y + 31,
                a.w - 35,
                14,
                21,
                true,
                0xfff8d99c,
            );
            self.hit(a, Action::Command(33), "Recoger kit inicial", true);
            ly + 131
        } else {
            ly + 44
        };
        for (i, it) in ItemType::ALL.iter().enumerate() {
            let a = Rect::new(
                x + (i as i32 % 3) * (cardw + 6),
                grid_y + (i as i32 / 3) * 121,
                cardw,
                115,
            );
            c.rect(a, 0xff171e27, 0);
            c.outline(a, 0xff405267, 0);
            c.icon(i, a.x + 12, a.y + 18, 42);
            c.mono_right(
                &s.world.available_for_build(*it).to_string(),
                a.x + a.w - 10,
                a.y + 45,
                23.0,
                true,
                0xfff3f6fa,
            );
            c.wrap(
                ITEM_NAMES[i],
                a.x + 11,
                a.y + 75,
                a.w - 20,
                12,
                16,
                true,
                0xffc4d0df,
            );
        }
        let collect = Rect::new(x, grid_y + 365, lw - 24, 27);
        self.button(
            c,
            collect,
            "Recoger objetos cercanos [G]",
            Action::Command(22),
            false,
            true,
        );
        c.wrap("Láser Extractor 3D: Mantén [V] o selecciona [Q] y mantén Clic Izq sobre vetas, árboles alienígenas, peñascos o restos orbitales EV.", x + 8, collect.y + 50, lw - 40, 10, 14, false, MUTED);
        let rx = r.x + lw + 12;
        let rw = r.w - lw - 24;
        self.button(
            c,
            Rect::new(rx, ly + 8, 131, 38),
            "Crear objetos",
            Action::Tab(false),
            !self.catalog,
            true,
        );
        self.button(
            c,
            Rect::new(rx + 135, ly + 8, 100, 38),
            "Construir",
            Action::Tab(true),
            self.catalog,
            true,
        );
        let top = ly + 57;
        let bottom = r.y + r.h - 20;
        c.clip = Some(Rect::new(rx, top, rw, bottom - top));
        if self.catalog {
            for (i, (title, _)) in [
                ("Todos", 0),
                ("Logística", 1),
                ("Máquinas", 2),
                ("Energía y Suelo", 3),
            ]
            .iter()
            .enumerate()
            {
                self.button(
                    c,
                    Rect::new(rx + [0, 78, 180, 287][i], top, [74, 98, 103, 146][i], 38),
                    title,
                    Action::Category(i as u8),
                    self.category == i as u8,
                    true,
                );
            }
            c.text(
                "Pasa el ratón y pulsa [1..0] para asignar",
                rx,
                top + 53,
                10,
                false,
                MUTED,
            );
            let mut n = 0;
            for (i, b) in ui_assets::BUILDINGS.iter().enumerate() {
                if self.category != 0 && b.4 != ["", "log", "prod", "pwr"][self.category as usize] {
                    continue;
                }
                let a = Rect::new(
                    rx + (n % 2) * (rw / 2 + 5),
                    top + 63 + (n / 2) * 135 - self.scroll,
                    rw / 2 - 5,
                    128,
                );
                n += 1;
                c.rect(a, 0xff17212b, 10);
                c.outline(a, EDGE, 10);
                c.icon(9 + i, a.x + 12, a.y + 14, 38);
                c.wrap(b.1, a.x + 60, a.y + 27, a.w - 72, 14, 19, true, TEXT);
                c.wrap(b.2, a.x + 60, a.y + 41, a.w - 72, 12, 17, true, AMBER);
                c.wrap(b.3, a.x + 10, a.y + 70, a.w - 20, 12, 18, true, MUTED);
                c.center(
                    "Elegir y colocar →",
                    Rect::new(a.x, a.y + 103, a.w, 20),
                    12,
                    true,
                    AMBER,
                );
                if a.y >= top + 43 && a.y + a.h <= bottom {
                    self.hit(a, Action::Tool(b.0), b.1, true);
                }
            }
            self.max_scroll = ((n + 1) / 2 * 135 - (bottom - top - 63)).max(0);
        } else {
            let mut yy = top - self.scroll;
            for i in 0..6 {
                let rec = HandRecipeId::from_index(i).unwrap();
                let def = rec.def();
                let count = s.world.max_smart_craftable(rec);
                let a = Rect::new(
                    rx + (i as i32 % 2) * (rw / 2 + 5),
                    yy + (i as i32 / 2) * 110,
                    rw / 2 - 5,
                    100,
                );
                c.rect(a, 0xff17212b, 10);
                c.outline(a, if count > 0 { 0xff3b617e } else { 0xff293d4a }, 10);
                c.icon(def.output.0.index(), a.x + 12, a.y + 26, 43);
                c.wrap(
                    if i == 3 {
                        "Cable ×2"
                    } else {
                        ITEM_NAMES[def.output.0.index()]
                    },
                    a.x + 71,
                    a.y + if count > 0 { 34 } else { 42 },
                    a.w - if count > 0 { 130 } else { 84 },
                    14,
                    19,
                    true,
                    if count > 0 { TEXT } else { 0xff9aa2ac },
                );
                c.mono_wrap(
                    &if count > 0 {
                        "Listo · preparamos lo necesario".into()
                    } else {
                        format!("Te falta: {}", craft_missing(s, rec))
                    },
                    a.x + 71,
                    a.y + if count > 0 { 58 } else { 66 },
                    a.w - if count > 0 { 130 } else { 84 },
                    11.0,
                    16,
                    true,
                    if count > 0 { 0xff75efc7 } else { 0xff7c8a95 },
                );
                if count > 0 {
                    c.text("Crear", a.x + a.w - 49, a.y + 54, 12, true, AMBER);
                }
                if a.y >= top && a.y + a.h <= bottom {
                    self.hit(a, Action::Craft(i as u8), def.name_es, count > 0);
                }
            }
            yy = bottom - 59;
            c.rect(Rect::new(rx, yy, rw, 68), 0xff0a0f14, 0);
            c.outline(Rect::new(rx, yy, rw, 68), EDGE, 0);
            c.text("Preparando tus objetos", rx + 10, yy + 19, 12, true, MUTED);
            if s.world.hand_craft.queue.is_empty() {
                c.text("Sin tareas", rx + rw - 82, yy + 19, 12, true, 0xffffa52a);
                c.text(
                    "Elige un objeto arriba. Los pasos previos se hacen solos.",
                    rx + 10,
                    yy + 53,
                    10,
                    false,
                    MUTED,
                );
            }
            yy += 26;
            for (i, j) in s.world.hand_craft.queue.iter().enumerate() {
                let a = Rect::new(rx, yy + i as i32 * 38, rw, 32);
                self.button(
                    c,
                    a,
                    &format!(
                        "{} ×{}    ·    Cancelar ✕",
                        ITEM_NAMES[j.recipe.def().output.0.index()],
                        j.count
                    ),
                    Action::Cancel(i),
                    false,
                    true,
                );
            }
            self.max_scroll =
                (yy + self.scroll + s.world.hand_craft.queue.len() as i32 * 38 - bottom).max(0);
        }
        c.clip = None;
    }
    fn machine(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        let Some(ui) = s.compute_machine_ui() else {
            return;
        };
        let Some(id) = s.selected_entity_id() else {
            return;
        };
        let w = &s.world;
        let x = r.x + 24;
        let inner = r.w - 48;
        let name = if w.miners.get(id).is_some() {
            "Extractor de mineral"
        } else if w.smelters.get(id).is_some() {
            "Horno"
        } else if w.assemblers.get(id).is_some() {
            "Ensambladora"
        } else if w.belts.get(id).is_some() {
            "Cinta transportadora"
        } else if w.splitters.get(id).is_some() {
            "Divisor de cintas"
        } else if w.silos.get(id).is_some() {
            "Almacén"
        } else if w.undergrounds.get(id).is_some() {
            "Cinta subterránea"
        } else if w.inserters.get(id).is_some() {
            "Brazo de carga"
        } else if w.power_poles.get(id).is_some() {
            "Poste eléctrico"
        } else if w.coal_generators.get(id).is_some() {
            "Generador térmico"
        } else {
            "Estación de Camiones"
        };
        c.text(name, x, r.y + 47, 23, true, TEXT);
        let pos = s.selected_cell.unwrap();
        c.text(
            &format!("Ubicación ({}, {})", pos.0, pos.1),
            x,
            r.y + 72,
            12,
            false,
            MUTED,
        );
        c.line(x, r.y + 90, x + inner, r.y + 90, EDGE);
        let top = r.y + 105;
        let bottom = r.y + r.h - 20;
        c.clip = Some(Rect::new(x, top, inner, bottom - top));
        let mut yy = top - self.scroll;
        let paused = s.machine_info(0) == 1;
        c.rect(Rect::new(x, yy, inner, 45), 0xff1c2933, 6);
        let condition = hud_feedback::condition(w, id);
        let status = if let Some(condition) = &condition {
            condition.label
        } else if paused {
            "Pausada por ti"
        } else if w.miners.get(id).is_some() && s.machine_info(1) == 0 {
            "Sin mineral: busca otra veta"
        } else {
            &ui.state_badge
        };
        c.rect(
            Rect::new(x + 12, yy + 19, 8, 8),
            machine_badge_color(&s.world, id, s.paused),
            2,
        );
        c.text(status, x + 28, yy + 23, 14, true, TEXT);
        if let Some(caption) = machine_pause_caption(s.paused) {
            c.text(caption, x + 28, yy + 39, 11, false, 0xff66c5df);
        }
        yy += 72;
        let help = if let Some(flow) = flow_help(s) {
            flow
        } else if let Some(d) = production_explanation(w, id) {
            d
        } else if w.miners.get(id).is_some() {
            format!("Extrae el mineral que hay debajo. Reserva de esta celda: {} minerales. Al agotarse, mueve el extractor a otra veta.",s.machine_info(1))
        } else if w.assemblers.get(id).is_some() {
            let asm = w.assemblers.get(id).unwrap();
            format!(
                "Elige el objeto que quieres producir. Necesita: {}.",
                asm.recipe
                    .def()
                    .inputs
                    .iter()
                    .map(|&(it, n)| format!("{n} {}", ITEM_NAMES[it.index()]))
                    .collect::<Vec<_>>()
                    .join(" y ")
            )
        } else if w.depots.get(id).is_some() {
            "Conecta dos estaciones y alimenta la de origen. El camión transporta la carga sin pasos extra.".into()
        } else {
            "Deposita sus materiales compatibles o usa cintas y brazos. Configura su trabajo con los controles de esta ventana.".into()
        };
        yy = draw_diagnosis_text(c, &help, x, yy, inner) + 20;
        yy = self.configuration_controls(s, c, x, yy, inner);
        let mut content = false;
        for flow in 0..2 {
            let amounts: Vec<_> = (0..9)
                .filter_map(|i| {
                    let n = s.machine_item(i, flow);
                    if n > 0 {
                        Some((i, n))
                    } else {
                        None
                    }
                })
                .collect();
            if amounts.is_empty() {
                continue;
            }
            content = true;
            c.text(
                if flow == 0 {
                    "Materiales dentro"
                } else {
                    "Objetos producidos"
                },
                x,
                yy,
                12,
                true,
                MUTED,
            );
            yy += 12;
            for (i, n) in amounts {
                c.icon(i as usize, x + 5, yy, 32);
                c.text(ITEM_NAMES[i as usize], x + 48, yy + 22, 14, false, TEXT);
                c.text(&n.to_string(), x + inner - 60, yy + 22, 17, true, AMBER);
                yy += 39;
            }
        }
        if !content {
            c.text("No hay materiales almacenados.", x, yy, 13, false, MUTED);
            yy += 24;
        }
        yy += 14;
        match ui.control {
            crate::MachineControlKind::AssemblerRecipe {
                current,
                tier,
                mk2_unlocked,
            } => {
                c.text("QUÉ OBJETO FABRICAR", x, yy, 12, true, MUTED);
                yy += 15;
                for (i, label) in ["Cable", "Engranaje", "Chip"].iter().enumerate() {
                    let a = Rect::new(x + i as i32 * (inner / 3 + 3), yy, inner / 3 - 6, 64);
                    self.button(
                        c,
                        a,
                        label,
                        Action::Command(18 + i as u32),
                        current as usize == i,
                        true,
                    );
                    c.icon([4, 5, 6][i], a.x + 12, a.y + 16, 32);
                }
                yy += 80;
                if tier == 1 {
                    let mk2_unlocked =
                        mk2_unlocked && s.world.research.is_unlocked(TechId::AssemblerMk2);
                    self.button(
                        c,
                        Rect::new(x, yy, inner, 38),
                        if mk2_unlocked {
                            "Mejorar a Mk.2 · 12 Placas de Hierro y 10 de Cobre"
                        } else {
                            "Mejora bloqueada · Investiga Ensambladoras mejoradas"
                        },
                        Action::Command(28),
                        false,
                        mk2_unlocked,
                    );
                    yy += 54;
                }
            }
            crate::MachineControlKind::SmelterMode { current } => {
                c.text("QUÉ METAL PRODUCIR", x, yy, 12, true, MUTED);
                yy += 15;
                for (i, label) in ["Automático", "Placa de Hierro", "Placa de Cobre"]
                    .iter()
                    .enumerate()
                {
                    self.button(
                        c,
                        Rect::new(x + i as i32 * (inner / 3 + 3), yy, inner / 3 - 6, 64),
                        label,
                        Action::Command(15 + i as u32),
                        current as usize == i,
                        true,
                    );
                }
                yy += 82;
            }
            crate::MachineControlKind::ItemFilter { current, .. } => {
                c.text(
                    if w.splitters.get(id).is_some() {
                        "DESVIAR A LA SALIDA IZQUIERDA"
                    } else {
                        "QUÉ MATERIAL RECOGER"
                    },
                    x,
                    yy,
                    12,
                    true,
                    MUTED,
                );
                yy += 15;
                let acts = [4, 5, 6, 10, 11, 12, 13, 14, 30, 34];
                for (i, a) in acts.iter().enumerate() {
                    let rr = Rect::new(
                        x + i as i32 % 5 * (inner / 5 + 2),
                        yy + i as i32 / 5 * 91,
                        inner / 5 - 7,
                        82,
                    );
                    self.button(
                        c,
                        rr,
                        if i == 0 { "Todo" } else { ITEM_NAMES[i - 1] },
                        Action::Command(*a),
                        if i == 0 {
                            current.is_none()
                        } else {
                            current == ItemType::from_index(i - 1)
                        },
                        true,
                    );
                    if i > 0 {
                        c.icon(i - 1, rr.x + 7, rr.y + 7, 26);
                    }
                }
                yy += 195;
            }
            crate::MachineControlKind::UndergroundMode { is_exit } => {
                self.button(
                    c,
                    Rect::new(x, yy, inner / 2 - 5, 48),
                    "Entrada ↓",
                    Action::Command(7),
                    !is_exit,
                    true,
                );
                self.button(
                    c,
                    Rect::new(x + inner / 2 + 5, yy, inner / 2 - 5, 48),
                    "Salida ↑",
                    Action::Command(8),
                    is_exit,
                    true,
                );
                yy += 67;
            }
            _ => {}
        }
        if let Some(d) = w.depots.get(id) {
            let recv = d.role == autofact_core::DepotRole::Receive;
            self.button(
                c,
                Rect::new(x, yy, 155, 43),
                "↑ Enviar carga",
                Action::DepotChoose,
                !recv,
                true,
            );
            self.button(
                c,
                Rect::new(x + 165, yy, 155, 43),
                "↓ Recibir carga",
                Action::DepotReceive,
                recv,
                true,
            );
            yy += 65;
            if self.depot_choosing {
                for (other, _) in w.depots.iter() {
                    if other == id {
                        continue;
                    }
                    if let Some(p) = w.positions.get(other) {
                        self.button(
                            c,
                            Rect::new(x, yy, inner, 40),
                            &format!("Entregar en estación ({}, {}) →", p.x, p.y),
                            Action::DepotTarget(p.x, p.y),
                            false,
                            true,
                        );
                        yy += 48;
                    }
                }
            } else if let Some(target) = d.target_depot.and_then(|id| w.positions.get(id)) {
                c.text(
                    &format!(
                        "Destino: ({}, {}) · Camión automático activo",
                        target.x, target.y
                    ),
                    x,
                    yy,
                    13,
                    false,
                    MUTED,
                );
                yy += 30;
            }
        }
        if w.coal_generators.get(id).is_some() || w.power_poles.get(id).is_some() {
            let net = w.power_network_info_at_cell(pos.0, pos.1);
            let status = net.map_or("Sin red eléctrica".into(), |n| {
                format!(
                    "Red: {:.1} / {:.1} MW{}",
                    n.demand_mw,
                    n.capacity_mw,
                    if n.tripped {
                        " · Disyuntor saltado"
                    } else {
                        ""
                    }
                )
            });
            c.text(&status, x, yy, 14, true, MUTED);
            yy += 15;
            self.button(
                c,
                Rect::new(x, yy, inner, 40),
                "Rearmar la red eléctrica",
                Action::Command(31),
                false,
                true,
            );
            yy += 58;
        }
        // The DOM offers smelter collection only for produced plates, not
        // for ore still in the input buffer (scene extra118 in the reference).
        let collectable = w
            .smelters
            .get(id)
            .map_or(content, |sm| sm.output_plates > 0);
        if collectable {
            self.button(
                c,
                Rect::new(x, yy, inner, 40),
                "Recoger objetos a tu mochila",
                Action::Command(21),
                false,
                true,
            );
            yy += 53;
        }
        let storage = w.silos.get(id).is_some();
        let pole = w.power_poles.get(id).is_some();
        let feed = w.smelters.get(id).is_some()
            || w.assemblers.get(id).is_some()
            || w.depots.get(id).is_some()
            || storage
            || w.coal_generators.get(id).is_some();
        if feed {
            self.button(
                c,
                Rect::new(x, yy, 280, 42),
                "Depositar materiales compatibles",
                Action::Command(37),
                false,
                true,
            );
        }
        if !storage && !pole {
            self.button(
                c,
                Rect::new(x + if feed { 292 } else { 0 }, yy, 190, 42),
                if paused {
                    "Reanudar máquina"
                } else {
                    "Pausar máquina"
                },
                Action::Command(36),
                paused,
                true,
            );
        }
        yy += 63;
        if !storage && !pole {
            c.line(x, yy - 10, x + inner, yy - 10, EDGE);
            c.text("Dirección de salida", x, yy + 23, 12, false, MUTED);
            for (i, label) in ["→ Este", "↓ Sur", "← Oeste", "↑ Norte"].iter().enumerate() {
                self.button(
                    c,
                    Rect::new(x + inner - 410 + i as i32 * 104, yy, 98, 40),
                    label,
                    Action::Direction(i as u8),
                    selected_dir(s) == i as u8,
                    true,
                );
            }
            yy += 60;
        }
        self.button(
            c,
            Rect::new(x + inner - 280, yy, 165, 40),
            "Construir otra [Q]",
            Action::Command(3),
            false,
            true,
        );
        self.button(
            c,
            Rect::new(x + inner - 105, yy, 105, 40),
            "Desmontar",
            Action::Command(2),
            false,
            true,
        );
        yy += 55;
        self.max_scroll = (yy + self.scroll - bottom).max(0);
        c.clip = None;
    }
    fn graphics(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        self.accessibility_settings(s, c, r);
    }
}
fn intersection(a: Rect, b: Rect) -> Rect {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Rect::new(
        x,
        y,
        (a.x + a.w).min(b.x + b.w) - x,
        (a.y + a.h).min(b.y + b.h) - y,
    )
}
fn craft_missing(s: &Session, recipe: HandRecipeId) -> String {
    fn need(item: ItemType, mut n: u32, stock: &mut [u32; 9], missing: &mut Vec<&'static str>) {
        let got = stock[item.index()].min(n);
        stock[item.index()] -= got;
        n -= got;
        if n == 0 {
            return;
        }
        let recipe = (0..6)
            .filter_map(HandRecipeId::from_index)
            .find(|r| r.def().output.0 == item);
        let Some(recipe) = recipe else {
            let name = ITEM_NAMES[item.index()];
            if !missing.contains(&name) {
                missing.push(name);
            }
            return;
        };
        let d = recipe.def();
        let batches = (n + d.output.1 as u32 - 1) / d.output.1 as u32;
        for &(it, count) in d.inputs {
            need(it, count as u32 * batches, stock, missing);
        }
        stock[item.index()] += batches * d.output.1 as u32 - n;
    }
    let mut stock = std::array::from_fn(|i| s.world.available_for_build(ItemType::ALL[i]));
    let mut missing = Vec::new();
    for &(it, n) in recipe.def().inputs {
        need(it, n as u32, &mut stock, &mut missing);
    }
    if missing.is_empty() {
        "materiales".into()
    } else {
        missing.join(" y ")
    }
}

fn tool(n: u8) -> Tool {
    match n {
        0 => Tool::Inspect,
        12 => Tool::Slab,
        13 => Tool::Demolish,
        _ => Tool::Build(match n {
            1 => BuildKind::Belt,
            2 => BuildKind::Underground,
            3 => BuildKind::Inserter,
            4 => BuildKind::Splitter,
            5 => BuildKind::Miner,
            6 => BuildKind::Smelter,
            7 => BuildKind::Assembler,
            8 => BuildKind::Silo,
            9 => BuildKind::Lab,
            10 => BuildKind::PowerPole,
            11 => BuildKind::CoalGenerator,
            _ => BuildKind::Depot,
        }),
    }
}
fn machine_pause_caption(globally_paused: bool) -> Option<&'static str> {
    globally_paused.then_some("Pausa global: no produce")
}
fn machine_badge_color(
    w: &autofact_core::World,
    id: autofact_core::EntityId,
    globally_paused: bool,
) -> u32 {
    let state = crate::factory_motion::machine_state(w, id);
    let (r, g, b, _) = crate::factory_motion::status_light(state, globally_paused, 0.5);
    0xff000000
        | ((r * 255.).round() as u32) << 16
        | ((g * 255.).round() as u32) << 8
        | (b * 255.).round() as u32
}
#[cfg(test)]
mod machine_badge_tests {
    use super::*;
    #[test]
    fn inspector_distinguishes_global_pause_manual_off_and_ready() {
        let mut w = autofact_core::World::new();
        let id = w.spawn_smelter(8, 8, crate::Dir::East, 60.);
        w.smelters.get_mut(id).unwrap().input_ore = 10;
        let working = machine_badge_color(&w, id, false);
        let global = machine_badge_color(&w, id, true);
        assert_ne!(working, global);
        assert_eq!(
            machine_pause_caption(true),
            Some("Pausa global: no produce")
        );
        assert!(machine_pause_caption(false).is_none());
        w.disabled_entities.insert(id);
        let manual = machine_badge_color(&w, id, true);
        assert_ne!(manual, global);
        assert_ne!(manual, working);
        assert_eq!(manual, machine_badge_color(&w, id, false));
    }
}
fn short_tool(n: u8) -> &'static str {
    match n {
        1 => "Cinta",
        2 => "Subterr",
        3 => "Brazo",
        4 => "Split",
        5 => "Minero",
        6 => "Horno",
        7 => "Ensamb",
        8 => "Silo",
        9 => "Lab2x2",
        10 => "Poste",
        11 => "GenTérm",
        12 => "Losa",
        14 => "Estación",
        _ => "Cursor",
    }
}
fn is_research(s: &Session) -> bool {
    s.selected_cell.map_or(false, |(x, y)| {
        (-4..=-1).contains(&x) && (8..=11).contains(&y)
    }) || s
        .selected_entity_id()
        .map_or(false, |id| s.world.labs.get(id).is_some())
}
fn selected_dir(s: &Session) -> u8 {
    let Some(id) = s.selected_entity_id() else {
        return 0;
    };
    let w = &s.world;
    w.belts
        .get(id)
        .map(|m| m.dir)
        .or_else(|| w.miners.get(id).map(|m| m.dir))
        .or_else(|| w.smelters.get(id).map(|m| m.dir))
        .or_else(|| w.assemblers.get(id).map(|m| m.dir))
        .or_else(|| w.inserters.get(id).map(|m| m.dir))
        .or_else(|| w.splitters.get(id).map(|m| m.dir))
        .or_else(|| w.undergrounds.get(id).map(|m| m.dir))
        .or_else(|| w.depots.get(id).map(|m| m.dir))
        .or_else(|| w.coal_generators.get(id).map(|m| m.dir))
        .map_or(0, |d| d.quarter_turns_from_east() as u8)
}
struct NoSave;
impl crate::SaveStorage for NoSave {
    fn save(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn load(&mut self) -> Result<String, String> {
        Err("Sin guardado".into())
    }
}

/// Premultiplied accumulation internally, straight-alpha ARGB output for existing GL HUD shader.
struct Canvas<'a> {
    buf: &'a mut [u32],
    w: i32,
    h: i32,
    clip: Option<Rect>,
}
impl<'a> Canvas<'a> {
    fn new(buf: &'a mut [u32], w: usize, h: usize) -> Self {
        Self {
            buf,
            w: w as i32,
            h: h as i32,
            clip: None,
        }
    }
    fn pixel(&mut self, x: i32, y: i32, col: u32) {
        if x < 0
            || y < 0
            || x >= self.w
            || y >= self.h
            || self.clip.map_or(false, |r| !r.contains(x as f32, y as f32))
        {
            return;
        }
        let dst = &mut self.buf[(y * self.w + x) as usize];
        let a = col >> 24;
        if a == 255 || *dst == 0 {
            *dst = col;
            return;
        }
        if a == 0 {
            return;
        }
        let da = *dst >> 24;
        let oa = a + da * (255 - a) / 255;
        if oa == 0 {
            return;
        }
        let mut out = oa << 24;
        for sh in [0, 8, 16] {
            let v = (((col >> sh) & 255) * a + ((*dst >> sh) & 255) * da * (255 - a) / 255) / oa;
            out |= v << sh;
        }
        *dst = out;
    }
    fn rect(&mut self, r: Rect, col: u32, radius: i32) {
        let rr = radius.min(r.w / 2).min(r.h / 2).max(0);
        for y in r.y.max(0)..(r.y + r.h).min(self.h) {
            for x in r.x.max(0)..(r.x + r.w).min(self.w) {
                if rr > 0 {
                    let dx = (rr - (x - r.x).min(r.x + r.w - 1 - x)).max(0);
                    let dy = (rr - (y - r.y).min(r.y + r.h - 1 - y)).max(0);
                    if dx * dx + dy * dy > rr * rr {
                        continue;
                    }
                }
                self.pixel(x, y, col);
            }
        }
    }
    fn outline(&mut self, r: Rect, col: u32, rad: i32) {
        for x in r.x + rad..r.x + r.w - rad {
            self.pixel(x, r.y, col);
            self.pixel(x, r.y + r.h - 1, col);
        }
        for y in r.y + rad..r.y + r.h - rad {
            self.pixel(r.x, y, col);
            self.pixel(r.x + r.w - 1, y, col);
        }
        for sy in [-1, 1] {
            for sx in [-1, 1] {
                let cx = if sx < 0 {
                    r.x + rad
                } else {
                    r.x + r.w - rad - 1
                };
                let cy = if sy < 0 {
                    r.y + rad
                } else {
                    r.y + r.h - rad - 1
                };
                for a in 0..=rad {
                    let b = ((rad * rad - a * a) as f32).sqrt().round() as i32;
                    self.pixel(cx + sx * a, cy + sy * b, col);
                    self.pixel(cx + sx * b, cy + sy * a, col);
                }
            }
        }
    }
    fn line(&mut self, x: i32, y: i32, xx: i32, yy: i32, col: u32) {
        self.rect(Rect::new(x, y, (xx - x).max(1), (yy - y).max(1)), col, 0);
    }
    fn panel(&mut self, r: Rect, accent: u32) {
        self.rect(r, PANEL, 12);
        self.outline(r, EDGE, 12);
        self.line(r.x + 12, r.y + 1, r.x + r.w - 12, r.y + 3, accent);
    }
    fn glyph(ch: char, size: i32, bold: bool) -> Option<&'static [i32; 9]> {
        let sizes = [10, 11, 12, 13, 14, 17, 19, 22, 23, 27];
        let si = sizes.iter().position(|&n| n == size)?;
        let chars = ui_assets::GLYPHS.len() / 20;
        let ci = if (' '..='~').contains(&ch) {
            ch as usize - 32
        } else {
            95 + ui_assets::GLYPHS[95..chars]
                .iter()
                .position(|g| g[0] == ch as i32)?
        };
        ui_assets::GLYPHS.get((si * 2 + usize::from(bold)) * chars + ci)
    }
    fn measure(text: &str, size: i32, bold: bool) -> f32 {
        text.chars()
            .map(|ch| Self::glyph(ch, size, bold).map_or(size as f32 * 0.6, |g| g[7] as f32 / 64.))
            .sum()
    }
    fn text(&mut self, text: &str, x: i32, y: i32, size: i32, bold: bool, color: u32) {
        let mut xx = x as f32;
        for ch in text.chars() {
            if let Some(g) = Self::glyph(ch, size, bold) {
                for gy in 0..g[6] {
                    for gx in 0..g[5] {
                        let alpha = ui_assets::FONT[(g[8] + gy * g[5] + gx) as usize] as u32;
                        self.pixel(
                            xx.round() as i32 + g[3] + gx,
                            y + g[4] + gy,
                            ((color >> 24) * alpha / 255) << 24 | (color & 0xffffff),
                        );
                    }
                }
                xx += g[7] as f32 / 64.;
            } else {
                xx += size as f32 * 0.6;
            }
        }
    }
    fn center(&mut self, text: &str, r: Rect, size: i32, bold: bool, col: u32) {
        let lines: Vec<_> = text.split('\n').collect();
        let lineh = size + 5;
        let yy = r.y + (r.h - lines.len() as i32 * lineh) / 2 + size;
        for (i, l) in lines.iter().enumerate() {
            let x = r.x + (r.w - Self::measure(l, size, bold).round() as i32) / 2;
            self.text(l, x, yy + i as i32 * lineh, size, bold, col);
        }
    }
    fn wrap(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        size: i32,
        lineh: i32,
        bold: bool,
        col: u32,
    ) -> i32 {
        let mut line = String::new();
        let mut yy = y;
        for word in text.split_whitespace() {
            let test = if line.is_empty() {
                word.into()
            } else {
                format!("{line} {word}")
            };
            if Self::measure(&test, size, bold) > width as f32 && !line.is_empty() {
                self.text(&line, x, yy, size, bold, col);
                line = word.into();
                yy += lineh;
            } else {
                line = test;
            }
        }
        if !line.is_empty() {
            self.text(&line, x, yy, size, bold, col);
        }
        yy + lineh
    }
    fn mono_glyph(ch: char, size: f32, bold: bool) -> Option<&'static [i32; 9]> {
        let si = mono_assets::SIZES.iter().position(|&n| n == size)?;
        let ci = if (' '..='~').contains(&ch) {
            ch as usize - 32
        } else {
            95 + mono_assets::GLYPHS[95..mono_assets::CHAR_COUNT]
                .iter()
                .position(|g| g[0] == ch as i32)?
        };
        mono_assets::GLYPHS.get((si * 2 + usize::from(bold)) * mono_assets::CHAR_COUNT + ci)
    }
    fn mono_measure(text: &str, size: f32, bold: bool) -> f32 {
        text.chars()
            .map(|ch| Self::mono_glyph(ch, size, bold).map_or(size * 0.6, |g| g[7] as f32 / 64.))
            .sum()
    }
    fn mono(&mut self, text: &str, x: i32, y: i32, size: f32, bold: bool, color: u32) {
        let mut xx = x as f32;
        for ch in text.chars() {
            if let Some(g) = Self::mono_glyph(ch, size, bold) {
                for gy in 0..g[6] {
                    for gx in 0..g[5] {
                        let alpha = mono_assets::FONT[(g[8] + gy * g[5] + gx) as usize] as u32;
                        self.pixel(
                            xx.round() as i32 + g[3] + gx,
                            y + g[4] + gy,
                            ((color >> 24) * alpha / 255) << 24 | (color & 0xffffff),
                        );
                    }
                }
                xx += g[7] as f32 / 64.;
            } else {
                xx += size * 0.6;
            }
        }
    }
    fn mono_wrap(
        &mut self,
        text: &str,
        x: i32,
        y: i32,
        width: i32,
        size: f32,
        line_height: i32,
        bold: bool,
        color: u32,
    ) {
        let mut line = String::new();
        let mut yy = y;
        for word in text.split_whitespace() {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && Self::mono_measure(&next, size, bold) > width as f32 {
                self.mono(&line, x, yy, size, bold, color);
                yy += line_height;
                line = word.to_string();
            } else {
                line = next;
            }
        }
        self.mono(&line, x, yy, size, bold, color);
    }
    fn mono_right(&mut self, text: &str, right: i32, y: i32, size: f32, bold: bool, color: u32) {
        self.mono(
            text,
            right - Self::mono_measure(text, size, bold).round() as i32,
            y,
            size,
            bold,
            color,
        );
    }
    fn gradient(&mut self, r: Rect, top: u32, bottom: u32, radius: i32) {
        // One rounded silhouette, interpolated in sRGB like the reference CSS gradient.
        let rad = radius.min(r.w / 2).min(r.h / 2).max(0);
        for yy in 0..r.h {
            let mut color = 0u32;
            for sh in [0, 8, 16, 24] {
                let a = ((top >> sh) & 255) as i32;
                let b = ((bottom >> sh) & 255) as i32;
                color |= ((a + (b - a) * yy / (r.h - 1).max(1)) as u32) << sh;
            }
            let corner = if yy < rad {
                rad - yy - 1
            } else if yy >= r.h - rad {
                yy - (r.h - rad)
            } else {
                0
            };
            let inset = if corner > 0 {
                rad - ((rad * rad - corner * corner) as f32).sqrt().floor() as i32
            } else {
                0
            };
            self.rect(
                Rect::new(r.x + inset, r.y + yy, r.w - 2 * inset, 1),
                color,
                0,
            );
        }
    }
    fn icon(&mut self, index: usize, x: i32, y: i32, size: i32) {
        if index >= ui_assets::ICONS.len() / (46 * 46 * 4) {
            return;
        }
        let offset = index * 46 * 46 * 4;
        for dy in 0..size {
            for dx in 0..size {
                let p = offset + ((dy * 46 / size) * 46 + dx * 46 / size) as usize * 4;
                let a = ui_assets::ICONS[p + 3] as u32;
                let col = (a << 24)
                    | ((ui_assets::ICONS[p] as u32) << 16)
                    | ((ui_assets::ICONS[p + 1] as u32) << 8)
                    | ui_assets::ICONS[p + 2] as u32;
                self.pixel(x + dx, y + dy, col);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dir, HudConfig, RecipeId, World};
    fn session() -> Session {
        Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820)
    }
    fn paint(ui: &mut DesktopUi, s: &Session) {
        ui.draw(s, &mut vec![0; 1100 * 820], 1100, 820);
    }
    #[test]
    fn native_assets_cover_every_web_item_and_building() {
        assert_eq!(ui_assets::BUILDINGS.len(), 13);
        assert_eq!(ui_assets::ICONS.len(), 27 * 46 * 46 * 4);
        for ch in "áéíóúñ¿¡«»→✕".chars() {
            assert!(Canvas::glyph(ch, 14, false).is_some());
        }
        for g in ui_assets::GLYPHS {
            assert!(g[8] >= 0);
            assert!(g[8] as usize + (g[5] * g[6]) as usize <= ui_assets::FONT.len());
        }
    }
    #[test]
    fn native_inventory_has_nine_materials_six_one_click_recipes_and_thirteen_buildings() {
        let mut s = session();
        s.world.backpack.add(ItemType::Ore, 20);
        let mut ui = DesktopUi::default();
        ui.dispatch(&mut s, Action::Inventory);
        paint(&mut ui, &s);
        assert_eq!(
            ui.hits
                .iter()
                .filter(|h| matches!(h.action, Action::Craft(_)))
                .count(),
            6
        );
        ui.dispatch(&mut s, Action::Craft(4));
        assert!(!s.world.hand_craft.queue.is_empty());
        ui.dispatch(&mut s, Action::Tab(true));
        paint(&mut ui, &s);
        assert_eq!(ui_assets::BUILDINGS.len(), 13);
        ui.dispatch(&mut s, Action::Tool(14));
        assert_eq!(s.tool, Tool::Build(BuildKind::Depot));
        assert!(!ui.inventory);
    }
    #[test]
    fn native_research_selection_does_not_start_until_confirmation() {
        let mut s = session();
        let id = s.world.spawn_lab(4, 4, Dir::East);
        s.world.labs.get_mut(id).unwrap().modules = 8;
        s.selected_cell = Some((4, 4));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s);
        ui.dispatch(&mut s, Action::Research(0));
        assert_eq!(s.machine_info(3), -1);
        ui.dispatch(&mut s, Action::StartResearch);
        assert_eq!(s.machine_info(3), 0);
        assert_eq!(s.world.research.active_tech, None);
        ui.dispatch(&mut s, Action::Command(36));
        assert_eq!(s.machine_info(0), 1);
        ui.dispatch(&mut s, Action::Command(21));
        assert_eq!(s.machine_item(6, 0), 0);
        assert_eq!(s.world.backpack.get(ItemType::Circuit), 8);
    }
    #[test]
    fn native_modal_blocks_movement_laser_orbit_build_and_clicks() {
        let mut s = session();
        let mut ui = DesktopUi::default();
        ui.inventory = true;
        let mut f = FrameInput {
            move_x: 1.,
            move_y: 1.,
            mouse_pos: Some((500., 400.)),
            left_down: true,
            left_pressed: true,
            right_down: true,
            laser_held: true,
            tool_hotkey: Some(1),
            orbit_yaw_delta: 1.,
            scroll_y: 1.,
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut f, Keys::default());
        assert_eq!(f.move_x, 0.);
        assert_eq!(f.move_y, 0.);
        assert_eq!(f.orbit_yaw_delta, 0.);
        assert!(!f.left_down && !f.left_pressed && !f.right_down && !f.laser_held);
        assert!(f.mouse_pos.is_none());
        assert_eq!(f.tool_hotkey, None);
    }
    #[test]
    fn native_escape_closes_modal_without_quitting_or_leaking_into_world() {
        let mut s = session();
        s.selected_cell = Some((-3, 9));
        let mut ui = DesktopUi::default();
        let mut f = FrameInput {
            escape_pressed: true,
            left_pressed: false,
            ..FrameInput::default()
        };
        ui.input(
            &mut s,
            &mut f,
            Keys {
                escape: true,
                ..Keys::default()
            },
        );
        assert_eq!(s.selected_cell, None);
        assert!(!f.escape_pressed);
    }
    #[test]
    fn native_station_has_route_controls_and_preserves_real_cargo() {
        let mut s = session();
        let a = s.world.spawn_depot(4, 4, Dir::East);
        let b = s.world.spawn_depot(20, 4, Dir::East);
        s.selected_cell = Some((4, 4));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s);
        assert!(ui.hits.iter().any(|h| h.action == Action::DepotChoose));
        ui.dispatch(&mut s, Action::DepotChoose);
        paint(&mut ui, &s);
        assert!(ui
            .hits
            .iter()
            .any(|h| h.action == Action::DepotTarget(20, 4)));
        ui.dispatch(&mut s, Action::DepotTarget(20, 4));
        assert_eq!(s.world.depots.get(a).unwrap().target_depot, Some(b));
        s.world.backpack.add(ItemType::Plate, 12);
        ui.dispatch(&mut s, Action::Command(37));
        assert_eq!(s.machine_item(1, 0), 12);
        ui.dispatch(&mut s, Action::Command(21));
        assert_eq!(s.world.backpack.get(ItemType::Plate), 12);
    }
    #[test]
    fn native_all_machine_windows_expose_close_and_contextual_commands() {
        let mut s = session();
        let ids = [
            s.world.spawn_belt(4, 4, Dir::East),
            s.world.spawn_miner(8, 4, 1., ItemType::Ore),
            s.world.spawn_smelter(12, 4, Dir::East, 1.),
            s.world.spawn_splitter(16, 4, Dir::East),
            s.world.spawn_silo(20, 4),
            s.world
                .spawn_assembler(24, 4, Dir::East, RecipeId::IronGear),
            s.world.spawn_underground(28, 4, Dir::East, false),
            s.world.spawn_inserter(32, 4, Dir::East, None),
            s.world.spawn_power_pole(36, 4),
            s.world.spawn_coal_generator(40, 4, Dir::East),
            s.world.spawn_depot(44, 4, Dir::East),
            s.world.spawn_lab(48, 4, Dir::East),
        ];
        let mut ui = DesktopUi::default();
        for id in ids {
            s.selected_cell = s.world.positions.get(id).map(|p| (p.x, p.y));
            paint(&mut ui, &s);
            assert!(ui.hits.iter().any(|h| h.action == Action::Close));
            assert!(
                ui.hits
                    .iter()
                    .any(|h| matches!(h.action, Action::Command(_))),
                "missing controls {:?}",
                s.selected_cell
            );
        }
    }
    #[test]
    fn native_keyboard_focus_and_quickbar_are_real_hitboxes() {
        let mut s = session();
        let mut ui = DesktopUi::default();
        ui.inventory = true;
        paint(&mut ui, &s);
        let mut f = FrameInput::default();
        ui.input(
            &mut s,
            &mut f,
            Keys {
                tab: true,
                ..Keys::default()
            },
        );
        assert!(ui.focused.is_some());
        ui.inventory = false;
        s.clear_selection();
        ui.quickbar[0] = 14;
        let mut f = FrameInput::default();
        ui.input(
            &mut s,
            &mut f,
            Keys {
                digit: Some(0),
                ..Keys::default()
            },
        );
        assert_eq!(f.tool_hotkey, Some(14));
    }
    #[test]
    fn audit_missing_prerequisites_follow_smart_chains() {
        let mut s = session();
        for it in ItemType::ALL {
            let n = s.world.backpack.get(it);
            s.world.backpack.take(it, n);
        }
        let chip = HandRecipeId::from_index(5).unwrap();
        assert_eq!(
            craft_missing(&s, chip),
            "Mineral de Hierro y Mineral de Cobre"
        );
        let wire = HandRecipeId::from_index(3).unwrap();
        assert_eq!(craft_missing(&s, wire), "Mineral de Cobre");
        let coal = HandRecipeId::from_index(2).unwrap();
        assert_eq!(craft_missing(&s, coal), "Madera");
    }
    #[test]
    fn audit_hud_has_rotation_flow_and_demolition_controls() {
        let mut s = session();
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s);
        for a in [Action::Rotate, Action::Flow, Action::Tool(13)] {
            assert!(ui.hits.iter().any(|h| h.action == a && h.enabled));
        }
        let before = s.build_dir;
        ui.dispatch(&mut s, Action::Rotate);
        assert_eq!(s.build_dir, before.cw());
    }
}

#[cfg(test)]
mod functional_regressions {
    use super::*;
    use crate::HudConfig;
    fn fixture(text: &str) -> (DesktopUi, Session) {
        let mut world = crate::World::new();
        world
            .load_from_str(&format!("# Autofact save v11\n{text}"))
            .unwrap();
        (
            DesktopUi::default(),
            Session::new(world, HudConfig::from_preset("immersive"), 1100, 820),
        )
    }
    fn hit(ui: &mut DesktopUi, s: &mut Session, action: Action) {
        let mut pixels = vec![0; 1100 * 820];
        for _ in 0..20 {
            ui.draw(s, &mut pixels, 1100, 820);
            if let Some(h) = ui
                .hits
                .iter()
                .find(|h| h.action == action && h.enabled)
                .cloned()
            {
                let mut input = FrameInput {
                    mouse_pos: Some((
                        h.rect.x as f32 + h.rect.w as f32 / 2.,
                        h.rect.y as f32 + h.rect.h as f32 / 2.,
                    )),
                    left_down: true,
                    left_pressed: true,
                    ..FrameInput::default()
                };
                ui.input(s, &mut input, Keys::default());
                return;
            }
            let mut input = FrameInput {
                mouse_pos: Some((150., 600.)),
                scroll_y: -4.,
                ..FrameInput::default()
            };
            ui.input(s, &mut input, Keys::default());
        }
        panic!("Control not reachable: {action:?}");
    }
    #[test]
    fn persisted_batch_cancel_refunds_every_unit_like_web() {
        let (mut ui, mut s) =
            fixture("BACKPACK 0 0 0 0 0 0 0 0 0\nHAND_CRAFT 0.0000 hand_gear:3\n");
        ui.inventory = true;
        hit(&mut ui, &mut s, Action::Cancel(0));
        assert_eq!(s.world.backpack.get(ItemType::Plate), 6);
        assert!(s.world.hand_craft.queue.is_empty());
        for _ in 0..80 {
            s.world.step(0.05);
        }
        assert_eq!(s.world.backpack.get(ItemType::IronGear), 0);
        let saved = s.world.save_to_string();
        s.world.load_from_str(&saved).unwrap();
        assert_eq!(s.world.backpack.get(ItemType::Plate), 6);
        assert!(s.world.hand_craft.queue.is_empty());
    }
    #[test]
    fn copying_general_machines_retains_inspector_like_web() {
        for record in [
            "BELT 4 4 E plate 0",
            "MINER 4 4 E 1 ore 0",
            "SMELTER2 4 4 E auto ore 1 0 0 0 0",
            "SPLITTER 4 4 E none 0 none",
            "INSERTER 4 4 E none 0 1 none",
            "UNDERGROUND 4 4 E in none 0",
            "ASSEMBLER 4 4 1 E wire 0 0 0 0 0 0",
            "COAL_GEN 4 4 E 0 0 0 0",
        ] {
            let (mut ui, mut s) = fixture(&format!("{record}\n"));
            s.selected_cell = Some((4, 4));
            hit(&mut ui, &mut s, Action::Command(3));
            assert_eq!(s.selected_cell, Some((4, 4)), "{record}");
            assert!(ui.modal(&s), "{record}");
            assert_ne!(s.tool, Tool::Inspect, "{record}");
        }
    }
    #[test]
    fn keyboard_q_closes_inspector_without_changing_button_copy_behavior() {
        for record in [
            "BELT 4 4 E plate 0",
            "SMELTER2 4 4 E auto ore 1 0 0 0 0",
            "LAB 4 4 E 0 0 1",
        ] {
            let (mut ui, mut s) = fixture(&format!("{record}\n"));
            s.selected_cell = Some((4, 4));
            let mut input = FrameInput {
                pipette_pressed: true,
                ..FrameInput::default()
            };
            ui.input(&mut s, &mut input, Keys::default());
            assert!(!ui.modal(&s), "Q must close inspector: {record}");
            assert_eq!(s.selected_cell, None);
            assert_ne!(s.tool, Tool::Inspect);
            assert!(
                !input.pipette_pressed,
                "do not also pipette the world under the modal"
            );
        }
    }
    #[test]
    fn copying_research_lab_still_closes_its_special_modal_like_web() {
        let (mut ui, mut s) = fixture("LAB 4 4 E 0 0 1\n");
        s.selected_cell = Some((4, 4));
        hit(&mut ui, &mut s, Action::Command(3));
        assert_eq!(s.selected_cell, None);
        assert!(!ui.modal(&s));
        assert_eq!(s.tool, Tool::Build(BuildKind::Lab));
    }
    #[test]
    fn smelter_collect_requires_output_not_just_input_like_web() {
        let (mut ui, mut s) = fixture("SMELTER2 4 4 E auto ore 1 0 8 0 0\n");
        s.selected_cell = Some((4, 4));
        let mut pixels = vec![0; 1100 * 820];
        ui.draw(&s, &mut pixels, 1100, 820);
        assert!(!ui.hits.iter().any(|h| h.action == Action::Command(21)));
        let id = s.selected_entity_id().unwrap();
        s.world.smelters.get_mut(id).unwrap().output_plates = 2;
        hit(&mut ui, &mut s, Action::Command(21));
        assert_eq!(s.world.backpack.get(ItemType::Plate), 2);
        ui.draw(&s, &mut pixels, 1100, 820);
        assert!(!ui.hits.iter().any(|h| h.action == Action::Command(21)));
    }
}

#[cfg(test)]
mod native_lifecycle_tests {
    use super::*;
    #[test]
    fn startup_exposes_only_lifecycle_hits_and_eats_world_input() {
        assert!(
            Canvas::glyph('A', 22, true).is_some(),
            "Lifecycle heading font must exist"
        );
        let mut ui = DesktopUi::default();
        ui.enable_native_lifecycle();
        let mut s = Session::new(crate::World::demo(), crate::HudConfig::maximal(), 1100, 820);
        let mut pixels = vec![0; 1100 * 820];
        ui.draw(&s, &mut pixels, 1100, 820);
        assert_eq!(ui.hits.len(), 4);
        assert!(ui
            .hits
            .iter()
            .all(|h| matches!(h.action, Action::Lifecycle(_))));
        let before = s.world.save_to_string();
        let mut input = FrameInput {
            left_pressed: true,
            save_pressed: true,
            move_x: 1.,
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut input, Keys::default());
        assert!(!input.save_pressed && !input.left_pressed);
        assert_eq!(s.world.save_to_string(), before);
    }
    #[test]
    fn save_menu_and_load_menu_record_clean_baseline() {
        let mut ui = DesktopUi::default();
        ui.enable_native_lifecycle();
        let path =
            std::env::temp_dir().join(format!("autofact-lifecycle-ui-{}.map", std::process::id()));
        ui.set_save_path(&path);
        let mut s = Session::new(crate::World::demo(), crate::HudConfig::maximal(), 1100, 820);
        ui.dispatch(&mut s, Action::Lifecycle(Choice::Demo));
        ui.dispatch(&mut s, Action::Save);
        assert!(!ui.lifecycle.as_ref().unwrap().dirty(&s));
        s.world.backpack.add(ItemType::Plate, 7);
        assert!(ui.lifecycle.as_ref().unwrap().dirty(&s));
        ui.dispatch(&mut s, Action::Load);
        assert!(!ui.lifecycle.as_ref().unwrap().dirty(&s));
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
#[path = "desktop_hud_ab_tests.rs"]
pub(crate) mod hud_ab_tests;
