//! Desktop UI responsibility: hud.
use super::*;

impl DesktopUi {
    pub(super) fn hud(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        self.draw_belt_route(s, c);
        self.draw_diagnosis_focus(s, c);
        self.draw_flow_ports(s, c, w, h);
        let compact = w < 1050;
        let stock: u32 = ItemType::ALL
            .into_iter()
            .map(|it| s.world.available_for_build(it))
            .sum();
        self.button(
            c,
            Rect::new(15, 11, 96, 47),
            "☰ SISTEMA",
            Action::System,
            self.system,
            true,
        );
        let bag = Rect::new(119, 16, if compact { 160 } else { 261 }, 37);
        c.rect(bag, 0xef111923, 0);
        c.outline(bag, EDGE, 0);
        c.text("MOCHILA · TALLER [I]", bag.x + 8, 30, 10, true, 0xff8ed9ff);
        c.text(
            &format!("{stock} materiales"),
            bag.x + 8,
            46,
            12,
            true,
            0xff55d7ff,
        );
        if !compact
            && ItemType::ALL
                .iter()
                .any(|it| s.world.pod_cargo.get(*it) > 0)
        {
            c.text("KIT INICIAL GRATIS", bag.x + 137, 30, 10, true, 0xfff8d99c);
        }
        self.hit(bag, Action::Inventory, "Mochila y taller", true);
        let power = Rect::new(if compact { 289 } else { 393 }, 15, 113, 39);
        c.rect(power, 0xef111923, 0);
        c.outline(power, EDGE, 0);
        c.text("RED PRINC.", power.x + 8, 27, 10, true, 0xff75efef);
        let (demand, capacity) = s
            .world
            .power
            .main_network()
            .map_or((0., 15.), |n| (n.demand_mw, n.capacity_mw));
        c.text(
            &format!("{demand:.1} / {capacity:.1} MW"),
            power.x + 8,
            42,
            11,
            true,
            0xffb6f7fb,
        );
        self.hit(power, Action::Command(31), "Red eléctrica", true);
        let tech = Rect::new(if compact { 412 } else { 519 }, 15, 88, 39);
        c.rect(tech, 0xef111923, 0);
        c.outline(tech, EDGE, 0);
        c.text("TECH [T]", tech.x + 7, 27, 10, true, GREEN);
        let labs = s
            .world
            .labs
            .iter()
            .filter(|(_, l)| l.project.is_some())
            .count();
        c.text(
            &format!("{labs} asignados"),
            tech.x + 7,
            42,
            11,
            true,
            0xffb6f7fb,
        );
        self.hit(tech, Action::Command(29), "Investigación", true);
        self.button(
            c,
            Rect::new(if compact { 509 } else { 620 }, 24, 83, 25),
            if s.paused { "PAUSA" } else { "EN MARCHA" },
            Action::Pause,
            false,
            true,
        );
        self.navigation_hud(s, c, w, h);
        self.draw_guide_beacon(s, c, w, h);
        self.draw_startup(s, c, w, h);
        self.draw_action_receipt(s, c, w, h);
        let bw = 795.min(w - 24);
        let x = (w - bw) / 2;
        let y = h - 66;
        c.rect(Rect::new(x, y - 5, bw, 61), 0xf010141c, 0);
        let step = bw / 15;
        self.button(
            c,
            Rect::new(x + 5, y, step - 5, 50),
            "Q\nCursor/Lás",
            Action::Tool(0),
            s.tool == Tool::Inspect,
            true,
        );
        self.button(
            c,
            Rect::new(x + step + 5, y, step - 5, 50),
            "I\nTaller/Cat",
            Action::Inventory,
            self.inventory,
            true,
        );
        for i in 0..10 {
            let t = self.quickbar[i];
            let bx = x + (i as i32 + 2) * step + 10;
            let r = Rect::new(bx, y, step - 5, 50);
            let selected = s.tool == tool(t);
            c.rect(r, if selected { 0xff392b1c } else { 0xeb131c26 }, 0);
            c.outline(r, if selected { AMBER } else { EDGE }, 0);
            if let Some(bi) = ui_assets::BUILDINGS.iter().position(|b| b.0 == t) {
                c.icon(9 + bi, bx + (step - 5) / 2 - 10, y + 13, 20);
            }
            c.text(
                if i == 9 {
                    "0"
                } else {
                    ["1", "2", "3", "4", "5", "6", "7", "8", "9"][i]
                },
                bx + 4,
                y + 11,
                10,
                true,
                MUTED,
            );
            c.center(
                short_tool(t),
                Rect::new(bx, y + 34, step - 5, 15),
                10,
                true,
                TEXT,
            );
            if let Tool::Build(k) = tool(t) {
                let count = if s.build_mode == crate::BuildMode::Sandbox {
                    "Libre".into()
                } else {
                    build_available(s, k).min(999).to_string()
                };
                let tw = Canvas::measure(&count, 10, false) as i32;
                c.text(&count, bx + step - 9 - tw, y + 11, 10, false, GREEN);
            }
            self.hit(r, Action::Tool(t), short_tool(t), true);
        }
        let direction_label = format!("R\n{}", direction_short(s.build_dir));
        for (i, label, action) in [
            (12, direction_label.as_str(), Action::Rotate),
            (13, "ALT\nRed/E/S", Action::Flow),
            (14, "X\nDemoler", Action::Tool(13)),
        ] {
            self.button(
                c,
                Rect::new(x + i * step + 2, y, step - 5, 50),
                label,
                action,
                false,
                true,
            );
        }
        self.construction_feedback(s, c, 15, y, (w - 266).max(400));
        // Keep long diagnostics inside the status lane rather than under other panels.
        c.clip = Some(Rect::new(x, y - 24, bw, 20));
        if let Some((text, color)) = self.machine_signal_caption(s) {
            c.text(&text, x + 3, y - 9, 11, false, color);
        } else {
            c.text(&s.status, x + 3, y - 9, 11, false, MUTED);
        }
        c.clip = None;
        self.button(
            c,
            Rect::new(
                w - if compact { 199 } else { 235 },
                12,
                if compact { 184 } else { 220 },
                36,
            ),
            "Mapa ampliado [F4]",
            Action::Map,
            false,
            true,
        );
        if self.muted_issues != 0 {
            self.button(
                c,
                if compact {
                    Rect::new(15, 215, 170, 29)
                } else {
                    Rect::new(715, 20, 140, 29)
                },
                &format!("Avisos ocultos: {}", self.muted_issues.count_ones()),
                Action::RestoreAlerts,
                false,
                true,
            );
        }
        if self.system {
            let mut y = 60;
            for (name, a) in [
                ("Guardar [F5]", Action::Save),
                ("Cargar [F9]", Action::Load),
                ("Nueva partida [N]", Action::New),
                ("Restaurar demo", Action::Demo),
                ("Costos / Sandbox [M]", Action::Mode),
                ("Gráficos de escritorio", Action::Settings),
                (
                    if self.audio_muted {
                        "Activar sonido"
                    } else {
                        "Silenciar sonido"
                    },
                    Action::AudioMute,
                ),
            ] {
                self.button(c, Rect::new(12, y, 210, 35), name, a, false, true);
                y += 40;
            }
            self.draw_lan_menu(c, y + 40);
            self.draw_belt_history(s, c);
            if self.lifecycle.is_some() {
                self.button(
                    c,
                    Rect::new(12, y, 210, 35),
                    "Salir del juego",
                    Action::Lifecycle(Choice::RequestExit),
                    false,
                    true,
                );
            }
        }
    }
}
