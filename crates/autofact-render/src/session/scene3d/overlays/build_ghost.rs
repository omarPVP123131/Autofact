//! CAD model and port glyphs for the current building preview.
use super::*;

impl Session {
    pub(super) fn pack_build_ghost(&mut self, kind: BuildKind, chev_slide: f32) {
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
                    let will_be_exit =
                        self.world
                            .infer_underground_is_exit(anchor.x, anchor.y, self.build_dir);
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
                                chev_slide,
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
                chev_slide,
                &self.world,
                &mut self.mesh_buckets_buf,
                kind,
                anchor.x,
                anchor.y,
                self.build_dir,
            );
        }
    }
}
