//! Frame update: storage.
use super::*;

impl Session {
    pub(super) fn update_storage<S: SaveStorage>(&mut self, input: &FrameInput, storage: &mut S) {
        // --- Guardado / Carga ---
        if input.save_pressed {
            let data = self.world.save_to_string();
            match storage.save(&data) {
                Ok(()) => self.set_status("Mapa guardado ✓"),
                Err(e) => self.set_status(format!("Error al guardar: {}", e)),
            }
        }
        if input.load_pressed {
            match storage
                .load()
                .and_then(|txt| self.world.load_from_str(&txt))
            {
                Ok(()) => {
                    self.reset_metrics();
                    self.set_status("Mapa cargado ✓");
                }
                Err(e) => self.set_status(format!("Error al cargar: {}", e)),
            }
        }
    }
}
