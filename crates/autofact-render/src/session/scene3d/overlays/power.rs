//! Overlay responsibility: power.
use super::*;

impl Session {
    pub(super) fn pack_power_zones(&mut self) {
        // Helper para dibujar el área iluminada 7×7 de cobertura eléctrica alrededor de todos los Postes + EV-07
        let show_power_zones = self.flow_overlay
            || matches!(
                self.tool,
                Tool::Build(BuildKind::PowerPole) | Tool::Build(BuildKind::CoalGenerator)
            )
            || self
                .hover_cell
                .and_then(|(hx, hy)| self.world.entity_at(hx, hy))
                .map(|eid| {
                    self.world.power_poles.get(eid).is_some()
                        || self.world.coal_generators.get(eid).is_some()
                })
                .unwrap_or(false)
            || self
                .selected_cell
                .and_then(|(sx, sy)| self.world.entity_at(sx, sy))
                .map(|eid| {
                    self.world.power_poles.get(eid).is_some()
                        || self.world.coal_generators.get(eid).is_some()
                })
                .unwrap_or(false);
        if show_power_zones {
            // Zona de arranque del Micro-Reactor EV-07 (`-10..=5, 2..=17` -> centro `-2.0, 10.0`, lado `16.0`)
            let ev_trip = self
                .world
                .power
                .ev07_network
                .and_then(|nid| self.world.power.networks.get(nid))
                .map(|n| n.tripped)
                .unwrap_or(false);
            let (zr, zg, zb) = if ev_trip {
                (1.00, 0.24, 0.30)
            } else {
                (0.20, 0.88, 1.00)
            };
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                -2.0,
                10.0,
                0.0,
                0.0,
                16.0,
                16.0,
                0.10,
                0.0,
                zr,
                zg,
                zb,
                -0.38,
            );
            let zone_w = (POLE_SUPPLY_RADIUS * 2 + 1) as f32;
            for (pos, id) in self.world.spatial_entries() {
                if self.world.power_poles.get(id).is_none() {
                    continue;
                }
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let (pr, pg, pb) = match net {
                    Some(n) if n.tripped => (1.00, 0.24, 0.30),
                    Some(n) if n.capacity_mw > 0.01 => (0.22, 0.92, 1.00),
                    _ => (1.00, 0.72, 0.24),
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    pos.x as f32 + 0.5,
                    pos.y as f32 + 0.5,
                    0.0,
                    0.0,
                    zone_w,
                    zone_w,
                    0.12,
                    0.0,
                    pr,
                    pg,
                    pb,
                    -0.44,
                );
            }
        }
    }
}
