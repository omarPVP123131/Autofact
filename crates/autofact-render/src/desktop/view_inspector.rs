//! Desktop UI responsibility: inspector.
use super::*;

impl DesktopUi {
    pub(super) fn machine(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        let Some(ui) = s.compute_machine_ui() else {
            return;
        };
        let Some(id) = s.selected_entity_id() else {
            return;
        };
        let w = &s.world;
        let x = r.x + 24;
        let inner = r.w - 48;
        let name = if w.miners.get(id).is_some() {
            "Extractor de mineral"
        } else if w.smelters.get(id).is_some() {
            "Horno"
        } else if w.assemblers.get(id).is_some() {
            "Ensambladora"
        } else if w.belts.get(id).is_some() {
            "Cinta transportadora"
        } else if w.splitters.get(id).is_some() {
            "Divisor de cintas"
        } else if w.silos.get(id).is_some() {
            "Almacén"
        } else if w.undergrounds.get(id).is_some() {
            "Cinta subterránea"
        } else if w.inserters.get(id).is_some() {
            "Brazo de carga"
        } else if w.power_poles.get(id).is_some() {
            "Poste eléctrico"
        } else if w.coal_generators.get(id).is_some() {
            "Generador térmico"
        } else {
            "Estación de Camiones"
        };
        c.text(name, x, r.y + 47, 23, true, TEXT);
        let pos = s.selected_cell.unwrap();
        c.text(
            &format!("Ubicación ({}, {})", pos.0, pos.1),
            x,
            r.y + 72,
            12,
            false,
            MUTED,
        );
        self.inspector_navigation(s, c, x, r.y + 60, inner);
        c.line(x, r.y + 90, x + inner, r.y + 90, EDGE);
        let top = r.y + 105;
        let bottom = r.y + r.h - 20;
        c.clip = Some(Rect::new(x, top, inner, bottom - top));
        let mut yy = top - self.scroll;
        let paused = s.machine_info(0) == 1;
        c.rect(Rect::new(x, yy, inner, 45), 0xff1c2933, 6);
        let condition = hud_feedback::condition(w, id);
        let status = if let Some(condition) = &condition {
            condition.label
        } else if paused {
            "Pausada por ti"
        } else if w.miners.get(id).is_some() && s.machine_info(1) == 0 {
            "Sin mineral: busca otra veta"
        } else {
            &ui.state_badge
        };
        c.rect(
            Rect::new(x + 12, yy + 19, 8, 8),
            machine_badge_color(&s.world, id, s.paused),
            2,
        );
        c.text(status, x + 28, yy + 23, 14, true, TEXT);
        if let Some(caption) = machine_pause_caption(s.paused) {
            c.text(caption, x + 28, yy + 39, 11, false, 0xff66c5df);
        }
        yy += 72;
        let help = if let Some(flow) = flow_help(s) {
            flow
        } else if let Some(d) = production_explanation(w, id) {
            d
        } else if w.miners.get(id).is_some() {
            format!("Extrae el mineral que hay debajo. Reserva de esta celda: {} minerales. Al agotarse, mueve el extractor a otra veta.",s.machine_info(1))
        } else if w.assemblers.get(id).is_some() {
            let asm = w.assemblers.get(id).unwrap();
            format!(
                "Elige el objeto que quieres producir. Necesita: {}.",
                asm.recipe
                    .def()
                    .inputs
                    .iter()
                    .map(|&(it, n)| format!("{n} {}", ITEM_NAMES[it.index()]))
                    .collect::<Vec<_>>()
                    .join(" y ")
            )
        } else if w.depots.get(id).is_some() {
            "Conecta dos estaciones y alimenta la de origen. El camión transporta la carga sin pasos extra.".into()
        } else {
            "Deposita sus materiales compatibles o usa cintas y brazos. Configura su trabajo con los controles de esta ventana.".into()
        };
        yy = draw_diagnosis_text(c, &help, x, yy, inner) + 20;
        yy = self.configuration_controls(s, c, x, yy, inner);
        let mut content = false;
        for flow in 0..2 {
            let amounts: Vec<_> = (0..9)
                .filter_map(|i| {
                    let n = s.machine_item(i, flow);
                    if n > 0 {
                        Some((i, n))
                    } else {
                        None
                    }
                })
                .collect();
            if amounts.is_empty() {
                continue;
            }
            content = true;
            c.text(
                if flow == 0 {
                    "Materiales dentro"
                } else {
                    "Objetos producidos"
                },
                x,
                yy,
                12,
                true,
                MUTED,
            );
            yy += 12;
            for (i, n) in amounts {
                c.icon(i as usize, x + 5, yy, 32);
                c.text(ITEM_NAMES[i as usize], x + 48, yy + 22, 14, false, TEXT);
                c.text(&n.to_string(), x + inner - 60, yy + 22, 17, true, AMBER);
                yy += 39;
            }
        }
        if !content {
            c.text("No hay materiales almacenados.", x, yy, 13, false, MUTED);
            yy += 24;
        }
        yy += 14;
        match ui.control {
            crate::MachineControlKind::AssemblerRecipe {
                current,
                tier,
                mk2_unlocked,
            } => {
                c.text("QUÉ OBJETO FABRICAR", x, yy, 12, true, MUTED);
                yy += 15;
                for (i, label) in ["Cable", "Engranaje", "Chip"].iter().enumerate() {
                    let a = Rect::new(x + i as i32 * (inner / 3 + 3), yy, inner / 3 - 6, 64);
                    self.button(
                        c,
                        a,
                        label,
                        Action::Command(18 + i as u32),
                        current as usize == i,
                        true,
                    );
                    c.icon([4, 5, 6][i], a.x + 12, a.y + 16, 32);
                }
                yy += 80;
                if tier == 1 {
                    let mk2_unlocked =
                        mk2_unlocked && s.world.research.is_unlocked(TechId::AssemblerMk2);
                    self.button(
                        c,
                        Rect::new(x, yy, inner, 38),
                        if mk2_unlocked {
                            "Mejorar a Mk.2 · 12 Placas de Hierro y 10 de Cobre"
                        } else {
                            "Mejora bloqueada · Investiga Ensambladoras mejoradas"
                        },
                        Action::Command(28),
                        false,
                        mk2_unlocked,
                    );
                    yy += 54;
                }
            }
            crate::MachineControlKind::SmelterMode { current } => {
                c.text("QUÉ METAL PRODUCIR", x, yy, 12, true, MUTED);
                yy += 15;
                for (i, label) in ["Automático", "Placa de Hierro", "Placa de Cobre"]
                    .iter()
                    .enumerate()
                {
                    self.button(
                        c,
                        Rect::new(x + i as i32 * (inner / 3 + 3), yy, inner / 3 - 6, 64),
                        label,
                        Action::Command(15 + i as u32),
                        current as usize == i,
                        true,
                    );
                }
                yy += 82;
            }
            crate::MachineControlKind::ItemFilter { current, .. } => {
                c.text(
                    if w.splitters.get(id).is_some() {
                        "DESVIAR A LA SALIDA IZQUIERDA"
                    } else {
                        "QUÉ MATERIAL RECOGER"
                    },
                    x,
                    yy,
                    12,
                    true,
                    MUTED,
                );
                yy += 15;
                let acts = [4, 5, 6, 10, 11, 12, 13, 14, 30, 34];
                for (i, a) in acts.iter().enumerate() {
                    let rr = Rect::new(
                        x + i as i32 % 5 * (inner / 5 + 2),
                        yy + i as i32 / 5 * 91,
                        inner / 5 - 7,
                        82,
                    );
                    self.button(
                        c,
                        rr,
                        if i == 0 { "Todo" } else { ITEM_NAMES[i - 1] },
                        Action::Command(*a),
                        if i == 0 {
                            current.is_none()
                        } else {
                            current == ItemType::from_index(i - 1)
                        },
                        true,
                    );
                    if i > 0 {
                        c.icon(i - 1, rr.x + 7, rr.y + 7, 26);
                    }
                }
                yy += 195;
            }
            crate::MachineControlKind::UndergroundMode { is_exit } => {
                self.button(
                    c,
                    Rect::new(x, yy, inner / 2 - 5, 48),
                    "Entrada ↓",
                    Action::Command(7),
                    !is_exit,
                    true,
                );
                self.button(
                    c,
                    Rect::new(x + inner / 2 + 5, yy, inner / 2 - 5, 48),
                    "Salida ↑",
                    Action::Command(8),
                    is_exit,
                    true,
                );
                yy += 67;
            }
            _ => {}
        }
        if let Some(d) = w.depots.get(id) {
            let recv = d.role == autofact_core::DepotRole::Receive;
            self.button(
                c,
                Rect::new(x, yy, 155, 43),
                "↑ Enviar carga",
                Action::DepotChoose,
                !recv,
                true,
            );
            self.button(
                c,
                Rect::new(x + 165, yy, 155, 43),
                "↓ Recibir carga",
                Action::DepotReceive,
                recv,
                true,
            );
            yy += 65;
            if self.depot_choosing {
                for (other, _) in w.depots.iter() {
                    if other == id {
                        continue;
                    }
                    if let Some(p) = w.positions.get(other) {
                        self.button(
                            c,
                            Rect::new(x, yy, inner, 40),
                            &format!("Entregar en estación ({}, {}) →", p.x, p.y),
                            Action::DepotTarget(p.x, p.y),
                            false,
                            true,
                        );
                        yy += 48;
                    }
                }
            } else if let Some(target) = d.target_depot.and_then(|id| w.positions.get(id)) {
                c.text(
                    &format!(
                        "Destino: ({}, {}) · Camión automático activo",
                        target.x, target.y
                    ),
                    x,
                    yy,
                    13,
                    false,
                    MUTED,
                );
                yy += 30;
            }
        }
        if w.coal_generators.get(id).is_some() || w.power_poles.get(id).is_some() {
            let net = w.power_network_info_at_cell(pos.0, pos.1);
            let status = net.map_or("Sin red eléctrica".into(), |n| {
                format!(
                    "Red: {:.1} / {:.1} MW{}",
                    n.demand_mw,
                    n.capacity_mw,
                    if n.tripped {
                        " · Disyuntor saltado"
                    } else {
                        ""
                    }
                )
            });
            c.text(&status, x, yy, 14, true, MUTED);
            yy += 15;
            self.button(
                c,
                Rect::new(x, yy, inner, 40),
                "Rearmar la red eléctrica",
                Action::Command(31),
                false,
                true,
            );
            yy += 58;
        }
        // The DOM offers smelter collection only for produced plates, not
        // for ore still in the input buffer (scene extra118 in the reference).
        let collectable = w
            .smelters
            .get(id)
            .map_or(content, |sm| sm.output_plates > 0);
        if collectable {
            self.button(
                c,
                Rect::new(x, yy, inner, 40),
                "Recoger objetos a tu mochila",
                Action::Command(21),
                false,
                true,
            );
            yy += 53;
        }
        let storage = w.silos.get(id).is_some();
        let pole = w.power_poles.get(id).is_some();
        let feed = w.smelters.get(id).is_some()
            || w.assemblers.get(id).is_some()
            || w.depots.get(id).is_some()
            || storage
            || w.coal_generators.get(id).is_some();
        if feed {
            self.button(
                c,
                Rect::new(x, yy, 280, 42),
                "Depositar materiales compatibles",
                Action::Command(37),
                false,
                true,
            );
        }
        if !storage && !pole {
            self.button(
                c,
                Rect::new(x + if feed { 292 } else { 0 }, yy, 190, 42),
                if paused {
                    "Reanudar máquina"
                } else {
                    "Pausar máquina"
                },
                Action::Command(36),
                paused,
                true,
            );
        }
        yy += 63;
        if !storage && !pole {
            c.line(x, yy - 10, x + inner, yy - 10, EDGE);
            c.text("Dirección de salida", x, yy + 23, 12, false, MUTED);
            for (i, label) in ["→ Este", "↓ Sur", "← Oeste", "↑ Norte"].iter().enumerate() {
                self.button(
                    c,
                    Rect::new(x + inner - 410 + i as i32 * 104, yy, 98, 40),
                    label,
                    Action::Direction(i as u8),
                    selected_dir(s) == i as u8,
                    true,
                );
            }
            yy += 60;
        }
        self.button(
            c,
            Rect::new(x + inner - 280, yy, 165, 40),
            "Construir otra [Q]",
            Action::Command(3),
            false,
            true,
        );
        self.button(
            c,
            Rect::new(x + inner - 105, yy, 105, 40),
            "Desmontar",
            Action::Command(2),
            false,
            true,
        );
        yy += 55;
        self.max_scroll = (yy + self.scroll - bottom).max(0);
        c.clip = None;
    }
}
