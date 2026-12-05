//! Optional native startup view. Reads application evidence; never executes factory actions.
use super::*;
use crate::startup_guide::{Step, Tracker};
use std::time::{Duration, Instant};
#[derive(Default)]
pub(super) struct Startup {
    pub expanded: bool,
    pub tracker: Tracker,
    guest: Option<bool>,
    last: Option<Instant>,
}
fn title(s: Step) -> &'static str {
    match s {
        Step::Ore => "1 · Extrae mineral",
        Step::Plates => "2 · Funde placas",
        Step::Transport => "3 · Mueve carga por cinta",
        Step::Manufacture => "4 · Fabrica en ensambladora",
    }
}
fn hint(s: Step) -> &'static str {
    match s {
    Step::Ore=>"Busca una veta de hierro o cobre. Usa el láser [Q] o un minero con salida libre. El kit inicial no cuenta.",
    Step::Plates=>"Lleva mineral a una fundición. Dentro de la zona de EV-07 tienes energía; fuera, conecta postes y generación.",
    Step::Transport=>"Conecta una salida y observa un objeto avanzar por una cinta. Colocar cintas vacías no basta.",
    Step::Manufacture=>"Configura una ensambladora y entrega los ingredientes de su receta. Debe consumirlos y crear producto.",
}
}
impl DesktopUi {
    pub(super) fn observe_startup(&mut self, s: &Session) {
        if self.startup.guest != Some(s.lan_client) {
            let expanded = self.startup.expanded;
            self.startup = Startup {
                expanded,
                guest: Some(s.lan_client),
                ..Default::default()
            };
        }
        if self
            .startup
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_millis(100))
        {
            return;
        }
        self.startup.last = Some(Instant::now());
        self.startup.tracker.observe(
            &s.world,
            s.paused || self.lifecycle_open(),
            s.observed_topology(),
        );
    }
    pub(super) fn startup_target(&self, s: &Session) -> Option<(i32, i32)> {
        let step = self.startup.tracker.current()?;
        let distance = |(x, y): (i32, i32)| {
            let dx = x as f32 - s.player_x / crate::CELL as f32;
            let dy = y as f32 - s.player_y / crate::CELL as f32;
            ((dx * dx + dy * dy) * 100.) as u64
        };
        let machine = s
            .world
            .spatial_entries()
            .filter(|(_, id)| match step {
                Step::Ore => s.world.miners.get(*id).is_some(),
                Step::Plates => s.world.smelters.get(*id).is_some(),
                Step::Transport => s.world.belts.get(*id).is_some(),
                Step::Manufacture => s.world.assemblers.get(*id).is_some(),
            })
            .map(|(p, _)| (p.x, p.y))
            .min_by_key(|&p| (distance(p), p));
        if step == Step::Ore {
            s.world
                .resources
                .iter()
                .filter(|(_, it)| matches!(it, ItemType::Ore | ItemType::CopperOre))
                .map(|(&p, _)| p)
                .min_by_key(|&p| (distance(p), p))
                .or(machine)
        } else {
            machine
        }
    }
    pub(super) fn focus_startup(&mut self, s: &mut Session) {
        if let Some((x, y)) = self.startup_target(s) {
            s.pan_to_cell(
                x as f32 + 0.5,
                y as f32 + 0.5,
                self.physical_viewport.0.max(64) as usize,
                self.physical_viewport.1.max(64) as usize,
            );
        }
    }
    pub(super) fn draw_startup(&mut self, s: &Session, c: &mut Canvas, w: i32, h: i32) {
        if self.system || self.modal(s) || w < 480 || h < 400 {
            return;
        }
        let count = self.startup.tracker.done.iter().filter(|&&v| v).count();
        let (x, y) = if w >= 1050 {
            (540, 70)
        } else {
            (
                15,
                if self.navigation.destination.is_some() {
                    175
                } else {
                    111
                },
            )
        };
        self.button(
            c,
            Rect::new(x, y, 230, 28),
            &format!(
                "ARRANQUE {count}/4 · {}",
                if self.startup.expanded {
                    "Ocultar"
                } else {
                    "Ver objetivos"
                }
            ),
            Action::StartupToggle,
            self.startup.expanded,
            true,
        );
        if !self.startup.expanded || h - 100 - (y + 34) < 245 {
            return;
        }
        let r = Rect::new(
            x,
            y + 34,
            if w >= 1050 {
                305.min(w - 251 - x)
            } else {
                305.min(w - 266)
            },
            265.min(h - 100 - (y + 34)),
        );
        c.rect(r, PANEL, 0);
        c.outline(r, EDGE, 0);
        self.hit(r, Action::Radar, "Guía de arranque · solo lectura", false);
        c.text(
            "ACTIVIDAD OBSERVADA · esta sesión",
            r.x + 10,
            r.y + 19,
            10,
            true,
            MUTED,
        );
        for (i, step) in Step::ALL.into_iter().enumerate() {
            c.text(
                &format!(
                    "{} {}",
                    if self.startup.tracker.done[i] {
                        "OK"
                    } else {
                        "--"
                    },
                    title(step)
                ),
                r.x + 10,
                r.y + 41 + i as i32 * 22,
                11,
                true,
                if self.startup.tracker.done[i] {
                    GREEN
                } else {
                    TEXT
                },
            );
        }
        if let Some(step) = self.startup.tracker.current() {
            let detail = if s.paused {
                "La fábrica está en pausa. Reanuda para observar actividad; el stock cargado no completa objetivos."
            } else {
                hint(step)
            };
            c.wrap(detail, r.x + 10, r.y + 133, r.w - 20, 11, 15, false, TEXT);
            self.button(
                c,
                Rect::new(r.x + 10, r.y + r.h - 37, 140, 27),
                "Localizar destino",
                Action::StartupFocus,
                false,
                self.startup_target(s).is_some(),
            );
            c.text(
                "Solo cámara; no mueve al ingeniero",
                r.x + 10,
                r.y + r.h - 44,
                10,
                false,
                MUTED,
            );
        } else {
            c.wrap("¡Cuatro actividades observadas! Sigue ampliando la fábrica e investigando [T]. No es una prueba de conexión entre todas las máquinas.",r.x+10,r.y+137,r.w-20,11,15,false,GREEN);
        }
    }
}
#[cfg(test)]
#[path = "startup_tests.rs"]
mod tests;
