//! Scene assembly phase: overlays.
use super::*;

impl Session {
    pub(super) fn pack_scene_overlays(&mut self, out: &mut Vec<f32>) {
        let cell_f = CELL as f32;
        // 6) Plano técnico CAD 3D real + Chevrons 3D de puertos de Entrada/Salida al construir o inspeccionar
        let chev_slide = ((self.sim_time * 2.2).fract() - 0.5) * 0.12;
        let emit_ports =
            |buckets: &mut [Vec<f32>; MESH_COUNT], kind: BuildKind, ax: i32, ay: i32, dir: Dir| {
                let fp = kind.footprint();
                let cx = ax as f32 + fp.w as f32 * 0.5;
                let cy = ay as f32 + fp.h as f32 * 0.5;
                let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                let (sy_a, cy_a) = yaw.sin_cos();
                let rot = |lx: f32, ly: f32| -> (f32, f32) {
                    (cx + lx * cy_a - ly * sy_a, cy + lx * sy_a + ly * cy_a)
                };
                // Colores de ingeniería claros: Ámbar cálido = ENTRADA, Verde esmeralda = SALIDA
                let in_col = (1.00, 0.70, 0.22);
                let out_col = (0.26, 0.98, 0.58);

                match kind {
                    BuildKind::Belt => {
                        let (ox, oy) = rot(0.56 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.72,
                            0.72,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.82,
                        );
                    }
                    BuildKind::Underground => {
                        let (ix, iy) = rot(-0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.0,
                            yaw,
                            0.78,
                            0.78,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.84,
                        );
                        let (ox, oy) = rot(0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.78,
                            0.78,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.84,
                        );
                    }
                    BuildKind::Inserter => {
                        // Toma detrás (`-X` Ámbar) -> Entrega delante (`+X` Esmeralda)
                        let (ix, iy) = rot(-0.82 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.05,
                            yaw,
                            0.82,
                            0.82,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.88,
                        );
                        let (ox, oy) = rot(0.82 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.05,
                            yaw,
                            0.86,
                            0.86,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.90,
                        );
                    }
                    BuildKind::Miner => {
                        let (ox, oy) = rot(0.68 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ox,
                            oy,
                            0.0,
                            yaw,
                            0.92,
                            0.92,
                            1.0,
                            0.0,
                            out_col.0,
                            out_col.1,
                            out_col.2,
                            -0.88,
                        );
                    }
                    BuildKind::Smelter | BuildKind::Assembler => {
                        // Soporta tanto huella 2×2 (Mk.1) como 3×3 (Assembler Mk.2)!
                        let fp_actual = if kind == BuildKind::Assembler {
                            self.world
                                .entity_at(ax, ay)
                                .map(|eid| self.world.footprint_of(eid))
                                .unwrap_or(fp)
                        } else {
                            fp
                        };
                        let cx_m = ax as f32 + fp_actual.w as f32 * 0.5;
                        let cy_m = ay as f32 + fp_actual.h as f32 * 0.5;
                        let half_ext = fp_actual.w as f32 * 0.5;
                        let rot_m = |lx: f32, ly: f32| -> (f32, f32) {
                            (cx_m + lx * cy_a - ly * sy_a, cy_m + lx * sy_a + ly * cy_a)
                        };
                        let offsets: &[f32] = if fp_actual.w >= 3 {
                            &[-0.95, 0.0, 0.95]
                        } else {
                            &[-0.50, 0.50]
                        };
                        for &ly in offsets {
                            let (ix, iy) = rot_m(-(half_ext + 0.28) + chev_slide, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ix,
                                iy,
                                0.0,
                                yaw,
                                0.88,
                                0.88,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.86,
                            );
                            let (ox, oy) = rot_m((half_ext + 0.26) + chev_slide, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ox,
                                oy,
                                0.0,
                                yaw,
                                0.88,
                                0.88,
                                1.0,
                                0.0,
                                out_col.0,
                                out_col.1,
                                out_col.2,
                                -0.88,
                            );
                        }
                    }
                    BuildKind::Splitter => {
                        // 1 entrada trasera (`-X`) + 3 salidas (`+X`, `-Y`, `+Y`)
                        let (ix, iy) = rot(-0.74 + chev_slide, 0.0);
                        push_inst(
                            buckets,
                            MeshId::PortChevron,
                            ix,
                            iy,
                            0.0,
                            yaw,
                            0.82,
                            0.82,
                            1.0,
                            0.0,
                            in_col.0,
                            in_col.1,
                            in_col.2,
                            -0.86,
                        );
                        for &(lx, ly, dyaw) in &[
                            (0.72 + chev_slide, 0.0f32, 0.0f32),
                            (0.0, -0.72 - chev_slide, -FRAC_PI_2),
                            (0.0, 0.72 + chev_slide, FRAC_PI_2),
                        ] {
                            let (ox, oy) = rot(lx, ly);
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                ox,
                                oy,
                                0.0,
                                yaw + dyaw,
                                0.80,
                                0.80,
                                1.0,
                                0.0,
                                out_col.0,
                                out_col.1,
                                out_col.2,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::Silo => {
                        // 4 bocas receptoras omnidireccionales apuntando hacia el interior del Silo
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 0.76 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.78,
                                0.78,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.84,
                            );
                        }
                    }
                    BuildKind::Lab => {
                        // 4 bocas receptoras omnidireccionales apuntando hacia el Laboratorio 2×2
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 1.24 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.84,
                                0.84,
                                1.0,
                                0.0,
                                0.28,
                                0.94,
                                1.00,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::CoalGenerator | BuildKind::Depot => {
                        // 4 bocas omnidireccionales de admisión de Carbón por Brazo Insertador hacia el hogar 2×2
                        for i in 0..4 {
                            let a = i as f32 * FRAC_PI_2;
                            let dist = 1.24 - chev_slide;
                            push_inst(
                                buckets,
                                MeshId::PortChevron,
                                cx + a.cos() * dist,
                                cy + a.sin() * dist,
                                0.0,
                                a + std::f32::consts::PI,
                                0.84,
                                0.84,
                                1.0,
                                0.0,
                                in_col.0,
                                in_col.1,
                                in_col.2,
                                -0.86,
                            );
                        }
                    }
                    BuildKind::PowerPole => {}
                }
            };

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

        // Helper para dibujar los chevrons cian/ámbar del tramo subterráneo conectado entre dos bocas
        let emit_tunnel_span =
            |buckets: &mut [Vec<f32>; MESH_COUNT], start: Position, dir: Dir, dist: i32| {
                let (dx, dy) = dir.delta();
                let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
                for step in 1..dist {
                    let tx = (start.x + dx * step) as f32 + 0.5 + dx as f32 * chev_slide;
                    let ty = (start.y + dy * step) as f32 + 0.5 + dy as f32 * chev_slide;
                    push_inst(
                        buckets,
                        MeshId::PortChevron,
                        tx,
                        ty,
                        0.32,
                        yaw,
                        0.76,
                        0.76,
                        1.0,
                        0.0,
                        0.30,
                        0.92,
                        1.00,
                        -0.86,
                    );
                }
            };

        // Si el modo `Alt` (`flow_overlay`) está activo, mostrar simultáneamente los puertos E/S de todas las máquinas!
        if self.flow_overlay {
            for (pos, id) in self.world.spatial_entries() {
                if let Some(m) = self.world.miners.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Miner,
                        pos.x,
                        pos.y,
                        m.dir,
                    );
                } else if let Some(ins) = self.world.inserters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Inserter,
                        pos.x,
                        pos.y,
                        ins.dir,
                    );
                } else if let Some(ug) = self.world.undergrounds.get(id) {
                    if !ug.is_exit {
                        if let Some((_, dist)) = self.world.find_underground_exit(pos, ug.dir) {
                            emit_tunnel_span(&mut self.mesh_buckets_buf, pos, ug.dir, dist);
                        }
                    }
                } else if let Some(sm) = self.world.smelters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Smelter,
                        pos.x,
                        pos.y,
                        sm.dir,
                    );
                } else if let Some(asm) = self.world.assemblers.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Assembler,
                        pos.x,
                        pos.y,
                        asm.dir,
                    );
                } else if let Some(lab) = self.world.labs.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Lab,
                        pos.x,
                        pos.y,
                        lab.dir,
                    );
                } else if let Some(sp) = self.world.splitters.get(id) {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Splitter,
                        pos.x,
                        pos.y,
                        sp.dir,
                    );
                } else if self.world.silos.get(id).is_some() {
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Silo,
                        pos.x,
                        pos.y,
                        Dir::East,
                    );
                }
            }
            // Chevrons cian sobre las 2 bocas físicas de acoplamiento Este de la cápsula `EV-07` (`x=0, y=9..10`)
            for &py in &[9.5f32, 10.5f32] {
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::PortChevron,
                    0.34 - chev_slide,
                    py,
                    0.0,
                    std::f32::consts::PI,
                    0.86,
                    0.86,
                    1.0,
                    0.0,
                    0.28,
                    0.94,
                    1.00,
                    -0.88,
                );
            }
        }

        match self.tool {
            Tool::Build(kind) => {
                let fp = kind.footprint();
                if let Some(anchor) = self.placement_anchor(fp) {
                    let valid = self
                        .world
                        .can_build(kind, anchor.x, anchor.y, self.build_dir, self.build_mode)
                        .is_ok();
                    let (tr, tg, tb) = if valid {
                        (0.28, 0.94, 0.64)
                    } else {
                        (1.00, 0.30, 0.24)
                    };
                    let gcx = anchor.x as f32 + fp.w as f32 * 0.5;
                    let gcy = anchor.y as f32 + fp.h as f32 * 0.5;
                    let gyaw = self.build_dir.quarter_turns_from_east() as f32 * FRAC_PI_2;

                    // Modelo 3D técnico CAD real de la máquina (`glow = -2.0` -> dither 2×2 con sombreado CAD)
                    match kind {
                        BuildKind::Belt => {
                            let (bshape, _) = infer_belt_shape(&self.world, anchor, self.build_dir);
                            let ghost_belt_mesh = match bshape {
                                BeltShape::Straight => MeshId::BeltStraightFrame,
                                BeltShape::CornerFromNorth => MeshId::BeltCurveCCWFrame,
                                BeltShape::CornerFromSouth => MeshId::BeltCurveCWFrame,
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                ghost_belt_mesh,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Underground => {
                            let will_be_exit = self.world.infer_underground_is_exit(
                                anchor.x,
                                anchor.y,
                                self.build_dir,
                            );
                            let hyaw = if will_be_exit {
                                gyaw + std::f32::consts::PI
                            } else {
                                gyaw
                            };
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::UndergroundHood,
                                gcx,
                                gcy,
                                0.0,
                                hyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            if will_be_exit {
                                if let Some((_, dist)) =
                                    self.world.find_underground_entrance(anchor, self.build_dir)
                                {
                                    let (dx, dy) = self.build_dir.delta();
                                    let ent_pos = Position {
                                        x: anchor.x - dx * dist,
                                        y: anchor.y - dy * dist,
                                    };
                                    emit_tunnel_span(
                                        &mut self.mesh_buckets_buf,
                                        ent_pos,
                                        self.build_dir,
                                        dist,
                                    );
                                }
                            }
                        }
                        BuildKind::Inserter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::InserterBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let preview_sw = (self.sim_time * 1.8).sin() * 0.5 + 0.5;
                            let arm_yaw = gyaw + std::f32::consts::PI * (1.0 - preview_sw);
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::InserterArm,
                                gcx,
                                gcy,
                                0.0,
                                arm_yaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Miner => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MinerBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::MinerAuger,
                                gcx,
                                gcy,
                                0.0,
                                gyaw + self.sim_time * 3.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Smelter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SmelterHall,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Assembler => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::AssemblerBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::AssemblerWelder,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Splitter => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SplitterFrame,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Silo => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SiloBase,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::SiloDish,
                                gcx,
                                gcy,
                                1.25,
                                self.sim_time * 0.4,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::Lab => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::LabBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::LabCore,
                                gcx,
                                gcy,
                                0.0,
                                self.sim_time * 2.2,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::PowerPole => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::PowerPole,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let zone_w = (POLE_SUPPLY_RADIUS * 2 + 1) as f32;
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::GhostBox,
                                gcx,
                                gcy,
                                0.0,
                                0.0,
                                zone_w,
                                zone_w,
                                0.16,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -0.62,
                            );
                            // Vista previa en vivo de los cables catenarios 3D que se tenderán al colocar este Poste!
                            let new_top = [gcx, gcy, 1.62];
                            if pole_can_link_ev07(anchor) {
                                push_cable(
                                    &mut self.mesh_buckets_buf,
                                    new_top,
                                    EV07_WIRE_ANCHOR,
                                    0.022,
                                    0.35,
                                    1.45,
                                    1.65,
                                    0.25,
                                );
                            }
                            for (ppos, pid) in self.world.spatial_entries() {
                                if self.world.power_poles.get(pid).is_some()
                                    && poles_within_wire_range(anchor, ppos)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        new_top,
                                        [ppos.x as f32 + 0.5, ppos.y as f32 + 0.5, 1.62],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                } else if self.world.coal_generators.get(pid).is_some()
                                    && pole_can_link_generator(anchor, ppos)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        new_top,
                                        [ppos.x as f32 + 1.0, ppos.y as f32 + 1.0, 1.54],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                }
                            }
                        }
                        BuildKind::Depot => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::DepotBase,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                        }
                        BuildKind::CoalGenerator => {
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::CoalGenBody,
                                gcx,
                                gcy,
                                0.0,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                0.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            let (sy_g, cy_g) = gyaw.sin_cos();
                            push_inst(
                                &mut self.mesh_buckets_buf,
                                MeshId::CoalGenRotor,
                                gcx + 0.18 * cy_g - 0.81 * sy_g,
                                gcy + 0.18 * sy_g + 0.81 * cy_g,
                                0.50,
                                gyaw,
                                1.0,
                                1.0,
                                1.0,
                                self.sim_time * 4.0,
                                tr,
                                tg,
                                tb,
                                -2.0,
                            );
                            // Vista previa de conexión aérea al Poste Eléctrico más cercano (`<= 6` celdas)
                            let gen_top = [gcx, gcy, 1.54];
                            for (ppos, pid) in self.world.spatial_entries() {
                                if self.world.power_poles.get(pid).is_some()
                                    && pole_can_link_generator(ppos, anchor)
                                {
                                    push_cable(
                                        &mut self.mesh_buckets_buf,
                                        gen_top,
                                        [ppos.x as f32 + 0.5, ppos.y as f32 + 0.5, 1.62],
                                        0.022,
                                        0.35,
                                        1.45,
                                        1.65,
                                        0.25,
                                    );
                                }
                            }
                        }
                    }

                    // Marco base esquinero + flechas 3D de puertos de Entrada/Salida
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::GhostBox,
                        gcx,
                        gcy,
                        0.0,
                        gyaw,
                        fp.w as f32,
                        fp.h as f32,
                        1.0,
                        0.0,
                        tr,
                        tg,
                        tb,
                        -0.70,
                    );
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        kind,
                        anchor.x,
                        anchor.y,
                        self.build_dir,
                    );
                }
            }
            Tool::Slab => {
                if let Some((hx, hy)) = self.hover_cell {
                    let already = self.world.has_slab(hx, hy);
                    let valid = self.world.can_place_slab(hx, hy, self.build_mode).is_ok();
                    let (gr, gg, gb, galpha) = if !valid {
                        (1.0, 0.24, 0.22, -0.76)
                    } else if already {
                        (0.32, 0.90, 1.00, -0.45)
                    } else {
                        (0.24, 0.96, 0.62, -0.68)
                    };
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::GhostBox,
                        hx as f32 + 0.5,
                        hy as f32 + 0.5,
                        0.0,
                        0.0,
                        0.98,
                        0.98,
                        0.16,
                        0.0,
                        gr,
                        gg,
                        gb,
                        galpha,
                    );
                }
            }
            Tool::Demolish => {
                if let Some((hx, hy)) = self.hover_cell {
                    if let Some(eid) = self.world.entity_at(hx, hy) {
                        let anchor = self
                            .world
                            .positions
                            .get(eid)
                            .copied()
                            .unwrap_or(Position { x: hx, y: hy });
                        let fp = self.world.footprint_of(eid);
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            anchor.x as f32 + fp.w as f32 * 0.5,
                            anchor.y as f32 + fp.h as f32 * 0.5,
                            0.0,
                            0.0,
                            fp.w as f32 * 1.04,
                            fp.h as f32 * 1.04,
                            1.35,
                            0.0,
                            1.0,
                            0.28,
                            0.22,
                            -0.78,
                        );
                    } else if self.world.has_slab(hx, hy) {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            hx as f32 + 0.5,
                            hy as f32 + 0.5,
                            0.0,
                            0.0,
                            0.98,
                            0.98,
                            0.18,
                            0.0,
                            1.0,
                            0.36,
                            0.24,
                            -0.62,
                        );
                    }
                }
            }
            Tool::Inspect => {
                if let Some((hx, hy)) = self.hover_cell {
                    if let Some(eid) = self.world.entity_at(hx, hy) {
                        let anchor = self
                            .world
                            .positions
                            .get(eid)
                            .copied()
                            .unwrap_or(Position { x: hx, y: hy });
                        let fp = self.world.footprint_of(eid);
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            anchor.x as f32 + fp.w as f32 * 0.5,
                            anchor.y as f32 + fp.h as f32 * 0.5,
                            0.0,
                            0.0,
                            fp.w as f32 * 1.02,
                            fp.h as f32 * 1.02,
                            0.45,
                            0.0,
                            0.94,
                            0.82,
                            0.48,
                            -0.55,
                        );
                        // Al inspeccionar una máquina existente, mostrar también sus puertos de Entrada/Salida o tramo subterráneo!
                        if let Some(m) = self.world.miners.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Miner,
                                anchor.x,
                                anchor.y,
                                m.dir,
                            );
                        } else if let Some(ins) = self.world.inserters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Inserter,
                                anchor.x,
                                anchor.y,
                                ins.dir,
                            );
                        } else if let Some(ug) = self.world.undergrounds.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Underground,
                                anchor.x,
                                anchor.y,
                                ug.dir,
                            );
                            if ug.is_exit {
                                if let Some((_, dist)) =
                                    self.world.find_underground_entrance(anchor, ug.dir)
                                {
                                    let (dx, dy) = ug.dir.delta();
                                    emit_tunnel_span(
                                        &mut self.mesh_buckets_buf,
                                        Position {
                                            x: anchor.x - dx * dist,
                                            y: anchor.y - dy * dist,
                                        },
                                        ug.dir,
                                        dist,
                                    );
                                }
                            } else if let Some((_, dist)) =
                                self.world.find_underground_exit(anchor, ug.dir)
                            {
                                emit_tunnel_span(&mut self.mesh_buckets_buf, anchor, ug.dir, dist);
                            }
                        } else if let Some(sm) = self.world.smelters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Smelter,
                                anchor.x,
                                anchor.y,
                                sm.dir,
                            );
                        } else if let Some(asm) = self.world.assemblers.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Assembler,
                                anchor.x,
                                anchor.y,
                                asm.dir,
                            );
                        } else if let Some(sp) = self.world.splitters.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Splitter,
                                anchor.x,
                                anchor.y,
                                sp.dir,
                            );
                        } else if self.world.silos.get(eid).is_some() {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Silo,
                                anchor.x,
                                anchor.y,
                                Dir::East,
                            );
                        } else if let Some(lab) = self.world.labs.get(eid) {
                            emit_ports(
                                &mut self.mesh_buckets_buf,
                                BuildKind::Lab,
                                anchor.x,
                                anchor.y,
                                lab.dir,
                            );
                        }
                    } else {
                        push_inst(
                            &mut self.mesh_buckets_buf,
                            MeshId::GhostBox,
                            hx as f32 + 0.5,
                            hy as f32 + 0.5,
                            0.0,
                            0.0,
                            1.0,
                            1.0,
                            0.20,
                            0.0,
                            0.85,
                            0.74,
                            0.46,
                            -0.28,
                        );
                    }
                }
            }
        }

        // Marco 3D FICSIT ámbar + telemetría en tiempo real (`out[103..112]`) para la máquina seleccionada
        if let Some((sx, sy)) = self.selected_cell {
            if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
                let pod_working =
                    self.world.research.active_tech.is_some() && self.world.pod_lab.modules > 0;
                out[103] = 6.0; // Cápsula EV-07 (Núcleo I+D Fase 2)
                out[104] = -3.0;
                out[105] = 9.0;
                out[106] = 0.0;
                out[107] = if self.world.research.all_unlocked() || pod_working {
                    1.0
                } else {
                    2.0
                };
                out[108] = if pod_working {
                    (self.world.pod_lab.timer / POD_RESEARCH_TIME).clamp(0.0, 1.0)
                } else {
                    self.world.research.active_progress_ratio()
                };
                out[109] = self.world.pod_lab.modules as f32;
                out[110] = LAB_MAX_MODULES as f32;
                out[111] = 60.0 / POD_RESEARCH_TIME;
                out[118] = self.world.pod_lab.modules as f32;
                if let Some(net) = self
                    .world
                    .power
                    .ev07_network
                    .and_then(|nid| self.world.power.networks.get(nid))
                {
                    out[157] = net.capacity_mw;
                    out[158] = net.demand_mw;
                    out[159] = if net.tripped { 1.0 } else { 0.0 };
                }
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    ESCAPE_POD_WORLD_X / cell_f,
                    ESCAPE_POD_WORLD_Y / cell_f,
                    0.0,
                    0.0,
                    2.6,
                    2.2,
                    0.85,
                    0.0,
                    0.96,
                    0.56,
                    0.14,
                    -0.78,
                );
                // Chevrons cian mostrando claramente los puertos Oeste (`x=0, y=8..=11`) hacia EV-07
                for ry in 8..=11 {
                    push_inst(
                        &mut self.mesh_buckets_buf,
                        MeshId::PortChevron,
                        0.32 - chev_slide,
                        ry as f32 + 0.5,
                        0.02,
                        std::f32::consts::PI,
                        0.82,
                        0.82,
                        1.0,
                        0.0,
                        0.28,
                        0.94,
                        1.00,
                        -0.86,
                    );
                }
            } else if let Some(eid) = self.world.entity_at(sx, sy) {
                let anchor = self
                    .world
                    .positions
                    .get(eid)
                    .copied()
                    .unwrap_or(Position { x: sx, y: sy });
                let fp = self.world.footprint_of(eid);
                out[104] = anchor.x as f32;
                out[105] = anchor.y as f32;
                push_inst(
                    &mut self.mesh_buckets_buf,
                    MeshId::GhostBox,
                    anchor.x as f32 + fp.w as f32 * 0.5,
                    anchor.y as f32 + fp.h as f32 * 0.5,
                    0.0,
                    0.0,
                    fp.w as f32 * 1.05,
                    fp.h as f32 * 1.05,
                    0.68,
                    0.0,
                    0.98,
                    0.56,
                    0.14,
                    -0.82,
                );
                if let Some(b) = self.world.belts.get(eid) {
                    out[103] = 1.0;
                    out[106] = b.dir.quarter_turns_from_east() as f32;
                    let jammed = b.item.is_some() && b.progress >= 0.98;
                    out[107] = if jammed { 3.0 } else { 1.0 };
                    out[108] = b.progress.clamp(0.0, 1.0);
                    out[109] = b.item.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = 0.0;
                    out[111] = 120.0;
                    out[118] = b.item.is_some() as u32 as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Belt,
                        anchor.x,
                        anchor.y,
                        b.dir,
                    );
                } else if let Some(m) = self.world.miners.get(eid) {
                    out[103] = 2.0;
                    out[106] = m.dir.quarter_turns_from_east() as f32;
                    let vein_it = self.world.resource_at(anchor.x, anchor.y);
                    let has_vein = !self.world.require_veins || vein_it.is_some();
                    let jammed = m.timer >= m.interval * 0.99;
                    out[107] = if !has_vein || jammed { 3.0 } else { 1.0 };
                    out[108] = if has_vein {
                        (m.timer / m.interval.max(0.01)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    out[109] = if has_vein { 1.0 } else { 0.0 };
                    out[110] = if jammed { 1.0 } else { 0.0 };
                    out[111] = if has_vein {
                        60.0 / m.interval.max(0.05)
                    } else {
                        0.0
                    };
                    out[116] = vein_it.unwrap_or(m.output).index() as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Miner,
                        anchor.x,
                        anchor.y,
                        m.dir,
                    );
                } else if let Some(sm) = self.world.smelters.get(eid) {
                    out[103] = 3.0;
                    out[106] = sm.dir.quarter_turns_from_east() as f32;
                    out[107] = if sm.output_plates >= 6 {
                        3.0
                    } else if sm.timer > 0.001 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = (sm.timer / sm.craft_time.max(0.01)).clamp(0.0, 1.0);
                    out[109] = sm.input_ore as f32;
                    out[110] = sm.output_plates as f32;
                    out[111] = 60.0 / sm.craft_time.max(0.05);
                    out[116] = sm.mode as u8 as f32;
                    out[117] = sm
                        .active_ore
                        .map(|it| (it.index() + 1) as f32)
                        .unwrap_or(0.0);
                    out[118] = sm.output_plates as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Smelter,
                        anchor.x,
                        anchor.y,
                        sm.dir,
                    );
                } else if let Some(asm) = self.world.assemblers.get(eid) {
                    let def = asm.recipe.def();
                    let out_rate = (60.0 / def.craft_time.max(0.05))
                        * (def.output.1 as f32)
                        * asm.speed_multiplier();
                    out[103] = 9.0; // Ensambladora CNC
                    out[106] = asm.dir.quarter_turns_from_east() as f32;
                    out[107] = if asm.out_count >= 6 {
                        3.0
                    } else if asm.timer > 0.001 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = (asm.timer / def.craft_time.max(0.01)).clamp(0.0, 1.0);
                    out[109] = asm.in_a as f32;
                    out[110] = asm.in_b as f32;
                    out[111] = out_rate;
                    out[116] = asm.recipe.index() as f32;
                    out[117] = asm.out_count as f32;
                    out[118] = asm.out_count as f32;
                    out[119] = asm.tier as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Assembler,
                        anchor.x,
                        anchor.y,
                        asm.dir,
                    );
                } else if let Some(lab) = self.world.labs.get(eid) {
                    let working = lab
                        .project
                        .map_or(false, |t| self.world.research.can_research(t))
                        && lab.modules > 0;
                    out[103] = 10.0; // Laboratorio Modular 2×2
                    out[106] = lab.dir.quarter_turns_from_east() as f32;
                    out[107] = if working { 1.0 } else { 2.0 };
                    out[108] = (lab.timer / lab.research_time.max(0.1)).clamp(0.0, 1.0);
                    out[109] = lab.modules as f32;
                    out[110] = LAB_MAX_MODULES as f32;
                    out[111] = 60.0 / lab.research_time.max(0.1);
                    out[118] = lab.modules as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Lab,
                        anchor.x,
                        anchor.y,
                        lab.dir,
                    );
                } else if let Some(sp) = self.world.splitters.get(eid) {
                    out[103] = 4.0;
                    out[106] = sp.dir.quarter_turns_from_east() as f32;
                    out[107] = if sp.buffer.is_some() { 2.0 } else { 1.0 };
                    out[108] = (sp.rr_index as f32) / 3.0;
                    out[109] = sp.buffer.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = sp.rr_index as f32;
                    out[111] = 120.0;
                    out[116] = sp
                        .filter_left
                        .map(|it| (it.index() + 1) as f32)
                        .unwrap_or(0.0);
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Splitter,
                        anchor.x,
                        anchor.y,
                        sp.dir,
                    );
                } else if let Some(ug) = self.world.undergrounds.get(eid) {
                    out[103] = 7.0; // Cinta Subterránea
                    out[106] = ug.dir.quarter_turns_from_east() as f32;
                    let pair = if ug.is_exit {
                        self.world.find_underground_entrance(anchor, ug.dir)
                    } else {
                        self.world.find_underground_exit(anchor, ug.dir)
                    };
                    out[107] = if pair.is_some() { 1.0 } else { 2.0 };
                    out[108] = ug.progress.clamp(0.0, 1.0);
                    out[109] = ug.item.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = pair.map(|(_, d)| d as f32).unwrap_or(0.0);
                    out[111] = 120.0;
                    out[117] = if ug.is_exit { 1.0 } else { 0.0 };
                    out[118] = ug.item.is_some() as u32 as f32;
                    if let Some((pid, dist)) = pair {
                        out[118] = dist as f32;
                        if let Some(ppos) = self.world.positions.get(pid) {
                            out[119] = ppos.x as f32;
                            out[120] = ppos.y as f32;
                        }
                        if ug.is_exit {
                            let (dx, dy) = ug.dir.delta();
                            emit_tunnel_span(
                                &mut self.mesh_buckets_buf,
                                Position {
                                    x: anchor.x - dx * dist,
                                    y: anchor.y - dy * dist,
                                },
                                ug.dir,
                                dist,
                            );
                        } else {
                            emit_tunnel_span(&mut self.mesh_buckets_buf, anchor, ug.dir, dist);
                        }
                    }
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Underground,
                        anchor.x,
                        anchor.y,
                        ug.dir,
                    );
                } else if let Some(ins) = self.world.inserters.get(eid) {
                    out[103] = 8.0; // Brazo Insertador 3D
                    out[106] = ins.dir.quarter_turns_from_east() as f32;
                    out[107] = if ins.held.is_some() { 1.0 } else { 2.0 };
                    out[108] = ins.swing.clamp(0.0, 1.0);
                    out[109] = ins.held.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    out[110] = ins.speed * 60.0;
                    out[111] = ins.speed * 30.0; // ciclo completo ida+vuelta items/min aprox
                    out[116] = ins.filter.map(|it| (it.index() + 1) as f32).unwrap_or(0.0);
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Inserter,
                        anchor.x,
                        anchor.y,
                        ins.dir,
                    );
                } else if let Some(silo) = self.world.silos.get(eid) {
                    out[103] = 5.0;
                    out[106] = 0.0;
                    out[107] = 1.0;
                    out[108] = ((silo.total() as f32) / 100.0).clamp(0.0, 1.0);
                    out[109] = silo.ore_count as f32;
                    out[110] = silo.plate_count as f32;
                    out[111] = self.plates_per_min;
                    out[118] = silo.total() as f32;
                    out[131] = silo.count_of(ItemType::CopperPlate) as f32;
                    out[132] = silo.count_of(ItemType::CopperWire) as f32;
                    out[133] = silo.count_of(ItemType::IronGear) as f32;
                    out[134] = silo.count_of(ItemType::Circuit) as f32;
                    out[135] = silo.count_of(ItemType::CopperOre) as f32;
                    out[145] = silo.count_of(ItemType::Coal) as f32;
                    out[178] = silo.count_of(ItemType::Wood) as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Silo,
                        anchor.x,
                        anchor.y,
                        Dir::East,
                    );
                } else if self.world.power_poles.get(eid).is_some() {
                    out[103] = 11.0; // Poste Eléctrico 3D
                    out[106] = 0.0;
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    let (cap, dem, peak, tripped) = net
                        .map(|n| (n.capacity_mw, n.demand_mw, n.peak_mw, n.tripped))
                        .unwrap_or((0.0, 0.0, 0.0, false));
                    out[107] = if tripped {
                        3.0
                    } else if cap > 0.01 {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = if cap > 0.01 {
                        (dem / cap).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    out[109] = dem;
                    out[110] = cap;
                    out[111] = peak;
                } else if let Some(d) = self.world.depots.get(eid) {
                    out[103] = 13.0;
                    out[106] = d.dir.quarter_turns_from_east() as f32;
                    out[107] = 1.0;
                    out[109] = d.storage.total() as f32;
                    out[110] = autofact_core::DEPOT_MAX_ITEMS as f32;
                    out[117] = if d.role == autofact_core::DepotRole::Send {
                        0.0
                    } else {
                        1.0
                    };
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::Depot,
                        anchor.x,
                        anchor.y,
                        d.dir,
                    );
                } else if let Some(cg) = self.world.coal_generators.get(eid) {
                    out[103] = 12.0; // Generador Térmico de Carbón 2×2
                    out[106] = cg.dir.quarter_turns_from_east() as f32;
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    let tripped = net.map(|n| n.tripped).unwrap_or(false);
                    let burning =
                        cg.has_fuel() && !tripped && !self.world.disabled_entities.contains(&eid);
                    out[107] = if tripped {
                        3.0
                    } else if burning {
                        1.0
                    } else {
                        2.0
                    };
                    out[108] = cg.burn_progress(COAL_GEN_BURN_TIME);
                    out[109] = cg.coal as f32;
                    out[110] = COAL_GEN_MAX_COAL as f32;
                    out[111] = if burning { COAL_GEN_OUTPUT_MW } else { 0.0 };
                    out[118] = cg.coal as f32;
                    out[178] = cg.wood as f32;
                    emit_ports(
                        &mut self.mesh_buckets_buf,
                        BuildKind::CoalGenerator,
                        anchor.x,
                        anchor.y,
                        cg.dir,
                    );
                }

                // Telemetría eléctrica dedicada de la entidad seleccionada (`out[157..=159]`)
                if self.world.require_power {
                    let pstat = self.world.entity_power_status(eid);
                    let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
                    if let Some(n) = net {
                        out[157] = n.capacity_mw;
                        out[158] = n.demand_mw;
                        let mut flags = 0u32;
                        if n.tripped {
                            flags |= 1;
                        }
                        if pstat == EntityPowerStatus::NoGrid {
                            flags |= 2;
                        }
                        if pstat == EntityPowerStatus::NoGeneration {
                            flags |= 4;
                        }
                        out[159] = flags as f32;
                    } else if pstat == EntityPowerStatus::NoGrid {
                        out[157] = 0.0;
                        out[158] = 0.0;
                        out[159] = 2.0;
                    }
                }
            } else {
                self.selected_cell = None;
            }
        }
    }
}
