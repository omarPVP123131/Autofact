use super::*;
// Native block layout transcribed from the authoritative v0.9 machine CSS.
// Geometry is computed from live contents; screenshots are NEVER used as runtime assets.
#[derive(Clone, Debug)]
pub(super) struct MachineLayout {
    pub(super) padding: f32,
    pub(super) header: f32,
    pub(super) status: f32,
    pub(super) help: f32,
    pub(super) power: Option<f32>,
    pub(super) configuration: Option<f32>,
    pub(super) progress: Option<f32>,
    pub(super) slots: f32,
    pub(super) collect: Option<f32>,
    pub(super) recipe: Option<f32>,
    pub(super) depot: Option<f32>,
    pub(super) tools: f32,
    pub(super) direction: f32,
    pub(super) actions: f32,
    pub(super) height: f32,
}
pub(super) fn reference_machine(s: &Session) -> bool {
    s.selected_entity_id()
        .is_some_and(|id| s.world.assemblers.get(id).is_some() || s.world.depots.get(id).is_some())
}
pub(super) fn machine_help(s: &Session) -> String {
    flow_help(s)
        .or_else(|| production_explanation(&s.world, s.selected_entity_id()?))
        .unwrap_or_else(|| machine_base_help(s).to_owned())
}
pub(super) fn machine_base_help(s: &Session) -> &'static str {
    if let Some(d) = s
        .selected_entity_id()
        .and_then(|id| hud_feedback::condition(&s.world, id))
    {
        if d.issue.is_some() {
            return d.hint;
        }
    }
    if let Some(a) = s
        .selected_entity_id()
        .and_then(|id| s.world.assemblers.get(id))
    {
        [
            "Fabrica Cable con Placas de Cobre. Necesita una placa para producir dos Cables.",
            "Fabrica Engranajes con Placas de Hierro. Necesita dos placas por Engranaje.",
            "Fabrica Chips con Cable y Engranajes. Necesita dos Cables y un Engranaje por Chip.",
        ][a.recipe.index().min(2)]
    } else {
        "Conecta dos estaciones y alimenta la de origen. El camión transporta la carga sin pasos extra."
    }
}
pub(super) fn text_line_count(text: &str, width: f32, size: i32, bold: bool) -> usize {
    let mut line = String::new();
    let mut lines = 1;
    for word in text.split_whitespace() {
        let next = if line.is_empty() {
            word.to_string()
        } else {
            format!("{line} {word}")
        };
        if !line.is_empty() && Canvas::measure(&next, size, bold) > width {
            lines += 1;
            line = word.to_string();
        } else {
            line = next;
        }
    }
    lines
}
impl DesktopUi {
    pub(super) fn machine_layout(&self, s: &Session, width: i32) -> MachineLayout {
        let id = s.selected_entity_id().unwrap();
        let asm = s.world.assemblers.get(id);
        let narrow = self.viewport.0 <= 800;
        let padding = if narrow { 16.0 } else { 24.0 };
        let inner = (width as f32 - 2.0 * padding - 2.0).max(80.0);
        let help_height = diagnosis_height(&machine_help(s), inner.min(700.0));
        let counts: Vec<usize> = (0..2)
            .map(|flow| (0..9).filter(|&i| s.machine_item(i, flow) > 0).count())
            .filter(|&n| n > 0)
            .collect();
        let slot_height = if counts.is_empty() {
            15.0
        } else if narrow {
            counts.iter().map(|&n| 50.0 + n as f32 * 43.0).sum::<f32>()
                + (counts.len() - 1) as f32 * 14.0
        } else {
            50.0 + *counts.iter().max().unwrap() as f32 * 43.0
        };
        let mut y = padding + 3.0;
        let mut block = |height: f32| {
            let top = y;
            y += height + 17.0;
            top
        };
        let header = block(63.0);
        let status = block(42.0);
        let help = block(help_height);
        let configuration = if asm.is_some() {
            Some(block(self.configuration_height(s, inner as i32) as f32))
        } else {
            None
        };
        let power = if asm.is_some() && s.world.require_power {
            Some(block(40.0))
        } else {
            None
        };
        let progress = if asm.is_some() {
            Some(block(20.0))
        } else {
            None
        };
        let slots = block(slot_height);
        let collectable = super::inspector_collection::inspector_collectable(s);
        let collect = if collectable {
            Some(block(30.1875))
        } else {
            None
        };
        let recipe = asm.map(|a| block(if a.tier < 2 { 170.1875 } else { 126.0 }));
        let depot = if s.world.depots.get(id).is_some() {
            let choices = if self.depot_choosing {
                let n = s
                    .world
                    .depots
                    .iter()
                    .filter(|(other, _)| *other != id)
                    .count();
                (20.140625 + n as f32 * 52.1875).min(230.0)
            } else {
                20.140625
            };
            Some(block(112.328125 + choices))
        } else {
            None
        };
        let tools = block(if inner < 444.0 { 98.375 } else { 44.1875 });
        // At narrow sizes CSS flex wraps when its label and buttons cannot share a row.
        let dir_height = if inner < 470.0 { 80.1875 } else { 54.1875 };
        let direction = block(dir_height);
        let actions = block(51.796875);
        let height = y - 17.0 + padding + 1.0;
        MachineLayout {
            padding,
            header,
            status,
            help,
            power,
            configuration,
            progress,
            slots,
            collect,
            recipe,
            depot,
            tools,
            direction,
            actions,
            height,
        }
    }
    // variants: 0 default, 1 active, 2 danger, 3 green collect, 4 primary, 5 recipe.
    pub(super) fn machine_button(
        &mut self,
        c: &mut Canvas,
        r: Rect,
        label: &str,
        action: Action,
        variant: u8,
        enabled: bool,
        size: i32,
    ) {
        let over = enabled && self.hover.is_some_and(|(x, y)| r.contains(x, y));
        let (top, bottom, edge, text) = match variant {
            1 => (0xff432a14, 0xff2a1a0c, 0xfff59b3d, 0xfffff6ea),
            2 => (0xff471c1c, 0xff2b1010, 0xffde4841, 0xffffe2e0),
            3 => (0xff16372c, 0xff0e241d, 0xff2fb880, 0xffdcfff0),
            4 => (0xffefb36e, 0xffefb36e, 0xfff5c28a, 0xff17212a),
            5 => (0xff1c2935, 0xff1c2935, 0xff3a4c5b, 0xffe6ebf2),
            _ => (0xff232a35, 0xff171c24, 0xff333c4a, 0xffe6ebf2),
        };
        // Disabled web controls use opacity .55. Blend over the machine card, not an unrelated grey.
        let opacity = if enabled { 255 } else { 140 };
        let tint = |v: u32| -> u32 {
            if enabled {
                v
            } else {
                let mut out = 0xff000000;
                for sh in [0, 8, 16] {
                    let a = (v >> sh) & 255;
                    let b = (0xff16222du32 >> sh) & 255;
                    out |= ((a * opacity + b * (255 - opacity)) / 255) << sh;
                }
                out
            }
        };
        c.gradient(r, tint(top), tint(bottom), 6);
        c.outline(r, if over { 0xffefb56f } else { tint(edge) }, 6);
        if variant == 1 || variant == 2 {
            c.line(
                r.x + 5,
                r.y + 1,
                r.x + r.w - 5,
                r.y + 3,
                if variant == 2 { 0xffde4841 } else { 0xffe07d24 },
            );
        }
        if !label.is_empty() {
            c.center(label, r, size, true, tint(text));
        }
        let hit = c.clip.map_or(r, |clip| intersection(r, clip));
        if hit.w > 0 && hit.h > 0 {
            self.hit(hit, action, label, enabled);
        }
    }
    pub(super) fn reference_machine_draw(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        let id = s.selected_entity_id().unwrap();
        let a = s.world.assemblers.get(id);
        let depot = s.world.depots.get(id);
        let layout = self.machine_layout(s, r.w);
        let x = r.x + layout.padding as i32 + 1;
        let inner = r.w - 2 * (layout.padding as i32) - 2;
        let body_clip = Rect::new(r.x + 1, r.y + 3, r.w - 2, r.h - 4);
        c.clip = Some(body_clip);
        let scroll = self.scroll;
        let y = |offset: f32| r.y + offset.round() as i32 - scroll;
        c.rect(r, 0xff111b24, 12);
        c.outline(r, 0xff3a4a58, 12);
        c.line(r.x + 12, r.y, r.x + r.w - 12, r.y + 3, 0xffedaa64);
        let header = y(layout.header);
        c.text(
            if a.is_some() {
                "Ensambladora"
            } else {
                "Estación de Camiones"
            },
            x,
            header + 22,
            23,
            true,
            0xffffffff,
        );
        let pos = s.selected_cell.unwrap();
        c.mono(
            &format!("Ubicación ({}, {})", pos.0, pos.1),
            x,
            header + 44,
            12.0,
            false,
            0xff8b95a5,
        );
        self.inspector_navigation(s, c, x, header + 27, inner - 50);
        c.line(x, header + 62, x + inner, header + 63, 0xff30404d);
        let paused = s.machine_info(0) == 1;
        let condition = hud_feedback::condition(&s.world, id);
        let status = if let Some(d) = condition {
            d.label
        } else if paused {
            "Pausada por ti"
        } else if depot.unwrap().role == autofact_core::DepotRole::Receive {
            "Recibiendo carga"
        } else {
            "Enviando carga"
        };
        let sy = y(layout.status);
        c.rect(Rect::new(x, sy, inner, 42), 0xff1c2933, 6);
        let led = if paused || condition.is_some_and(|d| d.issue.is_some()) {
            AMBER
        } else {
            GREEN
        };
        c.rect(Rect::new(x + 13, sy + 18, 8, 8), led, 1);
        c.text(status, x + 27, sy + 27, 14, true, 0xffe6ebf2);
        if let Some(a) = a {
            let d = a.recipe.def();
            let rate = if s.paused {
                "Pausa global".into()
            } else if paused {
                "En pausa".into()
            } else {
                format!(
                    "Nominal {:.0}/min",
                    60.0 / d.craft_time.max(0.05) * d.output.1 as f32 * a.speed_multiplier()
                )
            };
            c.mono_right(&rate, x + inner - 13, sy + 27, 14.0, true, 0xfff59b3d);
        }
        draw_diagnosis_text(c, &machine_help(s), x, y(layout.help) + 16, inner.min(700));
        if let Some(offset) = layout.configuration {
            self.configuration_controls(s, c, x, y(offset), inner);
        }
        if let Some(offset) = layout.power {
            let py = y(offset);
            let net = s.world.power_network_info_at_cell(pos.0, pos.1);
            let (status, values, color) = match net {
                Some(n) if n.tripped => (
                    "⚡ DISYUNTOR SALTADO",
                    format!("{:.1} / {:.1} MW", n.demand_mw, n.capacity_mw),
                    0xffff9a95,
                ),
                None => (
                    "⚡ SIN RED · CONECTA POSTE [0]",
                    "0.0 MW".into(),
                    0xffffd290,
                ),
                Some(n) if n.capacity_mw < 0.01 => {
                    ("⚡ SIN GENERACIÓN ACTIVA", "0.0 MW".into(), 0xffffd290)
                }
                Some(n) => (
                    "⚡ RED EN LÍNEA",
                    format!("{:.1} / {:.1} MW", n.demand_mw, n.capacity_mw),
                    0xff9edcff,
                ),
            };
            c.rect(Rect::new(x, py, inner, 40), 0xff101822, 0);
            c.outline(Rect::new(x, py, inner, 40), 0xff2a3b4c, 0);
            c.mono(status, x + 13, py + 25, 12.0, false, color);
            c.mono_right(&values, x + inner - 13, py + 25, 12.0, false, color);
        }
        if let Some(offset) = layout.progress {
            let py = y(offset);
            let a = a.unwrap();
            let prog = (a.timer / a.recipe.def().craft_time.max(0.01)).clamp(0., 1.);
            c.mono("Ciclo de trabajo", x, py + 9, 9.5, false, 0xff8b95a5);
            c.mono_right(
                &format!("{:.0}%", prog * 100.),
                x + inner,
                py + 9,
                9.5,
                false,
                0xff8b95a5,
            );
            let bar = Rect::new(x, py + 14, inner, 6);
            c.rect(bar, 0xff0c0f14, 0);
            c.outline(bar, 0xff27303d, 0);
            c.rect(
                Rect::new(
                    x + 1,
                    py + 15,
                    ((inner - 2) as f32 * prog).round() as i32,
                    4,
                ),
                0xfff59b3d,
                0,
            );
        }
        let narrow = self.viewport.0 <= 800;
        let mut col = 0;
        let mut slot_y = y(layout.slots);
        for flow in 0..2 {
            let items: Vec<_> = (0..9)
                .filter_map(|i| {
                    let n = s.machine_item(i, flow);
                    (n > 0).then_some((i, n))
                })
                .collect();
            if items.is_empty() {
                continue;
            }
            let width = if narrow { inner } else { (inner - 14) / 2 };
            let bx = x + if narrow { 0 } else { col * (width + 14) };
            let height = 50 + 43 * items.len() as i32;
            let b = Rect::new(bx, slot_y, width, height);
            c.rect(b, 0xff0d1720, 8);
            c.outline(b, 0xff2b3b48, 8);
            c.text(
                if flow == 0 {
                    "Materiales dentro"
                } else {
                    "Objetos producidos"
                },
                bx + 13,
                slot_y + 24,
                12,
                false,
                0xff9fb5c6,
            );
            for (i, (it, n)) in items.iter().enumerate() {
                let iy = slot_y + 37 + i as i32 * 43;
                c.icon(*it as usize, bx + 13, iy, 36);
                c.text(
                    ITEM_NAMES[*it as usize],
                    bx + 59,
                    iy + 23,
                    14,
                    false,
                    0xffe6ebf2,
                );
                c.mono_right(
                    &n.to_string(),
                    bx + width - 13,
                    iy + 23,
                    14.0,
                    true,
                    0xffffd19b,
                );
            }
            col += 1;
            if narrow {
                slot_y += height + 14;
            }
        }
        if col == 0 {
            c.text(
                "No hay materiales almacenados.",
                x,
                slot_y + 12,
                13,
                false,
                0xff8199ac,
            );
        }
        if let Some(offset) = layout.collect {
            self.machine_button(
                c,
                Rect::new(x, y(offset), inner, 30),
                super::inspector_collection::COLLECT_LABEL,
                Action::Command(21),
                3,
                true,
                13,
            );
        }
        if let Some(offset) = layout.recipe {
            let ry = y(offset);
            let a = a.unwrap();
            let height = if a.tier < 2 { 170 } else { 126 };
            let b = Rect::new(x, ry, inner, height);
            c.rect(b, 0xff16222d, 8);
            c.outline(b, 0xff304150, 8);
            c.text("QUÉ OBJETO FABRICAR", x + 17, ry + 29, 12, true, 0xffc2d0da);
            let bw = (inner - 54) as f32 / 3.;
            for (i, label) in ["Cable", "Engranaje", "Chip"].iter().enumerate() {
                let bx = x + 17 + (i as f32 * (bw + 10.)).round() as i32;
                let br = Rect::new(bx, ry + 45, bw.round() as i32, 64);
                let selected = a.recipe.index() == i;
                self.machine_button(c, br, "", Action::Command(18 + i as u32), 5, true, 13);
                if selected {
                    c.rect(br, 0xff3c3023, 6);
                    c.outline(br, 0xffefb56f, 6);
                    c.line(br.x + 5, br.y + 1, br.x + br.w - 5, br.y + 3, 0xfff5a642);
                }
                if let Some(h) = self.hits.last_mut() {
                    h.label = label.to_string();
                }
                c.icon([4, 5, 6][i], br.x + 11, br.y + 14, 36);
                c.text(
                    label,
                    br.x + 57,
                    br.y + 40,
                    13,
                    true,
                    if selected { 0xffffe1b5 } else { 0xffe6ebf2 },
                );
            }
            if a.tier < 2 {
                let unlocked = s.world.research.is_unlocked(TechId::AssemblerMk2);
                self.machine_button(
                    c,
                    Rect::new(x + 17, ry + 125, inner - 34, 28),
                    if unlocked {
                        "Mejorar a Mk.2 · 12 Placas de Hierro y 10 de Cobre"
                    } else {
                        "Mejora bloqueada · Investiga Ensambladoras mejoradas"
                    },
                    Action::Command(28),
                    3,
                    unlocked,
                    13,
                );
            }
        }
        if let Some(offset) = layout.depot {
            let dy = y(offset);
            let d = depot.unwrap();
            let recv = d.role == autofact_core::DepotRole::Receive;
            c.wrap(
                "Cintas o brazos meten la carga. El camión viaja y la otra estación la entrega.",
                x,
                dy + 25,
                inner,
                13,
                20,
                false,
                0xffe6ebf2,
            );
            self.machine_button(
                c,
                Rect::new(x, dy + 44, 133, 44),
                "↑ Enviar carga",
                Action::DepotChoose,
                if recv { 0 } else { 1 },
                true,
                13,
            );
            self.machine_button(
                c,
                Rect::new(x + 141, dy + 44, 138, 44),
                "↓ Recibir carga",
                Action::DepotReceive,
                if recv { 1 } else { 0 },
                true,
                13,
            );
            let mut yy = dy + 100;
            if self.depot_choosing {
                let count = s
                    .world
                    .depots
                    .iter()
                    .filter(|(other, _)| *other != id)
                    .count();
                let content_height = (20.140625 + count as f32 * 52.1875).round() as i32;
                let route_area = Rect::new(x, yy, inner, content_height.min(230));
                self.depot_max_scroll = (content_height - 230).max(0);
                self.depot_scroll = self.depot_scroll.clamp(0, self.depot_max_scroll);
                self.depot_viewport = Some(intersection(route_area, body_clip));
                c.clip = self.depot_viewport;
                yy -= self.depot_scroll;
                c.text(
                    if count > 0 {
                        "Elige dónde entregar:"
                    } else {
                        "Construye otra estación para conectar la ruta."
                    },
                    x,
                    yy + 14,
                    13,
                    false,
                    0xffe6ebf2,
                );
                yy += 28;
                for (other, _) in s.world.depots.iter() {
                    if other == id {
                        continue;
                    }
                    if let Some(p) = s.world.positions.get(other) {
                        self.machine_button(
                            c,
                            Rect::new(x, yy, inner, 44),
                            &format!("Entregar en estación ({}, {}) →", p.x, p.y),
                            Action::DepotTarget(p.x, p.y),
                            0,
                            true,
                            13,
                        );
                        yy += 52;
                    }
                }
                c.clip = Some(body_clip);
            } else {
                let text = if recv {
                    "Lista para recibir. Conecta cintas al frente para sacar los materiales.".into()
                } else if let Some(p) = d.target_depot.and_then(|id| s.world.positions.get(id)) {
                    format!("Destino: ({}, {}) · Camión automático activo", p.x, p.y)
                } else {
                    "Elige Enviar carga y un destino.".into()
                };
                c.wrap(&text, x, yy + 14, inner, 13, 20, false, 0xffe6ebf2);
            }
        }
        let ty = y(layout.tools);
        let feed_width = 282.min(inner);
        self.machine_button(
            c,
            Rect::new(x, ty, feed_width, 44),
            "Depositar materiales compatibles",
            Action::Command(37),
            0,
            true,
            13,
        );
        let pause_width = if paused { 170 } else { 152 };
        self.machine_button(
            c,
            Rect::new(
                if inner < 444 { x } else { x + feed_width + 10 },
                ty + if inner < 444 { 54 } else { 0 },
                pause_width.min(inner),
                44,
            ),
            if paused {
                "Reanudar máquina"
            } else {
                "Pausar máquina"
            },
            Action::Command(36),
            if paused { 4 } else { 0 },
            true,
            13,
        );
        let dy = y(layout.direction);
        c.line(x, dy, x + inner, dy, 0xff2a3a46);
        c.text("Dirección de salida", x, dy + 38, 12, false, 0xffa9bdcd);
        let mut bx = x + inner - 340;
        let widths = [77, 70, 88, 87];
        let dir_y = dy + if inner < 470 { 42 } else { 16 };
        if inner < 470 {
            bx = x;
        }
        for (i, label) in ["→ Este", "↓ Sur", "← Oeste", "↑ Norte"].iter().enumerate() {
            self.machine_button(
                c,
                Rect::new(bx, dir_y, widths[i], 38),
                label,
                Action::Direction(i as u8),
                if selected_dir(s) == i as u8 { 1 } else { 0 },
                true,
                13,
            );
            bx += widths[i] + 6;
        }
        let ay = y(layout.actions);
        c.line(x, ay, x + inner, ay, 0xff2b3c49);
        self.machine_button(
            c,
            Rect::new(x + inner - 271, ay + 15, 155, 37),
            "Construir otra [Q]",
            Action::Command(3),
            0,
            true,
            12,
        );
        self.machine_button(
            c,
            Rect::new(x + inner - 108, ay + 15, 108, 37),
            "Desmontar",
            Action::Command(2),
            2,
            true,
            12,
        );
        self.machine_button(
            c,
            Rect::new(x + inner - 35, r.y + layout.padding as i32 + 9, 35, 35),
            "X",
            Action::Close,
            0,
            true,
            14,
        );
        self.max_scroll = (layout.height.round() as i32 - r.h).max(0);
        c.clip = None;
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    use crate::{Dir, HudConfig, RecipeId, World};
    fn session() -> Session {
        Session::new(World::new(), HudConfig::from_preset("immersive"), 1100, 820)
    }
    fn paint(ui: &mut DesktopUi, s: &Session, w: usize, h: usize) {
        ui.draw(s, &mut vec![0; w * h], w, h);
    }
    fn box_for(ui: &DesktopUi, a: Action) -> Rect {
        ui.hits
            .iter()
            .find(|h| h.action == a)
            .expect("control absent")
            .rect
    }
    #[test]
    fn assembler_diagnostic_layout_retains_control_sizes_and_scrolls() {
        let mut s = session();
        s.world.require_power = true;
        s.world
            .spawn_assembler(21, 8, Dir::East, RecipeId::TelemetryModule);
        s.selected_cell = Some((21, 8));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s, 1100, 820);
        let l = ui.machine_layout(&s, 900);
        // Diagnostic copy grows with actual missing prerequisites. Keep control
        // dimensions and scroll reachability, not alpha.10's obsolete y offsets.
        assert!(l.height > 774.);
        ui.scroll = ui.max_scroll;
        paint(&mut ui, &s, 1100, 820);
        let pause = box_for(&ui, Action::Command(37));
        assert_eq!((pause.w, pause.h), (282, 44));
        assert!(pause.y >= 150 && pause.y + pause.h <= 780);
        let close = box_for(&ui, Action::Close);
        assert_eq!((close.w, close.h), (35, 35));
        assert!(
            !ui.hits
                .iter()
                .find(|h| h.action == Action::Command(28))
                .unwrap()
                .enabled
        );
        // Marking the tech unlocked changes eligibility without starting any research implicitly.
        s.world.research.unlock(TechId::AssemblerMk2);
        paint(&mut ui, &s, 1100, 820);
        assert!(
            ui.hits
                .iter()
                .find(|h| h.action == Action::Command(28))
                .unwrap()
                .enabled
        );
    }
    #[test]
    fn css_station_collect_precedes_routes_and_uses_live_contents() {
        let mut s = session();
        let id = s.world.spawn_depot(32, 16, Dir::East);
        s.world
            .depots
            .get_mut(id)
            .unwrap()
            .storage
            .add(ItemType::Plate, 12);
        s.selected_cell = Some((32, 16));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s, 1100, 820);
        let l = ui.machine_layout(&s, 900);
        assert!((l.height - 721.921875).abs() < 0.01);
        assert_eq!(
            box_for(&ui, Action::Command(21)),
            Rect::new(125, 365, 850, 30)
        );
        assert_eq!(
            box_for(&ui, Action::DepotChoose),
            Rect::new(125, 456, 133, 44)
        );
        ui.dispatch(&mut s, Action::Command(21));
        paint(&mut ui, &s, 1100, 820);
        assert_eq!(s.world.backpack.get(ItemType::Plate), 12);
        assert!(!ui.hits.iter().any(|h| h.action == Action::Command(21)));
        assert!(ui.machine_layout(&s, 900).height < l.height);
    }
    #[test]
    fn modal_hitboxes_exclude_underlying_hud_and_narrow_window_scrolls() {
        let mut s = session();
        s.world.require_power = true;
        let id = s
            .world
            .spawn_assembler(21, 8, Dir::East, RecipeId::TelemetryModule);
        s.selected_cell = Some((21, 8));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s, 1100, 820);
        for a in [
            Action::System,
            Action::Inventory,
            Action::Radar,
            Action::Tool(1),
        ] {
            assert!(!ui.hits.iter().any(|h| h.action == a));
        }
        s.world.assemblers.get_mut(id).unwrap().in_a = 2;
        s.world.assemblers.get_mut(id).unwrap().out_count = 1;
        paint(&mut ui, &s, 700, 620);
        assert!(ui.max_scroll > 0);
        assert!(ui.machine_layout(&s, 680).height > 620.0);
    }
    #[test]
    fn monospace_reference_has_half_pixel_sizes_and_fixed_digit_advances() {
        for size in [9.5, 12., 14., 23.] {
            let a = Canvas::mono_measure("1111", size, true);
            let b = Canvas::mono_measure("8888", size, true);
            assert_eq!(a, b);
            assert!(a > size * 2.);
        }
        assert!(Canvas::mono_glyph('⚡', 12., false).is_some());
    }
    #[test]
    fn route_list_scroll_is_clipped_and_does_not_move_machine_footer() {
        let mut s = session();
        s.world.spawn_depot(0, 0, Dir::East);
        for i in 1..9 {
            s.world.spawn_depot(i * 8, 0, Dir::East);
        }
        s.selected_cell = Some((0, 0));
        let mut ui = DesktopUi::default();
        paint(&mut ui, &s, 1100, 820);
        ui.dispatch(&mut s, Action::DepotChoose);
        paint(&mut ui, &s, 1100, 820);
        assert!(ui.depot_max_scroll > 0);
        let region = ui.depot_viewport.unwrap();
        let tools = box_for(&ui, Action::Command(37));
        for hit in &ui.hits {
            if matches!(hit.action, Action::DepotTarget(_, _)) {
                assert_eq!(intersection(hit.rect, region), hit.rect);
            }
        }
        let mut input = FrameInput {
            mouse_pos: Some(((region.x + 10) as f32, (region.y + 10) as f32)),
            scroll_y: -20.,
            ..FrameInput::default()
        };
        let scroll = ui.scroll;
        ui.input(&mut s, &mut input, Keys::default());
        paint(&mut ui, &s, 1100, 820);
        assert!(ui.depot_scroll > 0);
        assert_eq!(ui.scroll, scroll);
        assert_eq!(box_for(&ui, Action::Command(37)), tools);
        assert!(ui
            .hits
            .iter()
            .any(|h| h.action == Action::DepotTarget(64, 0)));
    }
}
