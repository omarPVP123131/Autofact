use super::*;
// One shared logical-coordinate transform for both UI layers, hit testing and overlays.
// Physical world camera/picking never use logical viewport dimensions.
pub(super) const UI_SCALES: [u16; 3] = [100, 125, 150];
pub(super) fn encode_ui_scale(percent: u16) -> String {
    let value = if UI_SCALES.contains(&percent) {
        percent
    } else {
        100
    };
    let body = format!("UI_SCALE 1\npercent {value}\n");
    format!("{body}SCALE_END {:016x}\n", hud_signature(&body))
}
pub(super) fn decode_ui_scale(text: &str) -> Option<u16> {
    let mut lines = text.lines();
    let value = lines.next()?.strip_prefix("percent ")?.parse().ok()?;
    if !UI_SCALES.contains(&value) {
        return None;
    }
    let sum = u64::from_str_radix(lines.next()?.strip_prefix("SCALE_END ")?, 16).ok()?;
    if lines.next().is_some() {
        return None;
    }
    (sum == hud_signature(&format!("UI_SCALE 1\npercent {value}\n"))).then_some(value)
}
impl DesktopUi {
    pub(super) fn prepare_ui_viewport(&mut self, w: usize, h: usize) -> (usize, usize) {
        self.physical_viewport = (w.max(1) as i32, h.max(1) as i32);
        let wanted = self.ui_scale as f64 / 100.;
        // A bounded logical work area keeps the map/HUD usable. Explicit automatic
        // fit can reduce the requested scale (even below 100% for tiny windows).
        let scale = wanted.min(w as f64 / 800.).min(h as f64 / 600.).max(0.01);
        let lw = ((w as f64 / scale).floor() as usize).max(1);
        let lh = ((h as f64 / scale).floor() as usize).max(1);
        self.viewport = (lw as i32, lh as i32);
        (lw, lh)
    }
    pub(super) fn ui_pointer(&self, x: f32, y: f32) -> (f32, f32) {
        (
            x * self.viewport.0 as f32 / self.physical_viewport.0.max(1) as f32,
            y * self.viewport.1 as f32 / self.physical_viewport.1.max(1) as f32,
        )
    }
    pub(super) fn ui_project(&self, s: &Session, wx: f32, wy: f32) -> (f32, f32) {
        let (x, y) = s.cam.world_to_screen(wx, wy);
        self.ui_pointer(x, y)
    }
    pub(super) fn physical_rect(&self, r: Rect) -> Rect {
        let edge = |v: i32, logical: i32, physical: i32| {
            ((v as f64 * physical as f64 / logical.max(1) as f64).ceil()) as i32
        };
        let x = edge(r.x, self.viewport.0, self.physical_viewport.0);
        let y = edge(r.y, self.viewport.1, self.physical_viewport.1);
        Rect::new(
            x,
            y,
            edge(r.x + r.w, self.viewport.0, self.physical_viewport.0) - x,
            edge(r.y + r.h, self.viewport.1, self.physical_viewport.1) - y,
        )
    }
    pub(super) fn effective_percent(&self) -> u16 {
        (100. * self.physical_viewport.0 as f64 / self.viewport.0.max(1) as f64).round() as u16
    }
    pub(super) fn draw_scaled_layer(
        &mut self,
        s: &Session,
        buffer: &mut [u32],
        w: usize,
        h: usize,
        foreground: bool,
    ) {
        let (lw, lh) = self.prepare_ui_viewport(w, h);
        if (lw, lh) == (w, h) {
            if foreground {
                self.draw_foreground_logical(s, buffer, w, h)
            } else {
                self.draw_background_logical(s, buffer, w, h)
            }
            return;
        }
        let mut logical = std::mem::take(&mut self.scale_pixels);
        logical.resize(lw * lh, 0);
        if foreground {
            self.draw_foreground_logical(s, &mut logical, lw, lh)
        } else {
            self.draw_background_logical(s, &mut logical, lw, lh)
        }
        // Exact integer nearest-neighbour sampling, including transparent texels.
        // The inverse pointer transform and exported hit rectangles use these same edges.
        for y in 0..h {
            let row = (y * lh / h) * lw;
            for x in 0..w {
                buffer[y * w + x] = logical[row + x * lw / w];
            }
        }
        self.scale_pixels = logical;
    }
    pub(crate) fn draw_background(&mut self, s: &Session, b: &mut [u32], w: usize, h: usize) {
        self.draw_scaled_layer(s, b, w, h, false)
    }
    pub(crate) fn draw_foreground(&mut self, s: &Session, b: &mut [u32], w: usize, h: usize) {
        self.draw_scaled_layer(s, b, w, h, true)
    }
}
#[cfg(test)]
mod scaling_tests {
    use super::*;
    #[test]
    fn scale_codec_is_bounded_and_checked() {
        for p in UI_SCALES {
            let s = encode_ui_scale(p);
            assert_eq!(
                decode_ui_scale(s.strip_prefix("UI_SCALE 1\n").unwrap()),
                Some(p)
            );
            assert!(decode_ui_scale(
                s.replace("percent", "perxent")
                    .strip_prefix("UI_SCALE 1\n")
                    .unwrap()
            )
            .is_none());
        }
        assert!(decode_ui_scale("percent 250\nSCALE_END 0\n").is_none());
    }
    #[test]
    fn sampling_edges_and_inverse_pointer_agree_every_pixel() {
        for (w, h) in [
            (800, 600),
            (1100, 820),
            (1200, 900),
            (1600, 1200),
            (640, 480),
        ] {
            for p in UI_SCALES {
                let mut ui = DesktopUi::default();
                ui.ui_scale = p;
                let (lw, lh) = ui.prepare_ui_viewport(w, h);
                assert!(lw >= 800 && lh >= 600);
                let r = Rect::new(111, 89, 173, 57);
                let physical = ui.physical_rect(r);
                for x in 0..w {
                    let logical = x * lw / w;
                    assert_eq!(
                        x as i32 >= physical.x && (x as i32) < physical.x + physical.w,
                        logical >= 111 && logical < 284
                    );
                }
                let point = ui.ui_pointer(
                    (physical.x + physical.w / 2) as f32,
                    (physical.y + physical.h / 2) as f32,
                );
                assert!(r.contains(point.0, point.1));
            }
        }
    }
    #[test]
    fn scale_change_does_not_change_world_or_camera() {
        let mut s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            1200,
            900,
        );
        let before = s.world.save_to_string();
        let cam = format!("{:?}", s.cam);
        let player = (s.player_x, s.player_y);
        let mut ui = DesktopUi::default();
        for p in UI_SCALES {
            ui.dispatch(&mut s, Action::UiScale(p));
            ui.draw(&s, &mut vec![0; 1200 * 900], 1200, 900);
            assert_eq!(before, s.world.save_to_string());
            assert_eq!(cam, format!("{:?}", s.cam));
            assert_eq!(player, (s.player_x, s.player_y));
        }
    }
    #[test]
    fn compact_hud_controls_do_not_overlap_and_are_visible() {
        let s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            1200,
            900,
        );
        for (w, h) in [(800, 600), (1100, 820), (1200, 900)] {
            for p in UI_SCALES {
                let mut ui = DesktopUi::default();
                ui.ui_scale = p;
                ui.draw(&s, &mut vec![0; w * h], w, h);
                let top: Vec<_> = ui
                    .hits
                    .iter()
                    .filter(|h| {
                        matches!(
                            h.action,
                            Action::System
                                | Action::Inventory
                                | Action::Map
                                | Action::Pause
                                | Action::Command(31)
                                | Action::Command(29)
                        )
                    })
                    .collect();
                for a in &top {
                    let r = ui.physical_rect(a.rect);
                    assert!(
                        r.x >= 0 && r.y >= 0 && r.x + r.w <= w as i32 && r.y + r.h <= h as i32,
                        "{:?}",
                        a.action
                    );
                }
                for (i, a) in top.iter().enumerate() {
                    for b in &top[i + 1..] {
                        assert!(
                            intersection(a.rect, b.rect).w <= 0
                                || intersection(a.rect, b.rect).h <= 0,
                            "{:?} overlaps {:?}",
                            a.action,
                            b.action
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn scale_preferences_roundtrip_and_legacy_survives_corruption() {
        let path = std::env::temp_dir().join(format!("autofact-scale-{}.cfg", std::process::id()));
        let mut ui = DesktopUi::default();
        ui.large_hud_text = true;
        ui.muted_issues = 9;
        ui.quickbar.swap(0, 1);
        for scale in UI_SCALES {
            ui.ui_scale = scale;
            ui.save_preferences(&path).unwrap();
            let mut loaded = DesktopUi::default();
            loaded.load_preferences(&path);
            assert_eq!(loaded.ui_scale, scale);
            assert!(loaded.large_hud_text);
            assert_eq!(loaded.muted_issues, 9);
            assert_eq!(loaded.quickbar, ui.quickbar);
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let corrupt = text.replace("percent 150", "percent 125");
        std::fs::write(&path, corrupt).unwrap();
        let mut loaded = DesktopUi::default();
        loaded.load_preferences(&path);
        assert_eq!(loaded.ui_scale, 100);
        assert!(loaded.large_hud_text);
        assert_eq!(loaded.muted_issues, 9);
        std::fs::write(&path, text.split("UI_SCALE 1").next().unwrap()).unwrap();
        let mut loaded = DesktopUi::default();
        loaded.load_preferences(&path);
        assert_eq!(loaded.ui_scale, 100);
        assert!(loaded.large_hud_text);
        assert_eq!(loaded.muted_issues, 9);
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn scaled_mouse_click_matches_render_and_world_pointer_stays_physical() {
        for percent in UI_SCALES {
            let mut s = Session::new(
                crate::World::demo(),
                crate::HudConfig::from_preset("immersive"),
                1200,
                900,
            );
            let mut ui = DesktopUi::default();
            ui.ui_scale = percent;
            let mut b = vec![0; 1200 * 900];
            ui.draw(&s, &mut b, 1200, 900);
            let hit = ui.physical_rect(
                ui.hits
                    .iter()
                    .find(|h| h.action == Action::Pause)
                    .unwrap()
                    .rect,
            );
            let mut f = FrameInput {
                mouse_pos: Some(((hit.x + hit.w / 2) as f32, (hit.y + hit.h / 2) as f32)),
                left_pressed: true,
                ..Default::default()
            };
            let before = s.paused;
            assert!(ui.input(&mut s, &mut f, Keys::default()));
            assert_ne!(before, s.paused);
            assert!(!f.left_pressed);
            ui.draw(&s, &mut b, 1200, 900);
            let mut f = FrameInput {
                mouse_pos: Some((320., 250.)),
                ..Default::default()
            };
            assert!(!ui.input(&mut s, &mut f, Keys::default()));
            assert_eq!(f.mouse_pos, Some((320., 250.)));
        }
    }
    #[test]
    fn small_window_settings_and_all_twelve_markers_are_reachable() {
        let mut s = Session::new(
            crate::World::demo(),
            crate::HudConfig::from_preset("immersive"),
            800,
            600,
        );
        let mut ui = DesktopUi::default();
        ui.ui_scale = 150;
        ui.settings = true;
        let mut b = vec![0; 800 * 600];
        ui.draw(&s, &mut b, 800, 600);
        for scale in UI_SCALES {
            assert!(ui.hits.iter().any(|h| h.action == Action::UiScale(scale)));
        }
        let mut found = std::collections::HashSet::new();
        for _ in 0..10 {
            for h in &ui.hits {
                assert!(h.rect.y >= 0 && h.rect.y + h.rect.h <= 600);
                if let Action::ToggleIssue(k) = h.action {
                    found.insert(issue_bit(k));
                }
            }
            let mut f = FrameInput {
                mouse_pos: Some((400., 450.)),
                scroll_y: -2.,
                ..Default::default()
            };
            ui.input(&mut s, &mut f, Keys::default());
            ui.draw(&s, &mut b, 800, 600);
        }
        assert_eq!(found.len(), 6);
        assert!(ui.hits.iter().any(|h| h.action == Action::RestoreAlerts));
        ui.settings = false;
        ui.dispatch(&mut s, Action::Map);
        for _ in 0..12 {
            ui.dispatch(&mut s, Action::MarkerAdd);
        }
        let mut seen = std::collections::HashSet::new();
        for _ in 0..4 {
            ui.draw(&s, &mut b, 800, 600);
            for h in &ui.hits {
                assert!(h.rect.y >= 0 && h.rect.y + h.rect.h <= 600);
                if let Action::MarkerSelect(i) = h.action {
                    seen.insert(i);
                }
            }
            ui.dispatch(&mut s, Action::MarkerPage);
        }
        assert_eq!(seen.len(), 12);
    }
}
