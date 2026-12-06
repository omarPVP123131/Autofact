//! Frame update: primary pointer.
use super::*;

impl Session {
    pub(super) fn update_primary_pointer(
        &mut self,
        dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
        over_ui: &impl Fn(f32, f32) -> bool,
        actively_panning: &mut bool,
    ) {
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
                    if !self.cam.first_person && (wx_delta.abs() > 0.01 || wy_delta.abs() > 0.01) {
                        self.cam.x += wx_delta;
                        self.cam.y += wy_delta;
                        if dt > 0.001 {
                            let inst_vx = wx_delta / dt;
                            let inst_vy = wy_delta / dt;
                            self.cam_vx = self.cam_vx * 0.45 + inst_vx * 0.55;
                            self.cam_vy = self.cam_vy * 0.45 + inst_vy * 0.55;
                        }
                        self.cam_follow = false;
                        *actively_panning = true;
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
    }
}
