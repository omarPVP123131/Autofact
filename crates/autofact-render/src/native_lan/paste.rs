//! Atomic, bounded paste. Coordinates resolve on the host; local EntityIds never cross LAN.
use crate::{ItemType, Session};
use autofact_core::{MachineConfiguration as C, RecipeId, SmelterMode};
use autofact_net::{Command, MachineSettings as M};
pub(crate) fn encode(c: C) -> M {
    match c {
        C::Inserter {
            filter,
            enabled,
            direction,
        } => M::Inserter {
            filter: filter.map_or(0, |i| i.index() as u8 + 1),
            enabled,
            direction: direction as u8,
        },
        C::Splitter {
            filter,
            enabled,
            direction,
        } => M::Splitter {
            filter: filter.map_or(0, |i| i.index() as u8 + 1),
            enabled,
            direction: direction as u8,
        },
        C::Smelter {
            mode,
            enabled,
            direction,
        } => M::Smelter {
            mode: mode as u8,
            enabled,
            direction: direction as u8,
        },
        C::Assembler {
            recipe,
            enabled,
            direction,
        } => M::Assembler {
            recipe: recipe as u8,
            enabled,
            direction: direction as u8,
        },
    }
}
fn decode(m: M) -> Option<C> {
    m.to_wire().ok()?;
    let filter = |v: u8| {
        if v == 0 {
            Some(None)
        } else {
            ItemType::from_index((v - 1) as usize).map(Some)
        }
    };
    Some(match m {
        M::Inserter {
            filter: v,
            enabled,
            direction,
        } => C::Inserter {
            filter: filter(v)?,
            enabled,
            direction: [
                crate::Dir::North,
                crate::Dir::East,
                crate::Dir::South,
                crate::Dir::West,
            ][direction as usize],
        },
        M::Splitter {
            filter: v,
            enabled,
            direction,
        } => C::Splitter {
            filter: filter(v)?,
            enabled,
            direction: [
                crate::Dir::North,
                crate::Dir::East,
                crate::Dir::South,
                crate::Dir::West,
            ][direction as usize],
        },
        M::Smelter {
            mode,
            enabled,
            direction,
        } => C::Smelter {
            mode: *SmelterMode::ALL.get(mode as usize)?,
            enabled,
            direction: [
                crate::Dir::North,
                crate::Dir::East,
                crate::Dir::South,
                crate::Dir::West,
            ][direction as usize],
        },
        M::Assembler {
            recipe,
            enabled,
            direction,
        } => C::Assembler {
            recipe: *RecipeId::ALL.get(recipe as usize)?,
            enabled,
            direction: [
                crate::Dir::North,
                crate::Dir::East,
                crate::Dir::South,
                crate::Dir::West,
            ][direction as usize],
        },
    })
}
pub(crate) fn queue(s: &mut Session, x: i32, y: i32, expected: C, value: C) -> bool {
    if s.remote_engineer.is_none() || s.lan_commands.len() >= 8 {
        s.set_status("LAN: espera sincronización o espacio en la cola");
        return false;
    }
    if expected.kind() != value.kind() {
        s.set_status("Solo se pega entre máquinas del mismo tipo");
        return false;
    }
    s.lan_commands.push(Command::Paste {
        x,
        y,
        expected: encode(expected),
        value: encode(value),
    });
    s.set_status("Configuración enviada al anfitrión; esperando confirmación");
    true
}
pub(super) fn apply(s: &mut Session, c: Command) -> bool {
    let Command::Paste {
        x,
        y,
        expected,
        value,
    } = c
    else {
        return false;
    };
    let (Some(expected), Some(value)) = (decode(expected), decode(value)) else {
        return false;
    };
    let Some(id) = s.world.entity_at(x, y) else {
        return false;
    };
    s.world
        .apply_machine_configuration(id, expected, value)
        .is_ok()
}
#[cfg(test)]
#[path = "paste_tests.rs"]
mod tests;
