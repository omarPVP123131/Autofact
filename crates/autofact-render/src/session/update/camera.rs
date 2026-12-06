//! Frame update: camera.
use super::*;

impl Session {
    pub(super) fn update_orbit(
        &mut self,
        dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
    ) {
        if input.toggle_first_person_pressed {
            self.toggle_first_person(view_w, view_h);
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
        let (min, max) = self.cam.pitch_limits();
        if (self.cam.pitch - self.target_pitch).abs() > 0.0002 {
            self.cam.pitch =
                (self.cam.pitch + (self.target_pitch - self.cam.pitch) * ang_blend).clamp(min, max);
        } else {
            self.cam.pitch = self.target_pitch;
        }
    }

    pub(super) fn update_zoom(
        &mut self,
        dt: f32,
        view_w: usize,
        view_h: usize,
        input: &FrameInput,
        over_ui: &impl Fn(f32, f32) -> bool,
    ) {
        if self.cam.first_person {
            return;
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
    }

    pub(super) fn update_camera_follow(
        &mut self,
        dt: f32,
        view_w: usize,
        view_h: usize,
        actively_panning: bool,
    ) {
        if self.cam.first_person {
            self.attach_first_person(view_w, view_h);
            return;
        }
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
    }
}
