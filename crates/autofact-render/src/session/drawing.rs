//! Session: drawing responsibility.
use super::*;

impl Session {
    pub(crate) fn compute_ghost(&self) -> Option<GhostSpec> {
        match self.tool {
            Tool::Inspect => None,
            Tool::Build(kind) => {
                let anchor = self.placement_anchor(kind.footprint())?;
                let valid = self
                    .world
                    .can_build(kind, anchor.x, anchor.y, self.build_dir, self.build_mode)
                    .is_ok();
                Some(GhostSpec::Build {
                    kind,
                    anchor,
                    dir: self.build_dir,
                    valid,
                })
            }
            Tool::Slab => {
                let (cx, cy) = self.hover_cell?;
                let pos = Position { x: cx, y: cy };
                let already_paved = self.world.has_slab(cx, cy);
                let valid = self.world.can_place_slab(cx, cy, self.build_mode).is_ok();
                Some(GhostSpec::Slab {
                    anchor: pos,
                    valid,
                    already_paved,
                })
            }
            Tool::Demolish => {
                let (cx, cy) = self.hover_cell?;
                if let Some(id) = self.world.entity_at(cx, cy) {
                    let anchor = self
                        .world
                        .positions
                        .get(id)
                        .copied()
                        .unwrap_or(Position { x: cx, y: cy });
                    let fp = self.world.footprint_of(id);
                    Some(GhostSpec::Demolish {
                        anchor,
                        fp,
                        has_target: true,
                    })
                } else {
                    Some(GhostSpec::Demolish {
                        anchor: Position { x: cx, y: cy },
                        fp: Footprint::ONE,
                        has_target: self.world.has_slab(cx, cy),
                    })
                }
            }
        }
    }

    /// Renderiza el mundo completo + previsualización *ghost* + personaje + HUD + hotbar.
    pub fn render(
        &mut self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        sprites: &Sprites,
        palette: &Palette,
    ) {
        let key = (
            self.cam.x.to_bits(),
            self.cam.y.to_bits(),
            self.cam.zoom.to_bits(),
            self.world.resources.len(),
            width,
            height,
        );
        let need_len = width * height;
        if self.bg_cache_key != Some(key) || self.bg_cache.len() != need_len {
            self.bg_cache.resize(need_len, palette.bg);
            self.bg_cache.fill(palette.bg);
            draw::draw_ground(
                &mut self.bg_cache,
                &self.world,
                sprites,
                &self.cam,
                width,
                height,
            );
            draw::draw_resources(
                &mut self.bg_cache,
                &self.world,
                sprites,
                &self.cam,
                width,
                height,
            );
            draw::draw_grid_lines(&mut self.bg_cache, &self.cam, width, height);
            self.bg_cache_key = Some(key);
        }
        buffer[..need_len].copy_from_slice(&self.bg_cache);

        if self.tool == Tool::Inspect {
            draw::draw_hover_reticle(
                buffer,
                &self.world,
                &self.cam,
                self.hover_cell,
                width,
                height,
            );
        }

        draw::draw_world(
            buffer,
            &self.world,
            sprites,
            &self.cam,
            &self.vfx,
            self.sim_time,
            width,
            height,
        );

        draw::draw_machine_lamps(buffer, &self.world, &self.cam, self.paused, width, height);

        if let Some(ghost) = self.compute_ghost() {
            draw::draw_ghost(
                buffer,
                sprites,
                &self.cam,
                ghost,
                self.sim_time,
                width,
                height,
            );
        }

        let speed_norm = (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0);
        let pose = EngineerPose {
            x: self.player_x,
            y: self.player_y,
            angle: self.player_angle,
            walk_phase: self.walk_phase,
            speed_norm,
            sim_time: self.sim_time,
        };
        draw::draw_player(buffer, sprites, pose, &self.cam, width, height);
        if let Some([x, y, angle, walk_phase]) = self.remote_engineer {
            draw::draw_player(
                buffer,
                sprites,
                EngineerPose {
                    x,
                    y,
                    angle,
                    walk_phase,
                    speed_norm: 0.7,
                    sim_time: self.sim_time,
                },
                &self.cam,
                width,
                height,
            );
        }
        draw::draw_vfx(buffer, &self.vfx, &self.cam, width, height);

        let hover_info = self.compute_hover_label();

        if self.canvas_hotbar_enabled {
            let stats = self.build_hud_stats(hover_info);
            hud::draw_hud(buffer, width, height, &self.hud, &stats, sprites);
            if let Some(ui) = self.compute_machine_ui() {
                hud::draw_machine_ui(buffer, width, height, &ui);
            }
        }
    }

    pub(crate) fn build_hud_stats(&self, hover_info: String) -> HudStats {
        let pgx = (self.player_x / CELL as f32).floor() as i32;
        let pgy = (self.player_y / CELL as f32).floor() as i32;
        let (power_line, power_tripped) = self.power_hud_line();
        HudStats {
            fps: self.fps,
            entities: self.world.entities.alive,
            plates_in_silos: self.world.total_plates_in_silos(),
            copper_in_silos: self.world.total_item_in_silos(ItemType::CopperPlate),
            circuits_in_silos: self.world.total_item_in_silos(ItemType::Circuit),
            coal_in_silos: self.world.total_item_in_silos(ItemType::Coal),
            plates_per_min: self.plates_per_min,
            ore_in_silos: self.world.total_ore_in_silos(),
            bag_plates: self.world.backpack.get(ItemType::Plate),
            bag_copper: self.world.backpack.get(ItemType::CopperPlate),
            bag_circuits: self.world.backpack.get(ItemType::Circuit),
            bag_coal: self.world.backpack.get(ItemType::Coal),
            avail_plates: self.world.available_for_build(ItemType::Plate),
            avail_copper: self.world.available_for_build(ItemType::CopperPlate),
            logistic_net: self.world.logistic_network_unlocked,
            lab_unlocked: self.world.research.is_unlocked(TechId::ModularLabs),
            planet_seed: self.world.planet_seed,
            explored_chunks: self.world.explored_chunk_count() as u32,
            on_slab: self.world.has_slab(pgx, pgy),
            power_line,
            power_tripped,
            research_line: self.research_hud_line(),
            goal_reached: self.goal_reached,
            tool: self.tool,
            build_dir: self.build_dir,
            build_mode: self.build_mode,
            zoom: self.cam.zoom,
            hover_info,
            paused: self.paused,
            solar_label: self.compute_solar_label(),
            status: self.status.clone(),
        }
    }

    /// Etiqueta compacta del reloj solar para el HUD de escritorio y depuración.
    pub fn compute_solar_label(&self) -> String {
        let (_, _, hours, _) = self.solar_state();
        let hh = (hours.floor() as u32) % 24;
        let mm = ((hours.fract() * 60.0).floor() as u32) % 60;
        match self.solar_mode {
            SolarMode::AutoCycle => format!("SOL {:02}:{:02} AUTO [L]", hh, mm),
            SolarMode::FixedDay => "DIA FIJO [L]".to_string(),
            SolarMode::FixedNight => "NOCHE FIJA [L]".to_string(),
        }
    }

    /// Dibuja únicamente el HUD vectorial sobre un buffer transparente `0x00000000`
    /// para superposición acelerada por GPU en el cliente nativo OpenGL 3.3 Core.
    pub fn render_hud_only(
        &self,
        buffer: &mut [u32],
        width: usize,
        height: usize,
        sprites: &Sprites,
    ) {
        let stats = self.build_hud_stats(self.compute_hover_label());
        hud::draw_hud(buffer, width, height, &self.hud, &stats, sprites);
        if self.hud.mode != HudMode::Minimal {
            let mut mm = [0u8; MINIMAP_W * MINIMAP_H];
            self.pack_minimap(&mut mm);
            let (mm_x0, mm_y0) = self.minimap_origin();
            let step_f = MINIMAP_CELL_STEP as f32;
            let p_col = ((self.player_x / CELL as f32) - mm_x0 as f32) / step_f;
            let p_row = ((self.player_y / CELL as f32) - mm_y0 as f32) / step_f;
            let c_col = (((self.cam.x + width as f32 * 0.5 / self.cam.zoom.max(0.1))
                / CELL as f32)
                - mm_x0 as f32)
                / step_f;
            let c_row = (((self.cam.y + height as f32 * 0.5 / self.cam.zoom.max(0.1))
                / CELL as f32)
                - mm_y0 as f32)
                / step_f;
            hud::draw_minimap_overlay(
                buffer, width, height, &mm, MINIMAP_W, MINIMAP_H, p_col, p_row, c_col, c_row,
            );
        }
        if let Some(ui) = self.compute_machine_ui() {
            hud::draw_machine_ui(buffer, width, height, &ui);
        }
    }

    /// Genera la etiqueta diagnóstica contextual de la celda bajo el cursor (1:1 en CPU, OpenGL 3.3 y WebGL2).
    pub fn compute_hover_label(&self) -> String {
        match self.hover_cell {
            Some((cx, cy)) => {
                // 1) Cápsula de evacuación estrellada `EV-07` al Oeste (`(-4..-1, 8..11)`)
                if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
                    return "EV-07 · Baliza SOS activa · Desviada del rumbo · Escala producción para triangular a la tripulación".to_string();
                }

                let detail = if let Some(mid) = self.world.miner_at(cx, cy) {
                    if let Some(m) = self.world.miners.get(mid) {
                        let vein_opt = self.world.resource_at(cx, cy);
                        let has_vein = !self.world.require_veins || vein_opt.is_some();
                        if has_vein {
                            let pct = ((m.timer / m.interval.max(0.01)) * 100.0).clamp(0.0, 100.0);
                            let rate = 60.0 / m.interval.max(0.05);
                            let ore_name = vein_opt.unwrap_or(m.output).short_es();
                            Some(format!(
                                "Minero {} · {} {:.0}/min ({:.0}%)",
                                dir_es(m.dir),
                                ore_name,
                                rate,
                                pct
                            ))
                        } else {
                            Some(format!("Minero {} · SIN VETA (inactivo)", dir_es(m.dir)))
                        }
                    } else {
                        Some("Minero".to_string())
                    }
                } else if let Some(smid) = self.world.smelter_at(cx, cy) {
                    if let Some(sm) = self.world.smelters.get(smid) {
                        let rate = 60.0 / sm.craft_time.max(0.05);
                        let prod = sm.current_output_item().short_es();
                        if sm.timer > 0.001 {
                            let pct =
                                ((sm.timer / sm.craft_time.max(0.01)) * 100.0).clamp(0.0, 100.0);
                            Some(format!(
                                "Fundición 2×2 {} [{}] · {} {:.0}% · Mena:{} Sal:{} ({:.0}/min)",
                                dir_es(sm.dir),
                                sm.mode.label_es(),
                                prod,
                                pct,
                                sm.input_ore,
                                sm.output_plates,
                                rate
                            ))
                        } else {
                            Some(format!(
                                "Fundición 2×2 {} [{}] · Espera · Mena:{} Sal:{} ({:.0}/min)",
                                dir_es(sm.dir),
                                sm.mode.label_es(),
                                sm.input_ore,
                                sm.output_plates,
                                rate
                            ))
                        }
                    } else {
                        Some("Fundición 2×2".to_string())
                    }
                } else if let Some(aid) = self.world.assembler_at(cx, cy) {
                    if let Some(asm) = self.world.assemblers.get(aid) {
                        let def = asm.recipe.def();
                        let pct =
                            ((asm.timer / def.craft_time.max(0.01)) * 100.0).clamp(0.0, 100.0);
                        Some(format!(
                            "Ensambladora Mk.{} {} · {} ({:.0}%) · Sal: {}/6 [Clic Izq / F]",
                            asm.tier,
                            dir_es(asm.dir),
                            def.name_es,
                            pct,
                            asm.out_count
                        ))
                    } else {
                        Some("Ensambladora CNC".to_string())
                    }
                } else if let Some(lid) = self.world.lab_at(cx, cy) {
                    if let Some(lab) = self.world.labs.get(lid) {
                        Some(format!(
                            "Laboratorio 2x2 · Módulos: {}/{} [Clic Izq / T]",
                            lab.modules, LAB_MAX_MODULES
                        ))
                    } else {
                        Some("Laboratorio 2x2".to_string())
                    }
                } else if self.world.power_pole_at(cx, cy).is_some() {
                    if let Some(net) = self.world.power_network_info_at_cell(cx, cy) {
                        if net.tripped {
                            Some(format!(
                                "Poste Eléctrico · ¡DISYUNTOR SALTADO! ({:.1}/{:.1} MW) [E]",
                                net.demand_mw, net.capacity_mw
                            ))
                        } else {
                            Some(format!(
                                "Poste Eléctrico · Red {:.1}/{:.1} MW · Zona 7×7",
                                net.demand_mw, net.capacity_mw
                            ))
                        }
                    } else {
                        Some("Poste Eléctrico 3D · Zona 7×7".to_string())
                    }
                } else if let Some(gid) = self.world.coal_generator_at(cx, cy) {
                    if let Some(cg) = self.world.coal_generators.get(gid) {
                        Some(format!(
                            "Generador Térmico 2x2 · Carbón: {}/{} (+{:.0} MW) [Clic Izq]",
                            cg.coal, COAL_GEN_MAX_COAL, COAL_GEN_OUTPUT_MW
                        ))
                    } else {
                        Some("Generador Térmico 2x2".to_string())
                    }
                } else if let Some(spid) = self.world.splitter_at(cx, cy) {
                    if let Some(sp) = self.world.splitters.get(spid) {
                        let buf_txt = sp.buffer.map(|it| it.short_es()).unwrap_or("Libre");
                        let flt_txt = match sp.filter_left {
                            None => "1:1:1".to_string(),
                            Some(it) => format!("Izq:{}", it.short_es()),
                        };
                        Some(format!(
                            "Splitter {} · {} · Buffer: {} [Clic Izq]",
                            dir_es(sp.dir),
                            flt_txt,
                            buf_txt
                        ))
                    } else {
                        Some("Splitter".to_string())
                    }
                } else if let Some(uid) = self.world.underground_at(cx, cy) {
                    if let Some(ug) = self.world.undergrounds.get(uid) {
                        let mode_t = if ug.is_exit {
                            "Salida ↑"
                        } else {
                            "Entrada ↓"
                        };
                        Some(format!(
                            "Subterránea {} ({}) · Clic Izq para configurar",
                            dir_es(ug.dir),
                            mode_t
                        ))
                    } else {
                        Some("Cinta Subterránea".to_string())
                    }
                } else if let Some(iid) = self.world.inserter_at(cx, cy) {
                    if let Some(ins) = self.world.inserters.get(iid) {
                        let flt = ins.filter.map(|it| it.short_es()).unwrap_or("Todo");
                        Some(format!(
                            "Brazo 3D {} · Filtro: {} [Clic Izq / F]",
                            dir_es(ins.dir),
                            flt
                        ))
                    } else {
                        Some("Brazo Insertador".to_string())
                    }
                } else if let Some(bid) = self.world.belt_at(cx, cy) {
                    if let Some(b) = self.world.belts.get(bid) {
                        let item_txt = match b.item {
                            Some(it) => {
                                format!(
                                    "{} {:.0}%",
                                    it.short_es(),
                                    (b.progress * 100.0).clamp(0.0, 100.0)
                                )
                            }
                            None => "Libre".to_string(),
                        };
                        Some(format!("Cinta {} · {}", dir_es(b.dir), item_txt))
                    } else {
                        Some("Cinta".to_string())
                    }
                } else if let Some(sid) = self.world.silo_at(cx, cy) {
                    if let Some(s) = self.world.silos.get(sid) {
                        Some(format!(
                            "Silo · Fe:{} Cu:{} Mod:{} [G recoger]",
                            s.plate_count,
                            s.count_of(ItemType::CopperPlate),
                            s.count_of(ItemType::Circuit)
                        ))
                    } else {
                        Some("Silo".to_string())
                    }
                } else {
                    None
                };

                let vein = self.world.resource_at(cx, cy).map(|v| match v {
                    ItemType::CopperOre => "Veta de Malaquita/Cobre [Cu]",
                    ItemType::Coal => "Veta de Carbón Antracita [Carb]",
                    _ => "Veta de Hierro [Fe]",
                });
                let prop_desc = self.world.prop_at_cell(cx, cy).map(|p| match p.kind {
                    PropKind::XenoTree => "Xeno-Árbol · Láser [Q/V]: +4 Xeno-Madera",
                    PropKind::BioShrub => "Matorral Alienígena · Láser [Q/V]: +2 Xeno-Madera",
                    PropKind::RockOutcrop => "Afloramiento · Láser [Q/V]: +1 Mena Fe",
                    PropKind::MineralBoulder => {
                        "Peñasco Rico · Láser [Q/V]: +3 Mena Fe, +2 Mena Cu, +2 Carbón"
                    }
                    PropKind::OrbitalWreck => {
                        "Resto Orbital EV · Láser [Q/V]: +Placas, +Engranajes y +Bobinas"
                    }
                });
                let surface_tag = if self.world.has_slab(cx, cy) {
                    "Losa FICSIT (+35%)"
                } else {
                    self.world.biome_at(cx, cy).label_es()
                };
                let base = match (detail, vein, prop_desc) {
                    (Some(b), _, _) => format!("({}, {}) · {}", cx, cy, b),
                    (None, Some(v), _) => {
                        format!(
                            "({}, {}) · {} · Quedan {} · Láser o extractor",
                            cx,
                            cy,
                            v,
                            self.world.vein_remaining(cx, cy)
                        )
                    }
                    (None, None, Some(pr)) => format!("({}, {}) · {}", cx, cy, pr),
                    (None, None, None) => format!("({}, {}) · {}", cx, cy, surface_tag),
                };

                if let Tool::Build(kind) = self.tool {
                    if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                        if let Err(err) = self.world.can_build(
                            kind,
                            anchor.x,
                            anchor.y,
                            self.build_dir,
                            self.build_mode,
                        ) {
                            let src_lbl = if self.world.logistic_network_unlocked {
                                "Red"
                            } else {
                                "Mochila"
                            };
                            let hint = match err {
                                PlaceError::Occupied(_) => "ocupado".to_string(),
                                PlaceError::BlockedByProp(_) => "usar Láser [Q]".to_string(),
                                PlaceError::MissingResourceVein => "requiere veta".to_string(),
                                PlaceError::CannotPaveVein => "veta activa".to_string(),
                                PlaceError::ReservedByPod => "zona EV-07".to_string(),
                                PlaceError::TechLocked(tech) => {
                                    format!("bloqueado [T: {}]", tech.def().short_es)
                                }
                                PlaceError::InsufficientPlates { needed, available } => {
                                    format!("{} Fe {}/{} [G]", src_lbl, available, needed)
                                }
                                PlaceError::InsufficientResource {
                                    item,
                                    needed,
                                    available,
                                } => format!(
                                    "{} {} {}/{} [G]",
                                    src_lbl,
                                    item.short_es(),
                                    available,
                                    needed
                                ),
                            };
                            format!("{} · {}", base, hint)
                        } else if self.build_mode == BuildMode::Cost {
                            format!("{} · listo (-{})", base, kind.cost_badge_es())
                        } else {
                            format!("{} · listo", base)
                        }
                    } else {
                        base
                    }
                } else {
                    base
                }
            }
            None => String::new(),
        }
    }
}
