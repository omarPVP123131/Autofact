use super::*;
// Native startup and exit UI. Not enabled by reference/audit harnesses.
pub(super) use crate::native_flow::{Choice, NativeFlow, Screen};
impl DesktopUi {
    pub fn enable_native_lifecycle(&mut self) {
        self.lifecycle = Some(NativeFlow::default());
    }
    pub fn request_native_exit(&mut self, s: &mut Session) {
        if let Some(flow) = &mut self.lifecycle {
            if s.lan_client {
                flow.screen = Screen::Exited;
                self.lan.leave(s);
                return;
            }
            flow.request_exit(s);
            self.focused = None;
        }
    }
    pub fn native_exit_ready(&self) -> bool {
        self.lifecycle
            .as_ref()
            .is_some_and(|f| f.screen == Screen::Exited)
    }
    pub(super) fn lifecycle_open(&self) -> bool {
        self.lifecycle.as_ref().is_some_and(|f| f.blocks_play())
    }
    pub fn update_native<S: SaveStorage>(
        &mut self,
        s: &mut Session,
        dt: f32,
        w: usize,
        h: usize,
        input: &FrameInput,
        storage: &mut S,
    ) {
        let was_guest = s.lan_client;
        let mut lan = std::mem::take(&mut self.lan);
        lan.before_frame(s, dt);
        self.lan = lan;
        if was_guest && !s.lan_client {
            self.cancel_native_gestures(s);
            return;
        }
        self.receipt.remaining = (self.receipt.remaining - dt.max(0.)).max(0.);
        if std::mem::take(&mut self.lifecycle_block_frame) {
            return;
        }
        if input.load_pressed && !self.lifecycle_open() {
            self.stage_navigation_reload();
        }
        if let Some(flow) = &mut self.lifecycle {
            flow.update(s, dt, w, h, input, storage);
        } else {
            s.update(dt, w, h, input, storage);
        }
        let mut lan = std::mem::take(&mut self.lan);
        lan.after_frame(s, input);
        self.lan = lan;
        self.sync_navigation_world();
    }
    pub(super) fn request_replace(&mut self, s: &mut Session, choice: Choice) {
        self.close(s);
        self.system = false;
        if let Some(flow) = &mut self.lifecycle {
            flow.request_replace(
                s,
                choice,
                self.physical_viewport.0.max(64) as usize,
                self.physical_viewport.1.max(64) as usize,
            );
        }
        self.sync_navigation_world();
        self.lifecycle_block_frame = true;
    }
    pub(super) fn lifecycle_action(&mut self, s: &mut Session, choice: Choice) {
        self.suppress_pointer = true;
        if let Some(flow) = &mut self.lifecycle {
            let mut disk = crate::native_storage::FileSaveStorage::new(&self.save_path);
            flow.choose(
                choice,
                s,
                &mut disk,
                self.physical_viewport.0.max(64) as usize,
                self.physical_viewport.1.max(64) as usize,
            );
            self.focused = None;
        }
        self.sync_navigation_world();
    }
    pub(super) fn lifecycle_input(&mut self, s: &mut Session, input: &mut FrameInput, keys: Keys) {
        self.lifecycle_block_frame = true;
        let screen = self.lifecycle.as_ref().unwrap().screen;
        let mut action = None;
        if keys.escape {
            action = Some(if screen == Screen::ConfirmExit {
                Choice::CancelExit
            } else {
                Choice::RequestExit
            });
        } else if input.save_pressed && screen == Screen::ConfirmExit {
            action = Some(Choice::SaveExit);
        } else if input.load_pressed && screen == Screen::Start {
            action = Some(Choice::Continue);
        } else if input.new_starter_pressed && screen == Screen::Start {
            action = Some(Choice::New);
        }
        if keys.tab {
            let enabled: Vec<_> = self
                .hits
                .iter()
                .enumerate()
                .filter(|(_, h)| h.enabled)
                .map(|(i, _)| i)
                .collect();
            if !enabled.is_empty() {
                let pos = self
                    .focused
                    .and_then(|i| enabled.iter().position(|&j| i == j));
                let next = match pos {
                    Some(i) if keys.shift => (i + enabled.len() - 1) % enabled.len(),
                    Some(i) => (i + 1) % enabled.len(),
                    None => 0,
                };
                self.focused = Some(enabled[next]);
            }
        }
        let clicked = if input.left_pressed {
            self.hover.and_then(|(x, y)| {
                self.hits
                    .iter()
                    .find(|h| h.enabled && h.rect.contains(x, y))
                    .map(|h| h.action)
            })
        } else {
            None
        };
        if let Some(Action::Lifecycle(c)) = clicked {
            action = Some(c);
        }
        if keys.activate {
            let selected = self
                .focused
                .and_then(|i| self.hits.get(i))
                .filter(|h| h.enabled)
                .map(|h| h.action);
            action = Some(match selected {
                Some(Action::Lifecycle(c)) => c,
                _ if screen == Screen::ConfirmExit => Choice::CancelExit,
                _ if self.save_path.is_file() => Choice::Continue,
                _ => Choice::New,
            });
        }
        *input = FrameInput::default();
        if let Some(action) = action {
            self.lifecycle_action(s, action);
        }
    }
    pub(super) fn lifecycle_draw(&mut self, c: &mut Canvas, w: i32, h: i32) {
        self.hits.clear();
        c.rect(Rect::new(0, 0, w, h), 0xdf080e15, 0);
        let pw = (w - 32).min(700).max(240);
        let ph = (h - 24).min(500).max(300);
        let r = Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph);
        c.panel(r, AMBER);
        let flow = self.lifecycle.as_ref().unwrap();
        let screen = flow.screen;
        let error = flow.error.clone();
        let replacing = flow.pending_replace.is_some();
        let title = if screen == Screen::Start {
            "AUTOFACT · ESCRITORIO"
        } else if replacing {
            "¿REEMPLAZAR ESTA FÁBRICA?"
        } else {
            "¿GUARDAR ANTES DE SALIR?"
        };
        c.text(title, r.x + 24, r.y + 43, 22, true, TEXT);
        c.text(
            if screen == Screen::Start {
                "Elige cómo empezar. El mundo espera tu decisión."
            } else {
                "Hay cambios desde el último guardado. La simulación está detenida."
            },
            r.x + 24,
            r.y + 78,
            12,
            false,
            MUTED,
        );
        let options = if screen == Screen::Start {
            vec![
                ("Continuar [F9]", Choice::Continue, self.save_path.is_file()),
                ("Nueva partida [N]", Choice::New, true),
                ("Fábrica de prueba", Choice::Demo, true),
                ("Salir", Choice::RequestExit, true),
            ]
        } else {
            vec![
                (
                    if replacing {
                        "Guardar y continuar [F5]"
                    } else {
                        "Guardar y salir [F5]"
                    },
                    Choice::SaveExit,
                    true,
                ),
                (
                    if replacing {
                        "Descartar y continuar"
                    } else {
                        "Salir sin guardar"
                    },
                    Choice::DiscardExit,
                    true,
                ),
                ("Cancelar [Esc]", Choice::CancelExit, true),
            ]
        };
        for (i, (label, choice, enabled)) in options.iter().enumerate() {
            self.button(
                c,
                Rect::new(r.x + 24, r.y + 106 + i as i32 * 48, r.w - 48, 40),
                label,
                Action::Lifecycle(*choice),
                self.focused == Some(i),
                *enabled,
            );
        }
        let footer = r.y + r.h - 108;
        if !error.is_empty() {
            c.text(
                "No se realizó la operación. Tu sesión sigue disponible.",
                r.x + 24,
                footer,
                12,
                true,
                AMBER,
            );
            let short: String = error
                .chars()
                .take(((r.w - 48) / 6).max(12) as usize)
                .collect();
            c.text(&short, r.x + 24, footer + 23, 11, false, AMBER);
        } else if screen == Screen::Start {
            c.text(
                if self.save_path.is_file() {
                    "Nueva partida no reemplaza el archivo hasta que guardes."
                } else {
                    "No hay partida guardada en esta ubicación."
                },
                r.x + 24,
                footer,
                12,
                false,
                MUTED,
            );
        }
        let path = format!("Partida: {}", self.save_path.display());
        let short: String = path
            .chars()
            .take(((r.w - 48) / 6).max(12) as usize)
            .collect();
        c.text(&short, r.x + 24, r.y + r.h - 42, 10, false, MUTED);
        c.text(
            "Tab: elegir · Enter: confirmar · Esc: volver/salir",
            r.x + 24,
            r.y + r.h - 20,
            11,
            false,
            MUTED,
        );
    }
}
