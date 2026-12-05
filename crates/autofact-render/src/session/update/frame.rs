//! Frame update: frame.
use super::*;

impl Session {
    pub(super) fn begin_frame(&mut self, raw_dt: f32) -> f32 {
        if raw_dt > 0.0001 {
            let inst_fps = (1.0 / raw_dt).clamp(1.0, 999.0);
            self.fps = self.fps * 0.90 + inst_fps * 0.10;
        }
        let dt = raw_dt.clamp(0.0, 0.10);

        if self.status_timer > 0.0 {
            self.status_timer = (self.status_timer - dt).max(0.0);
            if self.status_timer == 0.0 {
                self.status.clear();
            }
        }
        dt
    }
}
