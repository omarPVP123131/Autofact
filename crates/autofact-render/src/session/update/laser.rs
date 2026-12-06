//! Frame update: laser.
use super::*;

impl Session {
    pub(super) fn update_extractor(&mut self, dt: f32, input: &FrameInput) {
        // --- Láser Extractor 3D del Pionero (`[Q]` mantener clic sobre nodo/veta O mantener tecla Láser en cualquier herramienta) ---
        let desired_laser_cell = if self.cam.first_person && self.hover_cell.is_none() {
            None
        } else if input.laser_held {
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
    }

    pub(super) fn update_flashlight(&mut self, dt: f32, speed_norm: f32) {
        // --- Dirección suave del haz cónico de la linterna (apunta hacia el cursor o hacia el frente) ---
        let (aim_tx, aim_ty, aim_tz) = if self.cam.first_person {
            let (sy, cy) = self.cam.yaw.sin_cos();
            let (sp, cp) = self.cam.pitch.sin_cos();
            (sy * cp, -cy * cp, -sp)
        } else if let Some((hwx, hwy)) = self.hover_world {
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
    }
}
