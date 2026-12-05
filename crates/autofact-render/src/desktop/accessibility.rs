use super::*;
// Global, independently checksummed UI options. Never alter world data or its format.
pub(super) const ISSUE_KINDS: [hud_feedback::IssueKind; 6] = [
    hud_feedback::IssueKind::Power,
    hud_feedback::IssueKind::Exhausted,
    hud_feedback::IssueKind::Output,
    hud_feedback::IssueKind::Input,
    hud_feedback::IssueKind::Project,
    hud_feedback::IssueKind::Science,
];
pub(super) fn issue_bit(kind: hud_feedback::IssueKind) -> u8 {
    1 << ISSUE_KINDS.iter().position(|k| *k == kind).unwrap()
}
pub(super) fn encode_ui_options(large: bool, mask: u8) -> String {
    let body = format!(
        "UI_OPTIONS 1\nlarge_text {}\nmuted_issues {}\n",
        u8::from(large),
        mask & 63
    );
    format!("{body}OPTIONS_END {:016x}\n", hud_signature(&body))
}
pub(super) fn decode_ui_options(rest: &str) -> Option<(bool, u8)> {
    let l: Vec<_> = rest.lines().collect();
    if l.len() != 3 {
        return None;
    }
    let large = match l[0] {
        "large_text 0" => false,
        "large_text 1" => true,
        _ => return None,
    };
    let mask = l[1].strip_prefix("muted_issues ")?.parse::<u8>().ok()?;
    if mask > 63 {
        return None;
    }
    let checksum = u64::from_str_radix(l[2].strip_prefix("OPTIONS_END ")?, 16).ok()?;
    let body = format!("UI_OPTIONS 1\n{}\n{}\n", l[0], l[1]);
    if checksum != hud_signature(&body) {
        return None;
    }
    Some((large, mask))
}
impl DesktopUi {
    pub(super) fn hud_font(&self, size: i32) -> i32 {
        if !self.large_hud_text {
            return size;
        }
        match size {
            10 => 12,
            11 => 13,
            12 => 14,
            14 => 17,
            _ => size,
        }
    }
    pub(super) fn issue_visible(&self, kind: hud_feedback::IssueKind) -> bool {
        self.muted_issues & issue_bit(kind) == 0
    }
    pub(super) fn accessibility_settings(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        c.text("GRÁFICOS E INTERFAZ", r.x + 24, r.y + 39, 22, true, TEXT);
        c.text(
            "Preferencias locales · no cambian reglas ni materiales",
            r.x + 24,
            r.y + 68,
            12,
            false,
            MUTED,
        );
        let saved_clip = c.clip;
        c.clip = Some(Rect::new(r.x + 16, r.y + 84, r.w - 32, r.h - 100));
        self.max_scroll = (750 - r.h).max(0);
        self.scroll = self.scroll.clamp(0, self.max_scroll);
        let r = Rect::new(r.x, r.y - self.scroll, r.w, r.h);
        let bw = (r.w - 58) / 2;
        self.button(
            c,
            Rect::new(r.x + 24, r.y + 92, bw, 48),
            "Sombras 2048",
            Action::Quality(false),
            !self.high_quality,
            true,
        );
        self.button(
            c,
            Rect::new(r.x + 34 + bw, r.y + 92, bw, 48),
            "Sombras 4096",
            Action::Quality(true),
            self.high_quality,
            true,
        );
        c.wrap("4096 requiere más memoria GPU; si no es compatible se usa 2048. CPU no usa estas sombras.",r.x+24,r.y+165,r.w-48,11,16,false,MUTED);
        c.text(
            "ESCALA GENERAL DE INTERFAZ",
            r.x + 24,
            r.y + 204,
            12,
            true,
            AMBER,
        );
        let step = (r.w - 68) / 3;
        for (i, percent) in UI_SCALES.iter().copied().enumerate() {
            self.button(
                c,
                Rect::new(r.x + 24 + i as i32 * (step + 10), r.y + 216, step, 36),
                &format!("{percent} %"),
                Action::UiScale(percent),
                self.ui_scale == percent,
                true,
            );
        }
        c.text(
            &format!(
                "Solicitada {} % · efectiva {} % · ajuste al tamaño de ventana",
                self.ui_scale,
                self.effective_percent()
            ),
            r.x + 24,
            r.y + 275,
            11,
            false,
            MUTED,
        );
        self.button(
            c,
            Rect::new(r.x + 24, r.y + 292, r.w - 48, 42),
            if self.large_hud_text {
                "Texto HUD: GRANDE"
            } else {
                "Texto HUD: NORMAL"
            },
            Action::LargeHudText,
            self.large_hud_text,
            true,
        );
        c.wrap("Refuerzo opcional de textos del HUD, además de la escala general. No modifica la cámara ni las reglas.",r.x+24,r.y + 359,r.w-48,12,18,false,MUTED);
        c.text("AVISOS VISIBLES", r.x + 24, r.y + 418, 17, true, AMBER);
        let groups = hud_feedback::groups(&s.world);
        for (i, kind) in ISSUE_KINDS.iter().copied().enumerate() {
            let x = r.x + 24 + (i % 2) as i32 * (bw + 10);
            let y = r.y + 437 + (i / 2) as i32 * 51;
            let count = groups
                .iter()
                .find(|g| g.kind == kind)
                .map_or(0, |g| g.cells.len());
            let label = format!(
                "{} {} · {}",
                if self.issue_visible(kind) {
                    "ON"
                } else {
                    "OFF"
                },
                kind.label(),
                count
            );
            self.button(
                c,
                Rect::new(x, y, bw, 43),
                &label,
                Action::ToggleIssue(kind),
                self.issue_visible(kind),
                true,
            );
        }
        self.button(
            c,
            Rect::new(r.x + 24, r.y + 605, r.w - 48, 40),
            "Mostrar todos los avisos",
            Action::RestoreAlerts,
            false,
            self.muted_issues != 0,
        );
        c.wrap("Ocultar un aviso no corrige su causa: la máquina conserva su estado en el inspector. Un botón en el HUD permite recuperar los avisos ocultos.",r.x+24,r.y + 674,r.w-48,12,19,false,MUTED);
        c.clip = saved_clip;
        c.text(
            "Rueda: desplazar ajustes · Esc: cerrar",
            r.x + 24,
            r.y + self.scroll + r.h - 5,
            10,
            false,
            MUTED,
        );
    }
}
#[cfg(test)]
mod accessibility_tests {
    use super::*;
    #[test]
    fn issue_filters_have_unique_bits() {
        let bits: Vec<_> = ISSUE_KINDS.iter().copied().map(issue_bit).collect();
        assert_eq!(bits.iter().fold(0, |a, b| a | b), 63);
        assert_eq!(bits.iter().sum::<u8>(), 63);
    }
    #[test]
    fn options_codec_roundtrips_and_rejects_corruption() {
        for large in [false, true] {
            for mask in 0..64 {
                let s = encode_ui_options(large, mask);
                assert_eq!(
                    decode_ui_options(s.strip_prefix("UI_OPTIONS 1\n").unwrap()),
                    Some((large, mask))
                );
                let bad = s.replace("muted_issues", "muted_iszues");
                assert!(decode_ui_options(bad.strip_prefix("UI_OPTIONS 1\n").unwrap()).is_none());
            }
        }
    }
    #[test]
    fn options_reject_unknown_or_oversized_fields() {
        assert!(decode_ui_options("large_text 9\nmuted_issues 0\nOPTIONS_END 0\n").is_none());
        assert!(decode_ui_options("large_text 1\nmuted_issues 255\nOPTIONS_END 0\n").is_none());
    }
    #[test]
    fn filters_and_legibility_do_not_mutate_or_reset_world() {
        let mut s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            1100,
            820,
        );
        let before = s.world.save_to_string();
        let mut u = DesktopUi::default();
        for k in ISSUE_KINDS {
            u.dispatch(&mut s, Action::ToggleIssue(k));
            assert!(!u.issue_visible(k));
        }
        u.dispatch(&mut s, Action::LargeHudText);
        assert_eq!(u.hud_font(11), 13);
        assert_eq!(s.world.save_to_string(), before);
        u.dispatch(&mut s, Action::RestoreAlerts);
        assert!(ISSUE_KINDS.iter().all(|k| u.issue_visible(*k)));
    }
    #[test]
    fn filtered_cards_and_icons_are_absent_but_recoverable() {
        let mut s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            1100,
            820,
        );
        let mut u = DesktopUi::default();
        u.muted_issues = 63;
        let mut pixels = vec![0; 1100 * 820];
        u.draw(&s, &mut pixels, 1100, 820);
        assert!(!u
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::LocateIssue(_))));
        assert!(u.hits.iter().any(|h| h.action == Action::RestoreAlerts));
        u.dispatch(&mut s, Action::RestoreAlerts);
        u.draw(&s, &mut pixels, 1100, 820);
        assert!(u
            .hits
            .iter()
            .any(|h| matches!(h.action, Action::LocateIssue(_))));
    }
    #[test]
    fn settings_controls_fit_native_window_and_own_input() {
        let s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            1100,
            820,
        );
        let mut u = DesktopUi::default();
        u.settings = true;
        let mut p = vec![0; 1100 * 820];
        u.draw(&s, &mut p, 1100, 820);
        assert_eq!(
            u.hits
                .iter()
                .filter(|h| matches!(h.action, Action::ToggleIssue(_)))
                .count(),
            6
        );
        for h in &u.hits {
            assert!(h.rect.y >= 0 && h.rect.y + h.rect.h <= 820);
        }
    }
}
