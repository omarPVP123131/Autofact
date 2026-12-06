//! Window focus owns input before either UI or simulation can see it.
use crate::{
    desktop_ui::{DesktopUi, Keys},
    FrameInput, Session,
};
/// Win32 WM_SIZE can report (0, 0) while minimized. Neither backend renders a zero surface.
pub(crate) fn drawable_size(w: usize, h: usize) -> (usize, usize) {
    (w.max(64), h.max(64))
}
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
    fn minimized_and_tiny_viewports_have_nonzero_drawable_dimensions() {
        assert_eq!(drawable_size(0, 0), (64, 64));
        assert_eq!(drawable_size(0, 820), (64, 820));
        assert_eq!(drawable_size(1100, 820), (1100, 820));
    }
    #[test]
    fn focus_requires_neutral_frame_and_never_pauses() {
        let mut g = FocusGate::default();
        let mut ui = DesktopUi::default();
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 800, 600);
        s.player_vx = 70.;
        s.laser_timer = 1.;
        let mut i = FrameInput {
            toggle_first_person_pressed: true,
            move_x: 1.,
            laser_held: true,
            left_down: true,
            ..Default::default()
        };
        let mut k = Keys::default();
        assert!(!g.apply(false, false, &mut ui, &mut s, &mut i, &mut k));
        assert_eq!(i.move_x, 0.);
        assert!(!i.toggle_first_person_pressed);
        assert_eq!(s.player_vx, 0.);
        assert!(!s.paused);
        assert!(!g.apply(true, false, &mut ui, &mut s, &mut i, &mut k));
        assert!(!g.apply(true, true, &mut ui, &mut s, &mut i, &mut k));
        assert!(g.apply(true, false, &mut ui, &mut s, &mut i, &mut k));
        assert!(!g.apply(false, true, &mut ui, &mut s, &mut i, &mut k));
    }
}
