//! Value-only machine settings. No inventories, timers, tiers or entity references.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineConfiguration {
    Inserter {
        filter: Option<ItemType>,
        enabled: bool,
        direction: Dir,
    },
    Splitter {
        filter: Option<ItemType>,
        enabled: bool,
        direction: Dir,
    },
    Smelter {
        mode: SmelterMode,
        enabled: bool,
        direction: Dir,
    },
    Assembler {
        recipe: RecipeId,
        enabled: bool,
        direction: Dir,
    },
}
impl MachineConfiguration {
    pub const fn kind(self) -> BuildKind {
        match self {
            Self::Inserter { .. } => BuildKind::Inserter,
            Self::Splitter { .. } => BuildKind::Splitter,
            Self::Smelter { .. } => BuildKind::Smelter,
            Self::Assembler { .. } => BuildKind::Assembler,
        }
    }
    pub const fn direction(self) -> Dir {
        match self {
            Self::Inserter { direction, .. }
            | Self::Splitter { direction, .. }
            | Self::Smelter { direction, .. }
            | Self::Assembler { direction, .. } => direction,
        }
    }
    pub const fn enabled(self) -> bool {
        match self {
            Self::Inserter { enabled, .. }
            | Self::Splitter { enabled, .. }
            | Self::Smelter { enabled, .. }
            | Self::Assembler { enabled, .. } => enabled,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigurationError {
    Missing,
    Unsupported,
    Incompatible,
    Stale,
    Busy,
    Tier,
}
impl ConfigurationError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Missing => "La máquina ya no existe",
            Self::Unsupported => "Esta máquina no tiene configuración copiable",
            Self::Incompatible => "Solo se pega entre máquinas del mismo tipo",
            Self::Stale => "La configuración cambió; revisa el destino y vuelve a pegar",
            Self::Busy => "Vacía la máquina y termina el lote antes de cambiar receta o modo",
            Self::Tier => "El nivel de la máquina no admite esa receta",
        }
    }
}
impl World {
    pub fn machine_configuration(
        &self,
        id: EntityId,
    ) -> Result<MachineConfiguration, ConfigurationError> {
        if !self.entities.is_alive(id) {
            return Err(ConfigurationError::Missing);
        }
        let enabled = !self.disabled_entities.contains(&id);
        Ok(if let Some(m) = self.inserters.get(id) {
            MachineConfiguration::Inserter {
                filter: m.filter,
                enabled,
                direction: m.dir,
            }
        } else if let Some(m) = self.splitters.get(id) {
            MachineConfiguration::Splitter {
                filter: m.filter_left,
                enabled,
                direction: m.dir,
            }
        } else if let Some(m) = self.smelters.get(id) {
            MachineConfiguration::Smelter {
                mode: m.mode,
                enabled,
                direction: m.dir,
            }
        } else if let Some(m) = self.assemblers.get(id) {
            MachineConfiguration::Assembler {
                recipe: m.recipe,
                enabled,
                direction: m.dir,
            }
        } else {
            return Err(ConfigurationError::Unsupported);
        })
    }
    /// Whole-operation preflight. Returns false for a valid no-op. Never returns items
    /// to any backpack or calls inventory-resetting recipe/mode UI setters.
    pub fn validate_machine_configuration(
        &self,
        id: EntityId,
        expected: MachineConfiguration,
        desired: MachineConfiguration,
    ) -> Result<bool, ConfigurationError> {
        let current = self.machine_configuration(id)?;
        if current != expected {
            return Err(ConfigurationError::Stale);
        }
        if desired.kind() != current.kind() {
            return Err(ConfigurationError::Incompatible);
        }
        match desired {
            MachineConfiguration::Assembler { recipe, .. } => {
                let m = self.assemblers.get(id).unwrap();
                if m.tier < recipe.def().min_tier {
                    return Err(ConfigurationError::Tier);
                }
                if m.recipe != recipe
                    && (m.in_a > 0 || m.in_b > 0 || m.in_c > 0 || m.out_count > 0 || m.timer != 0.)
                {
                    return Err(ConfigurationError::Busy);
                }
            }
            MachineConfiguration::Smelter { mode, .. } => {
                let m = self.smelters.get(id).unwrap();
                if m.mode != mode && (m.input_ore > 0 || m.output_plates > 0 || m.timer != 0.) {
                    return Err(ConfigurationError::Busy);
                }
            }
            _ => {}
        }
        if current == desired {
            return Ok(false);
        }
        Ok(true)
    }
    pub fn apply_machine_configuration(
        &mut self,
        id: EntityId,
        expected: MachineConfiguration,
        desired: MachineConfiguration,
    ) -> Result<bool, ConfigurationError> {
        if !self.validate_machine_configuration(id, expected, desired)? {
            return Ok(false);
        }
        match desired {
            MachineConfiguration::Inserter { filter, .. } => {
                let m = self.inserters.get_mut(id).unwrap();
                m.filter = filter;
                m.dir = desired.direction();
            }
            MachineConfiguration::Splitter { filter, .. } => {
                let m = self.splitters.get_mut(id).unwrap();
                m.filter_left = filter;
                m.dir = desired.direction();
            }
            MachineConfiguration::Smelter { mode, .. } => {
                let m = self.smelters.get_mut(id).unwrap();
                m.dir = desired.direction();
                if m.mode != mode {
                    m.mode = mode;
                    m.active_ore = None;
                }
            }
            MachineConfiguration::Assembler { recipe, .. } => {
                let m = self.assemblers.get_mut(id).unwrap();
                m.recipe = recipe;
                m.dir = desired.direction();
            }
        }
        if expected.enabled() != desired.enabled() {
            if desired.enabled() {
                self.disabled_entities.remove(&id);
            } else {
                self.disabled_entities.insert(id);
            }
            self.refresh_power();
        }
        Ok(true)
    }
}

#[cfg(test)]
#[path = "configuration_tests.rs"]
mod tests;
