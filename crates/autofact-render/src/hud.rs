//! HUD configurable estilo flat-vector / blueprint técnico + barra interactiva de construcción.
//!
//! Soporta tres presets (`Minimal`, `Immersive`, `Maximal`) alternables en vivo
//! con la tecla `H`, barra gráfica inferior con mini-sprites clicables/táctiles,
//! indicador de progreso hacia la Meta de Fase 1 (`30 placas/min`) y soporte de español.

use crate::draw::blit_rect;
use autofact_assets::{SpriteKind, Sprites};
use autofact_core::{
    BuildKind, BuildMode, Dir, ItemType, RecipeId, SmelterMode, TechId, PHASE1_GOAL_PLATES_PER_MIN,
};
use font8x8::UnicodeFonts;

/// Herramienta activa del ingeniero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// Solo inspección y movimiento de cámara (sin colocación accidental).
    Inspect,
    /// Colocación de estructura (`1..9`).
    Build(BuildKind),
    /// Pavimentación opcional de Losa Industrial FICSIT (`B` / `0`, `+35%` velocidad).
    Slab,
    /// Demolición de estructuras o losas (`X`).
    Demolish,
}

/// Acción disparada al hacer clic o tocar una casilla de la barra inferior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotbarAction {
    SelectTool(Tool),
    Rotate,
    ToggleMode,
}

/// Acción interactiva disparada con Clic Izquierdo dentro del Panel de Maquinaria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineUiAction {
    Close,
    SetFilter(Option<ItemType>),
    SetUndergroundExit(bool),
    SetSmelterMode(SmelterMode),
    SetAssemblerRecipe(RecipeId),
    UpgradeAssemblerMk2,
    SetResearchTech(TechId),
    DepositResearchModules,
    ResetPowerFuse,
    DepositCoal,
    CollectToBackpack,
    Rotate,
    Pipette,
    Demolish,
}

/// Modo de controles específicos del Panel Interactivo de Maquinaria.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineControlKind {
    None,
    /// Filtro de ítem entre las variantes del catálogo + `Todo`.
    ItemFilter {
        current: Option<ItemType>,
        label: &'static str,
    },
    /// Conmutador Entrada / Salida de Cinta Subterránea.
    UndergroundMode {
        is_exit: bool,
    },
    /// Modo metalúrgico de Fundición 2×2 (`Auto` / `Solo Fe` / `Solo Cu`).
    SmelterMode {
        current: SmelterMode,
    },
    /// Selector de receta industrial de Ensambladora + botón de ampliación a Mk.2 (`3×3`).
    AssemblerRecipe {
        current: RecipeId,
        tier: u8,
        mk2_unlocked: bool,
    },
    /// Árbol Tecnológico e inyección manual desde Mochila (`EV-07` y `Laboratorio 2×2`).
    ResearchTree {
        unlocked_mask: u8,
        active_tech: Option<TechId>,
        progress: [u32; TechId::COUNT],
        backpack_modules: u32,
        buffer_full: bool,
    },
    /// Control de Red Eléctrica / Disyuntor Satisfactory (`Poste`, `Generador de Carbón` o máquina con fusible saltado).
    PowerNode {
        tripped: bool,
        is_coal_gen: bool,
        coal_count: u8,
        backpack_coal: u32,
    },
    /// Botón dedicado para recoger todo el stock de un Silo hacia la Mochila del Ingeniero.
    SiloCollect {
        total_items: u32,
    },
}

/// Datos listos para presentar e interactuar en el Panel de Maquinaria (Desktop + CPU).
pub struct MachineUiData {
    pub title: String,
    pub coords: String,
    pub state_badge: String,
    pub state_col: u32,
    pub progress: f32,
    pub detail_a: String,
    pub detail_b: String,
    pub control: MachineControlKind,
    pub collectable_count: u32,
    pub rotatable: bool,
    pub demolishable: bool,
}

const HOTBAR_SLOTS: usize = 16;
const SLOT_W: usize = 52;
const SLOT_H: usize = 52;
const SLOT_GAP: usize = 4;
const HOTBAR_BOTTOM_PAD: usize = 8;

const MACHINE_UI_W: usize = 304;
const MACHINE_UI_H: usize = 212;

const FILTER_PILLS: [(Option<ItemType>, &str, u32); 10] = [
    (None, "Todo", 0x2CE8F5),
    (Some(ItemType::Ore), "MenaFe", 0xE67E22),
    (Some(ItemType::Plate), "PlacFe", 0x58B8FF),
    (Some(ItemType::CopperOre), "MenaCu", 0x35D98E),
    (Some(ItemType::CopperPlate), "PlacCu", 0xF57B38),
    (Some(ItemType::CopperWire), "Bobina", 0xFF9F43),
    (Some(ItemType::IronGear), "Engran", 0xB8CCE0),
    (Some(ItemType::Circuit), "Módulo", 0x2CE8A2),
    (Some(ItemType::Coal), "Carbón", 0x8EA4BE),
    (Some(ItemType::Wood), "Madera", 0xC88A46),
];

#[inline]
pub fn machine_ui_rect(width: usize, height: usize) -> Option<(usize, usize, usize, usize)> {
    if width < 520 || height < 380 {
        return None;
    }
    let x0 = width.saturating_sub(MACHINE_UI_W + 12);
    let y0 = 136usize;
    Some((x0, y0, MACHINE_UI_W, MACHINE_UI_H))
}

/// Indica si `(mx, my)` cae sobre el Panel Interactivo de Maquinaria abierto.
pub fn is_over_machine_ui(mx: f32, my: f32, width: usize, height: usize, has_panel: bool) -> bool {
    if !has_panel || mx < 0.0 || my < 0.0 {
        return false;
    }
    let Some((x0, y0, pw, ph)) = machine_ui_rect(width, height) else {
        return false;
    };
    let ux = mx as usize;
    let uy = my as usize;
    ux >= x0 && ux <= x0 + pw && uy >= y0 && uy <= y0 + ph
}

/// Resuelve qué botón del Panel Interactivo de Maquinaria fue pulsado con Clic Izquierdo.
pub fn machine_ui_action_at(
    mx: f32,
    my: f32,
    width: usize,
    height: usize,
    data: &MachineUiData,
) -> Option<MachineUiAction> {
    if mx < 0.0 || my < 0.0 {
        return None;
    }
    let (x0, y0, pw, _ph) = machine_ui_rect(width, height)?;
    let ux = mx as usize;
    let uy = my as usize;

    // Botón cerrar [×] en esquina superior derecha del panel
    if ux >= x0 + pw - 28 && ux <= x0 + pw - 4 && uy >= y0 + 4 && uy <= y0 + 24 {
        return Some(MachineUiAction::Close);
    }

    // Sección central de controles específicos (`y0 + 102 .. y0 + 148`)
    let ctrl_y = y0 + 102;
    match data.control {
        MachineControlKind::ItemFilter { .. } => {
            // Rejilla 3×3 compacta (`bw = 90`, `gap = 7`, `bh = 18`, `row_gap = 3`)
            let bw = 90usize;
            let gap = 7usize;
            let bh = 18usize;
            for (idx, &(flt, _, _)) in FILTER_PILLS.iter().enumerate() {
                let col = idx % 3;
                let row = idx / 3;
                let bx = x0 + 10 + col * (bw + gap);
                let by = ctrl_y + row * (bh + 3);
                if ux >= bx && ux < bx + bw && uy >= by && uy <= by + bh {
                    return Some(MachineUiAction::SetFilter(flt));
                }
            }
        }
        MachineControlKind::UndergroundMode { .. } => {
            if uy >= ctrl_y + 6 && uy <= ctrl_y + 32 {
                let bw = 138usize;
                let gap = 8usize;
                let bx0 = x0 + 10;
                if ux >= bx0 && ux < bx0 + bw {
                    return Some(MachineUiAction::SetUndergroundExit(false));
                }
                if ux >= bx0 + bw + gap && ux < bx0 + bw * 2 + gap {
                    return Some(MachineUiAction::SetUndergroundExit(true));
                }
            }
        }
        MachineControlKind::SmelterMode { .. } => {
            if uy >= ctrl_y + 6 && uy <= ctrl_y + 32 {
                let bw = 90usize;
                let gap = 7usize;
                let bx0 = x0 + 10;
                for (i, &m) in SmelterMode::ALL.iter().enumerate() {
                    let bx = bx0 + i * (bw + gap);
                    if ux >= bx && ux < bx + bw {
                        return Some(MachineUiAction::SetSmelterMode(m));
                    }
                }
            }
        }
        MachineControlKind::AssemblerRecipe { tier, .. } => {
            if uy >= ctrl_y + 2 && uy <= ctrl_y + 24 {
                let bw = 90usize;
                let gap = 7usize;
                let bx0 = x0 + 10;
                for (i, &r) in RecipeId::ALL.iter().enumerate() {
                    let bx = bx0 + i * (bw + gap);
                    if ux >= bx && ux < bx + bw {
                        return Some(MachineUiAction::SetAssemblerRecipe(r));
                    }
                }
            } else if tier == 1
                && uy >= ctrl_y + 29
                && uy <= ctrl_y + 50
                && ux >= x0 + 10
                && ux <= x0 + pw - 10
            {
                return Some(MachineUiAction::UpgradeAssemblerMk2);
            }
        }
        MachineControlKind::ResearchTree {
            backpack_modules,
            buffer_full,
            ..
        } => {
            // Rejilla 2×2 de nodos tecnológicos (`bw = 138`, `gap = 8`, `bh = 20`, `row_gap = 4`)
            let bw = 138usize;
            let gap = 8usize;
            let bh = 20usize;
            for (idx, &t) in TechId::ALL.iter().enumerate() {
                let col = idx % 2;
                let row = idx / 2;
                let bx = x0 + 10 + col * (bw + gap);
                let by = ctrl_y + row * (bh + 4);
                if ux >= bx && ux < bx + bw && uy >= by && uy <= by + bh {
                    return Some(MachineUiAction::SetResearchTech(t));
                }
            }
            if backpack_modules > 0
                && !buffer_full
                && uy >= ctrl_y + 48
                && uy <= ctrl_y + 68
                && ux >= x0 + 10
                && ux <= x0 + pw - 10
            {
                return Some(MachineUiAction::DepositResearchModules);
            }
        }
        MachineControlKind::PowerNode {
            tripped,
            is_coal_gen,
            coal_count,
            backpack_coal,
        } => {
            if tripped
                && uy >= ctrl_y + 2
                && uy <= ctrl_y + 27
                && ux >= x0 + 10
                && ux <= x0 + pw - 10
            {
                return Some(MachineUiAction::ResetPowerFuse);
            }
            if is_coal_gen
                && backpack_coal > 0
                && coal_count < autofact_core::COAL_GEN_MAX_COAL
                && uy >= ctrl_y + 33
                && uy <= ctrl_y + 56
                && ux >= x0 + 10
                && ux <= x0 + pw - 10
            {
                return Some(MachineUiAction::DepositCoal);
            }
        }
        MachineControlKind::SiloCollect { total_items } => {
            if total_items > 0
                && uy >= ctrl_y + 6
                && uy <= ctrl_y + 32
                && ux >= x0 + 10
                && ux <= x0 + pw - 10
            {
                return Some(MachineUiAction::CollectToBackpack);
            }
        }
        MachineControlKind::None => {}
    }

    // Fila inferior de acciones rápidas (`y0 + 176 .. y0 + 200`):
    // Si hay salida acumulada (`collectable_count > 0`), 4 botones (`Tomar[G]`, `Rotar`, `Clonar`, `Demoler`);
    // si no, 3 botones (`Rotar`, `Clonar`, `Demoler`).
    let act_y = y0 + 176;
    if uy >= act_y && uy <= act_y + 24 {
        let bx0 = x0 + 10;
        if data.collectable_count > 0
            && !matches!(data.control, MachineControlKind::SiloCollect { .. })
        {
            let bw = 67usize;
            let gap = 5usize;
            if ux >= bx0 && ux < bx0 + bw {
                return Some(MachineUiAction::CollectToBackpack);
            }
            if data.rotatable && ux >= bx0 + (bw + gap) && ux < bx0 + bw * 2 + gap {
                return Some(MachineUiAction::Rotate);
            }
            if ux >= bx0 + (bw + gap) * 2 && ux < bx0 + bw * 3 + gap * 2 {
                return Some(MachineUiAction::Pipette);
            }
            if data.demolishable && ux >= bx0 + (bw + gap) * 3 && ux < bx0 + bw * 4 + gap * 3 {
                return Some(MachineUiAction::Demolish);
            }
        } else {
            let bw = 90usize;
            let gap = 7usize;
            if data.rotatable && ux >= bx0 && ux < bx0 + bw {
                return Some(MachineUiAction::Rotate);
            }
            if ux >= bx0 + bw + gap && ux < bx0 + bw * 2 + gap {
                return Some(MachineUiAction::Pipette);
            }
            if data.demolishable && ux >= bx0 + (bw + gap) * 2 && ux < bx0 + bw * 3 + gap * 2 {
                return Some(MachineUiAction::Demolish);
            }
        }
    }

    None
}

#[inline]
fn hotbar_origin(width: usize, height: usize) -> (usize, usize, usize) {
    let total_w = HOTBAR_SLOTS * SLOT_W + (HOTBAR_SLOTS - 1) * SLOT_GAP;
    let x0 = width.saturating_sub(total_w) / 2;
    let y0 = height.saturating_sub(SLOT_H + HOTBAR_BOTTOM_PAD);
    (x0, y0, total_w)
}

/// Comprueba si el punto `(mx, my)` cae sobre la barra de herramientas inferior
/// y devuelve la acción correspondiente (compartido por ratón de escritorio y toque web).
pub fn hotbar_action_at(mx: f32, my: f32, width: usize, height: usize) -> Option<HotbarAction> {
    if mx < 0.0 || my < 0.0 {
        return None;
    }
    let ux = mx as usize;
    let uy = my as usize;
    let (x0, y0, total_w) = hotbar_origin(width, height);
    // Pequeño margen envolvente para absorber clics en los huecos entre botones
    if ux < x0.saturating_sub(4)
        || ux > x0 + total_w + 4
        || uy < y0.saturating_sub(4)
        || uy > y0 + SLOT_H + 4
    {
        return None;
    }
    for idx in 0..HOTBAR_SLOTS {
        let sx = x0 + idx * (SLOT_W + SLOT_GAP);
        if ux >= sx && ux < sx + SLOT_W && uy >= y0 && uy < y0 + SLOT_H {
            return Some(slot_action(idx));
        }
    }
    None
}

/// Indica si `(mx, my)` está dentro del rectángulo general de la barra inferior
/// (para evitar colocar bloques por error en los `5px` entre casillas).
pub fn is_over_hotbar(mx: f32, my: f32, width: usize, height: usize) -> bool {
    if mx < 0.0 || my < 0.0 {
        return false;
    }
    let ux = mx as usize;
    let uy = my as usize;
    let (x0, y0, total_w) = hotbar_origin(width, height);
    ux >= x0.saturating_sub(6)
        && ux <= x0 + total_w + 6
        && uy >= y0.saturating_sub(6)
        && uy <= y0 + SLOT_H + 6
}

fn slot_action(idx: usize) -> HotbarAction {
    match idx {
        0 => HotbarAction::SelectTool(Tool::Inspect),
        1 => HotbarAction::SelectTool(Tool::Build(BuildKind::Belt)),
        2 => HotbarAction::SelectTool(Tool::Build(BuildKind::Underground)),
        3 => HotbarAction::SelectTool(Tool::Build(BuildKind::Inserter)),
        4 => HotbarAction::SelectTool(Tool::Build(BuildKind::Splitter)),
        5 => HotbarAction::SelectTool(Tool::Build(BuildKind::Miner)),
        6 => HotbarAction::SelectTool(Tool::Build(BuildKind::Smelter)),
        7 => HotbarAction::SelectTool(Tool::Build(BuildKind::Assembler)),
        8 => HotbarAction::SelectTool(Tool::Build(BuildKind::Silo)),
        9 => HotbarAction::SelectTool(Tool::Build(BuildKind::Lab)),
        10 => HotbarAction::SelectTool(Tool::Build(BuildKind::PowerPole)),
        11 => HotbarAction::SelectTool(Tool::Build(BuildKind::CoalGenerator)),
        12 => HotbarAction::SelectTool(Tool::Slab),
        13 => HotbarAction::SelectTool(Tool::Demolish),
        14 => HotbarAction::Rotate,
        _ => HotbarAction::ToggleMode,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HudMode {
    Minimal,
    Maximal,
    Immersive,
}

impl HudMode {
    pub fn next(self) -> Self {
        match self {
            HudMode::Maximal => HudMode::Immersive,
            HudMode::Immersive => HudMode::Minimal,
            HudMode::Minimal => HudMode::Maximal,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            HudMode::Minimal => "Mínimo",
            HudMode::Immersive => "Inmersivo",
            HudMode::Maximal => "Máximo",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HudConfig {
    pub mode: HudMode,
    pub show_fps: bool,
    pub show_controls: bool,
    pub show_stats: bool,
    pub scale: u32,
}

impl HudConfig {
    pub fn minimal() -> Self {
        HudConfig {
            mode: HudMode::Minimal,
            show_fps: true,
            show_controls: false,
            show_stats: true,
            scale: 1,
        }
    }

    pub fn maximal() -> Self {
        HudConfig {
            mode: HudMode::Maximal,
            show_fps: true,
            show_controls: true,
            show_stats: true,
            scale: 1,
        }
    }

    pub fn immersive() -> Self {
        HudConfig {
            mode: HudMode::Immersive,
            show_fps: false,
            show_controls: false,
            show_stats: true,
            scale: 1,
        }
    }

    pub fn from_preset(name: &str) -> Self {
        match name.to_ascii_lowercase().as_str() {
            "minimal" => Self::minimal(),
            "immersive" => Self::immersive(),
            _ => Self::maximal(),
        }
    }

    pub fn cycle(&mut self) {
        *self = match self.mode.next() {
            HudMode::Minimal => Self::minimal(),
            HudMode::Immersive => Self::immersive(),
            HudMode::Maximal => Self::maximal(),
        };
    }
}

/// Datos en tiempo real que el HUD consume desde la sesión.
pub struct HudStats {
    pub fps: f32,
    pub entities: usize,
    pub plates_in_silos: u32,
    pub copper_in_silos: u32,
    pub circuits_in_silos: u32,
    pub coal_in_silos: u32,
    pub plates_per_min: f32,
    pub ore_in_silos: u32,
    pub bag_plates: u32,
    pub bag_copper: u32,
    pub bag_circuits: u32,
    pub bag_coal: u32,
    pub avail_plates: u32,
    pub avail_copper: u32,
    pub logistic_net: bool,
    pub lab_unlocked: bool,
    pub planet_seed: u64,
    pub explored_chunks: u32,
    pub on_slab: bool,
    pub power_line: String,
    pub power_tripped: bool,
    pub research_line: String,
    pub goal_reached: bool,
    pub tool: Tool,
    pub build_dir: Dir,
    pub build_mode: BuildMode,
    pub zoom: f32,
    pub hover_info: String,
    pub paused: bool,
    pub solar_label: String,
    pub status: String,
}

/// Dibuja el HUD superior, la barra interactiva de construcción y los avisos sobre el framebuffer.
pub fn draw_hud(
    buf: &mut [u32],
    width: usize,
    height: usize,
    cfg: &HudConfig,
    stats: &HudStats,
    sprites: &Sprites,
) {
    let scale = cfg.scale.max(1) as usize;
    let char_step = 9 * scale;
    let line_h = 13 * scale;
    let margin = 10usize;

    let goal_pct = ((stats.plates_per_min / PHASE1_GOAL_PLATES_PER_MIN) * 100.0)
        .round()
        .clamp(0.0, 999.0) as u32;

    if cfg.mode == HudMode::Minimal {
        let pause_tag = if stats.paused { " [PAUSA]" } else { "" };
        let goal_tag = if stats.goal_reached { " ★" } else { "" };
        let text = format!(
            "AUTOFACT | Placas: {} ({:.0}/{:.0} min{}) | {:.0} FPS{}",
            stats.plates_in_silos,
            stats.plates_per_min,
            PHASE1_GOAL_PLATES_PER_MIN,
            goal_tag,
            stats.fps,
            pause_tag
        );
        let pad_x = 10usize;
        let pad_y = 6usize;
        let pw = text.chars().count() * char_step + pad_x * 2;
        let ph = 8 * scale + pad_y * 2;
        draw_panel(
            buf, width, height, margin, margin, pw, ph, 0x12161D, 0xDC, 0xE07D24,
        );
        draw_text(
            buf,
            width,
            height,
            scale,
            margin + pad_x,
            margin + pad_y,
            &text,
            0xFFEAF4FC,
        );
    } else {
        let mut telemetry: Vec<(String, u32)> = Vec::new();
        let state_txt = if stats.paused { "PAUSADO" } else { "20 TPS" };
        let header = format!(
            "AUTOFACT  ·  {}  ·  {}  ·  {}",
            stats.build_mode.label_es(),
            stats.solar_label,
            state_txt
        );

        if cfg.show_fps {
            telemetry.push((
                format!(
                    "Planeta     : Semilla {:06X} · {} chunks · {:.0} FPS · {} ent{}",
                    (stats.planet_seed & 0xFF_FFFF),
                    stats.explored_chunks,
                    stats.fps,
                    stats.entities,
                    if stats.on_slab { " · Losa +35%" } else { "" }
                ),
                0xFFB8C7D9,
            ));
        }
        if cfg.show_stats {
            telemetry.push((
                format!(
                    "Mochila [G] : {} Fe · {} Cu · {} Mod · {} Carb{}",
                    stats.bag_plates,
                    stats.bag_copper,
                    stats.bag_circuits,
                    stats.bag_coal,
                    if stats.logistic_net { " (Red)" } else { "" }
                ),
                0xFFFFD478,
            ));
            telemetry.push((
                format!(
                    "Silos       : {} Fe ({:.1}/m) · {} Cu · {} Mod · {} Carb",
                    stats.plates_in_silos,
                    stats.plates_per_min,
                    stats.copper_in_silos,
                    stats.circuits_in_silos,
                    stats.coal_in_silos
                ),
                0xFF7CEEFF,
            ));
            telemetry.push((
                format!("Red Elec    : {}", stats.power_line),
                if stats.power_tripped {
                    0xFFFF5E6C
                } else {
                    0xFF64F2FF
                },
            ));
            telemetry.push((format!("Tech [T]    : {}", stats.research_line), 0xFF6EF5D2));

            let goal_line = if stats.goal_reached {
                format!(
                    "Meta Fase 1 : {:.0}/min lograda ✓  (actual {:.1}/min ★)",
                    PHASE1_GOAL_PLATES_PER_MIN, stats.plates_per_min
                )
            } else {
                format!(
                    "Meta Fase 1 : {:.1} / {:.0} placas/min  ({}%)",
                    stats.plates_per_min,
                    PHASE1_GOAL_PLATES_PER_MIN,
                    goal_pct.min(100)
                )
            };
            let goal_col = if stats.goal_reached {
                0xFF4AF5A3
            } else {
                0xFFF5C85B
            };
            telemetry.push((goal_line, goal_col));

            telemetry.push((
                format!("Inspector   : Celda {}", stats.hover_info),
                0xFFD4E0EC,
            ));
        }

        let mut controls: Vec<String> = Vec::new();
        if cfg.show_controls {
            controls.push(
                "1-9 : maquinas | 0 : Poste 3D | V : Gen Carbon | B : Losa (+35%)".to_string(),
            );
            controls.push(
                "E : rearmar disyuntor | G : recoger Mochila | F : filtro | R : rotar".to_string(),
            );
            controls.push(
                "WASD: explorar planeta | N : nueva semilla | M : costos | X : demoler".to_string(),
            );
            controls.push(
                "H : modo HUD | L : sol | Tab : flujo | Espacio : pausa | F5/F9 : mapa".to_string(),
            );
        }

        let mut max_chars = header.chars().count();
        for (l, _) in &telemetry {
            max_chars = max_chars.max(l.chars().count());
        }
        for l in &controls {
            max_chars = max_chars.max(l.chars().count());
        }

        let pad_x = 12usize;
        let pad_y = 8usize;
        let bar_space = if cfg.show_stats { 8 * scale } else { 0 };
        let sep_space = if !controls.is_empty() { 8 * scale } else { 0 };
        let total_rows = 1 + telemetry.len() + controls.len();
        let panel_w = max_chars * char_step + pad_x * 2;
        let panel_h = total_rows * line_h + bar_space + sep_space + pad_y * 2;

        let bg_alpha = if cfg.mode == HudMode::Immersive {
            0x94
        } else {
            0xD8
        };
        let border_col = if stats.paused {
            0xF5B841
        } else if stats.goal_reached {
            0x35D98E
        } else {
            0xE07D24
        };

        draw_panel(
            buf, width, height, margin, margin, panel_w, panel_h, 0x12161D, bg_alpha, border_col,
        );

        fill_rect(
            buf,
            width,
            height,
            margin + 4,
            margin + pad_y - 1,
            3 * scale,
            9 * scale,
            border_col,
            0xFF,
        );

        let mut cy = margin + pad_y;
        draw_text(
            buf,
            width,
            height,
            scale,
            margin + pad_x + 4 * scale,
            cy,
            &header,
            0xFFFFFFFF,
        );
        cy += line_h;

        for (line, color) in &telemetry {
            draw_text(buf, width, height, scale, margin + pad_x, cy, line, *color);
            cy += line_h;
            // Barra gráfica de progreso justo debajo de la línea de Meta Fase 1
            let is_goal_row = line.starts_with("Meta Fase 1");
            if cfg.show_stats && is_goal_row {
                let bw = panel_w.saturating_sub(pad_x * 2);
                let bh = 4 * scale;
                fill_rect(
                    buf,
                    width,
                    height,
                    margin + pad_x,
                    cy + 1,
                    bw,
                    bh,
                    0x1E242D,
                    0xEE,
                );
                let ratio = (stats.plates_per_min / PHASE1_GOAL_PLATES_PER_MIN).clamp(0.0, 1.0);
                let fill_w = ((bw as f32) * ratio).round() as usize;
                if fill_w > 0 {
                    let bar_col = if stats.goal_reached {
                        0x38D98A
                    } else {
                        0xE07D24
                    };
                    fill_rect(
                        buf,
                        width,
                        height,
                        margin + pad_x,
                        cy + 1,
                        fill_w,
                        bh,
                        bar_col,
                        0xFF,
                    );
                }
                cy += bar_space;
            }
        }

        if !controls.is_empty() {
            let line_y = cy + sep_space / 2 - 1;
            fill_rect(
                buf,
                width,
                height,
                margin + pad_x,
                line_y,
                panel_w.saturating_sub(pad_x * 2),
                1,
                0x3A7CA5,
                0x90,
            );
            cy += sep_space;
            for line in &controls {
                draw_text(
                    buf,
                    width,
                    height,
                    scale,
                    margin + pad_x,
                    cy,
                    line,
                    0xFF9FB3C8,
                );
                cy += line_h;
            }
        }
    }

    // Barra inferior interactiva de construcción (compartida entre escritorio y táctil web)
    draw_hotbar(buf, width, height, cfg, stats, sprites);

    // Notificación transitoria posicionada por encima de la barra de herramientas
    if !stats.status.is_empty() {
        let pad_x = 12usize;
        let pad_y = 7usize;
        let tw = stats.status.chars().count() * char_step + pad_x * 2;
        let th = 8 * scale + pad_y * 2;
        let (_, hb_y, _) = hotbar_origin(width, height);
        let y0 = hb_y.saturating_sub(th + 8);
        draw_panel(
            buf, width, height, margin, y0, tw, th, 0x0D1821, 0xE6, 0x2CE8F5,
        );
        draw_text(
            buf,
            width,
            height,
            scale,
            margin + pad_x,
            y0 + pad_y,
            &stats.status,
            0xFF8FF2FF,
        );
    }
}

fn dir_arrow_and_short(d: Dir) -> (&'static str, &'static str) {
    match d {
        Dir::East => ("→", "ESTE"),
        Dir::South => ("↓", "SUR"),
        Dir::West => ("←", "OEST"),
        Dir::North => ("↑", "NORT"),
    }
}

fn draw_hotbar(
    buf: &mut [u32],
    width: usize,
    height: usize,
    cfg: &HudConfig,
    stats: &HudStats,
    sprites: &Sprites,
) {
    let (x0, y0, total_w) = hotbar_origin(width, height);
    let bg_alpha = if cfg.mode == HudMode::Minimal {
        0xAC
    } else {
        0xDC
    };

    // Base envolvente del dock
    draw_panel(
        buf,
        width,
        height,
        x0.saturating_sub(6),
        y0.saturating_sub(5),
        total_w + 12,
        SLOT_H + 10,
        0x090E14,
        bg_alpha,
        0x264B68,
    );

    let rot = stats.build_dir.quarter_turns_from_east();

    for idx in 0..HOTBAR_SLOTS {
        let sx = x0 + idx * (SLOT_W + SLOT_GAP);
        let sy = y0;

        let is_selected = match idx {
            0 => stats.tool == Tool::Inspect,
            1 => stats.tool == Tool::Build(BuildKind::Belt),
            2 => stats.tool == Tool::Build(BuildKind::Underground),
            3 => stats.tool == Tool::Build(BuildKind::Inserter),
            4 => stats.tool == Tool::Build(BuildKind::Splitter),
            5 => stats.tool == Tool::Build(BuildKind::Miner),
            6 => stats.tool == Tool::Build(BuildKind::Smelter),
            7 => stats.tool == Tool::Build(BuildKind::Assembler),
            8 => stats.tool == Tool::Build(BuildKind::Silo),
            9 => stats.tool == Tool::Build(BuildKind::Lab),
            10 => stats.tool == Tool::Build(BuildKind::PowerPole),
            11 => stats.tool == Tool::Build(BuildKind::CoalGenerator),
            12 => stats.tool == Tool::Slab,
            13 => stats.tool == Tool::Demolish,
            _ => false,
        };

        let (slot_bg, border) = if is_selected {
            if idx == 13 {
                (0x2B1218, 0xFF525E)
            } else {
                (0x132A3A, 0x2CE8F5)
            }
        } else if idx == 15 && stats.build_mode == BuildMode::Cost {
            (0x231D10, 0xF5B841)
        } else {
            (0x101822, 0x2A4760)
        };

        draw_panel(
            buf, width, height, sx, sy, SLOT_W, SLOT_H, slot_bg, 0xEE, border,
        );
        if is_selected {
            fill_rect(
                buf,
                width,
                height,
                sx + 1,
                sy + 1,
                SLOT_W - 2,
                2,
                border,
                0xFF,
            );
        }

        // Etiqueta de tecla en esquina sup-izq + costo en esquina sup-der
        let key_tag = match idx {
            0 => "Q",
            1 => "1",
            2 => "2",
            3 => "3",
            4 => "4",
            5 => "5",
            6 => "6",
            7 => "7",
            8 => "8",
            9 => "9",
            10 => "0",
            11 => "V",
            12 => "B",
            13 => "X",
            14 => "R",
            _ => "M",
        };
        draw_text(buf, width, height, 1, sx + 3, sy + 3, key_tag, 0xFF8CA8C4);

        // Contenido central (mini-sprite o icono vectorial) + pie de texto
        match idx {
            0 => {
                // Icono de retícula de inspección
                draw_panel(
                    buf,
                    width,
                    height,
                    sx + (SLOT_W - 18) / 2,
                    sy + 14,
                    18,
                    18,
                    0x162636,
                    0x80,
                    0x6FE7F7,
                );
                draw_centered_label(
                    buf,
                    width,
                    height,
                    sx,
                    sy + 39,
                    SLOT_W,
                    "Cursor",
                    0xFFDCE8F4,
                );
            }
            1..=11 => {
                let (kind, sp_kind) = match idx {
                    1 => (BuildKind::Belt, SpriteKind::Belt),
                    2 => (BuildKind::Underground, SpriteKind::Belt),
                    3 => (BuildKind::Inserter, SpriteKind::Splitter),
                    4 => (BuildKind::Splitter, SpriteKind::Splitter),
                    5 => (BuildKind::Miner, SpriteKind::Miner),
                    6 => (BuildKind::Smelter, SpriteKind::Smelter),
                    7 => (BuildKind::Assembler, SpriteKind::Smelter),
                    8 => (BuildKind::Silo, SpriteKind::Silo),
                    9 => (BuildKind::Lab, SpriteKind::Smelter),
                    10 => (BuildKind::PowerPole, SpriteKind::Silo),
                    _ => (BuildKind::CoalGenerator, SpriteKind::Smelter),
                };
                let ix = sx + (SLOT_W - 24) / 2;
                let iy = sy + 12;
                if idx == 2 {
                    // Icono técnico de Cinta Subterránea: tramo de cinta entrando bajo capota blindada con franja de peligro
                    fill_rect(buf, width, height, ix, iy + 6, 12, 12, 0x353E4A, 0xF0);
                    fill_rect(buf, width, height, ix + 2, iy + 10, 10, 4, 0x7A8799, 0xF5);
                    draw_panel(
                        buf,
                        width,
                        height,
                        ix + 10,
                        iy + 3,
                        14,
                        18,
                        0x262D38,
                        0xFA,
                        0xE07D24,
                    );
                    fill_rect(buf, width, height, ix + 11, iy + 7, 5, 10, 0x0B0E13, 0xFA);
                    fill_rect(buf, width, height, ix + 16, iy + 5, 6, 3, 0xF5C84C, 0xFA);
                    fill_rect(buf, width, height, ix + 16, iy + 16, 6, 3, 0xF5C84C, 0xFA);
                } else if idx == 3 {
                    // Icono técnico de Brazo Insertador 3D: pedestal octogonal + pluma articulada + pinza doble
                    draw_panel(
                        buf,
                        width,
                        height,
                        ix + 5,
                        iy + 15,
                        14,
                        7,
                        0x2A323E,
                        0xF8,
                        0x677588,
                    );
                    fill_rect(buf, width, height, ix + 10, iy + 9, 4, 7, 0xE8AD38, 0xFA);
                    fill_rect(buf, width, height, ix + 11, iy + 6, 8, 4, 0xF5C84C, 0xFA);
                    fill_rect(buf, width, height, ix + 18, iy + 4, 4, 2, 0xDCE6F2, 0xFA);
                    fill_rect(buf, width, height, ix + 18, iy + 9, 4, 2, 0xDCE6F2, 0xFA);
                    fill_rect(buf, width, height, ix + 6, iy + 9, 4, 3, 0x566273, 0xFA);
                } else if idx == 7 {
                    // Icono técnico de Ensambladora CNC 2×2: pórtico azul petróleo + riel cromado + cabezal cobrizo + arco cian
                    draw_panel(
                        buf,
                        width,
                        height,
                        ix + 1,
                        iy + 3,
                        22,
                        18,
                        0x163846,
                        0xFA,
                        0x2CE8F5,
                    );
                    fill_rect(buf, width, height, ix + 3, iy + 6, 18, 3, 0xB8CCE0, 0xFA);
                    fill_rect(buf, width, height, ix + 9, iy + 7, 6, 6, 0xE07D38, 0xFA);
                    fill_rect(buf, width, height, ix + 11, iy + 13, 2, 3, 0x64FAFF, 0xFF);
                    fill_rect(buf, width, height, ix + 5, iy + 16, 14, 3, 0x284C5C, 0xFA);
                } else if idx == 9 {
                    // Icono técnico de Laboratorio Modular 2×2: cámara blanca octogonal + núcleo giroscópico cian brillante
                    draw_panel(
                        buf,
                        width,
                        height,
                        ix + 2,
                        iy + 3,
                        20,
                        18,
                        0x263644,
                        0xFA,
                        0xB8D4E8,
                    );
                    fill_rect(buf, width, height, ix + 4, iy + 14, 16, 5, 0xCBD8E4, 0xFA);
                    fill_rect(buf, width, height, ix + 7, iy + 6, 10, 8, 0x143848, 0xFA);
                    fill_rect(buf, width, height, ix + 10, iy + 8, 4, 4, 0x48F5FF, 0xFF);
                } else if idx == 10 {
                    // Icono técnico de Poste Eléctrico 3D: plinto + mástil de acero + cruceta con 3 aisladores cian
                    fill_rect(buf, width, height, ix + 7, iy + 18, 10, 4, 0x5A6675, 0xFA);
                    fill_rect(buf, width, height, ix + 10, iy + 5, 4, 14, 0x9CB2C8, 0xFA);
                    fill_rect(buf, width, height, ix + 4, iy + 6, 16, 3, 0xDCE8F4, 0xFA);
                    for &px in &[ix + 5, ix + 11, ix + 17] {
                        fill_rect(buf, width, height, px, iy + 3, 2, 3, 0x38F2FF, 0xFF);
                    }
                } else if idx == 11 {
                    // Icono técnico de Generador Térmico de Carbón: caldera oscura + doble chimenea + hogar naranja + aislador HV
                    draw_panel(
                        buf,
                        width,
                        height,
                        ix + 2,
                        iy + 8,
                        20,
                        13,
                        0x242C36,
                        0xFA,
                        0xE07D24,
                    );
                    fill_rect(buf, width, height, ix + 4, iy + 2, 4, 7, 0x4A5666, 0xFA);
                    fill_rect(buf, width, height, ix + 10, iy + 2, 4, 7, 0x4A5666, 0xFA);
                    fill_rect(buf, width, height, ix + 5, iy + 14, 8, 4, 0xFF7B24, 0xFF);
                    fill_rect(buf, width, height, ix + 16, iy + 5, 3, 4, 0x38F2FF, 0xFF);
                } else {
                    let sp_rot = if kind.rotatable() { rot } else { 0 };
                    blit_rect(
                        buf,
                        sprites.get(sp_kind),
                        ix as isize,
                        iy as isize,
                        24,
                        24,
                        sp_rot,
                        width,
                        height,
                    );
                }

                // Insignia de costo arriba a la derecha (evalúa Fe, Cu y requisito tecnológico!)
                let (cost_txt, cost_col) = match stats.build_mode {
                    BuildMode::Sandbox => ("∞".to_string(), 0xFF6CD4E8),
                    BuildMode::Cost => {
                        if kind == BuildKind::Lab && !stats.lab_unlocked {
                            ("TECH".to_string(), 0xFFF5C85B)
                        } else {
                            let fe_need = kind.plate_cost();
                            let cu_need = kind.copper_cost();
                            let ok = stats.avail_plates >= fe_need && stats.avail_copper >= cu_need;
                            let col = if ok { 0xFF5AF2A8 } else { 0xFFFF6873 };
                            (kind.cost_badge_es().to_string(), col)
                        }
                    }
                };
                let cw = cost_txt.chars().count() * 9;
                draw_text(
                    buf,
                    width,
                    height,
                    1,
                    sx + SLOT_W.saturating_sub(cw + 2),
                    sy + 3,
                    &cost_txt,
                    cost_col,
                );

                let short = match kind {
                    BuildKind::Belt => "Cinta",
                    BuildKind::Underground => "Subt",
                    BuildKind::Inserter => "Brazo",
                    BuildKind::Miner => "Minero",
                    BuildKind::Smelter => "Horno",
                    BuildKind::Assembler => "Ensam",
                    BuildKind::Splitter => "Split",
                    BuildKind::Silo => "Silo",
                    BuildKind::Lab => "Lab2x2",
                    BuildKind::PowerPole => "Poste",
                    BuildKind::CoalGenerator => "GenCrb",
                    BuildKind::Depot => "Estación",
                };
                draw_centered_label(buf, width, height, sx, sy + 39, SLOT_W, short, 0xFFE8F2FA);
            }
            12 => {
                // Icono técnico de Losa Industrial FICSIT: placa biselada con junta 2×2 + pernos
                let ix = sx + (SLOT_W - 22) / 2;
                let iy = sy + 13;
                draw_panel(buf, width, height, ix, iy, 22, 18, 0x26323F, 0xFA, 0x8CA2B8);
                fill_rect(buf, width, height, ix + 10, iy + 1, 2, 16, 0x161E28, 0xFA);
                fill_rect(buf, width, height, ix + 1, iy + 8, 20, 2, 0x161E28, 0xFA);
                fill_rect(buf, width, height, ix + 2, iy + 14, 18, 2, 0xE07D24, 0xFA);
                let (cost_txt, cost_col) = match stats.build_mode {
                    BuildMode::Sandbox => ("∞", 0xFF6CD4E8),
                    BuildMode::Cost => {
                        if stats.avail_plates >= autofact_core::SLAB_PLATE_COST {
                            ("1Fe", 0xFF5AF2A8)
                        } else {
                            ("1Fe", 0xFFFF6873)
                        }
                    }
                };
                let cw = cost_txt.chars().count() * 9;
                draw_text(
                    buf,
                    width,
                    height,
                    1,
                    sx + SLOT_W.saturating_sub(cw + 2),
                    sy + 3,
                    cost_txt,
                    cost_col,
                );
                draw_centered_label(buf, width, height, sx, sy + 39, SLOT_W, "Losa", 0xFFE8F2FA);
            }
            13 => {
                draw_centered_label(buf, width, height, sx, sy + 18, SLOT_W, "×", 0xFFFF6B76);
                draw_centered_label(
                    buf,
                    width,
                    height,
                    sx,
                    sy + 39,
                    SLOT_W,
                    "Borrar",
                    0xFFFFB3B9,
                );
            }
            14 => {
                let (arrow, dname) = dir_arrow_and_short(stats.build_dir);
                draw_centered_label(buf, width, height, sx, sy + 17, SLOT_W, arrow, 0xFF2CE8F5);
                draw_centered_label(buf, width, height, sx, sy + 39, SLOT_W, dname, 0xFFBDEFFF);
            }
            _ => {
                let (top_t, bot_t, col) = match stats.build_mode {
                    BuildMode::Sandbox => ("∞", "Libre", 0xFF7CEEFF),
                    BuildMode::Cost => ("★", "Costos", 0xFFF5C85B),
                };
                draw_centered_label(buf, width, height, sx, sy + 17, SLOT_W, top_t, col);
                draw_centered_label(buf, width, height, sx, sy + 39, SLOT_W, bot_t, col);
            }
        }
    }
}

fn draw_centered_label(
    buf: &mut [u32],
    w: usize,
    h: usize,
    sx: usize,
    y: usize,
    slot_w: usize,
    text: &str,
    color: u32,
) {
    let tw = text.chars().count() * 9;
    let tx = sx + slot_w.saturating_sub(tw) / 2;
    draw_text(buf, w, h, 1, tx, y, text, color);
}

#[allow(clippy::too_many_arguments)]
fn draw_panel(
    buf: &mut [u32],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    bw: usize,
    bh: usize,
    bg_color: u32,
    bg_alpha: u8,
    border_color: u32,
) {
    fill_rect(buf, w, h, x, y, bw, bh, bg_color, bg_alpha);
    if bw >= 2 && bh >= 2 {
        fill_rect(buf, w, h, x, y, bw, 1, border_color, 0xC4);
        fill_rect(buf, w, h, x, y + bh - 1, bw, 1, border_color, 0xC4);
        fill_rect(buf, w, h, x, y, 1, bh, border_color, 0xC4);
        fill_rect(buf, w, h, x + bw - 1, y, 1, bh, border_color, 0xC4);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    buf: &mut [u32],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    bw: usize,
    bh: usize,
    color: u32,
    alpha: u8,
) {
    let (x1, y1) = (x.min(w), y.min(h));
    let (x2, y2) = ((x + bw).min(w), (y + bh).min(h));
    let packed = (color & 0x00FFFFFF) | ((alpha as u32) << 24);
    for yy in y1..y2 {
        let row = yy * w;
        for xx in x1..x2 {
            let idx = row + xx;
            buf[idx] = if alpha == 255 {
                0xFF000000 | (color & 0x00FFFFFF)
            } else {
                blend(buf[idx], packed, alpha)
            };
        }
    }
}

/// Busca el glifo 8×8 soportando ASCII, español/Latin-1 y símbolos técnicos del HUD.
fn glyph_for(ch: char) -> Option<[u8; 8]> {
    match ch {
        '✓' => Some([
            0b00000000, 0b01000000, 0b01100000, 0b00110001, 0b00011011, 0b00001110, 0b00000100,
            0b00000000,
        ]),
        '→' => Some([
            0b00000000, 0b00010000, 0b00110000, 0b01111111, 0b00110000, 0b00010000, 0b00000000,
            0b00000000,
        ]),
        '←' => Some([
            0b00000000, 0b00001000, 0b00001100, 0b01111111, 0b00001100, 0b00001000, 0b00000000,
            0b00000000,
        ]),
        '↑' => Some([
            0b00001000, 0b00011100, 0b00111110, 0b00001000, 0b00001000, 0b00001000, 0b00001000,
            0b00000000,
        ]),
        '↓' => Some([
            0b00001000, 0b00001000, 0b00001000, 0b00001000, 0b00111110, 0b00011100, 0b00001000,
            0b00000000,
        ]),
        '—' => Some([
            0b00000000, 0b00000000, 0b00000000, 0b01111110, 0b00000000, 0b00000000, 0b00000000,
            0b00000000,
        ]),
        '∞' => Some([
            0b00000000, 0b00000000, 0b00110110, 0b01001001, 0b01001001, 0b00110110, 0b00000000,
            0b00000000,
        ]),
        '★' => Some([
            0b00001000, 0b00011100, 0b01111111, 0b00111110, 0b00011100, 0b00110110, 0b01000001,
            0b00000000,
        ]),
        _ => font8x8::BASIC_FONTS
            .get(ch)
            .or_else(|| font8x8::LATIN_FONTS.get(ch)),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    buf: &mut [u32],
    w: usize,
    h: usize,
    scale: usize,
    x: usize,
    y: usize,
    text: &str,
    color: u32,
) {
    let mut cx = x;
    let step = 9 * scale;
    for ch in text.chars() {
        if let Some(glyph) = glyph_for(ch) {
            for (row, &bits) in glyph.iter().enumerate() {
                if bits == 0 {
                    continue;
                }
                for col in 0..8 {
                    if (bits >> col) & 1 == 1 {
                        let spx = cx + col * scale + scale;
                        let spy = y + row * scale + scale;
                        if spx < w && spy < h {
                            let sidx = spy * w + spx;
                            buf[sidx] = blend(buf[sidx], 0x000000, 150);
                        }
                        for sy in 0..scale {
                            for sx in 0..scale {
                                let px = cx + col * scale + sx;
                                let py = y + row * scale + sy;
                                if px < w && py < h {
                                    buf[py * w + px] = color;
                                }
                            }
                        }
                    }
                }
            }
        }
        cx += step;
    }
}

#[inline]
fn blend(bg: u32, fg: u32, a: u8) -> u32 {
    let alpha = a as u32;
    let inv = 255 - alpha;
    let bg_a = (bg >> 24) & 0xFF;
    let out_a = alpha + (bg_a * inv + 127) / 255;
    if out_a == 0 {
        return 0;
    }
    let w_bg = (bg_a * inv + 127) / 255;
    let r = (((bg >> 16) & 0xFF) * w_bg + ((fg >> 16) & 0xFF) * alpha) / out_a;
    let g = (((bg >> 8) & 0xFF) * w_bg + ((fg >> 8) & 0xFF) * alpha) / out_a;
    let b = ((bg & 0xFF) * w_bg + (fg & 0xFF) * alpha) / out_a;
    (out_a.min(255) << 24) | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
}

/// Dibuja un minimapa táctico estilo Factorio en la esquina superior derecha para el ejecutable Desktop.
#[allow(clippy::too_many_arguments)]
pub fn draw_minimap_overlay(
    buf: &mut [u32],
    width: usize,
    height: usize,
    cells: &[u8],
    mw: usize,
    mh: usize,
    player_col: f32,
    player_row: f32,
    cam_col: f32,
    cam_row: f32,
) {
    if width < 480 || height < 320 || cells.len() < mw * mh {
        return;
    }
    let scale = if mw > 48 {
        if width >= 1200 {
            2usize
        } else {
            1usize
        }
    } else if width >= 1200 {
        4usize
    } else {
        3usize
    };
    let map_w = mw * scale;
    let map_h = mh * scale;
    let pad = 6usize;
    let header_h = 14usize;
    let box_w = map_w + pad * 2;
    let box_h = map_h + pad * 2 + header_h;
    let x0 = width.saturating_sub(box_w + 12);
    let y0 = 10usize;

    draw_panel(
        buf, width, height, x0, y0, box_w, box_h, 0x10141B, 0xE2, 0xE07D24,
    );
    draw_centered_label(
        buf,
        width,
        height,
        x0,
        y0 + 4,
        box_w,
        "RADAR PLANETA",
        0xFFE4ECF4,
    );

    let mx0 = x0 + pad;
    let my0 = y0 + header_h + 2;
    for r in 0..mh {
        for c in 0..mw {
            let rgb = match cells[r * mw + c] {
                0 => 0x090C11, // Niebla no explorada
                1 => 0x1E2631, // Estepa Basáltica
                2 => 0x3A4758, // Losa Industrial FICSIT
                3 => 0x4A535E,
                4 => 0x6A8EAE, // Cinta
                5 => 0xD8A85A, // Veta de Hierro
                6 => 0x35C978,
                7 => 0xD94B42,
                8 => 0xF08B2E,  // Fundición
                9 => 0x8F6B38,  // Minero
                10 => 0xC89B3C, // Splitter
                11 => 0x4B9CD3, // Silo
                12 => 0xD6DAE0, // Laboratorio 2×2
                13 => 0xE07D24, // Cinta Subterránea
                14 => 0xF5D042, // Brazo Insertador 3D
                15 => 0x2AB87E, // Veta de Malaquita / Cobre
                16 => 0x22B8CF, // Ensambladora CNC
                17 => 0x2B221B, // Meseta Ocre
                18 => 0x141822, // Cuenca Carbonífera
                19 => 0x8CA2BE, // Veta de Carbón Antracita
                20 => 0x38F2FF, // Baliza Orbital EV-07
                21 => 0x3DF2FF, // Poste Eléctrico 3D
                22 => 0xFF7328, // Generador Térmico 2x2
                23 => 0xFFD24C, // Resto Orbital (piezas listas)
                24 => 0x1E8F78, // Bosque Xeno-Bioluminiscente
                25 => 0x9C8468, // Peñasco Polimetálico
                26 => 0x3DE4DE, // Estación de Camiones
                27 => 0xFFE37A, // Camión
                _ => 0x161B22,
            };
            fill_rect(
                buf,
                width,
                height,
                mx0 + c * scale,
                my0 + r * scale,
                scale,
                scale,
                rgb,
                0xFF,
            );
        }
    }

    // Retícula de cámara
    let ccx = (mx0 as f32 + cam_col * scale as f32).round() as isize;
    let ccy = (my0 as f32 + cam_row * scale as f32).round() as isize;
    let rw = (5 * scale) as isize;
    let rh = (3 * scale) as isize;
    for dx in -rw..=rw {
        for &dy in &[-rh, rh] {
            let px = ccx + dx;
            let py = ccy + dy;
            if px >= mx0 as isize
                && px < (mx0 + map_w) as isize
                && py >= my0 as isize
                && py < (my0 + map_h) as isize
            {
                buf[py as usize * width + px as usize] = 0xAAFFFFFF;
            }
        }
    }

    // Marcador del ingeniero
    let px = (mx0 as f32 + player_col * scale as f32).round() as isize;
    let py = (my0 as f32 + player_row * scale as f32).round() as isize;
    if px >= mx0 as isize + 1
        && px + 1 < (mx0 + map_w) as isize
        && py >= my0 as isize + 1
        && py + 1 < (my0 + map_h) as isize
    {
        fill_rect(
            buf,
            width,
            height,
            (px - 1) as usize,
            (py - 1) as usize,
            3,
            3,
            0xFFF275,
            0xFF,
        );
    }
}

/// Dibuja el Panel Interactivo de Maquinaria (abierto con Clic Izquierdo) sobre el HUD de escritorio/CPU.
pub fn draw_machine_ui(buf: &mut [u32], width: usize, height: usize, data: &MachineUiData) {
    let Some((x0, y0, pw, ph)) = machine_ui_rect(width, height) else {
        return;
    };

    draw_panel(buf, width, height, x0, y0, pw, ph, 0x0F151D, 0xEA, 0xE07D24);
    fill_rect(
        buf,
        width,
        height,
        x0 + 1,
        y0 + 1,
        pw - 2,
        3,
        0xE07D24,
        0xFF,
    );

    // Cabecera + botón cerrar [×]
    draw_text(
        buf,
        width,
        height,
        1,
        x0 + 10,
        y0 + 9,
        &data.title,
        0xFFFFFFFF,
    );
    draw_panel(
        buf,
        width,
        height,
        x0 + pw - 26,
        y0 + 5,
        20,
        17,
        0x22161B,
        0xEE,
        0xFF6B76,
    );
    draw_text(buf, width, height, 1, x0 + pw - 20, y0 + 9, "×", 0xFFFF8F98);

    // Subtítulo de coordenadas y pastilla de estado
    draw_text(
        buf,
        width,
        height,
        1,
        x0 + 10,
        y0 + 25,
        &data.coords,
        0xFF9FB3C8,
    );
    let badge_w = data.state_badge.chars().count() * 9 + 8;
    let bx = x0 + pw.saturating_sub(badge_w + 10);
    draw_panel(
        buf,
        width,
        height,
        bx,
        y0 + 23,
        badge_w,
        13,
        0x16222E,
        0xEE,
        data.state_col & 0x00FFFFFF,
    );
    draw_text(
        buf,
        width,
        height,
        1,
        bx + 4,
        y0 + 25,
        &data.state_badge,
        0xFF000000 | (data.state_col & 0x00FFFFFF),
    );

    // Barra de progreso de ciclo en vivo
    let bar_w = pw - 20;
    fill_rect(
        buf,
        width,
        height,
        x0 + 10,
        y0 + 42,
        bar_w,
        7,
        0x1D2632,
        0xF0,
    );
    let fill_w = ((bar_w as f32) * data.progress.clamp(0.0, 1.0)).round() as usize;
    if fill_w > 0 {
        fill_rect(
            buf,
            width,
            height,
            x0 + 10,
            y0 + 42,
            fill_w,
            7,
            data.state_col & 0x00FFFFFF,
            0xFF,
        );
    }

    // Telemetría en dos líneas claras
    draw_text(
        buf,
        width,
        height,
        1,
        x0 + 10,
        y0 + 55,
        &data.detail_a,
        0xFFDCE8F4,
    );
    draw_text(
        buf,
        width,
        height,
        1,
        x0 + 10,
        y0 + 70,
        &data.detail_b,
        0xFF8CE2FF,
    );

    // Sección interactiva central (Filtro 4×2, Receta Ensambladora, Modo Fundición, Boca Subt o Silo->Mochila)
    let ctrl_y = y0 + 102;
    match data.control {
        MachineControlKind::ItemFilter { current, label } => {
            draw_text(buf, width, height, 1, x0 + 10, y0 + 87, label, 0xFFF5C85B);
            let bw = 90usize;
            let gap = 7usize;
            let bh = 18usize;
            for (idx, &(flt, txt, accent)) in FILTER_PILLS.iter().enumerate() {
                let col_idx = idx % 3;
                let row_idx = idx / 3;
                let sx = x0 + 10 + col_idx * (bw + gap);
                let sy = ctrl_y + row_idx * (bh + 3);
                let sel = current == flt;
                let bg = if sel { 0x1A2E3D } else { 0x121B24 };
                let brd = if sel { accent } else { 0x2E475E };
                draw_panel(buf, width, height, sx, sy, bw, bh, bg, 0xF2, brd);
                if sel {
                    fill_rect(buf, width, height, sx + 1, sy + 1, bw - 2, 2, accent, 0xFF);
                }
                let col = if sel { 0xFFFFFFFF } else { 0xFFAABECF };
                draw_centered_label(buf, width, height, sx, sy + 5, bw, txt, col);
            }
        }
        MachineControlKind::UndergroundMode { is_exit } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 89,
                "MODO DE BOCA SUBTERRANEA [F]:",
                0xFFF5C85B,
            );
            let bw = 138usize;
            let gap = 8usize;
            let modes = [(false, "↓ Entrada", 0xE69B38), (true, "↑ Salida", 0x35F29B)];
            for (i, &(ex, txt, accent)) in modes.iter().enumerate() {
                let sx = x0 + 10 + i * (bw + gap);
                let sel = is_exit == ex;
                let bg = if sel { 0x1A2E3D } else { 0x121B24 };
                let brd = if sel { accent } else { 0x2E475E };
                draw_panel(buf, width, height, sx, ctrl_y + 6, bw, 26, bg, 0xF2, brd);
                let col = if sel { 0xFFFFFFFF } else { 0xFFAABECF };
                draw_centered_label(buf, width, height, sx, ctrl_y + 15, bw, txt, col);
            }
        }
        MachineControlKind::SmelterMode { current } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 89,
                "MODO METALURGICO [F / Clic Izq]:",
                0xFFF5C85B,
            );
            let bw = 90usize;
            let gap = 7usize;
            let opts = [
                (SmelterMode::Auto, "Auto Fe/Cu", 0x2CE8F5),
                (SmelterMode::Iron, "Solo Fe", 0x58B8FF),
                (SmelterMode::Copper, "Solo Cu", 0xF57B38),
            ];
            for (i, &(m, txt, accent)) in opts.iter().enumerate() {
                let sx = x0 + 10 + i * (bw + gap);
                let sel = current == m;
                let bg = if sel { 0x1A2E3D } else { 0x121B24 };
                let brd = if sel { accent } else { 0x2E475E };
                draw_panel(buf, width, height, sx, ctrl_y + 6, bw, 26, bg, 0xF2, brd);
                if sel {
                    fill_rect(
                        buf,
                        width,
                        height,
                        sx + 1,
                        ctrl_y + 7,
                        bw - 2,
                        2,
                        accent,
                        0xFF,
                    );
                }
                let col = if sel { 0xFFFFFFFF } else { 0xFFAABECF };
                draw_centered_label(buf, width, height, sx, ctrl_y + 15, bw, txt, col);
            }
        }
        MachineControlKind::AssemblerRecipe {
            current,
            tier,
            mk2_unlocked,
        } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 88,
                "RECETA CNC [F / Clic Izq]:",
                0xFFF5C85B,
            );
            let bw = 90usize;
            let gap = 7usize;
            let opts = [
                (RecipeId::CopperWire, "Bobina Cu", 0xFF9F43),
                (RecipeId::IronGear, "Engranaje", 0x7CEEFF),
                (RecipeId::TelemetryModule, "Modulo Mk1", 0x35F29B),
            ];
            for (i, &(r, txt, accent)) in opts.iter().enumerate() {
                let sx = x0 + 10 + i * (bw + gap);
                let sel = current == r;
                let bg = if sel { 0x1A2E3D } else { 0x121B24 };
                let brd = if sel { accent } else { 0x2E475E };
                draw_panel(buf, width, height, sx, ctrl_y + 2, bw, 22, bg, 0xF2, brd);
                if sel {
                    fill_rect(
                        buf,
                        width,
                        height,
                        sx + 1,
                        ctrl_y + 3,
                        bw - 2,
                        2,
                        accent,
                        0xFF,
                    );
                }
                let col = if sel { 0xFFFFFFFF } else { 0xFFAABECF };
                draw_centered_label(buf, width, height, sx, ctrl_y + 9, bw, txt, col);
            }
            if tier == 1 {
                let brd = if mk2_unlocked { 0x2CE8F5 } else { 0x5B6978 };
                let bg = if mk2_unlocked { 0x122938 } else { 0x121820 };
                let col = if mk2_unlocked { 0xFF9BF4FF } else { 0xFF8193A6 };
                let lbl = if mk2_unlocked {
                    "Ampliar a Mk.2 (3x3 · 1.5x)"
                } else {
                    "Mk.2 bloqueado (Tech [T])"
                };
                draw_panel(
                    buf,
                    width,
                    height,
                    x0 + 10,
                    ctrl_y + 29,
                    pw - 20,
                    21,
                    bg,
                    0xF4,
                    brd,
                );
                draw_centered_label(buf, width, height, x0 + 10, ctrl_y + 36, pw - 20, lbl, col);
            }
        }
        MachineControlKind::ResearchTree {
            unlocked_mask,
            active_tech,
            progress,
            backpack_modules,
            buffer_full,
        } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 87,
                "ARBOL TECNOLOGICO [T / Clic Izq]:",
                0xFFF5C85B,
            );
            let bw = 138usize;
            let gap = 8usize;
            let bh = 20usize;
            for (idx, &t) in TechId::ALL.iter().enumerate() {
                let col_idx = idx % 2;
                let row_idx = idx / 2;
                let sx = x0 + 10 + col_idx * (bw + gap);
                let sy = ctrl_y + row_idx * (bh + 4);
                let def = t.def();
                let done = (unlocked_mask & t.bit()) != 0;
                let prereq_ok = def.prereq.map_or(true, |p| (unlocked_mask & p.bit()) != 0);
                let sel = active_tech == Some(t);
                let (bg, brd, col, lbl) = if done {
                    (
                        0x132B23,
                        0x35F29B,
                        0xFF8FFFD0,
                        format!("✓ {}", def.short_es),
                    )
                } else if sel {
                    (
                        0x183042,
                        0x2CE8F5,
                        0xFFFFFFFF,
                        format!("{} {}/{}", def.short_es, progress[idx], def.module_cost),
                    )
                } else if prereq_ok {
                    (
                        0x121D28,
                        0x406280,
                        0xFFC2D6E8,
                        format!("{} {}/{}", def.short_es, progress[idx], def.module_cost),
                    )
                } else {
                    (
                        0x10151C,
                        0x25303B,
                        0xFF647587,
                        format!("× {}", def.short_es),
                    )
                };
                draw_panel(buf, width, height, sx, sy, bw, bh, bg, 0xF2, brd);
                if sel {
                    fill_rect(
                        buf,
                        width,
                        height,
                        sx + 1,
                        sy + 1,
                        bw - 2,
                        2,
                        0x2CE8F5,
                        0xFF,
                    );
                }
                draw_centered_label(buf, width, height, sx, sy + 6, bw, &lbl, col);
            }
            let can_dep = backpack_modules > 0 && !buffer_full;
            let brd = if can_dep { 0x35F29B } else { 0x2B3A4A };
            let bg = if can_dep { 0x142A24 } else { 0x111820 };
            let col = if can_dep { 0xFF8FFFD0 } else { 0xFF6B7F94 };
            let dep_lbl = if can_dep {
                format!("Cargar Modulo de Mochila ({})", backpack_modules)
            } else if buffer_full {
                "Camara llena (8/8 Modulos)".to_string()
            } else {
                "Conecta cinta o recoge Mod [G]".to_string()
            };
            draw_panel(
                buf,
                width,
                height,
                x0 + 10,
                ctrl_y + 48,
                pw - 20,
                20,
                bg,
                0xF4,
                brd,
            );
            draw_centered_label(
                buf,
                width,
                height,
                x0 + 10,
                ctrl_y + 54,
                pw - 20,
                &dep_lbl,
                col,
            );
        }
        MachineControlKind::PowerNode {
            tripped,
            is_coal_gen,
            coal_count,
            backpack_coal,
        } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 87,
                "DISYUNTOR DE RED ELECTRICA [E]:",
                0xFFF5C85B,
            );
            let (f_bg, f_brd, f_col, f_lbl) = if tripped {
                (
                    0x2D1318,
                    0xFF525E,
                    0xFFFFB0B8,
                    "REARMAR DISYUNTOR / FUSIBLE [E]",
                )
            } else {
                (
                    0x122622,
                    0x35F29B,
                    0xFF8FFFD0,
                    "Disyuntor Estable · Red En Linea",
                )
            };
            draw_panel(
                buf,
                width,
                height,
                x0 + 10,
                ctrl_y + 2,
                pw - 20,
                25,
                f_bg,
                0xF4,
                f_brd,
            );
            draw_centered_label(
                buf,
                width,
                height,
                x0 + 10,
                ctrl_y + 10,
                pw - 20,
                f_lbl,
                f_col,
            );

            if is_coal_gen {
                let can_feed = backpack_coal > 0 && coal_count < autofact_core::COAL_GEN_MAX_COAL;
                let (c_bg, c_brd, c_col, c_lbl) = if can_feed {
                    (
                        0x261B12,
                        0xFF9F43,
                        0xFFFFDCA8,
                        format!("Cargar Carbon de Mochila ({} disp)", backpack_coal),
                    )
                } else if coal_count >= autofact_core::COAL_GEN_MAX_COAL {
                    (
                        0x141D26,
                        0x3A5268,
                        0xFF90A6BC,
                        format!(
                            "Tolva llena ({}/{})",
                            coal_count,
                            autofact_core::COAL_GEN_MAX_COAL
                        ),
                    )
                } else {
                    (
                        0x121820,
                        0x2B3A4A,
                        0xFF6B7F94,
                        "Conecta brazo con Carbon o recoge [G]".to_string(),
                    )
                };
                draw_panel(
                    buf,
                    width,
                    height,
                    x0 + 10,
                    ctrl_y + 33,
                    pw - 20,
                    23,
                    c_bg,
                    0xF4,
                    c_brd,
                );
                draw_centered_label(
                    buf,
                    width,
                    height,
                    x0 + 10,
                    ctrl_y + 40,
                    pw - 20,
                    &c_lbl,
                    c_col,
                );
            }
        }
        MachineControlKind::SiloCollect { total_items } => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 89,
                "LOGISTICA DE CAMPO -> MOCHILA:",
                0xFFF5C85B,
            );
            let enabled = total_items > 0;
            let brd = if enabled { 0x35F29B } else { 0x2B3A4A };
            let bg = if enabled { 0x142A24 } else { 0x111820 };
            let col = if enabled { 0xFF8FFFD0 } else { 0xFF6B7F94 };
            draw_panel(
                buf,
                width,
                height,
                x0 + 10,
                ctrl_y + 6,
                pw - 20,
                26,
                bg,
                0xF4,
                brd,
            );
            let lbl = if enabled {
                format!("Tomar todo a Mochila [G] ({})", total_items)
            } else {
                "Silo vacio (esperando entregas)".to_string()
            };
            draw_centered_label(buf, width, height, x0 + 10, ctrl_y + 15, pw - 20, &lbl, col);
        }
        MachineControlKind::None => {
            draw_text(
                buf,
                width,
                height,
                1,
                x0 + 10,
                y0 + 108,
                "Clic Izq en botones para operar:",
                0xFF7E96AE,
            );
        }
    }

    // Fila inferior de acciones rápidas
    let act_y = y0 + 176;
    if data.collectable_count > 0 && !matches!(data.control, MachineControlKind::SiloCollect { .. })
    {
        let bw = 67usize;
        let gap = 5usize;
        let btns = [
            ("Tomar[G]", true, 0x35F29B),
            ("Rotar[R]", data.rotatable, 0x2CE8F5),
            ("Clon [Q]", true, 0xF5C85B),
            ("Demoler", data.demolishable, 0xFF6B76),
        ];
        for (i, &(txt, enabled, accent)) in btns.iter().enumerate() {
            let sx = x0 + 10 + i * (bw + gap);
            let brd = if enabled { accent } else { 0x222D38 };
            let col = if enabled { 0xFFEAF4FC } else { 0xFF556575 };
            draw_panel(buf, width, height, sx, act_y, bw, 24, 0x141F2B, 0xF0, brd);
            draw_centered_label(buf, width, height, sx, act_y + 8, bw, txt, col);
        }
    } else {
        let bw = 90usize;
        let gap = 7usize;
        let btns = [
            ("Rotar [R]", data.rotatable, 0x2CE8F5),
            ("Clonar [Q]", true, 0xF5C85B),
            ("Demoler", data.demolishable, 0xFF6B76),
        ];
        for (i, &(txt, enabled, accent)) in btns.iter().enumerate() {
            let sx = x0 + 10 + i * (bw + gap);
            let brd = if enabled { accent } else { 0x222D38 };
            let col = if enabled { 0xFFEAF4FC } else { 0xFF556575 };
            draw_panel(buf, width, height, sx, act_y, bw, 24, 0x141F2B, 0xF0, brd);
            draw_centered_label(buf, width, height, sx, act_y + 8, bw, txt, col);
        }
    }
}
