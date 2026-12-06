//! Native, dependency-free reconstruction of the v0.9 web client.
//! No HTML engine at runtime. Assets are exported from the reference at build time.
//! Layout, rendering and hit testing use the same rectangles. The shared Session
//! command/query API is also the WebAssembly API, not a second set of game rules.
use crate::SaveStorage;
use crate::{
    ui_assets, BuildKind, FrameInput, HandRecipeId, HotbarAction, ItemType, Session, TechId, Tool,
};

mod mono_assets {
    include!("../ui_mono.rs");
}
mod configuration_clipboard;
use configuration_clipboard::{configuration_label, paste_rejection, selected_configuration};
mod inspector_collection;
mod inspector_navigation;
mod machine;
mod machine_signal;
use machine::*;
mod composite;
use composite::*;
mod lifecycle;
mod research;
mod shapes;
use lifecycle::*;
mod navigation;
use navigation::*;
mod preferences;
use preferences::*;
mod map;
use map::*;
mod accessibility;
mod qa;
use accessibility::*;
mod input_boundary;
mod lan;
mod lan_machine;
mod text_input;
#[cfg(feature = "window")]
pub(crate) use text_input::NativeTextInput;
use text_input::*;
mod ports;
use ports::*;
mod scaling;
use scaling::*;
mod craft_queue;
mod guidance;
mod inventory_compact;
mod placement;
mod startup;
use guidance::*;
mod diagnosis;
use diagnosis::*;
mod belt_feedback;
mod belt_removal;
#[cfg(test)]
mod belt_removal_tests;
#[cfg(test)]
mod belt_routes_tests;
mod construction;
use construction::*;

mod canvas;
use canvas::Canvas;
mod view_actions;
mod view_graphics;
mod view_hud;
mod view_input;
mod view_inspector;
mod view_inventory;
mod view_layout;
mod view_state;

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
    StartupToggle,
    StartupFocus,
    AudioMute,
    LanHost,
    LanScan,
    LanJoin(usize),
    LanManual,
    LanConnect,
    LanLeave,
    LanRetry,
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
    InspectorNeighbor(bool),
    NextIssues,
    PinBuild,
    BeltRouteMode,
    BeltRemovalMode,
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
    /// Physical middle/Alt drag; capture survives until all pointer buttons release.
    pub orbit_drag: bool,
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
    pub audio_muted: bool,
    pub(crate) focus_ready: bool,
    lan: crate::native_lan::NativeLan,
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
    belt_feedback_seen: Option<crate::action_feedback::Entry>,
    construction: ConstructionTools,
    startup: startup::Startup,
}
impl Default for DesktopUi {
    fn default() -> Self {
        Self {
            audio_muted: false,
            focus_ready: false,
            lan: Default::default(),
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
            belt_feedback_seen: None,
            construction: ConstructionTools::default(),
            startup: Default::default(),
        }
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
#[path = "tests/machine_badge_tests.rs"]
mod machine_badge_tests;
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

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "tests/functional_regressions.rs"]
mod functional_regressions;

#[cfg(test)]
#[path = "tests/native_lifecycle_tests.rs"]
mod native_lifecycle_tests;

#[cfg(test)]
#[path = "tests/hud_ab.rs"]
pub(crate) mod hud_ab_tests;
