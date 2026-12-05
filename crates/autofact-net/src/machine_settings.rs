//! Bounded value-only settings for an atomic machine paste (no core dependency).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MachineSettings {
    Inserter {
        filter: u8,
        enabled: bool,
        direction: u8,
    },
    Splitter {
        filter: u8,
        enabled: bool,
        direction: u8,
    },
    Smelter {
        mode: u8,
        enabled: bool,
        direction: u8,
    },
    Assembler {
        recipe: u8,
        enabled: bool,
        direction: u8,
    },
}
impl MachineSettings {
    pub fn to_wire(self) -> Result<[u8; 4], String> {
        let (kind, value, enabled, direction) = match self {
            Self::Inserter {
                filter,
                enabled,
                direction,
            } => (3, filter, enabled, direction),
            Self::Splitter {
                filter,
                enabled,
                direction,
            } => (4, filter, enabled, direction),
            Self::Smelter {
                mode,
                enabled,
                direction,
            } => (6, mode, enabled, direction),
            Self::Assembler {
                recipe,
                enabled,
                direction,
            } => (7, recipe, enabled, direction),
        };
        Self::from_wire([kind, value, enabled as u8, direction])?;
        Ok([kind, value, enabled as u8, direction])
    }
    pub fn from_wire([kind, value, enabled, direction]: [u8; 4]) -> Result<Self, String> {
        if enabled > 1 || direction > 3 {
            return Err("Encendido inválido".into());
        }
        let enabled = enabled == 1;
        Ok(match kind {
            3 if value <= 9 => Self::Inserter {
                filter: value,
                enabled,
                direction,
            },
            4 if value <= 9 => Self::Splitter {
                filter: value,
                enabled,
                direction,
            },
            6 if value <= 2 => Self::Smelter {
                mode: value,
                enabled,
                direction,
            },
            7 if value <= 2 => Self::Assembler {
                recipe: value,
                enabled,
                direction,
            },
            _ => return Err("Configuración de máquina inválida".into()),
        })
    }
}
