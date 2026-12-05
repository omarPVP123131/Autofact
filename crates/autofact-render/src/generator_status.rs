//! Read-only thermal-source status. A generator is a power node, not a consumer.
//! Never use entity_power_status here: generators are absent from that consumer map.
use autofact_core::{CoalGenerator, EntityId, PowerNetwork, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GeneratorState {
    Paused,
    Tripped,
    NoFuel,
    Burning,
    WaitingDemand,
    FuelReady,
    NetworkUnknown,
}
impl GeneratorState {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Paused => "Pausada por ti",
            Self::Tripped => "Disyuntor saltado",
            Self::NoFuel => "Sin combustible",
            Self::Burning => "Combustión activa",
            Self::WaitingDemand => "En espera de demanda",
            Self::FuelReady => "Combustible disponible",
            Self::NetworkUnknown => "Red sin evaluar",
        }
    }
    pub(crate) fn hint(self) -> &'static str {
        match self {
            Self::Paused => "Pulsa Reanudar máquina; revisa después el combustible y el disyuntor.",
            Self::Tripped => "Reduce demanda o añade generación y combustible; después usa Rearmar la red eléctrica.",
            Self::NoFuel => "Lleva Carbón O Xeno-Madera y pulsa Depositar materiales compatibles; también puedes alimentar con un brazo.",
            Self::Burning => "Hay una brasa activa; revisa las reservas antes de que termine. No equivale a potencia entregada medida.",
            Self::WaitingDemand => "No necesita quemar otro bloque ahora. Si esperabas producción, revisa postes, consumidores y sus insumos.",
            Self::FuelReady => "Puede encender el próximo bloque cuando avance la simulación y lo requiera la red.",
            Self::NetworkUnknown => "Aún no hay información de esta red; no se afirma generación ni conexión a consumidores.",
        }
    }
    pub(crate) fn is_alarm(self) -> bool {
        matches!(self, Self::Tripped | Self::NoFuel)
    }
}

pub(crate) struct GeneratorStatus<'a> {
    pub(crate) generator: &'a CoalGenerator,
    pub(crate) network: Option<&'a PowerNetwork>,
    pub(crate) state: GeneratorState,
}

pub(crate) fn inspect(w: &World, id: EntityId) -> Option<GeneratorStatus<'_>> {
    let generator = w.coal_generators.get(id)?;
    // Read the source's own network, never the global/main network or nearby EV-07.
    let network = w
        .power
        .node_network
        .get(&id)
        .and_then(|&i| w.power.networks.get(i));
    let state = if w.disabled_entities.contains(&id) {
        GeneratorState::Paused
    } else if network.is_some_and(|n| n.tripped) {
        GeneratorState::Tripped
    } else if !generator.has_fuel() {
        GeneratorState::NoFuel
    } else if generator.burn_timer > 0.0001 {
        GeneratorState::Burning
    } else if let Some(n) = network {
        if w.require_power && n.demand_mw <= 0.001 {
            GeneratorState::WaitingDemand
        } else {
            GeneratorState::FuelReady
        }
    } else {
        GeneratorState::NetworkUnknown
    };
    Some(GeneratorStatus {
        generator,
        network,
        state,
    })
}

impl GeneratorStatus<'_> {
    pub(crate) fn details(&self, w: &World) -> Vec<String> {
        use autofact_core::{ItemType, COAL_GEN_MAX_COAL, COAL_GEN_MAX_WOOD, COAL_GEN_OUTPUT_MW};
        let g = self.generator;
        let mut lines = vec![self.state.hint().into(), format!(
            "Reservas: Carbón {}/{} O Xeno-Madera {}/{}; alternativas, no se requieren ambos. Mochila: {} Carbón / {} Xeno-Madera.",
            g.coal, COAL_GEN_MAX_COAL, g.wood, COAL_GEN_MAX_WOOD,
            w.backpack.get(ItemType::Coal), w.backpack.get(ItemType::Wood)
        ), format!("Brasa restante: {:.1} s del bloque actual (no incluye reservas). Capacidad nominal: {:.1} MW, no potencia entregada medida.",g.burn_timer.max(0.0), COAL_GEN_OUTPUT_MW)];
        // Keep simultaneous prerequisites visible even when pause/fuse takes priority.
        if !g.has_fuel() && self.state != GeneratorState::NoFuel {
            lines.push(GeneratorState::NoFuel.hint().into());
        }
        if let Some(n) = self.network {
            lines.push(format!("Red de ESTE generador ({}, {}): demanda {:.1} MW / capacidad disponible {:.1} MW; pico {:.1} MW; {} poste(s), {} generador(es).", n.anchor_key.0,n.anchor_key.1,n.demand_mw,n.capacity_mw,n.peak_mw,n.pole_count,n.generator_count));
            if n.tripped && self.state != GeneratorState::Tripped {
                lines.push(GeneratorState::Tripped.hint().into());
            }
        }
        if !w.require_power {
            lines
                .push("Energía no exigida: puede encender combustible incluso sin demanda.".into());
        }
        lines.push("La pausa global detiene la combustión y la generación. Una brasa ya encendida se consume aunque deje de haber demanda.".into());
        lines
    }
}

#[cfg(test)]
mod tests;
