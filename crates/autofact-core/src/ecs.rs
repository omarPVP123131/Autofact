//! Nuestro propio ECS generacional sin dependencias externas.
//!
//! - `EntityId`: identificador `(index, generation)` inmune al problema ABA.
//! - `EntityAllocator`: recicla slots en $O(1)$ y previene *double-free*.
//! - `ComponentStore<T>`: vector disperso indexado por `id.index()` que valida
//!   `id.generation()` en cada acceso para impedir lecturas/escrituras obsoletas.

/// Identificador único de entidad con contador generacional.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId {
    index: u32,
    generation: u32,
}

impl EntityId {
    #[inline]
    pub const fn new(index: u32, generation: u32) -> Self {
        EntityId { index, generation }
    }

    #[inline]
    pub const fn index(self) -> usize {
        self.index as usize
    }

    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }
}

#[derive(Clone, Copy, Debug)]
struct SlotMeta {
    generation: u32,
    alive: bool,
}

/// Asigna, valida y recicla identificadores de entidad en $O(1)$.
pub struct EntityAllocator {
    slots: Vec<SlotMeta>,
    free: Vec<u32>,
    pub alive: usize,
}

impl Default for EntityAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityAllocator {
    pub fn new() -> Self {
        EntityAllocator {
            slots: Vec::new(),
            free: Vec::new(),
            alive: 0,
        }
    }

    pub fn alloc(&mut self) -> EntityId {
        if let Some(idx) = self.free.pop() {
            let slot = &mut self.slots[idx as usize];
            debug_assert!(!slot.alive, "slot en lista free no puede estar vivo");
            slot.alive = true;
            self.alive += 1;
            EntityId {
                index: idx,
                generation: slot.generation,
            }
        } else {
            let idx = self.slots.len() as u32;
            self.slots.push(SlotMeta {
                generation: 0,
                alive: true,
            });
            self.alive += 1;
            EntityId {
                index: idx,
                generation: 0,
            }
        }
    }

    /// Libera una entidad viva. Devuelve `false` si ya estaba muerta o si su
    /// generación es obsoleta (protección total contra *double-free*).
    pub fn free(&mut self, id: EntityId) -> bool {
        let Some(slot) = self.slots.get_mut(id.index as usize) else {
            return false;
        };
        if !slot.alive || slot.generation != id.generation {
            return false;
        }
        slot.alive = false;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(id.index);
        self.alive -= 1;
        true
    }

    /// Comprueba en tiempo constante $O(1)$ si `id` sigue viva.
    #[inline]
    pub fn is_alive(&self, id: EntityId) -> bool {
        self.slots
            .get(id.index as usize)
            .map(|s| s.alive && s.generation == id.generation)
            .unwrap_or(false)
    }
}

/// Almacén de un componente: un slot por índice de entidad validado por generación.
pub struct ComponentStore<T> {
    slots: Vec<Option<(u32, T)>>,
}

impl<T> Default for ComponentStore<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ComponentStore<T> {
    pub fn new() -> Self {
        ComponentStore { slots: Vec::new() }
    }

    pub fn insert(&mut self, id: EntityId, value: T) {
        let i = id.index();
        if i >= self.slots.len() {
            self.slots.resize_with(i + 1, || None);
        }
        self.slots[i] = Some((id.generation, value));
    }

    #[inline]
    pub fn get(&self, id: EntityId) -> Option<&T> {
        self.slots
            .get(id.index())
            .and_then(|s| s.as_ref())
            .and_then(|(g, v)| (*g == id.generation).then_some(v))
    }

    #[inline]
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut T> {
        self.slots
            .get_mut(id.index())
            .and_then(|s| s.as_mut())
            .and_then(|(g, v)| (*g == id.generation).then_some(v))
    }

    pub fn remove(&mut self, id: EntityId) -> Option<T> {
        let slot = self.slots.get_mut(id.index())?;
        if slot
            .as_ref()
            .map(|(g, _)| *g == id.generation)
            .unwrap_or(false)
        {
            slot.take().map(|(_, v)| v)
        } else {
            None
        }
    }

    /// Itera `(EntityId, &T)` de todas las entidades que poseen este componente.
    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.slots.iter().enumerate().filter_map(|(i, s)| {
            s.as_ref().map(|(g, v)| {
                (
                    EntityId {
                        index: i as u32,
                        generation: *g,
                    },
                    v,
                )
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generational_ecs_prevents_double_free_and_aba() {
        let mut alloc = EntityAllocator::new();
        let mut store = ComponentStore::<u32>::new();

        let e1 = alloc.alloc();
        assert_eq!(alloc.alive, 1);
        assert!(alloc.is_alive(e1));
        store.insert(e1, 42);
        assert_eq!(store.get(e1), Some(&42));

        // Al liberar la entidad, limpiamos su componente (como hace World::despawn)
        // y verificamos que un segundo `free` sea rechazado sin corromper `alive`.
        assert_eq!(store.remove(e1), Some(42));
        assert!(alloc.free(e1));
        assert_eq!(alloc.alive, 0);
        assert!(!alloc.is_alive(e1));
        assert!(!alloc.free(e1));
        assert_eq!(alloc.alive, 0);

        // El nuevo alloc recicla el índice 0 pero con generación 1
        let e2 = alloc.alloc();
        assert_eq!(e2.index(), e1.index());
        assert_ne!(e2.generation(), e1.generation());
        assert!(alloc.is_alive(e2));
        assert!(!alloc.is_alive(e1));

        // Incluso tras escribir en e2, el handle viejo `e1` jamás puede leer, mutar ni borrar `e2` (ABA)
        assert_eq!(store.get(e1), None);
        store.insert(e2, 99);
        assert_eq!(store.get(e2), Some(&99));
        assert_eq!(store.get(e1), None);
        assert_eq!(store.get_mut(e1), None);
        assert_eq!(store.remove(e1), None);
        assert_eq!(store.get(e2), Some(&99));
    }
}
