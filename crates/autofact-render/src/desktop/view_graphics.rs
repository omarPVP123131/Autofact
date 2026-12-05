//! Desktop UI responsibility: graphics.
use super::*;

impl DesktopUi {
    pub(super) fn graphics(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        self.accessibility_settings(s, c, r);
    }
}
