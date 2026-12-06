//! Native input ownership, separate from UI routing and the shared simulation.
use super::*;

fn clear_pointer(input: &mut FrameInput) {
    input.mouse_pos = None;
    input.left_down = false;
    input.left_pressed = false;
    input.right_down = false;
    input.scroll_y = 0.;
    input.laser_held = false;
    input.pipette_pressed = false;
    input.orbit_yaw_delta = 0.;
    input.orbit_pitch_delta = 0.;
}
fn cancel_world_pointer(s: &mut Session) {
    s.was_left_down = false;
    s.was_right_down = false;
    s.left_consumed_by_ui = true;
    s.last_drag_cell = None;
    s.laser_lock_cell = None;
    s.laser_timer = 0.;
    s.cam_vx = 0.;
    s.cam_vy = 0.;
}
impl DesktopUi {
    /// Includes the system popup: it owns keyboard actions even outside its bounds.
    fn blocks_world_input(&self, s: &Session) -> bool {
        self.modal(s) || self.system
    }
    /// Hosts must synchronize dimensions BEFORE routing input against last frame's hits.
    /// On resize, discard stale geometry/focus and consume the pointer through release.
    pub fn input_at_viewport(
        &mut self,
        s: &mut Session,
        input: &mut FrameInput,
        mut keys: Keys,
        w: usize,
        h: usize,
    ) -> bool {
        self.lan_filter_input(s, input, &mut keys);
        let resized = self.physical_viewport != (w.max(1) as i32, h.max(1) as i32);
        if resized {
            self.prepare_ui_viewport(w, h);
            self.hits.clear();
            self.focused = None;
            self.suppress_pointer = true;
        }
        let owns = self.input(s, input, keys);
        if resized {
            clear_pointer(input);
            cancel_world_pointer(s);
        }
        owns || resized
    }
    /// A modal owns both its opening and closing frame. All world commands are
    /// denied by default; only save/load survive if UI routing did not consume them.
    pub fn input(&mut self, s: &mut Session, input: &mut FrameInput, keys: Keys) -> bool {
        let route_before = self.construction.route.is_some();
        let modal_before = self.blocks_world_input(s);
        let blocked_before = modal_before || route_before;
        // N is interpreted by UI lifecycle routing, before the final Session filter.
        // It must not replace a factory behind a panel or a buffered belt gesture.
        if self.blocks_world_input(s) && !self.lifecycle_open() {
            input.new_starter_pressed = false;
        }
        let held = input.left_down || input.right_down || keys.orbit_drag;
        let captured = self.suppress_pointer
            && (held
                || input.left_pressed
                || input.pipette_pressed
                || input.orbit_yaw_delta != 0.
                || input.orbit_pitch_delta != 0.);
        if self.suppress_pointer {
            self.suppress_pointer = held;
            if captured {
                clear_pointer(input); // includes middle-click release, not idle hover
            }
        }
        if input.toggle_first_person_pressed && !blocked_before {
            clear_pointer(input);
            cancel_world_pointer(s);
            self.suppress_pointer |= held;
        }
        let owns = self.route_input(s, input, keys);
        // HUD buttons also own right/middle drags that start over them, even
        // though the HUD itself is not a keyboard-modal panel.
        if owns && held && !route_before && self.construction.route.is_none() {
            self.suppress_pointer = true;
        }
        let blocked =
            blocked_before || self.blocks_world_input(s) || self.construction.route.is_some();
        if blocked {
            let (save_pressed, load_pressed) = (input.save_pressed, input.load_pressed);
            *input = FrameInput {
                save_pressed,
                load_pressed,
                ..FrameInput::default()
            };
            // Buffered construction owns its live gesture itself. Capturing it here
            // would turn the next held frame into a false release/cancellation.
            if modal_before || self.blocks_world_input(s) {
                self.suppress_pointer |= held;
            }
        }
        if owns || blocked || captured {
            // Do not synthesize a release/click in Session after a modal/HUD capture.
            cancel_world_pointer(s);
        }
        owns || blocked || captured
    }
}

impl DesktopUi {
    /// Called on every unfocused/rearming frame; simulation pause is untouched.
    pub(crate) fn cancel_native_gestures(&mut self, s: &mut Session) {
        cancel_world_pointer(s);
        s.player_vx = 0.;
        s.player_vy = 0.;
        s.laser_active_cell = None;
        s.laser_progress_norm = 0.;
        s.hover_cell = None;
        s.hover_world = None;
        self.construction.route = None;
        self.hits.clear();
        self.focused = None;
        self.suppress_pointer = true;
    }
}
