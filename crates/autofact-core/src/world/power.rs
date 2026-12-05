//! World: power responsibility.
use super::*;

impl World {
    // ---- Subsistema de Red Eléctrica 3D (Fase 3B: Catenarias + Radio 7×7 + Disyuntor Satisfactory) ----

    /// Devuelve el estado eléctrico actual de `id` (`Powered` siempre si `!self.require_power`).
    #[inline]
    pub fn entity_power_status(&self, id: EntityId) -> EntityPowerStatus {
        if !self.require_power {
            return EntityPowerStatus::Powered;
        }
        self.power
            .entity_status
            .get(&id)
            .map(|&(st, _)| st)
            .unwrap_or(EntityPowerStatus::NoGrid)
    }

    /// Devuelve `true` si la máquina `id` tiene suministro eléctrico válido para procesar.
    #[inline]
    pub fn entity_can_operate(&self, id: EntityId) -> bool {
        !self.disabled_entities.contains(&id) && self.entity_power_status(id).is_powered()
    }

    /// Devuelve `true` si el núcleo de investigación integrado en `EV-07` puede operar (su red no está saltada).
    #[inline]
    pub fn ev07_can_operate(&self) -> bool {
        if !self.require_power {
            return true;
        }
        match self
            .power
            .ev07_network
            .and_then(|ni| self.power.networks.get(ni))
        {
            Some(net) => !net.tripped,
            None => true,
        }
    }

    /// Devuelve el índice de red eléctrica que cubre la celda `(x, y)` (si existe).
    pub fn power_network_at_cell(&self, x: i32, y: i32) -> Option<usize> {
        if is_ev07_cell(x, y) {
            return self.power.ev07_network;
        }
        if let Some(eid) = self.entity_at(x, y) {
            if let Some(&ni) = self.power.node_network.get(&eid) {
                return Some(ni);
            }
            if let Some(&(_st, Some(ni))) = self.power.entity_status.get(&eid) {
                return Some(ni);
            }
        }
        if rect_in_ev07_zone(x, y, 1, 1) {
            return self.power.ev07_network;
        }
        for (&(px, py), &eid) in &self.anchors {
            if self.power_poles.get(eid).is_some()
                && (x - px).abs() <= POLE_SUPPLY_RADIUS
                && (y - py).abs() <= POLE_SUPPLY_RADIUS
            {
                return self.power.node_network.get(&eid).copied();
            }
        }
        None
    }

    /// Devuelve la información completa de la red eléctrica que cubre la celda `(x, y)`.
    #[inline]
    pub fn power_network_info_at_cell(&self, x: i32, y: i32) -> Option<&PowerNetwork> {
        let ni = self.power_network_at_cell(x, y)?;
        self.power.networks.get(ni)
    }

    /// Rearma el disyuntor estilo *Satisfactory* de la red eléctrica que cubre `(x, y)`.
    /// Devuelve `true` si había un fusible saltado y fue rearmado.
    pub fn reset_power_fuse_at(&mut self, x: i32, y: i32) -> bool {
        self.refresh_power();
        let target_net = self.power_network_at_cell(x, y).or(self.power.ev07_network);
        let Some(ni) = target_net else {
            return false;
        };
        let Some(anchor_key) = self.power.networks.get(ni).map(|n| n.anchor_key) else {
            return false;
        };
        let was_tripped = self.power.tripped_anchors.remove(&anchor_key);
        if was_tripped {
            self.power.reset_seq = self.power.reset_seq.wrapping_add(1);
            self.refresh_power();
        }
        was_tripped
    }

    /// Rearma todos los disyuntores saltados del planeta (atajo global `[E]` cuando el ingeniero pulsa rearmar).
    pub fn reset_all_power_fuses(&mut self) -> bool {
        if self.power.tripped_anchors.is_empty() {
            return false;
        }
        self.power.tripped_anchors.clear();
        self.power.reset_seq = self.power.reset_seq.wrapping_add(1);
        self.refresh_power();
        true
    }

    /// Recalcula de forma 100 % determinista la topología de redes eléctricas, catenarias 3D y balance `MW`
    /// sin consumir combustible ni disparar disyuntores (ideal al construir/demoler o en pausa).
    pub fn refresh_power(&mut self) {
        self.evaluate_power_internal(false, 0.0);
    }

    /// Ejecuta el paso eléctrico completo de un tick (`dt`): evalúa carga, dispara disyuntores en sobrecarga
    /// y consume `Carbón Antracita` en los Generadores Térmicos activos.
    pub fn power_tick(&mut self, dt: f32) {
        self.evaluate_power_internal(true, dt);
    }

    pub(in crate::world) fn evaluate_power_internal(&mut self, allow_trip_and_burn: bool, dt: f32) {
        // Nodos del grafo: `0` = EV-07, `1..=P` = Postes Eléctricos en orden canónico `(x, y)`
        let poles: Vec<(Position, EntityId)> = self
            .spatial_entries()
            .filter_map(|(pos, id)| self.power_poles.get(id).map(|_| (pos, id)))
            .collect();
        let gens: Vec<(Position, EntityId)> = self
            .spatial_entries()
            .filter_map(|(pos, id)| self.coal_generators.get(id).map(|_| (pos, id)))
            .collect();

        let node_count = 1 + poles.len();
        let mut parent: Vec<usize> = (0..node_count).collect();

        fn uf_find(parent: &mut [usize], mut x: usize) -> usize {
            while parent[x] != x {
                let gp = parent[parent[x]];
                parent[x] = gp;
                x = gp;
            }
            x
        }
        fn uf_union(parent: &mut [usize], a: usize, b: usize) {
            let ra = uf_find(parent, a);
            let rb = uf_find(parent, b);
            if ra != rb {
                if ra < rb {
                    parent[rb] = ra;
                } else {
                    parent[ra] = rb;
                }
            }
        }

        // 1) Unión eléctrica exacta por distancia (`<= 10.0` celdas) entre todos los postes y EV-07
        let mut ev07_pole_candidates: Vec<(i32, usize)> = Vec::new();
        for (pi, &(ppos, _)) in poles.iter().enumerate() {
            let d2_ev = dist_sq_to_ev07(ppos.x, ppos.y);
            if d2_ev <= POLE_WIRE_MAX_DIST_SQ {
                uf_union(&mut parent, 0, 1 + pi);
                ev07_pole_candidates.push((d2_ev, pi));
            }
        }
        ev07_pole_candidates.sort_by_key(|&(d2, pi)| (d2, pi));

        let mut raw_pole_edges: BTreeSet<(usize, usize)> = BTreeSet::new();
        for i in 0..poles.len() {
            let mut nbrs: Vec<(i32, usize)> = Vec::new();
            for j in 0..poles.len() {
                if i == j {
                    continue;
                }
                let dx = poles[i].0.x - poles[j].0.x;
                let dy = poles[i].0.y - poles[j].0.y;
                let d2 = dx * dx + dy * dy;
                if d2 <= POLE_WIRE_MAX_DIST_SQ {
                    uf_union(&mut parent, 1 + i, 1 + j);
                    nbrs.push((d2, j));
                }
            }
            // Conservar hasta los 3 vecinos más cercanos por poste para un tendido limpio de catenarias 3D
            nbrs.sort_by_key(|&(d2, j)| (d2, j));
            for &(_, j) in nbrs.iter().take(3) {
                let edge = if i < j { (i, j) } else { (j, i) };
                raw_pole_edges.insert(edge);
            }
        }
        // Garantizar que si dos postes están a `<= 10` celdas pero el límite estético de 3 vecinos omitió el puente,
        // exista igualmente un cable visible uniendo ambos subárboles:
        let mut vis_parent: Vec<usize> = (0..node_count).collect();
        for &(_, pi) in ev07_pole_candidates.iter().take(2) {
            uf_union(&mut vis_parent, 0, 1 + pi);
        }
        for &(i, j) in &raw_pole_edges {
            uf_union(&mut vis_parent, 1 + i, 1 + j);
        }
        for i in 0..poles.len() {
            let d2_ev = dist_sq_to_ev07(poles[i].0.x, poles[i].0.y);
            if d2_ev <= POLE_WIRE_MAX_DIST_SQ
                && uf_find(&mut vis_parent, 0) != uf_find(&mut vis_parent, 1 + i)
            {
                ev07_pole_candidates.insert(0, (d2_ev, i));
                uf_union(&mut vis_parent, 0, 1 + i);
            }
            for j in (i + 1)..poles.len() {
                let dx = poles[i].0.x - poles[j].0.x;
                let dy = poles[i].0.y - poles[j].0.y;
                if dx * dx + dy * dy <= POLE_WIRE_MAX_DIST_SQ
                    && uf_find(&mut vis_parent, 1 + i) != uf_find(&mut vis_parent, 1 + j)
                {
                    raw_pole_edges.insert((i, j));
                    uf_union(&mut vis_parent, 1 + i, 1 + j);
                }
            }
        }

        // 2) Asociar cada Generador Térmico `2×2` a los postes / EV-07 que cubren su huella (o crear micro-red propia si está aislado)
        let mut gen_attached_node: Vec<Option<usize>> = vec![None; gens.len()];
        for (gi, &(gpos, _)) in gens.iter().enumerate() {
            let mut covering_nodes: Vec<(i32, usize)> = Vec::new();
            if rect_in_ev07_zone(gpos.x, gpos.y, 2, 2) {
                covering_nodes.push((dist_sq_to_ev07(gpos.x, gpos.y), 0));
            }
            for (pi, &(ppos, _)) in poles.iter().enumerate() {
                if rect_intersects_square_zone(
                    gpos.x,
                    gpos.y,
                    2,
                    2,
                    ppos.x,
                    ppos.y,
                    POLE_SUPPLY_RADIUS,
                ) {
                    let dx = (gpos.x + 1) - ppos.x;
                    let dy = (gpos.y + 1) - ppos.y;
                    covering_nodes.push((dx * dx + dy * dy, 1 + pi));
                }
            }
            covering_nodes.sort_by_key(|&(d2, n)| (d2, n));
            if let Some(&(_, first_n)) = covering_nodes.first() {
                for &(_, other_n) in covering_nodes.iter().skip(1) {
                    uf_union(&mut parent, first_n, other_n);
                }
                gen_attached_node[gi] = Some(first_n);
            }
        }

        // 3) Compactar componentes conexas en `PowerNetwork`s ordenadas (`0` = red de EV-07)
        let mut root_to_net: BTreeMap<usize, usize> = BTreeMap::new();
        let mut networks: Vec<PowerNetwork> = Vec::new();

        for node_idx in 0..node_count {
            let r = uf_find(&mut parent, node_idx);
            let net_idx = *root_to_net.entry(r).or_insert_with(|| {
                let idx = networks.len();
                let anchor_key = if r == 0 {
                    EV07_NETWORK_ANCHOR
                } else {
                    let p = poles[r - 1].0;
                    (p.x, p.y)
                };
                networks.push(PowerNetwork {
                    anchor_key,
                    has_ev07: r == 0,
                    pole_count: 0,
                    generator_count: 0,
                    active_generators: 0,
                    capacity_mw: if r == 0 { EV07_REACTOR_MW } else { 0.0 },
                    demand_mw: 0.0,
                    peak_mw: 0.0,
                    tripped: false,
                });
                idx
            });
            if node_idx > 0 {
                networks[net_idx].pole_count += 1;
                let p = poles[node_idx - 1].0;
                if !networks[net_idx].has_ev07 && (p.x, p.y) < networks[net_idx].anchor_key {
                    networks[net_idx].anchor_key = (p.x, p.y);
                }
            }
        }

        let mut node_network: BTreeMap<EntityId, usize> = BTreeMap::new();
        for (pi, &(_pos, pid)) in poles.iter().enumerate() {
            let r = uf_find(&mut parent, 1 + pi);
            if let Some(&ni) = root_to_net.get(&r) {
                node_network.insert(pid, ni);
            }
        }

        // Sumar capacidad de Generadores Térmicos de Carbón
        let mut gen_net_idx: Vec<usize> = Vec::with_capacity(gens.len());
        for (gi, &(gpos, gid)) in gens.iter().enumerate() {
            let ni = if let Some(attached) = gen_attached_node[gi] {
                let r = uf_find(&mut parent, attached);
                root_to_net[&r]
            } else {
                let idx = networks.len();
                networks.push(PowerNetwork {
                    anchor_key: (gpos.x, gpos.y),
                    has_ev07: false,
                    pole_count: 0,
                    generator_count: 0,
                    active_generators: 0,
                    capacity_mw: 0.0,
                    demand_mw: 0.0,
                    peak_mw: 0.0,
                    tripped: false,
                });
                idx
            };
            gen_net_idx.push(ni);
            node_network.insert(gid, ni);
            networks[ni].generator_count += 1;
            if let Some(gen) = self.coal_generators.get(gid) {
                if gen.has_fuel() && !self.disabled_entities.contains(&gid) {
                    networks[ni].active_generators += 1;
                    networks[ni].capacity_mw += COAL_GEN_OUTPUT_MW;
                }
            }
        }

        // Sincronizar banderas previas de disyuntor saltado (`tripped_anchors`)
        let mut valid_anchors: BTreeSet<(i32, i32)> = BTreeSet::new();
        for net in &mut networks {
            valid_anchors.insert(net.anchor_key);
            if self.power.tripped_anchors.contains(&net.anchor_key) {
                net.tripped = true;
            }
        }
        self.power
            .tripped_anchors
            .retain(|k| valid_anchors.contains(k));

        // 4) Evaluar cobertura de cada máquina consumidora y acumular `demand_mw` / `peak_mw`
        let find_covering_network = |rx: i32,
                                     ry: i32,
                                     rw: i32,
                                     rh: i32,
                                     parent: &mut [usize]|
         -> Option<usize> {
            // Si hay varios postes cubriendo una máquina, priorizamos una red con energía activa y no saltada
            let mut best: Option<(u8, usize)> = None;
            let mut consider = |ni: usize| {
                let net = &networks[ni];
                let prio = if !net.tripped && net.capacity_mw > 0.001 {
                    3
                } else if net.tripped {
                    2
                } else {
                    1
                };
                if best.map_or(true, |(bp, bni)| prio > bp || (prio == bp && ni < bni)) {
                    best = Some((prio, ni));
                }
            };
            if rect_in_ev07_zone(rx, ry, rw, rh) {
                let r = uf_find(parent, 0);
                consider(root_to_net[&r]);
            }
            for (pi, &(ppos, _)) in poles.iter().enumerate() {
                if rect_intersects_square_zone(rx, ry, rw, rh, ppos.x, ppos.y, POLE_SUPPLY_RADIUS) {
                    let r = uf_find(parent, 1 + pi);
                    consider(root_to_net[&r]);
                }
            }
            best.map(|(_, ni)| ni)
        };

        let mut consumer_entries: Vec<(EntityId, Option<usize>, f32, f32)> = Vec::new();
        for (&(ax, ay), &eid) in &self.anchors {
            let fp = self.footprint_of(eid);
            let rw = fp.w as i32;
            let rh = fp.h as i32;

            if let Some(m) = self.miners.get(eid) {
                let has_vein = !self.require_veins || self.resource_at(ax, ay).is_some();
                let (dx, dy) = m.dir.delta();
                let jammed = m.timer >= m.interval * 0.99
                    && self
                        .belt_at(ax + dx, ay + dy)
                        .and_then(|bid| self.belts.get(bid))
                        .map_or(false, |b| b.item.is_some());
                let active_mw = if has_vein && !jammed {
                    MINER_POWER_MW
                } else {
                    0.0
                };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    MINER_POWER_MW,
                ));
            } else if let Some(sm) = self.smelters.get(eid) {
                let working = sm.input_ore > 0 && sm.output_plates < systems::SMELTER_MAX_OUTPUT;
                let active_mw = if working { SMELTER_POWER_MW } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    SMELTER_POWER_MW,
                ));
            } else if let Some(asm) = self.assemblers.get(eid) {
                let rated = if asm.tier >= 2 {
                    ASSEMBLER_MK2_POWER_MW
                } else {
                    ASSEMBLER_MK1_POWER_MW
                };
                let def = asm.recipe.def();
                let req_a = def.inputs.first().map(|x| x.1).unwrap_or(0);
                let req_b = def.inputs.get(1).map(|x| x.1).unwrap_or(0);
                let req_c = def.inputs.get(2).map(|x| x.1).unwrap_or(0);
                let working = asm.in_a >= req_a
                    && asm.in_b >= req_b
                    && asm.in_c >= req_c
                    && asm.out_count.saturating_add(def.output.1) <= systems::ASSEMBLER_MAX_OUTPUT;
                let active_mw = if working { rated } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    rated,
                ));
            } else if let Some(lab) = self.labs.get(eid) {
                let working = lab.project.map_or(false, |t| self.research.can_research(t))
                    && lab.modules > 0
                    && !self.disabled_entities.contains(&eid);
                let active_mw = if working { LAB_POWER_MW } else { 0.0 };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    LAB_POWER_MW,
                ));
            } else if let Some(ins) = self.inserters.get(eid) {
                let (dx, dy) = ins.dir.delta();
                let can_pick = ins.held.is_none() && self.entity_at(ax - dx, ay - dy).is_some();
                let active_mw = if ins.held.is_some() || ins.swing > 0.01 || can_pick {
                    INSERTER_POWER_MW
                } else {
                    0.0
                };
                let ni = find_covering_network(ax, ay, rw, rh, &mut parent);
                consumer_entries.push((
                    eid,
                    ni,
                    if self.disabled_entities.contains(&eid) {
                        0.0
                    } else {
                        active_mw
                    },
                    INSERTER_POWER_MW,
                ));
            }
        }

        for &(_eid, ni_opt, active_mw, rated_mw) in &consumer_entries {
            if let Some(ni) = ni_opt {
                networks[ni].demand_mw += active_mw;
                networks[ni].peak_mw += rated_mw;
            }
        }

        // 5) Disyuntor estilo *Satisfactory*: si la demanda activa supera la capacidad disponible, salta el fusible!
        if allow_trip_and_burn && self.require_power {
            for net in &mut networks {
                let had_power_source = net.has_ev07 || net.generator_count > 0;
                if !net.tripped && had_power_source && net.demand_mw > net.capacity_mw + 0.005 {
                    net.tripped = true;
                    self.power.tripped_anchors.insert(net.anchor_key);
                    self.power.trip_seq = self.power.trip_seq.wrapping_add(1);
                }
            }
        }

        // 6) Combustión en Generadores Térmicos (`Carbón` prioritario `4.0 s`, `Xeno-Madera` auxiliar `2.0 s`)
        if allow_trip_and_burn && dt > 0.0 {
            for (gi, &(_gpos, gid)) in gens.iter().enumerate() {
                let ni = gen_net_idx[gi];
                if self.disabled_entities.contains(&gid) {
                    continue;
                }
                let net_tripped = networks[ni].tripped;
                let net_has_load = networks[ni].demand_mw > 0.001 || !self.require_power;
                if net_tripped {
                    continue;
                }
                if let Some(gen) = self.coal_generators.get_mut(gid) {
                    let ignite_next = |g: &mut CoalGenerator| {
                        if g.coal > 0 {
                            g.coal -= 1;
                            g.burn_timer = COAL_GEN_BURN_TIME;
                            g.burn_max = COAL_GEN_BURN_TIME;
                        } else if g.wood > 0 {
                            g.wood -= 1;
                            g.burn_timer = WOOD_BURN_TIME;
                            g.burn_max = WOOD_BURN_TIME;
                        }
                    };
                    if gen.burn_timer <= 0.0001 && (gen.coal > 0 || gen.wood > 0) && net_has_load {
                        ignite_next(gen);
                    }
                    if gen.burn_timer > 0.0 {
                        gen.burn_timer = (gen.burn_timer - dt).max(0.0);
                        if gen.burn_timer <= 0.0001
                            && (gen.coal > 0 || gen.wood > 0)
                            && net_has_load
                        {
                            ignite_next(gen);
                        }
                    }
                }
            }
        }

        // 7) Asignar `EntityPowerStatus` final por máquina
        let mut entity_status: BTreeMap<EntityId, (EntityPowerStatus, Option<usize>)> =
            BTreeMap::new();
        for (eid, ni_opt, _active_mw, _rated_mw) in consumer_entries {
            let st = match ni_opt {
                None => EntityPowerStatus::NoGrid,
                Some(ni) => {
                    let net = &networks[ni];
                    if net.tripped {
                        EntityPowerStatus::FuseTripped
                    } else if net.capacity_mw <= 0.001 {
                        EntityPowerStatus::NoGeneration
                    } else {
                        EntityPowerStatus::Powered
                    }
                }
            };
            entity_status.insert(eid, (st, ni_opt));
        }

        // 8) Construir segmentos 3D de catenarias (`EV-07 <-> Poste`, `Poste <-> Poste`, `Generador <-> Poste/EV-07`)
        let mut wires: Vec<WireSegment3D> =
            Vec::with_capacity(raw_pole_edges.len() + gens.len() + 2);
        let ev07_mast = EV07_WIRE_ANCHOR;
        let pole_top = |p: Position| -> [f32; 3] { [p.x as f32 + 0.5, p.y as f32 + 0.5, 1.62] };
        let mut seen_ev_links = 0usize;
        for &(_d2, pi) in &ev07_pole_candidates {
            if seen_ev_links >= 2 {
                break;
            }
            let r = uf_find(&mut parent, 1 + pi);
            let ni = root_to_net[&r];
            wires.push(WireSegment3D {
                a: ev07_mast,
                b: pole_top(poles[pi].0),
                network_index: ni,
            });
            seen_ev_links += 1;
        }
        for &(i, j) in &raw_pole_edges {
            let r = uf_find(&mut parent, 1 + i);
            let ni = root_to_net[&r];
            wires.push(WireSegment3D {
                a: pole_top(poles[i].0),
                b: pole_top(poles[j].0),
                network_index: ni,
            });
        }
        for (gi, &(gpos, _gid)) in gens.iter().enumerate() {
            if let Some(attached) = gen_attached_node[gi] {
                let bushing = [gpos.x as f32 + 1.0, gpos.y as f32 + 1.0, 1.54];
                let dst = if attached == 0 {
                    ev07_mast
                } else {
                    pole_top(poles[attached - 1].0)
                };
                wires.push(WireSegment3D {
                    a: bushing,
                    b: dst,
                    network_index: gen_net_idx[gi],
                });
            }
        }

        self.power.networks = networks;
        self.power.wires = wires;
        self.power.entity_status = entity_status;
        self.power.node_network = node_network;
        self.power.ev07_network = root_to_net.get(&uf_find(&mut parent, 0)).copied();
    }
}
