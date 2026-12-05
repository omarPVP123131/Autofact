//! Desktop UI responsibility: layout.
use super::*;

impl DesktopUi {
    pub(super) fn panel_rect(&self, s: &Session, w: i32, h: i32) -> Rect {
        if !self.inventory && !self.settings && reference_machine(s) {
            let pw = 900.min(w - if w <= 800 { 20 } else { 40 });
            let ph = (self.machine_layout(s, pw).height.round() as i32)
                .min(h - if w <= 800 { 20 } else { 40 });
            return Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph);
        }
        let (pw, ph) = if self.inventory {
            (1056.min(w - 44), 700.min(h - 50))
        } else if self.settings {
            (700.min(w - 40), 700.min(h - 40))
        } else if is_research(s) {
            (1160.min(w - 40), 780.min(h - 40))
        } else {
            (900.min(w - 40), 680.min(h - 40))
        };
        Rect::new((w - pw) / 2, (h - ph) / 2, pw, ph)
    }
    /// CPU diagnostic compositor. OpenGL uses the same two UI layers, with
    /// native GPU blur between them, so modal text never passes through a blur.
    pub fn draw(&mut self, s: &Session, buffer: &mut [u32], width: usize, height: usize) {
        self.draw_background(s, buffer, width, height);
        if self.modal(s) {
            let mut foreground = vec![0; buffer.len()];
            self.draw_foreground(s, &mut foreground, width, height);
            let mut c = Canvas::new(buffer, width, height);
            for (i, &pixel) in foreground.iter().enumerate() {
                if pixel >> 24 > 0 {
                    c.pixel((i % width) as i32, (i / width) as i32, pixel);
                }
            }
        }
    }
    pub(super) fn draw_background_logical(
        &mut self,
        s: &Session,
        buffer: &mut [u32],
        width: usize,
        height: usize,
    ) {
        self.sync_navigation_world();
        self.observe_action_receipt(s);
        self.observe_startup(s);
        self.viewport = (width as i32, height as i32);
        buffer.fill(0);
        self.hits.clear();
        self.depot_viewport = None;
        self.research_tree_viewport = None;
        self.depot_max_scroll = 0;
        let mut c = Canvas::new(buffer, width, height);
        self.hud(s, &mut c, width as i32, height as i32);
        if !self.modal(s) {
            if let Some(i) = self.focused {
                if let Some(hit) = self.hits.get(i) {
                    c.outline(
                        Rect::new(
                            hit.rect.x - 3,
                            hit.rect.y - 3,
                            hit.rect.w + 6,
                            hit.rect.h + 6,
                        ),
                        0xff80e2d9,
                        7,
                    );
                }
            }
        }
    }
    pub(super) fn draw_foreground_logical(
        &mut self,
        s: &Session,
        buffer: &mut [u32],
        width: usize,
        height: usize,
    ) {
        self.viewport = (width as i32, height as i32);
        buffer.fill(0);
        self.hits.clear();
        self.depot_viewport = None;
        self.depot_max_scroll = 0;
        let mut c = Canvas::new(buffer, width, height);
        let w = width as i32;
        let h = height as i32;
        if self.lifecycle_open() {
            self.lifecycle_draw(&mut c, w, h);
            return;
        }
        if self.atlas.open {
            self.map_draw(s, &mut c, w, h);
            return;
        }
        if self.settings || self.inventory || s.selected_cell.is_some() {
            if self.context != s.selected_cell {
                self.context = s.selected_cell;
                self.scroll = 0;
                self.research_choice = s.selected_project().map(|t| t.index() as u8);
                self.depot_choosing = false;
                self.depot_scroll = 0;
                self.research_tree_scroll = 0;
                self.focused = None;
            }
            // A modal backdrop owns input: underlying HUD controls must not remain clickable.
            self.hits.clear();
            c.rect(
                Rect::new(0, 0, w, h),
                if self.inventory {
                    0x9e06090e
                } else {
                    0xc7040a10
                },
                0,
            );
            let r = self.panel_rect(s, w, h);
            self.draw_modal_shadow(s, &mut c, r);
            let research_panel = !self.settings && !self.inventory && is_research(s);
            let saved_corners = if research_panel {
                c.research_panel_corners(r)
            } else {
                Vec::new()
            };
            if research_panel {
                c.rect(r, PANEL, 0);
                c.outline(r, 0xff365467, 0);
                c.rect(Rect::new(r.x, r.y, r.w, 3), 0xff62d8cb, 0);
            } else {
                c.panel(r, AMBER);
            }
            if self.settings {
                self.graphics(s, &mut c, r);
            } else if self.inventory {
                self.bag(s, &mut c, r);
            } else if is_research(s) {
                self.research(s, &mut c, r);
                c.research_panel_finish(r, &saved_corners);
            } else {
                if reference_machine(s) {
                    self.reference_machine_draw(s, &mut c, r);
                } else {
                    self.machine(s, &mut c, r);
                }
            }
            if self.settings || self.inventory || (!reference_machine(s) && !is_research(s)) {
                self.button(
                    &mut c,
                    if self.inventory {
                        Rect::new(r.x + r.w - 36, r.y + 24, 21, 19)
                    } else {
                        Rect::new(r.x + r.w - 61, r.y + 24, 35, 35)
                    },
                    "✕",
                    Action::Close,
                    false,
                    true,
                );
            }
        }
        if let Some(i) = self.focused {
            if let Some(hit) = self.hits.get(i) {
                c.outline(
                    Rect::new(
                        hit.rect.x - 3,
                        hit.rect.y - 3,
                        hit.rect.w + 6,
                        hit.rect.h + 6,
                    ),
                    0xff80e2d9,
                    7,
                );
            }
        }
    }
    pub(super) fn button(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        action: Action,
        selected: bool,
        enabled: bool,
    ) {
        let over = self.hover.map_or(false, |(x, y)| r.contains(x, y));
        let primary = action == Action::StartResearch && enabled;
        let fill = if primary {
            AMBER
        } else if selected {
            0xff3c3023
        } else if over && enabled {
            0xff2d3644
        } else {
            0xff1b242e
        };
        c.rect(r, fill, 6);
        c.outline(
            r,
            if selected {
                AMBER
            } else if over && enabled {
                0xffeeb16b
            } else {
                0xff354250
            },
            6,
        );
        let color = if primary {
            0xff17212a
        } else if !enabled {
            0xff71818c
        } else if selected {
            0xffffdfb5
        } else {
            TEXT
        };
        c.center(
            label,
            r,
            if label.contains('\n') { 10 } else { 13 },
            true,
            color,
        );
        let rr = c.clip.map_or(r, |clip| intersection(r, clip));
        if rr.w > 0 && rr.h > 0 {
            self.hits.push(Hit {
                rect: rr,
                action,
                enabled,
                label: label.into(),
            });
        }
    }
    pub(super) fn hit(&mut self, r: Rect, a: Action, label: &str, enabled: bool) {
        self.hits.push(Hit {
            rect: r,
            action: a,
            enabled,
            label: label.into(),
        });
    }
}
