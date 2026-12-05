//! Session: research responsibility.
use super::*;

impl Session {
    /// Alterna el Panel del Árbol Tecnológico (`[T]`): abre `EV-07` si estaba cerrado o lo cierra si ya estaba abierto.
    pub fn toggle_tech_tree_ui(&mut self) {
        let is_research_open = match self.selected_cell {
            Some((sx, sy)) if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) => true,
            Some((sx, sy)) => self.world.lab_at(sx, sy).is_some(),
            None => false,
        };
        if is_research_open {
            self.clear_selection();
            self.emit_sfx(5);
        } else {
            self.selected_cell = Some((-3, 9));
            self.emit_sfx(6);
            self.set_status(
                "Árbol Tecnológico EV-07 abierto [T] · Elige nodo o alimenta Módulos Mk.1",
            );
        }
    }

    /// Selecciona una tecnología objetivo del Árbol Tecnológico (`EV-07` / `Lab 2×2`).
    pub fn set_research_tech(&mut self, tech: TechId) {
        if self.world.research.is_unlocked(tech) {
            self.emit_sfx(6);
            self.set_status(format!("✓ {} ya está desbloqueada", tech.def().name_es));
            return;
        }
        let selected_lab = self
            .selected_entity_id()
            .filter(|&id| self.world.labs.get(id).is_some());
        let ok = if let Some(id) = selected_lab {
            self.world.set_lab_project(id, Some(tech))
        } else {
            self.world.research.select_tech(tech)
        };
        if ok {
            self.emit_sfx(6);
            let p = self.world.research.progress[tech.index()];
            self.set_status(format!(
                "Investigando: {} ({}/{} Módulos Mk.1)",
                tech.def().name_es,
                p,
                tech.def().module_cost
            ));
        } else if let Some(pre) = tech.def().prereq {
            self.emit_sfx(7);
            self.set_status(format!(
                "Bloqueada: investiga primero '{}'",
                pre.def().name_es
            ));
        }
    }

    /// Transfiere `Módulos de Telemetría Mk.1` desde la Mochila hacia `EV-07` o el `Laboratorio` seleccionado.
    pub fn deposit_selected_research_modules(&mut self) {
        let moved = match self.selected_cell {
            Some((sx, sy)) if (-4..=-1).contains(&sx) && (8..=11).contains(&sy) => {
                self.world.deposit_backpack_to_pod()
            }
            Some((sx, sy)) => {
                if let Some(lid) = self.world.lab_at(sx, sy) {
                    self.world.deposit_backpack_to_lab(lid)
                } else {
                    self.world.deposit_backpack_to_pod()
                }
            }
            None => self.world.deposit_backpack_to_pod(),
        };
        if moved > 0 {
            self.emit_sfx(3);
            self.set_status(format!(
                "+{} Módulo(s) Mk.1 cargados en cámara de análisis (restan {} en Mochila)",
                moved,
                self.world.backpack.get(ItemType::Circuit)
            ));
        } else if self.world.backpack.get(ItemType::Circuit) == 0 {
            self.emit_sfx(7);
            self.set_status(
                "No llevas Módulos Mk.1 en la Mochila (recoge con [G] de un Silo o conecta una cinta)",
            );
        } else {
            self.emit_sfx(7);
            self.set_status("La cámara de análisis ya está llena (8/8 Módulos)");
        }
    }

    /// Amplía la Ensambladora seleccionada de `Mk.1 (2×2)` a `Mk.2 (3×3 · 1.5× velocidad)`.
    pub fn upgrade_selected_assembler_mk2(&mut self) {
        let Some((sx, sy)) = self.selected_cell else {
            return;
        };
        let Some(id) = self.world.assembler_at(sx, sy) else {
            return;
        };
        let anchor = self
            .world
            .positions
            .get(id)
            .copied()
            .unwrap_or(Position { x: sx, y: sy });
        match self.world.upgrade_assembler_mk2(id, self.build_mode) {
            Ok(()) => {
                self.emit_build_fx(anchor.x, anchor.y, Footprint::THREE, false);
                self.emit_sfx(8);
                self.set_status(
                    "★ Ensambladora ampliada a Mk.2 (3x3 · 1.5x velocidad · 3 puertos)!",
                );
            }
            Err(e) => {
                self.emit_sfx(7);
                self.set_status(self.format_place_error(e));
            }
        }
    }

    /// Línea sintética de estado tecnológico para el HUD superior.
    pub fn research_hud_line(&self) -> String {
        if let Some(t) = self.world.research.active_tech {
            let p = self.world.research.progress[t.index()];
            let c = t.def().module_cost;
            format!(
                "{} {}/{} ({}/4 ✓)",
                t.def().short_es,
                p,
                c,
                self.world.research.unlocked_count()
            )
        } else if self.world.research.all_unlocked() {
            "Fase 2 Completa ✓ (Baliza EV-07 Activa)".to_string()
        } else {
            format!("{} / 4 completadas", self.world.research.unlocked_count())
        }
    }

    /// Línea sintética de estado eléctrico para el HUD superior.
    pub fn power_hud_line(&self) -> (String, bool) {
        if !self.world.require_power {
            return ("Modo Libre (Energia ∞)".to_string(), false);
        }
        if let Some(net) = self.world.power.main_network() {
            if net.tripped {
                (
                    format!(
                        "FUSIBLE SALTADO! {:.1}/{:.1} MW — Rearmar [E]",
                        net.demand_mw, net.capacity_mw
                    ),
                    true,
                )
            } else {
                let pct = if net.capacity_mw > 0.01 {
                    ((net.demand_mw / net.capacity_mw) * 100.0)
                        .round()
                        .clamp(0.0, 999.0) as u32
                } else {
                    0
                };
                (
                    format!(
                        "{:.1} / {:.1} MW ({}% · pico {:.1} MW)",
                        net.demand_mw, net.capacity_mw, pct, net.peak_mw
                    ),
                    false,
                )
            }
        } else {
            ("0.0 / 15.0 MW (Reactor EV-07)".to_string(), false)
        }
    }

    /// Rearma el disyuntor eléctrico de la máquina/poste seleccionado, bajo cursor o global (`[E]` o botón HUD).
    pub fn reset_power_fuse_action(&mut self) {
        let mut reset_ok = false;
        if let Some((sx, sy)) = self.selected_cell {
            reset_ok = self.world.reset_power_fuse_at(sx, sy);
        }
        if !reset_ok {
            if let Some((hx, hy)) = self.hover_cell {
                reset_ok = self.world.reset_power_fuse_at(hx, hy);
            }
        }
        if !reset_ok {
            reset_ok = self.world.reset_all_power_fuses();
        }
        self.prev_any_tripped = self.world.power.any_tripped();
        if reset_ok {
            self.emit_sfx(10);
            self.set_status(
                "⚡ Disyuntor rearmado [E] · Comprobando carga activa frente a capacidad MW...",
            );
        } else {
            self.emit_sfx(6);
            self.set_status("Red eléctrica estable — ningún disyuntor está saltado");
        }
    }
}
