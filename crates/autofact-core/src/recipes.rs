//! Catálogo Data-Driven de Recetas Industriales (`autofact-core`).
//!
//! Diseñado sin deuda técnica para escalar desde `Ensambladora Mk.1 (2×2)` hasta
//! futuras `Ensambladora Pesada Mk.2 (3×3)` y `Planta de Manufactura Mk.3 (4×4)`.

use crate::components::{ItemBag, ItemType};

/// Identificador estable de receta industrial.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RecipeId {
    /// `1 Placa Cu -> 2 Bobinas Cu` (`0.80 s`)
    CopperWire,
    /// `2 Placas Fe -> 1 Engranaje Fe` (`1.00 s`)
    IronGear,
    /// `1 Engranaje Fe + 2 Bobinas Cu -> 1 Módulo Mk.1` (`1.50 s`)
    TelemetryModule,
}

/// Definición declarativa de una receta de manufactura.
#[derive(Clone, Copy, Debug)]
pub struct RecipeDef {
    pub id: RecipeId,
    pub code: &'static str,
    pub name_es: &'static str,
    pub short_es: &'static str,
    pub formula_es: &'static str,
    pub inputs: &'static [(ItemType, u8)],
    pub output: (ItemType, u8),
    pub craft_time: f32,
    /// Nivel mínimo de máquina (`1` = Mk.1 `2×2`, `2` = Mk.2 `3×3`, `3` = Mk.3 `4×4`).
    pub min_tier: u8,
}

pub static RECIPES: [RecipeDef; 3] = [
    RecipeDef {
        id: RecipeId::CopperWire,
        code: "wire",
        name_es: "Bobina de Cobre",
        short_es: "Bobina Cu",
        formula_es: "1 Placa Cu -> 2 Bobinas Cu",
        inputs: &[(ItemType::CopperPlate, 1)],
        output: (ItemType::CopperWire, 2),
        craft_time: 0.80,
        min_tier: 1,
    },
    RecipeDef {
        id: RecipeId::IronGear,
        code: "gear",
        name_es: "Engranaje de Hierro",
        short_es: "Engranaje",
        formula_es: "2 Placas Fe -> 1 Engranaje Fe",
        inputs: &[(ItemType::Plate, 2)],
        output: (ItemType::IronGear, 1),
        craft_time: 1.00,
        min_tier: 1,
    },
    RecipeDef {
        id: RecipeId::TelemetryModule,
        code: "circuit",
        name_es: "Módulo Telemetría Mk.1",
        short_es: "Módulo Mk1",
        formula_es: "1 Engranaje + 2 Bobinas -> 1 Módulo",
        inputs: &[(ItemType::IronGear, 1), (ItemType::CopperWire, 2)],
        output: (ItemType::Circuit, 1),
        craft_time: 1.50,
        min_tier: 1,
    },
];

impl RecipeId {
    pub const ALL: [RecipeId; 3] = [
        RecipeId::CopperWire,
        RecipeId::IronGear,
        RecipeId::TelemetryModule,
    ];

    #[inline]
    pub fn def(self) -> &'static RecipeDef {
        match self {
            RecipeId::CopperWire => &RECIPES[0],
            RecipeId::IronGear => &RECIPES[1],
            RecipeId::TelemetryModule => &RECIPES[2],
        }
    }

    #[inline]
    pub const fn index(self) -> usize {
        match self {
            RecipeId::CopperWire => 0,
            RecipeId::IronGear => 1,
            RecipeId::TelemetryModule => 2,
        }
    }

    #[inline]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(RecipeId::CopperWire),
            1 => Some(RecipeId::IronGear),
            2 => Some(RecipeId::TelemetryModule),
            _ => None,
        }
    }

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            RecipeId::CopperWire => RecipeId::IronGear,
            RecipeId::IronGear => RecipeId::TelemetryModule,
            RecipeId::TelemetryModule => RecipeId::CopperWire,
        }
    }

    #[inline]
    pub const fn code(self) -> &'static str {
        match self {
            RecipeId::CopperWire => "wire",
            RecipeId::IronGear => "gear",
            RecipeId::TelemetryModule => "circuit",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "wire" | "0" => Some(RecipeId::CopperWire),
            "gear" | "1" => Some(RecipeId::IronGear),
            "circuit" | "module" | "2" => Some(RecipeId::TelemetryModule),
            _ => None,
        }
    }
}

/// Recetas del Taller Portátil del Pionero (Cola de Crafteo Manual en Mochila `[I]`, Fase 3.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum HandRecipeId {
    /// Crisol Portátil: `1 Mena Fe -> 1 Placa Fe` (`0.75 s`)
    SmeltIron = 0,
    /// Crisol Portátil: `1 Mena Cu -> 1 Placa Cu` (`0.75 s`)
    SmeltCopper = 1,
    /// Pirólisis de Biomasa: `2 Xeno-Madera -> 1 Carbón` (`0.85 s`)
    CharWood = 2,
    /// Trefilado Manual: `1 Placa Cu -> 2 Bobinas Cu` (`0.60 s`)
    CraftWire = 3,
    /// Mecanizado Manual: `2 Placas Fe -> 1 Engranaje Fe` (`0.80 s`)
    CraftGear = 4,
    /// Ensamblado de Campo: `1 Engranaje Fe + 2 Bobinas Cu -> 1 Módulo Mk.1` (`1.20 s`)
    CraftModule = 5,
}

#[derive(Clone, Copy, Debug)]
pub struct HandRecipeDef {
    pub id: HandRecipeId,
    pub code: &'static str,
    pub name_es: &'static str,
    pub short_es: &'static str,
    pub formula_es: &'static str,
    pub inputs: &'static [(ItemType, u8)],
    pub output: (ItemType, u8),
    pub craft_time: f32,
}

pub static HAND_RECIPES: [HandRecipeDef; HandRecipeId::COUNT] = [
    HandRecipeDef {
        id: HandRecipeId::SmeltIron,
        code: "smelt_fe",
        name_es: "Placa de Hierro",
        short_es: "Placa Fe",
        formula_es: "1 Mineral Hierro -> 1 Placa",
        inputs: &[(ItemType::Ore, 1)],
        output: (ItemType::Plate, 1),
        craft_time: 0.65,
    },
    HandRecipeDef {
        id: HandRecipeId::SmeltCopper,
        code: "smelt_cu",
        name_es: "Placa de Cobre",
        short_es: "Placa Cu",
        formula_es: "1 Mineral Cobre -> 1 Placa",
        inputs: &[(ItemType::CopperOre, 1)],
        output: (ItemType::CopperPlate, 1),
        craft_time: 0.65,
    },
    HandRecipeDef {
        id: HandRecipeId::CharWood,
        code: "char_wood",
        name_es: "Carbón",
        short_es: "Carbón",
        formula_es: "2 Madera -> 1 Carbón",
        inputs: &[(ItemType::Wood, 2)],
        output: (ItemType::Coal, 1),
        craft_time: 0.70,
    },
    HandRecipeDef {
        id: HandRecipeId::CraftWire,
        code: "hand_wire",
        name_es: "Cable de Cobre ×2",
        short_es: "Cable ×2",
        formula_es: "1 Placa Cobre -> 2 Cables",
        inputs: &[(ItemType::CopperPlate, 1)],
        output: (ItemType::CopperWire, 2),
        craft_time: 0.50,
    },
    HandRecipeDef {
        id: HandRecipeId::CraftGear,
        code: "hand_gear",
        name_es: "Engranaje",
        short_es: "Engranaje",
        formula_es: "2 Placas Hierro -> 1 Engranaje",
        inputs: &[(ItemType::Plate, 2)],
        output: (ItemType::IronGear, 1),
        craft_time: 0.65,
    },
    HandRecipeDef {
        id: HandRecipeId::CraftModule,
        code: "hand_module",
        name_es: "Chip",
        short_es: "Chip",
        formula_es: "1 Engranaje + 2 Cables -> 1 Chip",
        inputs: &[(ItemType::IronGear, 1), (ItemType::CopperWire, 2)],
        output: (ItemType::Circuit, 1),
        craft_time: 1.00,
    },
];

impl HandRecipeId {
    pub const COUNT: usize = 6;
    pub const ALL: [HandRecipeId; Self::COUNT] = [
        HandRecipeId::SmeltIron,
        HandRecipeId::SmeltCopper,
        HandRecipeId::CharWood,
        HandRecipeId::CraftWire,
        HandRecipeId::CraftGear,
        HandRecipeId::CraftModule,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(HandRecipeId::SmeltIron),
            1 => Some(HandRecipeId::SmeltCopper),
            2 => Some(HandRecipeId::CharWood),
            3 => Some(HandRecipeId::CraftWire),
            4 => Some(HandRecipeId::CraftGear),
            5 => Some(HandRecipeId::CraftModule),
            _ => None,
        }
    }

    #[inline]
    pub fn def(self) -> &'static HandRecipeDef {
        &HAND_RECIPES[self.index()]
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "smelt_fe" | "0" => Some(HandRecipeId::SmeltIron),
            "smelt_cu" | "1" => Some(HandRecipeId::SmeltCopper),
            "char_wood" | "2" => Some(HandRecipeId::CharWood),
            "hand_wire" | "3" => Some(HandRecipeId::CraftWire),
            "hand_gear" | "4" => Some(HandRecipeId::CraftGear),
            "hand_module" | "5" => Some(HandRecipeId::CraftModule),
            _ => None,
        }
    }
}

/// Lote en cola dentro del Taller Portátil del Pionero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandCraftJob {
    pub recipe: HandRecipeId,
    pub count: u16,
    /// Si es `true`, es un paso previo auto-encolado cuyo producto alimenta el siguiente paso en `staging`.
    pub is_intermediate: bool,
    pub staged: bool,
}

/// Estado determinista de la Cola de Crafteo Manual del Pionero.
#[derive(Clone, Debug, Default)]
pub struct HandCraftState {
    pub queue: Vec<HandCraftJob>,
    /// Bandeja interna de materiales reservados para los trabajos actualmente en cola (garantiza conservación exacta).
    pub staging: ItemBag,
    pub timer: f32,
    pub completed_seq: u32,
    pub last_completed: Option<(ItemType, u8)>,
}

impl HandCraftState {
    #[inline]
    pub fn total_queued(&self) -> u32 {
        self.queue.iter().map(|j| j.count as u32).sum()
    }

    #[inline]
    pub fn active_progress(&self) -> f32 {
        let Some(front) = self.queue.first() else {
            return 0.0;
        };
        let ct = front.recipe.def().craft_time.max(0.05);
        (self.timer / ct).clamp(0.0, 1.0)
    }
}
