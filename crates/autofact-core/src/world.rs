//! El `World`: reúne el ECS generacional, soporte multi-celda (`Footprint`),
//! índice espacial determinista, vetas geológicas, simulación y persistencia.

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

impl World {
    pub fn new() -> Self {
        World {
            entities: EntityAllocator::new(),
            positions: ComponentStore::new(),
            footprints: ComponentStore::new(),
            miners: ComponentStore::new(),
            belts: ComponentStore::new(),
            undergrounds: ComponentStore::new(),
            inserters: ComponentStore::new(),
            smelters: ComponentStore::new(),
            assemblers: ComponentStore::new(),
            splitters: ComponentStore::new(),
            silos: ComponentStore::new(),
            labs: ComponentStore::new(),
            power_poles: ComponentStore::new(),
            coal_generators: ComponentStore::new(),
            depots: ComponentStore::new(),
            trucks: ComponentStore::new(),
            resources: BTreeMap::new(),
            vein_stock: BTreeMap::new(),
            disabled_entities: BTreeSet::new(),
            require_veins: false,
            require_power: false,
            power: PowerState::default(),
            planet_seed: DEFAULT_PLANET_SEED,
            procedural_planet: false,
            chunks: BTreeMap::new(),
            generated_chunks: BTreeSet::new(),
            explored_chunks: BTreeSet::new(),
            backpack: ItemBag::new(),
            logistic_network_unlocked: true,
            research: ResearchState::new(),
            pod_lab: PodResearchCore::default(),
            pod_cargo: ItemBag::new(),
            hand_craft: HandCraftState::default(),
            anchors: BTreeMap::new(),
            spatial: BTreeMap::new(),
        }
    }

    fn init_default_pod_cargo(&mut self) {
        self.pod_cargo.add(ItemType::Plate, 16);
        self.pod_cargo.add(ItemType::CopperPlate, 10);
        self.pod_cargo.add(ItemType::Coal, 6);
        self.pod_cargo.add(ItemType::IronGear, 4);
        self.pod_cargo.add(ItemType::CopperWire, 4);
        self.pod_cargo.add(ItemType::Wood, 8);
    }

    /// Escenario de demostración de Fase 1:
    /// Vetas geológicas → Mineros en 4 direcciones → Fundiciones 2×2 (`Ore → Plate`)
    /// → Splitters direccionales 1×1 → Silos de almacenamiento.
    pub fn demo() -> Self {
        let mut w = Self::new();
        w.require_veins = true;

        // 1) Veta Noroeste
        for &(vx, vy) in &[
            (2, 5),
            (3, 5),
            (4, 5),
            (2, 6),
            (3, 6),
            (4, 6),
            (3, 7),
            (4, 7),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // 2) Veta Suroeste
        for &(vx, vy) in &[(3, 14), (4, 14), (3, 15), (4, 15), (5, 15), (4, 16)] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // 3) Veta Este
        for &(vx, vy) in &[
            (22, 11),
            (23, 11),
            (21, 12),
            (22, 12),
            (23, 12),
            (22, 13),
            (23, 13),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // --- Complejo Norte: 2 Mineros -> Fundición 2×2 (8,6..9,7) -> Splitter (13,6) -> Silo (18,7) ---
        w.spawn_miner_dir(4, 6, Dir::East, 0.75, ItemType::Ore);
        for x in 5..8 {
            w.spawn_belt(x, 6, Dir::East);
        }
        w.spawn_miner_dir(4, 7, Dir::East, 0.90, ItemType::Ore);
        for x in 5..8 {
            w.spawn_belt(x, 7, Dir::East);
        }
        // Fundición 2×2 alimentada por sus 2 tolvas traseras (fila 6 y fila 7)
        w.spawn_smelter(8, 6, Dir::East, 1.15);

        // Las 2 bocas frontales (10,6) y (10,7) convergen hacia el Splitter en (13,6)
        w.spawn_belt(10, 6, Dir::East);
        w.spawn_belt(11, 6, Dir::East);
        w.spawn_belt(12, 6, Dir::East);
        w.spawn_belt(10, 7, Dir::East);
        w.spawn_belt(11, 7, Dir::North); // se fusiona con la línea principal en (11,6)

        // Splitter direccional 1×1 en (13,6) repartiendo placas 50% / 50% (Frente y Derecha/Sur)
        w.spawn_splitter(13, 6, Dir::East);
        // Rama A (frontal): (14,6)..(18,6) -> gira al Sur hacia la boca Norte del Silo (18,7)
        for x in 14..18 {
            w.spawn_belt(x, 6, Dir::East);
        }
        w.spawn_belt(18, 6, Dir::South);
        // Rama B (derecha/Sur): (13,7)..(17,7) -> entra por la boca Oeste del Silo (18,7)
        for x in 13..18 {
            w.spawn_belt(x, 7, Dir::East);
        }
        w.spawn_silo(18, 7);

        // --- Complejo Sur: 2 Fundiciones opuestas (Oeste y Este) convergiendo al Silo central (13,12) ---
        w.spawn_miner_dir(4, 14, Dir::North, 0.80, ItemType::Ore);
        w.spawn_belt(4, 13, Dir::North);
        for x in 4..7 {
            w.spawn_belt(x, 12, Dir::East);
        }
        w.spawn_smelter(7, 12, Dir::East, 1.25);
        for x in 9..13 {
            w.spawn_belt(x, 12, Dir::East);
        }
        w.spawn_belt(9, 13, Dir::East);
        w.spawn_belt(10, 13, Dir::North);

        // Fundición Este mirando al Oeste (16,12..17,13) alimentada por minero Oeste en (21,12)
        w.spawn_miner_dir(21, 12, Dir::West, 0.85, ItemType::Ore);
        for x in (18..=20).rev() {
            w.spawn_belt(x, 12, Dir::West);
        }
        w.spawn_smelter(16, 12, Dir::West, 1.25);
        w.spawn_belt(15, 12, Dir::West);
        w.spawn_belt(14, 12, Dir::West);
        w.spawn_belt(15, 13, Dir::West);
        w.spawn_belt(14, 13, Dir::North);

        let central_silo = w.spawn_silo(13, 12);
        if let Some(s) = w.silos.get_mut(central_silo) {
            // Reserva inicial para poder ampliar de inmediato en Modo Costos
            s.plate_count = 25;
        }

        // --- Muestra en vivo Fase 2A (Logística Híbrida 3D): Brazo Insertador + Túnel Subterráneo + Filtro ---
        // 1) Minero extra en (3,7) -> cinta (3,8..8,8) -> Brazo Insertador con filtro `Ore` en (8,8) cargando la Fundición Norte (8,6)
        w.spawn_miner_dir(3, 7, Dir::South, 1.05, ItemType::Ore);
        for x in 3..8 {
            w.spawn_belt(x, 8, Dir::East);
        }
        w.spawn_belt(8, 9, Dir::North);
        let ins_ore = w.spawn_inserter(8, 8, Dir::North, Some(ItemType::Ore));
        let _ = ins_ore;
        // Reorientar (7,8)->(8,9) para que el brazo (8,8) tome de (8,9) detrás suyo y deposite en la Fundición (8,7) delante suyo
        if let Some(bid) = w.belt_at(7, 8) {
            if let Some(b) = w.belts.get_mut(bid) {
                b.dir = Dir::South;
            }
        }
        w.spawn_belt(7, 9, Dir::East);

        // 2) Puente Subterráneo Norte-Sur: Brazo con filtro `Plate` en (15,11) toma placas de la línea Este (15,12)
        // y las envía por Cinta Subterránea desde (15,8) cruzando BAJO el doble bus (15,7) y (15,6) hasta salir en (15,5) -> Silo Norte (18,7)!
        w.spawn_inserter(15, 11, Dir::North, Some(ItemType::Plate));
        w.spawn_belt(15, 10, Dir::North);
        w.spawn_belt(15, 9, Dir::North);
        w.spawn_underground(15, 8, Dir::North, false); // Entrada (Bajada)
        w.spawn_underground(15, 5, Dir::North, true); // Salida (Subida tras cruzar 2 cintas activas!)
        for x in 15..18 {
            w.spawn_belt(x, 4, Dir::East);
        }
        w.spawn_belt(18, 4, Dir::South);
        w.spawn_belt(18, 5, Dir::South);

        // --- Muestra en vivo Fase 2B.1: Veta de Malaquita/Cobre + Fundición Auto + 3 Ensambladoras Mk.1 (2×2) ---
        w.logistic_network_unlocked = false;
        w.backpack.add(ItemType::Plate, 40);
        w.backpack.add(ItemType::CopperPlate, 20);

        for &(cx, cy) in &[(23, 2), (24, 2), (23, 3), (24, 3), (24, 4)] {
            w.set_resource(cx, cy, ItemType::CopperOre);
        }
        // Minero de Cobre (23,3) -> Cinta (22,3) -> Fundición Auto (20,2..21,3) produciendo Placa Cu
        w.spawn_miner_dir(23, 3, Dir::West, 0.75, ItemType::CopperOre);
        w.spawn_belt(22, 3, Dir::West);
        w.spawn_smelter(20, 2, Dir::South, 1.05);
        w.spawn_belt(20, 4, Dir::South);
        w.spawn_belt(21, 4, Dir::South);

        // Ensambladora #1 (20,5..21,6): `1 Placa Cu -> 2 Bobinas Cu`
        w.spawn_assembler(20, 5, Dir::South, RecipeId::CopperWire);
        w.spawn_belt(20, 7, Dir::East);
        w.spawn_belt(21, 7, Dir::South);

        // Inserter directo (18,8) toma `Placa Fe` del Silo (18,7) e inyecta en Ensambladora #2 (17,9..18,10): `Engranaje Fe`
        w.spawn_inserter(18, 8, Dir::South, Some(ItemType::Plate));
        w.spawn_assembler(17, 9, Dir::East, RecipeId::IronGear);
        w.spawn_belt(19, 10, Dir::North);
        w.spawn_belt(19, 9, Dir::East);
        w.spawn_belt(20, 9, Dir::East);

        // Ensambladora #3 (21,8..22,9): combina `Engranaje Fe + 2 Bobinas Cu -> Módulo Telemetría Mk.1`
        // reparte entre el Silo tecnológico (24,8) y el complejo de 2 Laboratorios Modulares 2×2 encadenados (26,7 -> 26,10)
        w.spawn_assembler(21, 8, Dir::East, RecipeId::TelemetryModule);
        w.spawn_splitter(23, 8, Dir::East);
        for x in 23..26 {
            w.spawn_belt(x, 7, Dir::East);
        }
        w.spawn_belt(23, 9, Dir::East);
        w.spawn_belt(24, 9, Dir::North);
        let tech_silo = w.spawn_silo(24, 8);
        if let Some(ts) = w.silos.get_mut(tech_silo) {
            ts.add_item(ItemType::Circuit, 2);
        }

        // --- Muestra en vivo Fase 2B.2: 2 Laboratorios Modulares 2×2 encadenados por Brazo 3D investigando en vivo ---
        w.research.unlock(TechId::ModularLabs);
        w.research.active_tech = None;
        w.backpack.add(ItemType::Circuit, 4);
        let lab1 = w.spawn_lab(26, 7, Dir::East);
        if let Some(l1) = w.labs.get_mut(lab1) {
            l1.modules = 3;
        }
        // Encadenamiento estilo Factorio: el Brazo (26,9) pasa módulos excedentes del Lab #1 (26,7) al Lab #2 (26,10)
        w.spawn_inserter(26, 9, Dir::South, Some(ItemType::Circuit));
        w.spawn_lab(26, 10, Dir::East);

        // --- Fase 3A: Apertura Planetaria por Semilla (Chunks 32×32) + Avanzada de Carbón al Este ---
        w.planet_seed = DEFAULT_PLANET_SEED;
        w.procedural_planet = true;
        w.pave_landing_zone();
        w.ensure_chunks_around(14, 10, 2);
        w.explore_chunks_around(14, 10, 1);
        w.explore_chunks_around(40, 10, 1);

        // Localizar la veta procedural de Carbón Antracita al Este en el Chunk `(1, 0)` y tender calzada FICSIT + Minero
        let mut coal_target: Option<(i32, i32)> = None;
        for (&(vx, vy), &it) in &w.resources {
            if it == ItemType::Coal && (35..=48).contains(&vx) && (3..=17).contains(&vy) {
                match coal_target {
                    None => coal_target = Some((vx, vy)),
                    Some((best_x, _)) if vx < best_x => coal_target = Some((vx, vy)),
                    _ => {}
                }
            }
        }
        if let Some((cvx, cvy)) = coal_target {
            for rx in 29..=cvx {
                for ry in (cvy - 2)..=(cvy + 3) {
                    if !w.resources.contains_key(&(rx, ry)) {
                        let _ = w.place_slab(rx, ry, BuildMode::Sandbox);
                    }
                }
            }
            let silo_x = 33;
            w.spawn_miner_dir(cvx, cvy, Dir::West, 0.70, ItemType::Coal);
            for bx in (silo_x + 1)..cvx {
                w.spawn_belt(bx, cvy, Dir::West);
            }
            if w.resource_at(cvx, cvy + 1) == Some(ItemType::Coal) {
                w.spawn_miner_dir(cvx, cvy + 1, Dir::West, 0.75, ItemType::Coal);
                for bx in (silo_x + 1)..cvx {
                    w.spawn_belt(bx, cvy + 1, Dir::West);
                }
                if silo_x + 1 < cvx {
                    if let Some(bid) = w.belt_at(silo_x + 1, cvy + 1) {
                        if let Some(b) = w.belts.get_mut(bid) {
                            b.dir = Dir::North;
                        }
                    }
                } else {
                    w.spawn_belt(silo_x, cvy + 1, Dir::North);
                }
            }
            let coal_silo = w.spawn_silo(silo_x, cvy);
            if let Some(cs) = w.silos.get_mut(coal_silo) {
                cs.add_item(ItemType::Coal, 14);
            }

            // --- Fase 3B: Central Térmica de Carbón (2 Generadores 2×2 = +30 MW) + Red de Catenarias 3D ---
            w.spawn_inserter(silo_x - 1, cvy, Dir::West, Some(ItemType::Coal));
            let gen1 = w.spawn_coal_generator(silo_x - 3, cvy - 1, Dir::North);
            if let Some(g1) = w.coal_generators.get_mut(gen1) {
                g1.coal = 6;
                g1.burn_timer = 3.2;
            }
            w.spawn_inserter(silo_x, cvy - 1, Dir::North, Some(ItemType::Coal));
            let gen2 = w.spawn_coal_generator(silo_x - 1, cvy - 3, Dir::North);
            if let Some(g2) = w.coal_generators.get_mut(gen2) {
                g2.coal = 6;
                g2.burn_timer = 1.8;
            }

            // Puente de Postes Eléctricos 3D desde la fábrica hacia la Central Térmica Este
            w.spawn_power_pole(34, cvy - 1);
            if (cvy - 9).abs() > 6 {
                let mid_y = (9 + cvy - 1) / 2;
                w.spawn_power_pole(31, mid_y);
            }
        }

        // Dorsal eléctrica principal desde EV-07 (`15 MW` + `30 MW` Carbón = `45 MW` totales)
        w.require_power = true;
        for &(px, py) in &[(6, 9), (14, 10), (20, 8), (20, 13), (22, 2), (28, 9)] {
            if !w.is_occupied(px, py) {
                w.spawn_power_pole(px, py);
            }
        }
        w.init_default_pod_cargo();
        w.explore_chunks_around(6, 10, 1);
        w.refresh_power();

        w
    }

    /// Escenario limpio de progresión ("Nueva Partida") con la semilla estándar.
    pub fn starter() -> Self {
        Self::starter_with_seed(DEFAULT_PLANET_SEED)
    }

    /// Escenario limpio de progresión ("Nueva Partida") sobre cualquier semilla planetaria `u64`:
    /// Vetas intactas de Hierro y Malaquita/Cobre en la Zona Cero + Planeta Abierto `32×32` +
    /// Micro-Reactor `EV-07` (`15 MW`) con Poste inicial en `(6, 9)` + `36 Placas Fe` en Mochila + Bodega `EV-07`.
    pub fn starter_with_seed(seed: u64) -> Self {
        let mut w = Self::new();
        w.require_veins = true;
        w.require_power = true;
        w.planet_seed = seed;
        w.procedural_planet = true;
        w.logistic_network_unlocked = false;
        w.backpack.add(ItemType::Plate, 36);
        w.init_default_pod_cargo();

        for &(vx, vy) in &[
            (4, 6),
            (5, 6),
            (6, 6),
            (4, 7),
            (5, 7),
            (6, 7),
            (5, 8),
            (6, 8),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        for &(vx, vy) in &[(5, 13), (6, 13), (5, 14), (6, 14), (7, 14), (6, 15)] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        for &(vx, vy) in &[
            (20, 10),
            (21, 10),
            (19, 11),
            (20, 11),
            (21, 11),
            (20, 12),
            (21, 12),
        ] {
            w.set_resource(vx, vy, ItemType::Ore);
        }

        // Veta Noreste de Malaquita / Cobre Nativo lista para desbloquear Ensambladoras Mk.1
        for &(cx, cy) in &[
            (19, 4),
            (20, 4),
            (21, 4),
            (19, 5),
            (20, 5),
            (21, 5),
            (20, 6),
        ] {
            w.set_resource(cx, cy, ItemType::CopperOre);
        }

        w.spawn_silo(13, 10);
        // Poste inicial conectado por catenaria 3D al micro-reactor de `EV-07` (`15 MW`), cubriendo la primera línea Fe `(3..=9, 6..=12)`
        w.spawn_power_pole(6, 9);
        w.pave_landing_zone();
        w.ensure_chunks_around(10, 10, 2);
        w.explore_chunks_around(8, 10, 1);
        w.refresh_power();
        w
    }

    // ---- Capa de Planeta Abierto `32×32` y Losas Industriales FICSIT ----

    /// Garantiza que el `ChunkCoord` indicado haya sido generado determinísticamente si `procedural_planet` está activo.
    pub fn ensure_chunk_generated(&mut self, coord: ChunkCoord) {
        if !self.procedural_planet {
            return;
        }
        if self.generated_chunks.insert(coord) {
            let (gen_chunk, veins) = generate_chunk(self.planet_seed, coord);
            if let Some(existing) = self.chunks.get_mut(&coord) {
                existing.biome = gen_chunk.biome;
                existing.props = gen_chunk.props;
            } else {
                self.chunks.insert(coord, gen_chunk);
            }
            for (vx, vy, kind) in veins {
                if self.vein_stock.get(&(vx, vy)) != Some(&0) {
                    self.resources.entry((vx, vy)).or_insert(kind);
                }
            }
        }
    }

    /// Materializa bajo demanda todos los chunks `32×32` en un radio `radius_chunks` alrededor de `(center_gx, center_gy)`.
    pub fn ensure_chunks_around(&mut self, center_gx: i32, center_gy: i32, radius_chunks: i32) {
        if !self.procedural_planet {
            return;
        }
        let center = ChunkCoord::from_cell(center_gx, center_gy);
        for dy in -radius_chunks..=radius_chunks {
            for dx in -radius_chunks..=radius_chunks {
                self.ensure_chunk_generated(ChunkCoord::new(center.cx + dx, center.cy + dy));
            }
        }
    }

    /// Marca como explorados por el Pionero/Radar los chunks en radio `radius_chunks` alrededor de `(center_gx, center_gy)`.
    pub fn explore_chunks_around(&mut self, center_gx: i32, center_gy: i32, radius_chunks: i32) {
        let center = ChunkCoord::from_cell(center_gx, center_gy);
        for dy in -radius_chunks..=radius_chunks {
            for dx in -radius_chunks..=radius_chunks {
                let c = ChunkCoord::new(center.cx + dx, center.cy + dy);
                self.ensure_chunk_generated(c);
                self.explored_chunks.insert(c);
            }
        }
    }

    #[inline]
    pub fn explored_chunk_count(&self) -> usize {
        self.explored_chunks.len()
    }

    #[inline]
    pub fn is_chunk_explored(&self, coord: ChunkCoord) -> bool {
        !self.procedural_planet || self.explored_chunks.contains(&coord)
    }

    #[inline]
    pub fn biome_at(&self, gx: i32, gy: i32) -> BiomeKind {
        biome_at_cell(self.planet_seed, gx, gy)
    }

    /// Devuelve `true` si la celda `(x, y)` tiene una **Losa Industrial FICSIT** pavimentada.
    #[inline]
    pub fn has_slab(&self, x: i32, y: i32) -> bool {
        let (coord, lx, ly) = split_cell_coord(x, y);
        self.chunks
            .get(&coord)
            .map(|ch| ch.has_slab(lx, ly))
            .unwrap_or(false)
    }

    fn set_slab_raw(&mut self, x: i32, y: i32, paved: bool) -> bool {
        let (coord, lx, ly) = split_cell_coord(x, y);
        let seed = self.planet_seed;
        let ch = self
            .chunks
            .entry(coord)
            .or_insert_with(|| ChunkData::new_empty(coord, biome_at_chunk(seed, coord)));
        ch.set_slab(lx, ly, paved)
    }

    /// Pavimenta la plataforma histórica de aterrizaje `0..30 × 0..20`, dejando descubiertas
    /// las canteras naturales de mineral para que las vetas conserven su lecho geológico.
    pub fn pave_landing_zone(&mut self) {
        for gy in 0..20 {
            for gx in 0..30 {
                let mut near_vein = false;
                'check: for vy in (gy - 1)..=(gy + 1) {
                    for vx in (gx - 1)..=(gx + 1) {
                        if self.resources.contains_key(&(vx, vy)) {
                            near_vein = true;
                            break 'check;
                        }
                    }
                }
                if !near_vein {
                    self.set_slab_raw(gx, gy, true);
                }
            }
        }
    }

    /// Verifica si se puede pavimentar **Losa Industrial FICSIT** en `(x, y)`.
    /// Devuelve `Ok(false)` si ya estaba pavimentada (sin costo), `Ok(true)` si colocaría una nueva losa.
    /// Devuelve el elemento natural/orbital activo en `(x, y)` si la celda no está pavimentada ni ocupada.
    #[inline]
    pub fn prop_at_cell(&self, x: i32, y: i32) -> Option<SurfaceProp> {
        if self.is_occupied(x, y) || self.has_slab(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        let (coord, lx, ly) = split_cell_coord(x, y);
        self.chunks
            .get(&coord)
            .and_then(|ch| ch.prop_at(lx as u8, ly as u8))
    }

    /// Cosecha o despeja un elemento superficial en `(x, y)` y entrega su botín a la Mochila si `grant_loot` es `true`.
    pub fn clear_prop_at_cell(
        &mut self,
        x: i32,
        y: i32,
        grant_loot: bool,
    ) -> Option<(PropKind, ItemBag)> {
        self.ensure_chunk_generated(ChunkCoord::from_cell(x, y));
        let (coord, lx, ly) = split_cell_coord(x, y);
        let prop = self
            .chunks
            .get_mut(&coord)
            .and_then(|ch| ch.clear_prop_at(lx as u8, ly as u8))?;
        let loot = prop.kind.harvest_loot(coord);
        if grant_loot {
            for it in ItemType::ALL {
                let c = loot.get(it);
                if c > 0 {
                    self.backpack.add(it, c);
                }
            }
        }
        Some((prop.kind, loot))
    }

    /// Consulta si `(x, y)` es un objetivo válido para el Láser Extractor del Pionero (`Prop` o `Vein` libre).
    pub fn laser_target_at(&self, x: i32, y: i32) -> Option<LaserTarget> {
        if self.is_occupied(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        if let Some(prop) = self.prop_at_cell(x, y) {
            return Some(LaserTarget::Prop(prop.kind));
        }
        if let Some(vein) = self.resource_at(x, y) {
            return Some(LaserTarget::Vein(vein));
        }
        None
    }

    /// Completa un pulso de extracción del Láser del Pionero sobre `(x, y)` y deposita el botín directamente en la Mochila.
    pub fn harvest_laser_target(&mut self, x: i32, y: i32) -> Option<(LaserTarget, ItemBag)> {
        if self.is_occupied(x, y) || is_ev07_cell(x, y) {
            return None;
        }
        if self.prop_at_cell(x, y).is_some() {
            let (pk, loot) = self.clear_prop_at_cell(x, y, true)?;
            return Some((LaserTarget::Prop(pk), loot));
        }
        if let Some(vein_item) = self.extract_vein_unit(x, y) {
            let mut loot = ItemBag::new();
            loot.add(vein_item, 1);
            self.backpack.add(vein_item, 1);
            return Some((LaserTarget::Vein(vein_item), loot));
        }
        None
    }

    pub fn can_place_slab(&self, x: i32, y: i32, mode: BuildMode) -> Result<bool, PlaceError> {
        if is_ev07_cell(x, y) {
            return Err(PlaceError::ReservedByPod);
        }
        if let Some(prop) = self.prop_at_cell(x, y) {
            if matches!(prop.kind, PropKind::OrbitalWreck | PropKind::MineralBoulder) {
                return Err(PlaceError::BlockedByProp(prop.kind));
            }
        }
        if self.resource_at(x, y).is_some() {
            return Err(PlaceError::CannotPaveVein);
        }
        if self.has_slab(x, y) {
            return Ok(false);
        }
        if mode == BuildMode::Cost {
            let available = self.available_for_build(ItemType::Plate);
            if available < 1 {
                return Err(PlaceError::InsufficientPlates {
                    needed: 1,
                    available,
                });
            }
        }
        Ok(true)
    }

    /// Pavimenta una **Losa Industrial FICSIT** (`1×1`, `1 Placa Fe` en `BuildMode::Cost`) en `(x, y)`.
    /// Se puede pavimentar incluso debajo de cintas o máquinas ya instaladas!
    pub fn place_slab(&mut self, x: i32, y: i32, mode: BuildMode) -> Result<bool, PlaceError> {
        let newly_placed = self.can_place_slab(x, y, mode)?;
        if !newly_placed {
            return Ok(false);
        }
        if mode == BuildMode::Cost {
            let ok = self.spend_item(ItemType::Plate, 1);
            debug_assert!(ok);
        }
        self.ensure_chunk_generated(ChunkCoord::from_cell(x, y));
        // Despejar automáticamente vegetación o afloramientos menores y entregar su biomasa/mena a la Mochila
        if self.prop_at_cell(x, y).is_some() {
            let _ = self.clear_prop_at_cell(x, y, mode == BuildMode::Cost);
        }
        let changed = self.set_slab_raw(x, y, true);
        Ok(changed)
    }

    /// Levanta la **Losa Industrial FICSIT** en `(x, y)` (reembolsando `1 Placa Fe` en `BuildMode::Cost`).
    pub fn remove_slab(&mut self, x: i32, y: i32, mode: BuildMode) -> bool {
        if !self.has_slab(x, y) {
            return false;
        }
        let removed = self.set_slab_raw(x, y, false);
        if removed && mode == BuildMode::Cost {
            self.backpack.add(ItemType::Plate, 1);
        }
        removed
    }

    // ---- Capa de recursos del terreno (vetas) ----

    pub fn set_resource(&mut self, x: i32, y: i32, item: ItemType) {
        self.resources.insert((x, y), item);
        self.vein_stock.remove(&(x, y));
    }

    pub fn remove_resource(&mut self, x: i32, y: i32) -> Option<ItemType> {
        self.vein_stock.insert((x, y), 0);
        self.resources.remove(&(x, y))
    }

    #[inline]
    pub fn resource_at(&self, x: i32, y: i32) -> Option<ItemType> {
        self.resources.get(&(x, y)).copied()
    }

    /// La zona inicial dura varios minutos; los yacimientos remotos son más ricos.
    pub fn initial_vein_amount(&self, x: i32, y: i32) -> u32 {
        let distance = (x as i64 - 10).abs() + (y as i64 - 10).abs();
        let variation = ((x as u64)
            .wrapping_mul(73)
            .wrapping_add((y as u64).wrapping_mul(137))
            .wrapping_add(self.planet_seed)
            % 121) as u32;
        if distance < 40 {
            480 + variation
        } else {
            1200 + distance.min(1000) as u32 * 8 + variation
        }
    }
    pub fn vein_remaining(&self, x: i32, y: i32) -> u32 {
        if !self.resources.contains_key(&(x, y)) {
            return 0;
        }
        self.vein_stock
            .get(&(x, y))
            .copied()
            .unwrap_or_else(|| self.initial_vein_amount(x, y))
    }
    pub fn extract_vein_unit(&mut self, x: i32, y: i32) -> Option<ItemType> {
        let it = self.resource_at(x, y)?;
        let n = self.vein_remaining(x, y);
        if n == 0 {
            return None;
        }
        self.vein_stock.insert((x, y), n - 1);
        if n == 1 {
            self.resources.remove(&(x, y));
        }
        Some(it)
    }
    pub fn set_lab_project(&mut self, id: EntityId, project: Option<TechId>) -> bool {
        if project.map_or(false, |t| !self.research.can_research(t)) {
            return false;
        }
        let Some(lab) = self.labs.get_mut(id) else {
            return false;
        };
        if lab.project != project {
            lab.timer = 0.0;
            lab.project = project;
        }
        true
    }
    pub fn deposit_backpack_to_machine(&mut self, id: EntityId) -> u32 {
        let Some(p) = self.positions.get(id).copied() else {
            return 0;
        };
        let dir = self
            .smelters
            .get(id)
            .map(|m| m.dir)
            .or_else(|| self.assemblers.get(id).map(|m| m.dir))
            .or_else(|| self.depots.get(id).map(|m| m.dir))
            .unwrap_or(Dir::East);
        if self.miners.get(id).is_some() || self.power_poles.get(id).is_some() {
            return 0;
        }
        let mut moved = 0;
        for it in ItemType::ALL {
            let n = self.backpack.get(it).min(80);
            for _ in 0..n {
                if !systems::try_accept_item(self, p.x, p.y, dir, it) {
                    break;
                }
                self.backpack.take(it, 1);
                moved += 1;
            }
        }
        self.refresh_power();
        moved
    }

    // ---- Gestión multi-celda (`Footprint`) e índice espacial ----

    #[inline]
    pub fn footprint_of(&self, id: EntityId) -> Footprint {
        self.footprints.get(id).copied().unwrap_or(Footprint::ONE)
    }

    /// Verifica si el rectángulo `(x .. x+fp.w, y .. y+fp.h)` está completamente libre.
    /// Si invade la cápsula `EV-07` devuelve `Err(PlaceError::ReservedByPod)`.
    /// Si hay alguna estructura ocupando cualquiera de sus celdas, devuelve `Err(PlaceError::Occupied(id))`.
    pub fn check_rect_free(&self, x: i32, y: i32, fp: Footprint) -> Result<(), PlaceError> {
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                let cx = x + dx;
                let cy = y + dy;
                if is_ev07_cell(cx, cy) {
                    return Err(PlaceError::ReservedByPod);
                }
                if let Some(&id) = self.spatial.get(&(cx, cy)) {
                    return Err(PlaceError::Occupied(id));
                }
                if let Some(prop) = self.prop_at_cell(cx, cy) {
                    if matches!(prop.kind, PropKind::OrbitalWreck | PropKind::MineralBoulder) {
                        return Err(PlaceError::BlockedByProp(prop.kind));
                    }
                }
            }
        }
        Ok(())
    }

    fn alloc_footprint(&mut self, x: i32, y: i32, fp: Footprint) -> EntityId {
        // Despawner limpio de cualquier entidad previa solapada en el rectángulo
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                if let Some(&prev) = self.spatial.get(&(x + dx, y + dy)) {
                    self.despawn(prev);
                }
            }
        }
        let id = self.entities.alloc();
        self.positions.insert(id, Position { x, y });
        self.footprints.insert(id, fp);
        self.anchors.insert((x, y), id);
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                self.spatial.insert((x + dx, y + dy), id);
            }
        }
        id
    }

    pub fn despawn(&mut self, id: EntityId) -> bool {
        if !self.entities.is_alive(id) {
            return false;
        }
        let fp = self.footprint_of(id);
        if let Some(pos) = self.positions.remove(id) {
            if self.anchors.get(&(pos.x, pos.y)) == Some(&id) {
                self.anchors.remove(&(pos.x, pos.y));
            }
            for dy in 0..(fp.h as i32) {
                for dx in 0..(fp.w as i32) {
                    if self.spatial.get(&(pos.x + dx, pos.y + dy)) == Some(&id) {
                        self.spatial.remove(&(pos.x + dx, pos.y + dy));
                    }
                }
            }
        }
        self.disabled_entities.remove(&id);
        self.footprints.remove(id);
        self.miners.remove(id);
        self.belts.remove(id);
        self.undergrounds.remove(id);
        self.inserters.remove(id);
        self.smelters.remove(id);
        self.assemblers.remove(id);
        self.splitters.remove(id);
        self.silos.remove(id);
        self.labs.remove(id);
        self.power_poles.remove(id);
        self.coal_generators.remove(id);
        if let Some(dep) = self.depots.remove(id) {
            for it in ItemType::ALL {
                self.backpack.add(it, dep.storage.get(it));
            }
            // Limpiar rutas que apuntaban a esta estación y devolver carga de camiones asociados
            let dep_ids: Vec<EntityId> = self.depots.iter().map(|(did, _)| did).collect();
            for did in dep_ids {
                if let Some(d) = self.depots.get_mut(did) {
                    if d.target_depot == Some(id) {
                        d.target_depot = None;
                    }
                }
            }
            let tr_ids: Vec<EntityId> = self.trucks.iter().map(|(tid, _)| tid).collect();
            for tid in tr_ids {
                let related = self
                    .trucks
                    .get(tid)
                    .map_or(false, |t| t.home_depot == id || t.target_depot == id);
                if related {
                    if let Some(tr) = self.trucks.remove(tid) {
                        for it in ItemType::ALL {
                            let c = tr.cargo.get(it);
                            if c > 0 {
                                if let Some(hd) = self.depots.get_mut(tr.home_depot) {
                                    hd.storage.add(it, c);
                                } else {
                                    self.backpack.add(it, c);
                                }
                            }
                        }
                    }
                    self.entities.free(tid);
                }
            }
        }
        if let Some(tr) = self.trucks.remove(id) {
            for it in ItemType::ALL {
                let n = tr.cargo.get(it);
                if let Some(home) = self.depots.get_mut(tr.home_depot) {
                    home.storage.add(it, n);
                } else {
                    self.backpack.add(it, n);
                }
            }
        }
        self.entities.free(id)
    }

    /// Elimina la estructura que cubre `(x, y)` (aunque `(x, y)` no sea su esquina superior-izquierda).
    pub fn despawn_at(&mut self, x: i32, y: i32) -> Option<EntityId> {
        let id = self.entity_at(x, y)?;
        self.despawn(id);
        Some(id)
    }

    // ---- Helpers directos de construcción ----

    pub fn spawn_miner(&mut self, x: i32, y: i32, interval: f32, output: ItemType) -> EntityId {
        self.spawn_miner_dir(x, y, Dir::East, interval, output)
    }

    pub fn spawn_miner_dir(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        interval: f32,
        output: ItemType,
    ) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.miners.insert(
            id,
            Miner {
                dir,
                timer: 0.0,
                interval,
                output,
            },
        );
        id
    }

    pub fn spawn_belt(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.belts.insert(
            id,
            Belt {
                dir,
                item: None,
                progress: 0.0,
            },
        );
        id
    }

    pub fn spawn_underground(&mut self, x: i32, y: i32, dir: Dir, is_exit: bool) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.undergrounds.insert(
            id,
            UndergroundBelt {
                dir,
                is_exit,
                item: None,
                progress: 0.0,
            },
        );
        id
    }

    pub fn spawn_inserter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        filter: Option<ItemType>,
    ) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.inserters.insert(
            id,
            Inserter {
                dir,
                held: None,
                swing: 0.0,
                speed: DEFAULT_INSERTER_SPEED,
                filter,
            },
        );
        id
    }

    /// Crea una Fundición 2×2 anclada en `(x, y)` cubriendo `(x..x+2, y..y+2)` en modo `Auto`.
    pub fn spawn_smelter(&mut self, x: i32, y: i32, dir: Dir, craft_time: f32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.smelters.insert(
            id,
            Smelter {
                dir,
                mode: SmelterMode::Auto,
                active_ore: None,
                timer: 0.0,
                craft_time,
                input_ore: 0,
                output_plates: 0,
                out_toggle: 0,
            },
        );
        id
    }

    /// Crea una Ensambladora Mk.1 (`2×2`) anclada en `(x, y)` con la receta `recipe`.
    pub fn spawn_assembler(&mut self, x: i32, y: i32, dir: Dir, recipe: RecipeId) -> EntityId {
        self.spawn_assembler_tier(x, y, 1, dir, recipe)
    }

    /// Crea una Ensambladora Industrial de nivel `tier` (`1`=`2×2`, `2`=`3×3`, `3`=`4×4`).
    pub fn spawn_assembler_tier(
        &mut self,
        x: i32,
        y: i32,
        tier: u8,
        dir: Dir,
        recipe: RecipeId,
    ) -> EntityId {
        let fp = Footprint::for_tier(tier);
        let id = self.alloc_footprint(x, y, fp);
        self.assemblers.insert(
            id,
            Assembler {
                tier: tier.max(1),
                dir,
                recipe,
                timer: 0.0,
                in_a: 0,
                in_b: 0,
                in_c: 0,
                out_count: 0,
                out_toggle: 0,
            },
        );
        id
    }

    /// Crea un Splitter direccional 1×1 en `(x, y)`.
    pub fn spawn_splitter(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.splitters.insert(
            id,
            Splitter {
                dir,
                buffer: None,
                rr_index: 0,
                filter_left: None,
            },
        );
        id
    }

    pub fn spawn_silo(&mut self, x: i32, y: i32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.silos.insert(id, Silo::default());
        id
    }

    pub fn spawn_lab(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.labs.insert(
            id,
            Lab {
                dir,
                project: None,
                modules: 0,
                timer: 0.0,
                research_time: DEFAULT_LAB_RESEARCH_TIME,
            },
        );
        id
    }

    pub fn spawn_power_pole(&mut self, x: i32, y: i32) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::ONE);
        self.power_poles.insert(id, PowerPole);
        id
    }

    pub fn spawn_coal_generator(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.coal_generators.insert(id, CoalGenerator::new(dir));
        id
    }

    pub fn spawn_depot(&mut self, x: i32, y: i32, dir: Dir) -> EntityId {
        let id = self.alloc_footprint(x, y, Footprint::TWO);
        self.depots.insert(id, Depot::new(dir));
        id
    }

    // ---- Helpers validados para construcción interactiva ----

    pub fn try_spawn_miner(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        interval: f32,
        fallback_output: ItemType,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        let output = match (self.require_veins, self.resource_at(x, y)) {
            (true, Some(v)) => v,
            (true, None) => return Err(PlaceError::MissingResourceVein),
            (false, Some(v)) => v,
            (false, None) => fallback_output,
        };
        Ok(self.spawn_miner_dir(x, y, dir, interval, output))
    }

    pub fn try_spawn_belt(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_belt(x, y, dir))
    }

    /// Infiera estilo Factorio si una nueva Cinta Subterránea en `(x, y)` con dirección `dir`
    /// debe colocarse automáticamente como Salida (`true`) porque aguas arriba hay una Entrada libre sin pareja.
    pub fn infer_underground_is_exit(&self, x: i32, y: i32, dir: Dir) -> bool {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let sx = x - dx * dist;
            let sy = y - dy * dist;
            if let Some(uid) = self.underground_at(sx, sy) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if ug.is_exit {
                            return false;
                        }
                        // Hay una entrada aguas arriba; si aún no tiene salida más cercana, emparejamos!
                        return self
                            .find_underground_exit(Position { x: sx, y: sy }, dir)
                            .is_none();
                    }
                }
            }
        }
        false
    }

    pub fn try_spawn_underground(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        is_exit: bool,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_underground(x, y, dir, is_exit))
    }

    pub fn try_spawn_inserter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        filter: Option<ItemType>,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_inserter(x, y, dir, filter))
    }

    pub fn try_spawn_smelter(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        craft_time: f32,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_smelter(x, y, dir, craft_time))
    }

    pub fn try_spawn_assembler(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
        recipe: RecipeId,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_assembler(x, y, dir, recipe))
    }

    pub fn try_spawn_splitter(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_splitter(x, y, dir))
    }

    pub fn try_spawn_silo(&mut self, x: i32, y: i32) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_silo(x, y))
    }

    pub fn try_spawn_lab(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_lab(x, y, dir))
    }

    pub fn try_spawn_power_pole(&mut self, x: i32, y: i32) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::ONE)?;
        Ok(self.spawn_power_pole(x, y))
    }

    pub fn try_spawn_coal_generator(
        &mut self,
        x: i32,
        y: i32,
        dir: Dir,
    ) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_coal_generator(x, y, dir))
    }

    /// El muelle deja libres las dos cintas frontales; busca una plaza alternativa si hay obstáculos.
    pub fn truck_dock(&self, id: EntityId) -> Option<(i32, i32)> {
        let p = *self.positions.get(id)?;
        let d = self.depots.get(id)?;
        let primary = systems::depot_dock_cell(p, d.dir);
        let candidates = [
            primary,
            (p.x + 3, p.y),
            (p.x + 3, p.y + 1),
            (p.x, p.y + 3),
            (p.x + 1, p.y + 3),
            (p.x - 2, p.y + 1),
            (p.x - 2, p.y),
            (p.x + 1, p.y - 2),
            (p.x, p.y - 2),
        ];
        candidates.into_iter().find(|&(x, y)| {
            !self.is_occupied(x, y) && !is_ev07_cell(x, y) && self.prop_at_cell(x, y).is_none()
        })
    }
    pub fn depot_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.depots.get(id).is_some())
    }
    pub fn try_spawn_depot(&mut self, x: i32, y: i32, dir: Dir) -> Result<EntityId, PlaceError> {
        self.check_rect_free(x, y, Footprint::TWO)?;
        Ok(self.spawn_depot(x, y, dir))
    }
    pub fn set_depot_target(&mut self, home: EntityId, target: EntityId) -> bool {
        if home == target || self.depots.get(home).is_none() || self.depots.get(target).is_none() {
            return false;
        }
        let d = self.depots.get_mut(home).unwrap();
        d.role = DepotRole::Send;
        d.target_depot = Some(target);
        let d = self.depots.get_mut(target).unwrap();
        d.role = DepotRole::Receive;
        d.target_depot = None;
        true
    }
    /// A* borné, déterministe; coûts entiers, chaussées privilégiées. Aucune téléportation en cas d'échec.
    pub fn compute_truck_route(&self, start: (i32, i32), goal: (i32, i32)) -> Vec<(f32, f32)> {
        use std::cmp::Reverse;
        use std::collections::BinaryHeap;
        let minx = start.0.min(goal.0).saturating_sub(24);
        let maxx = start.0.max(goal.0).saturating_add(24);
        let miny = start.1.min(goal.1).saturating_sub(24);
        let maxy = start.1.max(goal.1).saturating_add(24);
        let heuristic = |p: (i32, i32)| (p.0.abs_diff(goal.0) + p.1.abs_diff(goal.1)) * 7;
        let mut open = BinaryHeap::new();
        let mut cost = BTreeMap::new();
        let mut prev = BTreeMap::new();
        cost.insert(start, 0u32);
        open.push(Reverse((heuristic(start), 0u32, start)));
        for _ in 0..50000 {
            let Some(Reverse((_, g, p))) = open.pop() else {
                break;
            };
            if cost.get(&p) != Some(&g) {
                continue;
            }
            if p == goal {
                let mut path = vec![p];
                let mut c = p;
                while c != start {
                    c = prev[&c];
                    path.push(c);
                }
                path.reverse();
                return path
                    .into_iter()
                    .skip(1)
                    .map(|(x, y)| (x as f32 + 0.5, y as f32 + 0.5))
                    .collect();
            }
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let n = (p.0 + dx, p.1 + dy);
                if n.0 < minx || n.0 > maxx || n.1 < miny || n.1 > maxy {
                    continue;
                }
                if self.is_occupied(n.0, n.1)
                    || is_ev07_cell(n.0, n.1)
                    || self.prop_at_cell(n.0, n.1).is_some()
                {
                    continue;
                }
                let ng = g + if self.has_slab(n.0, n.1) { 7 } else { 10 };
                if ng < *cost.get(&n).unwrap_or(&u32::MAX) {
                    cost.insert(n, ng);
                    prev.insert(n, p);
                    open.push(Reverse((ng + heuristic(n), ng, n)));
                }
            }
        }
        Vec::new()
    }

    // ---- Investigación Tecnológica (EV-07 + Laboratorios Modulares) y Mejora Mk.2 ----

    /// Sincroniza efectos globales permanentes cuando se desbloquean tecnologías.
    pub fn sync_tech_effects(&mut self) {
        if self.research.is_unlocked(TechId::LogisticNetwork) {
            self.logistic_network_unlocked = true;
        }
    }

    /// Registra `1` punto de análisis (`Módulo Mk.1` consumido) y aplica los efectos de desbloqueo.
    pub fn advance_research_point(&mut self) -> Option<TechId> {
        let unlocked = self.research.add_research_point();
        self.sync_tech_effects();
        unlocked
    }

    /// Carga `Módulos de Telemetría Mk.1` desde la Mochila del Ingeniero directamente a la cápsula `EV-07`.
    pub fn deposit_backpack_to_pod(&mut self) -> u32 {
        let free = LAB_MAX_MODULES.saturating_sub(self.pod_lab.modules) as u32;
        if free == 0 {
            return 0;
        }
        let got = self.backpack.take(ItemType::Circuit, free);
        self.pod_lab.modules = self.pod_lab.modules.saturating_add(got as u8);
        got
    }

    /// Carga `Módulos de Telemetría Mk.1` desde la Mochila del Ingeniero hacia un `Laboratorio Modular 2×2`.
    pub fn deposit_backpack_to_lab(&mut self, id: EntityId) -> u32 {
        let Some(lab) = self.labs.get(id).copied() else {
            return 0;
        };
        let free = LAB_MAX_MODULES.saturating_sub(lab.modules) as u32;
        if free == 0 {
            return 0;
        }
        let got = self.backpack.take(ItemType::Circuit, free);
        if got > 0 {
            if let Some(lm) = self.labs.get_mut(id) {
                lm.modules = lm.modules.saturating_add(got as u8);
            }
        }
        got
    }

    /// Reclama todo el contenido restante de la Bodega de Emergencia de `EV-07` hacia la Mochila del Ingeniero.
    pub fn claim_pod_cargo(&mut self) -> u32 {
        let mut total = 0u32;
        for it in ItemType::ALL {
            let c = self.pod_cargo.get(it);
            if c > 0 {
                self.pod_cargo.set(it, 0);
                self.backpack.add(it, c);
                total = total.saturating_add(c);
            }
        }
        total
    }

    /// Cuántas unidades de `recipe` puede encolar ahora mismo el Pionero con sus recursos disponibles.
    pub fn max_hand_craftable(&self, recipe: HandRecipeId) -> u32 {
        let def = recipe.def();
        let mut max_n = u32::MAX;
        for &(it, amt) in def.inputs {
            if amt == 0 {
                continue;
            }
            let avail = self.available_for_build(it);
            max_n = max_n.min(avail / (amt as u32));
        }
        if max_n == u32::MAX {
            0
        } else {
            max_n
        }
    }

    /// Planifica de forma transaccional: reserva materias primas y crea pasos previos reales.
    fn smart_plan(&self, recipe: HandRecipeId) -> Option<(ItemBag, Vec<HandCraftJob>)> {
        fn need(
            it: ItemType,
            n: u32,
            stock: &mut ItemBag,
            made: &mut ItemBag,
            used: &mut ItemBag,
            jobs: &mut Vec<HandCraftJob>,
            depth: u8,
        ) -> Option<()> {
            if depth > 8 {
                return None;
            }
            let n = n - made.take(it, n);
            let got = stock.take(it, n);
            used.add(it, got);
            let mut missing = n - got;
            while missing > 0 {
                let r = (0..6)
                    .filter_map(HandRecipeId::from_index)
                    .find(|r| r.def().output.0 == it)?;
                for &(input, amount) in r.def().inputs {
                    need(input, amount as u32, stock, made, used, jobs, depth + 1)?;
                }
                jobs.push(HandCraftJob {
                    recipe: r,
                    count: 1,
                    is_intermediate: true,
                    staged: true,
                });
                made.add(it, r.def().output.1 as u32);
                missing -= made.take(it, missing);
            }
            Some(())
        }
        let mut stock = ItemBag::new();
        for it in ItemType::ALL {
            stock.set(it, self.available_for_build(it));
        }
        let mut made = ItemBag::new();
        let mut used = ItemBag::new();
        let mut jobs = Vec::new();
        for &(it, n) in recipe.def().inputs {
            need(it, n as u32, &mut stock, &mut made, &mut used, &mut jobs, 0)?;
        }
        jobs.push(HandCraftJob {
            recipe,
            count: 1,
            is_intermediate: false,
            staged: true,
        });
        Some((used, jobs))
    }
    pub fn max_smart_craftable(&self, recipe: HandRecipeId) -> u32 {
        // La interfaz ofrece una creación por clic, sin cantidades ambiguas.
        u32::from(self.smart_plan(recipe).is_some())
    }
    pub fn enqueue_hand_craft_smart(&mut self, recipe: HandRecipeId, qty: u16) -> u16 {
        let mut done = 0;
        for _ in 0..qty.min(100) {
            let Some((used, jobs)) = self.smart_plan(recipe) else {
                break;
            };
            for it in ItemType::ALL {
                let n = used.get(it);
                if n > 0 {
                    let ok = self.spend_item(it, n);
                    debug_assert!(ok);
                    self.hand_craft.staging.add(it, n);
                }
            }
            self.hand_craft.queue.extend(jobs);
            done += 1;
        }
        done
    }

    /// Encola hasta `qty` lotes en el Taller Portátil del Pionero, descontando los materiales al instante.
    pub fn enqueue_hand_craft(&mut self, recipe: HandRecipeId, qty: u16) -> u16 {
        if qty == 0 {
            return 0;
        }
        let possible = self.max_hand_craftable(recipe).min(qty as u32) as u16;
        if possible == 0 {
            return 0;
        }
        let def = recipe.def();
        for &(it, amt) in def.inputs {
            let need = (amt as u32) * (possible as u32);
            let ok = self.spend_item(it, need);
            debug_assert!(ok);
        }
        if let Some(last) = self.hand_craft.queue.last_mut() {
            if last.recipe == recipe && !last.staged {
                last.count = last.count.saturating_add(possible);
                return possible;
            }
        }
        self.hand_craft.queue.push(HandCraftJob {
            recipe,
            count: possible,
            is_intermediate: false,
            staged: false,
        });
        possible
    }

    /// Cancela `1` unidad (o todo el lote si `cancel_all` es `true`) en la ranura `slot_idx` de la cola manual,
    /// reembolsando el 100 % de sus materias primas a la Mochila.
    pub fn cancel_hand_craft(&mut self, slot_idx: usize, cancel_all: bool) -> u16 {
        if slot_idx >= self.hand_craft.queue.len() {
            return 0;
        }
        let job = self.hand_craft.queue[slot_idx];
        if job.staged {
            let n = self
                .hand_craft
                .queue
                .iter()
                .filter(|j| j.staged)
                .map(|j| j.count as u32)
                .sum::<u32>();
            self.hand_craft.queue.retain(|j| !j.staged);
            for it in ItemType::ALL {
                self.backpack
                    .add(it, self.hand_craft.staging.take(it, u32::MAX));
            }
            self.hand_craft.timer = 0.0;
            return n.min(u16::MAX as u32) as u16;
        }
        let to_cancel = if cancel_all {
            job.count
        } else {
            1.min(job.count)
        };
        if to_cancel == 0 {
            return 0;
        }
        let def = job.recipe.def();
        for &(it, amt) in def.inputs {
            self.backpack.add(it, (amt as u32) * (to_cancel as u32));
        }
        if to_cancel >= job.count {
            self.hand_craft.queue.remove(slot_idx);
            if slot_idx == 0 {
                self.hand_craft.timer = 0.0;
            }
        } else {
            self.hand_craft.queue[slot_idx].count -= to_cancel;
        }
        to_cancel
    }

    /// Avanza el Taller Portátil del Pionero (`dt` segundos).
    pub fn hand_craft_tick(&mut self, dt: f32) {
        if self.hand_craft.queue.is_empty() || dt <= 0.0 {
            return;
        }
        self.hand_craft.timer += dt;
        while let Some(front) = self.hand_craft.queue.first().copied() {
            let def = front.recipe.def();
            let ct = def.craft_time.max(0.05);
            if self.hand_craft.timer + 1e-6 < ct {
                break;
            }
            self.hand_craft.timer = (self.hand_craft.timer - ct).max(0.0);
            let (out_item, out_cnt) = def.output;
            if front.staged {
                for &(it, n) in def.inputs {
                    self.hand_craft.staging.take(it, n as u32);
                }
            }
            if front.is_intermediate {
                self.hand_craft.staging.add(out_item, out_cnt as u32);
            } else {
                self.backpack.add(out_item, out_cnt as u32);
            }
            self.hand_craft.completed_seq = self.hand_craft.completed_seq.wrapping_add(1);
            self.hand_craft.last_completed = Some((out_item, out_cnt));
            if front.count <= 1 {
                self.hand_craft.queue.remove(0);
                if self.hand_craft.queue.is_empty() {
                    self.hand_craft.timer = 0.0;
                    for it in ItemType::ALL {
                        self.backpack
                            .add(it, self.hand_craft.staging.take(it, u32::MAX));
                    }
                    break;
                }
            } else {
                self.hand_craft.queue[0].count -= 1;
            }
        }
    }

    /// Carga `Carbón Antracita` (o `Xeno-Madera` si no hay carbón) desde la Mochila hacia un `Generador Térmico 2×2`.
    pub fn deposit_backpack_to_generator(&mut self, id: EntityId) -> u32 {
        let Some(gen) = self.coal_generators.get(id).copied() else {
            return 0;
        };
        let free_coal = COAL_GEN_MAX_COAL.saturating_sub(gen.coal) as u32;
        if free_coal > 0 && self.backpack.get(ItemType::Coal) > 0 {
            let got = self.backpack.take(ItemType::Coal, free_coal);
            if got > 0 {
                if let Some(gm) = self.coal_generators.get_mut(id) {
                    gm.coal = gm.coal.saturating_add(got as u8);
                }
                self.refresh_power();
                return got;
            }
        }
        let free_wood = COAL_GEN_MAX_WOOD.saturating_sub(gen.wood) as u32;
        if free_wood > 0 && self.backpack.get(ItemType::Wood) > 0 {
            let got = self.backpack.take(ItemType::Wood, free_wood);
            if got > 0 {
                if let Some(gm) = self.coal_generators.get_mut(id) {
                    gm.wood = gm.wood.saturating_add(got as u8);
                }
                self.refresh_power();
                return got;
            }
        }
        0
    }

    /// Amplía en sitio una Ensambladora `Mk.1 (2×2)` a `Mk.2 (3×3 · 1.5× velocidad)`.
    pub fn upgrade_assembler_mk2(
        &mut self,
        id: EntityId,
        mode: BuildMode,
    ) -> Result<(), PlaceError> {
        let Some(mut asm) = self.assemblers.get(id).copied() else {
            return Ok(());
        };
        if asm.tier >= 2 {
            return Ok(());
        }
        if mode == BuildMode::Cost && !self.research.is_unlocked(TechId::AssemblerMk2) {
            return Err(PlaceError::TechLocked(TechId::AssemblerMk2));
        }
        let Some(anchor) = self.positions.get(id).copied() else {
            return Ok(());
        };
        let fp3 = Footprint::THREE;
        for dy in 0..(fp3.h as i32) {
            for dx in 0..(fp3.w as i32) {
                let cx = anchor.x + dx;
                let cy = anchor.y + dy;
                if is_ev07_cell(cx, cy) {
                    return Err(PlaceError::ReservedByPod);
                }
                if let Some(&occ) = self.spatial.get(&(cx, cy)) {
                    if occ != id {
                        return Err(PlaceError::Occupied(occ));
                    }
                }
            }
        }
        if mode == BuildMode::Cost {
            for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                let available = self.available_for_build(item);
                if available < amount {
                    if item == ItemType::Plate {
                        return Err(PlaceError::InsufficientPlates {
                            needed: amount,
                            available,
                        });
                    } else {
                        return Err(PlaceError::InsufficientResource {
                            item,
                            needed: amount,
                            available,
                        });
                    }
                }
            }
            for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                let ok = self.spend_item(item, amount);
                debug_assert!(ok);
            }
        }
        self.footprints.insert(id, fp3);
        for dy in 0..(fp3.h as i32) {
            for dx in 0..(fp3.w as i32) {
                self.spatial.insert((anchor.x + dx, anchor.y + dy), id);
            }
        }
        asm.tier = 2;
        self.assemblers.insert(id, asm);
        Ok(())
    }

    // ---- Sistema de construcción unificado + Economía Progresiva (Mochila -> Red de Silos) ----

    /// Suma determinista de cualquier `ItemType` almacenado en todos los Silos del mapa.
    pub fn total_item_in_silos(&self, item: ItemType) -> u32 {
        let mut sum = 0u32;
        for &id in self.anchors.values() {
            if let Some(s) = self.silos.get(id) {
                sum = sum.saturating_add(s.count_of(item));
            }
        }
        sum
    }

    /// Suma determinista de todas las Placas de Hierro en Silos.
    pub fn total_plates_in_silos(&self) -> u32 {
        self.total_item_in_silos(ItemType::Plate)
    }

    /// Suma determinista de todo el Mineral de Hierro en Silos.
    pub fn total_ore_in_silos(&self) -> u32 {
        self.total_item_in_silos(ItemType::Ore)
    }

    /// Cantidad de `item` disponible para construir ahora mismo:
    /// - Siempre incluye la **Mochila del Ingeniero** (`self.backpack`).
    /// - Si `logistic_network_unlocked == true`, suma además todos los Silos del mapa.
    pub fn available_for_build(&self, item: ItemType) -> u32 {
        let bag = self.backpack.get(item);
        if self.logistic_network_unlocked {
            bag.saturating_add(self.total_item_in_silos(item))
        } else {
            bag
        }
    }

    /// Descuenta `amount` de `item` (primero de `backpack`, y si `logistic_network_unlocked`, del resto de Silos).
    pub fn spend_item(&mut self, item: ItemType, amount: u32) -> bool {
        if amount == 0 {
            return true;
        }
        if self.available_for_build(item) < amount {
            return false;
        }
        let from_bag = self.backpack.take(item, amount);
        let mut rem = amount - from_bag;
        if rem > 0 && self.logistic_network_unlocked {
            let silo_ids: Vec<EntityId> = self
                .anchors
                .values()
                .copied()
                .filter(|&id| self.silos.get(id).is_some())
                .collect();
            for id in silo_ids {
                if rem == 0 {
                    break;
                }
                if let Some(s) = self.silos.get_mut(id) {
                    rem -= s.take_item(item, rem);
                }
            }
        }
        rem == 0
    }

    /// Reembolsa `amount` de `item` (a Silos si `logistic_network_unlocked` y hay alguno; si no, directo a la Mochila).
    pub fn refund_item(&mut self, item: ItemType, amount: u32) {
        if amount == 0 {
            return;
        }
        if self.logistic_network_unlocked {
            for &id in self.anchors.values() {
                if let Some(s) = self.silos.get_mut(id) {
                    s.add_item(item, amount);
                    return;
                }
            }
        }
        self.backpack.add(item, amount);
    }

    /// Compatibilidad directa para gastar Placas de Hierro.
    pub fn spend_plates(&mut self, amount: u32) -> bool {
        self.spend_item(ItemType::Plate, amount)
    }

    /// Compatibilidad directa para reembolsar Placas de Hierro.
    pub fn refund_plates(&mut self, amount: u32) -> bool {
        if amount == 0 {
            return true;
        }
        self.refund_item(ItemType::Plate, amount);
        true
    }

    /// Recoge productos/materiales almacenados en `id` (`Silo`, `Fundición`, `Ensambladora`, `Cinta`)
    /// hacia la **Mochila del Ingeniero**, devolviendo el número total de ítems transferidos.
    pub fn collect_entity_to_backpack(&mut self, id: EntityId) -> u32 {
        let mut moved = 0u32;
        if let Some(dep) = self.depots.get_mut(id) {
            for it in ItemType::ALL {
                let n = dep.storage.take(it, u32::MAX);
                self.backpack.add(it, n);
                moved += n;
            }
            return moved;
        }
        if let Some(silo) = self.silos.get_mut(id) {
            for it in ItemType::ALL {
                let c = silo.count_of(it);
                if c > 0 {
                    let got = silo.take_item(it, c);
                    self.backpack.add(it, got);
                    moved = moved.saturating_add(got);
                }
            }
            return moved;
        }
        if let Some(sm) = self.smelters.get_mut(id) {
            if sm.output_plates > 0 {
                let out_it = sm.current_output_item();
                let n = sm.output_plates as u32;
                sm.output_plates = 0;
                if sm.mode == SmelterMode::Auto && sm.input_ore == 0 && sm.timer <= 0.0001 {
                    sm.active_ore = None;
                }
                self.backpack.add(out_it, n);
                return n;
            }
            return 0;
        }
        if let Some(asm) = self.assemblers.get_mut(id) {
            if asm.out_count > 0 {
                let out_it = asm.recipe.def().output.0;
                let n = asm.out_count as u32;
                asm.out_count = 0;
                self.backpack.add(out_it, n);
                return n;
            }
            return 0;
        }
        if let Some(b) = self.belts.get_mut(id) {
            if let Some(it) = b.item.take() {
                b.progress = 0.0;
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(ug) = self.undergrounds.get_mut(id) {
            if let Some(it) = ug.item.take() {
                ug.progress = 0.0;
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(lab) = self.labs.get_mut(id) {
            if lab.modules > 0 {
                let n = lab.modules as u32;
                lab.modules = 0;
                lab.timer = 0.0;
                self.backpack.add(ItemType::Circuit, n);
                return n;
            }
        }
        if let Some(gen) = self.coal_generators.get_mut(id) {
            let coal = gen.coal as u32;
            let wood = gen.wood as u32;
            gen.coal = 0;
            gen.wood = 0;
            self.backpack.add(ItemType::Coal, coal);
            self.backpack.add(ItemType::Wood, wood);
            self.refresh_power();
            return coal + wood;
        }
        if let Some(ins) = self.inserters.get_mut(id) {
            if let Some(it) = ins.held.take() {
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(sp) = self.splitters.get_mut(id) {
            if let Some(it) = sp.buffer.take() {
                self.backpack.add(it, 1);
                return 1;
            }
        }
        0
    }

    /// Recoge todos los productos disponibles en un radio `radius` alrededor de `(gx, gy)` hacia la Mochila (`[G]`).
    pub fn collect_nearby_to_backpack(&mut self, gx: i32, gy: i32, radius: i32) -> u32 {
        let mut ids: Vec<EntityId> = Vec::new();
        let mut near_ev07 = false;
        for y in (gy - radius)..=(gy + radius) {
            for x in (gx - radius)..=(gx + radius) {
                if is_ev07_cell(x, y) {
                    near_ev07 = true;
                }
                if let Some(id) = self.entity_at(x, y) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        let mut total = 0u32;
        if near_ev07 && !self.pod_cargo.is_empty() {
            total = total.saturating_add(self.claim_pod_cargo());
        }
        for id in ids {
            // En barrido por cercanía recogemos de Silos, Fundiciones y Ensambladoras (sin vaciar cintas por accidente)
            if self.depots.get(id).is_some()
                || self.silos.get(id).is_some()
                || self.smelters.get(id).is_some()
                || self.assemblers.get(id).is_some()
            {
                total = total.saturating_add(self.collect_entity_to_backpack(id));
            }
        }
        total
    }

    /// Cambia el modo metalúrgico de una Fundición 2×2 devolviendo a la Mochila cualquier lote incompatible.
    pub fn set_smelter_mode(&mut self, id: EntityId, new_mode: SmelterMode) {
        let Some(mut sm) = self.smelters.get(id).copied() else {
            return;
        };
        if sm.mode == new_mode {
            return;
        }
        let incompatible = match (new_mode, sm.active_ore) {
            (SmelterMode::Iron, Some(ItemType::CopperOre)) => true,
            (SmelterMode::Copper, Some(ItemType::Ore)) => true,
            _ => false,
        };
        if incompatible {
            if let Some(ore) = sm.active_ore {
                if sm.input_ore > 0 {
                    self.backpack.add(ore, sm.input_ore as u32);
                }
                if sm.output_plates > 0 {
                    self.backpack
                        .add(sm.current_output_item(), sm.output_plates as u32);
                }
            }
            sm.input_ore = 0;
            sm.output_plates = 0;
            sm.timer = 0.0;
            sm.active_ore = None;
        }
        sm.mode = new_mode;
        if sm.input_ore == 0 && sm.output_plates == 0 && sm.mode == SmelterMode::Auto {
            sm.active_ore = None;
        }
        self.smelters.insert(id, sm);
    }

    /// Cambia la receta de una Ensambladora devolviendo íntegramente a la Mochila sus insumos/salidas previos.
    pub fn set_assembler_recipe(&mut self, id: EntityId, new_recipe: RecipeId) {
        let Some(mut asm) = self.assemblers.get(id).copied() else {
            return;
        };
        if asm.recipe == new_recipe {
            return;
        }
        let old_def = asm.recipe.def();
        if asm.in_a > 0 {
            if let Some(&(it, _)) = old_def.inputs.first() {
                self.backpack.add(it, asm.in_a as u32);
            }
        }
        if asm.in_b > 0 {
            if let Some(&(it, _)) = old_def.inputs.get(1) {
                self.backpack.add(it, asm.in_b as u32);
            }
        }
        if asm.in_c > 0 {
            if let Some(&(it, _)) = old_def.inputs.get(2) {
                self.backpack.add(it, asm.in_c as u32);
            }
        }
        if asm.out_count > 0 {
            self.backpack.add(old_def.output.0, asm.out_count as u32);
        }
        asm.recipe = new_recipe;
        asm.timer = 0.0;
        asm.in_a = 0;
        asm.in_b = 0;
        asm.in_c = 0;
        asm.out_count = 0;
        self.assemblers.insert(id, asm);
    }

    /// Devuelve el tipo de estructura viva asociada a `id`.
    pub fn kind_of(&self, id: EntityId) -> Option<BuildKind> {
        if !self.entities.is_alive(id) {
            return None;
        }
        if self.belts.get(id).is_some() {
            Some(BuildKind::Belt)
        } else if self.undergrounds.get(id).is_some() {
            Some(BuildKind::Underground)
        } else if self.inserters.get(id).is_some() {
            Some(BuildKind::Inserter)
        } else if self.miners.get(id).is_some() {
            Some(BuildKind::Miner)
        } else if self.smelters.get(id).is_some() {
            Some(BuildKind::Smelter)
        } else if self.assemblers.get(id).is_some() {
            Some(BuildKind::Assembler)
        } else if self.splitters.get(id).is_some() {
            Some(BuildKind::Splitter)
        } else if self.silos.get(id).is_some() {
            Some(BuildKind::Silo)
        } else if self.labs.get(id).is_some() {
            Some(BuildKind::Lab)
        } else if self.power_poles.get(id).is_some() {
            Some(BuildKind::PowerPole)
        } else if self.coal_generators.get(id).is_some() {
            Some(BuildKind::CoalGenerator)
        } else if self.depots.get(id).is_some() {
            Some(BuildKind::Depot)
        } else {
            None
        }
    }

    /// Valida sin mutar si se puede colocar `kind` en `(x, y)` con dirección `dir` y `mode`.
    /// Permite reorientar gratuitamente cintas, cintas subterráneas o brazos existentes.
    pub fn can_build(
        &self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        mode: BuildMode,
    ) -> Result<(), PlaceError> {
        if kind == BuildKind::Belt {
            if let Some(bid) = self.belt_at(x, y) {
                if self.belts.get(bid).map(|b| b.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(bid));
            }
        } else if kind == BuildKind::Underground {
            if let Some(uid) = self.underground_at(x, y) {
                if self.undergrounds.get(uid).map(|u| u.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(uid));
            }
        } else if kind == BuildKind::Inserter {
            if let Some(iid) = self.inserter_at(x, y) {
                if self.inserters.get(iid).map(|ins| ins.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(iid));
            }
        }
        if mode == BuildMode::Cost
            && kind == BuildKind::Lab
            && !self.research.is_unlocked(TechId::ModularLabs)
        {
            return Err(PlaceError::TechLocked(TechId::ModularLabs));
        }
        self.check_rect_free(x, y, kind.footprint())?;
        if kind == BuildKind::Miner && self.require_veins && self.resource_at(x, y).is_none() {
            return Err(PlaceError::MissingResourceVein);
        }
        if mode == BuildMode::Cost {
            // Poste Eléctrico temprano: acepta `2 Placa Fe + 2 Placa Cu` O `2 Xeno-Madera + 2 Bobinas Cu` (estilo Factorio)
            if kind == BuildKind::PowerPole
                && self.available_for_build(ItemType::Wood) >= 2
                && self.available_for_build(ItemType::CopperWire) >= 2
                && (self.available_for_build(ItemType::Plate) < 2
                    || self.available_for_build(ItemType::CopperPlate) < 2)
            {
                return Ok(());
            }
            for &CostEntry { item, amount } in kind.build_costs() {
                let available = self.available_for_build(item);
                if available < amount {
                    if item == ItemType::Plate {
                        return Err(PlaceError::InsufficientPlates {
                            needed: amount,
                            available,
                        });
                    } else {
                        return Err(PlaceError::InsufficientResource {
                            item,
                            needed: amount,
                            available,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    /// Coloca `kind` validando colisiones, vetas y costos; si es cinta, subterránea o brazo
    /// sobre el mismo tipo con distinta orientación, gira en el sitio sin costo.
    pub fn build_structure(
        &mut self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        mode: BuildMode,
    ) -> Result<EntityId, PlaceError> {
        self.can_build(kind, x, y, dir, mode)?;

        if kind == BuildKind::Belt {
            if let Some(bid) = self.belt_at(x, y) {
                if let Some(b) = self.belts.get_mut(bid) {
                    b.dir = dir;
                }
                return Ok(bid);
            }
        } else if kind == BuildKind::Underground {
            if let Some(uid) = self.underground_at(x, y) {
                let is_exit = self.infer_underground_is_exit(x, y, dir);
                if let Some(u) = self.undergrounds.get_mut(uid) {
                    u.dir = dir;
                    u.is_exit = is_exit;
                }
                return Ok(uid);
            }
        } else if kind == BuildKind::Inserter {
            if let Some(iid) = self.inserter_at(x, y) {
                if let Some(ins) = self.inserters.get_mut(iid) {
                    ins.dir = dir;
                }
                return Ok(iid);
            }
        }

        if mode == BuildMode::Cost {
            if kind == BuildKind::PowerPole
                && self.available_for_build(ItemType::Wood) >= 2
                && self.available_for_build(ItemType::CopperWire) >= 2
                && (self.available_for_build(ItemType::Plate) < 2
                    || self.available_for_build(ItemType::CopperPlate) < 2)
            {
                let ok_w = self.spend_item(ItemType::Wood, 2);
                let ok_c = self.spend_item(ItemType::CopperWire, 2);
                debug_assert!(ok_w && ok_c);
            } else {
                for &CostEntry { item, amount } in kind.build_costs() {
                    let ok = self.spend_item(item, amount);
                    debug_assert!(ok);
                }
            }
        }

        // Si construimos encima de vegetación o afloramientos bajos (`XenoTree`, `BioShrub`, `RockOutcrop`),
        // se despejan limpiamente entregando su biomasa/mena a la Mochila en `BuildMode::Cost`.
        let fp_build = kind.footprint();
        for dy in 0..(fp_build.h as i32) {
            for dx in 0..(fp_build.w as i32) {
                if self.prop_at_cell(x + dx, y + dy).is_some() {
                    let _ = self.clear_prop_at_cell(x + dx, y + dy, mode == BuildMode::Cost);
                }
            }
        }

        let res = match kind {
            BuildKind::Belt => self.try_spawn_belt(x, y, dir),
            BuildKind::Underground => {
                let is_exit = self.infer_underground_is_exit(x, y, dir);
                self.try_spawn_underground(x, y, dir, is_exit)
            }
            BuildKind::Inserter => self.try_spawn_inserter(x, y, dir, None),
            BuildKind::Miner => {
                self.try_spawn_miner(x, y, dir, DEFAULT_MINER_INTERVAL, ItemType::Ore)
            }
            BuildKind::Smelter => self.try_spawn_smelter(x, y, dir, DEFAULT_SMELTER_CRAFT_TIME),
            BuildKind::Assembler => self.try_spawn_assembler(x, y, dir, RecipeId::CopperWire),
            BuildKind::Splitter => self.try_spawn_splitter(x, y, dir),
            BuildKind::Silo => self.try_spawn_silo(x, y),
            BuildKind::Lab => self.try_spawn_lab(x, y, dir),
            BuildKind::PowerPole => self.try_spawn_power_pole(x, y),
            BuildKind::CoalGenerator => self.try_spawn_coal_generator(x, y, dir),
            BuildKind::Depot => self.try_spawn_depot(x, y, dir),
        };
        if res.is_ok() {
            self.refresh_power();
        }
        res
    }

    /// Demuele la estructura que cubre `(x, y)`, preserva todo su contenido interno
    /// y, en `BuildMode::Cost`, reembolsa el 100 % de sus materiales.
    pub fn demolish_at(&mut self, x: i32, y: i32, mode: BuildMode) -> Option<(BuildKind, u32)> {
        let id = self.entity_at(x, y)?;
        let kind = self.kind_of(id)?;
        let asm_tier = self.assemblers.get(id).map(|a| a.tier).unwrap_or(1);

        // Preservar cualquier ítem almacenado dentro del edificio demolido
        let mut rescued = ItemBag::new();
        if let Some(s) = self.silos.get(id) {
            for it in ItemType::ALL {
                rescued.add(it, s.count_of(it));
            }
        } else if let Some(sm) = self.smelters.get(id) {
            if let Some(ore) = sm.active_ore {
                rescued.add(ore, sm.input_ore as u32);
            } else if sm.input_ore > 0 {
                rescued.add(ItemType::Ore, sm.input_ore as u32);
            }
            if sm.output_plates > 0 {
                rescued.add(sm.current_output_item(), sm.output_plates as u32);
            }
        } else if let Some(asm) = self.assemblers.get(id) {
            let def = asm.recipe.def();
            if let Some(&(it, _)) = def.inputs.first() {
                rescued.add(it, asm.in_a as u32);
            }
            if let Some(&(it, _)) = def.inputs.get(1) {
                rescued.add(it, asm.in_b as u32);
            }
            if let Some(&(it, _)) = def.inputs.get(2) {
                rescued.add(it, asm.in_c as u32);
            }
            rescued.add(def.output.0, asm.out_count as u32);
        } else if let Some(lab) = self.labs.get(id) {
            rescued.add(ItemType::Circuit, lab.modules as u32);
        } else if let Some(gen) = self.coal_generators.get(id) {
            rescued.add(ItemType::Coal, gen.coal as u32);
            rescued.add(ItemType::Wood, gen.wood as u32);
        }

        self.despawn(id);
        self.refresh_power();

        for it in ItemType::ALL {
            let c = rescued.get(it);
            if c > 0 {
                self.refund_item(it, c);
            }
        }

        let refunded = if mode == BuildMode::Cost {
            let mut total_units = 0u32;
            for &CostEntry { item, amount } in kind.build_costs() {
                self.refund_item(item, amount);
                total_units += amount;
            }
            if kind == BuildKind::Assembler && asm_tier >= 2 {
                for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                    self.refund_item(item, amount);
                    total_units += amount;
                }
            }
            total_units
        } else {
            0
        };
        Some((kind, refunded))
    }

    // ---- Consultas espaciales deterministas O(log N) ----

    #[inline]
    pub fn entity_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.spatial.get(&(x, y)).copied()
    }

    #[inline]
    pub fn is_occupied(&self, x: i32, y: i32) -> bool {
        self.spatial.contains_key(&(x, y))
    }

    #[inline]
    pub fn miner_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.miners.get(id).is_some())
    }

    #[inline]
    pub fn belt_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.belts.get(id).is_some())
    }

    #[inline]
    pub fn underground_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.undergrounds.get(id).is_some())
    }

    #[inline]
    pub fn inserter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.inserters.get(id).is_some())
    }

    /// Busca la Salida Subterránea (`is_exit == true`) más cercana en dirección `dir` dentro de `1..=UNDERGROUND_MAX_SPAN`.
    /// Si aparece otra Entrada de la misma dirección antes de una Salida, el túnel no cruza por encima de ella.
    pub fn find_underground_exit(&self, pos: Position, dir: Dir) -> Option<(EntityId, i32)> {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let tx = pos.x + dx * dist;
            let ty = pos.y + dy * dist;
            if let Some(uid) = self.underground_at(tx, ty) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if ug.is_exit {
                            return Some((uid, dist));
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
        None
    }

    /// Busca la Entrada Subterránea (`is_exit == false`) emparejada aguas arriba de una Salida en `pos`.
    pub fn find_underground_entrance(&self, pos: Position, dir: Dir) -> Option<(EntityId, i32)> {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let sx = pos.x - dx * dist;
            let sy = pos.y - dy * dist;
            if let Some(uid) = self.underground_at(sx, sy) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if !ug.is_exit {
                            return Some((uid, dist));
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
        None
    }

    #[inline]
    pub fn smelter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.smelters.get(id).is_some())
    }

    #[inline]
    pub fn assembler_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.assemblers.get(id).is_some())
    }

    #[inline]
    pub fn splitter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.splitters.get(id).is_some())
    }

    #[inline]
    pub fn silo_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.silos.get(id).is_some())
    }

    #[inline]
    pub fn lab_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.labs.get(id).is_some())
    }

    #[inline]
    pub fn power_pole_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.power_poles.get(id).is_some())
    }

    #[inline]
    pub fn coal_generator_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.coal_generators.get(id).is_some())
    }

    // ---- Subsistema de Red Eléctrica 3D (Fase 3B: Catenarias + Radio 7×7 + Disyuntor Satisfactory) ----

    /// Devuelve el estado eléctrico actual de `id` (`Powered` siempre si `!self.require_power`).
    #[inline]
    pub fn entity_power_status(&self, id: EntityId) -> EntityPowerStatus {
        if !self.require_power {
            return EntityPowerStatus::Powered;
        }
        self.power
            .entity_status
            .get(&id)
            .map(|&(st, _)| st)
            .unwrap_or(EntityPowerStatus::NoGrid)
    }

    /// Devuelve `true` si la máquina `id` tiene suministro eléctrico válido para procesar.
    #[inline]
    pub fn entity_can_operate(&self, id: EntityId) -> bool {
        !self.disabled_entities.contains(&id) && self.entity_power_status(id).is_powered()
    }

    /// Devuelve `true` si el núcleo de investigación integrado en `EV-07` puede operar (su red no está saltada).
    #[inline]
    pub fn ev07_can_operate(&self) -> bool {
        if !self.require_power {
            return true;
        }
        match self
            .power
            .ev07_network
            .and_then(|ni| self.power.networks.get(ni))
        {
            Some(net) => !net.tripped,
            None => true,
        }
    }

    /// Devuelve el índice de red eléctrica que cubre la celda `(x, y)` (si existe).
    pub fn power_network_at_cell(&self, x: i32, y: i32) -> Option<usize> {
        if is_ev07_cell(x, y) {
            return self.power.ev07_network;
        }
        if let Some(eid) = self.entity_at(x, y) {
            if let Some(&ni) = self.power.node_network.get(&eid) {
                return Some(ni);
            }
            if let Some(&(_st, Some(ni))) = self.power.entity_status.get(&eid) {
                return Some(ni);
            }
        }
        if rect_in_ev07_zone(x, y, 1, 1) {
            return self.power.ev07_network;
        }
        for (&(px, py), &eid) in &self.anchors {
            if self.power_poles.get(eid).is_some()
                && (x - px).abs() <= POLE_SUPPLY_RADIUS
                && (y - py).abs() <= POLE_SUPPLY_RADIUS
            {
                return self.power.node_network.get(&eid).copied();
            }
        }
        None
    }

    /// Devuelve la información completa de la red eléctrica que cubre la celda `(x, y)`.
    #[inline]
    pub fn power_network_info_at_cell(&self, x: i32, y: i32) -> Option<&PowerNetwork> {
        let ni = self.power_network_at_cell(x, y)?;
        self.power.networks.get(ni)
    }

    /// Rearma el disyuntor estilo *Satisfactory* de la red eléctrica que cubre `(x, y)`.
    /// Devuelve `true` si había un fusible saltado y fue rearmado.
    pub fn reset_power_fuse_at(&mut self, x: i32, y: i32) -> bool {
        self.refresh_power();
        let target_net = self.power_network_at_cell(x, y).or(self.power.ev07_network);
        let Some(ni) = target_net else {
            return false;
        };
        let Some(anchor_key) = self.power.networks.get(ni).map(|n| n.anchor_key) else {
            return false;
        };
        let was_tripped = self.power.tripped_anchors.remove(&anchor_key);
        if was_tripped {
            self.power.reset_seq = self.power.reset_seq.wrapping_add(1);
            self.refresh_power();
        }
        was_tripped
    }

    /// Rearma todos los disyuntores saltados del planeta (atajo global `[E]` cuando el ingeniero pulsa rearmar).
    pub fn reset_all_power_fuses(&mut self) -> bool {
        if self.power.tripped_anchors.is_empty() {
            return false;
        }
        self.power.tripped_anchors.clear();
        self.power.reset_seq = self.power.reset_seq.wrapping_add(1);
        self.refresh_power();
        true
    }

    /// Recalcula de forma 100 % determinista la topología de redes eléctricas, catenarias 3D y balance `MW`
    /// sin consumir combustible ni disparar disyuntores (ideal al construir/demoler o en pausa).
    pub fn refresh_power(&mut self) {
        self.evaluate_power_internal(false, 0.0);
    }

    /// Ejecuta el paso eléctrico completo de un tick (`dt`): evalúa carga, dispara disyuntores en sobrecarga
    /// y consume `Carbón Antracita` en los Generadores Térmicos activos.
    pub fn power_tick(&mut self, dt: f32) {
        self.evaluate_power_internal(true, dt);
    }

    fn evaluate_power_internal(&mut self, allow_trip_and_burn: bool, dt: f32) {
        // Nodos del grafo: `0` = EV-07, `1..=P` = Postes Eléctricos en orden canónico `(x, y)`
        let poles: Vec<(Position, EntityId)> = self
            .spatial_entries()
            .filter_map(|(pos, id)| self.power_poles.get(id).map(|_| (pos, id)))
            .collect();
        let gens: Vec<(Position, EntityId)> = self
            .spatial_entries()
            .filter_map(|(pos, id)| self.coal_generators.get(id).map(|_| (pos, id)))
            .collect();

        let node_count = 1 + poles.len();
        let mut parent: Vec<usize> = (0..node_count).collect();

        fn uf_find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                let gp = parent[parent[x]];
                parent[x] = gp;
                x = gp;
            }
            x
        }
        fn uf_union(parent: &mut [usize], a: usize, b: usize) {
            let ra = uf_find(parent, a);
            let rb = uf_find(parent, b);
            if ra != rb {
                if ra < rb {
                    parent[rb] = ra;
                } else {
                    parent[ra] = rb;
                }
            }
        }

        // 1) Unión eléctrica exacta por distancia (`<= 10.0` celdas) entre todos los postes y EV-07
        let mut ev07_pole_candidates: Vec<(i32, usize)> = Vec::new();
        for (pi, &(ppos, _)) in poles.iter().enumerate() {
            let d2_ev = dist_sq_to_ev07(ppos.x, ppos.y);
            if d2_ev <= POLE_WIRE_MAX_DIST_SQ {
                uf_union(&mut parent, 0, 1 + pi);
                ev07_pole_candidates.push((d2_ev, pi));
            }
        }
        ev07_pole_candidates.sort_by_key(|&(d2, pi)| (d2, pi));

        let mut raw_pole_edges: BTreeSet<(usize, usize)> = BTreeSet::new();
        for i in 0..poles.len() {
            let mut nbrs: Vec<(i32, usize)> = Vec::new();
            for j in 0..poles.len() {
                if i == j {
                    continue;
                }
                let dx = poles[i].0.x - poles[j].0.x;
                let dy = poles[i].0.y - poles[j].0.y;
                let d2 = dx * dx + dy * dy;
                if d2 <= POLE_WIRE_MAX_DIST_SQ {
                    uf_union(&mut parent, 1 + i, 1 + j);
                    nbrs.push((d2, j));
                }
            }
            // Conservar hasta los 3 vecinos más cercanos por poste para un tendido limpio de catenarias 3D
            nbrs.sort_by_key(|&(d2, j)| (d2, j));
            for &(_, j) in nbrs.iter().take(3) {
                let edge = if i < j { (i, j) } else { (j, i) };
                raw_pole_edges.insert(edge);
            }
        }
        // Garantizar que si dos postes están a `<= 10` celdas pero el límite estético de 3 vecinos omitió el puente,
        // exista igualmente un cable visible uniendo ambos subárboles:
        let mut vis_parent: Vec<usize> = (0..node_count).collect();
        for &(_, pi) in ev07_pole_candidates.iter().take(2) {
            uf_union(&mut vis_parent, 0, 1 + pi);
        }
        for &(i, j) in &raw_pole_edges {
            uf_union(&mut vis_parent, 1 + i, 1 + j);
        }
        for i in 0..poles.len() {
            let d2_ev = dist_sq_to_ev07(poles[i].0.x, poles[i].0.y);
            if d2_ev <= POLE_WIRE_MAX_DIST_SQ
                && uf_find(&mut vis_parent, 0) != uf_find(&mut vis_parent, 1 + i)
            {
                ev07_pole_candidates.insert(0, (d2_ev, i));
                uf_union(&mut vis_parent, 0, 1 + i);
            }
            for j in (i + 1)..poles.len() {
                let dx = poles[i].0.x - poles[j].0.x;
                let dy = poles[i].0.y - poles[j].0.y;
                if dx * dx + dy * dy <= POLE_WIRE_MAX_DIST_SQ
                    && uf_find(&mut vis_parent, 1 + i) != uf_find(&mut vis_parent, 1 + j)
                {
                    raw_pole_edges.insert((i, j));
                    uf_union(&mut vis_parent, 1 + i, 1 + j);
                }
            }
        }

        // 2) Asociar cada Generador Térmico `2×2` a los postes / EV-07 que cubren su huella (o crear micro-red propia si está aislado)
        let mut gen_attached_node: Vec<Option<usize>> = vec![None; gens.len()];
        for (gi, &(gpos, _)) in gens.iter().enumerate() {
            let mut covering_nodes: Vec<(i32, usize)> = Vec::new();
            if rect_in_ev07_zone(gpos.x, gpos.y, 2, 2) {
                covering_nodes.push((dist_sq_to_ev07(gpos.x, gpos.y), 0));
            }
            for (pi, &(ppos, _)) in poles.iter().enumerate() {
                if rect_intersects_square_zone(
                    gpos.x,
                    gpos.y,
                    2,
                    2,
                    ppos.x,
                    ppos.y,
                    POLE_SUPPLY_RADIUS,
                ) {
                    let dx = (gpos.x + 1) - ppos.x;
                    let dy = (gpos.y + 1) - ppos.y;
                    covering_nodes.push((dx * dx + dy * dy, 1 + pi));
                }
            }
            covering_nodes.sort_by_key(|&(d2, n)| (d2, n));
            if let Some(&(_, first_n)) = covering_nodes.first() {
                for &(_, other_n) in covering_nodes.iter().skip(1) {
                    uf_union(&mut parent, first_n, other_n);
                }
                gen_attached_node[gi] = Some(first_n);
            }
        }

        // 3) Compactar componentes conexas en `PowerNetwork`s ordenadas (`0` = red de EV-07)
        let mut root_to_net: BTreeMap<usize, usize> = BTreeMap::new();
        let mut networks: Vec<PowerNetwork> = Vec::new();

        for node_idx in 0..node_count {
            let r = uf_find(&mut parent, node_idx);
            let net_idx = *root_to_net.entry(r).or_insert_with(|| {
                let idx = networks.len();
                let anchor_key = if r == 0 {
                    EV07_NETWORK_ANCHOR
                } else {
                    let p = poles[r - 1].0;
                    (p.x, p.y)
                };
                networks.push(PowerNetwork {
                    anchor_key,
                    has_ev07: r == 0,
                    pole_count: 0,
                    generator_count: 0,
                    active_generators: 0,
                    capacity_mw: if r == 0 { EV07_REACTOR_MW } else { 0.0 },
                    demand_mw: 0.0,
                    peak_mw: 0.0,
                    tripped: false,
                });
                idx
            });
            if node_idx > 0 {
                networks[net_idx].pole_count += 1;
                let p = poles[node_idx - 1].0;
                if !networks[net_idx].has_ev07 && (p.x, p.y) < networks[net_idx].anchor_key {
                    networks[net_idx].anchor_key = (p.x, p.y);
                }
            }
        }

        let mut node_network: BTreeMap<EntityId, usize> = BTreeMap::new();
        for (pi, &(_pos, pid)) in poles.iter().enumerate() {
            let r = uf_find(&mut parent, 1 + pi);
            if let Some(&ni) = root_to_net.get(&r) {
                node_network.insert(pid, ni);
            }
        }

        // Sumar capacidad de Generadores Térmicos de Carbón
        let mut gen_net_idx: Vec<usize> = Vec::with_capacity(gens.len());
        for (gi, &(gpos, gid)) in gens.iter().enumerate() {
            let ni = if let Some(attached) = gen_attached_node[gi] {
                let r = uf_find(&mut parent, attached);
                root_to_net[&r]
            } else {
                let idx = networks.len();
                networks.push(PowerNetwork {
                    anchor_key: (gpos.x, gpos.y),
                    has_ev07: false,
                    pole_count: 0,
                    generator_count: 0,
                    active_generators: 0,
                    capacity_mw: 0.0,
                    demand_mw: 0.0,
                    peak_mw: 0.0,
                    tripped: false,
                });
                idx
            };
            gen_net_idx.push(ni);
            node_network.insert(gid, ni);
            networks[ni].generator_count += 1;
            if let Some(gen) = self.coal_generators.get(gid) {
                if gen.has_fuel() && !self.disabled_entities.contains(&gid) {
                    networks[ni].active_generators += 1;
                    networks[ni].capacity_mw += COAL_GEN_OUTPUT_MW;
                }
            }
        }

        // Sincronizar banderas previas de disyuntor saltado (`tripped_anchors`)
        let mut valid_anchors: BTreeSet<(i32, i32)> = BTreeSet::new();
        for net in &mut networks {
            valid_anchors.insert(net.anchor_key);
            if self.power.tripped_anchors.contains(&net.anchor_key) {
                net.tripped = true;
            }
        }
        self.power
            .tripped_anchors
            .retain(|k| valid_anchors.contains(k));

        // 4) Evaluar cobertura de cada máquina consumidora y acumular `demand_mw` / `peak_mw`
        let find_covering_network = |rx: i32,
                                     ry: i32,
                                     rw: i32,
                                     rh: i32,
                                     parent: &mut [usize]|
         -> Option<usize> {
            // Si hay varios postes cubriendo una máquina, priorizamos una red con energía activa y no saltada
            let mut best: Option<(u8, usize)> = None;
            let mut consider = |ni: usize| {
                let net = &networks[ni];
                let prio = if !net.tripped && net.capacity_mw > 0.001 {
                    3
                } else if net.tripped {
                    2
                } else {
                    1
                };
                if best.map_or(true, |(bp, bni)| prio > bp || (prio == bp && ni < bni)) {
                    best = Some((prio, ni));
                }
            };
            if rect_in_ev07_zone(rx, ry, rw, rh) {
                let r = uf_find(parent, 0);
                consider(root_to_net[&r]);
            }
            for (pi, &(ppos, _)) in poles.iter().enumerate() {
                if rect_intersects_square_zone(rx, ry, rw, rh, ppos.x, ppos.y, POLE_SUPPLY_RADIUS) {
                    let r = uf_find(parent, 1 + pi);
                    consider(root_to_net[&r]);
                }
            }
            best.map(|(_, ni)| ni)
        };

        let mut consumer_entries: Vec<(EntityId, Option<usize>, f32, f32)> = Vec::new();
        for (&(ax, ay), &eid) in &self.anchors {
            let fp = self.footprint_of(eid);
            let rw = fp.w as i32;
            let rh = fp.h as i32;

            if let Some(m) = self.miners.get(eid) {
                let has_vein = !self.require_veins || self.resource_at(ax, ay).is_some();
                let (dx, dy) = m.dir.delta();
                let jammed = m.timer >= m.interval * 0.99
                    && self
                        .belt_at(ax + dx, ay + dy)
                        .and_then(|bid| self.belts.get(bid))
                        .map_or(false, |b| b.item.is_some());
                let active_mw = if has_vein && !jammed {
                    MINER_POWER_MW
                } else {
                    0.0
                };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    MINER_POWER_MW,
                ));
            } else if let Some(sm) = self.smelters.get(eid) {
                let working = sm.input_ore > 0 && sm.output_plates < systems::SMELTER_MAX_OUTPUT;
                let active_mw = if working { SMELTER_POWER_MW } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    SMELTER_POWER_MW,
                ));
            } else if let Some(asm) = self.assemblers.get(eid) {
                let rated = if asm.tier >= 2 {
                    ASSEMBLER_MK2_POWER_MW
                } else {
                    ASSEMBLER_MK1_POWER_MW
                };
                let def = asm.recipe.def();
                let req_a = def.inputs.first().map(|x| x.1).unwrap_or(0);
                let req_b = def.inputs.get(1).map(|x| x.1).unwrap_or(0);
                let req_c = def.inputs.get(2).map(|x| x.1).unwrap_or(0);
                let working = asm.in_a >= req_a
                    && asm.in_b >= req_b
                    && asm.in_c >= req_c
                    && asm.out_count.saturating_add(def.output.1) <= systems::ASSEMBLER_MAX_OUTPUT;
                let active_mw = if working { rated } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    rated,
                ));
            } else if let Some(lab) = self.labs.get(eid) {
                let working = lab.project.map_or(false, |t| self.research.can_research(t))
                    && lab.modules > 0
                    && !self.disabled_entities.contains(&eid);
                let active_mw = if working { LAB_POWER_MW } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    LAB_POWER_MW,
                ));
            } else if let Some(ins) = self.inserters.get(eid) {
                let (dx, dy) = ins.dir.delta();
                let can_pick = ins.held.is_none() && self.entity_at(ax - dx, ay - dy).is_some();
                let active_mw = if ins.held.is_some() || ins.swing > 0.01 || can_pick {
                    INSERTER_POWER_MW
                } else {
                    0.0
                };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    INSERTER_POWER_MW,
                ));
            }
        }

        for &(_eid, ni_opt, active_mw, rated_mw) in &consumer_entries {
            if let Some(ni) = ni_opt {
                networks[ni].demand_mw += active_mw;
                networks[ni].peak_mw += rated_mw;
            }
        }

        // 5) Disyuntor estilo *Satisfactory*: si la demanda activa supera la capacidad disponible, salta el fusible!
        if allow_trip_and_burn && self.require_power {
            for net in &mut networks {
                let had_power_source = net.has_ev07 || net.generator_count > 0;
                if !net.tripped && had_power_source && net.demand_mw > net.capacity_mw + 0.005 {
                    net.tripped = true;
                    self.power.tripped_anchors.insert(net.anchor_key);
                    self.power.trip_seq = self.power.trip_seq.wrapping_add(1);
                }
            }
        }

        // 6) Combustión en Generadores Térmicos (`Carbón` prioritario `4.0 s`, `Xeno-Madera` auxiliar `2.0 s`)
        if allow_trip_and_burn && dt > 0.0 {
            for (gi, &(_gpos, gid)) in gens.iter().enumerate() {
                let ni = gen_net_idx[gi];
                if self.disabled_entities.contains(&gid) {
                    continue;
                }
                let net_tripped = networks[ni].tripped;
                let net_has_load = networks[ni].demand_mw > 0.001 || !self.require_power;
                if net_tripped {
                    continue;
                }
                if let Some(gen) = self.coal_generators.get_mut(gid) {
                    let ignite_next = |g: &mut CoalGenerator| {
                        if g.coal > 0 {
                            g.coal -= 1;
                            g.burn_timer = COAL_GEN_BURN_TIME;
                            g.burn_max = COAL_GEN_BURN_TIME;
                        } else if g.wood > 0 {
                            g.wood -= 1;
                            g.burn_timer = WOOD_BURN_TIME;
                            g.burn_max = WOOD_BURN_TIME;
                        }
                    };
                    if gen.burn_timer <= 0.0001 && (gen.coal > 0 || gen.wood > 0) && net_has_load {
                        ignite_next(gen);
                    }
                    if gen.burn_timer > 0.0 {
                        gen.burn_timer = (gen.burn_timer - dt).max(0.0);
                        if gen.burn_timer <= 0.0001
                            && (gen.coal > 0 || gen.wood > 0)
                            && net_has_load
                        {
                            ignite_next(gen);
                        }
                    }
                }
            }
        }

        // 7) Asignar `EntityPowerStatus` final por máquina
        let mut entity_status: BTreeMap<EntityId, (EntityPowerStatus, Option<usize>)> =
            BTreeMap::new();
        for (eid, ni_opt, _active_mw, _rated_mw) in consumer_entries {
            let st = match ni_opt {
                None => EntityPowerStatus::NoGrid,
                Some(ni) => {
                    let net = &networks[ni];
                    if net.tripped {
                        EntityPowerStatus::FuseTripped
                    } else if net.capacity_mw <= 0.001 {
                        EntityPowerStatus::NoGeneration
                    } else {
                        EntityPowerStatus::Powered
                    }
                }
            };
            entity_status.insert(eid, (st, ni_opt));
        }

        // 8) Construir segmentos 3D de catenarias (`EV-07 <-> Poste`, `Poste <-> Poste`, `Generador <-> Poste/EV-07`)
        let mut wires: Vec<WireSegment3D> =
            Vec::with_capacity(raw_pole_edges.len() + gens.len() + 2);
        let ev07_mast = EV07_WIRE_ANCHOR;
        let pole_top = |p: Position| -> [f32; 3] { [p.x as f32 + 0.5, p.y as f32 + 0.5, 1.62] };
        let mut seen_ev_links = 0usize;
        for &(_d2, pi) in &ev07_pole_candidates {
            if seen_ev_links >= 2 {
                break;
            }
            let r = uf_find(&mut parent, 1 + pi);
            let ni = root_to_net[&r];
            wires.push(WireSegment3D {
                a: ev07_mast,
                b: pole_top(poles[pi].0),
                network_index: ni,
            });
            seen_ev_links += 1;
        }
        for &(i, j) in &raw_pole_edges {
            let r = uf_find(&mut parent, 1 + i);
            let ni = root_to_net[&r];
            wires.push(WireSegment3D {
                a: pole_top(poles[i].0),
                b: pole_top(poles[j].0),
                network_index: ni,
            });
        }
        for (gi, &(gpos, _gid)) in gens.iter().enumerate() {
            if let Some(attached) = gen_attached_node[gi] {
                let bushing = [gpos.x as f32 + 1.0, gpos.y as f32 + 1.0, 1.54];
                let dst = if attached == 0 {
                    ev07_mast
                } else {
                    pole_top(poles[attached - 1].0)
                };
                wires.push(WireSegment3D {
                    a: bushing,
                    b: dst,
                    network_index: gen_net_idx[gi],
                });
            }
        }

        self.power.networks = networks;
        self.power.wires = wires;
        self.power.entity_status = entity_status;
        self.power.node_network = node_network;
        self.power.ev07_network = root_to_net.get(&uf_find(&mut parent, 0)).copied();
    }

    /// Itera una sola vez cada estructura viva en orden espacial canónico de su ancla `(x, y)`.
    pub fn spatial_entries(&self) -> impl Iterator<Item = (Position, EntityId)> + '_ {
        self.anchors
            .iter()
            .map(|(&(x, y), &id)| (Position { x, y }, id))
    }

    /// Un paso de simulación determinista (`TICK_DT`):
    /// 1) Cintas y Cintas Subterráneas avanzan y alimentan máquinas/silos/labs/`EV-07`.
    /// 2) Brazos Insertadores 3D extraen (respetando filtro y encadenado Lab-a-Lab) y cargan por cualquier cara.
    /// 3) Splitters reparten hacia sus ramas libres (respetando filtro izquierdo si aplica).
    /// 4) Ensambladoras procesan recetas multi-ingrediente data-driven (`Mk.1` / `Mk.2`).
    /// 5) Investigación (`EV-07` + Laboratorios Modulares `2×2`) analiza `Módulos Mk.1` y desbloquea tecnologías.
    /// 6) Fundiciones 2×2 procesan Hierro o Cobre (`Auto` / bloqueado) y expulsan placas.
    /// 7) Mineros extraen mineral nuevo hacia los huecos liberados.
    pub fn step(&mut self, dt: f32) {
        self.step_observed(dt, &mut |_| {});
    }

    /// Same rules and order as step; caller-owned, ephemeral successful deliveries.
    pub fn step_with_belt_transfers(
        &mut self,
        dt: f32,
        transfers: &mut Vec<systems::BeltTransfer>,
    ) {
        transfers.clear();
        self.step_observed(dt, &mut |event| transfers.push(event));
    }

    fn step_observed(&mut self, dt: f32, observe: &mut impl FnMut(systems::BeltTransfer)) {
        self.hand_craft_tick(dt);
        self.power_tick(dt);
        systems::belt_system(self, dt);
        systems::underground_system(self, dt);
        systems::inserter_system(self, dt);
        systems::splitter_system(self);
        systems::assembler_system_observed(self, dt, observe);
        systems::research_system(self, dt);
        systems::smelter_system_observed(self, dt, observe);
        systems::miner_system_observed(self, dt, observe);
        systems::depot_and_truck_system(self, dt);
    }

    // ---- Persistencia v9 (retrocompatible con v1..v8, 0 dependencias externas) ----

    pub fn clear(&mut self) {
        *self = World::new();
    }

    pub fn save_to_string(&self) -> String {
        let mut s = String::new();
        s.push_str("# Autofact save v11\n");
        s.push_str(&format!(
            "CONFIG require_veins {}\n",
            if self.require_veins { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "CONFIG require_power {}\n",
            if self.require_power { 1 } else { 0 }
        ));
        s.push_str(&format!(
            "CONFIG logistic_net {}\n",
            if self.logistic_network_unlocked { 1 } else { 0 }
        ));
        for &(tx, ty) in &self.power.tripped_anchors {
            s.push_str(&format!("POWER_TRIP {} {}\n", tx, ty));
        }
        s.push_str(&format!(
            "PLANET {:016x} {}\n",
            self.planet_seed,
            if self.procedural_planet { 1 } else { 0 }
        ));
        for &c in &self.generated_chunks {
            s.push_str(&format!("GENERATED {} {}\n", c.cx, c.cy));
        }
        for &c in &self.explored_chunks {
            s.push_str(&format!("EXPLORED {} {}\n", c.cx, c.cy));
        }
        for (&c, ch) in &self.chunks {
            if ch.any_slab() {
                s.push_str(&format!("SLAB_CHUNK {} {}", c.cx, c.cy));
                for &w in &ch.slabs {
                    s.push_str(&format!(" {:016x}", w));
                }
                s.push('\n');
            }
            if !ch.cleared_props.is_empty() {
                s.push_str(&format!("CLEARED_PROPS {} {}", c.cx, c.cy));
                for &(lx, ly) in &ch.cleared_props {
                    s.push_str(&format!(" {},{}", lx, ly));
                }
                s.push('\n');
            }
        }
        let active_code = self
            .research
            .active_tech
            .map(|t| t.code())
            .unwrap_or("none");
        s.push_str(&format!(
            "RESEARCH {} {} {} {} {} {} {}\n",
            self.research.unlocked_mask,
            active_code,
            self.research.progress[0],
            self.research.progress[1],
            self.research.progress[2],
            self.research.progress[3],
            self.research.total_modules_consumed
        ));
        if self.pod_lab.modules > 0 || self.pod_lab.timer > 0.0001 {
            s.push_str(&format!(
                "POD_LAB {} {:.4}\n",
                self.pod_lab.modules, self.pod_lab.timer
            ));
        }
        if !self.backpack.is_empty() {
            s.push_str("BACKPACK");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.backpack.get(it)));
            }
            s.push('\n');
        }
        if !self.pod_cargo.is_empty() {
            s.push_str("POD_CARGO");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.pod_cargo.get(it)));
            }
            s.push('\n');
        }
        if !self.hand_craft.queue.is_empty() || self.hand_craft.timer > 0.0001 {
            s.push_str(&format!("HAND_CRAFT {:.4}", self.hand_craft.timer));
            for job in &self.hand_craft.queue {
                s.push_str(&format!(" {}:{}", job.recipe.def().code, job.count));
            }
            s.push('\n');
        }
        if !self.hand_craft.staging.is_empty() {
            s.push_str("CRAFT_STAGING");
            for it in ItemType::ALL {
                s.push_str(&format!(" {}", self.hand_craft.staging.get(it)));
            }
            s.push('\n');
        }
        for (i, j) in self.hand_craft.queue.iter().enumerate() {
            if j.staged {
                s.push_str(&format!(
                    "CRAFT_FLAGS {} {}\n",
                    i,
                    u8::from(j.is_intermediate)
                ));
            }
        }
        for (&(x, y), &item) in &self.resources {
            s.push_str(&format!("VEIN {} {} {}\n", x, y, fmt_item(item)));
        }
        for (p, id) in self.spatial_entries() {
            if let Some(m) = self.miners.get(id) {
                s.push_str(&format!(
                    "MINER {} {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(m.dir),
                    m.interval,
                    fmt_item(m.output),
                    m.timer
                ));
            } else if let Some(b) = self.belts.get(id) {
                s.push_str(&format!(
                    "BELT {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(b.dir),
                    fmt_opt_item(b.item),
                    b.progress
                ));
            } else if let Some(ug) = self.undergrounds.get(id) {
                s.push_str(&format!(
                    "UNDERGROUND {} {} {} {} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(ug.dir),
                    if ug.is_exit { "exit" } else { "in" },
                    fmt_opt_item(ug.item),
                    ug.progress
                ));
            } else if let Some(ins) = self.inserters.get(id) {
                s.push_str(&format!(
                    "INSERTER {} {} {} {} {:.4} {:.4} {}\n",
                    p.x,
                    p.y,
                    fmt_dir(ins.dir),
                    fmt_opt_item(ins.held),
                    ins.swing,
                    ins.speed,
                    fmt_opt_item(ins.filter)
                ));
            } else if let Some(sm) = self.smelters.get(id) {
                s.push_str(&format!(
                    "SMELTER2 {} {} {} {} {} {} {:.4} {} {} {}\n",
                    p.x,
                    p.y,
                    fmt_dir(sm.dir),
                    sm.mode.code(),
                    fmt_opt_item(sm.active_ore),
                    sm.craft_time,
                    sm.timer,
                    sm.input_ore,
                    sm.output_plates,
                    sm.out_toggle
                ));
            } else if let Some(asm) = self.assemblers.get(id) {
                s.push_str(&format!(
                    "ASSEMBLER {} {} {} {} {} {:.4} {} {} {} {} {}\n",
                    p.x,
                    p.y,
                    asm.tier,
                    fmt_dir(asm.dir),
                    asm.recipe.code(),
                    asm.timer,
                    asm.in_a,
                    asm.in_b,
                    asm.in_c,
                    asm.out_count,
                    asm.out_toggle
                ));
            } else if let Some(sp) = self.splitters.get(id) {
                s.push_str(&format!(
                    "SPLITTER {} {} {} {} {} {}\n",
                    p.x,
                    p.y,
                    fmt_dir(sp.dir),
                    fmt_opt_item(sp.buffer),
                    sp.rr_index,
                    fmt_opt_item(sp.filter_left)
                ));
            } else if let Some(sl) = self.silos.get(id) {
                s.push_str(&format!("SILO2 {} {}", p.x, p.y));
                for it in ItemType::ALL {
                    s.push_str(&format!(" {}", sl.count_of(it)));
                }
                s.push('\n');
            } else if let Some(lab) = self.labs.get(id) {
                s.push_str(&format!(
                    "LAB {} {} {} {} {:.4} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(lab.dir),
                    lab.modules,
                    lab.timer,
                    lab.research_time
                ));
            } else if self.power_poles.get(id).is_some() {
                s.push_str(&format!("POWER_POLE {} {}\n", p.x, p.y));
            } else if let Some(d) = self.depots.get(id) {
                let target = d
                    .target_depot
                    .and_then(|t| self.positions.get(t))
                    .copied()
                    .unwrap_or(Position {
                        x: i32::MIN,
                        y: i32::MIN,
                    });
                s.push_str(&format!(
                    "DEPOT {} {} {} {} {} {} {}",
                    p.x,
                    p.y,
                    fmt_dir(d.dir),
                    d.role.code(),
                    fmt_opt_item(d.filter),
                    target.x,
                    target.y
                ));
                for it in ItemType::ALL {
                    s.push_str(&format!(" {}", d.storage.get(it)));
                }
                s.push('\n');
            } else if let Some(gen) = self.coal_generators.get(id) {
                s.push_str(&format!(
                    "COAL_GEN {} {} {} {} {:.4} {} {:.4}\n",
                    p.x,
                    p.y,
                    fmt_dir(gen.dir),
                    gen.coal,
                    gen.burn_timer,
                    gen.wood,
                    gen.burn_max
                ));
            }
        }
        for (&(x, y), &n) in &self.vein_stock {
            s.push_str(&format!("VEIN_STOCK {} {} {}\n", x, y, n));
        }
        for (id, lab) in self.labs.iter() {
            if let (Some(t), Some(p)) = (lab.project, self.positions.get(id)) {
                s.push_str(&format!("LAB_PROJECT {} {} {}\n", p.x, p.y, t.code()));
            }
        }
        for id in &self.disabled_entities {
            if let Some(p) = self.positions.get(*id) {
                s.push_str(&format!("STANDBY {} {}\n", p.x, p.y));
            }
        }
        for (_, tr) in self.trucks.iter() {
            if let (Some(h), Some(t)) = (
                self.positions.get(tr.home_depot),
                self.positions.get(tr.target_depot),
            ) {
                s.push_str(&format!(
                    "TRUCK {} {} {} {} {} {} {} {} {} {} {}",
                    h.x,
                    h.y,
                    t.x,
                    t.y,
                    tr.state as u8,
                    tr.x,
                    tr.y,
                    tr.yaw,
                    tr.wait_timer,
                    tr.wheel_spin,
                    u8::from(tr.on_highway)
                ));
                for it in ItemType::ALL {
                    s.push_str(&format!(" {}", tr.cargo.get(it)));
                }
                s.push('\n');
            }
        }
        s
    }

    pub fn load_from_str(&mut self, data: &str) -> Result<(), String> {
        let mut next = World::new();
        let mut has_planet_tag = false;
        let mut links = Vec::new();
        let mut truck_lines = Vec::new();
        for (line_idx, raw_line) in data.lines().enumerate() {
            let line_no = line_idx + 1;
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let p: Vec<&str> = line.split_whitespace().collect();
            match p.as_slice() {
                ["PLANET", seed_hex, proc_flag] => {
                    has_planet_tag = true;
                    next.planet_seed = u64::from_str_radix(seed_hex, 16).map_err(|e| {
                        format!("línea {}: semilla PLANET inválida ({})", line_no, e)
                    })?;
                    next.procedural_planet = match *proc_flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor procedural PLANET inválido '{}'",
                                line_no, proc_flag
                            ))
                        }
                    };
                }
                ["GENERATED", cx_s, cy_s] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    next.generated_chunks.insert(coord);
                    let (gen_chunk, _veins) = generate_chunk(next.planet_seed, coord);
                    if let Some(existing) = next.chunks.get_mut(&coord) {
                        existing.biome = gen_chunk.biome;
                        existing.props = gen_chunk.props;
                    } else {
                        next.chunks.insert(coord, gen_chunk);
                    }
                }
                ["CLEARED_PROPS", cx_s, cy_s, pairs @ ..] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    let seed = next.planet_seed;
                    let proc_on = next.procedural_planet;
                    let ch = next.chunks.entry(coord).or_insert_with(|| {
                        if proc_on {
                            generate_chunk(seed, coord).0
                        } else {
                            ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                        }
                    });
                    for tok in pairs {
                        if let Some((lx_s, ly_s)) = tok.split_once(',') {
                            if let (Ok(lx), Ok(ly)) = (lx_s.parse::<u8>(), ly_s.parse::<u8>()) {
                                ch.cleared_props.insert((lx, ly));
                            }
                        }
                    }
                }
                ["EXPLORED", cx_s, cy_s] => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    next.explored_chunks.insert(ChunkCoord::new(cx, cy));
                }
                ["SLAB_CHUNK", cx_s, cy_s, words @ ..] if words.len() == 16 => {
                    let cx = parse_i32(cx_s, line_no, "cx")?;
                    let cy = parse_i32(cy_s, line_no, "cy")?;
                    let coord = ChunkCoord::new(cx, cy);
                    let mut parsed_words = [0u64; 16];
                    for (wi, tok) in words.iter().enumerate() {
                        parsed_words[wi] = u64::from_str_radix(tok, 16).map_err(|e| {
                            format!("línea {}: palabra SLAB_CHUNK inválida ({})", line_no, e)
                        })?;
                    }
                    let seed = next.planet_seed;
                    let proc_on = next.procedural_planet;
                    let ch = next.chunks.entry(coord).or_insert_with(|| {
                        if proc_on {
                            generate_chunk(seed, coord).0
                        } else {
                            ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                        }
                    });
                    ch.slabs = parsed_words;
                }
                ["CONFIG", "require_veins", flag] => {
                    next.require_veins = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor require_veins inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["CONFIG", "require_power", flag] => {
                    next.require_power = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor require_power inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["POWER_TRIP", tx_s, ty_s] => {
                    let tx = parse_i32(tx_s, line_no, "tx")?;
                    let ty = parse_i32(ty_s, line_no, "ty")?;
                    next.power.tripped_anchors.insert((tx, ty));
                }
                ["CONFIG", "logistic_net", flag] => {
                    next.logistic_network_unlocked = match *flag {
                        "1" | "true" => true,
                        "0" | "false" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: valor logistic_net inválido '{}'",
                                line_no, flag
                            ))
                        }
                    };
                }
                ["BACKPACK", counts @ ..] => {
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta BACKPACK inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            next.backpack.set(it, v);
                        }
                    }
                }
                ["POD_CARGO", counts @ ..] => {
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta POD_CARGO inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            next.pod_cargo.set(it, v);
                        }
                    }
                }
                ["DEPOT", x, y, dir, role, filter, tx, ty, counts @ ..] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let id = next
                        .try_spawn_depot(x, y, parse_dir(dir, line_no)?)
                        .map_err(|e| format!("{:?}", e))?;
                    let d = next.depots.get_mut(id).unwrap();
                    d.role = DepotRole::from_code(role).ok_or("modo estación inválido")?;
                    d.filter = parse_opt_item(filter, line_no)?;
                    for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                        d.storage.counts[i] = c.parse().map_err(|_| "carga inválida")?;
                    }
                    links.push((
                        id,
                        parse_i32(tx, line_no, "tx")?,
                        parse_i32(ty, line_no, "ty")?,
                    ));
                }
                ["TRUCK", rest @ ..] => {
                    truck_lines.push((
                        line_no,
                        rest.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                    ));
                }
                ["CRAFT_STAGING", counts @ ..] => {
                    for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                        next.hand_craft.staging.counts[i] =
                            c.parse().map_err(|_| "reserva inválida")?;
                    }
                }
                ["CRAFT_FLAGS", idx, flag] => {
                    let i: usize = idx.parse().map_err(|_| "trabajo inválido")?;
                    if let Some(j) = next.hand_craft.queue.get_mut(i) {
                        j.staged = true;
                        j.is_intermediate = *flag == "1";
                    }
                }
                ["HAND_CRAFT", tm_s, jobs @ ..] => {
                    next.hand_craft.timer = parse_f32(tm_s, line_no, "hand_timer")?.max(0.0);
                    for tok in jobs {
                        if let Some((code_s, cnt_s)) = tok.split_once(':') {
                            if let (Some(recipe), Ok(cnt)) =
                                (HandRecipeId::from_code(code_s), cnt_s.parse::<u16>())
                            {
                                if cnt > 0 {
                                    next.hand_craft.queue.push(HandCraftJob {
                                        recipe,
                                        count: cnt,
                                        is_intermediate: false,
                                        staged: false,
                                    });
                                }
                            }
                        }
                    }
                }
                ["RESEARCH", mask_s, act_s, p0, p1, p2, p3, tot_s] => {
                    let mask: u8 = mask_s.parse().map_err(|e| {
                        format!("línea {}: máscara RESEARCH inválida ({})", line_no, e)
                    })?;
                    let active_tech = if *act_s == "none" {
                        None
                    } else {
                        Some(TechId::from_code(act_s).ok_or_else(|| {
                            format!("línea {}: TechId inválido '{}'", line_no, act_s)
                        })?)
                    };
                    let mut prog = [0u32; TechId::COUNT];
                    for (i, tok) in [p0, p1, p2, p3].iter().enumerate() {
                        prog[i] = tok.parse().map_err(|e| {
                            format!("línea {}: progreso RESEARCH inválido ({})", line_no, e)
                        })?;
                    }
                    let tot: u32 = tot_s.parse().map_err(|e| {
                        format!("línea {}: total RESEARCH inválido ({})", line_no, e)
                    })?;
                    next.research.unlocked_mask = mask & 0x0F;
                    next.research.progress = prog;
                    next.research.active_tech = active_tech;
                    next.research.total_modules_consumed = tot;
                    next.sync_tech_effects();
                }
                ["POD_LAB", mods_s, tm_s] => {
                    let mods: u8 = mods_s.parse().map_err(|e| {
                        format!("línea {}: módulos POD_LAB inválidos ({})", line_no, e)
                    })?;
                    let tm = parse_f32(tm_s, line_no, "timer")?;
                    next.pod_lab = PodResearchCore {
                        modules: mods.min(LAB_MAX_MODULES),
                        timer: tm.max(0.0),
                    };
                }
                ["VEIN_STOCK", x, y, n] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let n: u32 = n.parse().map_err(|_| "reserva de mineral inválida")?;
                    next.vein_stock.insert((x, y), n);
                    if n == 0 {
                        next.resources.remove(&(x, y));
                    }
                }
                ["LAB_PROJECT", x, y, tech] => {
                    let x = parse_i32(x, line_no, "x")?;
                    let y = parse_i32(y, line_no, "y")?;
                    let id = next.lab_at(x, y).ok_or("laboratorio ausente")?;
                    next.labs.get_mut(id).unwrap().project =
                        Some(TechId::from_code(tech).ok_or("proyecto inválido")?);
                }
                ["STANDBY", x, y] => {
                    let id = next
                        .entity_at(parse_i32(x, line_no, "x")?, parse_i32(y, line_no, "y")?)
                        .ok_or("máquina ausente")?;
                    next.disabled_entities.insert(id);
                }
                ["VEIN", x, y, kind] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let it = parse_item(kind, line_no)?;
                    next.set_resource(ix, iy, it);
                }
                ["MINER", x, y, rest @ ..] if rest.len() >= 2 => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let (dir, interval_str, out_str, timer_opt) =
                        if let Ok(d) = parse_dir(rest[0], line_no) {
                            if rest.len() < 3 {
                                return Err(format!("línea {}: MINER v2 incompleto", line_no));
                            }
                            (d, rest[1], rest[2], rest.get(3).copied())
                        } else {
                            (Dir::East, rest[0], rest[1], rest.get(2).copied())
                        };
                    let iv = parse_f32(interval_str, line_no, "interval")?;
                    let ot = parse_item(out_str, line_no)?;
                    let timer = match timer_opt {
                        Some(t) => parse_f32(t, line_no, "timer")?,
                        None => 0.0,
                    };
                    let id = next.spawn_miner_dir(ix, iy, dir, iv, ot);
                    if let Some(m) = next.miners.get_mut(id) {
                        m.timer = timer;
                    }
                }
                ["BELT", x, y, dir, item, prog] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let it = parse_opt_item(item, line_no)?;
                    let pr = parse_f32(prog, line_no, "progress")?;
                    let id = next.spawn_belt(ix, iy, d);
                    next.belts.insert(
                        id,
                        Belt {
                            dir: d,
                            item: it,
                            progress: pr,
                        },
                    );
                }
                ["UNDERGROUND", x, y, dir, mode_str, item, prog] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let is_exit = match *mode_str {
                        "exit" | "out" | "1" => true,
                        "in" | "entry" | "0" => false,
                        _ => {
                            return Err(format!(
                                "línea {}: modo UNDERGROUND inválido '{}'",
                                line_no, mode_str
                            ))
                        }
                    };
                    let it = parse_opt_item(item, line_no)?;
                    let pr = parse_f32(prog, line_no, "progress")?;
                    let id = next.spawn_underground(ix, iy, d, is_exit);
                    next.undergrounds.insert(
                        id,
                        UndergroundBelt {
                            dir: d,
                            is_exit,
                            item: it,
                            progress: pr,
                        },
                    );
                }
                ["INSERTER", x, y, dir, held_str, swing_str, speed_str, filter_str] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let held = parse_opt_item(held_str, line_no)?;
                    let swing = parse_f32(swing_str, line_no, "swing")?.clamp(0.0, 1.0);
                    let speed = parse_f32(speed_str, line_no, "speed")?.max(0.1);
                    let filter = parse_opt_item(filter_str, line_no)?;
                    let id = next.spawn_inserter(ix, iy, d, filter);
                    next.inserters.insert(
                        id,
                        Inserter {
                            dir: d,
                            held,
                            swing,
                            speed,
                            filter,
                        },
                    );
                }
                ["SMELTER", x, y, dir, craft, timer, in_ore, out_pl, toggle] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let ct = parse_f32(craft, line_no, "craft_time")?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let io: u8 = in_ore
                        .parse()
                        .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
                    let op: u8 = out_pl.parse().map_err(|e| {
                        format!("línea {}: output_plates inválido ({})", line_no, e)
                    })?;
                    let tg: u8 = toggle
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_smelter(ix, iy, d, ct);
                    next.smelters.insert(
                        id,
                        Smelter {
                            dir: d,
                            mode: SmelterMode::Auto,
                            active_ore: if io > 0 || op > 0 {
                                Some(ItemType::Ore)
                            } else {
                                None
                            },
                            timer: tm,
                            craft_time: ct,
                            input_ore: io,
                            output_plates: op,
                            out_toggle: tg & 1,
                        },
                    );
                }
                ["SMELTER2", x, y, dir, mode_s, act_s, craft, timer, in_ore, out_pl, toggle] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let mode = SmelterMode::from_code(mode_s).ok_or_else(|| {
                        format!("línea {}: SmelterMode inválido '{}'", line_no, mode_s)
                    })?;
                    let active_ore = parse_opt_item(act_s, line_no)?;
                    let ct = parse_f32(craft, line_no, "craft_time")?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let io: u8 = in_ore
                        .parse()
                        .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
                    let op: u8 = out_pl.parse().map_err(|e| {
                        format!("línea {}: output_plates inválido ({})", line_no, e)
                    })?;
                    let tg: u8 = toggle
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_smelter(ix, iy, d, ct);
                    next.smelters.insert(
                        id,
                        Smelter {
                            dir: d,
                            mode,
                            active_ore,
                            timer: tm,
                            craft_time: ct,
                            input_ore: io,
                            output_plates: op,
                            out_toggle: tg & 1,
                        },
                    );
                }
                ["ASSEMBLER", x, y, tier_s, dir, rec_s, timer, ia, ib, ic, oc, tg] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let tier: u8 = tier_s
                        .parse()
                        .map_err(|e| format!("línea {}: tier inválido ({})", line_no, e))?;
                    let d = parse_dir(dir, line_no)?;
                    let recipe = RecipeId::from_code(rec_s).ok_or_else(|| {
                        format!("línea {}: receta ASSEMBLER inválida '{}'", line_no, rec_s)
                    })?;
                    let tm = parse_f32(timer, line_no, "timer")?;
                    let in_a: u8 = ia
                        .parse()
                        .map_err(|e| format!("línea {}: in_a inválido ({})", line_no, e))?;
                    let in_b: u8 = ib
                        .parse()
                        .map_err(|e| format!("línea {}: in_b inválido ({})", line_no, e))?;
                    let in_c: u8 = ic
                        .parse()
                        .map_err(|e| format!("línea {}: in_c inválido ({})", line_no, e))?;
                    let out_count: u8 = oc
                        .parse()
                        .map_err(|e| format!("línea {}: out_count inválido ({})", line_no, e))?;
                    let out_toggle: u8 = tg
                        .parse()
                        .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
                    let id = next.spawn_assembler_tier(ix, iy, tier, d, recipe);
                    next.assemblers.insert(
                        id,
                        Assembler {
                            tier: tier.max(1),
                            dir: d,
                            recipe,
                            timer: tm,
                            in_a,
                            in_b,
                            in_c,
                            out_count,
                            out_toggle,
                        },
                    );
                }
                // Formato v3: SPLITTER x y dir buf rr
                ["SPLITTER", x, y, dir, buf, rr] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let buffer = parse_opt_item(buf, line_no)?;
                    let rr_idx: u8 = rr
                        .parse()
                        .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
                    let id = next.spawn_splitter(ix, iy, d);
                    next.splitters.insert(
                        id,
                        Splitter {
                            dir: d,
                            buffer,
                            rr_index: rr_idx % 3,
                            filter_left: None,
                        },
                    );
                }
                // Formato v4: SPLITTER x y dir buf rr filter_left
                ["SPLITTER", x, y, dir, buf, rr, flt] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let buffer = parse_opt_item(buf, line_no)?;
                    let rr_idx: u8 = rr
                        .parse()
                        .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
                    let filter_left = parse_opt_item(flt, line_no)?;
                    let id = next.spawn_splitter(ix, iy, d);
                    next.splitters.insert(
                        id,
                        Splitter {
                            dir: d,
                            buffer,
                            rr_index: rr_idx % 3,
                            filter_left,
                        },
                    );
                }
                // Formato v1/v2: SILO x y ore_count
                ["SILO", x, y, count] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let c: u32 = count
                        .parse()
                        .map_err(|e| format!("línea {}: count inválido ({})", line_no, e))?;
                    let id = next.spawn_silo(ix, iy);
                    next.silos.insert(
                        id,
                        Silo {
                            ore_count: c,
                            plate_count: 0,
                            extra: ItemBag::new(),
                        },
                    );
                }
                // Formato v3/v4: SILO x y ore_count plate_count
                ["SILO", x, y, ore_c, plate_c] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let oc: u32 = ore_c
                        .parse()
                        .map_err(|e| format!("línea {}: ore_count inválido ({})", line_no, e))?;
                    let pc: u32 = plate_c
                        .parse()
                        .map_err(|e| format!("línea {}: plate_count inválido ({})", line_no, e))?;
                    let id = next.spawn_silo(ix, iy);
                    next.silos.insert(
                        id,
                        Silo {
                            ore_count: oc,
                            plate_count: pc,
                            extra: ItemBag::new(),
                        },
                    );
                }
                // Formato v5: SILO2 x y c0 c1 c2 c3 c4 c5 c6
                ["SILO2", x, y, counts @ ..] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let id = next.spawn_silo(ix, iy);
                    let mut silo = Silo::default();
                    for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                        let v: u32 = tok.parse().map_err(|e| {
                            format!("línea {}: cuenta SILO2 inválida ({})", line_no, e)
                        })?;
                        if let Some(it) = ItemType::from_index(idx) {
                            silo.add_item(it, v);
                        }
                    }
                    next.silos.insert(id, silo);
                }
                // Formato v6: LAB x y dir modules timer research_time
                ["LAB", x, y, dir, mods_s, tm_s, rt_s] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let mods: u8 = mods_s
                        .parse()
                        .map_err(|e| format!("línea {}: módulos LAB inválidos ({})", line_no, e))?;
                    let tm = parse_f32(tm_s, line_no, "timer")?;
                    let rt = parse_f32(rt_s, line_no, "research_time")?;
                    let id = next.spawn_lab(ix, iy, d);
                    next.labs.insert(
                        id,
                        Lab {
                            dir: d,
                            project: None,
                            modules: mods.min(LAB_MAX_MODULES),
                            timer: tm.max(0.0),
                            research_time: rt.max(0.1),
                        },
                    );
                }
                ["POWER_POLE", x, y] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    next.spawn_power_pole(ix, iy);
                }
                ["COAL_GEN", x, y, dir, coal_s, bt_s, rest @ ..] => {
                    let ix = parse_i32(x, line_no, "x")?;
                    let iy = parse_i32(y, line_no, "y")?;
                    let d = parse_dir(dir, line_no)?;
                    let coal: u8 = coal_s.parse().map_err(|e| {
                        format!("línea {}: carbón COAL_GEN inválido ({})", line_no, e)
                    })?;
                    let bt = parse_f32(bt_s, line_no, "burn_timer")?;
                    let wood: u8 = if let Some(w_s) = rest.first() {
                        w_s.parse().map_err(|e| {
                            format!("línea {}: madera COAL_GEN inválida ({})", line_no, e)
                        })?
                    } else {
                        0
                    };
                    let bmax: f32 = if let Some(bm_s) = rest.get(1) {
                        parse_f32(bm_s, line_no, "burn_max")?
                    } else {
                        COAL_GEN_BURN_TIME
                    };
                    let id = next.spawn_coal_generator(ix, iy, d);
                    next.coal_generators.insert(
                        id,
                        CoalGenerator {
                            dir: d,
                            coal: coal.min(COAL_GEN_MAX_COAL),
                            wood: wood.min(COAL_GEN_MAX_WOOD),
                            burn_timer: bt.max(0.0),
                            burn_max: bmax.max(0.1),
                        },
                    );
                }
                _ => {
                    return Err(format!(
                        "línea {}: instrucción desconocida '{}'",
                        line_no, line
                    ));
                }
            }
        }
        if !has_planet_tag && next.require_veins {
            next.procedural_planet = true;
            next.pave_landing_zone();
            next.ensure_chunks_around(14, 10, 2);
            next.explore_chunks_around(14, 10, 1);
        }
        next.refresh_power();
        for (id, x, y) in links {
            let target = next.depot_at(x, y);
            next.depots.get_mut(id).unwrap().target_depot = target;
        }
        for (ln, v) in truck_lines {
            if v.len() < 11 + ItemType::COUNT {
                return Err("TRUCK incompleto".into());
            }
            let h = next
                .depot_at(parse_i32(&v[0], ln, "hx")?, parse_i32(&v[1], ln, "hy")?)
                .ok_or("origen ausente")?;
            let t = next
                .depot_at(parse_i32(&v[2], ln, "tx")?, parse_i32(&v[3], ln, "ty")?)
                .ok_or("destino ausente")?;
            let state = match v[4].as_str() {
                "0" => TruckState::Loading,
                "1" => TruckState::ToTarget,
                "2" => TruckState::Unloading,
                "3" => TruckState::Returning,
                _ => return Err("estado inválido".into()),
            };
            let x = parse_f32(&v[5], ln, "x")?;
            let y = parse_f32(&v[6], ln, "y")?;
            let goal_id = if state == TruckState::Returning { h } else { t };
            let goal = next.truck_dock(goal_id);
            let route = if matches!(state, TruckState::Returning | TruckState::ToTarget) {
                goal.map(|g| next.compute_truck_route((x.floor() as i32, y.floor() as i32), g))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let mut cargo = ItemBag::new();
            for i in 0..ItemType::COUNT {
                cargo.counts[i] = v[11 + i].parse().map_err(|_| "carga inválida")?;
            }
            let id = next.entities.alloc();
            next.trucks.insert(
                id,
                CargoTruck {
                    home_depot: h,
                    target_depot: t,
                    state,
                    x,
                    y,
                    yaw: parse_f32(&v[7], ln, "yaw")?,
                    wait_timer: parse_f32(&v[8], ln, "wait")?,
                    wheel_spin: parse_f32(&v[9], ln, "wheel")?,
                    on_highway: v[10] == "1",
                    cargo,
                    waypoints: route,
                    wp_index: 0,
                },
            );
        }
        if !data.lines().any(|l| l.trim() == "# Autofact save v11") {
            next.research.active_tech = None;
            next.pod_lab.timer = 0.0;
        }
        *self = next;
        Ok(())
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        fs::write(path, self.save_to_string()).map_err(|e| format!("no se pudo guardar: {:?}", e))
    }

    pub fn load(&mut self, path: &str) -> Result<(), String> {
        let data = fs::read_to_string(path).map_err(|e| format!("no se pudo leer: {:?}", e))?;
        self.load_from_str(&data)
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
mod tests {
    use super::*;
    use crate::TICK_DT;
    #[test]
    fn v09_research_needs_explicit_project_and_never_auto_advances() {
        let mut w = World::new();
        assert_eq!(w.research.active_tech, None);
        let id = w.spawn_lab(4, 4, Dir::East);
        w.labs.get_mut(id).unwrap().modules = 8;
        w.pod_lab.modules = 8;
        for _ in 0..100 {
            w.step(0.05);
        }
        assert_eq!(w.labs.get(id).unwrap().modules, 8);
        assert_eq!(w.pod_lab.modules, 8);
        assert_eq!(w.research.total_modules_consumed, 0);
        assert!(w.set_lab_project(id, Some(TechId::ModularLabs)));
        for _ in 0..200 {
            w.step(0.05);
        }
        assert!(w.research.is_unlocked(TechId::ModularLabs));
        assert_eq!(w.labs.get(id).unwrap().project, None);
        assert_eq!(w.research.active_tech, None);
        assert_eq!(w.pod_lab.modules, 8);
        w.labs.get_mut(id).unwrap().modules = 8;
        for _ in 0..100 {
            w.step(0.05);
        }
        assert_eq!(w.labs.get(id).unwrap().modules, 8);
        assert_eq!(w.research.progress[TechId::LogisticNetwork.index()], 0);
    }

    #[test]
    fn v09_labs_have_independent_assignments_shared_progress_and_save() {
        let mut w = World::new();
        w.research.unlock(TechId::ModularLabs);
        let a = w.spawn_lab(4, 4, Dir::East);
        let b = w.spawn_lab(8, 4, Dir::East);
        let c = w.spawn_lab(12, 4, Dir::East);
        for id in [a, b, c] {
            w.labs.get_mut(id).unwrap().modules = 8;
        }
        assert!(w.set_lab_project(a, Some(TechId::LogisticNetwork)));
        assert!(w.set_lab_project(b, Some(TechId::AssemblerMk2)));
        assert!(!w.set_lab_project(c, Some(TechId::OrbitalTransponder)));
        w.step(1.0);
        assert_eq!(w.research.progress[1], 1);
        assert_eq!(w.research.progress[2], 1);
        assert_eq!(w.labs.get(c).unwrap().modules, 8);
        assert!(w.set_lab_project(b, Some(TechId::LogisticNetwork)));
        w.step(1.0);
        assert_eq!(w.research.progress[1], 3);
        assert_eq!(w.research.progress[2], 1);
        w.disabled_entities.insert(a);
        let save = w.save_to_string();
        let mut loaded = World::new();
        loaded.load_from_str(&save).unwrap();
        assert_eq!(loaded.save_to_string(), save);
        let a2 = loaded.lab_at(4, 4).unwrap();
        assert_eq!(
            loaded.labs.get(a2).unwrap().project,
            Some(TechId::LogisticNetwork)
        );
        assert!(loaded.disabled_entities.contains(&a2));
        assert_eq!(
            loaded
                .labs
                .get(loaded.lab_at(12, 4).unwrap())
                .unwrap()
                .project,
            None
        );
    }

    #[test]
    fn v09_completed_project_clears_other_labs_without_wasting_chips() {
        let mut w = World::new();
        let a = w.spawn_lab(4, 4, Dir::East);
        let b = w.spawn_lab(8, 4, Dir::East);
        w.research.progress[0] = 7;
        for id in [a, b] {
            w.labs.get_mut(id).unwrap().modules = 8;
            assert!(w.set_lab_project(id, Some(TechId::ModularLabs)));
        }
        w.pod_lab.modules = 8;
        w.research.active_tech = Some(TechId::ModularLabs);
        w.step(1.5);
        assert_eq!(w.research.progress[0], 8);
        assert_eq!(w.research.active_tech, None);
        assert_eq!(w.pod_lab.modules, 7);
        for id in [a, b] {
            assert_eq!(w.labs.get(id).unwrap().modules, 8);
            assert_eq!(w.labs.get(id).unwrap().project, None);
        }
    }

    #[test]
    fn v09_manual_and_machine_share_finite_stock_and_blocked_output_is_free() {
        let mut w = World::new();
        w.require_veins = true;
        w.resources.insert((4, 4), ItemType::Ore);
        w.vein_stock.insert((4, 4), 3);
        assert!(w.harvest_laser_target(4, 4).is_some());
        assert_eq!(w.vein_remaining(4, 4), 2);
        let miner = w.spawn_miner(4, 4, 0.1, ItemType::Ore);
        for _ in 0..20 {
            w.step(0.05);
        }
        assert_eq!(w.vein_remaining(4, 4), 2);
        let silo = w.spawn_silo(5, 4);
        w.step(0.1);
        assert_eq!(w.vein_remaining(4, 4), 1);
        w.step(0.1);
        assert_eq!(w.vein_remaining(4, 4), 0);
        assert_eq!(w.resource_at(4, 4), None);
        assert_eq!(w.vein_stock.get(&(4, 4)), Some(&0));
        for _ in 0..20 {
            w.step(0.1);
        }
        assert_eq!(w.silos.get(silo).unwrap().count_of(ItemType::Ore), 2);
        assert_eq!(w.backpack.get(ItemType::Ore), 1);
        assert!(w.miners.get(miner).is_some());
        let save = w.save_to_string();
        let mut loaded = World::new();
        loaded.load_from_str(&save).unwrap();
        assert_eq!(loaded.vein_remaining(4, 4), 0);
        assert_eq!(loaded.resource_at(4, 4), None);
        assert_eq!(loaded.save_to_string(), save);
    }

    #[test]
    fn v09_exhausted_procedural_veins_never_regenerate_and_old_saves_are_idle() {
        let mut w = World::starter();
        let (&(x, y), _) = w.resources.iter().next().unwrap();
        w.vein_stock.insert((x, y), 1);
        assert!(w.extract_vein_unit(x, y).is_some());
        let coord = ChunkCoord::from_cell(x, y);
        w.generated_chunks.remove(&coord);
        w.ensure_chunk_generated(coord);
        assert_eq!(w.resource_at(x, y), None);
        let save = w.save_to_string();
        let mut loaded = World::new();
        loaded.load_from_str(&save).unwrap();
        assert_eq!(loaded.resource_at(x, y), None);
        assert_eq!(loaded.vein_stock.get(&(x, y)), Some(&0));
        loaded.research.active_tech = Some(TechId::ModularLabs);
        let old = loaded
            .save_to_string()
            .replace("# Autofact save v11", "# Autofact save v10");
        loaded.load_from_str(&old).unwrap();
        assert_eq!(loaded.research.active_tech, None);
        let mut legacy = World::new();
        legacy
            .load_from_str("# Autofact save v9\nVEIN 4 4 ore\n")
            .unwrap();
        assert_eq!(
            legacy.vein_remaining(4, 4),
            legacy.initial_vein_amount(4, 4)
        );
        legacy.planet_seed = i64::MAX as u64;
        assert!(legacy.initial_vein_amount(i32::MAX, i32::MIN) > 0);
        legacy.planet_seed = u64::MAX;
        assert!(legacy.initial_vein_amount(10, 10) > 0);
    }

    #[test]
    fn v09_machine_deposit_is_compatible_bounded_and_collection_preserves_items() {
        let mut w = World::new();
        let asm = w.spawn_assembler(4, 4, Dir::East, RecipeId::CopperWire);
        w.backpack.add(ItemType::CopperPlate, 30);
        w.backpack.add(ItemType::Wood, 5);
        assert_eq!(w.deposit_backpack_to_machine(asm), 10);
        assert_eq!(w.backpack.get(ItemType::CopperPlate), 20);
        assert_eq!(w.backpack.get(ItemType::Wood), 5);
        w.set_assembler_recipe(asm, RecipeId::IronGear);
        assert_eq!(w.backpack.get(ItemType::CopperPlate), 30);
        let gen = w.spawn_coal_generator(8, 4, Dir::East);
        w.backpack.add(ItemType::Coal, 3);
        assert_eq!(w.deposit_backpack_to_machine(gen), 8);
        assert_eq!(w.collect_entity_to_backpack(gen), 8);
        assert_eq!(w.backpack.get(ItemType::Wood), 5);
        assert_eq!(w.backpack.get(ItemType::Coal), 3);
        let belt = w.spawn_belt(12, 4, Dir::East);
        w.belts.get_mut(belt).unwrap().item = Some(ItemType::Ore);
        assert_eq!(w.collect_entity_to_backpack(belt), 1);
        assert_eq!(w.collect_entity_to_backpack(belt), 0);
        let splitter = w.spawn_splitter(14, 4, Dir::East);
        w.splitters.get_mut(splitter).unwrap().buffer = Some(ItemType::Plate);
        assert_eq!(w.collect_entity_to_backpack(splitter), 1);
        assert_eq!(w.backpack.get(ItemType::Plate), 1);
    }

    #[test]
    fn v09_standby_freezes_production_transport_and_research() {
        let mut w = World::new();
        let sm = w.spawn_smelter(4, 4, Dir::East, 1.0);
        let dest = w.spawn_silo(6, 4);
        {
            let s = w.smelters.get_mut(sm).unwrap();
            s.input_ore = 3;
            s.active_ore = Some(ItemType::Ore);
            s.output_plates = 2;
        }
        let lab = w.spawn_lab(9, 4, Dir::East);
        w.labs.get_mut(lab).unwrap().modules = 8;
        w.set_lab_project(lab, Some(TechId::ModularLabs));
        let belt = w.spawn_belt(14, 4, Dir::East);
        w.belts.get_mut(belt).unwrap().item = Some(ItemType::Wood);
        for id in [sm, lab, belt] {
            w.disabled_entities.insert(id);
        }
        for _ in 0..100 {
            w.step(0.05);
        }
        let s = w.smelters.get(sm).unwrap();
        assert_eq!(s.input_ore, 3);
        assert_eq!(s.output_plates, 2);
        assert_eq!(w.silos.get(dest).unwrap().count_of(ItemType::Plate), 0);
        assert_eq!(w.labs.get(lab).unwrap().modules, 8);
        assert_eq!(w.research.progress[0], 0);
        assert_eq!(w.belts.get(belt).unwrap().progress, 0.0);
        w.disabled_entities.clear();
        for _ in 0..60 {
            w.step(0.05);
        }
        assert!(w.silos.get(dest).unwrap().count_of(ItemType::Plate) > 0);
        assert!(w.research.progress[0] > 0);
    }

    #[test]
    fn smart_chip_from_raw_ores_reserves_chains_saves_and_cancels() {
        let mut w = World::new();
        w.logistic_network_unlocked = false;
        w.backpack.add(ItemType::Ore, 2);
        w.backpack.add(ItemType::CopperOre, 1);
        assert_eq!(w.max_smart_craftable(HandRecipeId::CraftModule), 1);
        assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 1), 1);
        assert!(w.backpack.is_empty());
        assert_eq!(w.hand_craft.queue.len(), 6);
        assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 1), 0);
        w.step(0.7);
        let save = w.save_to_string();
        let mut loaded = World::new();
        loaded.load_from_str(&save).unwrap();
        assert_eq!(loaded.save_to_string(), save);
        for _ in 0..120 {
            loaded.step(0.05);
        }
        assert_eq!(loaded.backpack.get(ItemType::Circuit), 1);
        assert!(loaded.hand_craft.staging.is_empty());
        assert!(loaded.hand_craft.queue.is_empty());
        w.cancel_hand_craft(0, true);
        assert_eq!(
            w.backpack.get(ItemType::Ore) + w.backpack.get(ItemType::Plate),
            2
        );
        assert_eq!(w.backpack.get(ItemType::CopperOre), 1);
        assert!(w.hand_craft.queue.is_empty());
        // Un plan imposible no descuenta recursos.
        let before = w.backpack;
        assert_eq!(w.enqueue_hand_craft_smart(HandRecipeId::CraftModule, 2), 1);
        assert_eq!(before.get(ItemType::CopperOre), 1);
        w.cancel_hand_craft(0, true);
        assert_eq!(w.backpack, before);
    }

    #[test]
    fn truck_delivery_roundtrip_belt_unload_and_cargo_rescue_v10() {
        let mut w = World::new();
        let h = w.spawn_depot(2, 2, Dir::East);
        let d = w.spawn_depot(20, 2, Dir::East);
        w.depots.get_mut(h).unwrap().storage.add(ItemType::Ore, 50);
        assert!(w.set_depot_target(h, d));
        assert!(!w.set_depot_target(h, h));
        for _ in 0..30 {
            w.step(0.05);
        }
        assert_eq!(w.trucks.iter().count(), 1);
        assert_eq!(w.trucks.iter().next().unwrap().1.cargo.total(), 24);
        let text = w.save_to_string();
        assert!(text.contains("TRUCK"));
        assert!(text.starts_with("# Autofact save v11"));
        let mut loaded = World::new();
        loaded.load_from_str(&text).unwrap();
        assert_eq!(loaded.save_to_string(), text);
        for _ in 0..700 {
            loaded.step(0.05);
        }
        let dest = loaded.depot_at(20, 2).unwrap();
        assert_eq!(
            loaded.depots.get(dest).unwrap().storage.get(ItemType::Ore),
            50
        );
        // Las cintas frontales NO ocupan el muelle de camiones.
        let b = loaded.spawn_belt(22, 2, Dir::East);
        loaded.spawn_belt(23, 2, Dir::East);
        loaded.step(0.05);
        assert_eq!(loaded.belts.get(b).unwrap().item, Some(ItemType::Ore));
        assert!(loaded.truck_dock(dest).is_some());
        // Quitar el destino durante un viaje rescata cada unidad de la flota.
        w.despawn(d);
        let total = w.depots.get(h).unwrap().storage.total() + w.backpack.total();
        assert_eq!(total, 50);
        assert_eq!(w.trucks.iter().count(), 0);
        w.demolish_at(2, 2, BuildMode::Sandbox).unwrap();
        assert_eq!(w.backpack.total(), 50);
    }

    #[test]
    fn truck_astar_avoids_obstacles_prefers_roads_and_never_teleports() {
        let mut w = World::new();
        for x in 2..=14 {
            w.place_slab(x, 7, BuildMode::Sandbox).unwrap();
        }
        let route = w.compute_truck_route((2, 8), (14, 8));
        assert!(route.iter().any(|&(_, y)| y == 7.5));
        w.spawn_silo(8, 7);
        let route = w.compute_truck_route((2, 8), (14, 8));
        assert!(!route
            .iter()
            .any(|&(x, y)| (x.floor() as i32, y.floor() as i32) == (8, 7)));
        let h = w.spawn_depot(2, 2, Dir::East);
        let d = w.spawn_depot(20, 2, Dir::East);
        for x in 0..=7 {
            w.spawn_silo(x, 0);
            w.spawn_silo(x, 6);
        }
        for y in 1..6 {
            w.spawn_silo(0, y);
            w.spawn_silo(7, y);
        }
        w.depots
            .get_mut(h)
            .unwrap()
            .storage
            .add(ItemType::Plate, 24);
        w.set_depot_target(h, d);
        for _ in 0..120 {
            w.step(0.05);
        }
        assert!(w.depots.get(d).unwrap().storage.is_empty());
        let tr = w.trucks.iter().next().unwrap().1;
        assert_eq!(tr.cargo.total(), 24);
        assert!(tr.x < 7.0);
        w.despawn_at(7, 2);
        for _ in 0..200 {
            w.step(0.05);
        }
        assert_eq!(w.depots.get(d).unwrap().storage.get(ItemType::Plate), 24);
    }

    #[test]
    fn depot_filters_capacity_and_inserter_loading_work() {
        let mut w = World::new();
        let d = w.spawn_depot(4, 4, Dir::East);
        w.depots.get_mut(d).unwrap().filter = Some(ItemType::CopperOre);
        let b = w.spawn_belt(3, 4, Dir::East);
        w.belts.get_mut(b).unwrap().item = Some(ItemType::Ore);
        for _ in 0..30 {
            w.step(0.05);
        }
        assert_eq!(w.belts.get(b).unwrap().item, Some(ItemType::Ore));
        w.belts.get_mut(b).unwrap().item = Some(ItemType::CopperOre);
        for _ in 0..30 {
            w.step(0.05);
        }
        assert_eq!(w.depots.get(d).unwrap().storage.total(), 1);
        // Brazo extrae de estación hacia almacén.
        w.spawn_inserter(3, 5, Dir::West, Some(ItemType::CopperOre));
        let s = w.spawn_silo(2, 5);
        for _ in 0..50 {
            w.step(0.05);
        }
        assert_eq!(w.silos.get(s).unwrap().count_of(ItemType::CopperOre), 1);
        w.despawn_at(3, 5);
        let dep = w.depots.get_mut(d).unwrap();
        dep.storage.add(ItemType::CopperOre, DEPOT_MAX_ITEMS);
        w.belts.get_mut(b).unwrap().item = Some(ItemType::CopperOre);
        for _ in 0..30 {
            w.step(0.05);
        }
        assert!(w.belts.get(b).unwrap().item.is_some());
    }

    #[test]
    fn save_load_roundtrip_v3_and_v1_compat() {
        let mut w = World::demo();
        for _ in 0..160 {
            w.step(TICK_DT);
        }
        let saved = w.save_to_string();
        let mut w2 = World::new();
        w2.load_from_str(&saved).expect("load v3");

        assert_eq!(w2.require_veins, w.require_veins);
        assert_eq!(w2.resources.len(), w.resources.len());
        assert_eq!(w2.entities.alive, w.entities.alive);

        for _ in 0..60 {
            w.step(TICK_DT);
            w2.step(TICK_DT);
        }
        let p1: u32 = w.silos.iter().map(|(_, s)| s.plate_count).sum();
        let p2: u32 = w2.silos.iter().map(|(_, s)| s.plate_count).sum();
        assert!(p1 > 0, "el mundo demo debe producir placas refinadas");
        assert_eq!(
            p1, p2,
            "la simulación post-carga debe ser 100% determinista"
        );

        let v1_text = "# Autofact save v1\nMINER 0 0 0.5 ore\nBELT 1 0 E ore 0.5\nSILO 2 0 7\n";
        let mut w_v1 = World::new();
        w_v1.load_from_str(v1_text).expect("load v1");
        assert_eq!(w_v1.entities.alive, 3);
        let sid = w_v1.silo_at(2, 0).unwrap();
        assert_eq!(w_v1.silos.get(sid).unwrap().total(), 7);
    }

    #[test]
    fn smelter_2x2_footprint_blocks_all_four_cells_and_cleans_up() {
        let mut w = World::new();
        let sm = w
            .try_spawn_smelter(10, 10, Dir::East, 1.0)
            .expect("spawn 2x2");
        assert_eq!(w.entities.alive, 1);
        assert_eq!(w.spatial_entries().count(), 1);

        // Las 4 celdas (10,10), (11,10), (10,11), (11,11) deben apuntar a `sm`
        for dy in 0..2 {
            for dx in 0..2 {
                assert_eq!(w.smelter_at(10 + dx, 10 + dy), Some(sm));
                assert_eq!(
                    w.try_spawn_belt(10 + dx, 10 + dy, Dir::East),
                    Err(PlaceError::Occupied(sm))
                );
            }
        }
        // Otra fundición 2x2 solapada parcialmente en (9,9) también debe bloquearse
        assert_eq!(
            w.try_spawn_smelter(9, 9, Dir::East, 1.0),
            Err(PlaceError::Occupied(sm))
        );

        // Demoler haciendo clic en la esquina inferior-derecha (11,11) libera las 4 celdas
        assert_eq!(w.despawn_at(11, 11), Some(sm));
        assert_eq!(w.entities.alive, 0);
        for dy in 0..2 {
            for dx in 0..2 {
                assert!(!w.is_occupied(10 + dx, 10 + dy));
            }
        }
    }

    #[test]
    fn smelter_and_directional_splitter_balance_1_to_2_and_1_to_3() {
        let mut w = World::new();
        // Minero -> Cinta -> Fundición 2x2 -> Cinta -> Splitter -> 3 Silos (Izq, Frente, Der)
        w.spawn_miner(0, 0, 0.4, ItemType::Ore);
        w.spawn_belt(1, 0, Dir::East);
        w.spawn_smelter(2, 0, Dir::East, 0.5);
        w.spawn_belt(4, 0, Dir::East);
        w.spawn_belt(4, 1, Dir::North); // reencamina boca inferior hacia (4,0)
        w.spawn_splitter(5, 0, Dir::East);

        let s_left = w.spawn_silo(5, -1);
        let s_front = w.spawn_silo(6, 0);
        let s_right = w.spawn_silo(5, 1);

        for _ in 0..400 {
            w.step(TICK_DT);
        }

        let c_l = w.silos.get(s_left).unwrap().plate_count;
        let c_f = w.silos.get(s_front).unwrap().plate_count;
        let c_r = w.silos.get(s_right).unwrap().plate_count;
        assert!(
            c_l >= 8 && c_f >= 8 && c_r >= 8,
            "debe producir abundantes placas"
        );
        // En reparto round-robin 1:1:1 la diferencia máxima entre ramas nunca supera 1 item
        assert!((c_l as i32 - c_f as i32).abs() <= 1);
        assert!((c_f as i32 - c_r as i32).abs() <= 1);
        assert_eq!(w.silos.get(s_left).unwrap().ore_count, 0);
    }

    #[test]
    fn spatial_index_prevents_overlap_and_cleans_on_despawn() {
        let mut w = World::new();
        w.require_veins = true;
        assert_eq!(
            w.try_spawn_miner(5, 5, Dir::East, 0.5, ItemType::Ore),
            Err(PlaceError::MissingResourceVein)
        );
        w.set_resource(5, 5, ItemType::Ore);
        let m = w
            .try_spawn_miner(5, 5, Dir::South, 0.5, ItemType::Ore)
            .unwrap();
        assert_eq!(
            w.try_spawn_belt(5, 5, Dir::East),
            Err(PlaceError::Occupied(m))
        );
        assert_eq!(w.despawn_at(5, 5), Some(m));
        assert!(w.try_spawn_belt(5, 5, Dir::West).is_ok());
    }

    #[test]
    fn belt_throughput_is_100_percent_independent_of_build_order() {
        let mut w_fwd = World::new();
        w_fwd.spawn_miner(0, 0, 0.5, ItemType::Ore);
        for x in 1..=10 {
            w_fwd.spawn_belt(x, 0, Dir::East);
        }
        w_fwd.spawn_silo(11, 0);

        let mut w_rev = World::new();
        w_rev.spawn_silo(11, 0);
        for x in (1..=10).rev() {
            w_rev.spawn_belt(x, 0, Dir::East);
        }
        w_rev.spawn_miner(0, 0, 0.5, ItemType::Ore);

        for _ in 0..300 {
            w_fwd.step(TICK_DT);
            w_rev.step(TICK_DT);
        }

        let s_fwd = w_fwd
            .silos
            .get(w_fwd.silo_at(11, 0).unwrap())
            .unwrap()
            .total();
        let s_rev = w_rev
            .silos
            .get(w_rev.silo_at(11, 0).unwrap())
            .unwrap()
            .total();
        assert_eq!(s_fwd, s_rev);
        assert!(s_fwd >= 19);
    }

    #[test]
    fn closed_belt_loop_rotates_without_deadlock() {
        let mut w = World::new();
        let b_n = w.spawn_belt(0, 0, Dir::East);
        let b_e = w.spawn_belt(1, 0, Dir::South);
        let b_s = w.spawn_belt(1, 1, Dir::West);
        let b_w = w.spawn_belt(0, 1, Dir::North);

        w.belts.get_mut(b_n).unwrap().item = Some(ItemType::Ore);
        w.belts.get_mut(b_n).unwrap().progress = 1.0;
        w.belts.get_mut(b_e).unwrap().item = Some(ItemType::Plate);
        w.belts.get_mut(b_e).unwrap().progress = 1.0;
        w.belts.get_mut(b_s).unwrap().item = Some(ItemType::Ore);
        w.belts.get_mut(b_s).unwrap().progress = 1.0;
        w.belts.get_mut(b_w).unwrap().item = Some(ItemType::Plate);
        w.belts.get_mut(b_w).unwrap().progress = 1.0;

        w.step(TICK_DT);

        assert_eq!(w.belts.get(b_e).unwrap().item, Some(ItemType::Ore));
        assert_eq!(w.belts.get(b_s).unwrap().item, Some(ItemType::Plate));
        assert_eq!(w.belts.get(b_w).unwrap().item, Some(ItemType::Ore));
        assert_eq!(w.belts.get(b_n).unwrap().item, Some(ItemType::Plate));
    }

    #[test]
    fn miners_extract_in_all_four_directions() {
        for dir in [Dir::North, Dir::East, Dir::South, Dir::West] {
            let mut w = World::new();
            w.require_veins = true;
            w.set_resource(0, 0, ItemType::Ore);
            w.spawn_miner_dir(0, 0, dir, 0.5, ItemType::Ore);
            let (dx, dy) = dir.delta();
            w.spawn_belt(dx, dy, dir);
            w.spawn_silo(dx * 2, dy * 2);

            for _ in 0..60 {
                w.step(TICK_DT);
            }
            let sid = w.silo_at(dx * 2, dy * 2).unwrap();
            assert!(w.silos.get(sid).unwrap().total() >= 3);
        }
    }

    #[test]
    fn cost_mode_spends_rotates_free_and_refunds_plates() {
        let mut w = World::new();
        w.require_veins = true;
        w.set_resource(2, 2, ItemType::Ore);

        let s1 = w.spawn_silo(0, 0);
        let s2 = w.spawn_silo(0, 1);
        w.silos.get_mut(s1).unwrap().plate_count = 6;
        w.silos.get_mut(s2).unwrap().plate_count = 10;
        assert_eq!(w.total_plates_in_silos(), 16);

        // Minero fuera de veta falla sin gastar placas
        assert_eq!(
            w.build_structure(BuildKind::Miner, 5, 5, Dir::East, BuildMode::Cost),
            Err(PlaceError::MissingResourceVein)
        );
        assert_eq!(w.total_plates_in_silos(), 16);

        // Fundición 2×2 cuesta 12 -> quedan 4 placas repartidas limpiamente
        let sm_id = w
            .build_structure(BuildKind::Smelter, 4, 4, Dir::East, BuildMode::Cost)
            .unwrap();
        assert_eq!(w.total_plates_in_silos(), 4);
        assert_eq!(w.kind_of(sm_id), Some(BuildKind::Smelter));

        // Minero cuesta 8 pero solo quedan 4 -> InsufficientPlates
        assert_eq!(
            w.build_structure(BuildKind::Miner, 2, 2, Dir::East, BuildMode::Cost),
            Err(PlaceError::InsufficientPlates {
                needed: 8,
                available: 4
            })
        );

        // Cinta cuesta 1 -> quedan 3 placas; girarla en el sitio cuesta 0 y conserva el ítem
        let b_id = w
            .build_structure(BuildKind::Belt, 6, 4, Dir::East, BuildMode::Cost)
            .unwrap();
        assert_eq!(w.total_plates_in_silos(), 3);
        w.belts.get_mut(b_id).unwrap().item = Some(ItemType::Plate);
        let b_same = w
            .build_structure(BuildKind::Belt, 6, 4, Dir::South, BuildMode::Cost)
            .unwrap();
        assert_eq!(b_id, b_same);
        assert_eq!(w.total_plates_in_silos(), 3);
        assert_eq!(w.belts.get(b_id).unwrap().dir, Dir::South);
        assert_eq!(w.belts.get(b_id).unwrap().item, Some(ItemType::Plate));

        // Demoler cualquier celda de la Fundición 2×2 reembolsa las 12 placas -> 15 placas
        let dem = w.demolish_at(5, 5, BuildMode::Cost);
        assert_eq!(dem, Some((BuildKind::Smelter, 12)));
        assert_eq!(w.total_plates_in_silos(), 15);
    }

    #[test]
    fn starter_world_bootstraps_smelting_line_in_cost_mode() {
        let mut w = World::starter();
        assert!(!w.logistic_network_unlocked);
        assert_eq!(w.backpack.get(ItemType::Plate), 36);
        assert_eq!(w.total_plates_in_silos(), 0);

        // Con las 36 placas iniciales en la Mochila construimos:
        // Minero en (6,7) [8] + cinta (7,7) [1] + Fundición 2×2 en (8,7) [12] + 6 cintas al Silo (13,10) [6]
        w.build_structure(BuildKind::Miner, 6, 7, Dir::East, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 7, 7, Dir::East, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Smelter, 8, 7, Dir::East, BuildMode::Cost)
            .unwrap();
        // Bocas frontales (10,7) y (10,8) bajan hacia (13,10)
        w.build_structure(BuildKind::Belt, 10, 7, Dir::South, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 10, 8, Dir::South, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 10, 9, Dir::South, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 10, 10, Dir::East, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 11, 10, Dir::East, BuildMode::Cost)
            .unwrap();
        w.build_structure(BuildKind::Belt, 12, 10, Dir::East, BuildMode::Cost)
            .unwrap();

        // Gastamos: 8 + 1 + 12 + 6 = 27 placas de la Mochila -> quedan 9 placas en Mochila
        assert_eq!(w.backpack.get(ItemType::Plate), 9);

        // Simulamos 25 segundos (500 ticks): el Silo acumula placas nuevas
        for _ in 0..500 {
            w.step(TICK_DT);
        }
        assert!(w.total_plates_in_silos() >= 12);

        // Con `logistic_network_unlocked == false`, el jugador recoge del Silo a la Mochila (`[G]` / UI)
        let sid = w.silo_at(13, 10).unwrap();
        let collected = w.collect_entity_to_backpack(sid);
        assert!(collected >= 12);
        assert_eq!(w.total_plates_in_silos(), 0);
        assert_eq!(w.backpack.get(ItemType::Plate), 9 + collected);
    }

    #[test]
    fn copper_auto_smelter_and_multi_input_assembler_chain() {
        let mut w = World::new();
        w.require_veins = true;
        w.set_resource(0, 0, ItemType::CopperOre);

        // Minero sobre veta de Cobre (auto-detecta CopperOre al usar build_structure o spawn_miner)
        let m_cu = w
            .build_structure(BuildKind::Miner, 0, 0, Dir::East, BuildMode::Sandbox)
            .unwrap();
        assert_eq!(w.miners.get(m_cu).unwrap().output, ItemType::CopperOre);
        w.miners.get_mut(m_cu).unwrap().interval = 0.40;

        w.spawn_belt(1, 0, Dir::East);
        // Fundición 2×2 en (2,0..3,1) en modo Auto detecta CopperOre -> produce CopperPlate!
        let sm = w.spawn_smelter(2, 0, Dir::East, 0.50);
        w.spawn_belt(4, 0, Dir::East);
        w.spawn_belt(4, 1, Dir::North);

        // Ensambladora #1 en (5,0..6,1): `1 CopperPlate -> 2 CopperWire`
        w.spawn_assembler(5, 0, Dir::East, RecipeId::CopperWire);
        w.spawn_belt(7, 0, Dir::East);
        w.spawn_belt(7, 1, Dir::North);

        // Silo lateral en (8, 3) con IronGear alimentado por Inserter hacia Ensambladora #2 en (8,0..9,1)
        let gear_silo = w.spawn_silo(8, 3);
        w.silos
            .get_mut(gear_silo)
            .unwrap()
            .add_item(ItemType::IronGear, 20);
        w.spawn_inserter(8, 2, Dir::North, Some(ItemType::IronGear));

        // Ensambladora #2 en (8,0..9,1): `1 IronGear + 2 CopperWire -> 1 Circuit (Módulo Mk.1)`
        w.spawn_assembler(8, 0, Dir::East, RecipeId::TelemetryModule);
        w.spawn_belt(10, 0, Dir::East);
        w.spawn_belt(10, 1, Dir::North);
        let tech_silo = w.spawn_silo(11, 0);

        for _ in 0..500 {
            w.step(TICK_DT);
        }

        assert_eq!(
            w.smelters.get(sm).unwrap().active_ore,
            Some(ItemType::CopperOre)
        );
        let circuits = w.silos.get(tech_silo).unwrap().count_of(ItemType::Circuit);
        assert!(
            circuits >= 4,
            "esperaba al menos 4 Módulos Mk.1 ensamblados, obtuvo {}",
            circuits
        );

        // Si bloqueamos la Fundición a Solo Hierro (`SmelterMode::Iron`), devuelve el lote de Cobre a la Mochila y rechaza más Cobre
        w.set_smelter_mode(sm, SmelterMode::Iron);
        assert_eq!(w.smelters.get(sm).unwrap().mode, SmelterMode::Iron);
        assert_eq!(w.smelters.get(sm).unwrap().active_ore, None);
    }

    #[test]
    fn progressive_backpack_economy_and_multi_material_assembler_cost() {
        let mut w = World::new();
        w.logistic_network_unlocked = false;
        let silo = w.spawn_silo(0, 0);
        w.silos.get_mut(silo).unwrap().add_item(ItemType::Plate, 20);
        w.silos
            .get_mut(silo)
            .unwrap()
            .add_item(ItemType::CopperPlate, 10);

        // Sin Red Logística desbloqueada, tener materiales en el Silo NO alcanza si la Mochila está vacía
        assert_eq!(
            w.build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost),
            Err(PlaceError::InsufficientPlates {
                needed: 10,
                available: 0
            })
        );

        // Si cargamos solo Placas Fe en la Mochila, falta Cobre (`InsufficientResource { CopperPlate }`)
        w.backpack.add(ItemType::Plate, 12);
        assert_eq!(
            w.build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost),
            Err(PlaceError::InsufficientResource {
                item: ItemType::CopperPlate,
                needed: 6,
                available: 0
            })
        );

        // Al recoger del Silo cercano (`collect_nearby_to_backpack`), ya podemos construir la Ensambladora Mk.1!
        let moved = w.collect_nearby_to_backpack(1, 1, 2);
        assert_eq!(moved, 30);
        let asm = w
            .build_structure(BuildKind::Assembler, 2, 2, Dir::East, BuildMode::Cost)
            .unwrap();
        assert_eq!(w.kind_of(asm), Some(BuildKind::Assembler));
        assert_eq!(w.backpack.get(ItemType::Plate), 22);
        assert_eq!(w.backpack.get(ItemType::CopperPlate), 4);

        // Demoler devuelve `10 Plate + 6 CopperPlate = 16` unidades a la Mochila
        assert_eq!(
            w.demolish_at(2, 2, BuildMode::Cost),
            Some((BuildKind::Assembler, 16))
        );
        assert_eq!(w.backpack.get(ItemType::Plate), 32);
        assert_eq!(w.backpack.get(ItemType::CopperPlate), 10);
    }

    #[test]
    fn demo_world_produces_circuits_and_saves_v5_losslessly() {
        let mut w = World::demo();
        for _ in 0..420 {
            w.step(TICK_DT);
        }
        let tech_silo = w.silo_at(24, 8).unwrap();
        let circuits = w.silos.get(tech_silo).unwrap().count_of(ItemType::Circuit);
        assert!(
            circuits >= 2,
            "World::demo() debe ensamblar Módulos de Telemetría Mk.1 en vivo (obtuvo {})",
            circuits
        );

        let saved = w.save_to_string();
        assert!(saved.starts_with("# Autofact save v11"));
        let mut w2 = World::new();
        w2.load_from_str(&saved).unwrap();
        assert_eq!(w2.save_to_string(), saved);
    }

    #[test]
    fn underground_belt_auto_pairs_and_crosses_under_belts_and_smelter() {
        let mut w = World::new();
        w.spawn_miner(0, 0, 0.35, ItemType::Ore);
        w.spawn_belt(1, 0, Dir::East);

        // Colocamos Entrada en (2,0) con build_structure -> auto-infiere Entrada (!is_exit)
        let ug_in = w
            .build_structure(BuildKind::Underground, 2, 0, Dir::East, BuildMode::Sandbox)
            .unwrap();
        assert!(!w.undergrounds.get(ug_in).unwrap().is_exit);

        // Entre (3,0)..(5,0) cruzamos una cinta perpendicular Y una Fundición 2×2 entera!
        let cross_belt = w.spawn_belt(3, 0, Dir::South);
        w.belts.get_mut(cross_belt).unwrap().item = Some(ItemType::Plate);
        w.spawn_smelter(4, 0, Dir::North, 1.0); // ocupa (4,0), (5,0), (4,1), (5,1)

        // Colocamos segunda Cinta Subterránea en (6,0) (span = 4 <= UNDERGROUND_MAX_SPAN = 5) -> auto-infiere Salida!
        let ug_out = w
            .build_structure(BuildKind::Underground, 6, 0, Dir::East, BuildMode::Sandbox)
            .unwrap();
        assert!(w.undergrounds.get(ug_out).unwrap().is_exit);
        assert_eq!(
            w.find_underground_exit(Position { x: 2, y: 0 }, Dir::East),
            Some((ug_out, 4))
        );

        let silo = w.spawn_silo(7, 0);
        for _ in 0..160 {
            w.step(TICK_DT);
        }
        // El mineral cruzó limpiamente por debajo sin contaminar la fundición superior ni chocar con la cinta perpendicular
        assert!(w.silos.get(silo).unwrap().ore_count >= 10);
        assert_eq!(
            w.smelters
                .get(w.smelter_at(4, 0).unwrap())
                .unwrap()
                .input_ore,
            0
        );
    }

    #[test]
    fn inserter_extracts_with_filter_and_side_loads_smelter() {
        let mut w = World::new();
        // Silo mixto en (0, 2) con 10 minerales y 10 placas
        let src_silo = w.spawn_silo(0, 2);
        w.silos.get_mut(src_silo).unwrap().ore_count = 10;
        w.silos.get_mut(src_silo).unwrap().plate_count = 10;

        // Brazo 1 en (1, 2) mirando al Este con filtro `Ore` carga lateralmente una Fundición 2×2 en (2, 1)..(3, 2)
        w.spawn_inserter(1, 2, Dir::East, Some(ItemType::Ore));
        let sm = w.spawn_smelter(2, 1, Dir::East, 0.4);

        // Brazo 2 en (4, 1) mirando al Este con filtro `Plate` extrae directamente las placas terminadas de la Fundición hacia un Silo en (5, 1)
        w.spawn_inserter(4, 1, Dir::East, Some(ItemType::Plate));
        let dst_silo = w.spawn_silo(5, 1);

        for _ in 0..320 {
            w.step(TICK_DT);
        }

        // El silo fuente perdió mineral (extraído por Brazo 1 con filtro Ore), pero conservó intactas sus 10 placas!
        assert_eq!(w.silos.get(src_silo).unwrap().plate_count, 10);
        assert!(w.silos.get(src_silo).unwrap().ore_count < 5);
        // La fundición fundió el mineral y el Brazo 2 depositó las placas refinadas en `dst_silo`
        let _ = sm;
        assert!(w.silos.get(dst_silo).unwrap().plate_count >= 5);
        assert_eq!(w.silos.get(dst_silo).unwrap().ore_count, 0);
    }

    #[test]
    fn splitter_filter_left_separates_mixed_belt_cleanly() {
        let mut w = World::new();
        let sp = w.spawn_splitter(5, 5, Dir::East);
        w.splitters.get_mut(sp).unwrap().filter_left = Some(ItemType::Plate);

        let s_left = w.spawn_silo(5, 4); // North = dir.ccw() -> solo Placas!
        let s_front = w.spawn_silo(6, 5); // East = dir -> Mineral
        let s_right = w.spawn_silo(5, 6); // South = dir.cw() -> Mineral

        let feed = w.spawn_belt(4, 5, Dir::East);
        for i in 0..20 {
            w.belts.get_mut(feed).unwrap().item = Some(if i % 2 == 0 {
                ItemType::Plate
            } else {
                ItemType::Ore
            });
            w.belts.get_mut(feed).unwrap().progress = 1.0;
            w.step(TICK_DT);
            w.step(TICK_DT);
        }

        assert_eq!(w.silos.get(s_left).unwrap().plate_count, 10);
        assert_eq!(w.silos.get(s_left).unwrap().ore_count, 0);
        assert_eq!(
            w.silos.get(s_front).unwrap().ore_count + w.silos.get(s_right).unwrap().ore_count,
            10
        );
        assert_eq!(w.silos.get(s_front).unwrap().plate_count, 0);
        assert_eq!(w.silos.get(s_right).unwrap().plate_count, 0);
    }

    #[test]
    fn ev07_belt_research_unlocks_modular_labs_and_daisy_chain_unlocks_logistic_net() {
        let mut w = World::starter();
        assert!(!w.research.is_unlocked(TechId::ModularLabs));
        assert!(!w.logistic_network_unlocked);

        // En Cost mode, construir un Lab antes de investigarlo devuelve `TechLocked`
        w.backpack.add(ItemType::CopperPlate, 20);
        assert_eq!(
            w.build_structure(BuildKind::Lab, 10, 4, Dir::East, BuildMode::Cost),
            Err(PlaceError::TechLocked(TechId::ModularLabs))
        );
        // Tampoco se puede construir encima de la cápsula EV-07 (-4..=-1, 8..=11)
        assert_eq!(
            w.build_structure(BuildKind::Belt, -1, 9, Dir::West, BuildMode::Sandbox),
            Err(PlaceError::ReservedByPod)
        );

        assert!(w.research.select_tech(TechId::ModularLabs));
        // Etapa 1: alimentar 8 Módulos de Telemetría Mk.1 por cinta en (0,9) -> EV-07 (-1,9)
        let silo = w.spawn_silo(2, 9);
        w.silos
            .get_mut(silo)
            .unwrap()
            .add_item(ItemType::Circuit, 8);
        w.spawn_inserter(1, 9, Dir::West, Some(ItemType::Circuit));
        w.spawn_belt(0, 9, Dir::West);

        for _ in 0..420 {
            w.step(TICK_DT);
        }

        // EV-07 absorbió los 8 módulos y desbloqueó `ModularLabs`, avanzando automáticamente a `LogisticNetwork`!
        assert!(w.research.is_unlocked(TechId::ModularLabs));
        assert_eq!(w.research.active_tech, None);

        // Etapa 2: ahora `BuildKind::Lab` se puede construir en Cost mode, alimentado con 1 Poste Eléctrico `(12, 6)` desde `EV-07`, y encadenar Lab #1 -> Brazo -> Lab #2!
        w.build_structure(BuildKind::PowerPole, 12, 6, Dir::East, BuildMode::Cost)
            .unwrap();
        let lab1 = w
            .build_structure(BuildKind::Lab, 10, 4, Dir::East, BuildMode::Cost)
            .unwrap();
        w.spawn_inserter(12, 4, Dir::East, Some(ItemType::Circuit));
        let lab2 = w
            .build_structure(BuildKind::Lab, 13, 4, Dir::East, BuildMode::Cost)
            .unwrap();

        assert!(w.set_lab_project(lab1, Some(TechId::LogisticNetwork)));
        assert!(w.set_lab_project(lab2, Some(TechId::LogisticNetwork)));
        // Cargamos módulos en Lab #1 desde la mochila -> el brazo pasará excedentes al Lab #2 y ambos investigarán en paralelo!
        w.backpack.add(ItemType::Circuit, 15);
        assert_eq!(w.deposit_backpack_to_lab(lab1), 8);
        for _ in 0..240 {
            w.step(TICK_DT);
            if w.backpack.get(ItemType::Circuit) > 0 {
                w.deposit_backpack_to_lab(lab1);
            }
        }
        let _ = lab2;
        assert!(w.research.is_unlocked(TechId::LogisticNetwork));
        assert!(w.logistic_network_unlocked);
    }

    #[test]
    fn assembler_mk2_upgrade_expands_3x3_and_saves_v6_losslessly() {
        let mut w = World::demo();
        w.research.unlock(TechId::AssemblerMk2);
        w.backpack.add(ItemType::Plate, 30);
        w.backpack.add(ItemType::CopperPlate, 30);

        let asm_id = w
            .build_structure(BuildKind::Assembler, 2, 0, Dir::East, BuildMode::Cost)
            .unwrap();
        assert_eq!(w.footprint_of(asm_id), Footprint::TWO);
        w.upgrade_assembler_mk2(asm_id, BuildMode::Cost).unwrap();
        assert_eq!(w.footprint_of(asm_id), Footprint::THREE);
        assert_eq!(w.assemblers.get(asm_id).unwrap().tier, 2);
        assert_eq!(w.entity_at(4, 2), Some(asm_id));

        let saved = w.save_to_string();
        assert!(saved.starts_with("# Autofact save v11"));
        let mut loaded = World::new();
        loaded.load_from_str(&saved).unwrap();
        assert!(loaded.research.is_unlocked(TechId::AssemblerMk2));
        let loaded_asm = loaded.assembler_at(4, 2).unwrap();
        assert_eq!(loaded.assemblers.get(loaded_asm).unwrap().tier, 2);
        assert!(loaded.lab_at(26, 7).is_some());
        assert!(loaded.lab_at(26, 10).is_some());
    }

    #[test]
    fn open_planet_chunks_seed_coal_mining_and_ficsit_slabs_work_deterministically() {
        let mut w_a = World::starter_with_seed(0xCAFE_BABE_1234_5678);
        let mut w_b = World::starter_with_seed(0xCAFE_BABE_1234_5678);
        let w_other = World::starter_with_seed(0x9999_1111_2222_3333);

        // 1) Misma semilla produce exactamente el mismo mapa planetario incluso en chunks lejanos `(3, -2)`
        w_a.ensure_chunks_around(3 * 32 + 10, -2 * 32 + 10, 1);
        w_b.ensure_chunks_around(3 * 32 + 10, -2 * 32 + 10, 1);
        assert_eq!(w_a.resources, w_b.resources);
        assert_ne!(w_a.resources, w_other.resources);

        // 2) Existen vetas procedurales de Carbón Antracita accesibles cerca de la Zona Cero
        let coal_cell = w_a
            .resources
            .iter()
            .find(|(_, &it)| it == ItemType::Coal)
            .map(|(&pos, _)| pos)
            .expect("debe existir al menos una veta procedural de Carbón");
        assert_eq!(
            w_a.place_slab(coal_cell.0, coal_cell.1, BuildMode::Cost),
            Err(PlaceError::CannotPaveVein)
        );

        // 3) Extraer Carbón con un Minero -> Cinta -> Brazo con filtro `Coal` -> Silo
        let (cx, cy) = coal_cell;
        // Limpiar posible veta adyacente para colocar cinta/brazo/silo/poste/generador de prueba limpia
        w_a.remove_resource(cx + 1, cy);
        w_a.remove_resource(cx + 2, cy);
        w_a.remove_resource(cx + 3, cy);
        w_a.remove_resource(cx + 1, cy - 1);
        for dy in -3..=-2 {
            for dx in 0..=1 {
                w_a.remove_resource(cx + dx, cy + dy);
            }
        }
        w_a.spawn_miner_dir(cx, cy, Dir::East, 0.4, ItemType::Coal);
        w_a.spawn_belt(cx + 1, cy, Dir::East);
        w_a.spawn_inserter(cx + 2, cy, Dir::East, Some(ItemType::Coal));
        let coal_silo = w_a.spawn_silo(cx + 3, cy);
        // Alimentar el puesto remoto de Carbón con su propio Poste `7×7` + Generador Térmico local
        w_a.spawn_power_pole(cx + 1, cy - 1);
        let local_gen = w_a.spawn_coal_generator(cx, cy - 3, Dir::South);
        w_a.coal_generators.get_mut(local_gen).unwrap().coal = 4;
        w_a.refresh_power();

        // 4) Pavimentar Losa FICSIT gasta 1 Placa Fe (incluso debajo de una cinta ya colocada!) y levantarla reembolsa 1 Placa Fe
        let plates_before = w_a.backpack.get(ItemType::Plate);
        assert_eq!(w_a.place_slab(cx + 1, cy, BuildMode::Cost), Ok(true));
        assert!(w_a.has_slab(cx + 1, cy));
        assert_eq!(w_a.backpack.get(ItemType::Plate), plates_before - 1);
        // Repavimentar la misma celda cuesta 0
        assert_eq!(w_a.place_slab(cx + 1, cy, BuildMode::Cost), Ok(false));
        assert!(w_a.remove_slab(cx + 1, cy, BuildMode::Cost));
        assert!(!w_a.has_slab(cx + 1, cy));
        assert_eq!(w_a.backpack.get(ItemType::Plate), plates_before);

        for _ in 0..160 {
            w_a.step(TICK_DT);
        }
        assert!(w_a.silos.get(coal_silo).unwrap().count_of(ItemType::Coal) >= 3);
    }

    #[test]
    fn power_grid_ev07_poles_coal_generators_and_satisfactory_fuse_work_deterministically() {
        let mut w = World::starter();
        assert!(w.require_power);

        // 1) EV-07 aporta 15.0 MW en la red 0
        assert_eq!(w.power.networks[0].capacity_mw, EV07_REACTOR_MW);
        assert!(!w.power.networks[0].tripped);

        // 2) Un Minero colocado lejos sin poste (`(20, 11)`) queda `NoGrid` y no extrae hasta tender catenarias
        let far_miner = w.spawn_miner_dir(20, 11, Dir::West, 0.5, ItemType::Ore);
        w.spawn_silo(19, 11);
        w.refresh_power();
        assert_eq!(w.entity_power_status(far_miner), EntityPowerStatus::NoGrid);
        for _ in 0..40 {
            w.step(TICK_DT);
        }
        assert_eq!(w.total_ore_in_silos(), 0);

        // Tendemos 2 Postes Eléctricos desde `(6, 9)` -> `(13, 9)` -> `(19, 9)` (`<= 10` celdas c/u)
        w.spawn_power_pole(13, 9);
        w.spawn_power_pole(19, 9);
        w.refresh_power();
        assert_eq!(w.entity_power_status(far_miner), EntityPowerStatus::Powered);
        for _ in 0..40 {
            w.step(TICK_DT);
        }
        assert!(w.total_ore_in_silos() >= 2);

        // 3) Sobrecarga deliberada (> 15.0 MW): 3 Ensambladoras Mk.2 activas (`3 × 7.0 MW = 21.0 MW > 15.0 MW`) disparan el Disyuntor!
        for i in 0..3 {
            let aid = w.spawn_assembler_tier(11 + i * 3, 5, 2, Dir::South, RecipeId::CopperWire);
            w.assemblers.get_mut(aid).unwrap().in_a = 6;
        }
        w.step(TICK_DT);
        assert!(
            w.power.networks[0].tripped,
            "debe saltar el disyuntor al pedir > 15 MW"
        );
        assert_eq!(
            w.entity_power_status(far_miner),
            EntityPowerStatus::FuseTripped
        );

        // 4) Conectamos un Generador Térmico de Carbón (`+15.0 MW` -> `30.0 MW` totales) alimentado por cinta y rearmamos el fusible!
        let gen_id = w.spawn_coal_generator(16, 11, Dir::North);
        let feed_belt = w.spawn_belt(15, 11, Dir::East);
        w.belts.get_mut(feed_belt).unwrap().item = Some(ItemType::Coal);
        w.belts.get_mut(feed_belt).unwrap().progress = 1.0;
        // Las cintas mecánicas (`0 MW`) entregan Carbón al generador incluso durante el apagón!
        w.step(TICK_DT);
        assert_eq!(w.coal_generators.get(gen_id).unwrap().coal, 1);

        assert!(w.reset_power_fuse_at(13, 9));
        assert!(!w.power.networks[0].tripped);
        assert!((w.power.networks[0].capacity_mw - 30.0).abs() < 0.01);

        // 5) Guardado y carga `.map` v9 preserva Postes, Generadores y estado eléctrico sin pérdida
        let saved = w.save_to_string();
        assert!(saved.starts_with("# Autofact save v11\n"));
        let mut w2 = World::new();
        w2.load_from_str(&saved).unwrap();
        assert!(w2.require_power);
        assert!((w2.power.networks[0].capacity_mw - 30.0).abs() < 0.01);
        assert_eq!(w2.power_poles.iter().count(), w.power_poles.iter().count());
        assert_eq!(w2.coal_generators.iter().count(), 1);
    }

    #[test]
    fn phase35_pioneer_laser_flora_wrecks_handcraft_and_v9_save() {
        let mut w = World::starter();
        assert_eq!(w.backpack.get(ItemType::Plate), 36);
        assert!(!w.pod_cargo.is_empty());

        // 1) Láser Extractor sobre veta de Hierro `(4, 6)` y Cobre `(19, 4)` (extracción manual infinita)
        assert_eq!(
            w.laser_target_at(4, 6),
            Some(LaserTarget::Vein(ItemType::Ore))
        );
        let (_, ore_loot) = w.harvest_laser_target(4, 6).unwrap();
        assert_eq!(ore_loot.get(ItemType::Ore), 1);
        assert_eq!(w.backpack.get(ItemType::Ore), 1);
        let _ = w.harvest_laser_target(19, 4).unwrap();
        assert_eq!(w.backpack.get(ItemType::CopperOre), 1);

        // 2) Desmantelar el Resto Orbital cercano `(5, 21)`: bloquea construcción hasta cosecharse con Láser!
        assert_eq!(
            w.laser_target_at(5, 21),
            Some(LaserTarget::Prop(PropKind::OrbitalWreck))
        );
        assert_eq!(
            w.build_structure(BuildKind::Belt, 5, 21, Dir::East, BuildMode::Cost),
            Err(PlaceError::BlockedByProp(PropKind::OrbitalWreck))
        );
        let (_, wreck_loot) = w.harvest_laser_target(5, 21).unwrap();
        assert!(wreck_loot.get(ItemType::Plate) >= 4);
        assert!(wreck_loot.get(ItemType::IronGear) >= 2);
        assert_eq!(w.laser_target_at(5, 21), None);

        // 3) Reclamar Bodega de Emergencia de `EV-07` (`[G]` cerca de `(-1, 9)`)
        let claimed = w.collect_nearby_to_backpack(0, 9, 2);
        assert!(claimed >= 40);
        assert!(w.pod_cargo.is_empty());
        assert!(w.backpack.get(ItemType::Wood) >= 8);

        // 4) Taller Portátil (`HandCraftQueue`): fundir `Mena Fe -> Placa Fe`, cancelar con reembolso y quemar `Xeno-Madera` en Generador Térmico
        let plates_before = w.backpack.get(ItemType::Plate);
        assert_eq!(w.enqueue_hand_craft(HandRecipeId::SmeltIron, 1), 1);
        assert_eq!(w.backpack.get(ItemType::Ore), 0);
        // Cancelar devuelve el mineral al 100 %
        assert_eq!(w.cancel_hand_craft(0, true), 1);
        assert_eq!(w.backpack.get(ItemType::Ore), 1);
        // Re-encolar y completar en ticks deterministas
        assert_eq!(w.enqueue_hand_craft(HandRecipeId::SmeltIron, 1), 1);
        for _ in 0..20 {
            w.step(TICK_DT);
        }
        assert_eq!(w.backpack.get(ItemType::Plate), plates_before + 1);
        assert_eq!(w.hand_craft.completed_seq, 1);

        // 5) Generador Térmico funciona también con `Xeno-Madera` (`15.0 MW`) y Poste acepta `2 Madera + 2 Bobina`
        let gen_id = w.spawn_coal_generator(8, 9, Dir::North);
        w.backpack.set(ItemType::Coal, 0); // forzar carga de Xeno-Madera
        let loaded_wood = w.deposit_backpack_to_generator(gen_id);
        assert!(loaded_wood >= 4);
        assert!((w.power.networks[0].capacity_mw - 30.0).abs() < 0.01);

        // 6) Persistencia `.map` v9 preserva `CLEARED_PROPS`, `POD_CARGO`, `HAND_CRAFT` y `Wood` en generador
        w.backpack.add(ItemType::Wood, 4);
        assert_eq!(w.enqueue_hand_craft(HandRecipeId::CharWood, 1), 1);
        let saved = w.save_to_string();
        assert!(saved.starts_with("# Autofact save v11\n"));
        assert!(saved.contains("CLEARED_PROPS 0 0"));
        assert!(saved.contains("HAND_CRAFT"));
        let mut w2 = World::new();
        w2.load_from_str(&saved).unwrap();
        assert_eq!(w2.laser_target_at(5, 21), None);
        assert_eq!(w2.hand_craft.total_queued(), 1);
        let gen_id2 = w2.coal_generator_at(8, 9).unwrap();
        assert_eq!(
            w2.coal_generators.get(gen_id2).unwrap().wood,
            w.coal_generators.get(gen_id).unwrap().wood
        );
    }
}
