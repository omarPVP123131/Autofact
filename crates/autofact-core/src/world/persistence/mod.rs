//! Save facade: stable public API, v11 encoder, transactional reader and explicit legacy defaults.
use super::*;
use std::fs;
mod fields;
mod fixups;
mod migration;
mod reader;
mod replica;
pub use replica::{ReplicaEdits, ReplicaEncoder, ReplicaLayout};
mod records;
mod writer;
use fields::*;

struct LoadState {
    world: World,
    has_planet_tag: bool,
    links: Vec<(EntityId, i32, i32)>,
    truck_lines: Vec<(usize, Vec<String>)>,
}

impl World {
    pub fn save_to_string(&self) -> String {
        writer::encode(self)
    }

    pub fn load_from_str(&mut self, data: &str) -> Result<(), String> {
        let next = reader::decode(data)?;
        *self = next;
        Ok(())
    }

    pub fn save(&self, path: &str) -> Result<(), String> {
        fs::write(path, self.save_to_string()).map_err(|e| format!("no se pudo guardar: {:?}", e))
    }

    pub fn load(&mut self, path: &str) -> Result<(), String> {
        let data = fs::read_to_string(path).map_err(|e| format!("no se pudo leer: {:?}", e))?;
        self.load_from_str(&data)
    }
}

#[cfg(test)]
mod tests;
