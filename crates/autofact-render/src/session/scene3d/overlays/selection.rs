//! Overlay responsibility: selection.
use super::*;

impl Session {
    pub(super) fn pack_selection_overlay(&mut self, chev_slide: f32, out: &mut [f32]) {
        let cell_f = CELL as f32;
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                                chev_slide,
                                &mut self.mesh_buckets_buf,
                                Position {
                                    x: anchor.x - dx * dist,
                                    y: anchor.y - dy * dist,
                                },
                                ug.dir,
                                dist,
                            );
                        } else {
                            emit_tunnel_span(
                                chev_slide,
                                &mut self.mesh_buckets_buf,
                                anchor,
                                ug.dir,
                                dist,
                            );
                        }
                    }
                    emit_ports(
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
                        chev_slide,
                        &self.world,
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
