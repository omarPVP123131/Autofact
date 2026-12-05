//! Session-local value clipboard. Does not reference a live source or enter save files.
use super::*;
impl Session {
    pub fn copy_machine_configuration(&mut self) -> bool {
        let Some(id) = self.selected_entity_id() else {
            self.set_status("Selecciona una máquina para copiar su configuración");
            return false;
        };
        match self.world.machine_configuration(id) {
            Ok(c) => {
                self.machine_clipboard = Some(c);
                self.set_status(
                    "Configuración copiada: ajustes, orientación y encendido; sin objetos ni progreso",
                );
                true
            }
            Err(e) => {
                self.set_status(e.message());
                false
            }
        }
    }
    pub fn paste_machine_configuration(&mut self) -> bool {
        let Some(value) = self.machine_clipboard else {
            self.set_status("Primero copia la configuración de una máquina");
            return false;
        };
        let Some(id) = self.selected_entity_id() else {
            self.set_status("Selecciona una máquina de destino");
            return false;
        };
        let expected = match self.world.machine_configuration(id) {
            Ok(c) => c,
            Err(e) => {
                self.set_status(e.message());
                return false;
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        if self.lan_client {
            let Some(p) = self.world.positions.get(id).copied() else {
                return false;
            };
            return crate::native_lan::paste::queue(self, p.x, p.y, expected, value);
        }
        match self.world.apply_machine_configuration(id, expected, value) {
            Ok(true) => {
                self.set_status("Configuración pegada; objetos y progreso conservados");
                true
            }
            Ok(false) => {
                self.set_status("La máquina ya tiene esta configuración");
                true
            }
            Err(e) => {
                self.set_status(e.message());
                false
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn session() -> Session {
        Session::new(World::new(), HudConfig::immersive(), 800, 600)
    }
    #[test]
    fn clipboard_is_value_only_reusable_and_cleared_on_world_reset() {
        let mut s = session();
        let a = s
            .world
            .spawn_inserter(30, 30, Dir::East, Some(ItemType::Ore));
        s.selected_cell = Some((30, 30));
        let before = s.world.save_to_string();
        s.control_action(38);
        assert_eq!(s.world.save_to_string(), before);
        s.world.inserters.get_mut(a).unwrap().filter = Some(ItemType::Plate);
        s.world.demolish_at(30, 30, BuildMode::Sandbox);
        for x in [32, 34] {
            let b = s.world.spawn_inserter(x, 30, Dir::West, None);
            s.selected_cell = Some((x, 30));
            s.control_action(39);
            assert_eq!(
                s.world.inserters.get(b).unwrap().filter,
                Some(ItemType::Ore)
            );
        }
        s.reset_metrics();
        assert!(s.machine_clipboard.is_none());
    }
    #[test]
    fn empty_clipboard_and_unsupported_copy_never_mutate_world() {
        let mut s = session();
        let before = s.world.save_to_string();
        s.control_action(39);
        s.control_action(38);
        assert_eq!(s.world.save_to_string(), before);
        s.world.spawn_belt(30, 30, Dir::East);
        s.selected_cell = Some((30, 30));
        let before = s.world.save_to_string();
        s.control_action(38);
        assert!(s.machine_clipboard.is_none());
        assert_eq!(s.world.save_to_string(), before);
    }
}
