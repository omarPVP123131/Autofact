use super::*;
// Native research layout, following reference CSS. No browser at runtime.
// Research-only type atlas preserves typography in the other native interfaces.
#[allow(dead_code)] // Narrow CSS sizes are exported for subsequent responsive layout work.
mod research_type {
    include!("../ui_type.rs");
}
use research_type as rt;
impl Canvas<'_> {
    pub(super) fn research_glyph(
        ch: char,
        style: usize,
        phase: usize,
    ) -> Option<&'static [i32; 7]> {
        let base = style * 4 * rt::CHAR_COUNT;
        let ci = rt::GLYPHS[base..base + rt::CHAR_COUNT]
            .iter()
            .position(|g| g[0] == ch as i32)?;
        rt::GLYPHS.get(base + phase * rt::CHAR_COUNT + ci)
    }
    pub(super) fn research_kern(style: usize, left: char, right: char) -> f32 {
        let key = [style as i32, left as i32, right as i32];
        rt::KERNING
            .binary_search_by(|g| g[..3].cmp(&key))
            .ok()
            .map_or(0., |i| rt::KERNING[i][3] as f32 / 64.)
    }
    pub(super) fn research_measure(text: &str, style: usize, spacing: f32) -> f32 {
        let mut width = 0.;
        let mut previous = None;
        for ch in text.chars() {
            if let Some(p) = previous {
                width += Self::research_kern(style, p, ch);
            }
            width += Self::research_glyph(ch, style, 0).map_or(0., |g| g[5] as f32 / 64.) + spacing;
            previous = Some(ch);
        }
        width
    }
    pub(super) fn research_baseline(y: f32, style: usize, line_height: f32) -> i32 {
        let m = rt::METRICS[style];
        // Resolve the baseline inside the CSS line box first, then snap the
        // positioned line box. Flooring the sum drifts on fractional rows.
        (y + ((line_height - (m[2] + m[3]) as f32) / 2. + m[2] as f32).floor()).round() as i32
    }
    // y is the TOP of the CSS line box, not an approximate font-size baseline.
    pub(super) fn research_text(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        style: usize,
        line_height: f32,
        spacing: f32,
        color: u32,
    ) {
        let baseline = Self::research_baseline(y, style, line_height);
        let mut pen = x;
        let mut previous = None;
        for ch in text.chars() {
            if let Some(p) = previous {
                pen += Self::research_kern(style, p, ch);
            }
            let quantized = (pen * 4.).round() as i32;
            if let Some(g) = Self::research_glyph(ch, style, quantized.rem_euclid(4) as usize) {
                for gy in 0..g[4] {
                    for gx in 0..g[3] {
                        let alpha = rt::FONT[(g[6] + gy * g[3] + gx) as usize] as u32;
                        self.pixel(
                            quantized.div_euclid(4) + g[1] + gx,
                            baseline + g[2] + gy,
                            ((color >> 24) * alpha / 255) << 24 | (color & 0xffffff),
                        );
                    }
                }
                pen += g[5] as f32 / 64. + spacing;
            }
            previous = Some(ch);
        }
    }
    pub(super) fn research_lines(text: &str, style: usize, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in text.split_whitespace() {
            let next = if line.is_empty() {
                word.into()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && Self::research_measure(&next, style, 0.) > width {
                lines.push(line);
                line = word.into();
            } else {
                line = next;
            }
        }
        lines.push(line);
        lines
    }
    pub(super) fn research_wrap(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        width: f32,
        style: usize,
        line_height: f32,
        color: u32,
    ) -> f32 {
        let lines = Self::research_lines(text, style, width);
        for (i, line) in lines.iter().enumerate() {
            self.research_text(
                line,
                x,
                y + i as f32 * line_height,
                style,
                line_height,
                0.,
                color,
            );
        }
        y + lines.len() as f32 * line_height
    }
    pub(super) fn research_icon(&mut self, index: usize, x: f32, y: f32) {
        let [size, offset] = rt::SPRITES[index];
        for dy in 0..size {
            for dx in 0..size {
                let p = offset + (dy * size + dx) * 4;
                self.pixel(
                    x.round() as i32 + dx as i32,
                    y.round() as i32 + dy as i32,
                    ((rt::ICONS[p + 3] as u32) << 24)
                        | ((rt::ICONS[p] as u32) << 16)
                        | ((rt::ICONS[p + 1] as u32) << 8)
                        | rt::ICONS[p + 2] as u32,
                );
            }
        }
    }
}
pub(super) fn research_rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(
        x.round() as i32,
        y.round() as i32,
        (x + w).round() as i32 - x.round() as i32,
        (y + h).round() as i32 - y.round() as i32,
    )
}
impl DesktopUi {
    pub(super) fn research_button(
        &mut self,
        c: &mut Canvas,
        x: f32,
        y: f32,
        width: f32,
        label: &str,
        action: Action,
        enabled: bool,
        small: bool,
    ) -> f32 {
        let style = if small {
            rt::MAINTENANCE
        } else if action == Action::StartResearch {
            rt::PRIMARY
        } else {
            rt::BUTTON
        };
        let line_height = if small { 15.4 } else { 18.2 };
        let padding = if small { 8. } else { 11. };
        let lines = Canvas::research_lines(label, style, width - padding * 2. - 2.);
        let height = if small {
            (lines.len() as f32).max(2.) * line_height + 2. * padding + 2.
        } else {
            lines.len() as f32 * line_height + 2. * padding + 2.
        };
        let r = research_rect(x, y, width, height);
        let over = self.hover.is_some_and(|(mx, my)| r.contains(mx, my));
        // CSS opacity applies to the entire button as one composited group.
        let visible = c.clip.map_or(r, |clip| intersection(r, clip));
        let visible = intersection(visible, Rect::new(0, 0, c.w, c.h));
        let canvas_width = c.w;
        let saved: Vec<u32> = if !enabled {
            (visible.y..visible.y + visible.h)
                .flat_map(|yy| {
                    (visible.x..visible.x + visible.w)
                        .map(move |xx| (yy * canvas_width + xx) as usize)
                })
                .map(|i| c.buf[i])
                .collect()
        } else {
            Vec::new()
        };
        let primary = action == Action::StartResearch;
        let danger = action == Action::Command(2);
        let (top, bottom, border, color) = if primary {
            (AMBER, AMBER, 0xfff5c28a, 0xff17212a)
        } else if danger {
            (0xff471c1c, 0xff2b1010, 0xffe05d52, 0xffffe2e0)
        } else if over {
            (0xff2d3644, 0xff1f2631, AMBER, 0xffffffff)
        } else {
            (0xff232a35, 0xff171c24, 0xff354250, 0xffe8f0f5)
        };
        c.research_shape(
            [x, y, width, height],
            6.,
            Some((top, bottom)),
            Some((border, 1.)),
        );
        for (i, line) in lines.iter().enumerate() {
            let xx = x + (width - Canvas::research_measure(line, style, 0.)) / 2.;
            c.research_text(
                line,
                xx,
                y + (height - lines.len() as f32 * line_height) / 2. + i as f32 * line_height,
                style,
                line_height,
                0.,
                color,
            );
        }
        if !enabled {
            let mut i = 0;
            for yy in visible.y..visible.y + visible.h {
                for xx in visible.x..visible.x + visible.w {
                    let p = (yy * c.w + xx) as usize;
                    let fg = c.buf[p];
                    let bg = saved[i];
                    let mut out = 0xff000000;
                    for shift in [0, 8, 16] {
                        out |= (((fg >> shift & 255) * 140 + (bg >> shift & 255) * 115 + 127)
                            / 255)
                            << shift;
                    }
                    c.buf[p] = out;
                    i += 1;
                }
            }
        }
        if visible.w > 0 && visible.h > 0 {
            self.hit(visible, action, label, enabled);
        }
        y + height
    }
    pub(super) fn research(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        let pod = s.selected_entity_id().is_none();
        let x = r.x as f32;
        let top = r.y as f32;
        c.rect(Rect::new(r.x + 1, r.y + 3, r.w - 2, 116), 0xff15232e, 0);
        c.research_text(
            "CIENCIA Y DESARROLLO",
            x + 27.,
            top + 30.,
            rt::EYEBROW,
            11.,
            1.3,
            0xff8ea9ba,
        );
        c.research_text(
            if pod {
                "Centro de investigación EV-07"
            } else {
                "Laboratorio de investigación"
            },
            x + 27.,
            top + 50.,
            rt::HEADER,
            26.,
            0.,
            0xfff1f5f8,
        );
        c.research_text(
            &if pod {
                "Cápsula de aterrizaje · Investigación inicial".into()
            } else {
                let (xx, yy) = s.selected_cell.unwrap();
                format!("Estación científica ({xx}, {yy})")
            },
            x + 27.,
            top + 83.,
            rt::BODY,
            14.,
            0.,
            0xff9fb4c4,
        );
        c.line(r.x + 1, r.y + 118, r.x + r.w - 1, r.y + 118, EDGE);
        let y = top + 119.;
        let sidebar = 300.min(r.w / 3);
        let sx = x + 23.;
        let sw = (sidebar - 45) as f32;
        let bodyh = r.h - 120;
        c.rect(Rect::new(r.x + 1, y as i32, sidebar, bodyh), 0xff0d1720, 0);
        c.line(r.x + sidebar, y as i32, r.x + sidebar, r.y + r.h - 1, EDGE);
        c.clip = Some(Rect::new(r.x + 1, y as i32, sidebar - 1, bodyh));
        let mut yy = y + 22. - self.scroll as f32;
        c.research_icon(8, sx, yy);
        yy += 77.;
        c.research_text(
            "ESTE LABORATORIO",
            sx,
            yy,
            rt::EYEBROW,
            11.,
            1.3,
            0xff8ea9ba,
        );
        yy += 23.;
        let project = s.selected_project();
        let buffer = s.machine_info(4);
        let bag = s.world.backpack.get(ItemType::Circuit);
        let paused = s.machine_info(0) == 1;
        yy = c.research_wrap(
            project.map_or("Sin proyecto asignado", |t| TECH_NAMES[t.index()]),
            sx,
            yy,
            sw,
            rt::SECTION,
            23.8,
            0xffeef4f7,
        ) + 12.;
        let status = if paused {
            "Laboratorio pausado. Reanúdalo para continuar."
        } else if project.is_none() {
            "No investiga nada hasta que tú lo decidas."
        } else if !pod && s.machine_info(5) == 0 {
            "Sin electricidad. Conecta un poste y revisa la red."
        } else if buffer == 0 {
            "Esperando Chips. Cárgalos aquí o usa cintas y brazos."
        } else {
            "Investigando el proyecto que has elegido."
        };
        yy = c.research_wrap(status, sx, yy, sw, rt::BODY, 19.8, MUTED) + 12.;
        // In a flex column the empty progress block collapses; an active fill retains 5px.
        if let Some(t) = project {
            c.rect(research_rect(sx, yy, sw, 5.), 0xff223341, 3);
            c.rect(
                research_rect(
                    sx,
                    yy,
                    sw * (s.world.research.progress[t.index()] as f32 / t.def().module_cost as f32)
                        .min(1.),
                    5.,
                ),
                GREEN,
                3,
            );
            yy += 5.;
        }
        yy += 12.;
        let progress = project.map_or_else(
            || "El progreso de proyectos anteriores se conserva.".into(),
            |t| {
                format!(
                    "{} de {} Chips analizados",
                    s.world.research.progress[t.index()],
                    t.def().module_cost
                )
            },
        );
        yy = c.research_wrap(&progress, sx, yy, sw, rt::BODY, 19.8, MUTED) + 12.;
        c.research_shape([sx, yy, sw, 63.6], 8., None, Some((0xff30404d, 1.)));
        c.research_icon(9, sx + 10., yy + 14.3);
        c.research_text(
            &format!("{buffer} / 8"),
            sx + 57.,
            yy + 13.,
            rt::STOCK,
            20.,
            0.,
            0xffe1eff4,
        );
        c.research_text(
            "Chips en este laboratorio",
            sx + 57.,
            yy + 38.,
            rt::SMALL,
            12.6,
            0.,
            0xff91a8b9,
        );
        let bx = sx + sw - 10. - Canvas::research_measure("En tu mochila", rt::SMALL, 0.);
        c.research_text(
            &bag.to_string(),
            bx,
            yy + 13.,
            rt::STOCK,
            20.,
            0.,
            0xffe1eff4,
        );
        c.research_text(
            "En tu mochila",
            bx,
            yy + 38.,
            rt::SMALL,
            12.6,
            0.,
            0xff91a8b9,
        );
        yy += 75.6;
        yy = self.research_button(
            c,
            sx,
            yy,
            sw,
            "Cargar Chips de tu mochila",
            Action::Command(27),
            bag > 0 && buffer < 8,
            false,
        ) + 12.;
        if pod && !s.world.pod_cargo.is_empty() {
            yy = self.research_button(
                c,
                sx,
                yy,
                sw,
                &format!(
                    "Recoger {} suministros de EV-07",
                    s.world
                        .pod_cargo
                        .counts
                        .iter()
                        .map(|&n| n as u32)
                        .sum::<u32>()
                ),
                Action::Command(33),
                true,
                false,
            ) + 12.;
        }
        yy += 5.;
        c.line(
            sx as i32,
            yy.round() as i32,
            (sx + sw) as i32,
            yy.round() as i32,
            0xff30404d,
        );
        yy += 18.;
        c.research_text("TU ELECCIÓN", sx, yy, rt::EYEBROW, 11., 1.3, 0xff8ea9ba);
        yy += 23.;
        let chosen = self.research_choice.map(|i| TechId::ALL[i as usize]);
        yy = c.research_wrap(
            chosen.map_or("Elige una investigación", |t| TECH_NAMES[t.index()]),
            sx,
            yy,
            sw,
            rt::SECTION,
            23.8,
            0xffeef4f7,
        ) + 12.;
        let locked = chosen
            .and_then(|t| t.def().prereq)
            .filter(|&t| !s.world.research.is_unlocked(t));
        let reward = locked.map_or_else(
            || {
                chosen
                    .map_or("Consulta qué desbloquea cada tarjeta.", |t| {
                        TECH_REWARD[t.index()]
                    })
                    .to_string()
            },
            |t| format!("Primero completa «{}».", TECH_NAMES[t.index()]),
        );
        yy = c.research_wrap(&reward, sx, yy, sw, rt::BODY, 19.8, MUTED) + 12.;
        let label = chosen.map_or("Selecciona un proyecto →", |t| {
            if s.world.research.is_unlocked(t) {
                "Ya descubierta"
            } else if locked.is_some() {
                "Requiere investigación anterior"
            } else if Some(t) == project {
                "Investigando aquí"
            } else {
                "Investigar →"
            }
        });
        yy = self.research_button(
            c,
            sx,
            yy,
            sw,
            label,
            Action::StartResearch,
            chosen.is_some_and(|t| s.world.research.can_research(t) && Some(t) != project),
            false,
        ) + 12.;
        yy = self.research_button(
            c,
            sx,
            yy,
            sw,
            "Detener proyecto actual",
            Action::Command(35),
            project.is_some(),
            false,
        ) + 12.;
        if !pod {
            yy = self.research_button(
                c,
                sx,
                yy,
                sw,
                if paused {
                    "Reanudar laboratorio"
                } else {
                    "Pausar laboratorio"
                },
                Action::Command(36),
                true,
                false,
            ) + 12.;
            c.line(
                sx as i32,
                yy.round() as i32,
                (sx + sw) as i32,
                yy.round() as i32,
                0xff263744,
            );
            yy += 16.;
            let half = (sw - 8.) / 2.;
            for row in [
                [("Recoger Chips sin usar", 21), ("Rotar laboratorio", 1)],
                [
                    ("Construir otro laboratorio", 3),
                    ("Desmontar laboratorio", 2),
                ],
            ] {
                let mut end = yy;
                for (col, (label, cmd)) in row.into_iter().enumerate() {
                    end = end.max(self.research_button(
                        c,
                        sx + col as f32 * (half + 8.),
                        yy,
                        half,
                        label,
                        Action::Command(cmd),
                        true,
                        true,
                    ));
                }
                yy = end + 8.;
            }
            yy += 4.;
        }
        c.line(
            sx as i32,
            yy.round() as i32,
            (sx + sw) as i32,
            yy.round() as i32,
            0xff263744,
        );
        yy += 13.;
        yy=c.research_wrap("El progreso se comparte. Cada laboratorio necesita su propio proyecto. Al terminar, espera tu siguiente elección.",sx,yy,sw,rt::BODY,19.8,MUTED);
        self.max_scroll = (yy + self.scroll as f32 + 22. - (r.y + r.h - 1) as f32)
            .ceil()
            .max(0.) as i32;
        c.clip = None;
        let tx = x + sidebar as f32 + 25.;
        let tw = (r.w - sidebar - 50) as f32;
        let viewport = research_rect(
            x + sidebar as f32 + 1.,
            y,
            (r.w - sidebar - 2) as f32,
            bodyh as f32,
        );
        self.research_tree_viewport = Some(viewport);
        self.research_tree_max_scroll =
            (24. + 106.1875 + 504. + 24. - bodyh as f32).ceil().max(0.) as i32;
        let y = y - self.research_tree_scroll as f32;
        c.clip = Some(viewport);
        c.research_text(
            "TU PRÓXIMO AVANCE",
            tx,
            y + 30.,
            rt::EYEBROW,
            11.,
            1.3,
            0xff8ea9ba,
        );
        c.research_text(
            "¿Qué quieres descubrir?",
            tx,
            y + 51.,
            rt::TREE,
            25.,
            0.,
            0xffe7f0f5,
        );
        let done = TechId::ALL
            .iter()
            .filter(|&&t| s.world.research.is_unlocked(t))
            .count();
        let pill = format!("{done} / 4 completadas");
        let pw = Canvas::research_measure(&pill, rt::COUNTER, 0.) + 22.;
        let px = tx + tw - pw;
        c.research_shape([px, y + 39.5, pw, 29.], 14.5, None, Some((0xff315c5b, 1.)));
        c.research_text(&pill, px + 11., y + 47.5, rt::COUNTER, 13., 0., 0xff7bd9cc);
        c.research_wrap(
            "Elige una tarjeta y confirma «Investigar». Abrir esta ventana no consume Chips.",
            tx,
            y + 91.,
            tw,
            rt::BODY,
            19.2,
            0xff94adbf,
        );
        let cw = (tw - 14.) / 2.;
        let ch = 245.;

        for i in 0..4 {
            let t = TechId::ALL[i];
            let d = t.def();
            let done = s.world.research.is_unlocked(t);
            let locked = d.prereq.is_some_and(|t| !s.world.research.is_unlocked(t));
            let selected = self.research_choice == Some(i as u8);
            let ax = tx + (i % 2) as f32 * (cw + 14.);
            let ay = y + 130.1875 + (i / 2) as f32 * (ch + 14.);
            let a = research_rect(ax, ay, cw, ch);
            let fill = if locked {
                0xff15212c
            } else if selected {
                0xff1c363c
            } else {
                CARD
            };
            let edge = if done {
                0xff386353
            } else if selected {
                0xff74e0d2
            } else {
                0xff354c5e
            };
            c.research_shape([ax, ay, cw, ch], 10., Some((fill, fill)), Some((edge, 1.)));
            if selected {
                c.research_shape(
                    [ax + 1., ay + 1., cw - 2., ch - 2.],
                    9.,
                    None,
                    Some((GREEN, 1.)),
                );
            }
            c.research_text(
                &format!(
                    "0{} · {}",
                    i + 1,
                    ["Infraestructura", "Logística", "Producción", "Exploración"][i]
                ),
                ax + 19.,
                ay + 19.,
                rt::CARD_EYEBROW,
                13.5,
                1.17,
                0xff8ea9ba,
            );
            let badge = if done {
                "Completada"
            } else if locked {
                "Bloqueada"
            } else if project == Some(t) {
                "En curso"
            } else {
                "Disponible"
            };
            c.research_text(
                badge,
                ax + cw - 19. - Canvas::research_measure(badge, rt::BADGE, 0.),
                ay + 19.,
                rt::BADGE,
                12.6,
                0.,
                if selected || done {
                    0xff80e1be
                } else {
                    0xff97b7c9
                },
            );
            c.research_icon(i * 2 + usize::from(locked), ax + 19., ay + 45.5);
            c.research_wrap(
                TECH_NAMES[i],
                ax + 19.,
                ay + 100.5,
                cw - 38.,
                rt::SECTION,
                22.1,
                0xffe6f0f6,
            );
            c.research_wrap(
                TECH_DESC[i],
                ax + 19.,
                ay + 135.59375,
                cw - 38.,
                rt::BODY,
                19.8,
                0xffa2b7c7,
            );
            let p = s.world.research.progress[i];
            let progress = format!("{p} / {}", d.module_cost);
            c.research_text(
                &format!("{} Chips", d.module_cost),
                ax + 19.,
                ay + 194.609375,
                rt::CARD_BOTTOM,
                15.4,
                0.,
                0xffbfe5e1,
            );
            c.research_text(
                &progress,
                ax + cw - 19. - Canvas::research_measure(&progress, rt::CARD_BOTTOM, 0.),
                ay + 194.609375,
                rt::CARD_BOTTOM,
                15.4,
                0.,
                0xffbfe5e1,
            );
            c.research_shape(
                [ax + 19., ay + 223., cw - 38., 3.],
                1.5,
                Some((0xff223341, 0xff223341)),
                None,
            );
            c.research_shape(
                [
                    ax + 19.,
                    ay + 223.,
                    (cw - 38.) * (p as f32 / d.module_cost as f32).min(1.),
                    3.,
                ],
                1.5,
                Some((GREEN, GREEN)),
                None,
            );
            let visible = intersection(a, viewport);
            if visible.w > 0 && visible.h > 0 {
                self.hit(visible, Action::Research(i as u8), TECH_NAMES[i], true);
            }
        }
        c.clip = None;
        // Header close is research-specific; don't alter the other modal typography.
        let cr = Rect::new(r.x + r.w - 62, r.y + 24, 35, 35);
        c.research_shape(
            [cr.x as f32, cr.y as f32, 35., 35.],
            6.,
            Some((0xff232a35, 0xff171c24)),
            Some((0xff354250, 1.)),
        );
        c.research_text(
            "✕",
            cr.x as f32 + (35. - Canvas::research_measure("✕", rt::BUTTON, 0.)) / 2.,
            cr.y as f32 + 8.4,
            rt::BUTTON,
            18.2,
            0.,
            TEXT,
        );
        self.hit(cr, Action::Close, "Cerrar investigaciones", true);
    }
}

#[cfg(test)]
mod research_tests {
    use super::*;
    use crate::{Dir, HudConfig, World};
    fn lab() -> (DesktopUi, Session) {
        let mut s = Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820);
        let id = s.world.spawn_lab(26, 7, Dir::East);
        s.world.labs.get_mut(id).unwrap().modules = 3;
        s.world.research.unlock(TechId::ALL[0]);
        s.selected_cell = Some((26, 7));
        (DesktopUi::default(), s)
    }
    fn paint(ui: &mut DesktopUi, s: &Session, w: usize, h: usize) {
        ui.draw(s, &mut vec![0; w * h], w, h);
    }
    #[test]
    fn research_atlas_bounds_weights_and_kerning_are_real() {
        assert_eq!(rt::METRICS[rt::HEADER][1], 650);
        assert_eq!(rt::METRICS[rt::TREE][1], 550);
        assert_eq!(rt::METRICS[rt::SECTION][1], 600);
        assert_eq!(rt::GLYPHS.len(), rt::METRICS.len() * 4 * rt::CHAR_COUNT);
        for g in rt::GLYPHS {
            assert!((g[6] + g[3] * g[4]) as usize <= rt::FONT.len());
        }
        for &[size, offset] in rt::SPRITES {
            assert!(offset + size * size * 4 <= rt::ICONS.len());
        }
        assert!(
            Canvas::research_measure("AV", rt::HEADER, 0.)
                < Canvas::research_measure("A", rt::HEADER, 0.)
                    + Canvas::research_measure("V", rt::HEADER, 0.)
        );
        assert!(
            (Canvas::research_measure("TU ELECCIÓN", rt::EYEBROW, 1.3)
                - Canvas::research_measure("TU ELECCIÓN", rt::EYEBROW, 0.)
                - 14.3)
                .abs()
                < 0.01
        );
    }
    #[test]
    fn research_choice_buttons_follow_reference_and_clip_sidebar() {
        let (mut ui, mut s) = lab();
        paint(&mut ui, &s, 1100, 820);
        ui.dispatch(&mut s, Action::Research(1));
        paint(&mut ui, &s, 1100, 820);
        let start = ui
            .hits
            .iter()
            .find(|h| h.action == Action::StartResearch)
            .unwrap();
        assert_eq!(start.rect, Rect::new(43, 675, 255, 42));
        assert!(start.enabled);
        assert_eq!(s.selected_project(), None);
        assert_eq!(ui.max_scroll, 267);
        for hit in ui
            .hits
            .iter()
            .filter(|h| matches!(h.action, Action::Command(_)))
        {
            assert!(hit.rect.y >= 139 && hit.rect.y + hit.rect.h <= 799);
        }
        ui.scroll = ui.max_scroll;
        paint(&mut ui, &s, 1100, 820);
        for cmd in [21, 1, 3, 2] {
            assert!(
                ui.hits.iter().any(|h| h.action == Action::Command(cmd)),
                "maintenance action {cmd} missing after scrolling"
            );
        }
        ui.dispatch(&mut s, Action::StartResearch);
        assert_eq!(s.selected_project(), Some(TechId::ALL[1]));
        paint(&mut ui, &s, 1100, 820);
        assert!(
            !ui.hits
                .iter()
                .find(|h| h.action == Action::StartResearch)
                .unwrap()
                .enabled
        );
    }
    #[test]
    fn research_tree_scroll_is_independent_and_hits_cannot_escape_viewport() {
        let (mut ui, mut s) = lab();
        paint(&mut ui, &s, 1100, 520);
        assert!(ui.research_tree_max_scroll > 0);
        let old = ui.scroll;
        let mut input = FrameInput {
            mouse_pos: Some((750., 350.)),
            scroll_y: -3.,
            ..FrameInput::default()
        };
        ui.input(&mut s, &mut input, Keys::default());
        assert!(ui.research_tree_scroll > 0);
        assert_eq!(ui.scroll, old);
        assert_eq!(input.scroll_y, 0.);
        paint(&mut ui, &s, 1100, 520);
        let viewport = ui.research_tree_viewport.unwrap();
        for hit in ui
            .hits
            .iter()
            .filter(|h| matches!(h.action, Action::Research(_)))
        {
            assert_eq!(hit.rect, intersection(hit.rect, viewport));
        }
        assert!(ui.hits.iter().any(|h| h.action == Action::Close));
    }
}

#[cfg(test)]
mod research_baseline_tests {
    use super::*;
    #[test]
    fn fractional_css_line_boxes_snap_baselines_in_the_right_order() {
        assert_eq!(Canvas::research_baseline(369.6875, rt::SECTION, 22.1), 387);
        assert_eq!(
            Canvas::research_baseline(463.796875, rt::CARD_BOTTOM, 15.4),
            475
        );
        assert_eq!(Canvas::research_baseline(261., rt::SECTION, 23.8), 278);
        assert_eq!(Canvas::research_baseline(404.78125, rt::BODY, 19.8), 418);
        for offset in [-30., 0., 50.] {
            assert_eq!(
                Canvas::research_baseline(369.6875 + offset, rt::SECTION, 22.1),
                387 + offset as i32
            );
        }
    }
}
