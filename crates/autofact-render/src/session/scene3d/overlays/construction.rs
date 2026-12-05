//! Overlay responsibility: construction.
use super::*;

impl Session {
    pub(super) fn pack_construction_overlay(&mut self, chev_slide: f32) {
        match self.tool {
            Tool::Build(kind) => self.pack_build_ghost(kind, chev_slide),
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
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Miner,
                                anchor.x,
                                anchor.y,
                                m.dir,
                            );
                        } else if let Some(ins) = self.world.inserters.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Inserter,
                                anchor.x,
                                anchor.y,
                                ins.dir,
                            );
                        } else if let Some(ug) = self.world.undergrounds.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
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
                                        chev_slide,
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
                                emit_tunnel_span(
                                    chev_slide,
                                    &mut self.mesh_buckets_buf,
                                    anchor,
                                    ug.dir,
                                    dist,
                                );
                            }
                        } else if let Some(sm) = self.world.smelters.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Smelter,
                                anchor.x,
                                anchor.y,
                                sm.dir,
                            );
                        } else if let Some(asm) = self.world.assemblers.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Assembler,
                                anchor.x,
                                anchor.y,
                                asm.dir,
                            );
                        } else if let Some(sp) = self.world.splitters.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Splitter,
                                anchor.x,
                                anchor.y,
                                sp.dir,
                            );
                        } else if self.world.silos.get(eid).is_some() {
                            emit_ports(
                                chev_slide,
                                &self.world,
                                &mut self.mesh_buckets_buf,
                                BuildKind::Silo,
                                anchor.x,
                                anchor.y,
                                Dir::East,
                            );
                        } else if let Some(lab) = self.world.labs.get(eid) {
                            emit_ports(
                                chev_slide,
                                &self.world,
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
    }
}
