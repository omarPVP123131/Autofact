//! Ephemeral, read-only startup evidence. No session commands, transport or UI strings.
//! Conservative differences between installed worlds, never completion from stock alone.
use autofact_core::{Dir, ItemType, World};
use std::collections::BTreeMap;
type Cell = (i32, i32);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Ore,
    Plates,
    Transport,
    Manufacture,
}
impl Step {
    pub const ALL: [Self; 4] = [Self::Ore, Self::Plates, Self::Transport, Self::Manufacture];
}
#[derive(Clone, Copy)]
struct Machine {
    inputs: [u8; 3],
    required: [u8; 3],
    operating: bool,
    output: ItemType,
    recipe: u8,
}
#[derive(Clone, Copy)]
struct Belt {
    item: ItemType,
    progress: f32,
    dir: Dir,
}
#[derive(Default)]
struct Sample {
    veins: BTreeMap<Cell, u32>,
    smelters: BTreeMap<Cell, Machine>,
    assemblers: BTreeMap<Cell, Machine>,
    belts: BTreeMap<Cell, Belt>,
    totals: [u64; 9],
}
impl Sample {
    fn read(&mut self, w: &World) {
        self.veins.clear();
        self.smelters.clear();
        self.assemblers.clear();
        self.belts.clear();
        self.totals = [0; 9];
        for it in ItemType::ALL {
            self.totals[it.index()] =
                u64::from(w.backpack.get(it)) + u64::from(w.pod_cargo.get(it));
        }
        for (&cell, &it) in &w.resources {
            if matches!(it, ItemType::Ore | ItemType::CopperOre) {
                self.veins.insert(cell, w.vein_remaining(cell.0, cell.1));
            }
        }
        for (p, id) in w.spatial_entries() {
            let cell = (p.x, p.y);
            if let Some(m) = w.smelters.get(id) {
                let ore =
                    m.active_ore
                        .unwrap_or(if m.current_output_item() == ItemType::CopperPlate {
                            ItemType::CopperOre
                        } else {
                            ItemType::Ore
                        });
                self.totals[ore.index()] += u64::from(m.input_ore);
                self.totals[m.current_output_item().index()] += u64::from(m.output_plates);
                self.smelters.insert(
                    cell,
                    Machine {
                        inputs: [m.input_ore, 0, 0],
                        required: [1, 0, 0],
                        operating: w.entity_can_operate(id),
                        output: m.current_output_item(),
                        recipe: m.mode as u8,
                    },
                );
            }
            if let Some(m) = w.assemblers.get(id) {
                let def = m.recipe.def();
                let inputs = [m.in_a, m.in_b, m.in_c];
                for (i, (it, _)) in def.inputs.iter().enumerate() {
                    self.totals[it.index()] += u64::from(inputs[i]);
                }
                self.totals[def.output.0.index()] += u64::from(m.out_count);
                self.assemblers.insert(
                    cell,
                    Machine {
                        inputs,
                        required: std::array::from_fn(|i| def.inputs.get(i).map_or(0, |(_, n)| *n)),
                        operating: w.entity_can_operate(id),
                        output: def.output.0,
                        recipe: m.recipe as u8,
                    },
                );
            }
            if let Some(b) = w.belts.get(id) {
                if let Some(it) = b.item {
                    self.totals[it.index()] += 1;
                    self.belts.insert(
                        cell,
                        Belt {
                            item: it,
                            progress: b.progress,
                            dir: b.dir,
                        },
                    );
                }
            }
            if let Some(b) = w.undergrounds.get(id) {
                if let Some(it) = b.item {
                    self.totals[it.index()] += 1;
                }
            }
            if let Some(b) = w.inserters.get(id) {
                if let Some(it) = b.held {
                    self.totals[it.index()] += 1;
                }
            }
            if let Some(b) = w.splitters.get(id) {
                if let Some(it) = b.buffer {
                    self.totals[it.index()] += 1;
                }
            }
            if let Some(d) = w.depots.get(id) {
                for it in ItemType::ALL {
                    self.totals[it.index()] += u64::from(d.storage.get(it));
                }
            }
            if let Some(t) = w.trucks.get(id) {
                for it in ItemType::ALL {
                    self.totals[it.index()] += u64::from(t.cargo.get(it));
                }
            }
            if let Some(s) = w.silos.get(id) {
                for it in ItemType::ALL {
                    self.totals[it.index()] += u64::from(s.count_of(it));
                }
            }
        }
    }
}
#[derive(Default)]
pub(crate) struct Tracker {
    pub done: [bool; 4],
    topology: Option<u64>,
    previous: Sample,
    scratch: Sample,
}
impl Tracker {
    pub fn current(&self) -> Option<Step> {
        Step::ALL
            .into_iter()
            .zip(self.done)
            .find_map(|(s, done)| (!done).then_some(s))
    }
    pub fn observe(&mut self, w: &World, paused: bool, revision: u64) {
        if self.current().is_none() {
            return;
        }
        self.scratch.read(w);
        if !paused && self.topology == Some(revision) {
            let old = &self.previous;
            let now = &self.scratch;
            self.done[0] |= old
                .veins
                .iter()
                .any(|(p, before)| w.vein_remaining(p.0, p.1) < *before);
            // Input consumption plus newly created output. Transfers/refunds/starting stock alone
            // cannot satisfy either machine milestone. Aliasing or simultaneous spending may miss it.
            for (index, machines, before) in [
                (1, &now.smelters, &old.smelters),
                (3, &now.assemblers, &old.assemblers),
            ] {
                self.done[index] |= machines.iter().any(|(p, m)| {
                    before.get(p).is_some_and(|a| {
                        a.operating
                            && m.operating
                            && a.recipe == m.recipe
                            && a.output == m.output
                            && a.inputs
                                .iter()
                                .zip(m.inputs)
                                .zip(m.required)
                                .all(|((a, b), n)| n == 0 || a.saturating_sub(b) >= n)
                            && now.totals[m.output.index()] > old.totals[m.output.index()]
                    })
                });
            }
            self.done[2] |= now.belts.iter().any(|(p, b)| {
                old.belts.get(p).is_some_and(|a| {
                    a.item == b.item && a.dir == b.dir && b.progress > a.progress + 0.0001
                })
            });
        }
        self.topology = Some(revision);
        std::mem::swap(&mut self.previous, &mut self.scratch);
    }
}
#[cfg(test)]
#[path = "startup_guide_tests.rs"]
mod tests;
