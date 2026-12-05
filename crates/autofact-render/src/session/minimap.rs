//! Session: minimap responsibility.
use super::*;

impl Session {
    /// Origen mundial `(x0, y0)` del Radar Planetario centrado en el foco actual de cámara (alineado a `2` celdas).
    #[inline]
    pub fn minimap_origin(&self) -> (i32, i32) {
        let cell_f = CELL as f32;
        let (fx, fy) = self.cam.focus_world_px();
        let focus_cx = (fx / cell_f).round() as i32;
        let focus_cy = (fy / cell_f).round() as i32;
        let half_w = (MINIMAP_W as i32 * MINIMAP_CELL_STEP) / 2;
        let half_h = (MINIMAP_H as i32 * MINIMAP_CELL_STEP) / 2;
        let x0 = (focus_cx - half_w).div_euclid(MINIMAP_CELL_STEP) * MINIMAP_CELL_STEP;
        let y0 = (focus_cy - half_h).div_euclid(MINIMAP_CELL_STEP) * MINIMAP_CELL_STEP;
        (x0, y0)
    }

    /// Empaqueta la rejilla exploratoria `64×44` (`128×88` celdas planetarias) sin asignaciones dinámicas.
    pub fn pack_minimap(&self, out: &mut [u8]) {
        #[cfg(all(test, not(target_arch = "wasm32")))]
        if desktop_ui::hud_ab_tests::use_reference() {
            return self.pack_minimap_reference(out);
        }
        let total = MINIMAP_W * MINIMAP_H;
        if out.len() < total {
            return;
        }
        let (x0, y0) = self.minimap_origin();

        // Ephemeral per-call lookup, never cached across frames/world edits.
        // ChunkData::prop_at linearly scans props; the radar used to repeat that
        // scan for each sampled cell. Preserve FIRST matching prop semantics,
        // including ignored kinds and cleared coordinates.
        const RW: usize = MINIMAP_W * MINIMAP_CELL_STEP as usize;
        const RH: usize = MINIMAP_H * MINIMAP_CELL_STEP as usize;
        let mut props = [0u8; RW * RH];
        let first = ChunkCoord::from_cell(x0, y0);
        let last = ChunkCoord::from_cell(x0 + RW as i32 - 1, y0 + RH as i32 - 1);
        for cy in first.cy..=last.cy {
            for cx in first.cx..=last.cx {
                let coord = ChunkCoord::new(cx, cy);
                if !self.world.is_chunk_explored(coord) {
                    continue;
                }
                if let Some(chunk) = self.world.chunks.get(&coord) {
                    let (ox, oy) = coord.origin_cell();
                    for p in &chunk.props {
                        if p.lx as i32 >= CHUNK_SIZE
                            || p.ly as i32 >= CHUNK_SIZE
                            || chunk.cleared_props.contains(&(p.lx, p.ly))
                        {
                            continue;
                        }
                        let x = ox + p.lx as i32 - x0;
                        let y = oy + p.ly as i32 - y0;
                        if x < 0 || y < 0 || x >= RW as i32 || y >= RH as i32 {
                            continue;
                        }
                        let code = &mut props[y as usize * RW + x as usize];
                        if *code == 0 {
                            *code = match p.kind {
                                PropKind::OrbitalWreck => 2,
                                PropKind::MineralBoulder => 3,
                                PropKind::XenoTree => 4,
                                PropKind::BioShrub | PropKind::RockOutcrop => 1,
                            };
                        }
                    }
                }
            }
        }

        #[inline]
        fn cell_radar_code(world: &World, gx: i32, gy: i32, prop: u8) -> (u8, u8) {
            // Devuelve `(codigo, prioridad)` para que una máquina o veta nunca quede oculta en muestreo 2×2!
            if (-4..=-1).contains(&gx) && (8..=11).contains(&gy) {
                return (20, 100); // Baliza Orbital EV-07
            }
            if world.procedural_planet && !world.is_chunk_explored(ChunkCoord::from_cell(gx, gy)) {
                return (0, 0); // Niebla no explorada
            }
            if let Some(id) = world.entity_at(gx, gy) {
                if let Some(b) = world.belts.get(id) {
                    let c = match b.item {
                        None => 3,
                        Some(ItemType::Ore) | Some(ItemType::CopperOre) | Some(ItemType::Coal) => 4,
                        _ => 4,
                    };
                    return (c, 45);
                } else if world.undergrounds.get(id).is_some() {
                    return (13, 55);
                } else if world.inserters.get(id).is_some() {
                    return (14, 50);
                } else if let Some(m) = world.miners.get(id) {
                    let has_vein = !world.require_veins || world.resource_at(gx, gy).is_some();
                    let jammed = m.timer >= m.interval * 0.99;
                    return (if has_vein && !jammed { 6 } else { 7 }, 80);
                } else if let Some(sm) = world.smelters.get(id) {
                    let working = sm.timer > 0.001 && sm.output_plates < 6;
                    return (if working { 8 } else { 9 }, 85);
                } else if world.assemblers.get(id).is_some() {
                    return (16, 85);
                } else if world.labs.get(id).is_some() {
                    return (12, 90);
                } else if world.power_poles.get(id).is_some() {
                    return (21, 70);
                } else if world.depots.get(id).is_some() {
                    return (26, 95);
                } else if world.coal_generators.get(id).is_some() {
                    return (22, 92);
                } else if world.splitters.get(id).is_some() {
                    return (10, 75);
                } else if world.silos.get(id).is_some() {
                    return (11, 88);
                }
            }
            if let Some(v) = world.resource_at(gx, gy) {
                let c = match v {
                    ItemType::CopperOre => 15,
                    ItemType::Coal => 19,
                    _ => 5,
                };
                return (c, 65);
            }
            if prop > 1 && !world.is_occupied(gx, gy) && !world.has_slab(gx, gy) {
                match prop {
                    2 => return (23, 84),
                    3 => return (25, 42),
                    4 => return (24, 24),
                    _ => unreachable!(),
                }
            }
            if world.has_slab(gx, gy) {
                return (2, 20);
            }
            let bc = match world.biome_at(gx, gy) {
                BiomeKind::BasaltSteppe => 1,
                BiomeKind::OchreBadlands => 17,
                BiomeKind::CarbonBasin => 18,
            };
            (bc, 10)
        }

        for my in 0..MINIMAP_H {
            let base_gy = y0 + (my as i32) * MINIMAP_CELL_STEP;
            for mx in 0..MINIMAP_W {
                let base_gx = x0 + (mx as i32) * MINIMAP_CELL_STEP;
                let mut best_code = 0u8;
                let mut best_prio = 0u8;
                for sy in 0..MINIMAP_CELL_STEP {
                    for sx in 0..MINIMAP_CELL_STEP {
                        let (code, prio) = cell_radar_code(
                            &self.world,
                            base_gx + sx,
                            base_gy + sy,
                            props[(my * MINIMAP_CELL_STEP as usize + sy as usize) * RW
                                + mx * MINIMAP_CELL_STEP as usize
                                + sx as usize],
                        );
                        if prio >= best_prio {
                            best_prio = prio;
                            best_code = code;
                        }
                    }
                }
                out[my * MINIMAP_W + mx] = best_code;
            }
        }
        for (_, tr) in self.world.trucks.iter() {
            let mx = (tr.x.floor() as i32 - x0).div_euclid(MINIMAP_CELL_STEP);
            let my = (tr.y.floor() as i32 - y0).div_euclid(MINIMAP_CELL_STEP);
            if mx >= 0 && my >= 0 && mx < MINIMAP_W as i32 && my < MINIMAP_H as i32 {
                out[my as usize * MINIMAP_W + mx as usize] = 27;
            }
        }
    }
}
