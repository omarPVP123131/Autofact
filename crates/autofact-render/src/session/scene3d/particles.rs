//! Scene assembly phase: particles.
use super::*;

impl Session {
    pub(super) fn append_scene_particles(&self, mats: &Camera3dMatrices, out: &mut Vec<f32>) {
        let cell_f = CELL as f32;
        // Volcar partículas 3D reales (con Frustum Culling para escalar a mega-fábricas planetarias):
        // (a) Columnas continuas de humo y pavesas saliendo exactamente de las 2 chimeneas reales 3D de cada Fundición y Generador Térmico,
        //     más chispas vivas 3D del Láser Extractor y penachos de humo en Restos Orbitales!
        let mut p_count = 0u32;
        if let Some((lx, ly)) = self.laser_active_cell {
            let cx = lx as f32 + 0.5;
            let cy = ly as f32 + 0.5;
            let hz = match self.laser_active_kind {
                2 => 0.52,
                3 => 0.36,
                4 => 0.42,
                _ => 0.16,
            };
            for k in 0..10 {
                let ph = (self.sim_time * 3.8 + k as f32 * 0.137).fract();
                let ang = k as f32 * 2.399 + self.sim_time * 7.5;
                let r = ph * 0.42;
                let px = cx + ang.cos() * r;
                let py = cy + ang.sin() * r;
                let pz = hz + ph * (1.0 - ph) * 0.85;
                let sz = 0.048 * (1.0 - ph * 0.55);
                let (sr, sg, sb) = if (k & 1) == 0 {
                    (0.25, 0.96, 1.00)
                } else {
                    (1.00, 0.72, 0.24)
                };
                out.extend_from_slice(&[px, py, pz, sz, sr, sg, sb, (1.0 - ph) * 0.95]);
                p_count += 1;
            }
        }
        if self.world.procedural_planet {
            for (&coord, chunk) in &self.world.chunks {
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for prop in &chunk.props {
                    if prop.kind != PropKind::OrbitalWreck
                        || chunk.cleared_props.contains(&(prop.lx, prop.ly))
                    {
                        continue;
                    }
                    let gx = base_gx + prop.lx as i32;
                    let gy = base_gy + prop.ly as i32;
                    if !aabb_in_frustum(
                        &mats.view_proj,
                        gx as f32,
                        gy as f32,
                        gx as f32 + 1.0,
                        gy as f32 + 1.0,
                        2.8,
                    ) {
                        continue;
                    }
                    let wx = gx as f32 + 0.5;
                    let wy = gy as f32 + 0.5;
                    for k in 0..3 {
                        let ph =
                            (self.sim_time * 0.48 + prop.variant as f32 * 0.19 + k as f32 * 0.33)
                                .fract();
                        let drift = ph * ph * 0.45;
                        out.extend_from_slice(&[
                            wx + drift * 0.42,
                            wy - drift * 0.24,
                            0.55 + ph * 1.35,
                            0.09 + ph * 0.20,
                            0.18,
                            0.20,
                            0.24,
                            (1.0 - ph) * 0.36,
                        ]);
                        p_count += 1;
                    }
                }
            }
        }
        for (pos, id) in self.world.spatial_entries() {
            if let Some(cg) = self.world.coal_generators.get(id) {
                let tripped = self
                    .world
                    .power_network_info_at_cell(pos.x, pos.y)
                    .map(|n| n.tripped)
                    .unwrap_or(false);
                if cg.has_fuel()
                    && !self.world.disabled_entities.contains(&id)
                    && !tripped
                    && aabb_in_frustum(
                        &mats.view_proj,
                        pos.x as f32,
                        pos.y as f32,
                        (pos.x + 2) as f32,
                        (pos.y + 2) as f32,
                        4.2,
                    )
                {
                    let cx = pos.x as f32 + 1.0;
                    let cy = pos.y as f32 + 1.0;
                    let yaw = cg.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                    let (sy_a, cy_a) = yaw.sin_cos();
                    let seed = (pos.x * 19 + pos.y * 31) as f32 * 0.29;
                    for (si, &ly) in [-0.34f32, 0.34f32].iter().enumerate() {
                        let sx0 = cx - 0.58 * cy_a - ly * sy_a;
                        let sy0 = cy - 0.58 * sy_a + ly * cy_a;
                        for k in 0..4 {
                            let ph =
                                (self.sim_time * 0.72 + seed + si as f32 * 0.41 + k as f32 * 0.25)
                                    .fract();
                            let drift = ph * ph * 0.52;
                            let px = sx0
                                + drift * 0.55
                                + (self.sim_time * 2.1 + k as f32).sin() * 0.04 * ph;
                            let py = sy0 - drift * 0.28;
                            let pz = 1.94 + ph * 1.45;
                            let sz = 0.11 + ph * 0.24;
                            let alpha = (1.0 - ph) * 0.48;
                            out.extend_from_slice(&[px, py, pz, sz, 0.16, 0.17, 0.20, alpha]);
                            p_count += 1;
                        }
                        let e_ph = (self.sim_time * 1.65 + seed + si as f32 * 0.5).fract();
                        out.extend_from_slice(&[
                            sx0 + (self.sim_time * 5.0 + si as f32).sin() * 0.05,
                            sy0,
                            1.92 + e_ph * 0.75,
                            0.046 * (1.0 - e_ph * 0.5),
                            1.0,
                            0.56,
                            0.16,
                            (1.0 - e_ph) * 0.88,
                        ]);
                        p_count += 1;
                    }
                }
            }
            let Some(sm) = self.world.smelters.get(id) else {
                continue;
            };
            if !aabb_in_frustum(
                &mats.view_proj,
                pos.x as f32,
                pos.y as f32,
                (pos.x + 2) as f32,
                (pos.y + 2) as f32,
                3.8,
            ) {
                continue;
            }
            let cx = pos.x as f32 + 1.0;
            let cy = pos.y as f32 + 1.0;
            let yaw = sm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
            let (sy_a, cy_a) = yaw.sin_cos();
            let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                (cx + lx * cy_a - ly * sy_a, cy + lx * sy_a + ly * cy_a)
            };
            let active = smelter_visual_active(&self.world, id);
            if !active {
                continue;
            }
            let seed = (pos.x * 13 + pos.y * 29) as f32 * 0.37;

            let puffs_per_stack = if active { 5 } else { 2 };
            for (st_idx, &sy_local) in [-0.44f32, 0.44f32].iter().enumerate() {
                if !active && st_idx == 1 {
                    continue;
                }
                let (sx0, sy0) = rot_local(-0.46, sy_local);
                for k in 0..puffs_per_stack {
                    let phase = (self.sim_time * (if active { 0.72 } else { 0.34 })
                        + seed
                        + st_idx as f32 * 0.43
                        + k as f32 / puffs_per_stack as f32)
                        .fract();
                    // Deriva suave de viento hacia el Noreste al ganar altura
                    let wx =
                        sx0 + phase * 0.34 + (self.sim_time * 2.1 + k as f32).sin() * 0.035 * phase;
                    let wy =
                        sy0 - phase * 0.22 + (self.sim_time * 1.7 + k as f32).cos() * 0.030 * phase;
                    let wz = 2.08 + phase * (if active { 1.48 } else { 0.85 });
                    let sz = if active {
                        0.10 + phase * 0.26
                    } else {
                        0.07 + phase * 0.14
                    };
                    let alpha = (1.0 - phase) * phase.sqrt() * (if active { 0.56 } else { 0.22 });
                    let warm =
                        (1.0 - phase * 1.8).clamp(0.0, 1.0) * (if active { 0.35 } else { 0.08 });
                    out.extend_from_slice(&[
                        wx,
                        wy,
                        wz,
                        sz,
                        0.28 + warm * 0.45,
                        0.26 + warm * 0.18,
                        0.27,
                        alpha,
                    ]);
                    p_count += 1;
                }
            }

            // Pavesas incandescentes ascendiendo sobre el crisol frontal abierto cuando está fundiendo
            if active {
                let (hx0, hy0) = rot_local(0.24, 0.0);
                for k in 0..3 {
                    let phase = (self.sim_time * 1.35 + seed * 1.7 + k as f32 * 0.333).fract();
                    let swirl = self.sim_time * 4.2 + k as f32 * 2.1;
                    let ex = hx0 + swirl.cos() * 0.11 * phase + phase * 0.12;
                    let ey = hy0 + swirl.sin() * 0.11 * phase - phase * 0.08;
                    let ez = 1.06 + phase * 1.15;
                    out.extend_from_slice(&[
                        ex,
                        ey,
                        ez,
                        0.048 * (1.0 - phase * 0.45),
                        1.0,
                        0.62 - phase * 0.28,
                        0.16,
                        (1.0 - phase) * 0.92,
                    ]);
                    p_count += 1;
                }
            }
        }

        // Chispas cian/eléctricas de arco CNC sobre Ensambladoras activas!
        for (pos, id) in self.world.spatial_entries() {
            let Some(asm) = self.world.assemblers.get(id) else {
                continue;
            };
            if asm.timer <= 0.001 || asm.out_count >= 6 {
                continue;
            }
            let fp = asm.footprint();
            let fp_sc = fp.w as f32 / 2.0;
            let cx = pos.x as f32 + fp.w as f32 * 0.5;
            let cy = pos.y as f32 + fp.h as f32 * 0.5;
            let yaw = asm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
            let (sy_a, cy_a) = yaw.sin_cos();
            let seed = (pos.x * 11 + pos.y * 19) as f32 * 0.41;
            let t_cnc = self.sim_time * 5.6 + seed;
            let wx_l = (t_cnc * 1.3).sin() * 0.24 * fp_sc;
            let wy_l = (t_cnc * 2.1).cos() * 0.22 * fp_sc;
            let ax0 = cx + wx_l * cy_a - wy_l * sy_a;
            let ay0 = cy + wx_l * sy_a + wy_l * cy_a;
            for k in 0..3 {
                let ph = (self.sim_time * 2.6 + seed + k as f32 * 0.333).fract();
                let ang = seed * 3.1 + k as f32 * 2.09 + self.sim_time * 3.0;
                let rad = 0.05 + ph * 0.22;
                let sx = ax0 + ang.cos() * rad;
                let sy = ay0 + ang.sin() * rad;
                let sz_z = (0.56 + ph * 0.26 * (1.0 - ph)) * fp_sc;
                out.extend_from_slice(&[
                    sx,
                    sy,
                    sz_z,
                    0.042 * (1.0 - ph * 0.5),
                    0.26,
                    0.92,
                    1.0,
                    (1.0 - ph) * 0.90,
                ]);
                p_count += 1;
            }
        }

        // (b) Partículas transitorias de juego (chispas mineras, polvo de construcción, pulsos de Silo)
        for p in &self.vfx.particles {
            if matches!(p.kind, ParticleKind::Smoke | ParticleKind::Ember) {
                continue;
            }
            let t = (p.age / p.lifetime.max(0.01)).clamp(0.0, 1.0);
            let px = p.x / cell_f;
            let py = p.y / cell_f;
            let (pz, sz, r, g, b, alpha) = match p.kind {
                ParticleKind::Smoke | ParticleKind::Ember => unreachable!(),
                ParticleKind::Spark => (
                    0.34 + (1.0 - (2.0 * t - 1.0).powi(2)) * 0.42,
                    0.048 * (1.0 - t * 0.5),
                    1.0,
                    0.82,
                    0.42,
                    1.0 - t,
                ),
                ParticleKind::Dust => (
                    0.06 + t * 0.18,
                    0.08 + t * 0.11,
                    0.52,
                    0.49,
                    0.44,
                    (1.0 - t) * 0.36,
                ),
            };
            out.extend_from_slice(&[px, py, pz, sz, r, g, b, alpha]);
            p_count += 1;
        }
        // Si hay arco de soldadura activo, añadir destellos brillantes en la punta y a lo largo del haz
        if out[56] > 0.5 {
            let x0 = out[57];
            let y0 = out[58];
            let z0 = out[59];
            let x1 = out[60];
            let y1 = out[61];
            let z1 = out[62];
            let raw_t = out[63];
            let fade = raw_t.abs().clamp(0.0, 1.0);
            let (br, bg, bb) = if raw_t < 0.0 {
                (1.0, 0.38, 0.20)
            } else {
                (1.0, 0.86, 0.48)
            };
            for step in 0..=8 {
                let u = step as f32 / 8.0;
                let jx = ((self.sim_time * 43.0 + step as f32 * 3.1).sin())
                    * 0.025
                    * (1.0 - (2.0 * u - 1.0).abs());
                out.extend_from_slice(&[
                    x0 + (x1 - x0) * u + jx,
                    y0 + (y1 - y0) * u - jx,
                    z0 + (z1 - z0) * u + (u * (1.0 - u)) * 0.14,
                    if step == 8 { 0.14 } else { 0.065 },
                    br,
                    bg,
                    bb,
                    fade * 0.92,
                ]);
                p_count += 1;
            }
        }
        out[95] = p_count as f32;
    }
}
