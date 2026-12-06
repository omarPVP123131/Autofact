//! First-person geometry on the shared yaw/pitch basis. No renderer or transport state.
use super::*;
pub const MIN_FIRST_PERSON_PITCH: f32 = -1.35;
pub const MAX_FIRST_PERSON_PITCH: f32 = 1.35;
pub const FIRST_PERSON_FOV: f32 = 70.0 * std::f32::consts::PI / 180.0;
pub const FIRST_PERSON_REACH: f32 = 24.0;
impl Camera {
    pub fn pitch_limits(&self) -> (f32, f32) {
        if self.first_person {
            (MIN_FIRST_PERSON_PITCH, MAX_FIRST_PERSON_PITCH)
        } else {
            (MIN_ORBIT_PITCH, MAX_ORBIT_PITCH)
        }
    }
    pub(super) fn perspective_fov(&self) -> f32 {
        if self.first_person {
            FIRST_PERSON_FOV
        } else {
            FOV_Y_RAD
        }
    }
    pub(super) fn perspective_eye(&self) -> [f32; 3] {
        let (x, y) = self.focus_world_px();
        if self.first_person {
            return [x / CELL_PX_REF, y / CELL_PX_REF, self.first_person_height];
        }
        let (_, _, back) = self.basis_3d();
        let d = self.dist_cells();
        [
            x / CELL_PX_REF + back[0] * d,
            y / CELL_PX_REF + back[1] * d,
            back[2] * d,
        ]
    }
    /// Explicit fallible ground pick. Above the horizon/behind the eye is NOT a cell.
    /// First-person reach is bounded; legacy orbital picking remains unchanged.
    pub fn ground_hit(&self, sx: f32, sy: f32) -> Option<(f32, f32)> {
        if !sx.is_finite() || !sy.is_finite() {
            return None;
        }
        if !self.first_person {
            return Some(self.screen_to_world(sx, sy));
        }
        let (right, up, back) = self.basis_3d();
        let eye = self.perspective_eye();
        let nx = (2.0 * sx / self.view_w.max(1.0) - 1.0) * self.view_w.max(1.0)
            / self.view_h.max(1.0)
            * (FIRST_PERSON_FOV * 0.5).tan();
        let ny = (1.0 - 2.0 * sy / self.view_h.max(1.0)) * (FIRST_PERSON_FOV * 0.5).tan();
        let ray = [
            -back[0] + right[0] * nx + up[0] * ny,
            -back[1] + right[1] * nx + up[1] * ny,
            -back[2] + up[2] * ny,
        ];
        if ray[2] >= -0.0001 {
            return None;
        }
        let t = -eye[2] / ray[2];
        let dx = ray[0] * t;
        let dy = ray[1] * t;
        if !t.is_finite() || t <= 0.0 || dx.hypot(dy) > FIRST_PERSON_REACH {
            return None;
        }
        Some(((eye[0] + dx) * CELL_PX_REF, (eye[1] + dy) * CELL_PX_REF))
    }
}
#[cfg(test)]
#[path = "first_person_tests.rs"]
mod tests;
