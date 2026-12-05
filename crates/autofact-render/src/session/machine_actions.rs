//! Session: machine actions responsibility.
use super::*;

impl Session {
    pub fn clear_selection(&mut self) {
        self.selected_cell = None;
    }

    pub fn pipette_selected(&mut self) {
        if let Some((sx, sy)) = self.selected_cell {
            let saved_hover = self.hover_cell;
            self.hover_cell = Some((sx, sy));
            self.pipette_action();
            self.hover_cell = saved_hover;
        }
    }

    pub fn demolish_selected(&mut self) {
        if let Some((sx, sy)) = self.selected_cell {
            if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) {
                self.set_status("La Cápsula EV-07 es vital para el rescate y no puede demolerse");
                return;
            }
            self.perform_demolish(sx, sy, false);
            self.selected_cell = None;
        }
    }

    pub fn select_at_cell(&mut self, cx: i32, cy: i32) {
        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
            self.selected_cell = Some((-3, 9));
            self.emit_sfx(5);
            return;
        }
        if let Some(id) = self.world.entity_at(cx, cy) {
            if let Some(&pos) = self.world.positions.get(id) {
                self.selected_cell = Some((pos.x, pos.y));
                self.emit_sfx(5);
                return;
            }
        }
        self.selected_cell = None;
    }

    /// Configura el filtro de ítem (`None` o cualquiera de las 7 variantes) del Brazo o Splitter seleccionado.
    pub fn set_selected_filter(&mut self, filter: Option<ItemType>) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
        let flt_name = match filter {
            None => "Sin filtro (Todo)",
            Some(it) => it.label_es(),
        };
        if let Some(ins) = self.world.inserters.get_mut(id) {
            ins.filter = filter;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            self.set_status(format!("Brazo Insertador · Filtro: {}", flt_name));
        } else if let Some(sp) = self.world.splitters.get_mut(id) {
            sp.filter_left = filter;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            let msg = match filter {
                None => "Splitter · Balanceo equitativo 1:1:1".to_string(),
                Some(_) => format!("Splitter · Rama izquierda filtrada a: {}", flt_name),
            };
            self.set_status(msg);
        }
    }

    /// Conmuta el modo metalúrgico (`Auto`, `Solo Fe`, `Solo Cu`) de la Fundición seleccionada.
    pub fn set_selected_smelter_mode(&mut self, mode: SmelterMode) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.smelter_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        self.world.set_smelter_mode(id, mode);
        self.vfx.trigger_wrench_fx(
            (anchor.x as f32 + 1.0) * CELL as f32,
            (anchor.y as f32 + 1.0) * CELL as f32,
            (anchor.x, anchor.y),
        );
        self.emit_sfx(6);
        self.set_status(format!("Fundición 2×2 · Modo: {}", mode.label_es()));
    }

    /// Selecciona la receta activa (`Bobina Cu`, `Engranaje Fe`, `Módulo Telemetría Mk.1`) en una Ensambladora.
    pub fn set_selected_assembler_recipe(&mut self, recipe: RecipeId) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.assembler_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        let fp = self.world.footprint_of(id);
        self.world.set_assembler_recipe(id, recipe);
        self.vfx.trigger_wrench_fx(
            (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
            (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
            (anchor.x, anchor.y),
        );
        self.emit_sfx(6);
        self.set_status(format!(
            "Ensambladora configurada: {}",
            recipe.def().name_es
        ));
    }

    /// Recoge a la Mochila los productos almacenados en la máquina/Silo actualmente seleccionado.
    pub fn collect_selected_to_backpack(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            self.collect_nearby_action();
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
        let moved = self.world.collect_entity_to_backpack(id);
        if moved > 0 {
            let anchor = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: sx, y: sy });
            let fp = self.world.footprint_of(id);
            self.vfx.trigger_wrench_fx(
                (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                (anchor.x, anchor.y),
            );
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} ítems recogidos a la Mochila (Fe: {}, Cu: {}, Mod: {})",
                moved,
                self.world.backpack.get(ItemType::Plate),
                self.world.backpack.get(ItemType::CopperPlate),
                self.world.backpack.get(ItemType::Circuit)
            ));
        } else {
            self.emit_sfx(7);
            self.set_status("No hay productos listos para recoger en esta estructura");
        }
    }

    /// Acción rápida `[G]`: recoge de la máquina/Silo seleccionado o bajo el cursor, o barre alrededor del Ingeniero.
    pub fn collect_nearby_action(&mut self) {
        if let Some((cx, cy)) = self.selected_cell.or(self.hover_cell) {
            if let Some(id) = self.world.entity_at(cx, cy) {
                let moved = self.world.collect_entity_to_backpack(id);
                if moved > 0 {
                    self.emit_sfx(3);
                    self.set_status(format!(
                        "+{} ítems recogidos a la Mochila (Fe: {}, Cu: {}, Mod: {})",
                        moved,
                        self.world.backpack.get(ItemType::Plate),
                        self.world.backpack.get(ItemType::CopperPlate),
                        self.world.backpack.get(ItemType::Circuit)
                    ));
                    return;
                }
            }
        }
        let pgx = (self.player_x / CELL as f32).floor() as i32;
        let pgy = (self.player_y / CELL as f32).floor() as i32;
        let moved = self.world.collect_nearby_to_backpack(pgx, pgy, 3);
        if moved > 0 {
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} ítems recogidos a la Mochila cerca del Ingeniero (Fe: {}, Cu: {})",
                moved,
                self.world.backpack.get(ItemType::Plate),
                self.world.backpack.get(ItemType::CopperPlate)
            ));
        } else {
            self.emit_sfx(7);
            self.set_status(
                "Acércate a un Silo/máquina o selecciónalo con Clic Izq para recoger [G]",
            );
        }
    }

    /// Conmuta entre Entrada (`false`) y Salida (`true`) en una Cinta Subterránea seleccionada.
    pub fn set_selected_underground_exit(&mut self, is_exit: bool) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.underground_at(sx, sy) else {
            return;
        };
        if let Some(ug) = self.world.undergrounds.get_mut(id) {
            ug.is_exit = is_exit;
            self.vfx.trigger_wrench_fx(
                (sx as f32 + 0.5) * CELL as f32,
                (sy as f32 + 0.5) * CELL as f32,
                (sx, sy),
            );
            self.emit_sfx(6);
            self.set_status(if is_exit {
                "Cinta Subterránea configurada como SALIDA (Subida ↑)"
            } else {
                "Cinta Subterránea configurada como ENTRADA (Bajada ↓)"
            });
        }
    }

    /// Cicla rápidamente (`F`) el filtro del Brazo/Splitter, modo de Fundición, receta de Ensambladora
    /// o Entrada/Salida de Subterránea sobre la máquina seleccionada (o bajo el cursor).
    pub fn cycle_selected_filter(&mut self) {
        let target = self.selected_cell.or(self.hover_cell);
        let Some((cx, cy)) = target else {
            return;
        };
        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
            self.selected_cell = Some((-3, 9));
            if let Some(nt) = self.world.research.cycle_active_tech() {
                self.emit_sfx(6);
                self.set_status(format!("Investigación activa: {}", nt.def().name_es));
            }
            return;
        }
        let Some(id) = self.world.entity_at(cx, cy) else {
            return;
        };
        if let Some(&pos) = self.world.positions.get(id) {
            self.selected_cell = Some((pos.x, pos.y));
        }
        if let Some(ins) = self.world.inserters.get(id) {
            let nf = ItemType::cycle_filter(ins.filter);
            self.set_selected_filter(nf);
        } else if let Some(sp) = self.world.splitters.get(id) {
            let nf = ItemType::cycle_filter(sp.filter_left);
            self.set_selected_filter(nf);
        } else if let Some(ug) = self.world.undergrounds.get(id) {
            let nx = !ug.is_exit;
            self.set_selected_underground_exit(nx);
        } else if let Some(sm) = self.world.smelters.get(id) {
            let nm = sm.mode.next();
            self.set_selected_smelter_mode(nm);
        } else if let Some(asm) = self.world.assemblers.get(id) {
            let nr = asm.recipe.next();
            self.set_selected_assembler_recipe(nr);
        } else if let Some(lab) = self.world.labs.get(id) {
            let current = lab.project;
            let next = TechId::ALL
                .into_iter()
                .filter(|&t| self.world.research.can_research(t))
                .find(|&t| current.map_or(true, |c| t.index() > c.index()))
                .or_else(|| self.world.research.next_available_tech());
            if let Some(nt) = next {
                self.world.set_lab_project(id, Some(nt));
                self.emit_sfx(6);
                self.set_status(format!("Investigación activa: {}", nt.def().name_es));
            }
        }
    }

    /// Transfiere `Carbón` (o `Xeno-Madera` auxiliar) desde la Mochila hacia el `Generador Térmico` seleccionado.
    pub fn deposit_selected_coal(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(gid) = self.world.coal_generator_at(sx, sy) else {
            return;
        };
        let had_coal = self.world.backpack.get(ItemType::Coal) > 0;
        let moved = self.world.deposit_backpack_to_generator(gid);
        if moved > 0 {
            self.emit_sfx(3);
            if had_coal {
                self.set_status(format!(
                    "+{} Carbón cargado en Generador Térmico (produce {:.0} MW · restan {} en Mochila)",
                    moved,
                    COAL_GEN_OUTPUT_MW,
                    self.world.backpack.get(ItemType::Coal)
                ));
            } else {
                self.set_status(format!(
                    "+{} Xeno-Madera cargada en Generador Térmico (produce {:.0} MW · restan {} en Mochila)",
                    moved,
                    COAL_GEN_OUTPUT_MW,
                    self.world.backpack.get(ItemType::Wood)
                ));
            }
        } else if self.world.backpack.get(ItemType::Coal) == 0
            && self.world.backpack.get(ItemType::Wood) == 0
        {
            self.emit_sfx(7);
            self.set_status(
                "No llevas Carbón ni Xeno-Madera en la Mochila (corta árboles/vetas con el Láser [Q] o pulsa [G])",
            );
        } else {
            self.emit_sfx(7);
            self.set_status(format!(
                "La tolva del Generador Térmico ya está llena ({}/{} Carbón · {}/{} Madera)",
                self.world
                    .coal_generators
                    .get(gid)
                    .map(|g| g.coal)
                    .unwrap_or(0),
                COAL_GEN_MAX_COAL,
                self.world
                    .coal_generators
                    .get(gid)
                    .map(|g| g.wood)
                    .unwrap_or(0),
                COAL_GEN_MAX_WOOD,
            ));
        }
    }

    /// Rota 90° en sentido horario la estructura actualmente seleccionada en el Panel de Maquinaria.
    pub fn rotate_selected(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.entity_at(sx, sy) else {
            return;
        };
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
        } else if let Some(d) = self.world.depots.get_mut(id) {
            d.dir = d.dir.cw();
            rotated_name = Some(("Estación de Camiones", d.dir));
        } else if let Some(cg) = self.world.coal_generators.get_mut(id) {
            cg.dir = cg.dir.cw();
            rotated_name = Some(("Generador Térmico", cg.dir));
        } else if let Some(sp) = self.world.splitters.get_mut(id) {
            sp.dir = sp.dir.cw();
            rotated_name = Some(("Splitter", sp.dir));
        }
        if let Some((name, new_d)) = rotated_name {
            let anchor = self
                .world
                .positions
                .get(id)
                .copied()
                .unwrap_or(Position { x: sx, y: sy });
            let fp = self.world.footprint_of(id);
            self.vfx.trigger_wrench_fx(
                (anchor.x as f32 + fp.w as f32 * 0.5) * CELL as f32,
                (anchor.y as f32 + fp.h as f32 * 0.5) * CELL as f32,
                (anchor.x, anchor.y),
            );
            self.emit_sfx(6);
            self.build_dir = new_d;
            self.set_status(format!("{} rotado hacia {}", name, dir_es(new_d)));
        }
    }

    pub fn apply_machine_ui_action(&mut self, action: MachineUiAction) {
        match action {
            MachineUiAction::Close => self.clear_selection(),
            MachineUiAction::SetFilter(flt) => self.set_selected_filter(flt),
            MachineUiAction::SetUndergroundExit(ex) => self.set_selected_underground_exit(ex),
            MachineUiAction::SetSmelterMode(m) => self.set_selected_smelter_mode(m),
            MachineUiAction::SetAssemblerRecipe(r) => self.set_selected_assembler_recipe(r),
            MachineUiAction::UpgradeAssemblerMk2 => self.upgrade_selected_assembler_mk2(),
            MachineUiAction::SetResearchTech(t) => self.set_research_tech(t),
            MachineUiAction::DepositResearchModules => self.deposit_selected_research_modules(),
            MachineUiAction::ResetPowerFuse => self.reset_power_fuse_action(),
            MachineUiAction::DepositCoal => self.deposit_selected_coal(),
            MachineUiAction::CollectToBackpack => self.collect_selected_to_backpack(),
            MachineUiAction::Rotate => self.rotate_selected(),
            MachineUiAction::Pipette => self.pipette_selected(),
            MachineUiAction::Demolish => self.demolish_selected(),
        }
    }
}
