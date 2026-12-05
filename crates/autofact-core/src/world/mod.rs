//! El `World`: reúne el ECS generacional, soporte multi-celda (`Footprint`),
//! índice espacial determinista, vetas geológicas, simulación y persistencia.

mod construction;
mod crafting;
mod entities;
mod initialization;
mod inventory;
mod persistence;
mod power;
mod queries;
mod research;
mod simulation;
mod terrain;

pub use crate::components::DEFAULT_LAB_RESEARCH_TIME;
use crate::components::*;
use crate::ecs::{ComponentStore, EntityAllocator, EntityId};
use crate::grid::Dir;
use crate::planet::{
    biome_at_cell, biome_at_chunk, generate_chunk, split_cell_coord, BiomeKind, ChunkCoord,
    ChunkData, PropKind, SurfaceProp, DEFAULT_PLANET_SEED,
};
use crate::power::{
    dist_sq_to_ev07, rect_in_ev07_zone, rect_intersects_square_zone, EntityPowerStatus,
    PowerNetwork, PowerState, WireSegment3D, ASSEMBLER_MK1_POWER_MW, ASSEMBLER_MK2_POWER_MW,
    COAL_GEN_BURN_TIME, COAL_GEN_MAX_COAL, COAL_GEN_MAX_WOOD, COAL_GEN_OUTPUT_MW,
    EV07_NETWORK_ANCHOR, EV07_REACTOR_MW, EV07_WIRE_ANCHOR, INSERTER_POWER_MW, LAB_POWER_MW,
    MINER_POWER_MW, POLE_SUPPLY_RADIUS, POLE_WIRE_MAX_DIST_SQ, SMELTER_POWER_MW, WOOD_BURN_TIME,
};
use crate::recipes::{HandCraftJob, HandCraftState, HandRecipeId, RecipeId};
use crate::systems;
use crate::tech::{ResearchState, TechId};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

/// Meta oficial de producción sostenida para completar la Fase 1 (`placas/min`).
pub const PHASE1_GOAL_PLATES_PER_MIN: f32 = 30.0;
/// Intervalo estándar de extracción al construir un minero (`~70.6 mineral/min`).
pub const DEFAULT_MINER_INTERVAL: f32 = 0.85;
/// Tiempo estándar de fundición al construir una Fundición 2×2 (`48 placas/min` máx.).
pub const DEFAULT_SMELTER_CRAFT_TIME: f32 = 1.25;
/// Velocidad angular estándar del Brazo Insertador 3D (`ciclos/s` de ida).
pub const DEFAULT_INSERTER_SPEED: f32 = 2.2;

/// Par `(ItemType, cantidad)` requerido para construir un edificio en `BuildMode::Cost`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostEntry {
    pub item: ItemType,
    pub amount: u32,
}

static COST_BELT: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 1,
}];
static COST_UNDERGROUND: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 3,
}];
static COST_INSERTER: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 3,
}];
static COST_SPLITTER: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 4,
}];
static COST_MINER: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 8,
}];
static COST_SMELTER: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 12,
}];
static COST_ASSEMBLER: [CostEntry; 2] = [
    CostEntry {
        item: ItemType::Plate,
        amount: 10,
    },
    CostEntry {
        item: ItemType::CopperPlate,
        amount: 6,
    },
];
static COST_SILO: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 15,
}];
static COST_LAB: [CostEntry; 2] = [
    CostEntry {
        item: ItemType::Plate,
        amount: 12,
    },
    CostEntry {
        item: ItemType::CopperPlate,
        amount: 8,
    },
];
static COST_POWER_POLE: [CostEntry; 1] = [CostEntry {
    item: ItemType::Plate,
    amount: 2,
}];
static COST_COAL_GEN: [CostEntry; 2] = [
    CostEntry {
        item: ItemType::Plate,
        amount: 8,
    },
    CostEntry {
        item: ItemType::CopperPlate,
        amount: 4,
    },
];
static COST_DEPOT: [CostEntry; 2] = [
    CostEntry {
        item: ItemType::Plate,
        amount: 12,
    },
    CostEntry {
        item: ItemType::IronGear,
        amount: 4,
    },
];
pub static COST_UPGRADE_ASM_MK2: [CostEntry; 2] = [
    CostEntry {
        item: ItemType::Plate,
        amount: 12,
    },
    CostEntry {
        item: ItemType::CopperPlate,
        amount: 10,
    },
];

/// Catálogo de estructuras construibles (Fases 1–4A: Logística, Metalurgia, Labs, Red Eléctrica y Camiones).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BuildKind {
    Belt,
    Underground,
    Inserter,
    Miner,
    Smelter,
    Assembler,
    Splitter,
    Silo,
    Lab,
    PowerPole,
    CoalGenerator,
    Depot,
}

impl BuildKind {
    pub const ALL: [BuildKind; 12] = [
        BuildKind::Belt,
        BuildKind::Underground,
        BuildKind::Inserter,
        BuildKind::Splitter,
        BuildKind::Miner,
        BuildKind::Smelter,
        BuildKind::Assembler,
        BuildKind::Silo,
        BuildKind::Lab,
        BuildKind::PowerPole,
        BuildKind::CoalGenerator,
        BuildKind::Depot,
    ];

    #[inline]
    pub const fn footprint(self) -> Footprint {
        match self {
            BuildKind::Smelter
            | BuildKind::Assembler
            | BuildKind::Lab
            | BuildKind::CoalGenerator
            | BuildKind::Depot => Footprint::TWO,
            BuildKind::Belt
            | BuildKind::Underground
            | BuildKind::Inserter
            | BuildKind::Miner
            | BuildKind::Splitter
            | BuildKind::Silo
            | BuildKind::PowerPole => Footprint::ONE,
        }
    }

    /// Lista completa de insumos requeridos en `BuildMode::Cost`.
    #[inline]
    pub fn build_costs(self) -> &'static [CostEntry] {
        match self {
            BuildKind::Belt => &COST_BELT,
            BuildKind::Underground => &COST_UNDERGROUND,
            BuildKind::Inserter => &COST_INSERTER,
            BuildKind::Splitter => &COST_SPLITTER,
            BuildKind::Miner => &COST_MINER,
            BuildKind::Smelter => &COST_SMELTER,
            BuildKind::Assembler => &COST_ASSEMBLER,
            BuildKind::Silo => &COST_SILO,
            BuildKind::Lab => &COST_LAB,
            BuildKind::PowerPole => &COST_POWER_POLE,
            BuildKind::CoalGenerator => &COST_COAL_GEN,
            BuildKind::Depot => &COST_DEPOT,
        }
    }

    /// Costo base en Placas de Hierro (`ItemType::Plate`) para compatibilidad e insignias rápidas.
    #[inline]
    pub const fn plate_cost(self) -> u32 {
        match self {
            BuildKind::Belt => 1,
            BuildKind::Underground => 3,
            BuildKind::Inserter => 3,
            BuildKind::Splitter => 4,
            BuildKind::Miner => 8,
            BuildKind::Smelter => 12,
            BuildKind::Assembler => 10,
            BuildKind::Silo => 15,
            BuildKind::Lab => 12,
            BuildKind::PowerPole => 2,
            BuildKind::CoalGenerator => 8,
            BuildKind::Depot => 12,
        }
    }

    /// Costo adicional en Placas de Cobre (`0` para estructuras básicas).
    #[inline]
    pub const fn copper_cost(self) -> u32 {
        match self {
            BuildKind::Assembler => 6,
            BuildKind::Lab => 8,
            BuildKind::CoalGenerator => 4,
            _ => 0,
        }
    }

    #[inline]
    pub const fn cost_badge_es(self) -> &'static str {
        match self {
            BuildKind::Belt => "1p",
            BuildKind::Underground => "3p",
            BuildKind::Inserter => "3p",
            BuildKind::Splitter => "4p",
            BuildKind::Miner => "8p",
            BuildKind::Smelter => "12p",
            BuildKind::Assembler => "10+6c",
            BuildKind::Silo => "15p",
            BuildKind::Lab => "12+8c",
            BuildKind::PowerPole => "2p",
            BuildKind::CoalGenerator => "8+4c",
            BuildKind::Depot => "12+4e",
        }
    }

    #[inline]
    pub const fn rotatable(self) -> bool {
        !matches!(self, BuildKind::Silo | BuildKind::PowerPole)
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            BuildKind::Belt => "Cinta",
            BuildKind::Underground => "Cinta Subterránea",
            BuildKind::Inserter => "Brazo Insertador",
            BuildKind::Miner => "Minero",
            BuildKind::Smelter => "Fundición 2x2",
            BuildKind::Assembler => "Ensambladora Mk.1",
            BuildKind::Splitter => "Splitter",
            BuildKind::Silo => "Silo",
            BuildKind::Lab => "Laboratorio 2x2",
            BuildKind::PowerPole => "Poste Eléctrico",
            BuildKind::CoalGenerator => "Generador Térmico",
            BuildKind::Depot => "Estación de Camiones",
        }
    }

    #[inline]
    pub const fn short_es(self) -> &'static str {
        match self {
            BuildKind::Belt => "Cinta",
            BuildKind::Underground => "Subterránea",
            BuildKind::Inserter => "Brazo",
            BuildKind::Miner => "Minero",
            BuildKind::Smelter => "Fundición",
            BuildKind::Assembler => "Ensambl.",
            BuildKind::Splitter => "Splitter",
            BuildKind::Silo => "Silo",
            BuildKind::Lab => "Lab 2x2",
            BuildKind::PowerPole => "Poste",
            BuildKind::CoalGenerator => "GenTérm",
            BuildKind::Depot => "Estación",
        }
    }
}

/// Modo de reglas económicas de construcción.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildMode {
    /// Construcción gratuita ilimitada (respeta colisiones y vetas de mineral).
    Sandbox,
    /// Descuenta materiales de la Mochila del Ingeniero (y de la Red de Silos cuando se desbloquea) con reembolso del 100 %.
    Cost,
}

impl BuildMode {
    #[inline]
    pub const fn toggle(self) -> Self {
        match self {
            BuildMode::Sandbox => BuildMode::Cost,
            BuildMode::Cost => BuildMode::Sandbox,
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            BuildMode::Sandbox => "Sandbox Libre",
            BuildMode::Cost => "Costos (Mochila)",
        }
    }
}

/// Error tipado al intentar colocar una estructura siguiendo las reglas del mundo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// Al menos una de las celdas requeridas ya está ocupada por otra estructura (`EntityId`).
    Occupied(EntityId),
    /// La celda pertenece a la cápsula de evacuación `EV-07`.
    ReservedByPod,
    /// La celda contiene un Peñasco Mineral o Resto Orbital que debe cosecharse primero con el Láser Extractor `[Q]`.
    BlockedByProp(PropKind),
    /// No se puede pavimentar Losa FICSIT directamente encima de una veta mineral expuesta.
    CannotPaveVein,
    /// La estructura o mejora requiere investigar antes un nodo del Árbol Tecnológico.
    TechLocked(TechId),
    /// El mundo exige veta de mineral (`require_veins = true`) y la celda no tiene recurso.
    MissingResourceVein,
    /// Faltan Placas de Hierro suficientes en Mochila / Red de Silos.
    InsufficientPlates { needed: u32, available: u32 },
    /// Falta cualquier otro recurso multi-material (ej. Placas de Cobre para Ensambladora).
    InsufficientResource {
        item: ItemType,
        needed: u32,
        available: u32,
    },
}

/// Objetivo válido para el Láser Extractor del Pionero (`[Q]` mantener clic izq / clic der en el mundo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaserTarget {
    /// Extracción directa manual sobre una veta geológica infinita (`+1 Mena` por ciclo).
    Vein(ItemType),
    /// Cosecha o desmantelamiento de flora xeno-botánica, peñascos o restos orbitales.
    Prop(PropKind),
}

impl LaserTarget {
    #[inline]
    pub const fn laser_time(self) -> f32 {
        match self {
            LaserTarget::Vein(_) => 0.44,
            LaserTarget::Prop(pk) => pk.laser_time(),
        }
    }

    #[inline]
    pub const fn label_es(self) -> &'static str {
        match self {
            LaserTarget::Vein(ItemType::Ore) => "Veta de Hierro",
            LaserTarget::Vein(ItemType::CopperOre) => "Veta de Cobre",
            LaserTarget::Vein(ItemType::Coal) => "Veta de Carbón",
            LaserTarget::Vein(it) => it.label_es(),
            LaserTarget::Prop(pk) => pk.label_es(),
        }
    }
}

pub struct World {
    pub entities: EntityAllocator,
    pub positions: ComponentStore<Position>,
    pub footprints: ComponentStore<Footprint>,
    pub miners: ComponentStore<Miner>,
    pub belts: ComponentStore<Belt>,
    pub undergrounds: ComponentStore<UndergroundBelt>,
    pub inserters: ComponentStore<Inserter>,
    pub smelters: ComponentStore<Smelter>,
    pub assemblers: ComponentStore<Assembler>,
    pub splitters: ComponentStore<Splitter>,
    pub silos: ComponentStore<Silo>,
    pub labs: ComponentStore<Lab>,
    pub power_poles: ComponentStore<PowerPole>,
    pub coal_generators: ComponentStore<CoalGenerator>,
    pub depots: ComponentStore<Depot>,
    pub trucks: ComponentStore<CargoTruck>,
    /// Vetas de mineral en el suelo: `(x, y) -> ItemType` (`Ore`, `CopperOre` o `Coal`).
    pub resources: BTreeMap<(i32, i32), ItemType>,
    /// Reservas modificadas; cero es una marca persistente de agotamiento.
    pub vein_stock: BTreeMap<(i32, i32), u32>,
    pub disabled_entities: BTreeSet<EntityId>,
    /// Si es `true`, los mineros solo extraen cuando están colocados sobre una veta.
    pub require_veins: bool,
    /// Si es `true` (activo en `World::demo()` y `World::starter_with_seed()`), las máquinas exigen energía de red (`MW`).
    pub require_power: bool,
    /// Subsistema de Red Eléctrica 3D (postes, catenarias, generadores de carbón y disyuntores).
    pub power: PowerState,
    /// Semilla determinista `u64` del planeta abierto (Fase 3A).
    pub planet_seed: u64,
    /// Si es `true`, al explorar nuevos sectores se generan chunks `32×32` procedurales por semilla.
    pub procedural_planet: bool,
    /// Mapa disperso de chunks `32×32` materializados (losas FICSIT `[u64; 16]` + afloramientos).
    pub chunks: BTreeMap<ChunkCoord, ChunkData>,
    /// Conjunto de `ChunkCoord` cuyas vetas procedurales ya fueron generadas.
    pub generated_chunks: BTreeSet<ChunkCoord>,
    /// Conjunto de `ChunkCoord` revelados por el Pionero o el radar de `EV-07`.
    pub explored_chunks: BTreeSet<ChunkCoord>,
    /// Inventario físico en la Mochila del Ingeniero (usado para construir en etapa temprana).
    pub backpack: ItemBag,
    /// Cuando es `false` (progresión inicial), construir en `BuildMode::Cost` gasta únicamente de `backpack`
    /// y el ingeniero recoge materiales de Silos/máquinas (`[G]` o clic en UI).
    /// Cuando la tecnología desbloquea la Red de Almacenamiento (`true`), descuenta automáticamente también de `silos`.
    pub logistic_network_unlocked: bool,
    /// Progreso y desbloqueos del Árbol Tecnológico (Fase 2B.2).
    pub research: ResearchState,
    /// Núcleo de análisis integrado en la cápsula estrellada `EV-07` (`(-4..=-1, 8..=11)`).
    pub pod_lab: PodResearchCore,
    /// Bodega de Emergencia dentro de `EV-07` con suministros recuperables (`[G]` o inspector de `EV-07`).
    pub pod_cargo: ItemBag,
    /// Taller Portátil del Pionero (cola determinista de crafteo manual en Mochila `[I]`, Fase 3.5).
    pub hand_craft: HandCraftState,
    /// Anclas únicas `(x, y) -> EntityId` (1 entrada por estructura viva, esquina sup-izq).
    anchors: BTreeMap<(i32, i32), EntityId>,
    /// Ocupación celda por celda `(x, y) -> EntityId` (cubre las `w × h` celdas de cada edificio).
    spatial: BTreeMap<(i32, i32), EntityId>,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

fn fmt_dir(d: Dir) -> &'static str {
    match d {
        Dir::North => "N",
        Dir::East => "E",
        Dir::South => "S",
        Dir::West => "W",
    }
}

fn parse_dir(s: &str, line_no: usize) -> Result<Dir, String> {
    match s {
        "N" => Ok(Dir::North),
        "E" => Ok(Dir::East),
        "S" => Ok(Dir::South),
        "W" => Ok(Dir::West),
        _ => Err(format!("línea {}: dirección inválida '{}'", line_no, s)),
    }
}

fn fmt_item(it: ItemType) -> &'static str {
    it.code()
}

fn fmt_opt_item(it: Option<ItemType>) -> &'static str {
    match it {
        None => "none",
        Some(v) => fmt_item(v),
    }
}

fn parse_item(s: &str, line_no: usize) -> Result<ItemType, String> {
    ItemType::from_code(s).ok_or_else(|| format!("línea {}: item inválido '{}'", line_no, s))
}

fn parse_opt_item(s: &str, line_no: usize) -> Result<Option<ItemType>, String> {
    if s == "none" {
        Ok(None)
    } else {
        Ok(Some(parse_item(s, line_no)?))
    }
}

fn parse_i32(s: &str, line_no: usize, field: &str) -> Result<i32, String> {
    s.parse()
        .map_err(|e| format!("línea {}: {} inválido ({})", line_no, field, e))
}

fn parse_f32(s: &str, line_no: usize, field: &str) -> Result<f32, String> {
    s.parse()
        .map_err(|e| format!("línea {}: {} inválido ({})", line_no, field, e))
}

#[cfg(test)]
#[path = "tests/tests.rs"]
mod tests;
