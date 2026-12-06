use super::*;
// Native HUD: navigation, actionable diagnostics and a player-pinned build goal.
// No web runtime, no new save format, no input shortcuts reassigned.
pub(super) use crate::hud_feedback::{self, IssueGroup, IssueKind};
#[derive(Clone, Debug)]
pub(super) struct Destination {
    pub(super) name: String,
    pub(super) x: f32,
    pub(super) y: f32,
}
impl Destination {
    pub(super) fn base() -> Self {
        Self {
            name: "Base EV-07".into(),
            x: crate::ESCAPE_POD_WORLD_X,
            y: crate::ESCAPE_POD_WORLD_Y,
        }
    }
    pub(super) fn distance(&self, s: &Session) -> f32 {
        (self.x - s.player_x).hypot(self.y - s.player_y) / crate::CELL as f32
    }
    pub(super) fn bearing(&self, s: &Session) -> &'static str {
        let angle = (self.y - s.player_y).atan2(self.x - s.player_x);
        ["E", "SE", "S", "SO", "O", "NO", "N", "NE"]
            [((angle / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize]
    }
}
#[derive(Default)]
pub(super) struct NavigationHud {
    pub(super) destination: Option<Destination>,
    pub(super) markers: Vec<Destination>,
    pub(super) goal: Option<BuildKind>,
    pub(super) groups: Vec<IssueGroup>,
    pub(super) refresh: u8,
    pub(super) issue_page: usize,
    pub(super) last_issue: Option<(IssueKind, (i32, i32))>,
    pub(super) pending: Option<SavedHud>,
    pub(super) session_started: bool,
    pub(super) observed_revision: u64,
}
pub(super) fn direction_short(d: crate::Dir) -> &'static str {
    match d {
        crate::Dir::East => "ESTE",
        crate::Dir::West => "OESTE",
        crate::Dir::North => "NORTE",
        crate::Dir::South => "SUR",
    }
}
/// Material-only availability. Does NOT promise valid terrain or technology.
pub(super) fn build_available(s: &Session, k: BuildKind) -> u32 {
    let base = k
        .build_costs()
        .iter()
        .map(|e| s.world.available_for_build(e.item) / e.amount.max(1))
        .min()
        .unwrap_or(0);
    if k == BuildKind::PowerPole {
        base.saturating_add(
            (s.world.available_for_build(ItemType::Wood) / 2)
                .min(s.world.available_for_build(ItemType::CopperWire) / 2),
        )
    } else {
        base
    }
}
pub(super) fn build_cost_line(s: &Session, k: BuildKind) -> String {
    if s.build_mode == crate::BuildMode::Sandbox {
        return "Sandbox: sin coste de materiales".into();
    }
    let alt = k == BuildKind::PowerPole
        && (s.world.available_for_build(ItemType::Plate) < 2
            || s.world.available_for_build(ItemType::CopperPlate) < 2)
        && s.world.available_for_build(ItemType::Wood) >= 2
        && s.world.available_for_build(ItemType::CopperWire) >= 2;
    if alt {
        return "Poste: 2 Madera + 2 Cable (receta alternativa)".into();
    }
    k.build_costs()
        .iter()
        .map(|e| {
            format!(
                "{} {}/{}",
                e.item.short_es(),
                s.world.available_for_build(e.item),
                e.amount
            )
        })
        .collect::<Vec<_>>()
        .join(" · ")
}
impl DesktopUi {
    pub(super) fn locate_issue(&mut self, s: &mut Session, kind: IssueKind) {
        // Requery immediately: the cached alert may have been fixed/deleted.
        let groups = hud_feedback::groups(&s.world);
        let Some(g) = groups.iter().find(|g| g.kind == kind) else {
            self.navigation.groups = groups;
            self.navigation.refresh = 0;
            s.set_status("Este aviso ya está resuelto.");
            return;
        };
        let next = self
            .navigation
            .last_issue
            .filter(|(k, _)| *k == kind)
            .and_then(|(_, p)| g.cells.iter().position(|&v| v == p))
            .map_or(0, |i| (i + 1) % g.cells.len());
        let (x, y) = g.cells[next];
        self.inspect_machine_at(s, x, y);
        self.navigation.last_issue = Some((kind, (x, y)));
        // Location is a navigation pin, never a command to walk/teleport.
        self.navigation.destination = Some(Destination {
            name: format!("{} ({x}, {y})", kind.label()),
            x: (x as f32 + 0.5) * crate::CELL as f32,
            y: (y as f32 + 0.5) * crate::CELL as f32,
        });
        s.set_status(format!(
            "{} · máquina {}/{} · el ingeniero no se ha movido",
            kind.label(),
            next + 1,
            g.cells.len()
        ));
        self.navigation.groups = groups;
    }
    pub(super) fn inspect_machine_at(&mut self, s: &mut Session, x: i32, y: i32) {
        // Real-time requery prevents stale badges from opening another UI or mutating.
        let Some(id) = s.world.entity_at(x, y) else {
            s.set_status("La máquina ya no existe.");
            return;
        };
        if hud_feedback::condition(&s.world, id).is_none() {
            return;
        }
        let p = *s.world.positions.get(id).unwrap();
        let fp = s.world.footprint_of(id);
        self.close(s);
        s.tool = Tool::Inspect;
        s.pan_to_cell(
            p.x as f32 + fp.w as f32 / 2.,
            p.y as f32 + fp.h as f32 / 2.,
            self.physical_viewport.0 as usize,
            self.physical_viewport.1 as usize,
        );
        s.selected_cell = Some((p.x, p.y));
        self.scroll = 0;
        s.set_status("Diagnóstico de máquina. El ingeniero no se ha movido; Seguirme vuelve a él.");
    }
    pub(super) fn navigation_hud(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        if self.navigation.refresh == 0 {
            self.navigation.groups = hud_feedback::groups(&s.world);
        }
        // Poll at most once per 15 rendered frames, including while paused.
        self.navigation.refresh = (self.navigation.refresh + 1) % 15;
        let right = w - 236;
        let left_width = (right - 30).clamp(180, 510);
        let mode = Rect::new(15, 68, left_width, 35);
        self.hit(mode, Action::Radar, "Estado de cámara", false);
        c.rect(mode, 0xee111923, 4);
        c.outline(mode, EDGE, 4);
        c.text(
            if s.cam.first_person {
                "PRIMERA PERSONA · F6: VOLVER"
            } else if s.cam_follow {
                "CÁMARA: SIGUIENDO AL INGENIERO"
            } else {
                "CÁMARA LIBRE · separada del ingeniero"
            },
            25,
            90,
            self.hud_font(11),
            true,
            if s.cam_follow { GREEN } else { AMBER },
        );
        if let Some(d) = self.navigation.destination.clone() {
            let r = Rect::new(15, 111, left_width, 55);
            self.hit(r, Action::Radar, "Destino desde el ingeniero", false);
            c.rect(r, 0xee112528, 4);
            c.outline(r, 0xff4a9e9c, 4);
            c.clip = Some(Rect::new(r.x + 8, r.y, r.w - 48, r.h));
            c.text(
                &format!("DESTINO: {}", d.name),
                25,
                132,
                self.hud_font(12),
                true,
                0xff8ae5dc,
            );
            let dist = d.distance(s);
            c.text(
                &if dist <= 2.0 {
                    "Destino alcanzado · sin movimiento automático".into()
                } else {
                    format!("{} · {:.0} celdas desde el ingeniero", d.bearing(s), dist)
                },
                25,
                153,
                self.hud_font(11),
                false,
                TEXT,
            );
            c.clip = None;
            self.button(
                c,
                Rect::new(r.x + r.w - 34, r.y + 10, 25, 28),
                "X",
                Action::ClearDestination,
                false,
                true,
            );
        }
        let radar = Rect::new(right, 68, 224, 307);
        self.hit(radar, Action::Radar, "Orientación", false);
        c.rect(radar, 0xf0111923, 5);
        c.outline(radar, EDGE, 5);
        c.text("ORIENTACIÓN", right + 12, 88, 12, true, TEXT);
        c.text("N ↑", right + 184, 88, 11, true, 0xff88e2d4);
        let map = Rect::new(right + 16, 98, 192, 132);
        let mut mm = [0u8; crate::MINIMAP_W * crate::MINIMAP_H];
        s.pack_minimap(&mut mm);
        let colors = [
            0xff080b10, 0xff1d2531, 0xff3a4859, 0xff4d5663, 0xff6f95b8, 0xffdda955, 0xff38c976,
            0xffde4841, 0xffe8872a, 0xff8f6b38, 0xffcba03e, 0xff4b9cd3, 0xffdce2ea, 0xffe07d24,
            0xfff5d042, 0xff28c98a, 0xff2ce8f5, 0xff2c221b, 0xff141823, 0xff90a9c8, 0xff3cf5ff,
            0xff3df2ff, 0xffff7328, 0xffffd24c, 0xff1e9f86, 0xff9c8468, 0xff3de4de, 0xffffe37a,
        ];
        for y in 0..crate::MINIMAP_H {
            for x in 0..crate::MINIMAP_W {
                c.rect(
                    Rect::new(map.x + x as i32 * 3, map.y + y as i32 * 3, 3, 3),
                    colors[mm[y * crate::MINIMAP_W + x] as usize % colors.len()],
                    0,
                )
            }
        }
        self.hit(
            map,
            Action::Radar,
            "Radar: mover cámara, no ingeniero",
            true,
        );
        let (ox, oy) = s.minimap_origin();
        let mini = |x: f32, y: f32| {
            (
                (map.x as f32 + (x / crate::CELL as f32 - ox as f32) * 1.5) as i32,
                (map.y as f32 + (y / crate::CELL as f32 - oy as f32) * 1.5) as i32,
            )
        };
        // Ground-plane camera footprint: projection comes from the same Camera as rendering/picking.
        c.clip = Some(map);
        if !s.cam.first_person {
            let corners = [
                (0., 0.),
                (w as f32, 0.),
                (w as f32, h as f32),
                (0., h as f32),
            ];
            let mut points = [(0, 0); 4];
            for (i, (sx, sy)) in corners.iter().enumerate() {
                let (wx, wy) = s.cam.screen_to_world(
                    *sx * self.physical_viewport.0 as f32 / w as f32,
                    *sy * self.physical_viewport.1 as f32 / h as f32,
                );
                let (x, y) = mini(wx, wy);
                points[i] = (
                    x.clamp(map.x - 512, map.x + map.w + 512),
                    y.clamp(map.y - 512, map.y + map.h + 512),
                );
            }
            for i in 0..4 {
                let (a, b) = points[i];
                let (x, y) = points[(i + 1) % 4];
                c.line(a, b, x, y, 0xffa2b5c0);
            }
        }
        let (px, py) = mini(s.player_x, s.player_y);
        let shown = map.contains(px as f32, py as f32);
        let px = px.clamp(map.x + 5, map.x + map.w - 6);
        let py = py.clamp(map.y + 5, map.y + map.h - 6);
        c.line(px, py - 5, px - 4, py + 4, GREEN);
        c.line(px, py - 5, px + 4, py + 4, GREEN);
        c.line(px - 4, py + 4, px + 4, py + 4, GREEN);
        let (bx, by) = mini(crate::ESCAPE_POD_WORLD_X, crate::ESCAPE_POD_WORLD_Y);
        if map.contains(bx as f32, by as f32) {
            c.rect(Rect::new(bx - 3, by - 2, 7, 6), 0xff82e2dc, 0);
            c.line(bx - 4, by - 3, bx, by - 7, 0xff82e2dc);
            c.line(bx, by - 7, bx + 4, by - 3, 0xff82e2dc);
        }
        if let Some(d) = &self.navigation.destination {
            let (dx, dy) = mini(d.x, d.y);
            if map.contains(dx as f32, dy as f32) {
                c.outline(Rect::new(dx - 5, dy - 5, 11, 11), AMBER, 0);
            }
        }
        c.clip = None;
        c.text(
            if s.cam.first_person {
                "▲ Ingeniero · primera persona"
            } else if shown {
                "▲ Ingeniero · marco = cámara"
            } else {
                "▲ Ingeniero fuera del radar (borde)"
            },
            right + 12,
            247,
            self.hud_font(10),
            true,
            GREEN,
        );
        c.text(
            &format!(
                "X {:.0} · Y {:.0} · escala: 20 celdas",
                (s.player_x / crate::CELL as f32).floor(),
                (s.player_y / crate::CELL as f32).floor()
            ),
            right + 12,
            265,
            self.hud_font(10),
            false,
            MUTED,
        );
        c.line(right + 16, 274, right + 46, 274, 0xff90b3b0);
        self.button(
            c,
            Rect::new(right + 10, 284, 99, 31),
            "Seguirme",
            Action::FollowEngineer,
            s.cam_follow,
            true,
        );
        self.button(
            c,
            Rect::new(right + 115, 284, 99, 31),
            "Ver base",
            Action::Focus,
            false,
            true,
        );
        self.button(
            c,
            Rect::new(right + 10, 325, 204, 34),
            "Guiarme a base EV-07",
            Action::GuideBase,
            false,
            true,
        );
        let mut yy = 386;
        let len = self
            .navigation
            .groups
            .iter()
            .filter(|g| self.issue_visible(g.kind))
            .count();
        let per_page = if h < 680 {
            1
        } else if h < 780 {
            2
        } else {
            3
        };
        let page_count = len.div_ceil(per_page).max(1);
        let page = self.navigation.issue_page % page_count;
        let cards: Vec<_> = self
            .navigation
            .groups
            .iter()
            .filter(|g| self.issue_visible(g.kind))
            .skip(page * per_page)
            .take(per_page)
            .map(|g| (g.kind, g.cells.len()))
            .collect();
        for (kind, n) in cards {
            let r = Rect::new(right, yy, 224, 46);
            c.rect(r, 0xf02c281f, 4);
            c.outline(r, 0xff756044, 4);
            c.text(
                &format!("! {} · {n}", kind.label()),
                right + 12,
                yy + 18,
                self.hud_font(11),
                true,
                AMBER,
            );
            c.text(
                "Localizar y ver causa →",
                right + 12,
                yy + 36,
                self.hud_font(11),
                false,
                TEXT,
            );
            self.hit(r, Action::LocateIssue(kind), kind.label(), true);
            yy += 52;
        }
        if len == 0 {
            c.text(
                if self.muted_issues == 0 {
                    "Sin avisos de producción"
                } else {
                    "Sin avisos visibles · hay filtros"
                },
                right + 8,
                yy + 18,
                self.hud_font(11),
                false,
                GREEN,
            );
            yy += 30;
        }
        if page_count > 1 {
            self.button(
                c,
                Rect::new(right, yy, 224, 26),
                &format!("Más avisos · {}/{}", page + 1, page_count),
                Action::NextIssues,
                false,
                true,
            );
            yy += 32;
        }
        // Optional player-pinned recipe. Fits above feedback lane at native 1100x820.
        if let Some(k) = self.navigation.goal {
            if yy + 106 < h - 158 {
                let r = Rect::new(right, yy + 7, 224, 99);
                self.hit(r, Action::Radar, "Objetivo", false);
                c.rect(r, 0xf0111923, 4);
                c.outline(r, EDGE, 4);
                c.text("OBJETIVO FIJADO", right + 10, yy + 26, 10, true, AMBER);
                c.text(k.label_es(), right + 10, yy + 47, 12, true, TEXT);
                c.clip = Some(Rect::new(right + 10, yy + 52, 204, 18));
                c.text(
                    &build_cost_line(s, k),
                    right + 10,
                    yy + 66,
                    self.hud_font(10),
                    false,
                    MUTED,
                );
                c.clip = None;
                self.button(
                    c,
                    Rect::new(right + 10, yy + 73, 204, 26),
                    "Quitar objetivo",
                    Action::ClearGoal,
                    false,
                    true,
                );
            } else if yy + 40 < h - 158 {
                let r = Rect::new(right, yy + 4, 224, 34);
                c.rect(r, 0xf0111923, 4);
                self.hit(r, Action::ClearGoal, "Quitar objetivo", true);
                c.text(
                    &format!("Objetivo: {} · X", k.short_es()),
                    right + 8,
                    yy + 26,
                    self.hud_font(11),
                    true,
                    AMBER,
                );
            }
        }
        self.world_issue_icons(s, c, w, h);
        // If the engineer is outside the usable world area, provide a clickable return affordance.
        let (ex, ey) = self.ui_project(s, s.player_x, s.player_y);
        if ex.is_finite()
            && ey.is_finite()
            && (ex < 0. || ex > w as f32 || ey < 0. || ey > (h - 150) as f32)
        {
            self.button(
                c,
                Rect::new(15, 178, 210, 32),
                "Ingeniero fuera de vista →",
                Action::FollowEngineer,
                false,
                true,
            );
        }
    }
    pub(super) fn world_issue_icons(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        if self.modal(s) || self.system || !matches!(s.tool, Tool::Inspect) {
            return;
        }
        // Up to 16 separated badges. Healthy/manual states only on hover, not a
        // permanent field of green markers. Filters affect alerts and badges alike.
        let hovered = s.hover_cell.and_then(|(x, y)| s.world.entity_at(x, y));
        let mut candidates = self
            .navigation
            .groups
            .iter()
            .filter(|g| self.issue_visible(g.kind))
            .flat_map(|g| g.cells.iter().copied())
            .collect::<Vec<_>>();
        if let Some(id) = hovered {
            if let Some(p) = s.world.positions.get(id) {
                candidates.insert(0, (p.x, p.y));
            }
        }
        let mut placed: Vec<Rect> = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for (x, y) in candidates {
            if placed.len() >= 16 {
                break;
            }
            let Some(id) = s.world.entity_at(x, y) else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let Some(d) = hud_feedback::condition(&s.world, id) else {
                continue;
            };
            if let Some(kind) = d.issue {
                if !self.issue_visible(kind) {
                    continue;
                }
            } else if hovered != Some(id) {
                continue;
            }
            let fp = s.world.footprint_of(id);
            let (sx, sy) = self.ui_project(
                s,
                (x as f32 + fp.w as f32 * 0.5) * crate::CELL as f32,
                (y as f32 + fp.h as f32 * 0.5) * crate::CELL as f32,
            );
            if !sx.is_finite() || !sy.is_finite() {
                continue;
            }
            // A roof badge must never cover the ground pick-target of a
            // neighbouring belt/machine (especially its own output belt).
            let Some(r) = [42, 72, 102, 132]
                .into_iter()
                .map(|rise| Rect::new(sx as i32 - 21, sy as i32 - rise, 42, 24))
                .find(|r| {
                    [
                        (r.x - 5, r.y - 5),
                        (r.x + r.w + 5, r.y - 5),
                        (r.x - 5, r.y + r.h + 5),
                        (r.x + r.w + 5, r.y + r.h + 5),
                        (r.x + r.w / 2, r.y + r.h / 2),
                    ]
                    .into_iter()
                    .all(|(px, py)| {
                        let Some((wx, wy)) = s.cam.ground_hit(
                            px as f32 * self.physical_viewport.0 as f32 / self.viewport.0 as f32,
                            py as f32 * self.physical_viewport.1 as f32 / self.viewport.1 as f32,
                        ) else {
                            return true;
                        };
                        let (cx, cy) = (
                            (wx / crate::CELL as f32).floor() as i32,
                            (wy / crate::CELL as f32).floor() as i32,
                        );
                        s.world.entity_at(cx, cy).map_or(true, |other| other == id)
                    })
                })
            else {
                continue;
            };
            if r.x < 24
                || r.x + r.w > w - 254
                || r.y < 220
                || r.y + r.h > h - 240
                || placed.iter().any(|b| {
                    r.x < b.x + b.w + 8
                        && r.x + r.w + 8 > b.x
                        && r.y < b.y + b.h + 8
                        && r.y + r.h + 8 > b.y
                })
            {
                continue;
            }
            let manual = s.world.disabled_entities.contains(&id);
            let (symbol, label) = if s.paused && d.issue.is_none() && !manual {
                ("II", "Pausa global; simulación detenida")
            } else if let Some(g) = crate::generator_status::inspect(&s.world, id) {
                use crate::generator_status::GeneratorState;
                (
                    match g.state {
                        GeneratorState::Paused => "II",
                        GeneratorState::Tripped => "E!",
                        GeneratorState::NoFuel => "IN",
                        GeneratorState::Burning => "BR",
                        GeneratorState::WaitingDemand => "ESP",
                        _ => "DIS",
                    },
                    g.state.label(),
                )
            } else {
                production_badge(d.issue, manual)
            };
            let color = machine_badge_color(&s.world, id, s.paused);
            c.rect(r, 0xf0111923, 3);
            c.outline(r, color, 3);
            c.text(symbol, r.x + 7, r.y + 17, 11, true, color);
            self.hit(
                r,
                Action::InspectMachine(x, y),
                &format!("{symbol} · {label} ({x}, {y}) · diagnóstico"),
                true,
            );
            placed.push(r);
        }
    }
    pub(super) fn construction_feedback(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        y: i32,
        bw: i32,
    ) {
        if s.tool == Tool::Demolish {
            self.removal_feedback(s, c, x, y, bw);
            return;
        }
        if let Tool::Build(k) = s.tool {
            let over_ui = self.hover.is_some_and(|(mx, my)| {
                self.hits.iter().any(|h| h.rect.contains(mx, my))
                    || (my > (y - 154) as f32 && mx < (x + bw) as f32)
            });
            if !over_ui && !self.modal(s) && self.construction.route.is_none() {
                self.build_overlay(s, c, k);
            }
            let preview = self.construction.route.is_some();
            let r = if preview {
                Rect::new(x, y - 190, bw, 160)
            } else {
                Rect::new(x, y - 154, bw, 124)
            };
            c.rect(r, 0xf0111923, 4);
            c.outline(r, EDGE, 4);
            if let Some(g) = self.construction.route.as_ref() {
                let plan = belt_plan(s, g);
                c.text(
                    &format!(
                        "TRAMO · {} cintas · {} primero",
                        plan.cells.len(),
                        if g.vertical_first {
                            "vertical"
                        } else {
                            "horizontal"
                        }
                    ),
                    x + 10,
                    r.y + 21,
                    12,
                    true,
                    GREEN,
                );
                c.text(&plan.cost, x + 10, r.y + 43, 11, false, TEXT);
                let (dx, dy) = g.direction.delta();
                c.text(
                    &format!(
                        "FIN ({}, {}) · salida {} hacia ({}, {})",
                        g.end.0,
                        g.end.1,
                        cardinal(g.direction),
                        g.end.0 + dx,
                        g.end.1 + dy
                    ),
                    x + 10,
                    r.y + 65,
                    11,
                    true,
                    TEXT,
                );
                c.wrap(
                    plan.error.as_deref().unwrap_or(if s.lan_client {
                        "Vista previa local. Suelta: solicitar TODO al anfitrión. Shift: alternar codo. Esc o cruzar UI: cancelar."
                    } else {
                        "Shift: alternar codo mientras lo mantienes. Suelta ratón: colocar todo. Esc o cruzar UI: cancelar."
                    }),
                    x + 10,
                    r.y + 88,
                    bw - 24,
                    11,
                    15,
                    false,
                    if plan.error.is_some() { AMBER } else { GREEN },
                );
                self.hit(r, Action::Radar, "Vista previa de tramo", false);
                return;
            }
            c.clip = Some(Rect::new(x + 10, r.y, bw - 160, r.h));
            c.text(
                &format!(
                    "{} · {} · {}",
                    k.label_es(),
                    direction_short(s.build_dir),
                    if s.build_mode == crate::BuildMode::Sandbox {
                        "SANDBOX"
                    } else {
                        "COSTOS"
                    }
                ),
                x + 10,
                r.y + 20,
                self.hud_font(12),
                true,
                AMBER,
            );
            let reorient = !over_ui
                && s.placement_anchor(k.footprint()).is_some_and(|a| {
                    crate::placement_preview::inspect(
                        &s.world,
                        k,
                        (a.x, a.y),
                        s.build_dir,
                        s.build_mode,
                    )
                    .reorient
                });
            c.text(
                &if reorient {
                    "Giro de pieza existente · sin coste".into()
                } else {
                    build_cost_line(s, k)
                },
                x + 10,
                r.y + 40,
                self.hud_font(11),
                false,
                TEXT,
            );
            let (line, col) = if over_ui {
                ("Apunta al mundo para validar la colocación".into(), MUTED)
            } else if let Some(a) = s.placement_anchor(k.footprint()) {
                match s.world.can_build(k, a.x, a.y, s.build_dir, s.build_mode) {
                    Ok(()) => (
                        if reorient {
                            "Girar en el sitio · sin gastar materiales".into()
                        } else {
                            format!("Listo para colocar en ({}, {})", a.x, a.y)
                        },
                        GREEN,
                    ),
                    Err(e) => (
                        format!("No se puede: {}", s.format_place_error(e)),
                        0xffffa390,
                    ),
                }
            } else {
                ("Apunta al mundo para validar la colocación".into(), MUTED)
            };
            c.wrap(&line, x + 10, r.y + 58, bw - 172, 11, 14, false, col);
            let info_width = if k == BuildKind::Belt {
                bw - 174
            } else {
                bw - 20
            };
            c.clip = Some(Rect::new(x + 10, r.y + 82, info_width, 38));
            if let Some(a) = s.placement_anchor(k.footprint()) {
                let d = planned_build_guide(s, k, (a.x, a.y));
                let info = if over_ui {
                    "Vista previa E/S: apunta al mundo. R: girar · Esc: cancelar".into()
                } else {
                    self.planned_connection_text(s, &d)
                };
                c.wrap(&info, x + 10, r.y + 96, info_width, 10, 14, false, MUTED);
            }
            c.clip = None;
            self.hit(r, Action::Radar, "Información de construcción", false);
            self.button(
                c,
                Rect::new(x + bw - 144, r.y + 13, 132, 37),
                if self.navigation.goal == Some(k) {
                    "Quitar objetivo"
                } else {
                    "Fijar objetivo"
                },
                Action::PinBuild,
                self.navigation.goal == Some(k),
                true,
            );
            if k == BuildKind::Belt {
                self.button(
                    c,
                    Rect::new(x + bw - 144, r.y + 54, 132, 28),
                    if self.construction.route_mode {
                        "Tramo: ACTIVADO"
                    } else {
                        "Tramo: desactivado"
                    },
                    Action::BeltRouteMode,
                    self.construction.route_mode,
                    true,
                );
                if self.construction.route_mode {
                    self.button(
                        c,
                        Rect::new(x + bw - 144, r.y + 86, 132, 28),
                        if self.construction.vertical_first {
                            "Codo: V primero"
                        } else {
                            "Codo: H primero"
                        },
                        Action::BeltRouteOrder,
                        self.construction.vertical_first,
                        true,
                    );
                }
            }
            // Own the whole card, not only its button. No click-through construction.
        }
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    use crate::{BuildMode, Dir, HudConfig, World};
    fn setup() -> (Session, DesktopUi) {
        (
            Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820),
            DesktopUi::default(),
        )
    }
    #[test]
    fn base_overview_includes_nearby_demo_annexes_but_ignores_remote_outposts() {
        let mut s = Session::new(
            World::demo(),
            HudConfig::from_preset("immersive"),
            1600,
            1200,
        );
        s.cam.enable_orbit_3d(1600.0, 1200.0);
        let mut ui = DesktopUi::default();
        ui.prepare_ui_viewport(1600, 1200);
        ui.dispatch(&mut s, Action::Focus);
        for (id, p) in s.world.positions.iter() {
            if (-8..=48).contains(&p.x) && (-8..=30).contains(&p.y) {
                let fp = s.world.footprint_of(id);
                for x in [p.x, p.x + fp.w as i32] {
                    for y in [p.y, p.y + fp.h as i32] {
                        for z in [0.0, 96.0] {
                            let (sx, sy) =
                                s.cam.world3_to_screen(x as f32 * 32.0, y as f32 * 32.0, z);
                            assert!(
                                sx >= 20.0 && sx <= 1344.0 && sy >= 112.0 && sy <= 1084.0,
                                "annex {x},{y}: {sx},{sy}"
                            );
                        }
                    }
                }
            }
        }
        let before = s.cam;
        s.world.spawn_silo(900, 900);
        ui.dispatch(&mut s, Action::Focus);
        assert_eq!(before.zoom, s.cam.zoom);
        assert_eq!(before.x, s.cam.x);
        assert_eq!(before.y, s.cam.y);
    }

    #[test]
    fn base_overview_frames_home_volume_at_requested_ui_scales_without_world_mutation() {
        for (w, h) in [(1100, 820), (1600, 1200), (1280, 720)] {
            for scale in [100, 125, 150] {
                let (mut s, mut ui) = setup();
                s.cam.enable_orbit_3d(w as f32, h as f32);
                ui.ui_scale = scale;
                ui.prepare_ui_viewport(w, h);
                let before = s.world.save_to_string();
                let player = (s.player_x, s.player_y);
                ui.dispatch(&mut s, Action::Focus);
                assert_eq!(before, s.world.save_to_string());
                assert_eq!(player, (s.player_x, s.player_y));
                assert_eq!(s.target_zoom, s.cam.zoom);
                assert!(s.selected_cell.is_none());
                let sx = w as f32 / ui.viewport.0 as f32;
                let sy = h as f32 / ui.viewport.1 as f32;
                for x in [-144.0, 1008.0] {
                    for y in [-32.0, 672.0] {
                        for z in [0.0, 96.0] {
                            let (x, y) = s.cam.world3_to_screen(x, y, z);
                            assert!(x >= 20.0 * sx - 0.1 && x <= w as f32 - 256.0 * sx + 0.1);
                            assert!(y >= 112.0 * sy - 0.1 && y <= h as f32 - 116.0 * sy + 0.1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn guide_is_camera_independent_and_never_teleports() {
        let (mut s, mut ui) = setup();
        let pos = (s.player_x, s.player_y);
        let cam = s.cam.focus_world_px();
        ui.dispatch(&mut s, Action::GuideBase);
        let d = ui.navigation.destination.as_ref().unwrap().distance(&s);
        assert_eq!(s.cam.focus_world_px(), cam);
        s.pan_to_cell(-500., -500., 1100, 820);
        assert_eq!(ui.navigation.destination.as_ref().unwrap().distance(&s), d);
        assert_eq!((s.player_x, s.player_y), pos);
    }
    #[test]
    fn follow_is_explicit_and_preserves_player() {
        let (mut s, mut ui) = setup();
        let pos = (s.player_x, s.player_y);
        s.pan_to_cell(-200., -200., 1100, 820);
        ui.dispatch(&mut s, Action::FollowEngineer);
        assert!(s.cam_follow);
        assert_eq!((s.player_x, s.player_y), pos);
        let (x, y) = s.cam.focus_world_px();
        assert!((x - pos.0).abs() < 0.01 && (y - pos.1).abs() < 0.01);
    }
    #[test]
    fn view_base_does_not_move_player_or_set_destination() {
        let (mut s, mut ui) = setup();
        let pos = (s.player_x, s.player_y);
        ui.dispatch(&mut s, Action::Focus);
        assert_eq!((s.player_x, s.player_y), pos);
        assert!(!s.cam_follow);
        assert!(ui.navigation.destination.is_none());
        assert!(s.selected_cell.is_none());
    }
    #[test]
    fn locate_cycles_live_cells_and_ignores_resolved_alert() {
        let (mut s, mut ui) = setup();
        let a = s.world.spawn_smelter(20, 20, Dir::East, 1.0);
        s.world.spawn_smelter(-20, -20, Dir::East, 1.0);
        let pos = (s.player_x, s.player_y);
        ui.dispatch(&mut s, Action::LocateIssue(IssueKind::Input));
        assert_eq!(s.selected_cell, Some((-20, -20)));
        ui.dispatch(&mut s, Action::LocateIssue(IssueKind::Input));
        assert_eq!(s.selected_cell, Some((20, 20)));
        assert_eq!((s.player_x, s.player_y), pos);
        s.world.disabled_entities.insert(a);
        ui.dispatch(&mut s, Action::LocateIssue(IssueKind::Output));
        assert!(s.status_text().contains("resuelto"));
    }
    #[test]
    fn objective_changes_neither_world_nor_research() {
        let (mut s, mut ui) = setup();
        s.tool = Tool::Build(BuildKind::Lab);
        let before = s.world.save_to_string();
        ui.dispatch(&mut s, Action::PinBuild);
        assert_eq!(ui.navigation.goal, Some(BuildKind::Lab));
        assert_eq!(s.world.save_to_string(), before);
        ui.dispatch(&mut s, Action::ClearGoal);
        assert_eq!(ui.navigation.goal, None);
    }
    #[test]
    fn material_count_uses_accessible_inventory_and_pole_alternative() {
        let (mut s, _) = setup();
        s.build_mode = BuildMode::Cost;
        s.world.backpack.add(ItemType::Plate, 6);
        assert_eq!(build_available(&s, BuildKind::Belt), 6);
        s.world.backpack.add(ItemType::Wood, 4);
        s.world.backpack.add(ItemType::CopperWire, 4);
        assert_eq!(build_available(&s, BuildKind::PowerPole), 5);
        assert!(build_cost_line(&s, BuildKind::PowerPole).contains("alternativa"));
    }
    #[test]
    fn bearing_uses_world_north_with_negative_cells() {
        let (mut s, _) = setup();
        s.player_x = -320.;
        s.player_y = -320.;
        let d = Destination {
            name: "n".into(),
            x: -320.,
            y: -640.,
        };
        assert_eq!(d.bearing(&s), "N");
        assert_eq!(d.distance(&s), 10.);
    }
    #[test]
    fn rotation_label_tracks_actual_direction() {
        assert_eq!(direction_short(Dir::West), "OESTE");
        assert_eq!(direction_short(Dir::North), "NORTE");
    }
    #[test]
    fn navigation_hud_has_actions_and_keeps_cards_above_build_lane() {
        let (s, mut ui) = setup();
        let mut pixels = vec![0; 1100 * 820];
        ui.draw(&s, &mut pixels, 1100, 820);
        for a in [Action::GuideBase, Action::FollowEngineer, Action::Focus] {
            assert!(ui.hits.iter().any(|h| h.action == a));
        }
        for hit in &ui.hits {
            assert!(
                hit.rect.x >= 0
                    && hit.rect.y >= 0
                    && hit.rect.x + hit.rect.w <= 1100
                    && hit.rect.y + hit.rect.h <= 820,
                "{}",
                hit.label
            )
        }
    }
    #[test]
    fn hud_cards_consume_build_and_movement_input() {
        let (mut s, mut ui) = setup();
        s.tool = Tool::Build(BuildKind::Smelter);
        ui.dispatch(&mut s, Action::GuideBase);
        let mut pixels = vec![0; 1100 * 820];
        for (x, y) in [(30., 80.), (30., 140.), (870., 270.), (30., 650.)] {
            ui.draw(&s, &mut pixels, 1100, 820);
            let mut input = FrameInput {
                mouse_pos: Some((x, y)),
                left_pressed: true,
                left_down: true,
                laser_held: true,
                ..FrameInput::default()
            };
            assert!(ui.input(&mut s, &mut input, Keys::default()));
            assert!(!input.left_pressed && !input.left_down && !input.laser_held);
        }
    }
    #[test]
    fn all_alert_pages_and_goal_fit_above_feedback_at_supported_viewports() {
        let (mut s, mut ui) = setup();
        ui.navigation.goal = Some(BuildKind::Smelter);
        for (width, height) in [(1100, 820), (1280, 720), (1920, 1080)] {
            let mut pixels = vec![0; width * height];
            for page in 0..3 {
                ui.navigation.groups = [
                    IssueKind::Power,
                    IssueKind::Exhausted,
                    IssueKind::Output,
                    IssueKind::Input,
                    IssueKind::Project,
                    IssueKind::Science,
                ]
                .into_iter()
                .map(|kind| IssueGroup {
                    kind,
                    cells: vec![(4, 4)],
                })
                .collect();
                ui.navigation.refresh = 1;
                ui.navigation.issue_page = page;
                s.tool = Tool::Build(BuildKind::Smelter);
                ui.draw(&s, &mut pixels, width, height);
                for hit in &ui.hits {
                    if matches!(
                        hit.action,
                        Action::LocateIssue(_) | Action::NextIssues | Action::ClearGoal
                    ) {
                        assert!(
                            hit.rect.y + hit.rect.h < height as i32 - 158,
                            "{} at {}x{}",
                            hit.label,
                            width,
                            height
                        );
                    }
                }
            }
        }
    }
}
