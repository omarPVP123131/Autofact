//! World: simulation responsibility.
use super::*;

impl World {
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

    pub(in crate::world) fn step_observed(
        &mut self,
        dt: f32,
        observe: &mut impl FnMut(systems::BeltTransfer),
    ) {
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
}
