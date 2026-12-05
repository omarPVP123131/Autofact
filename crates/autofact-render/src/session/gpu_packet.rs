//! Session: gpu packet responsibility.
use super::*;

impl Session {
    /// Empaqueta toda la escena visible y telemetría en un stream contiguo `f32` sin reservas de heap
    /// para el pipeline WebGL2 con shaders 2.5D PBR (`< 0.05 ms` por fotograma).
    pub fn pack_gpu_scene(&self, out: &mut Vec<f32>) {
        out.clear();
        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);
        let tool_idx = match self.tool {
            Tool::Inspect => 0.0,
            Tool::Build(BuildKind::Belt) => 1.0,
            Tool::Build(BuildKind::Underground) => 2.0,
            Tool::Build(BuildKind::Inserter) => 3.0,
            Tool::Build(BuildKind::Splitter) => 4.0,
            Tool::Build(BuildKind::Miner) => 5.0,
            Tool::Build(BuildKind::Smelter) => 6.0,
            Tool::Build(BuildKind::Assembler) => 7.0,
            Tool::Build(BuildKind::Silo) => 8.0,
            Tool::Build(BuildKind::Lab) => 9.0,
            Tool::Build(BuildKind::PowerPole) => 10.0,
            Tool::Build(BuildKind::CoalGenerator) => 11.0,
            Tool::Build(BuildKind::Depot) => 14.0,
            Tool::Slab => 12.0,
            Tool::Demolish => 13.0,
        };
        let build_dir_f = self.build_dir.quarter_turns_from_east() as f32;
        let hud_mode_f = match self.hud.mode {
            HudMode::Maximal => 0.0,
            HudMode::Immersive => 1.0,
            HudMode::Minimal => 2.0,
        };
        let (hx, hy) = match self.hover_cell {
            Some((cx, cy)) => (cx as f32, cy as f32),
            None => (-999.0, -999.0),
        };
        let (g_state, g_x, g_y, g_kind, g_dir) = match self.compute_ghost() {
            None => (0.0, 0.0, 0.0, 0.0, 0.0),
            Some(GhostSpec::Build {
                kind,
                anchor,
                dir,
                valid,
            }) => {
                let k = match kind {
                    BuildKind::Belt | BuildKind::Underground => 0.0,
                    BuildKind::Miner => 1.0,
                    BuildKind::Smelter
                    | BuildKind::Assembler
                    | BuildKind::Lab
                    | BuildKind::CoalGenerator
                    | BuildKind::Depot => 2.0,
                    BuildKind::Splitter | BuildKind::Inserter => 3.0,
                    BuildKind::Silo | BuildKind::PowerPole => 4.0,
                };
                (
                    if valid { 1.0 } else { 2.0 },
                    anchor.x as f32,
                    anchor.y as f32,
                    k,
                    dir.quarter_turns_from_east() as f32,
                )
            }
            Some(GhostSpec::Slab { anchor, valid, .. }) => (
                if valid { 1.0 } else { 2.0 },
                anchor.x as f32,
                anchor.y as f32,
                0.0,
                0.0,
            ),
            Some(GhostSpec::Demolish {
                anchor,
                fp,
                has_target,
            }) => (
                if has_target { 3.0 } else { 4.0 },
                anchor.x as f32,
                anchor.y as f32,
                if fp.w >= 2 { 6.0 } else { 5.0 },
                0.0,
            ),
        };

        // Reservar preámbulo fijo de 46 floats (`0..46`)
        out.resize(46, 0.0);
        out[0] = self.cam.x;
        out[1] = self.cam.y;
        out[2] = self.cam.zoom;
        out[3] = 30.0; // ancho de plataforma industrial
        out[4] = 20.0; // alto de plataforma industrial
        out[5] = CELL as f32;
        out[6] = self.sim_time;
        out[7] = if self.paused { 1.0 } else { 0.0 };
        out[8] = self.player_x;
        out[9] = self.player_y;
        out[10] = self.player_vx;
        out[11] = self.player_vy;
        out[12] = self.player_angle;
        out[13] = self.walk_phase;
        out[14] = speed_norm;
        out[15] = tool_idx;
        out[16] = build_dir_f;
        out[17] = if self.build_mode == BuildMode::Cost {
            1.0
        } else {
            0.0
        };
        out[18] = if self.goal_reached { 1.0 } else { 0.0 };
        out[19] = self.world.total_plates_in_silos() as f32;
        out[20] = self.plates_per_min;
        out[21] = PHASE1_GOAL_PLATES_PER_MIN;
        out[22] = hud_mode_f;
        out[23] = if self.cam_follow { 1.0 } else { 0.0 };
        out[24] = hx;
        out[25] = hy;
        out[26] = g_state;
        out[27] = g_x;
        out[28] = g_y;
        out[29] = g_kind;
        out[30] = g_dir;
        out[31] = self.world.entities.alive as f32;

        if let Some(beam) = self.vfx.beam {
            let t = (beam.age / beam.duration).clamp(0.0, 1.0);
            let is_demolish = if ((beam.color >> 16) & 0xFF) > 200 {
                1.0
            } else {
                0.0
            };
            out[39] = 1.0;
            out[40] = beam.x0;
            out[41] = beam.y0;
            out[42] = beam.x1;
            out[43] = beam.y1;
            out[44] = t;
            out[45] = is_demolish;
        }

        // 1) Vetas de mineral (`4` floats por veta: gx, gy, res_kind, rot_quarters)
        let mut vein_count = 0u32;
        for (&(gx, gy), &rk) in &self.world.resources {
            let rk_id = rk.index() as f32;
            let h =
                ((gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663)) & 3;
            out.extend_from_slice(&[gx as f32, gy as f32, rk_id, h as f32]);
            vein_count += 1;
        }

        // 2) Cintas transportadoras (`6` floats: gx, gy, shape_id, rot_quarters, pop_scale, 0.0)
        let mut belt_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            let Some(b) = self.world.belts.get(id) else {
                continue;
            };
            let (shape, _) = infer_belt_shape(&self.world, pos, b.dir);
            let shape_id = match shape {
                BeltShape::Straight => 0.0,
                BeltShape::CornerFromNorth => 1.0,
                BeltShape::CornerFromSouth => 2.0,
            };
            let rot = b.dir.quarter_turns_from_east() as f32;
            let scale = self.vfx.building_scale(pos.x, pos.y);
            out.extend_from_slice(&[pos.x as f32, pos.y as f32, shape_id, rot, scale, 0.0]);
            belt_count += 1;
        }

        // 3) Máquinas (`8` floats: gx, gy, cells_w, kind_id, rot_quarters, pop_scale, active, state_val)
        let mut machine_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            if self.world.belts.get(id).is_some() {
                continue;
            }
            let scale = self.vfx.building_scale(pos.x, pos.y);
            if let Some(m) = self.world.miners.get(id) {
                let has_vein =
                    !self.world.require_veins || self.world.resource_at(pos.x, pos.y).is_some();
                let ratio = if m.interval > 0.01 {
                    (m.timer / m.interval).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    0.0, // Miner
                    m.dir.quarter_turns_from_east() as f32,
                    scale,
                    if has_vein { 1.0 } else { 0.0 },
                    ratio,
                ]);
                machine_count += 1;
            } else if let Some(sm) = self.world.smelters.get(id) {
                let active = sm.input_ore > 0 || sm.output_plates > 0;
                let ratio = if sm.craft_time > 0.01 {
                    (sm.timer / sm.craft_time).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    2.0,
                    1.0, // Smelter 2×2
                    sm.dir.quarter_turns_from_east() as f32,
                    scale,
                    if active { 1.0 } else { 0.0 },
                    ratio,
                ]);
                machine_count += 1;
            } else if let Some(sp) = self.world.splitters.get(id) {
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    2.0, // Splitter
                    sp.dir.quarter_turns_from_east() as f32,
                    scale,
                    if sp.buffer.is_some() { 1.0 } else { 0.0 },
                    (sp.rr_index & 1) as f32,
                ]);
                machine_count += 1;
            } else if let Some(silo) = self.world.silos.get(id) {
                out.extend_from_slice(&[
                    pos.x as f32,
                    pos.y as f32,
                    1.0,
                    3.0, // Silo
                    0.0,
                    scale,
                    if silo.plate_count > 0 { 1.0 } else { 0.0 },
                    silo.plate_count as f32,
                ]);
                machine_count += 1;
            }
        }

        // Cápsula de Evacuación Estrellada (`EV-07`) al Oeste de la plataforma (`kind_id = 4.0`, `cells_w = 2.0`)
        out.extend_from_slice(&[
            (ESCAPE_POD_WORLD_X / CELL as f32) - 1.0,
            (ESCAPE_POD_WORLD_Y / CELL as f32) - 1.0,
            2.0,
            4.0, // EscapePod EV-07
            0.0,
            1.0,
            1.0,
            0.0,
        ]);
        machine_count += 1;

        // 4) Ítems sobre cintas siguiendo curvas polares suaves (`4` floats: wx, wy, item_kind, progress)
        let mut item_count = 0u32;
        for (pos, id) in self.world.spatial_entries() {
            let Some(b) = self.world.belts.get(id) else {
                continue;
            };
            let Some((ik, in_side, progress)) =
                self.belt_motion
                    .sample(&self.world, id, pos, self.acc / TICK_DT, self.paused)
            else {
                continue;
            };
            let (wx, wy) = belt_item_world_center(pos, in_side, b.dir, progress);
            let kind_f = ik.index() as f32;
            out.extend_from_slice(&[wx, wy, kind_f, progress]);
            item_count += 1;
        }

        // 5) Partículas VFX (`7` floats: wx, wy, vx, vy, age_norm, size, kind_id)
        let mut particle_count = 0u32;
        for p in &self.vfx.particles {
            let t = (p.age / p.lifetime.max(0.01)).clamp(0.0, 1.0);
            let k_id = match p.kind {
                ParticleKind::Dust => 0.0,
                ParticleKind::Spark => 1.0,
                ParticleKind::Ember => 2.0,
                ParticleKind::Smoke => 3.0,
            };
            out.extend_from_slice(&[p.x, p.y, p.vx, p.vy, t, p.size, k_id]);
            particle_count += 1;
        }

        // 6) Pulsos de entrega en Silos (`3` floats: wx, wy, t_norm)
        let mut pulse_count = 0u32;
        for (&(gx, gy), &t) in &self.vfx.silo_pulses {
            let wx = (gx as f32 + 0.5) * CELL as f32;
            let wy = (gy as f32 + 0.5) * CELL as f32;
            out.extend_from_slice(&[wx, wy, t.clamp(0.0, 1.0)]);
            pulse_count += 1;
        }

        // 7) Etiquetas flotantes `+1` (`3` floats: wx, wy, t_norm)
        let mut tag_count = 0u32;
        for tag in &self.vfx.floating_tags {
            if !tag.plus_one {
                continue;
            }
            let t = (tag.age / tag.duration.max(0.01)).clamp(0.0, 1.0);
            out.extend_from_slice(&[tag.wx, tag.wy, t]);
            tag_count += 1;
        }

        out[32] = vein_count as f32;
        out[33] = belt_count as f32;
        out[34] = machine_count as f32;
        out[35] = item_count as f32;
        out[36] = particle_count as f32;
        out[37] = pulse_count as f32;
        out[38] = tag_count as f32;
    }
}
