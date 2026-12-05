//! Scene assembly phase: terrain.
use super::*;

impl Session {
    pub(super) fn pack_scene_terrain(
        &mut self,
        mats: &Camera3dMatrices,
        night_f: f32,
        out: &mut Vec<f32>,
    ) {
        // 1) Torres esquineras de Zona Cero `EV-07` + Chunks Planetarios `32×32` con Frustum Culling jerárquico
        if aabb_in_frustum(&mats.view_proj, -2.0, -1.0, 31.0, 21.0, 2.4) {
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::FoundationPad,
                0.0,
                0.0,
                0.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.0,
            );
        }

        let mut visible_chunks = 0u32;
        if self.world.procedural_planet {
            for (&coord, chunk) in &self.world.chunks {
                let wx0 = (coord.cx * CHUNK_SIZE) as f32;
                let wy0 = (coord.cy * CHUNK_SIZE) as f32;
                if !aabb_in_frustum(
                    &mats.view_proj,
                    wx0,
                    wy0,
                    wx0 + CHUNK_SIZE as f32,
                    wy0 + CHUNK_SIZE as f32,
                    1.2,
                ) {
                    continue;
                }
                visible_chunks += 1;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::AlienTerrain,
                    wx0,
                    wy0,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );

                // Emisión O(losas activas) por escaneo hardware de bits `trailing_zeros()`
                if chunk.any_slab() {
                    let base_gx = coord.cx * CHUNK_SIZE;
                    let base_gy = coord.cy * CHUNK_SIZE;
                    for (word_idx, &word) in chunk.slabs.iter().enumerate() {
                        let mut bits = word;
                        while bits != 0 {
                            let bit = bits.trailing_zeros() as usize;
                            bits &= bits - 1;
                            let cell_idx = word_idx * 64 + bit;
                            let lx = (cell_idx & 31) as i32;
                            let ly = (cell_idx >> 5) as i32;
                            let gx = base_gx + lx;
                            let gy = base_gy + ly;
                            if aabb_in_frustum(
                                &mats.view_proj,
                                gx as f32,
                                gy as f32,
                                gx as f32 + 1.0,
                                gy as f32 + 1.0,
                                0.2,
                            ) {
                                push_inst(
                                    &mut self.mesh_buckets_buf,
                                    MeshId::SlabTile,
                                    gx as f32 + 0.5,
                                    gy as f32 + 0.5,
                                    0.0,
                                    0.0,
                                    1.0,
                                    1.0,
                                    1.0,
                                    0.0,
                                    1.0,
                                    1.0,
                                    1.0,
                                    0.0,
                                );
                            }
                        }
                    }
                }

                // Flora xeno-botánica, peñascos minerales y restos orbitales (Fase 3.5)
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for prop in &chunk.props {
                    if chunk.cleared_props.contains(&(prop.lx, prop.ly))
                        || chunk.has_slab(prop.lx as usize, prop.ly as usize)
                    {
                        continue;
                    }
                    let gx = base_gx + prop.lx as i32;
                    let gy = base_gy + prop.ly as i32;
                    if self.world.entity_at(gx, gy).is_some()
                        || self.world.resource_at(gx, gy).is_some()
                        || ((-5..=0).contains(&gx) && (7..=12).contains(&gy))
                    {
                        continue;
                    }
                    let max_h = match prop.kind {
                        PropKind::XenoTree => 1.8,
                        PropKind::OrbitalWreck | PropKind::MineralBoulder => 1.1,
                        _ => 0.8,
                    };
                    if !aabb_in_frustum(
                        &mats.view_proj,
                        gx as f32,
                        gy as f32,
                        gx as f32 + 1.0,
                        gy as f32 + 1.0,
                        max_h,
                    ) {
                        continue;
                    }
                    let var = prop.variant;
                    let yaw = (var as f32) * (TAU / 8.0);
                    // Vibración táctil si el Láser Extractor está cortando exactamente esta celda!
                    let being_cut = self.laser_active_cell == Some((gx, gy));
                    let jitter_x = if being_cut {
                        (self.sim_time * 48.0).sin() * 0.025
                    } else {
                        0.0
                    };
                    let jitter_y = if being_cut {
                        (self.sim_time * 57.0).cos() * 0.025
                    } else {
                        0.0
                    };
                    let cut_glow = if being_cut {
                        0.55 + 0.45 * self.laser_progress_norm
                    } else {
                        0.0
                    };
                    let biome = self.world.biome_at(gx, gy);
                    match prop.kind {
                        PropKind::RockOutcrop => {
                            let sc = 0.82 + ((var & 3) as f32) * 0.14;
                            let (tr, tg, tb) = match biome {
                                BiomeKind::BasaltSteppe => (0.96, 0.98, 1.06),
                                BiomeKind::OchreBadlands => (1.18, 0.96, 0.82),
                                BiomeKind::CarbonBasin => (0.72, 0.76, 0.86),
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::RockOutcrop,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                tr,
                                tg,
                                tb,
                                cut_glow,
                            );
                        }
                        PropKind::XenoTree => {
                            let sway = (self.sim_time * 1.15 + (gx * 7 + gy * 13) as f32 * 0.37)
                                .sin()
                                * 0.028;
                            let sc_xy = 0.86 + ((var & 3) as f32) * 0.13;
                            let sc_z = 0.88 + (((var >> 1) & 3) as f32) * 0.15;
                            let (tr, tg, tb) = match biome {
                                BiomeKind::BasaltSteppe => (0.95, 1.06, 1.04),
                                BiomeKind::OchreBadlands => (1.16, 0.92, 0.86),
                                BiomeKind::CarbonBasin => (0.86, 1.08, 1.12),
                            };
                            let night_bio = (0.28 + night_f * 1.35).max(cut_glow);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::XenoTree,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc_xy,
                                sc_xy,
                                sc_z,
                                sway,
                                tr,
                                tg,
                                tb,
                                night_bio,
                            );
                        }
                        PropKind::BioShrub => {
                            let sc = 0.84 + ((var & 3) as f32) * 0.14;
                            let pulse = 0.78 + 0.22 * (self.sim_time * 2.4 + var as f32).sin();
                            let night_bio = ((0.45 + night_f * 1.65) * pulse).max(cut_glow);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BioShrub,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                night_bio,
                            );
                        }
                        PropKind::MineralBoulder => {
                            let sc = 0.90 + ((var & 3) as f32) * 0.12;
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MineralBoulder,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                sc,
                                sc,
                                sc,
                                0.0,
                                1.02,
                                1.02,
                                1.04,
                                cut_glow,
                            );
                        }
                        PropKind::OrbitalWreck => {
                            let beacon_blink: f32 =
                                if ((self.sim_time * 2.6 + var as f32 * 0.7).sin()) > 0.15 {
                                    1.65
                                } else {
                                    0.35
                                };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::OrbitalWreck,
                                gx as f32 + 0.5 + jitter_x,
                                gy as f32 + 0.5 + jitter_y,
                                0.0,
                                yaw,
                                1.04,
                                1.04,
                                1.04,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                beacon_blink.max(cut_glow),
                            );
                        }
                    }
                }
            }
        } else {
            // Mundo sintético mínimo (tests): emitir suelo local + cualquier losa explícita
            for cy in -2..=2 {
                for cx in -2..=2 {
                    let wx0 = (cx * CHUNK_SIZE) as f32;
                    let wy0 = (cy * CHUNK_SIZE) as f32;
                    if aabb_in_frustum(
                        &mats.view_proj,
                        wx0,
                        wy0,
                        wx0 + CHUNK_SIZE as f32,
                        wy0 + CHUNK_SIZE as f32,
                        1.0,
                    ) {
                        visible_chunks += 1;
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::AlienTerrain,
                            wx0,
                            wy0,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                        );
                    }
                }
            }
            for (&coord, chunk) in &self.world.chunks {
                if !chunk.any_slab() {
                    continue;
                }
                let base_gx = coord.cx * CHUNK_SIZE;
                let base_gy = coord.cy * CHUNK_SIZE;
                for (word_idx, &word) in chunk.slabs.iter().enumerate() {
                    let mut bits = word;
                    while bits != 0 {
                        let bit = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        let cell_idx = word_idx * 64 + bit;
                        let gx = base_gx + (cell_idx & 31) as i32;
                        let gy = base_gy + (cell_idx >> 5) as i32;
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::SlabTile,
                            gx as f32 + 0.5,
                            gy as f32 + 0.5,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                            1.0,
                            1.0,
                            1.0,
                            0.0,
                        );
                    }
                }
            }
        }
        out[152] = visible_chunks as f32;

        // 2) Vetas minerales 3D (Hierro, Malaquita/Cobre y Antracita/Carbón) con Frustum Culling
        let miner_tool_active = self.tool == Tool::Build(BuildKind::Miner);
        let vein_pulse = if miner_tool_active {
            1.14 + 0.16 * (self.sim_time * 4.8).sin()
        } else {
            1.0
        };
        for (&(gx, gy), &rk) in &self.world.resources {
            if !aabb_in_frustum(
                &mats.view_proj,
                gx as f32,
                gy as f32,
                gx as f32 + 1.0,
                gy as f32 + 1.0,
                0.5,
            ) {
                continue;
            }
            let hash = (gx as u32).wrapping_mul(73_856_093) ^ (gy as u32).wrapping_mul(19_349_663);
            let yaw = ((hash & 7) as f32) * (TAU / 8.0);
            let richness = self.world.vein_remaining(gx, gy) as f32
                / self.world.initial_vein_amount(gx, gy).max(1) as f32;
            let sc = (0.94 + (((hash >> 3) & 7) as f32 / 7.0) * 0.13)
                * (0.60 + 0.40 * richness.min(1.0));
            let free_vein = self.world.entity_at(gx, gy).is_none();
            let boost = if miner_tool_active && free_vein {
                vein_pulse
            } else {
                1.0
            };
            let (vein_mesh, tr, tg, tb) = match rk {
                ItemType::CopperOre => {
                    (MeshId::CopperVein, 0.96 * boost, 1.06 * boost, 1.02 * boost)
                }
                ItemType::Coal => (MeshId::CoalVein, 1.02 * boost, 1.05 * boost, 1.12 * boost),
                ItemType::Ore => (MeshId::OreVein, 1.04 * boost, 1.00 * boost, 0.96 * boost),
                _ => (MeshId::OreVein, 1.08 * boost, 0.94 * boost, 0.84 * boost),
            };
            push_inst(
                &mut self.mesh_buckets_buf,
                vein_mesh,
                gx as f32 + 0.5,
                gy as f32 + 0.5,
                0.0,
                yaw,
                sc,
                sc,
                sc,
                0.0,
                tr,
                tg,
                tb,
                0.0,
            );
        }
    }
}
