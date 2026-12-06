//! Limited guest controls: inspect/camera/tools and queued build/demolish requests.
//! No speculative world mutation and no autonomous factory simulation.
use super::*;
use crate::native_lan::configuration::{queue, read, wire_kind};
use autofact_net::Setting;
impl Session {
    pub(crate) fn lan_rotate(&mut self) {
        if self.tool == Tool::Inspect {
            if let Some(cell) = self.selected_cell.or(self.hover_cell) {
                if let Some(d) = read(&self.world, cell.0, cell.1, Setting::Direction) {
                    queue(self, cell, Setting::Direction, (d + 1) % 4);
                    return;
                }
            }
        }
        self.build_dir = self.build_dir.cw();
    }
    pub(crate) fn advance_remote_engineer(&mut self, dt: f32, input: &FrameInput) {
        self.update_engineer(dt, input);
    }
    pub(super) fn update_lan_client(
        &mut self,
        raw_dt: f32,
        w: usize,
        h: usize,
        input: &FrameInput,
    ) {
        let dt = self.begin_frame(raw_dt);
        self.update_orbit(dt, w, h, input);
        let mut safe = *input;
        safe.move_x = 0.;
        safe.move_y = 0.;
        safe.rotate_pressed = false;
        safe.cycle_filter_pressed = false;
        safe.collect_pressed = false;
        safe.tech_tree_pressed = false;
        safe.reset_fuse_pressed = false;
        safe.toggle_mode_pressed = false;
        safe.new_starter_pressed = false;
        safe.toggle_pause_pressed = false;
        self.update_tool_commands(w, h, &safe);
        if self.cam.first_person {
            self.attach_first_person(w, h);
        }
        if input.tech_tree_pressed {
            self.toggle_tech_tree_ui();
        }
        if input.reset_fuse_pressed {
            crate::native_lan::cooperation::machine(self, crate::native_lan::cooperation::FUSE);
        }
        if input.collect_pressed {
            crate::native_lan::inventory::selected(self, false);
        }
        if input.cycle_filter_pressed {
            if !crate::native_lan::cooperation::cycle(self) {
                crate::native_lan::configuration::cycle(self);
            }
        }
        if input.rotate_pressed {
            self.lan_rotate();
        }
        let over_ui = |_: f32, _: f32| false;
        self.update_hover(input, &over_ui);
        self.update_zoom(dt, w, h, input, &over_ui);
        // Secondary pointer only pans here: do not synthesize its demolish-on-release.
        if !input.right_down {
            self.right_dragged = true;
        }
        let active = self.update_secondary_pointer(dt, input);
        if !self.paused {
            self.sim_time += dt;
        }
        self.vfx.update(dt);
        if input.left_pressed && !self.was_left_down && self.remote_engineer.is_some() {
            if let Some((x, y)) = self.hover_cell {
                let command = match self.tool {
                    Tool::Build(k) => {
                        let a = self
                            .placement_anchor(k.footprint())
                            .unwrap_or(Position { x, y });
                        Some(autofact_net::Command::Build {
                            kind: wire_kind(k),
                            x: a.x,
                            y: a.y,
                            dir: self.build_dir as u8,
                        })
                    }
                    Tool::Demolish => Some(autofact_net::Command::Demolish { x, y }),
                    Tool::Inspect => {
                        self.select_at_cell(x, y);
                        None
                    }
                    Tool::Slab => {
                        self.set_status("LAN MVP: las losas las coloca el anfitrión");
                        None
                    }
                };
                if let Some(c) = command {
                    if self.lan_commands.len() < 8 {
                        self.lan_commands.push(c);
                    }
                }
            }
        }
        self.was_left_down = input.left_down;
        self.update_camera_follow(dt, w, h, active);
        self.update_display_commands(dt, w, h, &safe);
    }
}
