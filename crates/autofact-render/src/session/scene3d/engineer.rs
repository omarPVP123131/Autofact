//! Scene assembly phase: engineer.
use super::*;

impl Session {
    pub(super) fn pack_scene_engineer(
        &mut self,
        night_f: f32,
        lights: &mut SceneLights,
        out: &mut Vec<f32>,
    ) {
        let cell_f = CELL as f32;
        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);
        // 5) Ingeniero Pionero HUMANO articulado (camina sobre losas FICSIT +35%, roca planetaria o cintas 3D!)
        let px_c = self.player_x / cell_f;
        let py_c = self.player_y / cell_f;
        let foot_gx = px_c.floor() as i32;
        let foot_gy = py_c.floor() as i32;
        let base_z = if self.world.belt_at(foot_gx, foot_gy).is_some() {
            0.176
        } else if self.world.has_slab(foot_gx, foot_gy) {
            0.004
        } else {
            -0.012
        };

        let stride = self.walk_phase.sin() * 0.62 * speed_norm;
        let bob = self.walk_phase.cos().abs() * 0.035 * speed_norm;
        let pyaw = self.player_angle;
        let (psy, pcy) = pyaw.sin_cos();
        let prot = |lx: f32, ly: f32| -> (f32, f32) {
            (px_c + lx * pcy - ly * psy, py_c + lx * psy + ly * pcy)
        };
        let welding_pose = if self.vfx.beam.is_some() || self.laser_active_cell.is_some() {
            -0.64
        } else {
            stride * 0.78
        };

        if !self.cam.first_person {
            let headlamp_glow = if self.night_mode { 1.35 } else { 0.04 };
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::EngTorsoHead,
                px_c,
                py_c,
                base_z + 0.45 + bob,
                pyaw,
                1.0,
                1.0,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                headlamp_glow,
            );
            let (llx, lly) = prot(0.0, -0.09);
            let (rlx, rly) = prot(0.0, 0.09);
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::EngLeg,
                llx,
                lly,
                base_z + 0.45 + bob,
                pyaw,
                1.0,
                1.0,
                1.0,
                stride,
                1.0,
                1.0,
                1.0,
                0.0,
            );
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::EngLeg,
                rlx,
                rly,
                base_z + 0.45 + bob,
                pyaw,
                1.0,
                1.0,
                1.0,
                -stride,
                1.0,
                1.0,
                1.0,
                0.0,
            );
            let (lax, lay) = prot(0.0, -0.20);
            let (rax, ray) = prot(0.0, 0.20);
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::EngArmL,
                lax,
                lay,
                base_z + 0.76 + bob,
                pyaw,
                1.0,
                1.0,
                1.0,
                -stride * 0.85,
                1.0,
                1.0,
                1.0,
                0.0,
            );
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::EngArmR,
                rax,
                ray,
                base_z + 0.76 + bob,
                pyaw,
                1.0,
                1.0,
                1.0,
                welding_pose,
                1.0,
                1.0,
                1.0,
                0.0,
            );
        }
        // Haz cónico óptico real de la linterna frontal del ingeniero (`out[96..103]`)
        // Se enciende progresivamente al caer el crepúsculo y alcanza potencia completa en la noche Factorio
        let (flx, fly) = if self.cam.first_person {
            (px_c, py_c)
        } else {
            prot(0.16, 0.0)
        };
        out[96] = flx;
        out[97] = fly;
        out[98] = if self.cam.first_person {
            self.cam.first_person_height
        } else {
            base_z + 1.08 + bob
        };
        out[99] = self.flash_aim[0];
        out[100] = self.flash_aim[1];
        out[101] = self.flash_aim[2];
        out[102] = ((night_f - 0.28) / 0.44).clamp(0.0, 1.0);

        // Haz 3D de soldadura / corte cuando se construye, demuele o se usa el Láser Extractor del Pionero!
        if let Some((lx, ly)) = self.laser_active_cell {
            let (wx0, wy0) = prot(0.45, 0.17);
            let tx1 = lx as f32 + 0.5;
            let ty1 = ly as f32 + 0.5;
            let hit_z = match self.laser_active_kind {
                2 => 0.52, // XenoTree / BioShrub
                3 => 0.36, // MineralBoulder / RockOutcrop
                4 => 0.42, // OrbitalWreck
                _ => 0.16, // Veta geológica
            };
            let pulse = 0.88 + 0.12 * (self.sim_time * 36.0).sin();
            push_laser_beam(
                &mut self.mesh_buckets_buf,
                [wx0, wy0, base_z + 0.64 + bob],
                [tx1, ty1, hit_z],
                0.042 * pulse,
                0.24,
                0.96,
                1.00,
                0.92,
            );
            out[56] = 1.0;
            out[57] = wx0;
            out[58] = wy0;
            out[59] = base_z + 0.64 + bob;
            out[60] = tx1;
            out[61] = ty1;
            out[62] = hit_z;
            out[63] = 0.95;
            lights.add(tx1, ty1, hit_z + 0.32, 4.4, 0.22, 0.92, 1.00, 1.95 * pulse);
        } else if let Some(beam) = self.vfx.beam {
            let t = (beam.age / beam.duration).clamp(0.0, 1.0);
            let is_demolish = ((beam.color >> 16) & 0xFF) > 200;
            let (wx0, wy0) = prot(0.45, 0.17);
            let tx1 = beam.x1 / cell_f;
            let ty1 = beam.y1 / cell_f;
            let (br, bg, bb) = if is_demolish {
                (1.00, 0.36, 0.22)
            } else {
                (0.28, 0.94, 1.00)
            };
            push_laser_beam(
                &mut self.mesh_buckets_buf,
                [wx0, wy0, base_z + 0.62],
                [tx1, ty1, 0.28],
                0.032 * (1.0 - t * 0.4),
                br,
                bg,
                bb,
                (1.0 - t) * 0.88,
            );
            out[56] = 1.0;
            out[57] = wx0;
            out[58] = wy0;
            out[59] = base_z + 0.62;
            out[60] = tx1;
            out[61] = ty1;
            out[62] = 0.28;
            out[63] = if is_demolish { -(1.0 - t) } else { 1.0 - t };
            if is_demolish {
                lights.add(tx1, ty1, 0.55, 3.2, 1.0, 0.35, 0.18, (1.0 - t) * 1.5);
            } else {
                lights.add(tx1, ty1, 0.55, 3.2, 1.0, 0.76, 0.32, (1.0 - t) * 1.5);
            }
        }
    }
}
