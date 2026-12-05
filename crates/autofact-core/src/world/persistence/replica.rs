//! Connection-local canonical serialization cache and transactional component edits.
//! Not a new save schema: the exact v11 writer/reader remain the source of truth.
use super::*;

macro_rules! machines {
    ($($variant:ident, $store:ident, $ty:ty);+ $(;)?) => {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Machine { $($variant($ty)),+ }
        impl Machine {
            fn read(w: &World, id: EntityId) -> Option<Self> {
                $(if let Some(v) = w.$store.get(id) { return Some(Self::$variant(*v)); })+
                None
            }
            fn install(self, w: &mut World, id: EntityId) {
                match self { $(Self::$variant(v) => { w.$store.insert(id, v); }),+ }
            }
        }
    }
}
machines! {
    Miner, miners, Miner;
    Belt, belts, Belt;
    Underground, undergrounds, UndergroundBelt;
    Inserter, inserters, Inserter;
    Smelter, smelters, Smelter;
    Assembler, assemblers, Assembler;
    Splitter, splitters, Splitter;
    Silo, silos, Silo;
    Lab, labs, Lab;
    Pole, power_poles, PowerPole;
    Generator, coal_generators, CoalGenerator;
    Depot, depots, Depot;
}
impl Machine {
    fn same_record(self, other: Self) -> bool {
        // IEEE numeric equality merges +0/-0, but the canonical writer does not.
        // NaN already compares unequal and is never eligible for cache reuse.
        self == other && self.negative_zero_fields() == other.negative_zero_fields()
    }
    fn negative_zero_fields(self) -> u8 {
        let values = match self {
            Self::Miner(v) => [v.timer, v.interval],
            Self::Belt(v) => [v.progress, 0.],
            Self::Underground(v) => [v.progress, 0.],
            Self::Inserter(v) => [v.swing, v.speed],
            Self::Smelter(v) => [v.timer, v.craft_time],
            Self::Assembler(v) => [v.timer, 0.],
            Self::Lab(v) => [v.timer, v.research_time],
            Self::Generator(v) => [v.burn_timer, v.burn_max],
            _ => [0., 0.],
        };
        values.iter().enumerate().fold(0, |mask, (i, v)| {
            mask | (u8::from(v.to_bits() == 0x8000_0000) << i)
        })
    }
}
const MAX_CACHED_SLOTS: usize = 65_536;
struct Cached {
    id: EntityId,
    position: Position,
    machine: Machine,
    text: String,
}
/// Scan component values but format only changed entity records. Global/terrain
/// records and the contiguous canonical text are still assembled each publication.
/// Cache identity is generational and connection-local, never a persistent net ID.
#[derive(Default)]
pub struct ReplicaEncoder {
    cache: Vec<Option<Cached>>,
    pub formatted: usize,
    pub reused: usize,
}
impl ReplicaEncoder {
    pub fn encode(&mut self, w: &World) -> String {
        let mut s = writer::prefix(w);

        self.formatted = 0;
        self.reused = 0;
        for (position, id) in w.spatial_entries() {
            let Some(machine) = Machine::read(w, id) else {
                continue;
            };
            // Historical allocator holes must not grow this cache without bound.
            if id.index() >= MAX_CACHED_SLOTS {
                self.formatted += 1;
                writer::entity(w, position, id, &mut s);
                continue;
            }
            // Depot text depends on another entity's position, not only its fields.
            let reusable = !matches!(machine, Machine::Depot(_));
            if self.cache.len() <= id.index() {
                self.cache.resize_with(id.index() + 1, || None);
            }
            let slot = &mut self.cache[id.index()];
            let unchanged = slot.as_ref().is_some_and(|c| {
                reusable && c.id == id && c.position == position && c.machine.same_record(machine)
            });
            if unchanged {
                self.reused += 1;
            } else {
                self.formatted += 1;
                let c = slot.get_or_insert_with(|| Cached {
                    id,
                    position,
                    machine,
                    text: String::new(),
                });
                c.id = id;
                c.position = position;
                c.machine = machine;
                c.text.clear();
                writer::entity(w, position, id, &mut c.text);
            }
            s.push_str(&slot.as_ref().unwrap().text);
        }
        // Generation guards prevent ABA; discard deleted entries, including after
        // replacing a host world. Memory is capped even for sparse historical allocator indices.
        for slot in &mut self.cache {
            if slot.as_ref().is_some_and(|c| !w.entities.is_alive(c.id)) {
                *slot = None;
            }
        }
        writer::suffix(w, &mut s);
        s
    }
}

/// Prepared and parsed on the replica worker. Fields are private: arbitrary edits
/// cannot bypass the canonical parser. Applying never ticks, spawns or writes disk.
/// Caller must install in baseline/tick order; network baseline hashes guard this.
pub struct ReplicaEdits {
    edits: Vec<(Position, Machine)>,
    bound: Option<Vec<EntityId>>,
}
/// Rebuilt only on a full parse; never accepts host allocator IDs.
pub struct ReplicaLayout(BTreeMap<Position, EntityId>);
impl ReplicaLayout {
    pub fn new(w: &World) -> Self {
        Self(w.spatial_entries().collect())
    }
}
fn key(line: &str) -> Option<(&str, i32, i32)> {
    let mut fields = line.split_whitespace();
    let tag = fields.next()?;
    if !matches!(
        tag,
        "MINER"
            | "BELT"
            | "UNDERGROUND"
            | "INSERTER"
            | "SMELTER2"
            | "ASSEMBLER"
            | "SPLITTER"
            | "SILO2"
            | "LAB"
    ) {
        return None;
    }
    Some((
        tag,
        fields.next()?.parse().ok()?,
        fields.next()?.parse().ok()?,
    ))
}
impl ReplicaEdits {
    /// Conservative fast path: unchanged topology/global records only. Structural,
    /// power, terrain, inventory, research and truck changes use the full reader.
    /// Every changed machine is still parsed by the canonical validated reader.
    pub fn between(old: &str, new: &str) -> Result<Option<Self>, String> {
        let mut a = old.lines();
        let mut b = new.lines();
        let mut changed = String::from("# Autofact save v11\nPLANET 0000000000000001 0\n");
        let mut count = 0;
        loop {
            match (a.next(), b.next()) {
                (None, None) => break,
                (Some(x), Some(y)) if x == y => {}
                (Some(x), Some(y)) => {
                    let Some(k) = key(x) else { return Ok(None) };
                    if key(y) != Some(k) {
                        return Ok(None);
                    }
                    if k.0 == "ASSEMBLER"
                        && x.split_whitespace().nth(3) != y.split_whitespace().nth(3)
                    {
                        return Ok(None); // Tier/footprint changes must rebuild topology.
                    }
                    changed.push_str(y);
                    changed.push('\n');
                    count += 1;
                }
                _ => return Ok(None),
            }
        }
        if count == 0 {
            return Ok(Some(Self {
                edits: Vec::new(),
                bound: None,
            }));
        }
        let parsed = reader::decode_components(&changed)?;
        let edits: Vec<_> = parsed
            .spatial_entries()
            .map(|(p, id)| {
                (
                    p,
                    Machine::read(&parsed, id).expect("canonical machine record"),
                )
            })
            .collect();
        if edits.len() != count {
            return Err("Réplica contiene anclas duplicadas".into());
        }
        Ok(Some(Self { edits, bound: None }))
    }
    /// Resolve stable replica IDs on the worker, not via tree lookups on the frame.
    pub fn bind(mut self, layout: &ReplicaLayout) -> Result<Self, String> {
        self.bound = Some(
            self.edits
                .iter()
                .map(|(p, _)| {
                    layout
                        .0
                        .get(p)
                        .copied()
                        .ok_or_else(|| "Ancla de réplica ausente".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?,
        );
        Ok(self)
    }
    pub fn len(&self) -> usize {
        self.edits.len()
    }
    pub fn is_empty(&self) -> bool {
        self.edits.is_empty()
    }
    pub fn apply(mut self, w: &mut World) -> Result<usize, String> {
        let mut ids = Vec::with_capacity(self.edits.len());
        // Validate the whole batch before changing a single component.
        for (index, (p, next)) in self.edits.iter_mut().enumerate() {
            let id = if let Some(ids) = &self.bound {
                ids[index]
            } else {
                *w.anchors
                    .get(&(p.x, p.y))
                    .ok_or("Ancla de réplica ausente")?
            };
            if w.positions.get(id) != Some(p) {
                return Err("Identidad de réplica divergente".into());
            }
            let current = Machine::read(w, id).ok_or("Componente de réplica ausente")?;
            if std::mem::discriminant(next) != std::mem::discriminant(&current) {
                return Err("Topología de réplica divergente".into());
            }
            if let (Machine::Assembler(n), Machine::Assembler(c)) = (&next, current) {
                if n.tier != c.tier {
                    return Err("Huella de réplica divergente".into());
                }
            }
            // LAB_PROJECT is a separate unchanged canonical record.
            if let (Machine::Lab(n), Machine::Lab(c)) = (next, current) {
                n.project = c.project;
            }
            ids.push(id);
        }
        let count = ids.len();
        for ((_, machine), id) in self.edits.into_iter().zip(ids) {
            machine.install(w, id);
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests;
