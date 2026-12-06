//! Local camera attachment and reversible view state. Never serialized or sent over LAN.
use super::*;
#[derive(Clone, Copy)]
pub(crate) struct CameraReturn {
    cam: Camera,
    follow: bool,
    target: [f32; 3],
    anchor: (f32, f32),
}
impl Session {
    pub(crate) fn camera_input(&mut self, input: &FrameInput) -> FrameInput {
        let mut safe = *input;
        if input.toggle_first_person_pressed {
            self.camera_pointer_blocked = true;
        }
        if self.camera_pointer_blocked {
            safe.mouse_pos = None;
            safe.left_down = false;
            safe.left_pressed = false;
            safe.right_down = false;
            safe.laser_held = false;
            safe.pipette_pressed = false;
            safe.scroll_y = 0.0;
            if !input.toggle_first_person_pressed && !input.left_down && !input.right_down {
                self.camera_pointer_blocked = false;
            }
        }
        safe
    }

    pub fn toggle_first_person(&mut self, w: usize, h: usize) {
        // The CPU fallback is deliberately top-down only.
        if self.cam.projection != Projection::Orbit3D {
            return;
        }
        if self.cam.first_person {
            self.leave_first_person(w, h);
            self.set_status("Cámara normal · F6: primera persona");
        } else {
            self.camera_return = Some(CameraReturn {
                cam: self.cam,
                follow: self.cam_follow,
                target: [self.target_zoom, self.target_yaw, self.target_pitch],
                anchor: self.zoom_anchor,
            });
            self.cam.first_person = true;
            self.cam.pitch = 0.0;
            self.target_pitch = 0.0;
            self.target_yaw = self.cam.yaw;
            self.cam_follow = true;
            self.attach_first_person(w, h);
            self.set_status(
                "Primera persona · F6: volver · Giro e inclinación: controles de cámara",
            );
        }
        self.cancel_camera_pointer();
    }
    pub(crate) fn leave_first_person(&mut self, w: usize, h: usize) {
        if let Some(saved) = self.camera_return.take() {
            self.cam = saved.cam;
            self.cam.set_viewport(w as f32, h as f32);
            self.cam_follow = saved.follow;
            [self.target_zoom, self.target_yaw, self.target_pitch] = saved.target;
            self.zoom_anchor = saved.anchor;
            self.cancel_camera_pointer();
        }
    }
    fn cancel_camera_pointer(&mut self) {
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        self.was_left_down = false;
        self.was_right_down = false;
        self.left_consumed_by_ui = true;
        self.right_dragged = true;
        self.last_drag_cell = None;
        self.hover_cell = None;
        self.hover_world = None;
        self.laser_lock_cell = None;
        self.laser_timer = 0.0;
    }
    pub(crate) fn attach_first_person(&mut self, w: usize, h: usize) {
        let x = (self.player_x / CELL as f32).floor() as i32;
        let y = (self.player_y / CELL as f32).floor() as i32;
        let base = if self.world.belt_at(x, y).is_some() {
            0.176
        } else if self.world.has_slab(x, y) {
            0.004
        } else {
            -0.012
        };
        self.cam.first_person_height = base + 1.08;
        self.cam
            .center_on(self.player_x, self.player_y, w as f32, h as f32);
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
    }
}
#[cfg(test)]
#[path = "first_person_tests.rs"]
mod tests;
