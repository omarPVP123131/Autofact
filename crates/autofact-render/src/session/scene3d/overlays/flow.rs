//! Overlay responsibility: flow.
use super::*;

impl Session {
    pub(super) fn pack_flow_diagnostics(&mut self, chev_slide: f32) {
        // Si el modo `Alt` (`flow_overlay`) está activo, mostrar simultáneamente los puertos E/S de todas las máquinas!
        if self.flow_overlay {
            for (pos, id) in self.world.spatial_entries() {
                if let Some(m) = self.world.miners.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Miner,
                        pos.x,
                        pos.y,
                        m.dir,
                    );
                } else if let Some(ins) = self.world.inserters.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Inserter,
                        pos.x,
                        pos.y,
                        ins.dir,
                    );
                } else if let Some(ug) = self.world.undergrounds.get(id) {
                    if !ug.is_exit {
                        if let Some((_, dist)) = self.world.find_underground_exit(pos, ug.dir) {
                            emit_tunnel_span(
                                chev_slide,
                                &mut self.mesh_buckets_buf,
                                pos,
                                ug.dir,
                                dist,
                            );
                        }
                    }
                } else if let Some(sm) = self.world.smelters.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Smelter,
                        pos.x,
                        pos.y,
                        sm.dir,
                    );
                } else if let Some(asm) = self.world.assemblers.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Assembler,
                        pos.x,
                        pos.y,
                        asm.dir,
                    );
                } else if let Some(lab) = self.world.labs.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Lab,
                        pos.x,
                        pos.y,
                        lab.dir,
                    );
                } else if let Some(sp) = self.world.splitters.get(id) {
                    emit_ports(
                        chev_slide,
                        &self.world,
                        &mut self.mesh_buckets_buf,
                        BuildKind::Splitter,
                        pos.x,
                        pos.y,
                        sp.dir,
                    );
                } else if self.world.silos.get(id).is_some() {
                    emit_ports(
                        chev_slide,
                        &self.world,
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
    }
}
