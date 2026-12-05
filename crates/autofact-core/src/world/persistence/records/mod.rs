//! Dispatch one record family; each handler preserves its historical shapes and validation.
use super::*;
mod inventory;
mod logistics;
mod planet;
mod production;
mod progression;
mod settings;

pub(super) fn parse_line(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
    line: &str,
) -> Result<(), String> {
    let recognized = match fields.first().copied() {
        Some(
            "PLANET" | "GENERATED" | "CLEARED_PROPS" | "EXPLORED" | "SLAB_CHUNK" | "VEIN_STOCK"
            | "VEIN",
        ) => planet::parse_planet(state, fields, line_no)?,
        Some("CONFIG" | "POWER_TRIP") => settings::parse_settings(state, fields, line_no)?,
        Some("BACKPACK" | "POD_CARGO" | "CRAFT_STAGING" | "CRAFT_FLAGS" | "HAND_CRAFT") => {
            inventory::parse_inventory(state, fields, line_no)?
        }
        Some(
            "DEPOT" | "TRUCK" | "BELT" | "UNDERGROUND" | "INSERTER" | "SPLITTER" | "SILO" | "SILO2",
        ) => logistics::parse_logistics(state, fields, line_no)?,
        Some("RESEARCH" | "POD_LAB" | "LAB_PROJECT" | "STANDBY") => {
            progression::parse_progression(state, fields, line_no)?
        }
        Some(
            "MINER" | "SMELTER" | "SMELTER2" | "ASSEMBLER" | "LAB" | "POWER_POLE" | "COAL_GEN",
        ) => production::parse_production(state, fields, line_no)?,
        _ => false,
    };
    if recognized {
        Ok(())
    } else {
        Err(format!(
            "línea {}: instrucción desconocida '{}'",
            line_no, line
        ))
    }
}
