//! Reuse the existing status lane on inspection hover. No panel, hit, or persistent warning.
use super::*;
impl DesktopUi {
    pub(super) fn hovered_machine_signal(
        &self,
        s: &Session,
    ) -> Option<((i32, i32), crate::machine_signal::Signal)> {
        if s.tool != Tool::Inspect || self.modal(s) || self.system || !s.status.is_empty() {
            return None;
        }
        let (mx, my) = self.hover?;
        if mx < 16.
            || mx > self.viewport.0 as f32 - 250.
            || my < 112.
            || my > self.viewport.1 as f32 - 100.
            || self.hits.iter().any(|h| h.rect.contains(mx, my))
        {
            return None;
        }
        let (x, y) = s.hover_cell?;
        let id = s.world.entity_at(x, y)?;
        let pos = s.world.positions.get(id)?;
        Some((
            (pos.x, pos.y),
            crate::machine_signal::inspect(&s.world, id, s.paused)?,
        ))
    }
    pub(super) fn machine_signal_caption(&self, s: &Session) -> Option<(String, u32)> {
        let ((x, y), signal) = self.hovered_machine_signal(s)?;
        let id = s.world.entity_at(x, y)?;
        let kind = s.world.kind_of(id)?;
        let pause = if signal.globally_paused && signal.label != "Pausa global" {
            " · pausa global"
        } else {
            ""
        };
        Some((
            format!("{} ({x},{y}) · {}{pause}", kind.short_es(), signal.label),
            signal.color,
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hover_reuses_status_lane_without_hits_or_mutation_and_defers_to_feedback() {
        let mut w = crate::World::new();
        w.spawn_smelter(6, 4, Dir::East, 1.);
        let mut s = Session::new(w, crate::HudConfig::immersive(), 1100, 820);
        s.tool = Tool::Inspect;
        s.hover_cell = Some((7, 5));
        let mut u = DesktopUi::default();
        u.hover = Some((300., 300.));
        let before = s.world.save_to_string();
        let n = u.hits.len();
        assert!(u
            .machine_signal_caption(&s)
            .unwrap()
            .0
            .contains("Falta mineral de entrada"));
        s.paused = true;
        assert!(u
            .machine_signal_caption(&s)
            .unwrap()
            .0
            .contains("pausa global"));
        assert_eq!(u.hits.len(), n);
        assert_eq!(s.world.save_to_string(), before);
        s.set_status("Guardado");
        assert!(u.machine_signal_caption(&s).is_none());
        s.status.clear();
        s.tool = Tool::Build(BuildKind::Belt);
        assert!(u.machine_signal_caption(&s).is_none());
        s.tool = Tool::Inspect;
        u.inventory = true;
        assert!(u.machine_signal_caption(&s).is_none());
        u.inventory = false;
        u.hit(Rect::new(290, 290, 40, 40), Action::Radar, "HUD", true);
        assert!(u.machine_signal_caption(&s).is_none());
    }
    #[test]
    fn guest_hover_does_not_queue_commands() {
        let mut w = crate::World::new();
        w.spawn_smelter(6, 4, Dir::East, 1.);
        let mut s = Session::new(w, crate::HudConfig::immersive(), 1100, 820);
        s.lan_client = true;
        s.tool = Tool::Inspect;
        s.hover_cell = Some((6, 4));
        let mut u = DesktopUi::default();
        u.hover = Some((300., 300.));
        let before = s.world.save_to_string();
        assert!(u.machine_signal_caption(&s).is_some());
        assert!(s.lan_commands.is_empty());
        assert_eq!(s.world.save_to_string(), before);
    }
}
