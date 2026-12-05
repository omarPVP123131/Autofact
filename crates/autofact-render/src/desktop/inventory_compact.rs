use super::*;
// Responsive inventory for the logical 800x600 work area. Materials stay fixed;
// recipes/catalogue/queue share a clipped scroll lane, so no control is off-screen.
impl DesktopUi {
    pub(super) fn compact_bag(&mut self, s: &Session, c: &mut Canvas, r: Rect) {
        c.text(
            "Inventario y creación [I]",
            r.x + 16,
            r.y + 32,
            19,
            true,
            TEXT,
        );
        c.text(
            "Rueda sobre el panel: más recetas, edificios y tareas",
            r.x + 16,
            r.y + 55,
            11,
            false,
            MUTED,
        );
        let left = 236;
        let lx = r.x + 16;
        let top = r.y + 78;
        c.text("MATERIALES DISPONIBLES", lx, top + 12, 12, true, AMBER);
        for (i, item) in ItemType::ALL.iter().enumerate() {
            let y = top + 24 + i as i32 * 29;
            c.icon(i, lx, y, 22);
            c.text(ITEM_NAMES[i], lx + 30, y + 16, 11, true, TEXT);
            c.text(
                &s.world.available_for_build(*item).to_string(),
                lx + 180,
                y + 16,
                12,
                true,
                GREEN,
            );
        }
        self.button(
            c,
            Rect::new(lx, top + 298, left - 16, 40),
            "Recoger kit inicial",
            Action::Command(33),
            false,
            ItemType::ALL
                .iter()
                .any(|it| s.world.pod_cargo.get(*it) > 0),
        );
        self.button(
            c,
            Rect::new(lx, top + 346, left - 16, 40),
            "Recoger cerca [G]",
            Action::Command(22),
            false,
            true,
        );
        let rx = lx + left;
        let rw = r.w - left - 32;
        self.button(
            c,
            Rect::new(rx, top, rw / 2 - 4, 36),
            "Crear objetos",
            Action::Tab(false),
            !self.catalog,
            true,
        );
        self.button(
            c,
            Rect::new(rx + rw / 2 + 4, top, rw / 2 - 4, 36),
            "Construir",
            Action::Tab(true),
            self.catalog,
            true,
        );
        let mut list_top = top + 46;
        if self.catalog {
            for (i, label) in ["Todos", "Logística", "Máquinas", "Energía"]
                .iter()
                .enumerate()
            {
                self.button(
                    c,
                    Rect::new(rx + i as i32 * (rw / 4), list_top, rw / 4 - 4, 30),
                    label,
                    Action::Category(i as u8),
                    self.category == i as u8,
                    true,
                );
            }
            list_top += 40;
        }
        let bottom = r.y + r.h - 26;
        c.clip = Some(Rect::new(rx, list_top, rw, bottom - list_top));
        let mut y = list_top - self.scroll;
        if self.catalog {
            for b in ui_assets::BUILDINGS.iter() {
                if self.category != 0 && b.4 != ["", "log", "prod", "pwr"][self.category as usize] {
                    continue;
                }
                self.button(
                    c,
                    Rect::new(rx, y, rw, 104),
                    &format!("{}\n{}\n{}\nElegir y colocar →", b.1, b.2, b.3),
                    Action::Tool(b.0),
                    false,
                    true,
                );
                y += 114;
            }
        } else {
            for i in 0..6 {
                let recipe = HandRecipeId::from_index(i).unwrap();
                let def = recipe.def();
                let count = s.world.max_smart_craftable(recipe);
                let info = if count > 0 {
                    "Crear · pasos previos automáticos".into()
                } else {
                    format!("Falta: {}", craft_missing(s, recipe))
                };
                self.button(
                    c,
                    Rect::new(rx, y, rw, 78),
                    &format!("{}\n{}", def.name_es, info),
                    Action::Craft(i as u8),
                    false,
                    count > 0,
                );
                y += 88;
            }
            c.text("COLA DE CREACIÓN", rx + 10, y + 20, 12, true, AMBER);
            y += 32;
            if s.world.hand_craft.queue.is_empty() {
                c.text("Sin tareas", rx + 10, y + 20, 12, false, MUTED);
                y += 32;
            }
            for (i, j) in s.world.hand_craft.queue.iter().enumerate() {
                self.button(
                    c,
                    Rect::new(rx, y, rw, 42),
                    &format!(
                        "{} ×{} · Cancelar",
                        ITEM_NAMES[j.recipe.def().output.0.index()],
                        j.count
                    ),
                    Action::Cancel(i),
                    false,
                    true,
                );
                y += 50;
            }
        }
        self.max_scroll = (y + self.scroll - bottom).max(0);
        self.scroll = self.scroll.clamp(0, self.max_scroll);
        c.clip = None;
        c.text(
            "Rueda para desplazar · Esc: cerrar",
            rx,
            bottom + 17,
            10,
            false,
            MUTED,
        );
    }
}
