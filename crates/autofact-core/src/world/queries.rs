//! World: queries responsibility.
use super::*;

impl World {
    // ---- Consultas espaciales deterministas O(log N) ----

    #[inline]
    pub fn entity_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.spatial.get(&(x, y)).copied()
    }

    #[inline]
    pub fn is_occupied(&self, x: i32, y: i32) -> bool {
        self.spatial.contains_key(&(x, y))
    }

    #[inline]
    pub fn miner_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.miners.get(id).is_some())
    }

    #[inline]
    pub fn belt_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.belts.get(id).is_some())
    }

    #[inline]
    pub fn underground_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.undergrounds.get(id).is_some())
    }

    #[inline]
    pub fn inserter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.inserters.get(id).is_some())
    }

    /// Busca la Salida Subterránea (`is_exit == true`) más cercana en dirección `dir` dentro de `1..=UNDERGROUND_MAX_SPAN`.
    /// Si aparece otra Entrada de la misma dirección antes de una Salida, el túnel no cruza por encima de ella.
    pub fn find_underground_exit(&self, pos: Position, dir: Dir) -> Option<(EntityId, i32)> {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let tx = pos.x + dx * dist;
            let ty = pos.y + dy * dist;
            if let Some(uid) = self.underground_at(tx, ty) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if ug.is_exit {
                            return Some((uid, dist));
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
        None
    }

    /// Busca la Entrada Subterránea (`is_exit == false`) emparejada aguas arriba de una Salida en `pos`.
    pub fn find_underground_entrance(&self, pos: Position, dir: Dir) -> Option<(EntityId, i32)> {
        let (dx, dy) = dir.delta();
        for dist in 1..=UNDERGROUND_MAX_SPAN {
            let sx = pos.x - dx * dist;
            let sy = pos.y - dy * dist;
            if let Some(uid) = self.underground_at(sx, sy) {
                if let Some(ug) = self.undergrounds.get(uid) {
                    if ug.dir == dir {
                        if !ug.is_exit {
                            return Some((uid, dist));
                        } else {
                            return None;
                        }
                    }
                }
            }
        }
        None
    }

    #[inline]
    pub fn smelter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.smelters.get(id).is_some())
    }

    #[inline]
    pub fn assembler_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.assemblers.get(id).is_some())
    }

    #[inline]
    pub fn splitter_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.splitters.get(id).is_some())
    }

    #[inline]
    pub fn silo_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.silos.get(id).is_some())
    }

    #[inline]
    pub fn lab_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.labs.get(id).is_some())
    }

    #[inline]
    pub fn power_pole_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.power_poles.get(id).is_some())
    }

    #[inline]
    pub fn coal_generator_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.entity_at(x, y)
            .filter(|&id| self.coal_generators.get(id).is_some())
    }
}
