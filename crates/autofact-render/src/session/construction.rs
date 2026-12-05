//! Session: construction responsibility.
use super::*;

impl Session {
    /// Calcula la esquina superior-izquierda `(x, y)` de colocación centrando suavemente huellas multi-celda (`2×2`, `3×3`, `4×4`).
    pub(crate) fn placement_anchor(&self, fp: Footprint) -> Option<Position> {
        let (wx, wy) = self.hover_world?;
        let cell_f = CELL as f32;
        if fp.w >= 2 || fp.h >= 2 {
            let hw = (fp.w as f32 - 1.0) * 0.5;
            let hh = (fp.h as f32 - 1.0) * 0.5;
            Some(Position {
                x: (wx / cell_f - hw).round() as i32,
                y: (wy / cell_f - hh).round() as i32,
            })
        } else {
            Some(Position {
                x: (wx / cell_f).floor() as i32,
                y: (wy / cell_f).floor() as i32,
            })
        }
    }

    pub(crate) fn apply_hotbar_action(&mut self, action: HotbarAction) {
        match action {
            HotbarAction::SelectTool(t) => {
                self.tool = t;
                let msg = match t {
                    Tool::Inspect => "Herramienta: Cursor de inspección".to_string(),
                    Tool::Build(k) => match self.build_mode {
                        BuildMode::Sandbox => {
                            format!("Construir: {} [R para rotar]", k.label_es())
                        }
                        BuildMode::Cost => format!(
                            "Construir: {} (costo Mochila: {})",
                            k.label_es(),
                            k.cost_badge_es()
                        ),
                    },
                    Tool::Slab => match self.build_mode {
                        BuildMode::Sandbox => {
                            "Pavimentar: Losa Industrial FICSIT (+35% velocidad · Clic Der retira)".to_string()
                        }
                        BuildMode::Cost => format!(
                            "Pavimentar: Losa Industrial FICSIT (costo: {} Placa Fe · +35% velocidad)",
                            SLAB_PLATE_COST
                        ),
                    },
                    Tool::Demolish => "Herramienta: Demoler estructuras o losas".to_string(),
                };
                self.set_status(msg);
            }
            HotbarAction::Rotate => self.rotate_action(),
            HotbarAction::ToggleMode => {
                self.build_mode = self.build_mode.toggle();
                self.set_status(format!("Modo cambiado a: {}", self.build_mode.label_es()));
            }
        }
    }

    /// Pipeta contextual estilo Factorio (`Q` o clic central corto):
    /// - Sobre máquina existente: equipa su `BuildKind` + `Dir` exacta (o limpia a `Inspect` si ya estaba equipada idéntica).
    /// - Sobre veta libre: equipa `Minero`.
    /// - Sobre suelo vacío: limpia la herramienta activa y vuelve a `Inspect`.
    pub fn pipette_action(&mut self) {
        if let Some((cx, cy)) = self.hover_cell {
            if let Some(id) = self.world.entity_at(cx, cy) {
                let sampled = if let Some(b) = self.world.belts.get(id) {
                    Some((BuildKind::Belt, b.dir, true))
                } else if let Some(ug) = self.world.undergrounds.get(id) {
                    Some((BuildKind::Underground, ug.dir, true))
                } else if let Some(ins) = self.world.inserters.get(id) {
                    Some((BuildKind::Inserter, ins.dir, true))
                } else if let Some(m) = self.world.miners.get(id) {
                    Some((BuildKind::Miner, m.dir, true))
                } else if let Some(sm) = self.world.smelters.get(id) {
                    Some((BuildKind::Smelter, sm.dir, true))
                } else if let Some(asm) = self.world.assemblers.get(id) {
                    Some((BuildKind::Assembler, asm.dir, true))
                } else if let Some(lab) = self.world.labs.get(id) {
                    Some((BuildKind::Lab, lab.dir, true))
                } else if self.world.power_poles.get(id).is_some() {
                    Some((BuildKind::PowerPole, self.build_dir, false))
                } else if let Some(d) = self.world.depots.get(id) {
                    Some((BuildKind::Depot, d.dir, true))
                } else if let Some(cg) = self.world.coal_generators.get(id) {
                    Some((BuildKind::CoalGenerator, cg.dir, true))
                } else if let Some(sp) = self.world.splitters.get(id) {
                    Some((BuildKind::Splitter, sp.dir, true))
                } else if self.world.silos.get(id).is_some() {
                    Some((BuildKind::Silo, self.build_dir, false))
                } else {
                    None
                };

                if let Some((kind, ent_dir, has_dir)) = sampled {
                    if self.tool == Tool::Build(kind) && (!has_dir || self.build_dir == ent_dir) {
                        self.tool = Tool::Inspect;
                        self.emit_sfx(5);
                        self.set_status("Cursor libre [Q]");
                        return;
                    }
                    self.tool = Tool::Build(kind);
                    if has_dir {
                        self.build_dir = ent_dir;
                    }
                    let anchor = self
                        .world
                        .positions
                        .get(id)
                        .copied()
                        .unwrap_or(Position { x: cx, y: cy });
                    let fp = self.world.footprint_of(id);
                    self.vfx.trigger_wrench_fx(
                        (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                        (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                        (anchor.x, anchor.y),
                    );
                    self.emit_sfx(5);
                    let msg = if has_dir {
                        format!(
                            "Pipeta [Q]: {} · {}",
                            kind.label_es(),
                            dir_es(self.build_dir)
                        )
                    } else {
                        format!("Pipeta [Q]: {}", kind.label_es())
                    };
                    self.set_status(msg);
                    return;
                }
            } else if let Some(vein_it) = self.world.resource_at(cx, cy) {
                if self.tool == Tool::Build(BuildKind::Miner) {
                    self.tool = Tool::Inspect;
                    self.emit_sfx(5);
                    self.set_status("Cursor libre [Q]");
                } else {
                    self.tool = Tool::Build(BuildKind::Miner);
                    self.vfx.trigger_wrench_fx(
                        (cx as f32 + 0.5) * CELL as f32,
                        (cy as f32 + 0.5) * CELL as f32,
                        (cx, cy),
                    );
                    self.emit_sfx(5);
                    self.set_status(format!(
                        "Pipeta [Q]: Veta de {} -> Minero seleccionado",
                        vein_it.label_es()
                    ));
                }
                return;
            }
        }

        if self.tool != Tool::Inspect {
            self.tool = Tool::Inspect;
            self.emit_sfx(5);
            self.set_status("Cursor libre [Q]");
        } else {
            self.clear_selection();
        }
    }

    pub fn rotate_action(&mut self) {
        self.build_dir = self.build_dir.cw();
        // Si estamos en modo Cursor con una máquina seleccionada o bajo el cursor, la rotamos en el sitio
        if self.tool == Tool::Inspect {
            if let Some((cx, cy)) = self.selected_cell.or(self.hover_cell) {
                if let Some(id) = self.world.entity_at(cx, cy) {
                    let mut rotated_name: Option<(&str, Dir)> = None;
                    if let Some(b) = self.world.belts.get_mut(id) {
                        b.dir = b.dir.cw();
                        rotated_name = Some(("Cinta", b.dir));
                    } else if let Some(ug) = self.world.undergrounds.get_mut(id) {
                        ug.dir = ug.dir.cw();
                        rotated_name = Some(("Cinta Subterránea", ug.dir));
                    } else if let Some(ins) = self.world.inserters.get_mut(id) {
                        ins.dir = ins.dir.cw();
                        rotated_name = Some(("Brazo Insertador", ins.dir));
                    } else if let Some(m) = self.world.miners.get_mut(id) {
                        m.dir = m.dir.cw();
                        rotated_name = Some(("Minero", m.dir));
                    } else if let Some(sm) = self.world.smelters.get_mut(id) {
                        sm.dir = sm.dir.cw();
                        rotated_name = Some(("Fundición 2x2", sm.dir));
                    } else if let Some(asm) = self.world.assemblers.get_mut(id) {
                        asm.dir = asm.dir.cw();
                        rotated_name = Some(("Ensambladora CNC", asm.dir));
                    } else if let Some(lab) = self.world.labs.get_mut(id) {
                        lab.dir = lab.dir.cw();
                        rotated_name = Some(("Laboratorio 2x2", lab.dir));
                    } else if let Some(cg) = self.world.coal_generators.get_mut(id) {
                        cg.dir = cg.dir.cw();
                        rotated_name = Some(("Generador Térmico", cg.dir));
                    } else if let Some(sp) = self.world.splitters.get_mut(id) {
                        sp.dir = sp.dir.cw();
                        rotated_name = Some(("Divisor", sp.dir));
                    }
                    if let Some((name, new_d)) = rotated_name {
                        let anchor = self
                            .world
                            .positions
                            .get(id)
                            .copied()
                            .unwrap_or(Position { x: cx, y: cy });
                        let fp = self.world.footprint_of(id);
                        self.vfx.trigger_wrench_fx(
                            (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                            (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                            (anchor.x, anchor.y),
                        );
                        self.emit_sfx(6);
                        self.build_dir = new_d;
                        self.set_status(format!("{} rotado hacia {}", name, dir_es(new_d)));
                        return;
                    }
                }
            }
        }
        self.emit_sfx(6);
        self.set_status(format!("Orientación: {}", dir_es(self.build_dir)));
    }

    pub(crate) fn format_place_error(&self, err: PlaceError) -> String {
        match err {
            PlaceError::Occupied(_) => "Espacio ocupado por otra estructura".to_string(),
            PlaceError::ReservedByPod => {
                "Área de la cápsula EV-07 (conecta cintas en x=0, y=9..10 apuntando al Oeste)"
                    .to_string()
            }
            PlaceError::BlockedByProp(pk) => format!(
                "Usa el Láser Extractor [Q] (mantener clic) o [V] para recolectar '{}'",
                pk.label_es()
            ),
            PlaceError::TechLocked(tech) => format!(
                "Requiere investigar '{}' en EV-07 [T] ({} Módulos Mk.1)",
                tech.def().name_es,
                tech.def().module_cost
            ),
            PlaceError::MissingResourceVein => {
                "El Minero debe colocarse sobre una veta de mineral".to_string()
            }
            PlaceError::CannotPaveVein => {
                "No se puede pavimentar sobre una veta mineral activa".to_string()
            }
            PlaceError::InsufficientPlates { needed, available } => {
                if !self.world.logistic_network_unlocked && self.world.total_plates_in_silos() > 0 {
                    format!(
                        "Mochila: tienes {}/{} Placas Fe (hay {} en Silos -> pulsa [G] o Clic Izq para recoger!)",
                        available,
                        needed,
                        self.world.total_plates_in_silos()
                    )
                } else {
                    format!(
                        "Placas Fe insuficientes: necesitas {}, tienes {}",
                        needed, available
                    )
                }
            }
            PlaceError::InsufficientResource {
                item,
                needed,
                available,
            } => {
                let in_silos = self.world.total_item_in_silos(item);
                if !self.world.logistic_network_unlocked && in_silos > 0 {
                    format!(
                        "Mochila: {}/{} {} (hay {} en Silos -> pulsa [G] para recoger!)",
                        available,
                        needed,
                        item.short_es(),
                        in_silos
                    )
                } else {
                    format!(
                        "Material insuficiente ({}): necesitas {}, tienes {}",
                        item.label_es(),
                        needed,
                        available
                    )
                }
            }
        }
    }

    pub(crate) fn emit_build_fx(
        &mut self,
        anchor_x: i32,
        anchor_y: i32,
        fp: Footprint,
        is_demolish: bool,
    ) {
        let tx = (anchor_x as f32 + fp.w as f32 * 0.5) * CELL as f32;
        let ty = (anchor_y as f32 + fp.h as f32 * 0.5) * CELL as f32;
        let dy = ty - self.player_y;
        let dx = tx - self.player_x;
        if dx.abs() > 1.0 || dy.abs() > 1.0 {
            self.player_angle = dy.atan2(dx);
        }
        // Origen desde el guantelete derecho del ingeniero
        let side_x = -self.player_angle.sin();
        let side_y = self.player_angle.cos();
        let gx = self.player_x + self.player_angle.cos() * 9.0 + side_x * 9.0;
        let gy = self.player_y + self.player_angle.sin() * 9.0 + side_y * 9.0;
        self.vfx
            .trigger_build_fx(gx, gy, tx, ty, (anchor_x, anchor_y), is_demolish);
    }

    pub(crate) fn try_place_single(
        &mut self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        quiet_occupied: bool,
    ) {
        if !quiet_occupied {
            if let Some((hx, hy)) = self.hover_cell {
                if (-4..=-1).contains(&hx) && (8..=11).contains(&hy) {
                    self.select_at_cell(hx, hy);
                    return;
                }
            }
        }

        let prev_same_dir = match kind {
            BuildKind::Belt => self
                .world
                .belt_at(x, y)
                .and_then(|bid| self.world.belts.get(bid).map(|b| b.dir)),
            BuildKind::Underground => self
                .world
                .underground_at(x, y)
                .and_then(|uid| self.world.undergrounds.get(uid).map(|u| u.dir)),
            BuildKind::Inserter => self
                .world
                .inserter_at(x, y)
                .and_then(|iid| self.world.inserters.get(iid).map(|ins| ins.dir)),
            _ => None,
        };

        match self.world.build_structure(kind, x, y, dir, self.build_mode) {
            Ok(placed_id) => {
                if let Some(old_d) = prev_same_dir {
                    if old_d != dir {
                        self.vfx.trigger_wrench_fx(
                            (x as f32 + 0.5) * CELL as f32,
                            (y as f32 + 0.5) * CELL as f32,
                            (x, y),
                        );
                        self.emit_sfx(2);
                        self.set_status(format!(
                            "{} reorientado hacia {} (sin costo)",
                            kind.label_es(),
                            dir_es(dir)
                        ));
                    }
                } else {
                    self.emit_build_fx(x, y, kind.footprint(), false);
                    self.emit_sfx(if kind == BuildKind::Belt { 1 } else { 3 });
                    if kind != BuildKind::Belt {
                        let extra = if kind == BuildKind::Underground {
                            if self
                                .world
                                .undergrounds
                                .get(placed_id)
                                .map(|u| u.is_exit)
                                .unwrap_or(false)
                            {
                                " (Salida ↑ emparejada)"
                            } else {
                                " (Entrada ↓)"
                            }
                        } else {
                            ""
                        };
                        let msg = match self.build_mode {
                            BuildMode::Sandbox => {
                                format!(
                                    "{}{} colocado ✓ · Clic Izq para configurar",
                                    kind.label_es(),
                                    extra
                                )
                            }
                            BuildMode::Cost => format!(
                                "{}{} colocado (-{}, Mochila: {} Fe / {} Cu)",
                                kind.label_es(),
                                extra,
                                kind.cost_badge_es(),
                                self.world.backpack.get(ItemType::Plate),
                                self.world.backpack.get(ItemType::CopperPlate)
                            ),
                        };
                        self.set_status(msg);
                    }
                }
            }
            Err(PlaceError::Occupied(_)) if quiet_occupied => {}
            Err(PlaceError::Occupied(occ_id)) => {
                // Clic Izquierdo sobre una máquina ya construida abre directamente su Interfaz de Maquinaria!
                let (sx, sy) = self
                    .hover_cell
                    .filter(|&(hx, hy)| self.world.entity_at(hx, hy).is_some())
                    .or_else(|| self.world.positions.get(occ_id).map(|p| (p.x, p.y)))
                    .unwrap_or((x, y));
                self.select_at_cell(sx, sy);
                if let Some(k) = self.world.kind_of(occ_id) {
                    self.set_status(format!(
                        "Interfaz abierta: {} [{}, {}]",
                        k.label_es(),
                        sx,
                        sy
                    ));
                }
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    pub(crate) fn try_place_slab(&mut self, cx: i32, cy: i32, quiet_already: bool) {
        match self.world.place_slab(cx, cy, self.build_mode) {
            Ok(true) => {
                self.bg_cache_key = None;
                self.emit_build_fx(cx, cy, Footprint::ONE, false);
                self.emit_sfx(1);
                if !quiet_already {
                    let msg = match self.build_mode {
                        BuildMode::Sandbox => {
                            format!("Losa FICSIT colocada [{}, {}] (+35% velocidad)", cx, cy)
                        }
                        BuildMode::Cost => format!(
                            "Losa FICSIT colocada (-{} Fe · quedan {} Fe)",
                            SLAB_PLATE_COST,
                            self.world.available_for_build(ItemType::Plate)
                        ),
                    };
                    self.set_status(msg);
                }
            }
            Ok(false) => {
                if !quiet_already {
                    if let Some(eid) = self.world.entity_at(cx, cy) {
                        let (sx, sy) = self
                            .world
                            .positions
                            .get(eid)
                            .map(|p| (p.x, p.y))
                            .unwrap_or((cx, cy));
                        self.select_at_cell(sx, sy);
                    } else {
                        self.set_status(
                            "Esa celda ya tiene Losa Industrial FICSIT (Clic Der retira)",
                        );
                    }
                }
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    pub(crate) fn try_remove_slab(&mut self, cx: i32, cy: i32, quiet_empty: bool) {
        let removed = self.world.remove_slab(cx, cy, self.build_mode);
        if removed {
            self.bg_cache_key = None;
            self.emit_build_fx(cx, cy, Footprint::ONE, true);
            self.emit_sfx(4);
            if self.build_mode == BuildMode::Cost {
                self.set_status(format!(
                    "Losa FICSIT retirada (+{} Placa Fe a Mochila)",
                    SLAB_PLATE_COST
                ));
            } else {
                self.set_status("Losa FICSIT retirada ✓");
            }
        } else if !quiet_empty {
            self.set_status("No hay losa FICSIT en esa celda");
        }
    }

    pub(crate) fn perform_demolish(&mut self, cx: i32, cy: i32, quiet_empty: bool) {
        let prev_info = self.world.entity_at(cx, cy).map(|id| {
            let pos = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: cx, y: cy });
            (pos, self.world.footprint_of(id))
        });
        match self.world.demolish_at(cx, cy, self.build_mode) {
            Some((kind, refunded)) => {
                self.emit_sfx(4);
                if let Some((pos, fp)) = prev_info {
                    self.emit_build_fx(pos.x, pos.y, fp, true);
                    if self.selected_cell == Some((pos.x, pos.y)) {
                        self.selected_cell = None;
                    }
                }
                if refunded > 0 {
                    self.set_status(format!(
                        "{} demolido (+{} uds reembolsadas a Mochila)",
                        kind.label_es(),
                        refunded
                    ));
                } else {
                    self.set_status(format!("{} demolido ✓", kind.label_es()));
                }
            }
            None if self.tool == Tool::Demolish && self.world.has_slab(cx, cy) => {
                if self.world.remove_slab(cx, cy, self.build_mode) {
                    self.bg_cache_key = None;
                    self.emit_build_fx(cx, cy, Footprint::ONE, true);
                    self.emit_sfx(4);
                    if self.build_mode == BuildMode::Cost {
                        self.set_status(format!(
                            "Losa FICSIT retirada (+{} Placa Fe a Mochila)",
                            SLAB_PLATE_COST
                        ));
                    } else {
                        self.set_status("Losa FICSIT retirada ✓");
                    }
                }
            }
            None if !quiet_empty => {
                self.set_status("No hay estructura en esa celda");
            }
            None => {}
        }
    }

    pub(crate) fn handle_belt_drag(&mut self, cx: i32, cy: i32) {
        match self.last_drag_cell {
            None => {
                self.try_place_single(BuildKind::Belt, cx, cy, self.build_dir, true);
                self.last_drag_cell = Some((cx, cy));
            }
            Some((lx, ly)) if (lx, ly) == (cx, cy) => {}
            Some((mut lx, mut ly)) => {
                // Traza pasos cardinales consecutivos, sobre-orienta cintas existentes sin demoler y curva esquinas automáticamente
                let max_steps = 24;
                let mut steps = 0;
                while (lx, ly) != (cx, cy) && steps < max_steps {
                    steps += 1;
                    let dx = cx - lx;
                    let dy = cy - ly;
                    let (sx, sy, step_dir) = if dx.abs() >= dy.abs() {
                        if dx > 0 {
                            (1, 0, Dir::East)
                        } else {
                            (-1, 0, Dir::West)
                        }
                    } else if dy > 0 {
                        (0, 1, Dir::South)
                    } else {
                        (0, -1, Dir::North)
                    };

                    self.build_dir = step_dir;
                    // Orienta la cinta previa hacia la dirección de salida del trazo (auto-curva L-corner + chispas de trinquete!)
                    if let Some(prev_id) = self.world.belt_at(lx, ly) {
                        if let Some(pb) = self.world.belts.get_mut(prev_id) {
                            if pb.dir != step_dir {
                                pb.dir = step_dir;
                                self.vfx.trigger_wrench_fx(
                                    (lx as f32 + 0.5) * CELL as f32,
                                    (ly as f32 + 0.5) * CELL as f32,
                                    (lx, ly),
                                );
                                self.emit_sfx(2);
                            }
                        }
                    }

                    lx += sx;
                    ly += sy;
                    let prev_next_dir = self
                        .world
                        .belt_at(lx, ly)
                        .and_then(|bid| self.world.belts.get(bid).map(|b| b.dir));
                    match self.world.build_structure(
                        BuildKind::Belt,
                        lx,
                        ly,
                        step_dir,
                        self.build_mode,
                    ) {
                        Ok(_) => {
                            if prev_next_dir.is_some() {
                                self.vfx.trigger_wrench_fx(
                                    (lx as f32 + 0.5) * CELL as f32,
                                    (ly as f32 + 0.5) * CELL as f32,
                                    (lx, ly),
                                );
                                self.emit_sfx(2);
                            } else {
                                self.emit_build_fx(lx, ly, Footprint::ONE, false);
                                self.emit_sfx(1);
                            }
                        }
                        Err(e) if !matches!(e, PlaceError::Occupied(_)) => {
                            self.emit_sfx(7);
                            self.set_status(self.format_place_error(e));
                            break;
                        }
                        Err(_) => {}
                    }
                    self.last_drag_cell = Some((lx, ly));
                }
            }
        }
    }
}
