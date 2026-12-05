//! Window focus owns input before either UI or simulation can see it.
use crate::{
    desktop_ui::{DesktopUi, Keys},
    FrameInput, Session,
};
#[derive(Default)]
pub(crate) struct FocusGate {
    armed: bool,
}
impl FocusGate {
    pub fn apply(
        &mut self,
        active: bool,
        neutral: bool,
        ui: &mut DesktopUi,
        s: &mut Session,
        input: &mut FrameInput,
        keys: &mut Keys,
    ) -> bool {
        if !active {
            self.armed = false;
        }
        let allow = active && self.armed;
        if active && neutral {
            self.armed = true;
        }
        ui.focus_ready = allow;
        if !allow {
            *input = FrameInput::default();
            *keys = Keys::default();
            ui.cancel_native_gestures(s);
        }
        allow
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{HudConfig, World};
    #[test]
    fn focus_requires_neutral_frame_and_never_pauses() {
        let mut g = FocusGate::default();
        let mut ui = DesktopUi::default();
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 800, 600);
        s.player_vx = 70.;
        s.laser_timer = 1.;
        let mut i = FrameInput {
            move_x: 1.,
            laser_held: true,
            left_down: true,
            ..Default::default()
        };
        let mut k = Keys::default();
        assert!(!g.apply(false, false, &mut ui, &mut s, &mut i, &mut k));
        assert_eq!(i.move_x, 0.);
        assert_eq!(s.player_vx, 0.);
        assert!(!s.paused);
        assert!(!g.apply(true, false, &mut ui, &mut s, &mut i, &mut k));
        assert!(!g.apply(true, true, &mut ui, &mut s, &mut i, &mut k));
        assert!(g.apply(true, false, &mut ui, &mut s, &mut i, &mut k));
        assert!(!g.apply(false, true, &mut ui, &mut s, &mut i, &mut k));
    }
}
