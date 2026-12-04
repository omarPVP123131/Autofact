//! Árbol Tecnológico e Investigación en 2 Etapas (Fase 2B.2):
//! 1. **Etapa 1 — Núcleo de Análisis en `EV-07`:** las cintas o Brazos 3D alimentan `Módulos de Telemetría Mk.1`
//!    (`ItemType::Circuit`) directamente a la cápsula estrellada **`EV-07`** (`(-4..=-1, 8..=11)`).
//! 2. **Etapa 2 — Laboratorios Modulares `2×2` (`BuildKind::Lab`):** desbloqueados por la primera tecnología,
//!    permiten investigar en paralelo a mayor velocidad e incluso encadenarse entre sí mediante Brazos 3D.

/// Identificador estático de cada nodo del Árbol Tecnológico (Fase 2B.2).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TechId {
    /// Desbloquea la construcción de `Laboratorios Modulares 2×2` encadenables (`[9]`).
    ModularLabs = 0,
    /// Conecta todos los Silos a la red de construcción (`logistic_network_unlocked = true`).
    LogisticNetwork = 1,
    /// Permite ampliar Ensambladoras CNC de `Mk.1 (2×2)` a `Mk.2 (3×3 · 1.5× velocidad)`.
    AssemblerMk2 = 2,
    /// Activa el Transpondedor Orbital de `EV-07` y triangula las cápsulas aliadas (`EV-03` / `EV-11`).
    OrbitalTransponder = 3,
}

impl TechId {
    pub const COUNT: usize = 4;
    pub const ALL: [TechId; Self::COUNT] = [
        TechId::ModularLabs,
        TechId::LogisticNetwork,
        TechId::AssemblerMk2,
        TechId::OrbitalTransponder,
    ];

    #[inline]
    pub const fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub const fn bit(self) -> u8 {
        1u8 << (self as u8)
    }

    #[inline]
    pub const fn from_index(idx: usize) -> Option<Self> {
        match idx {
            0 => Some(TechId::ModularLabs),
            1 => Some(TechId::LogisticNetwork),
            2 => Some(TechId::AssemblerMk2),
            3 => Some(TechId::OrbitalTransponder),
            _ => None,
        }
    }

    #[inline]
    pub const fn code(self) -> &'static str {
        match self {
            TechId::ModularLabs => "labs_mk1",
            TechId::LogisticNetwork => "logistic_net",
            TechId::AssemblerMk2 => "assembler_mk2",
            TechId::OrbitalTransponder => "orbital_ev07",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "labs_mk1" | "0" => Some(TechId::ModularLabs),
            "logistic_net" | "1" => Some(TechId::LogisticNetwork),
            "assembler_mk2" | "2" => Some(TechId::AssemblerMk2),
            "orbital_ev07" | "3" => Some(TechId::OrbitalTransponder),
            _ => None,
        }
    }

    #[inline]
    pub const fn def(self) -> &'static TechDef {
        &TECHS[self.index()]
    }

    #[inline]
    pub const fn next(self) -> Self {
        match self {
            TechId::ModularLabs => TechId::LogisticNetwork,
            TechId::LogisticNetwork => TechId::AssemblerMk2,
            TechId::AssemblerMk2 => TechId::OrbitalTransponder,
            TechId::OrbitalTransponder => TechId::ModularLabs,
        }
    }
}

/// Definición declarativa de un nodo tecnológico.
#[derive(Clone, Copy, Debug)]
pub struct TechDef {
    pub id: TechId,
    pub name_es: &'static str,
    pub short_es: &'static str,
    pub effect_es: &'static str,
    /// Cantidad de `Módulos de Telemetría Mk.1` (`ItemType::Circuit`) requeridos.
    pub module_cost: u32,
    /// Tecnología previa obligatoria (`None` para el nodo raíz).
    pub prereq: Option<TechId>,
}

pub static TECHS: [TechDef; TechId::COUNT] = [
    TechDef {
        id: TechId::ModularLabs,
        name_es: "Laboratorios Modulares 2x2",
        short_es: "Labs 2x2",
        effect_es: "Desbloquea Laboratorio Modular [9] (60/min + encadenado)",
        module_cost: 8,
        prereq: None,
    },
    TechDef {
        id: TechId::LogisticNetwork,
        name_es: "Red Logística de Silos",
        short_es: "Red Silos",
        effect_es: "Construye usando stock global de todos los Silos",
        module_cost: 15,
        prereq: Some(TechId::ModularLabs),
    },
    TechDef {
        id: TechId::AssemblerMk2,
        name_es: "Ensamblaje Pesado Mk.2",
        short_es: "Ensam Mk.2",
        effect_es: "Amplía Ensambladoras a Mk.2 (3x3 · 1.5x velocidad)",
        module_cost: 25,
        prereq: Some(TechId::ModularLabs),
    },
    TechDef {
        id: TechId::OrbitalTransponder,
        name_es: "Transpondedor Orbital EV-07",
        short_es: "Baliza EV-07",
        effect_es: "Activa haz orbital EV-07 y localiza cápsulas EV-03/11",
        module_cost: 40,
        prereq: Some(TechId::LogisticNetwork),
    },
];

/// Estado determinista de investigación tecnológica de la colonia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResearchState {
    pub unlocked_mask: u8,
    pub progress: [u32; TechId::COUNT],
    pub active_tech: Option<TechId>,
    pub total_modules_consumed: u32,
    pub last_unlocked: Option<TechId>,
}

impl Default for ResearchState {
    fn default() -> Self {
        Self::new()
    }
}

impl ResearchState {
    pub const fn new() -> Self {
        Self {
            unlocked_mask: 0,
            progress: [0; TechId::COUNT],
            active_tech: None,
            total_modules_consumed: 0,
            last_unlocked: None,
        }
    }

    #[inline]
    pub const fn is_unlocked(&self, tech: TechId) -> bool {
        (self.unlocked_mask & tech.bit()) != 0
    }

    #[inline]
    pub const fn unlocked_count(&self) -> u32 {
        (self.unlocked_mask & 0x0F).count_ones()
    }

    #[inline]
    pub const fn all_unlocked(&self) -> bool {
        (self.unlocked_mask & 0x0F) == 0x0F
    }

    /// Comprueba si `tech` aún no está completada y su prerrequisito ya fue desbloqueado.
    #[inline]
    pub fn can_research(&self, tech: TechId) -> bool {
        if self.is_unlocked(tech) {
            return false;
        }
        match tech.def().prereq {
            None => true,
            Some(pre) => self.is_unlocked(pre),
        }
    }

    /// Devuelve la siguiente tecnología disponible en orden canónico.
    pub fn next_available_tech(&self) -> Option<TechId> {
        TechId::ALL.into_iter().find(|&t| self.can_research(t))
    }

    /// Selecciona `tech` como investigación activa si sus prerrequisitos están cumplidos.
    pub fn select_tech(&mut self, tech: TechId) -> bool {
        if self.can_research(tech) {
            self.active_tech = Some(tech);
            true
        } else {
            false
        }
    }

    /// Alterna a la siguiente tecnología investigable disponible (`[F]`).
    pub fn cycle_active_tech(&mut self) -> Option<TechId> {
        let start = self.active_tech.unwrap_or(TechId::ModularLabs);
        let mut cur = start.next();
        for _ in 0..TechId::COUNT {
            if self.can_research(cur) {
                self.active_tech = Some(cur);
                return Some(cur);
            }
            cur = cur.next();
        }
        self.active_tech
    }

    /// Desbloquea inmediatamente `tech` y reasigna `active_tech` si era la activa.
    pub fn unlock(&mut self, tech: TechId) {
        self.unlocked_mask |= tech.bit();
        self.progress[tech.index()] = tech.def().module_cost;
        if self.active_tech == Some(tech) {
            self.active_tech = None;
        }
    }

    /// Registra el análisis de `1` `Módulo de Telemetría Mk.1`.
    /// Devuelve `Some(tech)` si este punto acaba de completar la tecnología activa.
    pub fn add_research_point(&mut self) -> Option<TechId> {
        let tech = self.active_tech?;
        self.contribute(tech)
    }

    /// Un laboratorio aporta al proyecto que se le ha asignado, nunca elige otro solo.
    pub fn contribute(&mut self, tech: TechId) -> Option<TechId> {
        if !self.can_research(tech) {
            return None;
        }
        let idx = tech.index();
        let cost = tech.def().module_cost;
        self.total_modules_consumed = self.total_modules_consumed.saturating_add(1);
        self.progress[idx] = (self.progress[idx] + 1).min(cost);
        if self.progress[idx] >= cost {
            self.unlocked_mask |= tech.bit();
            self.last_unlocked = Some(tech);
            if self.active_tech == Some(tech) {
                self.active_tech = None;
            }
            Some(tech)
        } else {
            None
        }
    }

    /// Progreso `[0.0 .. 1.0]` de la tecnología activa (`1.0` si todo el árbol está completo).
    pub fn active_progress_ratio(&self) -> f32 {
        if let Some(tech) = self.active_tech {
            let cost = tech.def().module_cost.max(1) as f32;
            (self.progress[tech.index()] as f32 / cost).clamp(0.0, 1.0)
        } else if self.all_unlocked() {
            1.0
        } else {
            0.0
        }
    }
}
