//! Session: inspector responsibility.
use super::*;

impl Session {
    /// Construye el modelo de datos del Panel Interactivo de Maquinaria para la entidad seleccionada.
    pub fn compute_machine_ui(&self) -> Option<MachineUiData> {
        let (sx, sy) = self.selected_cell?;
        if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
            let active = self.world.research.active_tech;
            let working = active.is_some() && self.world.pod_lab.modules > 0;
            let prog = if working {
                (self.world.pod_lab.timer / POD_RESEARCH_TIME).clamp(0.0, 1.0)
            } else {
                self.world.research.active_progress_ratio()
            };
            let active_txt = match active {
                Some(t) => format!(
                    "Activa: {} ({}/{})",
                    t.def().short_es,
                    self.world.research.progress[t.index()],
                    t.def().module_cost
                ),
                None => "Sin proyecto: elige una investigacion".to_string(),
            };
            return Some(MachineUiData {
                title: "CAPSULA EV-07 (I+D)".to_string(),
                coords: "[-3, 9] · Admision x=0".to_string(),
                state_badge: if self.world.research.all_unlocked() {
                    "ORBITAL".to_string()
                } else if working {
                    "ANALISIS".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if self.world.research.all_unlocked() || working {
                    0x35F29B
                } else {
                    0x2CE8F5
                },
                progress: prog,
                detail_a: format!(
                    "Camara EV-07: {}/{} Mod (40/min)",
                    self.world.pod_lab.modules, LAB_MAX_MODULES
                ),
                detail_b: active_txt,
                control: MachineControlKind::ResearchTree {
                    unlocked_mask: self.world.research.unlocked_mask,
                    active_tech: self.world.research.active_tech,
                    progress: self.world.research.progress,
                    backpack_modules: self.world.backpack.get(ItemType::Circuit),
                    buffer_full: self.world.pod_lab.modules >= LAB_MAX_MODULES,
                },
                collectable_count: 0,
                rotatable: false,
                demolishable: false,
            });
        }

        let eid = self.world.entity_at(sx, sy)?;
        let anchor = self
            .world
            .positions
            .get(eid)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });

        if let Some(d) = self.world.depots.get(eid) {
            return Some(MachineUiData {
                title: "Estación de Camiones".into(),
                coords: format!("({}, {})", anchor.x, anchor.y),
                state_badge: if self.world.disabled_entities.contains(&eid) {
                    "Pausada por ti"
                } else if d.role == autofact_core::DepotRole::Receive {
                    "Recibiendo carga"
                } else {
                    "Enviando carga"
                }
                .into(),
                state_col: 0x35f29b,
                progress: 0.0,
                detail_a: format!("{} materiales", d.storage.total()),
                detail_b: "Transporte automático".into(),
                control: MachineControlKind::None,
                collectable_count: d.storage.total(),
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(lab) = self.world.labs.get(eid) {
            let active = lab.project;
            let working = active.map_or(false, |t| self.world.research.can_research(t))
                && lab.modules > 0
                && self.world.entity_can_operate(eid);
            let active_txt = match active {
                Some(t) => format!(
                    "Activa: {} ({}/{})",
                    t.def().short_es,
                    self.world.research.progress[t.index()],
                    t.def().module_cost
                ),
                None => "Sin proyecto: elige una investigacion".to_string(),
            };
            return Some(MachineUiData {
                title: "LABORATORIO MODULAR 2x2".to_string(),
                coords: format!("[{}, {}] · 60 Mod/min", anchor.x, anchor.y),
                state_badge: if working {
                    "INVESTIG.".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if working { 0x35F29B } else { 0x2CE8F5 },
                progress: (lab.timer / lab.research_time.max(0.1)).clamp(0.0, 1.0),
                detail_a: format!("Modulos internos: {}/{}", lab.modules, LAB_MAX_MODULES),
                detail_b: active_txt,
                control: MachineControlKind::ResearchTree {
                    unlocked_mask: self.world.research.unlocked_mask,
                    active_tech: lab.project,
                    progress: self.world.research.progress,
                    backpack_modules: self.world.backpack.get(ItemType::Circuit),
                    buffer_full: lab.modules >= LAB_MAX_MODULES,
                },
                collectable_count: lab.modules as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(asm) = self.world.assemblers.get(eid) {
            let def = asm.recipe.def();
            let jammed = asm.out_count >= 10;
            let working = asm.timer > 0.001 && !jammed;
            let in_summary = match def.inputs {
                &[(ia, _)] => format!("Insumo {}: {}/10", ia.short_es(), asm.in_a),
                &[(ia, _), (ib, _)] => format!(
                    "{}:{}/10 · {}:{}/10",
                    ia.short_es(),
                    asm.in_a,
                    ib.short_es(),
                    asm.in_b
                ),
                _ => String::new(),
            };
            let out_rate =
                (60.0 / def.craft_time.max(0.05)) * (def.output.1 as f32) * asm.speed_multiplier();
            let mk2_unlocked = self.build_mode == BuildMode::Sandbox
                || self.world.research.is_unlocked(TechId::AssemblerMk2);
            return Some(MachineUiData {
                title: format!("ENSAMBLADORA CNC Mk.{}", asm.tier),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(asm.dir)),
                state_badge: if jammed {
                    "SATURADA".to_string()
                } else if working {
                    "ENSAMBL.".to_string()
                } else {
                    "INSUMOS".to_string()
                },
                state_col: if jammed {
                    0xFF525E
                } else if working {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: (asm.timer / def.craft_time.max(0.01)).clamp(0.0, 1.0),
                detail_a: in_summary,
                detail_b: format!(
                    "Salida {}: {}/10 ({:.0}/min)",
                    def.output.0.short_es(),
                    asm.out_count,
                    out_rate
                ),
                control: MachineControlKind::AssemblerRecipe {
                    current: asm.recipe,
                    tier: asm.tier,
                    mk2_unlocked,
                },
                collectable_count: asm.out_count as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(ins) = self.world.inserters.get(eid) {
            let held_txt = match ins.held {
                None => "Pinza libre",
                Some(it) => it.short_es(),
            };
            return Some(MachineUiData {
                title: "BRAZO INSERTADOR 3D".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(ins.dir)),
                state_badge: if ins.held.is_some() {
                    "GIRANDO".to_string()
                } else {
                    "LISTO".to_string()
                },
                state_col: if ins.held.is_some() {
                    0x35F29B
                } else {
                    0x2CE8F5
                },
                progress: ins.swing.clamp(0.0, 1.0),
                detail_a: format!("Pinza: {} ({:.0}%)", held_txt, ins.swing * 100.0),
                detail_b: format!("Cadencia: {:.0} ciclos/min", ins.speed * 60.0),
                control: MachineControlKind::ItemFilter {
                    current: ins.filter,
                    label: "FILTRO DE EXTRACCION [F / Clic]:",
                },
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(ug) = self.world.undergrounds.get(eid) {
            let pair = if ug.is_exit {
                self.world.find_underground_entrance(anchor, ug.dir)
            } else {
                self.world.find_underground_exit(anchor, ug.dir)
            };
            let pair_txt = match pair {
                Some((_, dist)) => format!("Conectada · Tramo {} celdas", dist),
                None => format!("Sin pareja (rango <= {})", UNDERGROUND_MAX_SPAN),
            };
            return Some(MachineUiData {
                title: "CINTA SUBTERRANEA".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(ug.dir)),
                state_badge: if pair.is_some() {
                    "TUNEL OK".to_string()
                } else {
                    "ABIERTA".to_string()
                },
                state_col: if pair.is_some() { 0x35F29B } else { 0xF5B841 },
                progress: ug.progress.clamp(0.0, 1.0),
                detail_a: pair_txt,
                detail_b: format!(
                    "Carga: {}",
                    ug.item.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                control: MachineControlKind::UndergroundMode {
                    is_exit: ug.is_exit,
                },
                collectable_count: ug.item.is_some() as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(sp) = self.world.splitters.get(eid) {
            return Some(MachineUiData {
                title: "SPLITTER LOGISTICO".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(sp.dir)),
                state_badge: if sp.buffer.is_some() {
                    "RETENIDO".to_string()
                } else {
                    "ACTIVO".to_string()
                },
                state_col: if sp.buffer.is_some() {
                    0xF5B841
                } else {
                    0x35F29B
                },
                progress: (sp.rr_index as f32) / 3.0,
                detail_a: format!(
                    "Buffer interno: {}",
                    sp.buffer.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                detail_b: "Cinta 120 items/min · 3 bocas".to_string(),
                control: MachineControlKind::ItemFilter {
                    current: sp.filter_left,
                    label: "FILTRO SALIDA IZQUIERDA [F]:",
                },
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(sm) = self.world.smelters.get(eid) {
            let jammed = sm.output_plates >= 8;
            let working = sm.timer > 0.001 && !jammed;
            let prod_lbl = sm.current_output_item().short_es();
            return Some(MachineUiData {
                title: "FUNDICION 2x2".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(sm.dir)),
                state_badge: if jammed {
                    "SATURADA".to_string()
                } else if working {
                    "COLADA".to_string()
                } else {
                    "ESPERA".to_string()
                },
                state_col: if jammed {
                    0xFF525E
                } else if working {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: (sm.timer / sm.craft_time.max(0.01)).clamp(0.0, 1.0),
                detail_a: format!(
                    "Mena: {}/8 | {}: {}/8",
                    sm.input_ore, prod_lbl, sm.output_plates
                ),
                detail_b: format!(
                    "Modo {} · {:.0}/min",
                    sm.mode.label_es(),
                    60.0 / sm.craft_time.max(0.05)
                ),
                control: MachineControlKind::SmelterMode { current: sm.mode },
                collectable_count: sm.output_plates as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(m) = self.world.miners.get(eid) {
            let vein = self.world.resource_at(anchor.x, anchor.y);
            let has_vein = !self.world.require_veins || vein.is_some();
            let jammed = has_vein && m.timer >= m.interval * 0.99;
            let ore_lbl = vein.unwrap_or(m.output).label_es();
            return Some(MachineUiData {
                title: "MINERO DE PERCUSION".to_string(),
                coords: format!("[{}, {}] · Boca {}", anchor.x, anchor.y, dir_es(m.dir)),
                state_badge: if !has_vein {
                    "SIN VETA".to_string()
                } else if jammed {
                    "ATASCO".to_string()
                } else {
                    "OK".to_string()
                },
                state_col: if !has_vein || jammed {
                    0xFF525E
                } else {
                    0x35F29B
                },
                progress: if has_vein {
                    (m.timer / m.interval.max(0.01)).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                detail_a: if has_vein {
                    format!("Extrayendo {}", ore_lbl)
                } else {
                    "Sin veta mineral bajo cabezal".to_string()
                },
                detail_b: format!("Cadencia: {:.1} mena/min", 60.0 / m.interval.max(0.05)),
                control: MachineControlKind::None,
                collectable_count: 0,
                rotatable: true,
                demolishable: true,
            });
        }
        if let Some(silo) = self.world.silos.get(eid) {
            let tot = silo.total();
            return Some(MachineUiData {
                title: "SILO MULTI-RECURSO".to_string(),
                coords: format!("[{}, {}] · 4 bocas E/S", anchor.x, anchor.y),
                state_badge: "ACTIVO".to_string(),
                state_col: 0x35F29B,
                progress: ((tot as f32) / 100.0).clamp(0.0, 1.0),
                detail_a: format!(
                    "Fe: {} | Cu: {} | Mod: {} | Carb: {}",
                    silo.plate_count,
                    silo.count_of(ItemType::CopperPlate),
                    silo.count_of(ItemType::Circuit),
                    silo.count_of(ItemType::Coal)
                ),
                detail_b: format!(
                    "Bob: {} | Eng: {} | Mena: {}",
                    silo.count_of(ItemType::CopperWire),
                    silo.count_of(ItemType::IronGear),
                    silo.ore_count + silo.count_of(ItemType::CopperOre)
                ),
                control: MachineControlKind::SiloCollect { total_items: tot },
                collectable_count: tot,
                rotatable: false,
                demolishable: true,
            });
        }
        if let Some(b) = self.world.belts.get(eid) {
            let jammed = b.item.is_some() && b.progress >= 0.96;
            return Some(MachineUiData {
                title: "CINTA TRANSPORTADORA".to_string(),
                coords: format!("[{}, {}] · Hacia {}", anchor.x, anchor.y, dir_es(b.dir)),
                state_badge: if jammed {
                    "DETENIDA".to_string()
                } else {
                    "FLUIDA".to_string()
                },
                state_col: if jammed { 0xFF525E } else { 0x35F29B },
                progress: b.progress.clamp(0.0, 1.0),
                detail_a: format!(
                    "Carga: {}",
                    b.item.map(|it| it.short_es()).unwrap_or("Libre")
                ),
                detail_b: "Velocidad nominal: 120 items/min".to_string(),
                control: MachineControlKind::None,
                collectable_count: b.item.is_some() as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        if self.world.power_poles.get(eid).is_some() {
            let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
            let (cap, dem, peak, tripped) = net
                .map(|n| (n.capacity_mw, n.demand_mw, n.peak_mw, n.tripped))
                .unwrap_or((0.0, 0.0, 0.0, false));
            let ratio = if cap > 0.01 {
                (dem / cap).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return Some(MachineUiData {
                title: "POSTE ELECTRICO 3D".to_string(),
                coords: format!("[{}, {}] · Zona 7x7", anchor.x, anchor.y),
                state_badge: if tripped {
                    "DISYUNTOR!".to_string()
                } else if cap > 0.01 {
                    "EN LINEA".to_string()
                } else {
                    "SIN GEN".to_string()
                },
                state_col: if tripped {
                    0xFF525E
                } else if cap > 0.01 {
                    0x35F29B
                } else {
                    0xF5B841
                },
                progress: ratio,
                detail_a: format!("Red: {:.1} / {:.1} MW activos", dem, cap),
                detail_b: format!("Demanda pico conectada: {:.1} MW", peak),
                control: MachineControlKind::PowerNode {
                    tripped,
                    is_coal_gen: false,
                    coal_count: 0,
                    backpack_coal: self.world.backpack.get(ItemType::Coal),
                },
                collectable_count: 0,
                rotatable: false,
                demolishable: true,
            });
        }
        if let Some(cg) = self.world.coal_generators.get(eid) {
            let net = self.world.power_network_info_at_cell(anchor.x, anchor.y);
            let (cap, dem, tripped) = net
                .map(|n| (n.capacity_mw, n.demand_mw, n.tripped))
                .unwrap_or((0.0, 0.0, false));
            let status = crate::generator_status::inspect(&self.world, eid)?;
            return Some(MachineUiData {
                title: "GENERADOR TERMICO 2x2".to_string(),
                coords: format!("[{}, {}] · {}", anchor.x, anchor.y, dir_es(cg.dir)),
                state_badge: status.state.label().to_string(),
                state_col: match status.state {
                    crate::generator_status::GeneratorState::Paused => 0x7B828C,
                    crate::generator_status::GeneratorState::Tripped => 0xFF525E,
                    _ if status.state.is_alarm() => 0xF5B841,
                    _ => 0x35F29B,
                },
                progress: cg.burn_progress(COAL_GEN_BURN_TIME),
                detail_a: format!(
                    "Carbon {}/{} · Madera {}/{}",
                    cg.coal, COAL_GEN_MAX_COAL, cg.wood, COAL_GEN_MAX_WOOD
                ),
                detail_b: format!(
                    "Red: {:.1} / {:.1} MW · brasa {:.1}s",
                    dem, cap, cg.burn_timer
                ),
                control: MachineControlKind::PowerNode {
                    tripped,
                    is_coal_gen: true,
                    coal_count: cg.coal,
                    backpack_coal: self.world.backpack.get(ItemType::Coal),
                },
                collectable_count: cg.coal as u32,
                rotatable: true,
                demolishable: true,
            });
        }
        None
    }

    pub fn selected_entity_id(&self) -> Option<autofact_core::EntityId> {
        self.selected_cell
            .and_then(|(x, y)| self.world.entity_at(x, y))
    }
    pub fn selected_project(&self) -> Option<TechId> {
        if let Some(id) = self.selected_entity_id() {
            return self.world.labs.get(id).and_then(|l| l.project);
        }
        self.world.research.active_tech
    }
    pub fn clear_selected_project(&mut self) {
        if let Some(id) = self.selected_entity_id() {
            self.world.set_lab_project(id, None);
        } else {
            self.world.research.active_tech = None;
            self.world.pod_lab.timer = 0.0;
        }
    }

    pub fn selected_depot(&self) -> Option<autofact_core::EntityId> {
        self.selected_cell
            .and_then(|(x, y)| self.world.depot_at(x, y))
    }

    pub fn status_text(&self) -> &str {
        &self.status
    }
}
