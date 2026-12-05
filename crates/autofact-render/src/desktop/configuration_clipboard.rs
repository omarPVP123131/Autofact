//! Single inspector clipboard shared with Session/core and LAN. No UI-side game rules.
use super::*;
use autofact_core::MachineConfiguration as C;
pub(super) fn selected_configuration(s: &Session) -> Option<C> {
    s.world.machine_configuration(s.selected_entity_id()?).ok()
}
pub(super) fn configuration_label(c: C) -> String {
    let setting = match c {
        C::Assembler { recipe, .. } => recipe.def().short_es.to_string(),
        C::Smelter { mode, .. } => mode.label_es().to_string(),
        C::Inserter { filter, .. } | C::Splitter { filter, .. } => filter
            .map_or("Sin filtro", |it| ITEM_NAMES[it.index()])
            .to_string(),
    };
    format!(
        "{} · {} · {}",
        setting,
        if c.enabled() { "encendida" } else { "pausada" },
        cardinal(c.direction())
    )
}
pub(super) fn paste_rejection(s: &Session) -> Option<&'static str> {
    let Some(value) = s.machine_clipboard else {
        return Some("Primero copia una configuración.");
    };
    let Some(id) = s.selected_entity_id() else {
        return Some("Selecciona una máquina.");
    };
    let expected = match s.world.machine_configuration(id) {
        Ok(v) => v,
        Err(e) => return Some(e.message()),
    };
    s.world
        .validate_machine_configuration(id, expected, value)
        .err()
        .map(|e| e.message())
}
impl DesktopUi {
    pub(super) fn configuration_action(&mut self, s: &mut Session, paste: bool) {
        let ok = if paste {
            s.paste_machine_configuration()
        } else {
            s.copy_machine_configuration()
        };
        let title = if !ok {
            "CONFIGURACIÓN NO APLICADA"
        } else if !paste {
            "CONFIGURACIÓN COPIADA"
        } else if s.lan_client {
            "CONFIGURACIÓN ENVIADA"
        } else {
            "CONFIGURACIÓN APLICADA"
        };
        self.construction_notice(s, title, s.status.clone(), ok);
    }
    fn configuration_caption(&self, s: &Session) -> String {
        let mut text=s.machine_clipboard.map(|c|format!("PEGAR: {}. {}",configuration_label(c),
            paste_rejection(s).unwrap_or("Compatible; ajustes, orientación y encendido. Sin objetos ni progreso.")))
            .unwrap_or("Copia ajustes, orientación y encendido entre máquinas del mismo tipo; sin objetos ni progreso.".into());
        if !self.construction.configuration_result.is_empty() {
            text.push_str(&format!(
                " Última operación: {}",
                self.construction.configuration_result
            ));
        }
        text
    }
    pub(super) fn configuration_controls(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        y: i32,
        width: i32,
    ) -> i32 {
        if s.selected_entity_id()
            .and_then(|id| inspect_flow(&s.world, id))
            .is_none()
            && selected_configuration(s).is_none()
        {
            return y;
        }
        let bw = ((width - 16) / 3).min(240);
        self.button(
            c,
            Rect::new(x, y, bw, 34),
            "Copiar ajustes",
            Action::CopyConfiguration,
            false,
            selected_configuration(s).is_some(),
        );
        self.button(
            c,
            Rect::new(x + bw + 8, y, bw, 34),
            "Pegar ajustes",
            Action::PasteConfiguration,
            false,
            paste_rejection(s).is_none(),
        );
        self.button(
            c,
            Rect::new(x + 2 * (bw + 8), y, bw, 34),
            "Ver conexiones",
            Action::ShowConnections,
            false,
            s.selected_entity_id()
                .and_then(|id| inspect_flow(&s.world, id))
                .is_some(),
        );
        c.wrap(
            &self.configuration_caption(s),
            x,
            y + 53,
            width,
            11,
            16,
            false,
            MUTED,
        ) + 10
    }
    pub(super) fn configuration_height(&self, s: &Session, width: i32) -> i32 {
        if s.selected_entity_id()
            .and_then(|id| inspect_flow(&s.world, id))
            .is_none()
        {
            return 0;
        }
        63 + text_line_count(&self.configuration_caption(s), width as f32, 11, false) as i32 * 16
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Dir, HudConfig, World};
    fn paint(ui: &mut DesktopUi, s: &Session, w: usize, h: usize) {
        ui.draw(s, &mut vec![0; w * h], w, h);
    }
    fn enabled(ui: &DesktopUi, a: u32) -> bool {
        ui.hits
            .iter()
            .find(|h| {
                h.action
                    == if a == 38 {
                        Action::CopyConfiguration
                    } else {
                        Action::PasteConfiguration
                    }
            })
            .unwrap()
            .enabled
    }
    #[test]
    fn inspector_copy_paste_compatibility_and_guest_dispatch_are_safe() {
        let mut s = Session::new(World::new(), HudConfig::immersive(), 1100, 820);
        s.world
            .spawn_inserter(30, 30, Dir::East, Some(ItemType::Plate));
        let target = s.world.spawn_inserter(32, 30, Dir::West, None);
        s.world.spawn_splitter(34, 30, Dir::North);
        let mut ui = DesktopUi::default();
        s.selected_cell = Some((30, 30));
        paint(&mut ui, &s, 1100, 820);
        assert!(enabled(&ui, 38));
        assert!(!enabled(&ui, 39));
        ui.dispatch(&mut s, Action::CopyConfiguration);
        s.selected_cell = Some((34, 30));
        paint(&mut ui, &s, 1100, 820);
        assert!(!enabled(&ui, 39));
        s.selected_cell = Some((32, 30));
        paint(&mut ui, &s, 1100, 820);
        assert!(enabled(&ui, 39));
        ui.dispatch(&mut s, Action::PasteConfiguration);
        assert_eq!(
            s.world.inserters.get(target).unwrap().filter,
            Some(ItemType::Plate)
        );
        // Desktop guest action must reach the atomic queue, not the local setters.
        s.lan_client = true;
        s.remote_engineer = Some([0.; 4]);
        s.world.inserters.get_mut(target).unwrap().filter = None;
        let before = s.world.save_to_string();
        ui.dispatch(&mut s, Action::PasteConfiguration);
        assert_eq!(s.world.save_to_string(), before);
        assert_eq!(s.lan_commands.len(), 1);
    }
    #[test]
    fn assembler_clipboard_scrolls_into_view_at_supported_window_sizes() {
        for (w, h) in [(700, 620), (1100, 820)] {
            let mut s = Session::new(World::new(), HudConfig::immersive(), w, h);
            s.world
                .spawn_assembler(30, 30, Dir::East, crate::RecipeId::IronGear);
            s.selected_cell = Some((30, 30));
            let mut ui = DesktopUi::default();
            paint(&mut ui, &s, w, h);
            ui.scroll = 0;
            paint(&mut ui, &s, w, h);
            for a in [38, 39] {
                let hit = ui
                    .hits
                    .iter()
                    .find(|hit| {
                        hit.action
                            == if a == 38 {
                                Action::CopyConfiguration
                            } else {
                                Action::PasteConfiguration
                            }
                    })
                    .unwrap();
                let r = ui.physical_rect(hit.rect);
                assert!(r.y >= 0 && r.y + r.h <= h as i32);
                assert!(r.x >= 0 && r.x + r.w <= w as i32);
            }
        }
    }
}
