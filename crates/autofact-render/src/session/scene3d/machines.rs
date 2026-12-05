//! Scene assembly phase: machines.
use super::*;

impl Session {
    pub(super) fn pack_scene_machines(
        &mut self,
        mats: &Camera3dMatrices,
        night_f: f32,
        lights: &mut SceneLights,
    ) {
        for (id, d) in self.world.depots.iter() {
            if let Some(p) = self.world.positions.get(id) {
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::DepotBase,
                    p.x as f32 + 1.0,
                    p.y as f32 + 1.0,
                    0.0,
                    d.dir.quarter_turns_from_east() as f32 * FRAC_PI_2,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.2,
                );
            }
        }
        for (_, tr) in self.world.trucks.iter() {
            push_inst(
                &mut self.mesh_buckets_buf,
                MeshId::TruckChassis,
                tr.x,
                tr.y,
                0.0,
                tr.yaw,
                1.0,
                1.0,
                1.0,
                0.0,
                1.0,
                1.0,
                1.0,
                0.6,
            );
            if let Some(it) = tr.primary_cargo_item() {
                let mesh = match it {
                    ItemType::Ore => MeshId::ItemOre,
                    ItemType::Plate => MeshId::ItemIngot,
                    ItemType::CopperOre => MeshId::ItemCopperOre,
                    ItemType::CopperPlate => MeshId::ItemCopperPlate,
                    ItemType::CopperWire => MeshId::ItemWire,
                    ItemType::IronGear => MeshId::ItemGear,
                    ItemType::Circuit => MeshId::ItemCircuit,
                    ItemType::Coal => MeshId::ItemCoal,
                    ItemType::Wood => MeshId::ItemWood,
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    mesh,
                    tr.x - 0.25 * tr.yaw.cos(),
                    tr.y - 0.25 * tr.yaw.sin(),
                    0.46,
                    tr.yaw,
                    1.1,
                    1.1,
                    1.1,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
            }
            for lx in [-0.50, -0.10, 0.48] {
                for ly in [-0.475, 0.475] {
                    let x = tr.x + lx * tr.yaw.cos() - ly * tr.yaw.sin();
                    let y = tr.y + lx * tr.yaw.sin() + ly * tr.yaw.cos();
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::MinerGear,
                        x,
                        y,
                        0.19,
                        tr.yaw,
                        0.60,
                        0.50,
                        0.60,
                        tr.wheel_spin,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            }
            if night_f > 0.05 {
                lights.add(
                    tr.x + tr.yaw.cos(),
                    tr.y + tr.yaw.sin(),
                    0.5,
                    3.0,
                    1.0,
                    0.92,
                    0.65,
                    1.4 * night_f,
                );
            }
            let selected_route = self
                .selected_cell
                .and_then(|(x, y)| self.world.depot_at(x, y))
                .map_or(false, |id| id == tr.home_depot || id == tr.target_depot);
            if self.flow_overlay || selected_route {
                for (i, &(x, y)) in tr.waypoints.iter().enumerate().skip(tr.wp_index).step_by(3) {
                    let yaw = tr
                        .waypoints
                        .get(i + 1)
                        .map(|&(nx, ny)| (ny - y).atan2(nx - x))
                        .unwrap_or(tr.yaw);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        x,
                        y,
                        0.05,
                        yaw,
                        0.55,
                        0.55,
                        1.0,
                        0.0,
                        0.25,
                        0.85,
                        1.0,
                        -0.8,
                    );
                }
            }
        }

        // 3) Cintas mecánicas 3D (bastidor C + rodillos giratorios + tablillas 3D articuladas móviles)
        //    + Máquinas industriales con sub-piezas mecánicas animadas
        let slat_phase = (self.sim_time * 1.60).rem_euclid(1.0);
        let roller_spin = self.sim_time * 7.2;
        let alert_pulse = 0.5 + 0.5 * (self.sim_time * 7.5).sin();

        // Comprueba si una cinta en `pos` orientada hacia `dir` descarga en un receptor válido
        let belt_has_receiver = |pos: Position, dir: Dir| -> bool {
            let (dx, dy) = dir.delta();
            let (tx, ty) = (pos.x + dx, pos.y + dy);
            if self.world.silo_at(tx, ty).is_some() || self.world.depot_at(tx, ty).is_some() {
                return true;
            }
            if let Some(bid) = self.world.belt_at(tx, ty) {
                if let Some(nb) = self.world.belts.get(bid) {
                    return nb.dir != dir.opposite();
                }
            }
            if let Some(uid) = self.world.underground_at(tx, ty) {
                if let Some(ug) = self.world.undergrounds.get(uid) {
                    return !ug.is_exit && ug.dir == dir;
                }
            }
            if let Some(smid) = self.world.smelter_at(tx, ty) {
                if let Some(sm) = self.world.smelters.get(smid) {
                    return dir != sm.dir.opposite();
                }
            }
            if let Some(aid) = self.world.assembler_at(tx, ty) {
                if let Some(asm) = self.world.assemblers.get(aid) {
                    return dir == asm.dir;
                }
            }
            if let Some(spid) = self.world.splitter_at(tx, ty) {
                if let Some(sp) = self.world.splitters.get(spid) {
                    return dir == sp.dir;
                }
            }
            false
        };

        for (pos, id) in self.world.spatial_entries() {
            if !aabb_in_frustum(
                &mats.view_proj,
                pos.x as f32,
                pos.y as f32,
                (pos.x + 4) as f32,
                (pos.y + 4) as f32,
                3.2,
            ) {
                continue;
            }
            let s = self.vfx.building_scale(pos.x, pos.y);
            let inst_hash = ((pos.x as u32).wrapping_mul(2_654_435_761)
                ^ (pos.y as u32).wrapping_mul(2_246_822_519))
                & 15;
            let patina = 0.93 + (inst_hash as f32 / 15.0) * 0.14;

            if let Some(b) = self.world.belts.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = b.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };

                let is_jammed = b.item.is_some() && b.progress >= 0.94;
                let (b_tr, b_tg, b_tb) = if self.flow_overlay && is_jammed {
                    (1.35, 0.68, 0.64)
                } else {
                    (1.0, 1.0, 1.0)
                };

                let (shape, _) = infer_belt_shape(&self.world, pos, b.dir);
                let feed_mask = draw::belt_side_feed_mask(&self.world, pos, b.dir);
                match shape {
                    BeltShape::Straight => {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::BeltStraightFrame,
                            cx,
                            cy,
                            0.0,
                            yaw,
                            s,
                            s,
                            s,
                            0.0,
                            b_tr,
                            b_tg,
                            b_tb,
                            8.0 + feed_mask as f32,
                        );
                        for &rx in &[-0.32f32, 0.0f32, 0.32f32] {
                            let (wx_r, wy_r) = rot_local(rx, 0.0);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltRoller,
                                wx_r,
                                wy_r,
                                0.135 * s,
                                yaw,
                                s,
                                s,
                                s,
                                if is_jammed {
                                    rx * 2.4
                                } else {
                                    roller_spin + rx * 2.4
                                },
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                        let eff_phase = if is_jammed { 0.0 } else { slat_phase };
                        for k in 0..7 {
                            let u = -0.5 + (k as f32 + eff_phase) / 7.0;
                            let (wx_s, wy_s) = rot_local(u, 0.0);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltSlat,
                                wx_s,
                                wy_s,
                                0.172 * s,
                                yaw,
                                s,
                                s,
                                s,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                    }
                    BeltShape::CornerFromNorth | BeltShape::CornerFromSouth => {
                        let from_north = matches!(shape, BeltShape::CornerFromNorth);
                        let frame_id = if from_north {
                            MeshId::BeltCurveCCWFrame
                        } else {
                            MeshId::BeltCurveCWFrame
                        };
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            frame_id,
                            cx,
                            cy,
                            0.0,
                            yaw,
                            s,
                            s,
                            s,
                            0.0,
                            b_tr,
                            b_tg,
                            b_tb,
                            0.0,
                        );
                        // Rodillos radiales giratorios también bajo las curvas de 90°
                        for &deg in &[0.36f32, 0.785f32, 1.21f32] {
                            let rx = 0.5 - 0.5 * deg.cos();
                            let (ry, ryaw) = if from_north {
                                (-0.5 + 0.5 * deg.sin(), FRAC_PI_2 - deg)
                            } else {
                                (0.5 - 0.5 * deg.sin(), -(FRAC_PI_2 - deg))
                            };
                            let (wx_r, wy_r) = rot_local(rx, ry);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltRoller,
                                wx_r,
                                wy_r,
                                0.135 * s,
                                yaw + ryaw,
                                0.88 * s,
                                0.92 * s,
                                s,
                                if is_jammed {
                                    deg * 2.1
                                } else {
                                    roller_spin + deg * 2.1
                                },
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                        let eff_phase = if is_jammed { 0.0 } else { slat_phase };
                        for k in 0..6 {
                            let theta = ((k as f32 + eff_phase) / 6.0) * FRAC_PI_2;
                            let lx = 0.5 - 0.5 * theta.cos();
                            let (ly, local_yaw) = if from_north {
                                (-0.5 + 0.5 * theta.sin(), FRAC_PI_2 - theta)
                            } else {
                                (0.5 - 0.5 * theta.sin(), -(FRAC_PI_2 - theta))
                            };
                            let (wx_s, wy_s) = rot_local(lx, ly);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::BeltSlat,
                                wx_s,
                                wy_s,
                                0.172 * s,
                                yaw + local_yaw,
                                0.72 * s,
                                0.94 * s,
                                s,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                            );
                        }
                    }
                }

                // Tope mecánico físico 3D al final de cintas sin salida conectada (evita que parezca derrame!)
                if !belt_has_receiver(pos, b.dir) {
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::BeltEndStop,
                        cx,
                        cy,
                        0.0,
                        yaw,
                        s,
                        s,
                        s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }

                // Overlay `Alt` de salud de flujo sobre cada cinta (Verde = fluido, Rojo = atasco, Azul = vacía)
                if self.flow_overlay {
                    let (fr, fg, fb, fglow) = if is_jammed {
                        (1.00, 0.20, 0.16, -0.92)
                    } else if b.item.is_some() {
                        (0.22, 0.98, 0.54, -0.82)
                    } else {
                        (0.46, 0.74, 0.96, -0.45)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        cx,
                        cy,
                        0.165 * s,
                        yaw,
                        0.66 * s,
                        0.66 * s,
                        s,
                        0.0,
                        fr,
                        fg,
                        fb,
                        fglow,
                    );
                }

                // Delayed belt cargo + observed machine emission. Portal clipping
                // uses existing instance fields; no extra buffer format or pass.
                for visual in [
                    self.belt_motion
                        .visual(&self.world, id, pos, self.acc / TICK_DT, self.paused),
                    self.belt_motion.arrival_visual(
                        &self.world,
                        id,
                        pos,
                        self.acc / TICK_DT,
                        self.paused,
                    ),
                ]
                .into_iter()
                .flatten()
                {
                    let in_yaw =
                        visual.entry.opposite().quarter_turns_from_east() as f32 * FRAC_PI_2;
                    let item_yaw = lerp_angle(in_yaw, yaw, visual.progress.clamp(0., 1.));
                    let (plane, code) = visual
                        .clip
                        .map(|g| (g.distance, g.instance_code()))
                        .unwrap_or((0., 0.));
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        item_mesh_id(visual.item),
                        visual.x,
                        visual.y,
                        0.190 * s,
                        item_yaw,
                        0.92 * s,
                        0.92 * s,
                        0.92 * s,
                        plane,
                        1.,
                        1.,
                        1.,
                        code,
                    );
                }
                continue;
            }

            if let Some(m) = self.world.miners.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = m.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let miner_running = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_id = (pos.x * 7 + pos.y * 13) as f32;
                let drill_spin = motion * 9.5 + phase_id;
                let ram_z = 0.035 + 0.045 * (motion * 8.0 + phase_id).sin().abs();
                let gear_spin = motion * 4.5 + phase_id;

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerBase,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    if miner_running { 0.85 } else { 0.08 },
                );
                let (ax, ay) = rot_local(-0.04, 0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerAuger,
                    ax,
                    ay,
                    0.0,
                    yaw + drill_spin,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerRam,
                    ax,
                    ay,
                    ram_z * s,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                let (gx_w, gy_w) = rot_local(-0.04, 0.36);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::MinerGear,
                    gx_w,
                    gy_w,
                    0.62 * s,
                    yaw,
                    s,
                    s,
                    s,
                    gear_spin,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre el techo del Minero (Verde = extrayendo, Rojo = bloqueado o sin veta)
                let (bx_m, by_m) = rot_local(-0.18, -0.22);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_m,
                    by_m,
                    0.78 * s,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if miner_running {
                    let (lx, ly) = rot_local(0.42, 0.18);
                    lights.add(lx, ly, 0.72, 2.2, 1.0, 0.76, 0.42, 0.55);
                }
            } else if let Some(sm) = self.world.smelters.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = sm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * s,
                        cy + (lx * sy_a + ly * cy_a) * s,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let active = smelter_visual_active(&self.world, id);
                let is_copper = sm.current_output_item() == ItemType::CopperPlate;
                let pulse = 0.88 + 0.12 * (self.sim_time * 5.2 + pos.x as f32).sin();

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterHall,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina * 0.99,
                    2.0 - patina,
                    if active { 0.95 * pulse } else { 0.0 },
                );
                let (cr_r, cr_g, cr_b, cr_glow) = if active {
                    if is_copper {
                        (1.06, 0.72, 0.52, 1.42 * pulse)
                    } else {
                        (1.0, 0.94, 0.80, 1.35 * pulse)
                    }
                } else {
                    // Apagado visual: sin combustible de entrada / energía / permiso de funcionamiento.
                    (0.20, 0.12, 0.09, 0.0)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterCrucible,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    cr_r,
                    cr_g,
                    cr_b,
                    cr_glow,
                );
                // r7: full-size rotor above cargo height and outside the catwalk.
                let (fx, fy) = rot_local(0.15, 0.96);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SmelterFan,
                    fx,
                    fy,
                    0.78 * s,
                    yaw,
                    s,
                    s,
                    s,
                    motion * 10.0 + pos.y as f32,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre la cumbrera de la Fundición 2×2:
                // Verde = fundiendo Fe, Turquesa-Cobre = fundiendo Cu, Ámbar = esperando mineral, Rojo pulsante = salida saturada!
                let (bx_s, by_s) = rot_local(0.02, 0.0);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_s,
                    by_s,
                    1.38 * s,
                    0.0,
                    1.25 * s,
                    1.25 * s,
                    1.25 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                let (flx, fly) = rot_local(0.38, 0.0);
                if active {
                    let (lr, lg, lb) = if is_copper {
                        (1.0, 0.46, 0.24)
                    } else {
                        (1.0, 0.54, 0.18)
                    };
                    lights.add(flx, fly, 0.88, 4.4, lr, lg, lb, 1.40 * pulse);
                }
            } else if let Some(asm) = self.world.assemblers.get(id) {
                let fp = asm.footprint();
                let fp_sc = (fp.w as f32 / 2.0) * s;
                let cx = pos.x as f32 + fp.w as f32 * 0.5;
                let cy = pos.y as f32 + fp.h as f32 * 0.5;
                let yaw = asm.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot_local = |lx: f32, ly: f32| -> (f32, f32) {
                    (
                        cx + (lx * cy_a - ly * sy_a) * fp_sc,
                        cy + (lx * sy_a + ly * cy_a) * fp_sc,
                    )
                };
                let state = factory_motion::machine_state(&self.world, id);
                let asm_working = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_seed = (pos.x * 11 + pos.y * 19) as f32 * 0.41;
                let arc_pulse = 0.78 + 0.22 * (self.sim_time * 18.0 + phase_seed).sin();

                push_inst(
                    &mut self.mesh_buckets_buf,
                    match fp.w {
                        3 => MeshId::AssemblerBodyMk2,
                        4 => MeshId::AssemblerBodyMk3,
                        _ => MeshId::AssemblerBody,
                    },
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    if asm_working { 1.10 * arc_pulse } else { 0.0 },
                );

                // Pórtico X-Y con cabezal de soldadura CNC animado sobre trayectoria Lissajous cuando ensambla!
                let t_cnc = motion * 5.6 + phase_seed;
                let (wx_l, wy_l, wz_l, w_glow) = (
                    (t_cnc * 1.3).sin() * 0.24,
                    (t_cnc * 2.1).cos() * 0.22,
                    -0.025 * (t_cnc * 6.0).sin().abs(),
                    if asm_working { 1.45 * arc_pulse } else { 0.0 },
                );
                let (wx_w, wy_w) = rot_local(wx_l, wy_l);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::AssemblerWelder,
                    wx_w,
                    wy_w,
                    wz_l * fp_sc,
                    yaw,
                    fp_sc,
                    fp_sc,
                    fp_sc,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    w_glow,
                );

                // Holograma/muestra física 3D de la receta activa sobre la mesa CNC!
                let out_item = asm.recipe.def().output.0;
                let (rx_w, ry_w) = rot_local(0.06, 0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    item_mesh_id(out_item),
                    rx_w,
                    ry_w,
                    0.50 * fp_sc,
                    yaw + motion * 1.4,
                    1.15 * fp_sc,
                    1.15 * fp_sc,
                    1.15 * fp_sc,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );

                // Semáforo LED 3D sobre el pórtico superior de la Ensambladora
                let (bx_a, by_a) = rot_local(-0.42, 0.0);
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx_a,
                    by_a,
                    1.18 * fp_sc,
                    0.0,
                    1.10 * fp_sc,
                    1.10 * fp_sc,
                    1.10 * fp_sc,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                if asm_working {
                    lights.add(
                        wx_w,
                        wy_w,
                        0.76 * fp_sc,
                        3.5,
                        0.26,
                        0.88,
                        1.00,
                        1.15 * arc_pulse,
                    );
                }
            } else if let Some(sp) = self.world.splitters.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let yaw = sp.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let gx_w = cx + (-0.12 * cy_a) * s;
                let gy_w = cy + (-0.12 * sy_a) * s;
                let gate_off = if (sp.rr_index & 1) == 0 { -0.28 } else { 0.38 };

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SplitterFrame,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SplitterGate,
                    gx_w,
                    gy_w,
                    0.0,
                    yaw + gate_off,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                // Semáforo LED 3D sobre el puente del Splitter (Rojo si el buffer interno está retenido)
                let (sr, sg, sb, sglow) = if sp.buffer.is_some() {
                    (1.00, 0.62, 0.16, 0.65 + 0.55 * alert_pulse)
                } else {
                    (0.18, 0.96, 0.42, 0.82)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    gx_w,
                    gy_w,
                    0.62 * s,
                    0.0,
                    0.78 * s,
                    0.78 * s,
                    0.78 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                // Distintivo 3D de filtro inteligente sobre la rama izquierda (`dir.ccw()`)
                if let Some(flt) = sp.filter_left {
                    let lx_w = cx + (0.14 * cy_a + 0.31 * sy_a) * s;
                    let ly_w = cy + (0.14 * sy_a - 0.31 * cy_a) * s;
                    let (fr, fg, fb) = item_filter_tint(flt);
                    let badge_mesh = item_mesh_id(flt);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        lx_w,
                        ly_w,
                        0.50 * s,
                        0.0,
                        0.72 * s,
                        0.72 * s,
                        0.62 * s,
                        0.0,
                        fr,
                        fg,
                        fb,
                        1.05,
                    );
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        badge_mesh,
                        lx_w,
                        ly_w,
                        0.62 * s,
                        yaw,
                        0.48 * s,
                        0.48 * s,
                        0.48 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(ug) = self.world.undergrounds.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let base_yaw = ug.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                // Entrada mira hacia `base_yaw` (rampa abierta en `-dir`, capota en `+dir`);
                // Salida rota 180° para que la rampa abierta emerja en `+dir`!
                let hood_yaw = if ug.is_exit {
                    base_yaw + std::f32::consts::PI
                } else {
                    base_yaw
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::UndergroundHood,
                    cx,
                    cy,
                    0.0,
                    hood_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );

                // Baliza superior sobre el dintel: Verde = túnel emparejado, Ámbar = sin pareja
                let paired = if ug.is_exit {
                    self.world.find_underground_entrance(pos, ug.dir).is_some()
                } else {
                    self.world.find_underground_exit(pos, ug.dir).is_some()
                };
                let (h_sy, h_cy) = hood_yaw.sin_cos();
                let bx = cx + (-0.04 * h_cy) * s;
                let by = cy + (-0.04 * h_sy) * s;
                let (sr, sg, sb, sglow) = if paired {
                    if ug.is_exit {
                        (0.24, 0.98, 0.62, 0.92)
                    } else {
                        (0.32, 0.88, 1.00, 0.88)
                    }
                } else {
                    (1.00, 0.68, 0.16, 0.55 + 0.55 * alert_pulse)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    bx,
                    by,
                    0.66 * s,
                    0.0,
                    0.76 * s,
                    0.76 * s,
                    0.76 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                // Ítem 3D sumergiéndose en la Entrada o emergiendo en la Salida!
                if let Some(ik) = ug.item {
                    let (f_sy, f_cy) = base_yaw.sin_cos();
                    let p = ug.progress.clamp(0.0, 1.0);
                    let (along, iz) = if ug.is_exit {
                        // Emerge desde la garganta (`0.02`) hacia el borde delantero (`+0.48`) subiendo de `0.07` a `0.19`
                        (0.02 + p * 0.46, 0.07 + p * 0.12)
                    } else {
                        // Entra por `-0.48` a nivel cinta (`0.19`) y se hunde hacia `0.02` (`0.07`)
                        (-0.48 + p * 0.50, 0.19 - p * 0.12)
                    };
                    let ix = cx + along * f_cy * s;
                    let iy = cy + along * f_sy * s;
                    let mesh_id = item_mesh_id(ik);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        mesh_id,
                        ix,
                        iy,
                        iz * s,
                        base_yaw,
                        0.88 * s,
                        0.88 * s,
                        0.88 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(ins) = self.world.inserters.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let base_yaw = ins.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                // Curva cinemática S-curve: `swing = 0` apunta a `-dir` (`base_yaw + PI`), `swing = 1` apunta a `+dir` (`base_yaw`)
                let sw = ins.swing.clamp(0.0, 1.0);
                let smooth_sw = sw * sw * (3.0 - 2.0 * sw);
                let arm_yaw = base_yaw + std::f32::consts::PI * (1.0 - smooth_sw);
                let lift_z = (sw * std::f32::consts::PI).sin() * 0.065;

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::InserterBase,
                    cx,
                    cy,
                    0.0,
                    base_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                let (arm_r, arm_g, arm_b) = match ins.filter {
                    None => (1.0, 1.0, 1.0),
                    Some(ik) => {
                        let (fr, fg, fb) = item_filter_tint(ik);
                        (0.75 + fr * 0.35, 0.75 + fg * 0.35, 0.75 + fb * 0.35)
                    }
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::InserterArm,
                    cx,
                    cy,
                    lift_z * s,
                    arm_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    arm_r,
                    arm_g,
                    arm_b,
                    0.0,
                );

                // Insignia luminosa de filtro sobre la torreta giratoria del Brazo Insertador
                let (sr, sg, sb, sglow) = match ins.filter {
                    None => {
                        if ins.held.is_some() {
                            (0.22, 0.96, 0.48, 0.88)
                        } else {
                            (0.95, 0.76, 0.24, 0.58)
                        }
                    }
                    Some(ik) => {
                        let (fr, fg, fb) = item_filter_tint(ik);
                        (fr, fg, fb, 1.05)
                    }
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    (0.41 + lift_z) * s,
                    0.0,
                    0.68 * s,
                    0.68 * s,
                    0.62 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                // Ítem 3D real sujetado entre las mordazas de la pinza robótica durante el giro de 180°!
                if let Some(ik) = ins.held {
                    let (a_sy, a_cy) = arm_yaw.sin_cos();
                    let ix = cx + a_cy * 0.77 * s;
                    let iy = cy + a_sy * 0.77 * s;
                    let mesh_id = item_mesh_id(ik);
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        mesh_id,
                        ix,
                        iy,
                        (0.215 + lift_z) * s,
                        arm_yaw + FRAC_PI_2,
                        0.82 * s,
                        0.82 * s,
                        0.82 * s,
                        0.0,
                        1.0,
                        1.0,
                        1.0,
                        0.0,
                    );
                }
            } else if let Some(silo) = self.world.silos.get(id) {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                let pulse_boost = self
                    .vfx
                    .silo_pulses
                    .get(&(pos.x, pos.y))
                    .map(|&t| (1.0 - t).clamp(0.0, 1.0))
                    .unwrap_or(0.0);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SiloBase,
                    cx,
                    cy,
                    0.0,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.55 + pulse_boost * 1.1,
                );
                // Medidor individual real de inventario (`0..4` segmentos luminosos en la mirilla frontal!)
                let total_stored = silo.total();
                let lit_bars = if total_stored == 0 {
                    0
                } else if total_stored < 10 {
                    1
                } else if total_stored < 25 {
                    2
                } else if total_stored < 50 {
                    3
                } else {
                    4
                };
                for b_idx in 0..lit_bars {
                    let bz = (0.29 + b_idx as f32 * 0.13) * s;
                    let (br, bg, bb) = if b_idx == 3 {
                        (1.00, 0.78, 0.22)
                    } else {
                        (0.20, 0.96, 0.48)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        cx,
                        cy + 0.365 * s,
                        bz,
                        0.0,
                        0.72 * s,
                        0.32 * s,
                        0.56 * s,
                        0.0,
                        br,
                        bg,
                        bb,
                        0.92 + pulse_boost * 0.85,
                    );
                }

                let dish_spd = 0.28 + (inst_hash as f32) * 0.022;
                let dish_yaw = (self.sim_time * dish_spd + (pos.x * 5 + pos.y * 11) as f32) % TAU;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::SiloDish,
                    cx,
                    cy,
                    1.25 * s,
                    dish_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                if total_stored > 0 || pulse_boost > 0.01 {
                    lights.add(
                        cx,
                        cy + 0.45,
                        0.75,
                        2.6 + pulse_boost * 1.8,
                        0.45,
                        0.92,
                        0.68,
                        0.42 + pulse_boost * 0.95,
                    );
                }
            } else if let Some(lab) = self.world.labs.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = lab.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let state = factory_motion::machine_state(&self.world, id);
                let lab_working = state == factory_motion::MachineState::Ready;
                let motion = self.machine_motion.get(&id).copied().unwrap_or(0.0);
                let phase_seed = (pos.x * 13 + pos.y * 23) as f32 * 0.37;
                let core_pulse = 0.78 + 0.22 * (self.sim_time * 9.5 + phase_seed).sin();
                let core_yaw = (motion * 3.4 + phase_seed) % TAU;
                let body_glow = if lab_working {
                    1.05 * core_pulse
                } else if self.world.entity_can_operate(id) && lab.modules > 0 {
                    0.42
                } else {
                    0.18
                };
                let core_glow = if lab_working {
                    1.65 * core_pulse
                } else if self.world.entity_can_operate(id) && lab.modules > 0 {
                    0.62
                } else {
                    0.22
                };

                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::LabBody,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    body_glow,
                );
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::LabCore,
                    cx,
                    cy,
                    0.0,
                    core_yaw,
                    s,
                    s,
                    s,
                    0.0,
                    1.0,
                    1.0,
                    1.0,
                    core_glow,
                );

                // Semáforo LED en la corona superior del Laboratorio Modular 2×2
                let (sr, sg, sb, sglow) =
                    factory_motion::status_light(state, self.paused, alert_pulse);
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.48 * s,
                    0.0,
                    0.92 * s,
                    0.92 * s,
                    0.92 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );

                if self.world.entity_can_operate(id) && (lab_working || lab.modules > 0) {
                    let li = if lab_working { 1.38 * core_pulse } else { 0.46 };
                    lights.add(cx, cy, 1.04, 4.0, 0.22, 0.92, 1.00, li);
                }
            } else if self.world.power_poles.get(id).is_some() {
                let cx = pos.x as f32 + 0.5;
                let cy = pos.y as f32 + 0.5;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::PowerPole,
                    cx,
                    cy,
                    0.0,
                    0.0,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    0.0,
                );
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let trip_blink = 0.35 + 0.65 * ((self.sim_time * 9.0).sin() * 0.5 + 0.5);
                let (sr, sg, sb, sglow) = match net {
                    Some(n) if n.tripped => (1.00, 0.16, 0.22, 1.55 * trip_blink),
                    Some(n) if n.capacity_mw > 0.01 && n.demand_mw > n.capacity_mw * 0.80 => {
                        (1.00, 0.72, 0.18, 0.95)
                    }
                    Some(n) if n.capacity_mw > 0.01 => (0.20, 0.94, 1.00, 0.88),
                    _ => (0.95, 0.64, 0.20, 0.55),
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.69 * s,
                    0.0,
                    0.56 * s,
                    0.56 * s,
                    0.56 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if net.map(|n| n.tripped).unwrap_or(false) {
                    lights.add(cx, cy, 1.65, 3.0, 1.0, 0.18, 0.22, 0.85 * trip_blink);
                }
            } else if let Some(cg) = self.world.coal_generators.get(id) {
                let cx = pos.x as f32 + 1.0;
                let cy = pos.y as f32 + 1.0;
                let yaw = cg.dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let net = self.world.power_network_info_at_cell(pos.x, pos.y);
                let tripped = net.map(|n| n.tripped).unwrap_or(false);
                let burning =
                    cg.has_fuel() && !tripped && !self.world.disabled_entities.contains(&id);
                let phase_seed = (pos.x * 17 + pos.y * 29) as f32 * 0.31;
                let fire_pulse = 0.76 + 0.24 * (self.sim_time * 11.0 + phase_seed).sin();
                let body_glow = if burning { 1.32 * fire_pulse } else { 0.0 };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::CoalGenBody,
                    cx,
                    cy,
                    0.0,
                    yaw,
                    s,
                    s,
                    s,
                    0.0,
                    patina,
                    patina,
                    2.0 - patina,
                    body_glow,
                );
                // Rueda volante lateral giratoria (`local (0.18, 0.81, 0.50)` rotado por `yaw`)
                let rx_w = cx + (0.18 * cy_a - 0.81 * sy_a) * s;
                let ry_w = cy + (0.18 * sy_a + 0.81 * cy_a) * s;
                let rotor_spin = if burning {
                    (self.sim_time * 9.4 + phase_seed) % TAU
                } else {
                    phase_seed
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::CoalGenRotor,
                    rx_w,
                    ry_w,
                    0.50 * s,
                    yaw,
                    s,
                    s,
                    s,
                    rotor_spin,
                    1.0,
                    1.0,
                    1.0,
                    0.0,
                );
                let trip_blink = 0.35 + 0.65 * ((self.sim_time * 9.0).sin() * 0.5 + 0.5);
                let (sr, sg, sb, sglow) = if tripped {
                    (1.00, 0.16, 0.22, 1.55 * trip_blink)
                } else if burning {
                    (0.24, 0.96, 0.64, 0.95)
                } else {
                    (1.00, 0.68, 0.18, 0.78)
                };
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::StatusBeacon,
                    cx,
                    cy,
                    1.60 * s,
                    0.0,
                    0.76 * s,
                    0.76 * s,
                    0.76 * s,
                    0.0,
                    sr,
                    sg,
                    sb,
                    sglow,
                );
                if burning {
                    lights.add(cx, cy, 0.56, 4.2, 1.00, 0.46, 0.14, 1.35 * fire_pulse);
                } else if tripped {
                    lights.add(cx, cy, 1.50, 3.2, 1.0, 0.18, 0.22, 0.85 * trip_blink);
                }
            }

            // Baliza superior de alerta eléctrica cuando una máquina requiere energía pero está sin red o con fusible saltado
            if self.world.require_power {
                let pstat = self.world.entity_power_status(id);
                if matches!(
                    pstat,
                    EntityPowerStatus::FuseTripped
                        | EntityPowerStatus::NoGrid
                        | EntityPowerStatus::NoGeneration
                ) {
                    let fp = self.world.footprint_of(id);
                    let mcx = pos.x as f32 + fp.w as f32 * 0.5;
                    let mcy = pos.y as f32 + fp.h as f32 * 0.5;
                    let blink = 0.32 + 0.68 * ((self.sim_time * 8.5).sin() * 0.5 + 0.5);
                    let (ar, ag, ab) = if pstat == EntityPowerStatus::FuseTripped {
                        (1.00, 0.14, 0.20)
                    } else {
                        (1.00, 0.62, 0.14)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::StatusBeacon,
                        mcx,
                        mcy,
                        (fp.w as f32 * 0.45 + 0.82) * s,
                        0.0,
                        0.78 * s,
                        0.78 * s,
                        0.78 * s,
                        0.0,
                        ar,
                        ag,
                        ab,
                        1.45 * blink,
                    );
                }
            }
        }
    }
}
