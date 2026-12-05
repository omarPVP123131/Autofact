//! Componentes del juego (puros datos, sin lógica acoplada al render).

use crate::grid::Dir;
use crate::recipes::RecipeId;
use crate::tech::TechId;

/// Tipos de ítem físicos que circulan por cintas, brazos, hornos, ensambladoras, silos y mochila.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemType {
    /// Mena de Hierro (Magnetita/Hematita)
    Ore,
    /// Placa de Hierro refinada
    Plate,
    /// Mena de Cobre (Malaquita/Cobre nativo)
    CopperOre,
    /// Placa de Cobre refinada
    CopperPlate,
    /// Bobina de Cable de Cobre
    CopperWire,
    /// Engranaje Mecánico de Hierro
    IronGear,
    /// Módulo de Telemetría / Circuito de Control Mk.1
    Circuit,
    /// Carbón Mineral (Antracita energética para Fase 3B)
    Coal,
    /// Xeno-Madera / Biomasa leñosa alienígena (combustible temprano y postes)
    Wood,
}

impl ItemType {
    pub const COUNT: usize = 9;

    pub const ALL: [ItemType; Self::COUNT] = [
        ItemType::Ore,
        ItemType::Plate,
        ItemType::CopperOre,
        ItemType::CopperPlate,
        ItemType::CopperWire,
        ItemType::IronGear,
        ItemType::Circuit,
        ItemType::Coal,
        ItemType::Wood,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            ItemType::Ore => 0,
            ItemType::Plate => 1,
            ItemType::CopperOre => 2,
            ItemType::CopperPlate => 3,
            ItemType::CopperWire => 4,
            ItemType::IronGear => 5,
            ItemType::Circuit => 6,
            ItemType::Coal => 7,
            ItemType::Wood => 8,
        }
    }

    #[inline]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(ItemType::Ore),
            1 => Some(ItemType::Plate),
            2 => Some(ItemType::CopperOre),
            3 => Some(ItemType::CopperPlate),
            4 => Some(ItemType::CopperWire),
            5 => Some(ItemType::IronGear),
            6 => Some(ItemType::Circuit),
            7 => Some(ItemType::Coal),
            8 => Some(ItemType::Wood),
            _ => None,
        }
    }

    #[inline]
    pub const fn code(self) -> &'static str {
        match self {
            ItemType::Ore => "ore",
            ItemType::Plate => "plate",
            ItemType::CopperOre => "cu_ore",
            ItemType::CopperPlate => "cu_plate",
            ItemType::CopperWire => "wire",
            ItemType::IronGear => "gear",
            ItemType::Circuit => "circuit",
            ItemType::Coal => "coal",
            ItemType::Wood => "wood",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "ore" | "fe_ore" => Some(ItemType::Ore),
            "plate" | "fe_plate" => Some(ItemType::Plate),
            "cu_ore" | "copper_ore" => Some(ItemType::CopperOre),
            "cu_plate" | "copper_plate" => Some(ItemType::CopperPlate),
            "wire" | "cu_wire" => Some(ItemType::CopperWire),
            "gear" | "fe_gear" => Some(ItemType::IronGear),
            "circuit" | "module" => Some(ItemType::Circuit),
            "coal" | "carbon" => Some(ItemType::Coal),
            "wood" | "biomass" | "madera" => Some(ItemType::Wood),
            _ => None,
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            ItemType::Ore => "Mena de Hierro",
            ItemType::Plate => "Placa de Hierro",
            ItemType::CopperOre => "Mena de Cobre",
            ItemType::CopperPlate => "Placa de Cobre",
            ItemType::CopperWire => "Bobina de Cobre",
            ItemType::IronGear => "Engranaje de Hierro",
            ItemType::Circuit => "Módulo Telemetría Mk.1",
            ItemType::Coal => "Carbón Mineral",
            ItemType::Wood => "Xeno-Madera",
        }
    }

    #[inline]
    pub const fn short_es(self) -> &'static str {
        match self {
            ItemType::Ore => "Mena Fe",
            ItemType::Plate => "Placa Fe",
            ItemType::CopperOre => "Mena Cu",
            ItemType::CopperPlate => "Placa Cu",
            ItemType::CopperWire => "Bobina Cu",
            ItemType::IronGear => "Engranaje",
            ItemType::Circuit => "Módulo Mk1",
            ItemType::Coal => "Carbón",
            ItemType::Wood => "Xeno-Madera",
        }
    }

    /// Si es un mineral fundible, devuelve la placa producida.
    #[inline]
    pub const fn smelted_product(self) -> Option<ItemType> {
        match self {
            ItemType::Ore => Some(ItemType::Plate),
            ItemType::CopperOre => Some(ItemType::CopperPlate),
            _ => None,
        }
    }

    /// Cicla ordenadamente una opción de filtro (`None -> Ore -> Plate -> ... -> Wood -> None`).
    #[inline]
    pub const fn cycle_filter(cur: Option<Self>) -> Option<Self> {
        match cur {
            None => Some(ItemType::Ore),
            Some(ItemType::Ore) => Some(ItemType::Plate),
            Some(ItemType::Plate) => Some(ItemType::CopperOre),
            Some(ItemType::CopperOre) => Some(ItemType::CopperPlate),
            Some(ItemType::CopperPlate) => Some(ItemType::CopperWire),
            Some(ItemType::CopperWire) => Some(ItemType::IronGear),
            Some(ItemType::IronGear) => Some(ItemType::Circuit),
            Some(ItemType::Circuit) => Some(ItemType::Coal),
            Some(ItemType::Coal) => Some(ItemType::Wood),
            Some(ItemType::Wood) => None,
        }
    }
}

/// Contenedor fijo sin asignaciones en heap para Silos y para la Mochila del Ingeniero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemBag {
    pub counts: [u32; ItemType::COUNT],
}

impl ItemBag {
    #[inline]
    pub const fn new() -> Self {
        Self {
            counts: [0; ItemType::COUNT],
        }
    }

    #[inline]
    pub const fn get(&self, item: ItemType) -> u32 {
        self.counts[item.index()]
    }

    #[inline]
    pub fn set(&mut self, item: ItemType, val: u32) {
        self.counts[item.index()] = val;
    }

    #[inline]
    pub fn add(&mut self, item: ItemType, amount: u32) {
        let idx = item.index();
        self.counts[idx] = self.counts[idx].saturating_add(amount);
    }

    #[inline]
    pub fn take(&mut self, item: ItemType, max_amount: u32) -> u32 {
        let idx = item.index();
        let got = self.counts[idx].min(max_amount);
        self.counts[idx] -= got;
        got
    }

    #[inline]
    pub fn total(&self) -> u32 {
        let mut s = 0u32;
        let mut i = 0;
        while i < ItemType::COUNT {
            s = s.saturating_add(self.counts[i]);
            i += 1;
        }
        s
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }
}

/// Posición del ancla superior-izquierda en la rejilla del mundo (celdas enteras).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// Dimensiones en celdas que ocupa una estructura (`w × h` a partir de `Position`).
/// Preparado para `1×1`, `2×2` (Mk.1), `3×3` (Mk.2) y `4×4` (Mk.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Footprint {
    pub w: u8,
    pub h: u8,
}

impl Footprint {
    pub const ONE: Self = Footprint { w: 1, h: 1 };
    pub const TWO: Self = Footprint { w: 2, h: 2 };
    pub const THREE: Self = Footprint { w: 3, h: 3 };
    pub const FOUR: Self = Footprint { w: 4, h: 4 };

    #[inline]
    pub const fn for_tier(tier: u8) -> Self {
        match tier {
            0 | 1 => Self::TWO,
            2 => Self::THREE,
            _ => Self::FOUR,
        }
    }
}

/// Minero (`1×1`): extrae `output` cada `interval` s y lo deposita hacia `dir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Miner {
    pub dir: Dir,
    pub timer: f32,
    pub interval: f32,
    pub output: ItemType,
}

/// Distancia máxima (en celdas) entre la Entrada y la Salida de una Cinta Subterránea.
pub const UNDERGROUND_MAX_SPAN: i32 = 5;

/// Cinta transportadora (`1×1`): lleva un ítem hasta el borde de salida en `dir`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub dir: Dir,
    pub item: Option<ItemType>,
    pub progress: f32,
}

/// Boca de Cinta Subterránea / Túnel Logístico (`1×1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UndergroundBelt {
    pub dir: Dir,
    pub is_exit: bool,
    pub item: Option<ItemType>,
    pub progress: f32,
}

/// Brazo Insertador robótico 3D (`1×1`) con soporte de filtro selectivo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inserter {
    pub dir: Dir,
    pub held: Option<ItemType>,
    pub swing: f32,
    pub speed: f32,
    pub filter: Option<ItemType>,
}

/// Modo de selección metalúrgica de una Fundición `2×2`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmelterMode {
    /// Detecta automáticamente Hierro o Cobre según el mineral que entre cuando el lote está vacío.
    Auto,
    /// Solo acepta Mena de Hierro -> Placa de Hierro.
    Iron,
    /// Solo acepta Mena de Cobre -> Placa de Cobre.
    Copper,
}

impl SmelterMode {
    pub const ALL: [SmelterMode; 3] = [SmelterMode::Auto, SmelterMode::Iron, SmelterMode::Copper];

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            SmelterMode::Auto => SmelterMode::Iron,
            SmelterMode::Iron => SmelterMode::Copper,
            SmelterMode::Copper => SmelterMode::Auto,
        }
    }

    #[inline]
    pub const fn code(self) -> &'static str {
        match self {
            SmelterMode::Auto => "auto",
            SmelterMode::Iron => "iron",
            SmelterMode::Copper => "copper",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "auto" | "0" => Some(SmelterMode::Auto),
            "iron" | "fe" | "1" => Some(SmelterMode::Iron),
            "copper" | "cu" | "2" => Some(SmelterMode::Copper),
            _ => None,
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            SmelterMode::Auto => "Auto (Fe/Cu)",
            SmelterMode::Iron => "Solo Hierro",
            SmelterMode::Copper => "Solo Cobre",
        }
    }
}

/// Fundición / Horno industrial (`2×2`): soporta auto-detección o bloqueo de receta (`Ore -> Plate`, `CopperOre -> CopperPlate`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Smelter {
    pub dir: Dir,
    pub mode: SmelterMode,
    /// Mineral activo del lote actual (`Ore` o `CopperOre`), garantizando que no se mezclen metales a mitad de colada.
    pub active_ore: Option<ItemType>,
    pub timer: f32,
    pub craft_time: f32,
    pub input_ore: u8,
    pub output_plates: u8,
    pub out_toggle: u8,
}

impl Smelter {
    /// Devuelve el tipo de placa almacenada/producida según `active_ore` o `mode`.
    #[inline]
    pub const fn current_output_item(&self) -> ItemType {
        match self.active_ore {
            Some(ItemType::CopperOre) => ItemType::CopperPlate,
            Some(_) => ItemType::Plate,
            None => match self.mode {
                SmelterMode::Copper => ItemType::CopperPlate,
                SmelterMode::Auto | SmelterMode::Iron => ItemType::Plate,
            },
        }
    }

    /// Comprueba si la fundición puede aceptar `ore_item` ahora mismo.
    #[inline]
    pub fn accepts_ore(&self, ore_item: ItemType) -> bool {
        let allowed_by_mode = match self.mode {
            SmelterMode::Auto => matches!(ore_item, ItemType::Ore | ItemType::CopperOre),
            SmelterMode::Iron => ore_item == ItemType::Ore,
            SmelterMode::Copper => ore_item == ItemType::CopperOre,
        };
        if !allowed_by_mode {
            return false;
        }
        match self.active_ore {
            None => true,
            Some(cur) => {
                if cur == ore_item {
                    true
                } else {
                    self.input_ore == 0 && self.output_plates == 0 && self.timer <= 0.0001
                }
            }
        }
    }
}

/// Ensambladora Industrial escalable (`tier = 1` -> `2×2` Mk.1, `tier = 2` -> `3×3` Mk.2, `tier = 3` -> `4×4` Mk.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Assembler {
    pub tier: u8,
    pub dir: Dir,
    pub recipe: RecipeId,
    pub timer: f32,
    pub in_a: u8,
    pub in_b: u8,
    pub in_c: u8,
    pub out_count: u8,
    pub out_toggle: u8,
}

impl Assembler {
    #[inline]
    pub const fn footprint(&self) -> Footprint {
        Footprint::for_tier(self.tier)
    }

    #[inline]
    pub fn speed_multiplier(&self) -> f32 {
        match self.tier {
            0 | 1 => 1.0,
            2 => 1.5,
            _ => 2.25,
        }
    }
}

/// Divisor logístico direccional (`1×1`) con soporte de filtro dedicado hacia la rama izquierda (`filter_left`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splitter {
    pub dir: Dir,
    pub buffer: Option<ItemType>,
    pub rr_index: u8,
    pub filter_left: Option<ItemType>,
}

/// Silo / almacén industrial multi-recurso (`1×1`): almacena los 7 tipos de ítems en `extra` + campos clásicos directos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Silo {
    pub ore_count: u32,
    pub plate_count: u32,
    pub extra: ItemBag,
}

impl Silo {
    #[inline]
    pub const fn count_of(&self, item: ItemType) -> u32 {
        match item {
            ItemType::Ore => self.ore_count,
            ItemType::Plate => self.plate_count,
            _ => self.extra.get(item),
        }
    }

    #[inline]
    pub fn add_item(&mut self, item: ItemType, amount: u32) {
        match item {
            ItemType::Ore => self.ore_count = self.ore_count.saturating_add(amount),
            ItemType::Plate => self.plate_count = self.plate_count.saturating_add(amount),
            _ => self.extra.add(item, amount),
        }
    }

    #[inline]
    pub fn take_item(&mut self, item: ItemType, max_amount: u32) -> u32 {
        match item {
            ItemType::Ore => {
                let got = self.ore_count.min(max_amount);
                self.ore_count -= got;
                got
            }
            ItemType::Plate => {
                let got = self.plate_count.min(max_amount);
                self.plate_count -= got;
                got
            }
            _ => self.extra.take(item, max_amount),
        }
    }

    /// Total de ítems almacenados en este Silo (todos los materiales).
    #[inline]
    pub fn total(&self) -> u32 {
        self.ore_count
            .saturating_add(self.plate_count)
            .saturating_add(self.extra.total())
    }
}

/// Coordenadas de rejilla ocupadas por la cápsula de evacuación estrellada `EV-07` al Oeste de la explanada.
pub const EV07_MIN_X: i32 = -4;
pub const EV07_MAX_X: i32 = -1;
pub const EV07_MIN_Y: i32 = 8;
pub const EV07_MAX_Y: i32 = 11;

/// Comprueba si `(x, y)` pertenece a la huella física `4×4` de la cápsula `EV-07`.
#[inline]
pub const fn is_ev07_cell(x: i32, y: i32) -> bool {
    x >= EV07_MIN_X && x <= EV07_MAX_X && y >= EV07_MIN_Y && y <= EV07_MAX_Y
}

/// Capacidad máxima de `Módulos de Telemetría Mk.1` en un Laboratorio o en el núcleo `EV-07`.
pub const LAB_MAX_MODULES: u8 = 8;
/// Tiempo estándar de análisis por módulo en un Laboratorio Modular `2×2` (`60/min`).
pub const DEFAULT_LAB_RESEARCH_TIME: f32 = 1.0;
/// Tiempo estándar de análisis por módulo en el núcleo integrado de `EV-07` (`40/min`).
pub const POD_RESEARCH_TIME: f32 = 1.5;

/// Núcleo de análisis integrado en la cápsula estrellada `EV-07` (Etapa 1 de Investigación).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PodResearchCore {
    pub modules: u8,
    pub timer: f32,
}

/// Laboratorio Modular de Calibración (`2×2`, Etapa 2 de Investigación):
/// recibe `Módulos de Telemetría Mk.1` por cintas o Brazos Insertadores 3D y permite encadenamiento Lab-a-Lab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lab {
    pub dir: Dir,
    /// Proyecto elegido explícitamente en esta máquina.
    pub project: Option<TechId>,
    pub modules: u8,
    pub timer: f32,
    pub research_time: f32,
}

/// Poste de Distribución Eléctrica 3D (`1×1`, Fase 3B):
/// auto-conecta catenarias con postes vecinos (`<= 10` celdas) y alimenta su radio cuadrado `7×7` (`±3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerPole;

/// Generador Térmico (`2×2`, Fase 3B / 3.5):
/// recibe `Carbón Antracita` (`ItemType::Coal`, `4.0 s`) o `Xeno-Madera` (`ItemType::Wood`, `2.0 s`)
/// por cinta, Brazo Insertador o Mochila y entrega `15.0 MW` a su red.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoalGenerator {
    pub dir: Dir,
    pub coal: u8,
    pub wood: u8,
    pub burn_timer: f32,
    pub burn_max: f32,
}

impl CoalGenerator {
    #[inline]
    pub const fn new(dir: Dir) -> Self {
        Self {
            dir,
            coal: 0,
            wood: 0,
            burn_timer: 0.0,
            burn_max: 4.0,
        }
    }

    /// Devuelve `true` si tiene una ascua activa en la caldera o combustible (`Coal`/`Wood`) listo en la tolva para generar `15.0 MW`.
    #[inline]
    pub fn has_fuel(&self) -> bool {
        self.burn_timer > 0.0001 || self.coal > 0 || self.wood > 0
    }

    /// Fracción restante `[0.0 .. 1.0]` del bloque de combustible en combustión actual.
    #[inline]
    pub fn burn_progress(&self, fallback_burn_time: f32) -> f32 {
        let denom = if self.burn_max > 0.05 {
            self.burn_max
        } else {
            fallback_burn_time
        };
        (self.burn_timer / denom.max(0.01)).clamp(0.0, 1.0)
    }
}

/// Capacidad máxima total de ítems en una Estación de Carga `2×2` (`Fase 4A`).
pub const DEPOT_MAX_ITEMS: u32 = 80;
/// Capacidad de carga útil por viaje de un Camión Industrial 6×6 (`Fase 4A`).
pub const TRUCK_CAPACITY: u32 = 24;

/// Modo operativo de una Estación de Carga (`BuildKind::Depot`, `2×2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DepotRole {
    /// Recibe recursos de minas/cintas y despacha un Camión 6×6 hacia `target_depot`.
    Send,
    /// Recibe descargas de Camiones y expulsa los ítems automáticamente por sus cintas frontales.
    Receive,
}

impl DepotRole {
    #[inline]
    pub const fn code(self) -> &'static str {
        match self {
            DepotRole::Send => "send",
            DepotRole::Receive => "recv",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "send" | "load" | "0" => Some(DepotRole::Send),
            "recv" | "unload" | "1" => Some(DepotRole::Receive),
            _ => None,
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            DepotRole::Send => "Enviar carga",
            DepotRole::Receive => "Recibir carga",
        }
    }
}

/// Estación Logística de Camiones (`2×2`, Fase 4A estilo *OpenTTD × Satisfactory*):
/// conecta cuencas mineras lejanas con la fábrica principal sin tirar kilómetros de cintas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Depot {
    pub dir: Dir,
    pub role: DepotRole,
    pub filter: Option<ItemType>,
    pub target_depot: Option<crate::ecs::EntityId>,
    pub storage: ItemBag,
}

impl Depot {
    #[inline]
    pub fn new(dir: Dir) -> Self {
        Self {
            dir,
            role: DepotRole::Receive,
            filter: None,
            target_depot: None,
            storage: ItemBag::default(),
        }
    }
}

/// Estado de ruta de un Camión Industrial 6×6 (`CargoTruck`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum TruckState {
    Loading = 0,
    ToTarget = 1,
    Unloading = 2,
    Returning = 3,
}

impl TruckState {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => TruckState::ToTarget,
            2 => TruckState::Unloading,
            3 => TruckState::Returning,
            _ => TruckState::Loading,
        }
    }
}

/// Vehículo autónomo pesado 6×6 (`Fase 4A`): transporta lotes entre dos `Depot`s esquivando edificios
/// y aprovechando carreteras de Losas FICSIT (`+42%` velocidad).
#[derive(Clone, Debug)]
pub struct CargoTruck {
    pub home_depot: crate::ecs::EntityId,
    pub target_depot: crate::ecs::EntityId,
    pub state: TruckState,
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
    pub wait_timer: f32,
    pub wheel_spin: f32,
    pub on_highway: bool,
    pub cargo: ItemBag,
    pub waypoints: Vec<(f32, f32)>,
    pub wp_index: usize,
}

impl CargoTruck {
    #[inline]
    pub fn cargo_total(&self) -> u32 {
        self.cargo.total()
    }

    /// Devuelve el tipo de ítem predominante en la caja trasera para renderizarlo en 3D sobre el camión.
    pub fn primary_cargo_item(&self) -> Option<ItemType> {
        let mut best: Option<(u32, ItemType)> = None;
        for it in ItemType::ALL {
            let c = self.cargo.get(it);
            if c > 0 && best.map_or(true, |(bc, _)| c > bc) {
                best = Some((c, it));
            }
        }
        best.map(|(_, it)| it)
    }
}
