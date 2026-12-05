//! Targeted research and machine operations. Never uses host UI selection or global fallbacks.
use super::*;
use autofact_core::TechId;
use autofact_net::Command;
pub(crate) const MODULES: u8 = 1;
pub(crate) const UPGRADE: u8 = 2;
pub(crate) const FUEL: u8 = 3;
pub(crate) const FUSE: u8 = 4;
fn pod(x: i32, y: i32) -> bool {
    x == -4 && y == 8
}
pub(crate) fn target(s: &Session) -> Option<(u8, i32, i32)> {
    let (x, y) = s.selected_cell?;
    if (-4..=-1).contains(&x) && (8..=11).contains(&y) {
        return Some((0, -4, 8));
    }
    let id = s.world.entity_at(x, y)?;
    let p = s.world.positions.get(id)?;
    Some((configuration::wire_kind(s.world.kind_of(id)?), p.x, p.y))
}
fn project(s: &Session, kind: u8, x: i32, y: i32) -> Option<u8> {
    let p = if kind == 0 && pod(x, y) {
        s.world.research.active_tech
    } else if kind == 9 {
        s.world.labs.get(s.world.lab_at(x, y)?)?.project
    } else {
        return None;
    };
    Some(p.map_or(255, |t| t as u8))
}
pub(crate) fn research(s: &mut Session, tech: u8) {
    let Some((kind, x, y)) = target(s) else {
        s.set_status("Selecciona EV-07 o un laboratorio");
        return;
    };
    let Some(expected) = project(s, kind, x, y) else {
        return;
    };
    inventory::enqueue(
        s,
        Command::Research {
            kind,
            x,
            y,
            expected,
            tech,
        },
    );
}
pub(crate) fn machine(s: &mut Session, operation: u8) {
    let Some((kind, x, y)) = target(s) else {
        s.set_status("Selecciona una máquina o EV-07; no se usa un destino global implícito");
        return;
    };
    inventory::enqueue(
        s,
        Command::Machine {
            operation,
            kind,
            x,
            y,
        },
    );
}
pub(crate) fn cycle(s: &mut Session) -> bool {
    let Some((kind, x, y)) = target(s) else {
        return false;
    };
    let Some(current) = project(s, kind, x, y) else {
        return false;
    };
    if let Some(next) = TechId::ALL
        .into_iter()
        .filter(|&t| s.world.research.can_research(t))
        .find(|t| current == 255 || (*t as u8) > current)
        .or_else(|| s.world.research.next_available_tech())
    {
        research(s, next as u8);
    }
    true
}
pub(super) fn apply(s: &mut Session, c: Command) -> bool {
    match c {
        Command::Research {
            kind,
            x,
            y,
            expected,
            tech,
        } => {
            if project(s, kind, x, y) != Some(expected) || tech == expected {
                return false;
            }
            let next = if tech == 255 {
                None
            } else {
                let Some(t) = TechId::from_index(tech as usize) else {
                    return false;
                };
                if !s.world.research.can_research(t) {
                    return false;
                }
                Some(t)
            };
            if kind == 0 && pod(x, y) {
                if let Some(t) = next {
                    s.world.research.select_tech(t)
                } else {
                    s.world.research.active_tech = None;
                    s.world.pod_lab.timer = 0.;
                    true
                }
            } else if kind == 9 {
                s.world
                    .lab_at(x, y)
                    .is_some_and(|id| s.world.set_lab_project(id, next))
            } else {
                false
            }
        }
        Command::Machine {
            operation,
            kind,
            x,
            y,
        } => {
            if kind == 0 {
                if !pod(x, y) {
                    return false;
                }
                return match operation {
                    MODULES => s.world.deposit_backpack_to_pod() > 0,
                    FUSE => s.world.reset_power_fuse_at(x, y),
                    _ => false,
                };
            }
            let Some(id) = s.world.entity_at(x, y) else {
                return false;
            };
            if s.world.kind_of(id).map(configuration::wire_kind) != Some(kind) {
                return false;
            }
            match operation {
                MODULES if kind == 9 => s.world.deposit_backpack_to_lab(id) > 0,
                UPGRADE if kind == 7 => {
                    if s.world.assemblers.get(id).is_none_or(|a| a.tier != 1) {
                        return false;
                    }
                    s.world.upgrade_assembler_mk2(id, s.build_mode).is_ok()
                }
                FUEL if kind == 11 => s.world.deposit_backpack_to_generator(id) > 0,
                FUSE => {
                    s.world.refresh_power();
                    if s.world.power_network_at_cell(x, y).is_none() {
                        return false;
                    }
                    s.world.reset_power_fuse_at(x, y)
                }
                _ => false,
            }
        }
        _ => false,
    }
}
