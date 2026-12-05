//! Session: update responsibility.
use super::*;

impl Session {
    /// Avanza input, herramientas de construcción, cámara y simulación (`raw_dt` en segundos).
    pub fn update<S: SaveStorage>(
        &mut self,
        raw_dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
        storage: &mut S,
    ) {
        if raw_dt > 0.0001 {
            let inst_fps = (1.0 / raw_dt).clamp(1.0, 999.0);
            self.fps = self.fps * 0.90 + inst_fps * 0.10;
        }
        let dt = raw_dt.clamp(0.0, 0.10);

        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
            if self.status_timer == 0.0 {
                self.status.clear();
            }
        }

        // Sincronizar viewport y suavizar rotación/inclinación 3D (`yaw`, `pitch`)
        if (self.cam.view_w - view_w as f32).abs() > 0.5
            || (self.cam.view_h - view_h as f32).abs() > 0.5
        {
            self.cam.set_viewport(view_w as f32, view_h as f32);
        }
        if input.orbit_yaw_delta.abs() > 0.0001 || input.orbit_pitch_delta.abs() > 0.0001 {
            self.orbit_camera(input.orbit_yaw_delta, input.orbit_pitch_delta);
        }
        let ang_blend = (1.0 - (-dt * 18.0).exp()).clamp(0.18, 1.0);
        if (self.cam.yaw - self.target_yaw).abs() > 0.0002 {
            self.cam.yaw += (self.target_yaw - self.cam.yaw) * ang_blend;
        } else {
            self.cam.yaw = self.target_yaw;
        }
        if (self.cam.pitch - self.target_pitch).abs() > 0.0002 {
            self.cam.pitch = (self.cam.pitch + (self.target_pitch - self.cam.pitch) * ang_blend)
                .clamp(MIN_ORBIT_PITCH, MAX_ORBIT_PITCH);
        } else {
            self.cam.pitch = self.target_pitch;
        }

        // --- Cinemática suave 360° e inercia del ingeniero (+35% velocidad sobre Losa FICSIT!) ---
        let foot_gx_pre = (self.player_x / CELL as f32).floor() as i32;
        let foot_gy_pre = (self.player_y / CELL as f32).floor() as i32;
        let slab_mult = if self.world.has_slab(foot_gx_pre, foot_gy_pre) {
            SLAB_SPEED_MULTIPLIER
        } else {
            1.0
        };
        let eff_player_speed = PLAYER_SPEED * slab_mult;

        let (target_vx, target_vy) = if input.move_x != 0.0 || input.move_y != 0.0 {
            let len = (input.move_x * input.move_x + input.move_y * input.move_y).sqrt();
            let mag = len.min(1.0);
            let ux = input.move_x / len;
            let uy = input.move_y / len;
            let (wx_dir, wy_dir) = if self.cam.projection == Projection::Orbit3D {
                let (sy, cy) = self.cam.yaw.sin_cos();
                (ux * cy - uy * sy, ux * sy + uy * cy)
            } else {
                (ux, uy)
            };
            (
                wx_dir * eff_player_speed * mag,
                wy_dir * eff_player_speed * mag,
            )
        } else {
            (0.0, 0.0)
        };
        let accel_rate = if target_vx != 0.0 || target_vy != 0.0 {
            15.0
        } else {
            11.5
        };
        let blend_k = (dt * accel_rate).min(1.0);
        self.player_vx += (target_vx - self.player_vx) * blend_k;
        self.player_vy += (target_vy - self.player_vy) * blend_k;
        if self.player_vx.hypot(self.player_vy) < 1.5 && target_vx == 0.0 && target_vy == 0.0 {
            self.player_vx = 0.0;
            self.player_vy = 0.0;
        }

        self.player_x += self.player_vx * dt;
        self.player_y += self.player_vy * dt;

        // Empuje clásico estilo Factorio al pisar cintas transportadoras en movimiento
        if !self.paused {
            let foot_gx = (self.player_x / CELL as f32).floor() as i32;
            let foot_gy = (self.player_y / CELL as f32).floor() as i32;
            if let Some(bid) = self.world.belt_at(foot_gx, foot_gy) {
                if let Some(b) = self.world.belts.get(bid) {
                    let (bdx, bdy) = b.dir.delta();
                    self.player_x += bdx as f32 * BELT_PUSH_SPEED * dt;
                    self.player_y += bdy as f32 * BELT_PUSH_SPEED * dt;
                }
            }
        }

        // Colisión física sólida con deslizamiento suave contra fábricas grandes y la cápsula estrellada
        self.resolve_player_collisions();

        // Exploración continua por chunks `32×32` alrededor del Ingeniero
        if self.world.procedural_planet {
            let pgx = (self.player_x / CELL as f32).floor() as i32;
            let pgy = (self.player_y / CELL as f32).floor() as i32;
            self.world.ensure_chunks_around(pgx, pgy, 3);
            self.world.explore_chunks_around(pgx, pgy, 1);
            // Camera navigation is observational; only the engineer reveals fog.
        }

        let cur_spd = self.player_vx.hypot(self.player_vy);
        let speed_norm = (cur_spd / PLAYER_SPEED).clamp(0.0, 1.0);
        if speed_norm > 0.04 {
            let desired_ang = self.player_vy.atan2(self.player_vx);
            self.player_angle = lerp_angle(self.player_angle, desired_ang, (dt * 16.0).min(1.0));
            self.walk_phase =
                (self.walk_phase + dt * (5.5 + 8.5 * speed_norm)).rem_euclid(std::f32::consts::TAU);

            self.footstep_acc += dt * speed_norm * 4.2;
            if self.footstep_acc >= 1.0 {
                self.footstep_acc -= 1.0;
                let dir_x = self.player_angle.cos();
                let dir_y = self.player_angle.sin();
                self.vfx.spawn_footstep_dust(
                    self.player_x - dir_x * 6.0,
                    self.player_y - dir_y * 6.0 + 4.0,
                    dir_x,
                    dir_y,
                );
            }

            if self.player_vx.abs() >= self.player_vy.abs() {
                self.player_facing = if self.player_vx >= 0.0 {
                    Dir::East
                } else {
                    Dir::West
                };
            } else {
                self.player_facing = if self.player_vy >= 0.0 {
                    Dir::South
                } else {
                    Dir::North
                };
            }
        }

        // --- Atajos de teclado de herramientas (`Q`, `1..9`, `0`, `V`, `B`, `X`, `R`, `F`, `G`, `E`, `Esc`, `M`, `N`) ---
        if let Some(hk) = input.tool_hotkey {
            let chosen = match hk {
                0 => Some(Tool::Inspect),
                1 => Some(Tool::Build(BuildKind::Belt)),
                2 => Some(Tool::Build(BuildKind::Underground)),
                3 => Some(Tool::Build(BuildKind::Inserter)),
                4 => Some(Tool::Build(BuildKind::Splitter)),
                5 => Some(Tool::Build(BuildKind::Miner)),
                6 => Some(Tool::Build(BuildKind::Smelter)),
                7 => Some(Tool::Build(BuildKind::Assembler)),
                8 => Some(Tool::Build(BuildKind::Silo)),
                9 => Some(Tool::Build(BuildKind::Lab)),
                10 => Some(Tool::Build(BuildKind::PowerPole)),
                11 => Some(Tool::Build(BuildKind::CoalGenerator)),
                14 => Some(Tool::Build(BuildKind::Depot)),
                12 => Some(Tool::Slab),
                13 => Some(Tool::Demolish),
                _ => None,
            };
            if let Some(t) = chosen {
                self.apply_hotbar_action(HotbarAction::SelectTool(t));
            }
        }
        if input.rotate_pressed {
            self.rotate_action();
        }
        if input.cycle_filter_pressed {
            self.cycle_selected_filter();
        }
        if input.collect_pressed {
            self.collect_nearby_action();
        }
        if input.tech_tree_pressed {
            self.toggle_tech_tree_ui();
        }
        if input.reset_fuse_pressed {
            self.reset_power_fuse_action();
        }
        if input.escape_pressed {
            if self.selected_cell.is_some() {
                self.clear_selection();
                self.emit_sfx(5);
            } else if self.tool != Tool::Inspect {
                self.tool = Tool::Inspect;
                self.emit_sfx(5);
                self.set_status("Cursor libre [Esc]");
            }
        }
        if input.toggle_mode_pressed {
            self.apply_hotbar_action(HotbarAction::ToggleMode);
        }
        if input.new_starter_pressed {
            self.start_new_progression(view_w, view_h);
        }

        // --- Cursor y coordenadas de mundo ---
        let hotbar_on = self.canvas_hotbar_enabled;
        let has_machine_panel = hotbar_on && self.selected_cell.is_some();
        let over_ui = move |mx: f32, my: f32| {
            hotbar_on
                && (is_over_hotbar(mx, my, view_w, view_h)
                    || is_over_machine_ui(mx, my, view_w, view_h, has_machine_panel))
        };
        self.mouse_screen = input.mouse_pos;
        if let Some((mx, my)) = input.mouse_pos {
            if over_ui(mx, my) {
                self.hover_cell = None;
                self.hover_world = None;
            } else {
                self.hover_world = Some(self.cam.screen_to_world(mx, my));
                self.hover_cell = Some(self.cam.screen_to_cell(mx, my, CELL as f32));
            }
        } else {
            self.hover_cell = None;
            self.hover_world = None;
        }
        if input.pipette_pressed {
            self.pipette_action();
        }

        // --- Zoom libre suave anclado al cursor / pellizco (`0.38x` orbital .. `4.50x` macro 3D) ---
        if input.scroll_y.abs() > 0.001 {
            let (mxp, myp) = input
                .mouse_pos
                .unwrap_or((view_w as f32 * 0.5, view_h as f32 * 0.5));
            let factor = (1.0 + input.scroll_y * 0.13).clamp(0.75, 1.32);
            self.target_zoom = (self.target_zoom * factor).clamp(0.38, 4.50);
            self.zoom_anchor = (mxp, myp);
        }
        if (self.cam.zoom - self.target_zoom).abs() > 0.0005 {
            let (ax, ay) = self.zoom_anchor;
            let (world_x, world_y) = self.cam.screen_to_world(ax, ay);
            let z_blend = (1.0 - (-dt * 18.0).exp()).clamp(0.15, 1.0);
            self.cam.zoom += (self.target_zoom - self.cam.zoom) * z_blend;
            if (self.cam.zoom - self.target_zoom).abs() < 0.001 {
                self.cam.zoom = self.target_zoom;
            }
            let (after_x, after_y) = self.cam.screen_to_world(ax, ay);
            self.cam.x += world_x - after_x;
            self.cam.y += world_y - after_y;
            if let Some((mxp, myp)) = input.mouse_pos {
                if !over_ui(mxp, myp) {
                    self.hover_world = Some(self.cam.screen_to_world(mxp, myp));
                    self.hover_cell = Some(self.cam.screen_to_cell(mxp, myp, CELL as f32));
                }
            }
        }

        let mut actively_panning = false;

        // --- Botón secundario (o 2 dedos táctiles): arrastre = cámara libre con inercia; clic corto = demoler ---
        if input.right_down {
            if let Some((mxp, myp)) = input.mouse_pos {
                if !self.was_right_down {
                    self.right_press_origin = (mxp, myp);
                    self.right_dragged = false;
                    self.last_mouse = (mxp, myp);
                    self.cam_vx = 0.0;
                    self.cam_vy = 0.0;
                } else {
                    let dist =
                        (mxp - self.right_press_origin.0).hypot(myp - self.right_press_origin.1);
                    if dist > 5.0 {
                        self.right_dragged = true;
                    }
                    let (wx_delta, wy_delta) = self.cam.screen_delta_to_world(
                        -(mxp - self.last_mouse.0),
                        -(myp - self.last_mouse.1),
                    );
                    if wx_delta.abs() > 0.01 || wy_delta.abs() > 0.01 {
                        self.cam.x += wx_delta;
                        self.cam.y += wy_delta;
                        if dt > 0.001 {
                            let inst_vx = wx_delta / dt;
                            let inst_vy = wy_delta / dt;
                            self.cam_vx = self.cam_vx * 0.45 + inst_vx * 0.55;
                            self.cam_vy = self.cam_vy * 0.45 + inst_vy * 0.55;
                        }
                        self.cam_follow = false;
                        actively_panning = true;
                    }
                    self.last_mouse = (mxp, myp);
                }
            }
        } else if self.was_right_down && !self.right_dragged {
            if let Some((cx, cy)) = self.hover_cell {
                if self.tool == Tool::Slab {
                    self.try_remove_slab(cx, cy, false);
                } else {
                    self.perform_demolish(cx, cy, true);
                }
            }
        }
        self.was_right_down = input.right_down;

        // --- Botón primario: barra inferior + Interfaz de Maquinaria + cámara libre en Inspect + construcción ---
        let left_just_pressed = input.left_pressed || (input.left_down && !self.was_left_down);
        if left_just_pressed {
            self.last_drag_cell = None;
            if let Some((mx, my)) = input.mouse_pos {
                let desk_ui = if self.canvas_hotbar_enabled {
                    self.compute_machine_ui()
                } else {
                    None
                };
                if self.canvas_hotbar_enabled && hotbar_action_at(mx, my, view_w, view_h).is_some()
                {
                    if let Some(act) = hotbar_action_at(mx, my, view_w, view_h) {
                        self.apply_hotbar_action(act);
                    }
                    self.left_consumed_by_ui = true;
                } else if let Some(ref ui_data) = desk_ui {
                    if is_over_machine_ui(mx, my, view_w, view_h, true) {
                        if let Some(act) = machine_ui_action_at(mx, my, view_w, view_h, ui_data) {
                            self.apply_machine_ui_action(act);
                        }
                        self.left_consumed_by_ui = true;
                    } else if over_ui(mx, my) {
                        self.left_consumed_by_ui = true;
                    } else {
                        self.left_consumed_by_ui = false;
                        self.left_pan_last = (mx, my);
                        self.left_press_origin = (mx, my);
                        self.left_dragged = false;
                        match self.tool {
                            Tool::Inspect => {
                                self.cam_vx = 0.0;
                                self.cam_vy = 0.0;
                                self.laser_lock_cell = self.hover_cell.filter(|&(cx, cy)| {
                                    self.world.laser_target_at(cx, cy).is_some()
                                });
                            }
                            Tool::Build(BuildKind::Belt) => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.handle_belt_drag(cx, cy);
                                }
                            }
                            Tool::Build(kind) => {
                                if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                                    self.try_place_single(
                                        kind,
                                        anchor.x,
                                        anchor.y,
                                        self.build_dir,
                                        false,
                                    );
                                }
                            }
                            Tool::Slab => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.try_place_slab(cx, cy, false);
                                    self.last_drag_cell = Some((cx, cy));
                                }
                            }
                            Tool::Demolish => {
                                if let Some((cx, cy)) = self.hover_cell {
                                    self.perform_demolish(cx, cy, false);
                                    self.last_drag_cell = Some((cx, cy));
                                }
                            }
                        }
                    }
                } else if over_ui(mx, my) {
                    self.left_consumed_by_ui = true;
                } else {
                    self.left_consumed_by_ui = false;
                    self.left_pan_last = (mx, my);
                    self.left_press_origin = (mx, my);
                    self.left_dragged = false;
                    match self.tool {
                        Tool::Inspect => {
                            self.cam_vx = 0.0;
                            self.cam_vy = 0.0;
                            self.laser_lock_cell = self
                                .hover_cell
                                .filter(|&(cx, cy)| self.world.laser_target_at(cx, cy).is_some());
                        }
                        Tool::Build(BuildKind::Belt) => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.handle_belt_drag(cx, cy);
                            }
                        }
                        Tool::Build(kind) => {
                            if let Some(anchor) = self.placement_anchor(kind.footprint()) {
                                self.try_place_single(
                                    kind,
                                    anchor.x,
                                    anchor.y,
                                    self.build_dir,
                                    false,
                                );
                            }
                        }
                        Tool::Slab => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.try_place_slab(cx, cy, false);
                                self.last_drag_cell = Some((cx, cy));
                            }
                        }
                        Tool::Demolish => {
                            if let Some((cx, cy)) = self.hover_cell {
                                self.perform_demolish(cx, cy, false);
                                self.last_drag_cell = Some((cx, cy));
                            }
                        }
                    }
                }
            }
        } else if input.left_down && !self.left_consumed_by_ui {
            if let Some((mx, my)) = input.mouse_pos {
                if (mx - self.left_press_origin.0).hypot(my - self.left_press_origin.1) > 7.5 {
                    self.left_dragged = true;
                }
            }
            if self.tool == Tool::Inspect {
                if self.laser_lock_cell.is_some() {
                    // Barrido fluido del Láser Extractor: si el cursor pasa sobre otro nodo cosechable, cambia de objetivo sin mover la cámara
                    if let Some((hx, hy)) = self.hover_cell {
                        if self.laser_lock_cell != Some((hx, hy))
                            && self.world.laser_target_at(hx, hy).is_some()
                        {
                            self.laser_lock_cell = Some((hx, hy));
                            self.laser_timer = 0.0;
                        }
                    }
                } else if let Some((mx, my)) = input.mouse_pos {
                    let (wx_delta, wy_delta) = self.cam.screen_delta_to_world(
                        -(mx - self.left_pan_last.0),
                        -(my - self.left_pan_last.1),
                    );
                    if wx_delta.abs() > 0.01 || wy_delta.abs() > 0.01 {
                        self.cam.x += wx_delta;
                        self.cam.y += wy_delta;
                        if dt > 0.001 {
                            let inst_vx = wx_delta / dt;
                            let inst_vy = wy_delta / dt;
                            self.cam_vx = self.cam_vx * 0.45 + inst_vx * 0.55;
                            self.cam_vy = self.cam_vy * 0.45 + inst_vy * 0.55;
                        }
                        self.cam_follow = false;
                        actively_panning = true;
                    }
                    self.left_pan_last = (mx, my);
                }
            } else if let Some((cx, cy)) = self.hover_cell {
                match self.tool {
                    Tool::Build(BuildKind::Belt) => self.handle_belt_drag(cx, cy),
                    Tool::Slab => {
                        if self.last_drag_cell != Some((cx, cy)) {
                            self.try_place_slab(cx, cy, true);
                            self.last_drag_cell = Some((cx, cy));
                        }
                    }
                    Tool::Demolish => {
                        if self.last_drag_cell != Some((cx, cy)) {
                            self.perform_demolish(cx, cy, true);
                            self.last_drag_cell = Some((cx, cy));
                        }
                    }
                    _ => {}
                }
            }
        } else if !input.left_down {
            let was_laser = self.laser_lock_cell.take().is_some();
            if self.was_left_down && !self.left_consumed_by_ui && !self.left_dragged && !was_laser {
                if self.tool == Tool::Inspect {
                    if let Some((cx, cy)) = self.hover_cell {
                        self.select_at_cell(cx, cy);
                    }
                } else if self.tool == Tool::Build(BuildKind::Belt) {
                    if let Some((cx, cy)) = self.hover_cell {
                        if (-4..=-1).contains(&cx) && (8..=11).contains(&cy) {
                            self.select_at_cell(cx, cy);
                        } else if let Some(eid) = self.world.entity_at(cx, cy) {
                            if self.world.belts.get(eid).is_none() {
                                self.select_at_cell(cx, cy);
                            }
                        }
                    }
                }
            }
            self.left_consumed_by_ui = false;
            self.last_drag_cell = None;
            self.left_dragged = false;
        }
        self.was_left_down = input.left_down;

        // --- Láser Extractor 3D del Pionero (`[Q]` mantener clic sobre nodo/veta O mantener tecla Láser en cualquier herramienta) ---
        let desired_laser_cell = if input.laser_held {
            self.hover_cell.or_else(|| {
                let pgx = (self.player_x / CELL as f32).floor() as i32;
                let pgy = (self.player_y / CELL as f32).floor() as i32;
                let mut best: Option<(i32, (i32, i32))> = None;
                for dy in -3..=3 {
                    for dx in -3..=3 {
                        let cx = pgx + dx;
                        let cy = pgy + dy;
                        if self.world.laser_target_at(cx, cy).is_some() {
                            let d2 = dx * dx + dy * dy;
                            if best.map_or(true, |(bd2, _)| d2 < bd2) {
                                best = Some((d2, (cx, cy)));
                            }
                        }
                    }
                }
                best.map(|(_, c)| c)
            })
        } else if input.left_down && !self.left_consumed_by_ui && self.tool == Tool::Inspect {
            self.laser_lock_cell
        } else {
            None
        };
        if let Some((lx, ly)) = desired_laser_cell {
            if let Some(target) = self.world.laser_target_at(lx, ly) {
                let tx_px = (lx as f32 + 0.5) * CELL as f32;
                let ty_px = (ly as f32 + 0.5) * CELL as f32;
                let dist_cells = (tx_px - self.player_x).hypot(ty_px - self.player_y) / CELL as f32;
                if dist_cells <= 11.5 {
                    if self.laser_active_cell != Some((lx, ly)) {
                        self.laser_active_cell = Some((lx, ly));
                        self.laser_timer = 0.0;
                    }
                    // Girar al Pionero suavemente hacia el objetivo de corte láser
                    let target_ang = (ty_px - self.player_y).atan2(tx_px - self.player_x);
                    self.player_angle =
                        lerp_angle(self.player_angle, target_ang, (dt * 16.0).min(1.0));
                    let dur = target.laser_time().max(0.15);
                    self.laser_timer += dt;
                    self.laser_progress_norm = (self.laser_timer / dur).clamp(0.0, 1.0);
                    self.laser_active_kind = match target {
                        LaserTarget::Vein(_) => 1,
                        LaserTarget::Prop(PropKind::XenoTree | PropKind::BioShrub) => 2,
                        LaserTarget::Prop(PropKind::MineralBoulder | PropKind::RockOutcrop) => 3,
                        LaserTarget::Prop(PropKind::OrbitalWreck) => 4,
                    };
                    if self.laser_timer >= dur {
                        self.laser_timer = 0.0;
                        if let Some((harvested_kind, loot)) =
                            self.world.harvest_laser_target(lx, ly)
                        {
                            self.vfx.trigger_wrench_fx(tx_px, ty_px, (lx, ly));
                            self.emit_sfx(match harvested_kind {
                                LaserTarget::Prop(PropKind::OrbitalWreck) => 8,
                                _ => 11,
                            });
                            // Elegir ítem principal (o código 99 si dio múltiples tipos como Peñasco / Resto Orbital)
                            let mut distinct = 0u8;
                            let mut primary_item = ItemType::Ore;
                            let mut primary_cnt = 0u32;
                            let mut total_cnt = 0u32;
                            for it in ItemType::ALL {
                                let c = loot.get(it);
                                if c > 0 {
                                    distinct += 1;
                                    total_cnt += c;
                                    if c >= primary_cnt {
                                        primary_cnt = c;
                                        primary_item = it;
                                    }
                                }
                            }
                            let popup_code = if distinct > 1 {
                                99
                            } else {
                                primary_item.index() as u8
                            };
                            let popup_qty = if distinct > 1 { total_cnt } else { primary_cnt };
                            self.trigger_loot_popup(
                                lx as f32 + 0.5,
                                ly as f32 + 0.5,
                                popup_code,
                                popup_qty,
                            );
                            if distinct > 1 {
                                let mut parts = Vec::new();
                                for it in ItemType::ALL {
                                    let c = loot.get(it);
                                    if c > 0 {
                                        parts.push(format!("+{} {}", c, it.short_es()));
                                    }
                                }
                                self.set_status(format!(
                                    "⚡ {} cosechado: {} (en Mochila [I])",
                                    harvested_kind.label_es(),
                                    parts.join(" · ")
                                ));
                            } else {
                                self.set_status(format!(
                                    "⚡ +{} {} extraído a Mochila (total: {})",
                                    primary_cnt,
                                    primary_item.short_es(),
                                    self.world.backpack.get(primary_item)
                                ));
                            }
                            // Si era un prop finito, ya se limpió; soltar `laser_active_cell` hasta apuntar a otro
                            if matches!(harvested_kind, LaserTarget::Prop(_)) {
                                self.laser_active_cell = None;
                                self.laser_progress_norm = 0.0;
                            }
                        }
                    }
                } else {
                    self.laser_active_cell = None;
                    self.laser_timer = 0.0;
                    self.laser_progress_norm = 0.0;
                    self.laser_active_kind = 5;
                    self.set_status(format!(
                        "Acércate con WASD a '{}' ({:.0} m > 11 m alcance del Láser)",
                        target.label_es(),
                        dist_cells
                    ));
                }
            } else {
                self.laser_active_cell = None;
                self.laser_timer = 0.0;
                self.laser_progress_norm = 0.0;
                self.laser_active_kind = 0;
            }
        } else {
            self.laser_active_cell = None;
            self.laser_timer = 0.0;
            self.laser_progress_norm = 0.0;
            self.laser_active_kind = 0;
        }

        // --- Dirección suave del haz cónico de la linterna (apunta hacia el cursor o hacia el frente) ---
        let (aim_tx, aim_ty, aim_tz) = if let Some((hwx, hwy)) = self.hover_world {
            let dx = hwx - self.player_x;
            let dy = hwy - self.player_y;
            let dist_px = dx.hypot(dy);
            if dist_px > 12.0 {
                let ux = dx / dist_px;
                let uy = dy / dist_px;
                // Si el ingeniero está quieto de noche, gira suavemente el casco hacia donde apunta su linterna
                if self.night_mode && speed_norm <= 0.04 {
                    self.player_angle =
                        lerp_angle(self.player_angle, dy.atan2(dx), (dt * 10.0).min(1.0));
                }
                let dist_cells = (dist_px / CELL as f32).clamp(1.2, 14.0);
                let dz = (-1.04 / dist_cells).clamp(-0.55, -0.11);
                (ux, uy, dz)
            } else {
                (self.player_angle.cos(), self.player_angle.sin(), -0.22)
            }
        } else {
            (self.player_angle.cos(), self.player_angle.sin(), -0.22)
        };
        let aim_len = (aim_tx * aim_tx + aim_ty * aim_ty + aim_tz * aim_tz)
            .sqrt()
            .max(0.001);
        let aim_blend = (1.0 - (-dt * 15.0).exp()).clamp(0.15, 1.0);
        self.flash_aim[0] += (aim_tx / aim_len - self.flash_aim[0]) * aim_blend;
        self.flash_aim[1] += (aim_ty / aim_len - self.flash_aim[1]) * aim_blend;
        self.flash_aim[2] += (aim_tz / aim_len - self.flash_aim[2]) * aim_blend;
        let fl = (self.flash_aim[0] * self.flash_aim[0]
            + self.flash_aim[1] * self.flash_aim[1]
            + self.flash_aim[2] * self.flash_aim[2])
            .sqrt()
            .max(0.001);
        self.flash_aim[0] /= fl;
        self.flash_aim[1] /= fl;
        self.flash_aim[2] /= fl;

        // --- Inercia sedosa de Cámara Libre o seguimiento elástico del ingeniero ---
        if !actively_panning {
            if self.cam_follow {
                let target_cx = self.player_x - (view_w as f32 * 0.5) / self.cam.zoom;
                let target_cy = self.player_y - (view_h as f32 * 0.5) / self.cam.zoom;
                let follow_k = (1.0 - (-dt * 7.5).exp()).clamp(0.0, 1.0);
                self.cam.x += (target_cx - self.cam.x) * follow_k;
                self.cam.y += (target_cy - self.cam.y) * follow_k;
                self.cam_vx = 0.0;
                self.cam_vy = 0.0;
            } else if self.cam_vx.hypot(self.cam_vy) > 1.5 {
                self.cam.x += self.cam_vx * dt;
                self.cam.y += self.cam_vy * dt;
                let damp = (-dt * 8.2).exp();
                self.cam_vx *= damp;
                self.cam_vy *= damp;
                if self.cam_vx.hypot(self.cam_vy) <= 1.5 {
                    self.cam_vx = 0.0;
                    self.cam_vy = 0.0;
                }
            }
        }

        // --- Atajos de cámara, HUD y pausa ---
        if input.center_cam_pressed {
            self.cam_follow = !self.cam_follow;
            self.cam_vx = 0.0;
            self.cam_vy = 0.0;
            if self.cam_follow {
                self.set_status(
                    "Cámara: siguiendo suavemente al ingeniero (arrastra para Cámara Libre)",
                );
            } else {
                self.cam
                    .center_on(self.player_x, self.player_y, view_w as f32, view_h as f32);
                self.set_status("Cámara Libre centrada en el ingeniero");
            }
        }
        if input.reset_zoom_pressed {
            self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
            self.target_zoom = DEFAULT_ZOOM;
            self.set_status("Zoom restablecido (1.68x)");
        }
        if input.cycle_hud_pressed {
            self.hud.cycle();
            self.set_status(format!("HUD cambiado a modo {}", self.hud.mode.label()));
        }
        if input.toggle_pause_pressed {
            self.paused = !self.paused;
            let msg = if self.paused {
                "Simulación en pausa"
            } else {
                "Simulación reanudada"
            };
            self.set_status(msg);
        }
        if input.toggle_flow_overlay_pressed {
            self.flow_overlay = !self.flow_overlay;
            let msg = if self.flow_overlay {
                "Diagnóstico de Flujo activo: Verde = fluido · Rojo = atasco · Ámbar/Verde = puertos E/S"
            } else {
                "Diagnóstico de Flujo oculto"
            };
            self.set_status(msg);
        }
        if input.toggle_night_pressed {
            self.cycle_solar_mode();
        }
        if !self.paused && self.solar_mode == SolarMode::AutoCycle {
            self.solar_phase = (self.solar_phase + dt / SOLAR_CYCLE_SECS).rem_euclid(1.0);
        }
        self.night_mode = self.solar_state().0 > 0.45;

        // --- Guardado / Carga ---
        if input.save_pressed {
            let data = self.world.save_to_string();
            match storage.save(&data) {
                Ok(()) => self.set_status("Mapa guardado ✓"),
                Err(e) => self.set_status(format!("Error al guardar: {}", e)),
            }
        }
        if input.load_pressed {
            match storage
                .load()
                .and_then(|txt| self.world.load_from_str(&txt))
            {
                Ok(()) => {
                    self.reset_metrics();
                    self.set_status("Mapa cargado ✓");
                }
                Err(e) => self.set_status(format!("Error al cargar: {}", e)),
            }
        }

        // --- Simulación determinista a timestep fijo (TICK_DT = 1/20 s) ---
        if !self.paused {
            self.acc += dt;
            while self.acc >= TICK_DT {
                self.silo_snap_buf.clear();
                for (p, id) in self.world.spatial_entries() {
                    if let Some(s) = self.world.silos.get(id) {
                        self.silo_snap_buf.push(((p.x, p.y), s.total()));
                    }
                }

                let plates_before = self.world.total_plates_in_silos();
                self.belt_motion.before_step(&self.world);
                self.world
                    .step_with_belt_transfers(TICK_DT, &mut self.belt_transfers);
                self.belt_motion
                    .after_step_with_transfers(&self.world, &self.belt_transfers);
                self.machine_motion
                    .retain(|id, _| self.world.positions.get(*id).is_some());
                for (_, id) in self.world.spatial_entries() {
                    if (self.world.miners.get(id).is_some()
                        || self.world.smelters.get(id).is_some()
                        || self.world.assemblers.get(id).is_some()
                        || self.world.labs.get(id).is_some())
                        && factory_motion::machine_state(&self.world, id)
                            == factory_motion::MachineState::Ready
                    {
                        *self.machine_motion.entry(id).or_insert(0.0) += TICK_DT;
                    }
                }
                if self.world.hand_craft.completed_seq != self.last_hand_craft_seq {
                    self.last_hand_craft_seq = self.world.hand_craft.completed_seq;
                    if let Some((out_it, out_cnt)) = self.world.hand_craft.last_completed {
                        self.emit_sfx(12);
                        self.trigger_loot_popup(
                            self.player_x / CELL as f32,
                            self.player_y / CELL as f32,
                            out_it.index() as u8,
                            out_cnt as u32,
                        );
                    }
                }
                let now_tripped = self.world.power.any_tripped();
                if now_tripped && !self.prev_any_tripped {
                    self.emit_sfx(9);
                    self.set_status(
                        "⚡ ¡DISYUNTOR SALTADO! Sobrecarga o falta de Carbón — amplía generadores y pulsa [E] para rearmar",
                    );
                }
                self.prev_any_tripped = now_tripped;
                if let Some(unlocked) = self.world.research.last_unlocked.take() {
                    self.emit_sfx(8);
                    self.set_status(format!(
                        "★ Tecnología completada: {} — {}!",
                        unlocked.def().name_es,
                        unlocked.def().effect_es
                    ));
                }
                let plates_after = self.world.total_plates_in_silos();
                if plates_after > plates_before {
                    self.total_plates_produced += (plates_after - plates_before) as u64;
                }
                for i in 0..self.silo_snap_buf.len() {
                    let ((sx, sy), old_cnt) = self.silo_snap_buf[i];
                    if let Some(sid) = self.world.silo_at(sx, sy) {
                        if let Some(s) = self.world.silos.get(sid) {
                            if s.total() > old_cnt {
                                self.vfx.trigger_silo_delivery(sx, sy, CELL as f32);
                            }
                        }
                    }
                }
                self.sim_time += TICK_DT;
                self.acc -= TICK_DT;
                self.record_throughput_sample();
            }

            // Partículas ambientales cálidas (pavesas/humo en hornos 2×2 y chispas mineras) sin reservar Vec
            self.active_smelters_buf.clear();
            self.active_miners_buf.clear();
            for (pos, id) in self.world.spatial_entries() {
                if self.world.smelters.get(id).is_some() {
                    if smelter_visual_active(&self.world, id) {
                        self.active_smelters_buf.push((
                            (pos.x as f32 + 1.0) * CELL as f32,
                            (pos.y as f32 + 1.0) * CELL as f32,
                        ));
                    }
                } else if self.world.miners.get(id).is_some()
                    && factory_motion::machine_state(&self.world, id)
                        == factory_motion::MachineState::Ready
                {
                    self.active_miners_buf.push((
                        (pos.x as f32 + 0.5) * CELL as f32,
                        (pos.y as f32 + 0.5) * CELL as f32,
                    ));
                }
            }
            self.vfx
                .emit_machine_ambient(dt, &self.active_smelters_buf, &self.active_miners_buf);
        }

        self.vfx.update(dt);
    }

    pub(crate) fn record_throughput_sample(&mut self) {
        self.plate_history
            .push_back((self.sim_time, self.total_plates_produced));
        let window_secs = 12.0;
        while let Some(&(t_old, _)) = self.plate_history.front() {
            if self.sim_time - t_old > window_secs && self.plate_history.len() > 2 {
                self.plate_history.pop_front();
            } else {
                break;
            }
        }
        if let (Some(&(t0, c0)), Some(&(t1, c1))) =
            (self.plate_history.front(), self.plate_history.back())
        {
            let elapsed = t1 - t0;
            if elapsed >= 0.5 && c1 >= c0 {
                self.plates_per_min = ((c1 - c0) as f32 / elapsed) * 60.0;
                if !self.goal_reached
                    && elapsed >= 4.0
                    && self.plates_per_min >= PHASE1_GOAL_PLATES_PER_MIN
                {
                    self.goal_reached = true;
                    self.set_status("★ ¡Meta de Fase 1 lograda (30+ placas/min sostenidas)! ★");
                }
            }
        }
    }
}
