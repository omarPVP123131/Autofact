use super::*;
// Expanded native atlas: separate camera, bounded personal markers, no world mutation.
pub(super) const MAX_MARKERS: usize = 12;
pub(super) struct Atlas {
    pub(super) open: bool,
    pub(super) center: (f32, f32), // cells, not pixels
    pub(super) scale: f32,         // screen pixels per cell
    pub(super) selected: Option<usize>,
    pub(super) marker_page: usize,
    pub(super) editing: bool,
    pub(super) name: String,
    pub(super) point: Option<(f32, f32)>,
}
impl Default for Atlas {
    fn default() -> Self {
        Self {
            open: false,
            center: (0., 0.),
            scale: 4.,
            selected: None,
            marker_page: 0,
            editing: false,
            name: String::new(),
            point: None,
        }
    }
}
pub(super) fn decode_markers(lines: &[&str]) -> Option<Vec<Destination>> {
    if lines.is_empty() {
        return Some(vec![]);
    }
    let head: Vec<_> = lines.first()?.split_whitespace().collect();
    if head.len() != 3 || head[..2] != ["MARKERS", "1"] {
        return None;
    }
    let n = head[2].parse::<usize>().ok()?;
    if n > MAX_MARKERS || lines.len() != n + 2 {
        return None;
    }
    let end: Vec<_> = lines.last()?.split_whitespace().collect();
    let body = format!("{}\n", lines[..n + 1].join("\n"));
    if end.len() != 2
        || end[0] != "MARKERS_END"
        || u64::from_str_radix(end[1], 16).ok()? != hud_signature(&body)
    {
        return None;
    }
    lines[1..n + 1]
        .iter()
        .map(|l| {
            let f: Vec<_> = l.split_whitespace().collect();
            if f.len() != 3 {
                return None;
            }
            let x = f[0].parse::<f32>().ok()?;
            let y = f[1].parse::<f32>().ok()?;
            if !x.is_finite() || !y.is_finite() || x.abs() > 1_100_000. || y.abs() > 1_100_000. {
                return None;
            }
            let name = parse_name(f[2])?;
            if name.chars().count() > 32 {
                return None;
            }
            Some(Destination { x, y, name })
        })
        .collect()
}

impl DesktopUi {
    pub(super) fn map_rect(&self) -> Rect {
        Rect::new(
            32,
            100,
            (self.viewport.0 - 340).max(120),
            (self.viewport.1 - 156).max(120),
        )
    }
    pub(super) fn map_world(&self, x: f32, y: f32) -> (f32, f32) {
        let r = self.map_rect();
        (
            self.atlas.center.0 + (x - r.x as f32 - r.w as f32 / 2.) / self.atlas.scale,
            self.atlas.center.1 + (y - r.y as f32 - r.h as f32 / 2.) / self.atlas.scale,
        )
    }
    pub(super) fn map_action(&mut self, s: &mut Session, a: Action) {
        match a {
            Action::MarkerPage => {
                self.atlas.marker_page += 1;
            }
            Action::Map => {
                let open = !self.atlas.open;
                self.close(s);
                self.system = false;
                self.atlas.open = open;
                self.atlas.center = (
                    s.player_x / crate::CELL as f32,
                    s.player_y / crate::CELL as f32,
                );
                self.atlas.point = None;
                self.atlas.selected = None;
            }
            Action::MapZoom(inside) => {
                self.atlas.scale =
                    (self.atlas.scale * if inside { 2. } else { 0.5 }).clamp(0.5, 16.)
            }
            Action::MapCenter(base) => {
                self.atlas.center = if base {
                    (
                        crate::ESCAPE_POD_WORLD_X / crate::CELL as f32,
                        crate::ESCAPE_POD_WORLD_Y / crate::CELL as f32,
                    )
                } else {
                    (
                        s.player_x / crate::CELL as f32,
                        s.player_y / crate::CELL as f32,
                    )
                };
            }
            Action::MapPan(x, y) => {
                self.atlas.center.0 = (self.atlas.center.0 + x as f32 * 24. / self.atlas.scale)
                    .clamp(-30000., 30000.);
                self.atlas.center.1 = (self.atlas.center.1 + y as f32 * 24. / self.atlas.scale)
                    .clamp(-30000., 30000.);
            }
            Action::MapSurface => {
                if let Some((x, y)) = self.hover {
                    self.atlas.point = Some(self.map_world(x, y));
                }
            }
            Action::MarkerSelect(i) => {
                if let Some(d) = self.navigation.markers.get(i) {
                    self.atlas.selected = Some(i);
                    self.atlas.point = Some((d.x / crate::CELL as f32, d.y / crate::CELL as f32));
                    self.atlas.editing = false;
                }
            }
            Action::MarkerAdd => {
                if self.navigation.markers.len() < MAX_MARKERS {
                    let (x, y) = self.atlas.point.unwrap_or((
                        s.player_x / crate::CELL as f32,
                        s.player_y / crate::CELL as f32,
                    ));
                    self.navigation.markers.push(Destination {
                        name: format!("Zona {}", self.navigation.markers.len() + 1),
                        x: x * crate::CELL as f32,
                        y: y * crate::CELL as f32,
                    });
                    self.atlas.selected = Some(self.navigation.markers.len() - 1);
                }
            }
            Action::MarkerGuide => {
                if let Some(d) = self
                    .atlas
                    .selected
                    .and_then(|i| self.navigation.markers.get(i))
                {
                    self.navigation.destination = Some(d.clone());
                    s.pan_to_cell(
                        d.x / crate::CELL as f32,
                        d.y / crate::CELL as f32,
                        self.physical_viewport.0 as usize,
                        self.physical_viewport.1 as usize,
                    );
                    self.atlas.open = false;
                    self.suppress_pointer = true;
                }
            }
            Action::MarkerRename => {
                if let Some(d) = self
                    .atlas
                    .selected
                    .and_then(|i| self.navigation.markers.get(i))
                {
                    self.atlas.name = d.name.clone();
                    self.atlas.editing = true;
                }
            }
            Action::MarkerCommit => {
                let name = self.atlas.name.trim();
                if !name.is_empty() {
                    if let Some(d) = self
                        .atlas
                        .selected
                        .and_then(|i| self.navigation.markers.get_mut(i))
                    {
                        d.name = name.to_string();
                    }
                    self.atlas.editing = false;
                }
            }
            Action::MarkerDelete => {
                if let Some(i) = self
                    .atlas
                    .selected
                    .take()
                    .filter(|i| *i < self.navigation.markers.len())
                {
                    self.navigation.markers.remove(i);
                    self.atlas.editing = false;
                }
            }
            _ => {}
        }
    }
    pub(super) fn map_input(&mut self, s: &mut Session, input: &mut FrameInput, keys: Keys) {
        if self.atlas.editing {
            if keys.escape {
                self.atlas.editing = false;
            } else if keys.activate {
                self.map_action(s, Action::MarkerCommit);
            } else {
                if keys.backspace {
                    self.atlas.name.pop();
                }
                for c in keys
                    .text
                    .iter()
                    .take(usize::from(keys.text_len).min(keys.text.len()))
                    .copied()
                    .chain(keys.character)
                {
                    if allowed_marker_char(c) && self.atlas.name.chars().count() < 32 {
                        self.atlas.name.push(c);
                    }
                }
            }
        } else if keys.escape {
            self.close(s);
        } else if input.left_pressed {
            if let Some(a) = self.hover.and_then(|(x, y)| {
                self.hits
                    .iter()
                    .rev()
                    .find(|h| h.enabled && h.rect.contains(x, y))
                    .map(|h| h.action)
            }) {
                self.dispatch(s, a);
            }
        } else if input.scroll_y != 0. {
            self.map_action(s, Action::MapZoom(input.scroll_y > 0.));
        }
        *input = FrameInput::default();
    }
    pub(super) fn map_draw(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        self.hits.clear();
        c.rect(Rect::new(0, 0, w, h), 0xfa0c131e, 0);
        c.text("MAPA DE LA FÁBRICA", 32, 40, 22, true, TEXT);
        c.text(
            "N arriba · clic: elegir punto · rueda: zoom · F4/Esc: cerrar · no mueve al ingeniero",
            32,
            71,
            12,
            false,
            MUTED,
        );
        self.button(
            c,
            Rect::new(w - 122, 18, 92, 34),
            "Cerrar",
            Action::Close,
            false,
            true,
        );
        let r = self.map_rect();
        c.rect(r, 0xff121e2a, 0);
        self.hit(r, Action::MapSurface, "Elegir punto del mapa", true);
        let center = self.atlas.center;
        let scale = self.atlas.scale;
        let to_screen = |x: f32, y: f32| {
            (
                (r.x as f32 + r.w as f32 / 2. + (x - center.0) * scale) as i32,
                (r.y as f32 + r.h as f32 / 2. + (y - center.1) * scale) as i32,
            )
        };
        // Bounded raster sampling, never reveal resource data in unexplored chunks.
        c.clip = Some(r);
        for sy in (r.y..r.y + r.h).step_by(8) {
            for sx in (r.x..r.x + r.w).step_by(8) {
                let (x, y) = self.map_world(sx as f32, sy as f32);
                let (gx, gy) = (x.floor() as i32, y.floor() as i32);
                let explored = !s.world.procedural_planet
                    || s.world
                        .is_chunk_explored(autofact_core::ChunkCoord::from_cell(gx, gy));
                let color = if !explored {
                    0xff080e16
                } else if s.world.resource_at(gx, gy).is_some() {
                    0xff725c39
                } else {
                    0xff22343d
                };
                c.rect(Rect::new(sx, sy, 7, 7), color, 0);
            }
        }
        for (id, p) in s.world.positions.iter() {
            let fp = s.world.footprint_of(id);
            let (x, y) = to_screen(p.x as f32, p.y as f32);
            c.rect(
                Rect::new(
                    x,
                    y,
                    (fp.w as f32 * scale).ceil().max(2.) as i32,
                    (fp.h as f32 * scale).ceil().max(2.) as i32,
                ),
                0xff9cbbca,
                0,
            );
        }
        let (bx, by) = to_screen(
            crate::ESCAPE_POD_WORLD_X / crate::CELL as f32,
            crate::ESCAPE_POD_WORLD_Y / crate::CELL as f32,
        );
        c.rect(Rect::new(bx - 5, by - 5, 11, 11), GREEN, 1);
        c.text("BASE", bx + 8, by, 10, true, GREEN);
        for (i, d) in self.navigation.markers.iter().enumerate() {
            let (x, y) = to_screen(d.x / crate::CELL as f32, d.y / crate::CELL as f32);
            c.rect(Rect::new(x - 4, y - 4, 9, 9), AMBER, 1);
            c.text(&format!("{} {}", i + 1, d.name), x + 8, y, 11, true, AMBER);
        }
        let (px, py) = to_screen(
            s.player_x / crate::CELL as f32,
            s.player_y / crate::CELL as f32,
        );
        c.rect(Rect::new(px - 3, py - 3, 7, 7), 0xff70fff1, 1);
        c.text("INGENIERO", px + 7, py + 15, 10, true, GREEN);
        let (cx, cy) = s.cam.focus_world_px();
        let (cx, cy) = to_screen(cx / crate::CELL as f32, cy / crate::CELL as f32);
        c.outline(Rect::new(cx - 8, cy - 8, 17, 17), TEXT, 0);
        if let Some((x, y)) = self.atlas.point {
            let (x, y) = to_screen(x, y);
            c.outline(Rect::new(x - 8, y - 8, 17, 17), AMBER, 0);
        }
        c.clip = None;
        c.outline(r, EDGE, 0);
        let x = w - 284;
        self.button(
            c,
            Rect::new(x, 100, 115, 30),
            "+ Zoom",
            Action::MapZoom(true),
            false,
            self.atlas.scale < 16.,
        );
        self.button(
            c,
            Rect::new(x + 124, 100, 115, 30),
            "- Zoom",
            Action::MapZoom(false),
            false,
            self.atlas.scale > 0.5,
        );
        self.button(
            c,
            Rect::new(x, 139, 115, 30),
            "Ingeniero",
            Action::MapCenter(false),
            false,
            true,
        );
        self.button(
            c,
            Rect::new(x + 124, 139, 115, 30),
            "Base",
            Action::MapCenter(true),
            false,
            true,
        );
        for (i, (label, dx, dy)) in [("O", -1, 0), ("N", 0, -1), ("S", 0, 1), ("E", 1, 0)]
            .iter()
            .enumerate()
        {
            self.button(
                c,
                Rect::new(x + i as i32 * 61, 177, 55, 28),
                label,
                Action::MapPan(*dx, *dy),
                false,
                true,
            );
        }
        c.text(
            &format!(
                "MARCADORES {}/{}",
                self.navigation.markers.len(),
                MAX_MARKERS
            ),
            x,
            230,
            12,
            true,
            AMBER,
        );
        let by = h - 190;
        let rows = ((by - 32 - 242) / 27).clamp(1, 12) as usize;
        let pages = self.navigation.markers.len().div_ceil(rows).max(1);
        self.atlas.marker_page %= pages;
        let start = self.atlas.marker_page * rows;
        for (row, i) in (start..self.navigation.markers.len().min(start + rows)).enumerate() {
            let name = self.navigation.markers[i].name.clone();
            self.button(
                c,
                Rect::new(x, 242 + row as i32 * 27, 239, 24),
                &name,
                Action::MarkerSelect(i),
                self.atlas.selected == Some(i),
                true,
            );
        }
        if pages > 1 {
            self.button(
                c,
                Rect::new(x, by - 32, 239, 26),
                &format!("Más marcadores · {}/{}", self.atlas.marker_page + 1, pages),
                Action::MarkerPage,
                false,
                true,
            );
        }
        self.button(
            c,
            Rect::new(x, by, 239, 30),
            "Marcar punto / ingeniero",
            Action::MarkerAdd,
            false,
            self.navigation.markers.len() < MAX_MARKERS,
        );
        let selected = self
            .atlas
            .selected
            .is_some_and(|i| i < self.navigation.markers.len());
        self.button(
            c,
            Rect::new(x, by + 36, 239, 30),
            "Guiarme y ver zona",
            Action::MarkerGuide,
            false,
            selected,
        );
        self.button(
            c,
            Rect::new(x, by + 72, 115, 30),
            "Renombrar",
            Action::MarkerRename,
            false,
            selected,
        );
        self.button(
            c,
            Rect::new(x + 124, by + 72, 115, 30),
            "Borrar",
            Action::MarkerDelete,
            false,
            selected,
        );
        c.text(
            &format!(
                "Escala {:.1} px/celda · gris: máquinas · ocre: recursos",
                scale
            ),
            32,
            h - 27,
            11,
            false,
            MUTED,
        );
        if self.atlas.editing {
            let e = Rect::new(160, 280, (w - 320).max(300), 180);
            self.hits.clear();
            c.panel(e, AMBER);
            c.text("NOMBRE DEL MARCADOR", e.x + 20, e.y + 32, 17, true, TEXT);
            c.text(
                &format!("{}|", self.atlas.name),
                e.x + 20,
                e.y + 77,
                17,
                false,
                GREEN,
            );
            c.text(
                "Texto del sistema · 32 caracteres · Enter: guardar · Esc: cancelar",
                e.x + 20,
                e.y + 115,
                11,
                false,
                MUTED,
            );
        }
    }
    pub(super) fn build_overlay(&self, s: &Session, c: &mut Canvas, k: BuildKind) {
        let Some(a) = s.placement_anchor(k.footprint()) else {
            return;
        };
        let valid = s
            .world
            .can_build(k, a.x, a.y, s.build_dir, s.build_mode)
            .is_ok();
        let col = if valid { 0xff65ead2 } else { 0xffff7766 };
        let fp = k.footprint();
        // Ground-plane footprint with true projected edges, not Canvas::line (axis-aligned).
        let pts = [
            (a.x, a.y),
            (a.x + fp.w as i32, a.y),
            (a.x + fp.w as i32, a.y + fp.h as i32),
            (a.x, a.y + fp.h as i32),
        ];
        for i in 0..4 {
            let (x, y) = pts[i];
            let (xx, yy) = pts[(i + 1) % 4];
            let (p, q) = self.ui_project(
                s,
                x as f32 * crate::CELL as f32,
                y as f32 * crate::CELL as f32,
            );
            let (pp, qq) = self.ui_project(
                s,
                xx as f32 * crate::CELL as f32,
                yy as f32 * crate::CELL as f32,
            );
            qa_segment(c, p as i32, q as i32, pp as i32, qq as i32, col);
        }
        self.draw_planned_ports(s, c, k);
        let (x, y) = self.ui_project(
            s,
            (a.x as f32 + fp.w as f32 / 2.) * crate::CELL as f32,
            (a.y as f32 + fp.h as f32 / 2.) * crate::CELL as f32,
        );
        if x < 30.
            || x > self.viewport.0 as f32 - 270.
            || y < 220.
            || y > self.viewport.1 as f32 - 210.
        {
            return;
        }
        let label = if valid {
            "OK · COLOCAR"
        } else {
            "X · BLOQUEADO"
        };
        c.rect(
            Rect::new(x as i32 - 72, y as i32 - 44, 150, 24),
            0xee101923,
            3,
        );
        c.text(label, x as i32 - 64, y as i32 - 27, 11, true, col);
    }
}
pub(super) fn qa_segment(c: &mut Canvas, x: i32, y: i32, xx: i32, yy: i32, col: u32) {
    let steps = (xx - x).abs().max((yy - y).abs()).clamp(1, 4096);
    for i in 0..=steps {
        let px = x + (xx - x) * i / steps;
        let py = y + (yy - y) * i / steps;
        c.rect(Rect::new(px, py, 2, 2), col, 0);
    }
}

#[cfg(test)]
use super::qa::qa_json;

#[cfg(test)]
mod atlas_tests {
    use super::*;
    fn setup() -> (DesktopUi, Session) {
        let mut ui = DesktopUi::default();
        ui.viewport = (1100, 820);
        (
            ui,
            Session::new(
                crate::World::new(),
                crate::HudConfig::from_preset("immersive"),
                1100,
                820,
            ),
        )
    }
    #[test]
    fn map_never_teleports_or_mutates_world() {
        let (mut u, mut s) = setup();
        let p = (s.player_x, s.player_y);
        let before = s.world.save_to_string();
        u.dispatch(&mut s, Action::Map);
        u.hover = Some((400., 300.));
        u.dispatch(&mut s, Action::MapSurface);
        u.dispatch(&mut s, Action::MarkerAdd);
        u.dispatch(&mut s, Action::MarkerGuide);
        assert_eq!(p, (s.player_x, s.player_y));
        assert_eq!(before, s.world.save_to_string());
        assert!(u.navigation.destination.is_some());
    }
    #[test]
    fn markers_are_bounded_and_delete_adjusts_selection() {
        let (mut u, mut s) = setup();
        for _ in 0..30 {
            u.dispatch(&mut s, Action::MarkerAdd);
        }
        assert_eq!(u.navigation.markers.len(), MAX_MARKERS);
        u.dispatch(&mut s, Action::MarkerDelete);
        assert_eq!(u.navigation.markers.len(), MAX_MARKERS - 1);
        assert!(u.atlas.selected.is_none());
    }
    #[test]
    fn name_editor_blocks_world_shortcuts_and_empty_name() {
        let (mut u, mut s) = setup();
        u.dispatch(&mut s, Action::Map);
        u.dispatch(&mut s, Action::MarkerAdd);
        u.dispatch(&mut s, Action::MarkerRename);
        u.atlas.name.clear();
        u.dispatch(&mut s, Action::MarkerCommit);
        assert!(u.atlas.editing);
        let mut input = FrameInput {
            new_starter_pressed: true,
            save_pressed: true,
            move_x: 1.,
            left_down: true,
            ..Default::default()
        };
        u.map_input(
            &mut s,
            &mut input,
            Keys {
                character: Some('ñ'),
                ..Default::default()
            },
        );
        assert!(!input.new_starter_pressed && !input.save_pressed && !input.left_down);
        assert_eq!(input.move_x, 0.);
        u.dispatch(&mut s, Action::MarkerCommit);
        assert_eq!(u.navigation.markers[0].name, "ñ");
    }
    #[test]
    fn marker_codec_preserves_unicode_and_detects_corruption() {
        let d = SavedHud {
            signature: 5,
            goal: None,
            destination: None,
            markers: vec![Destination {
                x: -200.,
                y: 300.,
                name: "Minería José".into(),
            }],
        };
        let text = encode_hud(&d);
        let back = decode_hud(&text).unwrap();
        assert_eq!(back.markers[0].name, "Minería José");
        let bad = text.replace("-200", "-201");
        let back = decode_hud(&bad).unwrap();
        assert!(back.markers.is_empty());
    }
    #[test]
    fn old_hud_without_markers_still_loads() {
        let d = SavedHud {
            signature: 5,
            goal: None,
            destination: None,
            markers: vec![],
        };
        let text = encode_hud(&d);
        assert!(decode_hud(&text).unwrap().markers.is_empty());
    }
    #[test]
    fn marker_extension_rejects_nonfinite_and_excessive_count() {
        assert!(decode_markers(&["MARKERS 1 99", "MARKERS_END 0"]).is_none());
        let body = "MARKERS 1 1\nNaN 0 6162\n";
        let text = format!("{body}MARKERS_END {:016x}\n", hud_signature(body));
        assert!(decode_markers(&text.lines().collect::<Vec<_>>()).is_none());
    }
    #[test]
    fn map_scale_and_coordinates_are_inverse() {
        let (mut u, _) = setup();
        u.atlas.center = (-300., 500.);
        let r = u.map_rect();
        assert_eq!(
            u.map_world((r.x + r.w / 2) as f32, (r.y + r.h / 2) as f32),
            u.atlas.center
        );
    }
    #[test]
    fn map_capture_owns_modal_and_close_does_not_construct() {
        let (mut u, mut s) = setup();
        u.dispatch(&mut s, Action::Map);
        let mut pixels = vec![0; 1100 * 820];
        u.draw(&s, &mut pixels, 1100, 820);
        assert!(u.modal(&s));
        let mut f = FrameInput {
            left_pressed: true,
            left_down: true,
            mouse_pos: Some((400., 300.)),
            ..Default::default()
        };
        assert!(u.input(&mut s, &mut f, Keys::default()));
        assert!(!f.left_pressed && !f.left_down);
        assert_eq!(u.navigation.markers.len(), 0);
    }
    #[test]
    fn map_markers_reset_on_world_replacement() {
        let (mut u, mut s) = setup();
        u.enable_native_lifecycle();
        u.lifecycle.as_mut().unwrap().screen = Screen::Playing;
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded(s.world.save_to_string());
        u.sync_navigation_world();
        u.dispatch(&mut s, Action::MarkerAdd);
        u.dispatch(&mut s, Action::New);
        assert!(u.navigation.markers.is_empty());
    }
    #[test]
    fn qa_json_escapes_controls() {
        assert_eq!(qa_json("a\"\n\\"), "\"a\\\"\\n\\\\\"");
    }
    #[test]
    fn held_click_cannot_leak_after_canceling_a_confirmation() {
        let (mut u, mut s) = setup();
        u.enable_native_lifecycle();
        u.lifecycle.as_mut().unwrap().screen = Screen::Playing;
        u.request_replace(&mut s, Choice::New);
        u.lifecycle_action(&mut s, Choice::CancelExit);
        let before = s.world.save_to_string();
        let mut f = FrameInput {
            left_down: true,
            left_pressed: false,
            mouse_pos: Some((550., 400.)),
            ..Default::default()
        };
        u.input(&mut s, &mut f, Keys::default());
        assert!(!f.left_down);
        assert_eq!(before, s.world.save_to_string());
        u.input(&mut s, &mut FrameInput::default(), Keys::default());
        assert!(!u.suppress_pointer);
    }
    #[test]
    fn rendering_and_remote_camera_do_not_generate_or_explore_saved_terrain() {
        struct NoDisk;
        impl SaveStorage for NoDisk {
            fn save(&mut self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn load(&mut self) -> Result<String, String> {
                Err("unused".into())
            }
        }
        let mut s = Session::new(
            crate::World::starter(),
            crate::HudConfig::from_preset("immersive"),
            1100,
            820,
        );
        s.paused = true;
        s.update(0., 1100, 820, &FrameInput::default(), &mut NoDisk);
        let before = s.world.save_to_string();
        s.pan_to_cell(1500., -1000., 1100, 820);
        s.update(0., 1100, 820, &FrameInput::default(), &mut NoDisk);
        let mut packed = vec![];
        s.pack_3d_scene(2048., &mut packed);
        assert_eq!(before, s.world.save_to_string());
    }
    #[test]
    fn marker_pending_restore_is_bound_to_matching_canonical_map() {
        let (mut u, s) = setup();
        u.enable_native_lifecycle();
        let text = s.world.save_to_string();
        u.navigation.pending = Some(SavedHud {
            signature: hud_signature(&text),
            goal: None,
            destination: None,
            markers: vec![Destination::base()],
        });
        u.lifecycle.as_mut().unwrap().mark_loaded(text);
        u.sync_navigation_world();
        assert_eq!(u.navigation.markers.len(), 1);
        u.stage_navigation_reload();
        u.lifecycle
            .as_mut()
            .unwrap()
            .mark_loaded("different factory".into());
        u.sync_navigation_world();
        assert!(u.navigation.markers.is_empty());
    }
}
