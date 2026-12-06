//! Ordered frame pipeline. Do not reorder phases: input/camera/storage/tick timing is observable.
use super::*;

mod camera;
mod commands;
mod frame;
#[cfg(not(target_arch = "wasm32"))]
mod lan_client;
mod laser;
mod movement;
mod pointer;
mod primary_pointer;
mod simulation;
mod storage;

impl Session {
    /// Process one frame; fixed simulation ticks remain separate from visual delta time.
    pub fn update<S: SaveStorage>(
        &mut self,
        raw_dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
        storage: &mut S,
    ) {
        let safe_input = self.camera_input(input);
        let input = &safe_input;
        #[cfg(not(target_arch = "wasm32"))]
        if self.lan_client {
            self.update_lan_client(raw_dt, view_w, view_h, input);
            return;
        }
        let dt = self.begin_frame(raw_dt);
        self.update_orbit(dt, view_w, view_h, input);
        let speed_norm = self.update_engineer(dt, input);
        self.update_tool_commands(view_w, view_h, input);
        if self.cam.first_person {
            self.attach_first_person(view_w, view_h);
        }

        // Freeze UI hit-test eligibility at the same point as the original frame.
        let hotbar_on = self.canvas_hotbar_enabled;
        let has_machine_panel = hotbar_on && self.selected_cell.is_some();
        let over_ui = move |mx: f32, my: f32| {
            hotbar_on
                && (is_over_hotbar(mx, my, view_w, view_h)
                    || is_over_machine_ui(mx, my, view_w, view_h, has_machine_panel))
        };
        self.update_hover(input, &over_ui);
        self.update_zoom(dt, view_w, view_h, input, &over_ui);
        let mut actively_panning = self.update_secondary_pointer(dt, input);
        self.update_primary_pointer(dt, view_w, view_h, input, &over_ui, &mut actively_panning);
        self.update_extractor(dt, input);
        self.update_flashlight(dt, speed_norm);
        self.update_camera_follow(dt, view_w, view_h, actively_panning);
        self.update_display_commands(dt, view_w, view_h, input);
        self.update_storage(input, storage);
        self.advance_simulation(dt);
    }
}

#[cfg(test)]
mod tests;
