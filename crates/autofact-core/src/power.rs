//! Fase 3B — Red Eléctrica Industrial 3D determinista (`autofact-core`, `0` dependencias externas).
//!
//! Combina lo mejor de ambos referentes:
//! - **50 % *Factorio***: Postes Eléctricos `1×1` que tienden **catenarias 3D** automáticamente entre sí
//!   (`<= 10` celdas) y alimentan todas las máquinas y brazos dentro de su radio cuadrado **`7×7`** (`±3`),
//!   sin obligar a cablear manualmente decenas de brazos insertadores uno por uno.
//! - **50 % *Satisfactory***: **Disyuntor / Fusible por Red (`tripped`)**. Si el consumo activo en `MW`
//!   supera la capacidad generada (`EV-07` `15 MW` + Generadores Térmicos de Carbón `15 MW` c/u),
//!   salta el disyuntor de esa red hasta ampliar generación o pulsar **`Rearmar Disyuntor [E]`**.

use crate::components::{is_ev07_cell, EV07_MAX_X, EV07_MAX_Y, EV07_MIN_X, EV07_MIN_Y};
use crate::ecs::EntityId;
use std::collections::{BTreeMap, BTreeSet};

/// Capacidad del micro-reactor de emergencia integrado en la cápsula `EV-07` (`MW`).
pub const EV07_REACTOR_MW: f32 = 15.0;
/// Radio Chebyshev de cobertura directa de emergencia alrededor de `EV-07` (`(-4..=-1, 8..=11)`).
pub const EV07_SUPPLY_RADIUS: i32 = 6;

/// Radio Chebyshev de cobertura de cada Poste Eléctrico (`±3` -> zona iluminada `7×7` celdas).
pub const POLE_SUPPLY_RADIUS: i32 = 3;
/// Distancia euclídea máxima al cuadrado entre dos Postes (o entre `EV-07` y un Poste) para tender catenaria (`10.0` celdas).
pub const POLE_WIRE_MAX_DIST_SQ: i32 = 100;

/// Potencia nominal entregada por cada Generador Térmico de Carbón (`2×2`) con combustible (`MW`).
pub const COAL_GEN_OUTPUT_MW: f32 = 15.0;
/// Duración de combustión de `1` bloque de Carbón Antracita en un Generador Térmico (`s`, `15/min`).
pub const COAL_GEN_BURN_TIME: f32 = 4.0;
/// Duración de combustión de `1` haz de Xeno-Madera en un Generador Térmico (`s`, `30/min`).
pub const WOOD_BURN_TIME: f32 = 2.0;
/// Capacidad máxima de Carbón Antracita en la tolva interna de un Generador Térmico.
pub const COAL_GEN_MAX_COAL: u8 = 10;
/// Capacidad máxima de Xeno-Madera en la tolva auxiliar orgánica de un Generador Térmico.
pub const COAL_GEN_MAX_WOOD: u8 = 16;

// ---- Demanda eléctrica nominal por máquina (`MW`) ----
pub const MINER_POWER_MW: f32 = 1.5;
pub const SMELTER_POWER_MW: f32 = 2.5;
pub const ASSEMBLER_MK1_POWER_MW: f32 = 4.0;
pub const ASSEMBLER_MK2_POWER_MW: f32 = 7.0;
pub const LAB_POWER_MW: f32 = 4.0;
pub const INSERTER_POWER_MW: f32 = 0.25;

/// Coordenada canónica usada para anclar la red que contiene a `EV-07`.
pub const EV07_NETWORK_ANCHOR: (i32, i32) = (EV07_MIN_X, EV07_MIN_Y);
/// Punto 3D del mástil aislador de alta tensión de la cápsula `EV-07` (`celdas`).
pub const EV07_WIRE_ANCHOR: [f32; 3] = [-1.25, 9.55, 1.88];

/// Estado eléctrico instantáneo de una máquina individual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntityPowerStatus {
    /// Alimentada con normalidad (`100 %` velocidad).
    Powered,
    /// Fuera del radio `7×7` de cualquier Poste Eléctrico y fuera del aura de emergencia de `EV-07`.
    NoGrid,
    /// Cubierta por un Poste Eléctrico, pero esa red tiene `0.0 MW` de generación disponible.
    NoGeneration,
    /// La red eléctrica a la que pertenece sufrió sobrecarga y tiene el **Disyuntor Saltado**.
    FuseTripped,
}

impl EntityPowerStatus {
    #[inline]
    pub const fn is_powered(self) -> bool {
        matches!(self, EntityPowerStatus::Powered)
    }
}

/// Tramo 3D de cable catenario entre dos aisladores eléctricos (`en coordenadas de celda/mundo 3D`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireSegment3D {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub network_index: usize,
}

/// Telemetría consolidada de una red eléctrica conexa (pueden existir varias redes independientes).
#[derive(Clone, Debug, PartialEq)]
pub struct PowerNetwork {
    /// Clave estable `(x, y)` de la red (`EV07_NETWORK_ANCHOR` si incluye `EV-07`, o el menor `(x, y)` de sus postes).
    pub anchor_key: (i32, i32),
    pub has_ev07: bool,
    pub pole_count: u32,
    pub generator_count: u32,
    pub active_generators: u32,
    /// Capacidad máxima disponible ahora mismo (`MW`).
    pub capacity_mw: f32,
    /// Consumo activo instantáneo solicitado por máquinas trabajando (`MW`).
    pub demand_mw: f32,
    /// Consumo pico nominal si todas las máquinas conectadas operaran a la vez (`MW`).
    pub peak_mw: f32,
    /// `true` cuando el disyuntor estilo *Satisfactory* ha saltado por sobrecarga.
    pub tripped: bool,
}

impl PowerNetwork {
    /// Fracción de carga `[0.0 .. 2.0]` respecto a la capacidad instalada.
    #[inline]
    pub fn load_ratio(&self) -> f32 {
        if self.capacity_mw <= 0.0001 {
            if self.demand_mw > 0.0001 {
                1.0
            } else {
                0.0
            }
        } else {
            (self.demand_mw / self.capacity_mw).clamp(0.0, 2.0)
        }
    }
}

/// Estado global del subsistema eléctrico almacenado en `World`.
#[derive(Clone, Debug, Default)]
pub struct PowerState {
    /// Anclas `(x, y)` de redes cuyo disyuntor está actualmente saltado (persistido en `.map` v8).
    pub tripped_anchors: BTreeSet<(i32, i32)>,
    /// Redes eléctricas conexas calculadas en el último tick / actualización.
    pub networks: Vec<PowerNetwork>,
    /// Segmentos 3D de catenarias listos para instanciar en GPU (`OpenGL 3.3` y `WebGL2`).
    pub wires: Vec<WireSegment3D>,
    /// Mapa rápido `EntityId.index -> (EntityPowerStatus, Option<usize>)`.
    pub entity_status: BTreeMap<EntityId, (EntityPowerStatus, Option<usize>)>,
    /// Mapa rápido `PowerPole / CoalGenerator EntityId -> network_index`.
    pub node_network: BTreeMap<EntityId, usize>,
    /// Índice de la red a la que pertenece `EV-07` (siempre `Some(0)` tras `recompute`).
    pub ev07_network: Option<usize>,
    /// Contador monotónico incrementado cada vez que salta un disyuntor (para disparar SFX/alerta).
    pub trip_seq: u32,
    /// Contador monotónico incrementado al rearmar manualmente un disyuntor.
    pub reset_seq: u32,
}

impl PowerState {
    /// `true` si al menos una red del planeta tiene el disyuntor saltado.
    #[inline]
    pub fn any_tripped(&self) -> bool {
        !self.tripped_anchors.is_empty() || self.networks.iter().any(|n| n.tripped)
    }

    /// Devuelve la red eléctrica principal (priorizando cualquier red con disyuntor saltado, o la red de `EV-07`).
    #[inline]
    pub fn main_network(&self) -> Option<&PowerNetwork> {
        if let Some(tripped_net) = self.networks.iter().find(|n| n.tripped) {
            return Some(tripped_net);
        }
        self.ev07_network
            .and_then(|ni| self.networks.get(ni))
            .or_else(|| self.networks.first())
    }
}

/// Comprueba si un Poste en `p` puede enlazar catenaria directa con el mástil de `EV-07`.
#[inline]
pub fn pole_can_link_ev07(p: crate::components::Position) -> bool {
    dist_sq_to_ev07(p.x, p.y) <= POLE_WIRE_MAX_DIST_SQ
}

/// Comprueba si dos Postes `a` y `b` están dentro del alcance aéreo de catenaria (`<= 10.0` celdas).
#[inline]
pub fn poles_within_wire_range(
    a: crate::components::Position,
    b: crate::components::Position,
) -> bool {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let d2 = dx * dx + dy * dy;
    d2 > 0 && d2 <= POLE_WIRE_MAX_DIST_SQ
}

/// Comprueba si un Poste en `pole` cubre el Generador Térmico `2×2` anclado en `gen_anchor`.
#[inline]
pub fn pole_can_link_generator(
    pole: crate::components::Position,
    gen_anchor: crate::components::Position,
) -> bool {
    rect_intersects_square_zone(
        gen_anchor.x,
        gen_anchor.y,
        2,
        2,
        pole.x,
        pole.y,
        POLE_SUPPLY_RADIUS,
    )
}

/// Distancia euclídea mínima al cuadrado desde la celda `(px, py)` a la huella `4×4` de `EV-07`.
#[inline]
pub fn dist_sq_to_ev07(px: i32, py: i32) -> i32 {
    let cx = px.clamp(EV07_MIN_X, EV07_MAX_X);
    let cy = py.clamp(EV07_MIN_Y, EV07_MAX_Y);
    let dx = px - cx;
    let dy = py - cy;
    dx * dx + dy * dy
}

/// Comprueba si la celda `(x, y)` cae dentro del aura de emergencia directa de `EV-07` (`±6` Chebyshev).
#[inline]
pub fn in_ev07_supply_zone(x: i32, y: i32) -> bool {
    let cx = x.clamp(EV07_MIN_X, EV07_MAX_X);
    let cy = y.clamp(EV07_MIN_Y, EV07_MAX_Y);
    (x - cx).abs() <= EV07_SUPPLY_RADIUS && (y - cy).abs() <= EV07_SUPPLY_RADIUS
}

/// Comprueba si un rectángulo `(rx, ry, rw, rh)` intersecta un cuadrado de cobertura `(px, py)` con radio Chebyshev `r`.
#[inline]
pub fn rect_intersects_square_zone(
    rx: i32,
    ry: i32,
    rw: i32,
    rh: i32,
    px: i32,
    py: i32,
    r: i32,
) -> bool {
    let cx = px.clamp(rx, rx + rw - 1);
    let cy = py.clamp(ry, ry + rh - 1);
    (px - cx).abs() <= r && (py - cy).abs() <= r
}

/// Comprueba si un edificio `(rx, ry, rw, rh)` recibe cobertura directa del micro-reactor de `EV-07`.
#[inline]
pub fn rect_in_ev07_zone(rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
    for dy in 0..rh {
        for dx in 0..rw {
            let x = rx + dx;
            let y = ry + dy;
            if !is_ev07_cell(x, y) && in_ev07_supply_zone(x, y) {
                return true;
            }
        }
    }
    false
}
