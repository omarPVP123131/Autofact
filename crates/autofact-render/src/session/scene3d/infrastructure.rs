//! Scene assembly phase: infrastructure.
use super::*;

impl Session {
    pub(super) fn pack_scene_infrastructure(
        &mut self,
        mats: &Camera3dMatrices,
        lights: &mut SceneLights,
    ) {
        let cell_f = CELL as f32;
        // 3B) Cables Catenarios 3D Colgantes (`PowerCable`) entre EV-07, Postes Eléctricos y Generadores Térmicos
        let wire_blink = 0.55 + 0.45 * ((self.sim_time * 8.5).sin() * 0.5 + 0.5);
        for wseg in &self.world.power.wires {
            let min_wx = wseg.a[0].min(wseg.b[0]);
            let max_wx = wseg.a[0].max(wseg.b[0]);
            let min_wy = wseg.a[1].min(wseg.b[1]);
            let max_wy = wseg.a[1].max(wseg.b[1]);
            if !aabb_in_frustum(&mats.view_proj, min_wx, min_wy, max_wx, max_wy, 2.1) {
                continue;
            }
            let net = self.world.power.networks.get(wseg.network_index);
            let (wr, wg, wb, wglow) = match net {
                Some(n) if n.tripped => (1.85, 0.42, 0.42, 0.45 * wire_blink),
                Some(n) if n.capacity_mw > 0.01 => (0.95, 1.12, 1.24, 0.08),
                _ => (0.85, 0.85, 0.85, 0.0),
            };
            push_cable(
                &mut self.mesh_buckets_buf,
                wseg.a,
                wseg.b,
                0.024,
                wr,
                wg,
                wb,
                wglow,
            );
        }

        // 4) Cápsula de Evacuación Estrellada `EV-07` al Oeste + Bahía Receptora `PodDockBay` + Transpondedor Orbital
        let pod_cx = ESCAPE_POD_WORLD_X / cell_f;
        let pod_cy = ESCAPE_POD_WORLD_Y / cell_f;
        let sos_blink = 0.45 + 0.55 * ((self.sim_time * 3.4).sin() * 0.5 + 0.5);
        let pod_working =
            self.world.research.active_tech.is_some() && self.world.pod_lab.modules > 0;
        let orbital_on = self.world.research.is_unlocked(TechId::OrbitalTransponder);
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::EscapePod,
            pod_cx,
            pod_cy,
            0.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.85 * sos_blink,
        );
        // Bahía receptora gemela en el borde Oeste de la losa (`x = 0, y = 9..10`)
        push_inst(
            &mut self.mesh_buckets_buf,
            MeshId::PodDockBay,
            0.0,
            10.0,
            0.0,
            0.0,
            1.0,
            1.0,
            1.0,
            0.0,
            1.0,
            1.0,
            1.0,
            if pod_working { 1.35 } else { 0.48 },
        );
        if pod_working {
            lights.add(-0.35, 10.0, 0.62, 3.2, 0.22, 0.94, 1.00, 1.05);
        }
        if orbital_on {
            let orb_pulse = 0.82 + 0.18 * (self.sim_time * 6.0).sin();
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::LabCore,
                pod_cx - 0.12,
                pod_cy + 0.04,
                0.32,
                (self.sim_time * 2.8) % TAU,
                1.35,
                1.35,
                1.35,
                0.0,
                0.35,
                0.98,
                1.00,
                1.95 * orb_pulse,
            );
            // Haz continuo translúcido sin sombras de enlace orbital hacia el cielo
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.35,
                (self.sim_time * 1.4) % TAU,
                0.11,
                0.11,
                14.0,
                0.0,
                0.42,
                0.98,
                1.00,
                -0.92 * orb_pulse,
            );
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::GhostBox,
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.35,
                (-self.sim_time * 0.9) % TAU,
                0.28,
                0.28,
                14.0,
                0.0,
                0.18,
                0.88,
                1.00,
                -0.36 * orb_pulse,
            );
            lights.add(
                pod_cx - 0.12,
                pod_cy + 0.04,
                1.95,
                6.8,
                0.24,
                0.94,
                1.00,
                2.15 * orb_pulse,
            );
        } else {
            lights.add(
                pod_cx - 0.14,
                pod_cy + 0.08,
                1.05,
                3.6,
                1.0,
                0.66,
                0.26,
                0.95 * sos_blink,
            );
        }
    }
}
