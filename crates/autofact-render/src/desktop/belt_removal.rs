//! Opt-in removal shares gesture ownership/geometry, not legacy per-cell demolition.
use super::construction::{BeltGesture, BeltPlan};
use super::*;
#[derive(Default)]
pub(super) struct RemovalSelection {
    pub revision: u64,
    pub observed: Vec<((i32, i32), u8)>,
}
impl BeltGesture {
    pub(super) fn observe_removal(&mut self, s: &Session) {
        let Ok(cells) = self.intent().cells() else {
            return;
        };
        let Some(r) = self.removal.as_mut() else {
            return;
        };
        r.observed
            .retain(|(p, _)| cells.iter().any(|&(x, y, _)| *p == (x, y)));
        for (x, y, _) in cells {
            if !r.observed.iter().any(|&(p, _)| p == (x, y)) {
                r.observed.push(((x, y), s.world.empty_belt_state(x, y)));
            }
        }
    }
    pub(super) fn removal_expected(&self) -> [u8; 64] {
        let mut expected = [0; 64];
        if let (Some(r), Ok(cells)) = (&self.removal, self.intent().cells()) {
            for (i, (x, y, _)) in cells.into_iter().enumerate() {
                expected[i] = r
                    .observed
                    .iter()
                    .find(|(p, _)| *p == (x, y))
                    .map_or(0, |(_, v)| *v);
            }
        }
        expected
    }
}
pub(super) fn revision(s: &Session) -> u64 {
    if s.lan_client {
        s.lan_topology
    } else {
        s.world.topology_revision()
    }
}
pub(super) fn removal_plan(s: &Session, g: &BeltGesture) -> BeltPlan {
    let cells = g.intent().cells().unwrap_or_default();
    let expected = g.removal_expected();
    let mut blocked = vec![];
    for (i, &(x, y, _)) in cells.iter().enumerate() {
        if expected[i] == 0 || s.world.empty_belt_state(x, y) != expected[i] {
            blocked.push(((x, y), "No es una cinta vacía sin cambios".into()));
        }
    }
    let error = if cells.is_empty() {
        Some("Máximo 64 celdas. No se retira nada.".into())
    } else if g.removal.as_ref().is_none_or(|r| revision(s) != r.revision) {
        Some("Cambió la topología de la fábrica; cancela y selecciona de nuevo.".into())
    } else {
        s.world
            .validate_belt_removal(
                g.intent(),
                s.world.topology_revision(),
                &expected[..cells.len()],
                g.mode,
            )
            .err()
            .map(|e| removal_error(e))
    };
    let cost = if g.mode == crate::BuildMode::Cost {
        format!(
            "Devolución: {} Placa de Hierro · destino según red logística",
            cells.len()
        )
    } else {
        "Sandbox: sin devolución de materiales".into()
    };
    BeltPlan {
        cells,
        blocked,
        cost,
        error,
    }
}
fn removal_error(e: autofact_core::BeltRemovalError) -> String {
    use autofact_core::BeltRemovalError::*;
    match e {
        TooLong => "Máximo 64 celdas. No se retira nada.".into(),
        Changed => "Cambió una cinta o la selección. No se retira nada; selecciona de nuevo.".into(),
        NotBelt { cell:(x,y) } => format!("({x}, {y}): falta una cinta normal vacía. No se retira nada."),
        Loaded { cell:(x,y) } => format!("({x}, {y}): cinta con objetos. No se retira ninguna; vacía el tramo y vuelve a seleccionar."),
        RefundOverflow => "La devolución excedería la capacidad del saldo. No se retira nada.".into(),
    }
}
impl DesktopUi {
    pub(super) fn commit_belt_removal(&mut self, s: &mut Session, g: &BeltGesture) {
        let p = removal_plan(s, g);
        let revision = g.removal.as_ref().unwrap().revision;
        let expected = g.removal_expected();
        let error = p.error.or_else(|| {
            (g.mode != s.build_mode || g.lan_guest != s.lan_client)
                .then(|| "Cambió modo/sesión; selecciona de nuevo.".into())
        });
        if let Some(error) = error {
            self.construction_notice(s, "RETIRADA RECHAZADA", error, false);
            return;
        }
        if s.lan_client {
            let ok = matches!(
                s.submit_belt_action(autofact_core::BeltAction::Remove {
                    route: g.intent(),
                    observed_mode: g.mode,
                    revision,
                    expected
                }),
                crate::session::belt_actions::Submission::Queued
            );
            let detail = if ok {
                format!(
                    "Solicitud de retirar {} cintas enviada; aún no confirma ejecución.",
                    p.cells.len()
                )
            } else {
                s.status.clone()
            };
            self.construction_notice(
                s,
                if ok {
                    "RETIRADA ENVIADA"
                } else {
                    "RETIRADA NO ENVIADA"
                },
                detail,
                ok,
            );
        } else {
            let crate::session::belt_actions::Submission::Finished(result) =
                s.submit_belt_action(autofact_core::BeltAction::Remove {
                    route: g.intent(),
                    observed_mode: g.mode,
                    revision,
                    expected,
                })
            else {
                return;
            };
            match result {
                Ok(applied) => {
                    let n = applied.count;
                    s.emit_sfx(2);
                    self.construction_notice(
                        s,
                        "TRAMO RETIRADO",
                        format!("{n} cintas vacías · {}", p.cost),
                        true,
                    );
                }
                Err(e) => self.construction_notice(
                    s,
                    "RETIRADA RECHAZADA",
                    super::belt_feedback::error_text(e),
                    false,
                ),
            }
        }
    }
    pub(super) fn removal_feedback(
        &mut self,
        s: &Session,
        c: &mut Canvas,
        x: i32,
        y: i32,
        bw: i32,
    ) {
        let r = Rect::new(x, y - 190, bw, 160);
        c.rect(r, 0xf0111923, 4);
        c.outline(r, EDGE, 4);
        self.hit(r, Action::Radar, "Retirada por tramo", false);
        c.text(
            "RETIRAR TRAMO · SOLO CINTAS VACÍAS",
            x + 10,
            r.y + 21,
            12,
            true,
            AMBER,
        );
        if let Some(g) = self.construction.route.as_ref() {
            let p = removal_plan(s, g);
            c.wrap(
                &format!("{} celdas · {}", p.cells.len(), p.cost),
                x + 10,
                r.y + 45,
                bw - 24,
                11,
                14,
                false,
                TEXT,
            );
            c.wrap(p.error.as_deref().unwrap_or(if s.lan_client {"Suelta: solicitar retirada COMPLETA al anfitrión. Sin cambios locales. Shift: invertir codo. Esc/UI: cancelar."} else {"Suelta: retirar TODO. Shift: invertir codo. Esc/UI: cancelar. Si alguna cinta lleva objetos, no se retira ninguna."}),x+10,r.y+92,bw-24,11,15,false,AMBER);
        } else {
            c.wrap("Demolición individual sigue igual. Activa Tramo para seleccionar hasta 64 cintas vacías; ninguna máquina ni cinta cargada se retira por lote.",x+10,r.y+45,bw-180,11,15,false,TEXT);
            self.button(
                c,
                Rect::new(x + bw - 166, r.y + 37, 154, 30),
                if self.construction.removal_mode {
                    "Retirar: ACTIVADO"
                } else {
                    "Retirar: individual"
                },
                Action::BeltRemovalMode,
                self.construction.removal_mode,
                true,
            );
            if self.construction.removal_mode {
                self.button(
                    c,
                    Rect::new(x + bw - 166, r.y + 76, 154, 30),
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
    }
}
