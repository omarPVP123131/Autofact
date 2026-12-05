//! Autofact — núcleo de simulación determinista (`20 TPS`, `0` dependencias externas).
//!
//! Incluye ECS generacional, soporte multi-celda escalable (`1×1`, `2×2`, `3×3`, `4×4`),
//! catálogo data-driven de ítems/recetas, logística híbrida 3D, fundición inteligente (Fe/Cu),
//! ensambladoras multi-ingrediente y economía progresiva (Mochila del Ingeniero -> Red de Silos).

pub mod components;
pub mod ecs;
pub mod grid;
pub mod planet;
pub mod power;
pub mod recipes;
pub mod systems;
pub mod tech;
pub mod world;

pub use systems::BeltTransfer;

pub use components::{
    is_ev07_cell, Assembler, Belt, CargoTruck, CoalGenerator, Depot, DepotRole, Footprint,
    Inserter, ItemBag, ItemType, Lab, Miner, PodResearchCore, Position, PowerPole, Silo, Smelter,
    SmelterMode, Splitter, TruckState, UndergroundBelt, DEPOT_MAX_ITEMS, EV07_MAX_X, EV07_MAX_Y,
    EV07_MIN_X, EV07_MIN_Y, LAB_MAX_MODULES, POD_RESEARCH_TIME, TRUCK_CAPACITY,
    UNDERGROUND_MAX_SPAN,
};
pub use ecs::{ComponentStore, EntityAllocator, EntityId};
pub use grid::Dir;
pub use planet::{
    biome_at_cell, biome_at_chunk, generate_chunk, is_landing_sanctuary, split_cell_coord,
    BiomeKind, ChunkCoord, ChunkData, PropKind, SurfaceProp, CHUNK_CELLS, CHUNK_SIZE,
    DEFAULT_PLANET_SEED, SLAB_PLATE_COST, SLAB_SPEED_MULTIPLIER,
};
pub use power::{
    dist_sq_to_ev07, in_ev07_supply_zone, pole_can_link_ev07, pole_can_link_generator,
    poles_within_wire_range, rect_in_ev07_zone, rect_intersects_square_zone, EntityPowerStatus,
    PowerNetwork, PowerState, WireSegment3D, ASSEMBLER_MK1_POWER_MW, ASSEMBLER_MK2_POWER_MW,
    COAL_GEN_BURN_TIME, COAL_GEN_MAX_COAL, COAL_GEN_MAX_WOOD, COAL_GEN_OUTPUT_MW,
    EV07_NETWORK_ANCHOR, EV07_REACTOR_MW, EV07_SUPPLY_RADIUS, EV07_WIRE_ANCHOR, INSERTER_POWER_MW,
    LAB_POWER_MW, MINER_POWER_MW, POLE_SUPPLY_RADIUS, POLE_WIRE_MAX_DIST_SQ, SMELTER_POWER_MW,
    WOOD_BURN_TIME,
};
pub use recipes::{
    HandCraftJob, HandCraftState, HandRecipeDef, HandRecipeId, RecipeDef, RecipeId, HAND_RECIPES,
    RECIPES,
};
pub use tech::{ResearchState, TechDef, TechId, TECHS};
pub use world::{
    BeltAction, BeltActionError, BeltActionKind, BeltActionResult, BeltApplied, BeltRemovalError,
    BeltRoute, BeltRouteError, BuildKind, BuildMode, ConfigurationError, CostEntry, LaserTarget,
    MachineConfiguration, PlaceError, World, DEFAULT_INSERTER_SPEED, DEFAULT_LAB_RESEARCH_TIME,
    DEFAULT_MINER_INTERVAL, DEFAULT_SMELTER_CRAFT_TIME, MAX_BELT_ROUTE, PHASE1_GOAL_PLATES_PER_MIN,
};

/// Pasos de simulación por segundo (timestep fijo y determinista).
pub const TICK_RATE: f32 = 20.0;
/// Duración de un tick en segundos.
pub const TICK_DT: f32 = 1.0 / TICK_RATE;
