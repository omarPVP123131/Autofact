//! Frame update: commands.
use super::*;

impl Session {
    pub(super) fn update_tool_commands(
        &mut self,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
    ) {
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
    }

    pub(super) fn update_display_commands(
        &mut self,
        dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
    ) {
        // --- Atajos de cámara, HUD y pausa ---
        if input.center_cam_pressed && !self.cam.first_person {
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
        if input.reset_zoom_pressed && !self.cam.first_person {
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
        #[cfg(not(target_arch = "wasm32"))]
        let owns_clock = !self.lan_client;
        #[cfg(target_arch = "wasm32")]
        let owns_clock = true;
        if owns_clock && input.toggle_night_pressed {
            self.cycle_solar_mode();
        }
        if owns_clock && !self.paused && self.solar_mode == SolarMode::AutoCycle {
            self.solar_phase = (self.solar_phase + dt / SOLAR_CYCLE_SECS).rem_euclid(1.0);
        }
        self.night_mode = self.solar_state().0 > 0.45;
    }
}
