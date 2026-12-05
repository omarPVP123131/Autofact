//! Shared read-only signal for world lamps and hover text; ready is not proof of production.
use autofact_core::{EntityId, World};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Signal {
    pub label: &'static str,
    pub color: u32,
    pub globally_paused: bool,
}
pub(crate) fn inspect(w: &World, id: EntityId, paused: bool) -> Option<Signal> {
    let c = crate::hud_feedback::condition(w, id)?;
    let state = crate::factory_motion::machine_state(w, id);
    let (r, g, b, _) = crate::factory_motion::status_light(state, paused, 0.5);
    let color = 0xff000000
        | ((r * 255.).round() as u32) << 16
        | ((g * 255.).round() as u32) << 8
        | (b * 255.).round() as u32;
    let label = if state == crate::factory_motion::MachineState::Disabled {
        "Pausada por ti"
    } else if paused && state == crate::factory_motion::MachineState::Ready {
        "Pausa global"
    } else {
        c.label
    };
    Some(Signal {
        label,
        color,
        globally_paused: paused,
    })
}
#[cfg(test)]
#[path = "machine_signal_tests.rs"]
mod tests;
