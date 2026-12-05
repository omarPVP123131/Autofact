//! Native LAN menu, guest action policy and lifecycle integration.
use super::*;
impl DesktopUi {
    pub(crate) fn init_native_lan(&mut self, s: &mut Session) {
        let args: Vec<String> = std::env::args().collect();
        let action = if args.iter().any(|a| a == "--lan-host") {
            Some(Action::LanHost)
        } else if let Some(i) = args.iter().position(|a| a == "--lan-join") {
            self.lan.manual = args.get(i + 1).cloned().unwrap_or_default();
            Some(Action::LanConnect)
        } else {
            None
        };
        if let Some(a) = action {
            if let Some(f) = &mut self.lifecycle {
                f.screen = Screen::Playing;
            }
            self.dispatch(s, a);
        }
    }
    pub(super) fn lan_action(&mut self, s: &mut Session, a: Action) -> bool {
        let result = match a {
            Action::LanHost => self.lan.host(s),
            Action::LanRetry => self.lan.retry(s),
            Action::LanScan => self.lan.scan(),
            Action::LanJoin(i) => {
                let addr = self
                    .lan
                    .scanner
                    .as_ref()
                    .and_then(|scan| scan.found.get(i))
                    .map(|f| f.addr);
                if let Some(addr) = addr {
                    self.lan.join(s, addr)
                } else {
                    Err("La partida ya no está en la lista; busca de nuevo".into())
                }
            }
            Action::LanManual => {
                self.lan.manual_open = !self.lan.manual_open;
                Ok(())
            }
            Action::LanConnect => {
                let text = self.lan.manual.trim();
                let text = if text.contains(':') {
                    text.to_string()
                } else {
                    format!("{text}:{}", autofact_net::GAME_PORT)
                };
                match text.parse::<std::net::SocketAddr>() {
                    Ok(addr)
                        if addr.is_ipv4()
                            && !addr.ip().is_unspecified()
                            && !addr.ip().is_multicast() =>
                    {
                        self.lan.join(s, addr)
                    }
                    _ => Err("Usa una IPv4 local, por ejemplo 192.168.1.20:45835".into()),
                }
            }
            Action::LanLeave => {
                self.lan.leave(s);
                Ok(())
            }
            _ => return false,
        };
        if let Err(e) = result {
            self.lan.status = e.clone();
            s.set_status(e);
        }
        self.construction.route = None;
        self.suppress_pointer = true;
        true
    }
    pub(super) fn lan_filter_input(
        &mut self,
        s: &mut Session,
        input: &mut FrameInput,
        keys: &mut Keys,
    ) {
        if self.lan.active() {
            input.new_starter_pressed = false;
            input.load_pressed = false;
        }
        if s.lan_client {
            input.save_pressed = false;
        }
        if self.system && self.lan.manual_open {
            for c in keys
                .text
                .iter()
                .take(keys.text_len as usize)
                .copied()
                .chain(keys.character)
            {
                if (c.is_ascii_digit() || c == '.' || c == ':') && self.lan.manual.len() < 32 {
                    self.lan.manual.push(c);
                }
            }
            if keys.backspace {
                self.lan.manual.pop();
            }
            if keys.activate {
                self.dispatch(s, Action::LanConnect);
            }
            keys.text_len = 0;
            keys.character = None;
            keys.backspace = false;
            keys.activate = false;
            keys.digit = None;
            input.tool_hotkey = None;
        }
    }
    pub(super) fn lan_guest_action_allowed(a: Action) -> bool {
        matches!(
            a,
            Action::StartupToggle
                | Action::StartupFocus
                | Action::BeltRemovalMode
                | Action::BeltRouteMode
                | Action::BeltRouteOrder
                | Action::LanLeave
                | Action::AudioMute
                | Action::Close
                | Action::Inventory
                | Action::Catalog
                | Action::Tab(_)
                | Action::Category(_)
                | Action::Tool(_)
                | Action::Rotate
                | Action::Flow
                | Action::Night
                | Action::System
                | Action::Focus
                | Action::Zoom(_)
                | Action::Radar
                | Action::Map
                | Action::MapSurface
                | Action::MapZoom(_)
                | Action::MapCenter(_)
                | Action::MapPan(_, _)
                | Action::FollowEngineer
                | Action::GuideBase
                | Action::FocusDestination
                | Action::ClearDestination
                | Action::LocateIssue(_)
                | Action::InspectMachine(_, _)
                | Action::NextIssues
                | Action::Settings
                | Action::Quality(_)
                | Action::LargeHudText
                | Action::UiScale(_)
                | Action::ToggleIssue(_)
                | Action::RestoreAlerts
                | Action::Lifecycle(Choice::RequestExit)
        )
    }
    pub(super) fn draw_lan_menu(&mut self, c: &mut Canvas, y: i32) {
        let label = if self.lan.active() {
            "Desconectar LAN"
        } else {
            "Alojar cooperativo LAN"
        };
        let action = if self.lan.active() {
            Action::LanLeave
        } else {
            Action::LanHost
        };
        self.button(c, Rect::new(12, y, 210, 35), label, action, false, true);
        self.button(
            c,
            Rect::new(12, y + 40, 210, 35),
            "Buscar partidas LAN",
            Action::LanScan,
            false,
            !self.lan.active(),
        );
        self.button(
            c,
            Rect::new(12, y + 80, 210, 35),
            "Conectar por IP…",
            Action::LanManual,
            self.lan.manual_open,
            !self.lan.active(),
        );
        self.button(
            c,
            Rect::new(12, y + 120, 210, 35),
            "Reintentar LAN",
            Action::LanRetry,
            false,
            self.lan.can_retry(),
        );
        c.rect(Rect::new(235, 60, 820, 108), PANEL, 0);
        c.text(&self.lan.status, 245, 76, 11, false, MUTED);
        c.text(&self.lan.connection_detail(), 245, 98, 11, false, MUTED);
        for (i, line) in self.lan.metrics_lines().iter().enumerate() {
            c.text(line, 245, 120 + i as i32 * 20, 11, false, MUTED);
        }
        let found: Vec<_> = self
            .lan
            .scanner
            .as_ref()
            .map(|scan| scan.found.iter().map(|f| f.addr.to_string()).collect())
            .unwrap_or_default();
        for (i, addr) in found.iter().take(4).enumerate() {
            self.button(
                c,
                Rect::new(235, 180 + i as i32 * 38, 360, 33),
                &format!("Unirse: {addr}"),
                Action::LanJoin(i),
                false,
                !self.lan.active(),
            );
        }
        if self.lan.manual_open {
            c.rect(Rect::new(235, 380, 470, 88), PANEL, 0);
            c.text(
                &format!("IP: {}_", self.lan.manual),
                245,
                400,
                13,
                false,
                TEXT,
            );
            self.button(
                c,
                Rect::new(245, 423, 220, 33),
                "Conectar [Enter]",
                Action::LanConnect,
                false,
                !self.lan.active(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guest_ui_does_not_mutate_or_save() {
        let mut s = Session::new(
            crate::World::demo(),
            crate::HudConfig::immersive(),
            1100,
            820,
        );
        s.lan_client = true;
        let before = s.world.save_to_string();
        let mode = s.build_mode;
        let mut ui = DesktopUi::default();
        for a in [
            Action::Save,
            Action::Load,
            Action::New,
            Action::Demo,
            Action::Mode,
            Action::Pause,
            Action::Command(1), // no initial snapshot: must not even queue a setting
            Action::Craft(1),
            Action::Cancel(0),
            Action::StartResearch,
            Action::PasteConfiguration,
        ] {
            ui.dispatch(&mut s, a);
        }
        assert_eq!(before, s.world.save_to_string());
        assert_eq!(mode, s.build_mode);
        assert!(!s.paused);
    }
    #[test]
    fn mute_preference_roundtrips_without_losing_scale() {
        let path =
            std::env::temp_dir().join(format!("autofact-audio-prefs-{}.cfg", std::process::id()));
        let mut ui = DesktopUi::default();
        ui.audio_muted = true;
        ui.ui_scale = 150;
        ui.large_hud_text = true;
        ui.save_preferences(&path).unwrap();
        let mut next = DesktopUi::default();
        next.load_preferences(&path);
        assert!(next.audio_muted);
        assert!(next.large_hud_text);
        assert_eq!(next.ui_scale, 150);
        std::fs::remove_file(path).unwrap();
    }
}
