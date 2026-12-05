//! Desktop UI responsibility: inventory.
use super::*;

impl DesktopUi {
    pub(super) fn bag(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        if r.w < 1000 || r.h < 650 {
            self.compact_bag(s, c, r);
            return;
        }
        c.rect(Rect::new(r.x + 1, r.y + 3, r.w - 2, 60), 0xff191f28, 0);
        c.text(
            "Inventario y creación [I]",
            r.x + 14,
            r.y + 30,
            19,
            true,
            TEXT,
        );
        c.mono(
            "Elige qué crear. Nosotros preparamos los pasos previos.",
            r.x + 14,
            r.y + 51,
            12.0,
            true,
            MUTED,
        );
        let ly = r.y + 64;
        let lw = r.w * 361 / 1000;
        c.rect(Rect::new(r.x + 1, ly, lw - 1, r.h - 65), 0xff0e131a, 0);
        c.rect(
            Rect::new(r.x + lw, ly, r.w - lw - 1, r.h - 65),
            0xff10161d,
            0,
        );
        c.line(r.x + lw, ly, r.x + lw, r.y + r.h, EDGE);
        c.text("Tus materiales", r.x + 12, ly + 22, 12, true, MUTED);
        c.text(
            "En tu mochila",
            r.x + lw - 106,
            ly + 22,
            12,
            true,
            0xff55d7ff,
        );
        let x = r.x + 12;
        let cardw = (lw - 36) / 3;
        let cargo: u32 = ItemType::ALL
            .iter()
            .map(|it| s.world.pod_cargo.get(*it))
            .sum();
        let grid_y = if cargo > 0 {
            let a = Rect::new(x, ly + 33, lw - 24, 76);
            c.rect(a, 0xff594125, 0);
            c.outline(a, AMBER, 0);
            c.wrap(
                &format!("Recoger kit inicial · {cargo} materiales gratis →"),
                a.x + 17,
                a.y + 31,
                a.w - 35,
                14,
                21,
                true,
                0xfff8d99c,
            );
            self.hit(a, Action::Command(33), "Recoger kit inicial", true);
            ly + 131
        } else {
            ly + 44
        };
        for (i, it) in ItemType::ALL.iter().enumerate() {
            let a = Rect::new(
                x + (i as i32 % 3) * (cardw + 6),
                grid_y + (i as i32 / 3) * 121,
                cardw,
                115,
            );
            c.rect(a, 0xff171e27, 0);
            c.outline(a, 0xff405267, 0);
            c.icon(i, a.x + 12, a.y + 18, 42);
            c.mono_right(
                &s.world.available_for_build(*it).to_string(),
                a.x + a.w - 10,
                a.y + 45,
                23.0,
                true,
                0xfff3f6fa,
            );
            c.wrap(
                ITEM_NAMES[i],
                a.x + 11,
                a.y + 75,
                a.w - 20,
                12,
                16,
                true,
                0xffc4d0df,
            );
        }
        let collect = Rect::new(x, grid_y + 365, lw - 24, 27);
        self.button(
            c,
            collect,
            "Recoger objetos cercanos [G]",
            Action::Command(22),
            false,
            true,
        );
        c.wrap("Láser Extractor 3D: Mantén [V] o selecciona [Q] y mantén Clic Izq sobre vetas, árboles alienígenas, peñascos o restos orbitales EV.", x + 8, collect.y + 50, lw - 40, 10, 14, false, MUTED);
        let rx = r.x + lw + 12;
        let rw = r.w - lw - 24;
        self.button(
            c,
            Rect::new(rx, ly + 8, 131, 38),
            "Crear objetos",
            Action::Tab(false),
            !self.catalog,
            true,
        );
        self.button(
            c,
            Rect::new(rx + 135, ly + 8, 100, 38),
            "Construir",
            Action::Tab(true),
            self.catalog,
            true,
        );
        let top = ly + 57;
        let bottom = r.y + r.h - 20;
        c.clip = Some(Rect::new(rx, top, rw, bottom - top));
        if self.catalog {
            for (i, (title, _)) in [
                ("Todos", 0),
                ("Logística", 1),
                ("Máquinas", 2),
                ("Energía y Suelo", 3),
            ]
            .iter()
            .enumerate()
            {
                self.button(
                    c,
                    Rect::new(rx + [0, 78, 180, 287][i], top, [74, 98, 103, 146][i], 38),
                    title,
                    Action::Category(i as u8),
                    self.category == i as u8,
                    true,
                );
            }
            c.text(
                "Pasa el ratón y pulsa [1..0] para asignar",
                rx,
                top + 53,
                10,
                false,
                MUTED,
            );
            let mut n = 0;
            for (i, b) in ui_assets::BUILDINGS.iter().enumerate() {
                if self.category != 0 && b.4 != ["", "log", "prod", "pwr"][self.category as usize] {
                    continue;
                }
                let a = Rect::new(
                    rx + (n % 2) * (rw / 2 + 5),
                    top + 63 + (n / 2) * 135 - self.scroll,
                    rw / 2 - 5,
                    128,
                );
                n += 1;
                c.rect(a, 0xff17212b, 10);
                c.outline(a, EDGE, 10);
                c.icon(9 + i, a.x + 12, a.y + 14, 38);
                c.wrap(b.1, a.x + 60, a.y + 27, a.w - 72, 14, 19, true, TEXT);
                c.wrap(b.2, a.x + 60, a.y + 41, a.w - 72, 12, 17, true, AMBER);
                c.wrap(b.3, a.x + 10, a.y + 70, a.w - 20, 12, 18, true, MUTED);
                c.center(
                    "Elegir y colocar →",
                    Rect::new(a.x, a.y + 103, a.w, 20),
                    12,
                    true,
                    AMBER,
                );
                if a.y >= top + 43 && a.y + a.h <= bottom {
                    self.hit(a, Action::Tool(b.0), b.1, true);
                }
            }
            self.max_scroll = ((n + 1) / 2 * 135 - (bottom - top - 63)).max(0);
        } else {
            let mut yy = top - self.scroll;
            for i in 0..6 {
                let rec = HandRecipeId::from_index(i).unwrap();
                let def = rec.def();
                let count = s.world.max_smart_craftable(rec);
                let a = Rect::new(
                    rx + (i as i32 % 2) * (rw / 2 + 5),
                    yy + (i as i32 / 2) * 110,
                    rw / 2 - 5,
                    100,
                );
                c.rect(a, 0xff17212b, 10);
                c.outline(a, if count > 0 { 0xff3b617e } else { 0xff293d4a }, 10);
                c.icon(def.output.0.index(), a.x + 12, a.y + 26, 43);
                c.wrap(
                    if i == 3 {
                        "Cable ×2"
                    } else {
                        ITEM_NAMES[def.output.0.index()]
                    },
                    a.x + 71,
                    a.y + if count > 0 { 34 } else { 42 },
                    a.w - if count > 0 { 130 } else { 84 },
                    14,
                    19,
                    true,
                    if count > 0 { TEXT } else { 0xff9aa2ac },
                );
                c.mono_wrap(
                    &if count > 0 {
                        "Listo · preparamos lo necesario".into()
                    } else {
                        format!("Te falta: {}", craft_missing(s, rec))
                    },
                    a.x + 71,
                    a.y + if count > 0 { 58 } else { 66 },
                    a.w - if count > 0 { 130 } else { 84 },
                    11.0,
                    16,
                    true,
                    if count > 0 { 0xff75efc7 } else { 0xff7c8a95 },
                );
                if count > 0 {
                    c.text("Crear", a.x + a.w - 49, a.y + 54, 12, true, AMBER);
                }
                if a.y >= top && a.y + a.h <= bottom {
                    self.hit(a, Action::Craft(i as u8), def.name_es, count > 0);
                }
            }
            yy = bottom - 59;
            c.rect(Rect::new(rx, yy, rw, 68), 0xff0a0f14, 0);
            c.outline(Rect::new(rx, yy, rw, 68), EDGE, 0);
            c.text("Preparando tus objetos", rx + 10, yy + 19, 12, true, MUTED);
            if s.world.hand_craft.queue.is_empty() {
                c.text("Sin tareas", rx + rw - 82, yy + 19, 12, true, 0xffffa52a);
                c.text(
                    "Elige un objeto arriba. Los pasos previos se hacen solos.",
                    rx + 10,
                    yy + 53,
                    10,
                    false,
                    MUTED,
                );
            }
            yy += 26;
            for (i, j) in s.world.hand_craft.queue.iter().enumerate() {
                let a = Rect::new(rx, yy + i as i32 * 38, rw, 32);
                self.button(
                    c,
                    a,
                    &format!(
                        "{} ×{}    ·    Cancelar ✕",
                        ITEM_NAMES[j.recipe.def().output.0.index()],
                        j.count
                    ),
                    Action::Cancel(i),
                    false,
                    true,
                );
            }
            self.max_scroll =
                (yy + self.scroll + s.world.hand_craft.queue.len() as i32 * 38 - bottom).max(0);
        }
        c.clip = None;
    }
}
