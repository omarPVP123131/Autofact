//! Frame update: pointer.
use super::*;

impl Session {
    pub(super) fn update_hover(&mut self, input: &FrameInput, over_ui: &impl Fn(f32, f32) -> bool) {
        self.mouse_screen = input.mouse_pos;
        if let Some((mx, my)) = input.mouse_pos {
            if over_ui(mx, my) {
                self.hover_cell = None;
                self.hover_world = None;
            } else {
                self.hover_world = self.cam.ground_hit(mx, my);
                self.hover_cell = self.hover_world.map(|(x, y)| {
                    (
                        (x / CELL as f32).floor() as i32,
                        (y / CELL as f32).floor() as i32,
                    )
                });
            }
        } else {
            self.hover_cell = None;
            self.hover_world = None;
        }
        if input.pipette_pressed {
            self.pipette_action();
        }
    }

    pub(super) fn update_secondary_pointer(&mut self, dt: f32, input: &FrameInput) -> bool {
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
        actively_panning
    }
}
