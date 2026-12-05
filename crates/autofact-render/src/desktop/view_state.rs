//! Desktop UI responsibility: state.
use super::*;

impl DesktopUi {
    /// Host-configurable save location; keyboard and menu should use this same path.
    pub fn set_save_path(&mut self, path: impl Into<std::path::PathBuf>) {
        self.save_path = path.into();
    }
    pub fn modal(&self, s: &Session) -> bool {
        self.lifecycle_open()
            || self.atlas.open
            || self.inventory
            || s.selected_cell.is_some()
            || self.settings
    }
    pub fn close(&mut self, s: &mut Session) {
        self.suppress_pointer = true;
        self.inventory = false;
        self.atlas.open = false;
        self.atlas.editing = false;
        self.settings = false;
        self.scroll = 0;
        self.context = None;
        self.focused = None;
        s.clear_selection();
    }
}
