//! Presentation-only belt history and machine prerequisites. Never writes World.
//! Items are shown one fixed tick behind the simulation, not extrapolated into
//! occupied receivers. Entry direction is observed only for an unambiguous
//! belt-to-belt handoff; imported/ambiguous/non-belt entries use the static path.
use crate::draw::infer_belt_shape;
use autofact_core::{Dir, EntityId, ItemType, Position, World};
use std::collections::HashMap;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MachineState {
    Ready,
    Disabled,
    Power,
    Input,
    Output,
    Resource,
    Project,
}
pub(crate) fn machine_state(w: &World, id: EntityId) -> MachineState {
    use MachineState::*;
    if w.disabled_entities.contains(&id) {
        return Disabled;
    }
    if let Some(g) = crate::generator_status::inspect(w, id) {
        use crate::generator_status::GeneratorState;
        return match g.state {
            GeneratorState::Paused => Disabled,
            GeneratorState::Tripped => Power,
            GeneratorState::NoFuel => Input,
            _ => Ready,
        };
    }
    if !w.entity_can_operate(id) {
        return Power;
    }
    if let Some(m) = w.miners.get(id) {
        let Some(p) = w.positions.get(id) else {
            return Resource;
        };
        if w.vein_stock.get(&(p.x, p.y)) == Some(&0)
            || (w.require_veins && w.resource_at(p.x, p.y).is_none())
        {
            return Resource;
        }
        if m.timer >= m.interval {
            return Output;
        }
    }
    if let Some(m) = w.smelters.get(id) {
        if m.output_plates >= autofact_core::systems::SMELTER_MAX_OUTPUT {
            return Output;
        }
        if m.input_ore == 0 {
            return Input;
        }
    }
    if let Some(m) = w.assemblers.get(id) {
        let r = m.recipe.def();
        if m.out_count.saturating_add(r.output.1 as u8)
            > autofact_core::systems::ASSEMBLER_MAX_OUTPUT
        {
            return Output;
        }
        let counts = [m.in_a, m.in_b, m.in_c];
        if r.inputs
            .iter()
            .enumerate()
            .any(|(i, (_, n))| counts.get(i).copied().unwrap_or(0) < *n as u8)
        {
            return Input;
        }
    }
    if let Some(m) = w.labs.get(id) {
        if !m.project.is_some_and(|p| w.research.can_research(p)) {
            return Project;
        }
        if m.modules == 0 {
            return Input;
        }
    }
    Ready
}
pub(crate) fn status_light(
    state: MachineState,
    globally_paused: bool,
    pulse: f32,
) -> (f32, f32, f32, f32) {
    use MachineState::*;
    match state {
        Disabled => (0.48, 0.51, 0.55, 0.22),
        Power => (0.36, 0.57, 1.0, 0.58),
        Output => (1.0, 0.19, 0.10, 0.55 + 0.35 * pulse),
        Input | Resource | Project => (1.0, 0.66, 0.12, 0.62),
        Ready if globally_paused => (0.20, 0.74, 0.88, 0.38),
        Ready => (0.18, 0.96, 0.42, 0.85),
    }
}
#[derive(Clone, Copy)]
struct Sample {
    pos: Position,
    dir: Dir,
    entry: Dir,
    item: Option<ItemType>,
    progress: f32,
    observed: Option<(Option<ItemType>, f32)>,
}
#[derive(Clone, Copy)]
struct MachinePort {
    dir: Dir,
    item: ItemType,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gate {
    pub normal: Dir,
    pub distance: f32,
}
impl Gate {
    fn at(p: Position, edge: Dir, normal: Dir) -> Self {
        let (ex, ey) = edge.delta();
        let (nx, ny) = normal.delta();
        Self {
            normal,
            distance: (p.x as f32 + 0.5 + ex as f32 * 0.5) * nx as f32
                + (p.y as f32 + 0.5 + ey as f32 * 0.5) * ny as f32,
        }
    }
    pub fn instance_code(self) -> f32 {
        64. + self.normal.quarter_turns_from_east() as f32
    }
}
pub(crate) struct CargoVisual {
    pub item: ItemType,
    pub x: f32,
    pub y: f32,
    pub entry: Dir,
    pub progress: f32,
    pub clip: Option<Gate>,
}
fn is_machine_cell(w: &World, x: i32, y: i32) -> bool {
    w.miner_at(x, y).is_some()
        || w.smelter_at(x, y).is_some()
        || w.assembler_at(x, y).is_some()
        || w.silo_at(x, y).is_some()
        || w.lab_at(x, y).is_some()
        || w.coal_generator_at(x, y).is_some()
        || w.depot_at(x, y).is_some()
}
#[derive(Default)]
pub(crate) struct BeltMotion {
    previous: HashMap<EntityId, Sample>,
    entries: HashMap<EntityId, (Dir, Dir)>,
    // Reused coordinate lookup; rebuilt once per fixed tick, never per frame.
    cells: HashMap<(i32, i32), EntityId>,
    machine_ports: HashMap<(i32, i32), Option<MachinePort>>,
    arrivals: HashMap<EntityId, MachinePort>,
}
impl BeltMotion {
    pub fn clear(&mut self) {
        self.previous.clear();
        self.entries.clear();
        self.cells.clear();
        self.machine_ports.clear();
        self.arrivals.clear();
    }
    pub fn before_step(&mut self, w: &World) {
        self.previous.clear();
        self.cells.clear();
        self.machine_ports.clear();
        // Port geometry is independent of inventory: actual arrivals below, not
        // predicted production, are the trigger. Ambiguous feeders never animate.
        for (p, id) in w.spatial_entries() {
            if w.disabled_entities.contains(&id) {
                continue;
            }
            if let Some(m) = w.miners.get(id) {
                let (dx, dy) = m.dir.delta();
                self.add_port(
                    (p.x + dx, p.y + dy),
                    MachinePort {
                        dir: m.dir,
                        item: w.resource_at(p.x, p.y).unwrap_or(m.output),
                    },
                );
            } else if let Some(m) = w.smelters.get(id) {
                for cell in autofact_core::systems::smelter_output_cells(p, m.dir) {
                    self.add_port(
                        cell,
                        MachinePort {
                            dir: m.dir,
                            item: m.current_output_item(),
                        },
                    );
                }
            } else if let Some(m) = w.assemblers.get(id) {
                let mut ports = [(0, 0); 4];
                let n = autofact_core::systems::machine_output_cells(
                    p,
                    m.footprint(),
                    m.dir,
                    &mut ports,
                );
                for &cell in &ports[..n] {
                    self.add_port(
                        cell,
                        MachinePort {
                            dir: m.dir,
                            item: m.recipe.def().output.0,
                        },
                    );
                }
            }
        }
        self.entries.retain(|id, _| w.belts.get(*id).is_some());
        for (p, id) in w.spatial_entries() {
            if let Some(b) = w.belts.get(id) {
                // Empty previous slots cannot be drawn or be a handoff source.
                // Avoid all topology queries for them, but keep the empty sample
                // so a subsequent arrival still has a one-tick delayed appearance.
                let entry = if b.item.is_none() {
                    b.dir.opposite()
                } else {
                    self.entries
                        .get(&id)
                        .filter(|(out, _)| *out == b.dir)
                        .map(|(_, entry)| *entry)
                        .unwrap_or_else(|| infer_belt_shape(w, p, b.dir).1)
                };
                self.previous.insert(
                    id,
                    Sample {
                        pos: p,
                        dir: b.dir,
                        entry,
                        item: b.item,
                        progress: b.progress,
                        observed: None,
                    },
                );
                if b.item.is_some() {
                    self.cells.insert((p.x, p.y), id);
                }
            }
        }
    }
    pub fn after_step(&mut self, w: &World) {
        self.arrivals.clear();
        for (p, id) in w.spatial_entries() {
            let Some(b) = w.belts.get(id) else { continue };
            // Store the authoritative post-tick value alongside the old sample.
            // Rendering may retain the same phase while paused, but an inspector
            // inventory edit must not resurrect cargo from an obsolete history.
            let Some(old) = self.previous.get_mut(&id) else {
                continue;
            };
            old.observed = Some((b.item, b.progress));
            let old = *old;
            if b.item.is_none() {
                self.entries.remove(&id);
                continue;
            }
            let fresh = old.item != b.item || b.progress < old.progress;
            if !fresh {
                continue;
            }
            let mut source = None;
            let mut ambiguous = false;
            for side in [b.dir.opposite(), b.dir.ccw(), b.dir.cw(), b.dir] {
                let (dx, dy) = side.delta();
                let Some(src) = self
                    .cells
                    .get(&(p.x + dx, p.y + dy))
                    .and_then(|i| self.previous.get(i).map(|s| (*i, s)))
                else {
                    continue;
                };
                let (sid, s) = src;
                let (ox, oy) = s.dir.delta();
                if (s.pos.x + ox, s.pos.y + oy) != (p.x, p.y)
                    || s.item != b.item
                    || s.progress + autofact_core::systems::BELT_SPEED * autofact_core::TICK_DT
                        < 0.999
                    || w.disabled_entities.contains(&sid)
                {
                    continue;
                }
                let released = w
                    .belts
                    .get(sid)
                    .is_some_and(|n| n.item != s.item || n.progress < s.progress);
                if released {
                    if source.is_some() {
                        ambiguous = true;
                    }
                    source = Some(side);
                }
            }
            let port = self
                .machine_ports
                .get(&(p.x, p.y))
                .copied()
                .flatten()
                .filter(|port| Some(port.item) == b.item);
            let feeder_count = if port.is_some() && source.is_none() && !ambiguous {
                [Dir::East, Dir::South, Dir::West, Dir::North]
                    .iter()
                    .filter(|&&side| {
                        let (dx, dy) = side.delta();
                        // A belt cannot supply a fresh arrival unless the source
                        // scan above observed it releasing this item. Empty,
                        // blocked or not-yet-ready belts are not ambiguity.
                        let (nx, ny) = (p.x + dx, p.y + dy);
                        let inserter = w
                            .inserter_at(nx, ny)
                            .and_then(|id| w.inserters.get(id))
                            .is_some_and(|i| i.dir == side.opposite());
                        inserter
                            || (w.belt_at(nx, ny).is_none()
                                && crate::draw::feeds_cell_from(w, p.x, p.y, side))
                    })
                    .count()
            } else {
                0
            };
            if source.is_none() && !ambiguous && feeder_count == 1 {
                if let Some(port) = port {
                    self.arrivals.insert(id, port);
                    self.entries.insert(id, (b.dir, port.dir.opposite()));
                    continue;
                }
            }
            self.entries.insert(
                id,
                (
                    b.dir,
                    if ambiguous {
                        infer_belt_shape(w, p, b.dir).1
                    } else {
                        source.unwrap_or_else(|| infer_belt_shape(w, p, b.dir).1)
                    },
                ),
            );
        }
    }
    /// Exact producer facts override topology guesses. Ordinary after_step is
    /// retained for legacy/direct-system callers without a ledger, conservatively.
    pub fn after_step_with_transfers(&mut self, w: &World, events: &[autofact_core::BeltTransfer]) {
        self.after_step(w);
        self.arrivals.clear(); // In this path, no event means no machine emission.
        for event in events {
            let Some(b) = w.belts.get(event.destination) else {
                continue;
            };
            if b.item != Some(event.item) || !self.history_valid(w, event.destination, event.target)
            {
                continue;
            }
            let Some(source) = w.positions.get(event.source) else {
                continue;
            };
            let footprint = if w
                .miners
                .get(event.source)
                .is_some_and(|m| m.dir == event.direction)
            {
                autofact_core::Footprint::ONE
            } else if w
                .smelters
                .get(event.source)
                .is_some_and(|m| m.dir == event.direction)
            {
                autofact_core::Footprint::TWO
            } else if let Some(m) = w
                .assemblers
                .get(event.source)
                .filter(|m| m.dir == event.direction)
            {
                autofact_core::Footprint::for_tier(m.tier)
            } else {
                continue;
            };
            let mut cells = [(0, 0); 4];
            let count = autofact_core::systems::machine_output_cells(
                *source,
                footprint,
                event.direction,
                &mut cells,
            );
            if !cells[..count].contains(&(event.target.x, event.target.y)) {
                continue;
            }
            self.arrivals.insert(
                event.destination,
                MachinePort {
                    dir: event.direction,
                    item: event.item,
                },
            );
            self.entries
                .insert(event.destination, (b.dir, event.direction.opposite()));
        }
    }
    fn add_port(&mut self, cell: (i32, i32), port: MachinePort) {
        self.machine_ports
            .entry(cell)
            .and_modify(|v| *v = None)
            .or_insert(Some(port));
    }
    /// Previous belt cargo approaches the real receiver face and is geometrically
    /// clipped there. Extra tail travel allows the entire item to enter, not pop
    /// away with half its mesh still outside. This never changes World/inventory.
    pub fn visual(
        &self,
        w: &World,
        id: EntityId,
        p: Position,
        alpha: f32,
        paused: bool,
    ) -> Option<CargoVisual> {
        let (item, entry, mut progress) = self.sample(w, id, p, alpha, paused)?;
        let b = w.belts.get(id)?;
        let (dx, dy) = b.dir.delta();
        let receiver = is_machine_cell(w, p.x + dx, p.y + dy);
        let released = self.previous.get(&id).is_some_and(|old| {
            old.item.is_some() && (b.item != old.item || b.progress < old.progress)
        });
        if receiver && released && self.history_valid(w, id, p) {
            let old = self.previous.get(&id)?;
            progress = old.progress + (1.40 - old.progress) * alpha.clamp(0., 1.);
        }
        let (mut x, mut y) = crate::draw::belt_item_world_center(p, entry, b.dir, progress);
        x /= crate::CELL as f32;
        y /= crate::CELL as f32;
        if progress > 1. {
            x += (progress - 1.) * dx as f32;
            y += (progress - 1.) * dy as f32;
        }
        let mut clip = None;
        if receiver && progress > 0.55 {
            clip = Some(Gate::at(p, b.dir, b.dir.opposite()));
        } else if progress < 0.45 {
            let (ex, ey) = entry.delta();
            if is_machine_cell(w, p.x + ex, p.y + ey) {
                clip = Some(Gate::at(p, entry, entry.opposite()));
            }
        }
        Some(CargoVisual {
            item,
            x,
            y,
            entry,
            progress,
            clip,
        })
    }
    /// An observed machine->belt arrival moves out of the gate over the same
    /// delayed fixed tick as belt history. It may coexist with departing cargo;
    /// the receiver's old empty sample stays empty, so no duplicated arrival.
    pub fn arrival_visual(
        &self,
        w: &World,
        id: EntityId,
        p: Position,
        alpha: f32,
        paused: bool,
    ) -> Option<CargoVisual> {
        let _ = paused; // Phase is frozen by Session::acc, not by snapping to World.
        if !self.history_valid(w, id, p) {
            return None;
        }
        let port = *self.arrivals.get(&id)?;
        let b = w.belts.get(id)?;
        if b.item != Some(port.item)
            || !self
                .previous
                .get(&id)
                .is_some_and(|old| old.pos == p && old.dir == b.dir)
        {
            return None;
        }
        let entry = port.dir.opposite();
        let (ex, ey) = entry.delta();
        if !is_machine_cell(w, p.x + ex, p.y + ey) {
            return None;
        }
        let gate_x = p.x as f32 + 0.5 + ex as f32 * 0.5;
        let gate_y = p.y as f32 + 0.5 + ey as f32 * 0.5;
        // Start fully behind the portal plane; expose progressively, no scaling.
        let hidden = 0.40 * (1. - alpha.clamp(0., 1.));
        Some(CargoVisual {
            item: port.item,
            x: gate_x + ex as f32 * hidden,
            y: gate_y + ey as f32 * hidden,
            entry,
            progress: 0.,
            clip: Some(Gate::at(p, entry, port.dir)),
        })
    }
    fn history_valid(&self, w: &World, id: EntityId, p: Position) -> bool {
        let Some(b) = w.belts.get(id) else {
            return false;
        };
        self.previous.get(&id).is_some_and(|old| {
            old.pos == p && old.dir == b.dir && old.observed == Some((b.item, b.progress))
        })
    }
    pub fn sample(
        &self,
        w: &World,
        id: EntityId,
        p: Position,
        alpha: f32,
        paused: bool,
    ) -> Option<(ItemType, Dir, f32)> {
        let b = w.belts.get(id)?;
        let current = || {
            b.item.map(|it| {
                (
                    it,
                    self.entries
                        .get(&id)
                        .filter(|(out, _)| *out == b.dir)
                        .map(|(_, entry)| *entry)
                        .unwrap_or_else(|| infer_belt_shape(w, p, b.dir).1),
                    b.progress,
                )
            })
        };
        let _ = paused;
        if !self.history_valid(w, id, p) {
            return current();
        }
        let Some(old) = self.previous.get(&id) else {
            return current();
        };
        let it = old.item?;
        let end = if b.item == Some(it) && b.progress >= old.progress {
            b.progress
        } else {
            1.0
        };
        Some((
            it,
            old.entry,
            old.progress + (end - old.progress) * alpha.clamp(0.0, 1.0),
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use autofact_core::{systems::belt_system, RecipeId};
    #[test]
    fn lateral_handoff_remembers_real_side_even_with_back_feed() {
        for d in [Dir::East, Dir::South, Dir::West, Dir::North] {
            let mut w = World::new();
            let p = Position { x: 10, y: 10 };
            let dst = w.spawn_belt(10, 10, d);
            let (x, y) = d.opposite().delta();
            w.spawn_belt(10 + x, 10 + y, d);
            let side = d.ccw();
            let (x, y) = side.delta();
            let src = w.spawn_belt(10 + x, 10 + y, side.opposite());
            let b = w.belts.get_mut(src).unwrap();
            b.item = Some(ItemType::Ore);
            b.progress = 0.95;
            let before = w.save_to_string();
            let mut motion = BeltMotion::default();
            motion.before_step(&w);
            assert_eq!(before, w.save_to_string());
            belt_system(&mut w, autofact_core::TICK_DT);
            motion.after_step(&w);
            assert_eq!(motion.entries.get(&dst).unwrap().1, side);
            assert!(motion.sample(&w, dst, p, 1.0, true).is_none());
            assert!(motion.sample(&w, dst, p, 0.5, false).is_none()); // no duplicated arrival
            let (_, _, t) = motion
                .sample(
                    &w,
                    src,
                    Position {
                        x: 10 + x,
                        y: 10 + y,
                    },
                    0.5,
                    false,
                )
                .unwrap();
            assert!((t - 0.975).abs() < 0.0001);
        }
    }
    #[test]
    fn blocked_items_never_extrapolate_and_cache_clears() {
        let mut w = World::new();
        let id = w.spawn_belt(1, 1, Dir::East);
        let b = w.belts.get_mut(id).unwrap();
        b.item = Some(ItemType::Ore);
        b.progress = 1.0;
        let mut m = BeltMotion::default();
        m.before_step(&w);
        belt_system(&mut w, 0.05);
        m.after_step(&w);
        assert_eq!(
            m.sample(&w, id, Position { x: 1, y: 1 }, 0.5, false)
                .unwrap()
                .2,
            1.0
        );
        m.clear();
        assert!(m.previous.is_empty() && m.entries.is_empty());
    }
    #[test]
    fn machine_states_use_real_batch_capacity_inputs_and_pause_priority() {
        let mut w = World::new();
        let a = w.spawn_assembler(40, 40, Dir::East, RecipeId::IronGear);
        assert_eq!(machine_state(&w, a), MachineState::Input);
        w.disabled_entities.insert(a);
        assert_eq!(machine_state(&w, a), MachineState::Disabled);
        w.disabled_entities.remove(&a);
        let m = w.assemblers.get_mut(a).unwrap();
        m.in_a = 20;
        m.out_count = autofact_core::systems::ASSEMBLER_MAX_OUTPUT;
        assert_eq!(machine_state(&w, a), MachineState::Output);
        w.assemblers.get_mut(a).unwrap().out_count = 0;
        assert_eq!(machine_state(&w, a), MachineState::Ready);
        w.require_power = true;
        w.step(0.05);
        assert_eq!(machine_state(&w, a), MachineState::Power);
    }
    #[test]
    fn paused_ready_light_is_not_working_green_and_off_is_not_input() {
        assert_ne!(
            status_light(MachineState::Ready, true, 0.5),
            status_light(MachineState::Ready, false, 0.5)
        );
        assert_ne!(
            status_light(MachineState::Disabled, false, 0.5),
            status_light(MachineState::Input, false, 0.5)
        );
    }
}

#[cfg(test)]
mod rotation_regression {
    use super::*;
    #[test]
    fn rotating_loaded_belt_invalidates_old_entry_orientation() {
        let mut w = World::new();
        let id = w.spawn_belt(5, 5, Dir::East);
        w.belts.get_mut(id).unwrap().item = Some(ItemType::Ore);
        let mut m = BeltMotion::default();
        m.entries.insert(id, (Dir::East, Dir::North));
        w.belts.get_mut(id).unwrap().dir = Dir::South;
        assert_eq!(
            m.sample(&w, id, Position { x: 5, y: 5 }, 1.0, true)
                .unwrap()
                .1,
            Dir::North
        );
        // Distinguish cached North from the true fallback for West output.
        w.belts.get_mut(id).unwrap().dir = Dir::West;
        assert_eq!(
            m.sample(&w, id, Position { x: 5, y: 5 }, 1.0, true)
                .unwrap()
                .1,
            Dir::East
        );
    }
}

#[cfg(test)]
mod lazy_history_regression {
    use super::*;
    // Deliberately preserve the pre-optimization eager snapshot as an oracle.
    fn eager_before(m: &mut BeltMotion, w: &World) {
        m.previous.clear();
        m.cells.clear();
        m.entries.retain(|id, _| w.belts.get(*id).is_some());
        for (p, id) in w.spatial_entries() {
            if let Some(b) = w.belts.get(id) {
                let fallback = infer_belt_shape(w, p, b.dir).1;
                m.previous.insert(
                    id,
                    Sample {
                        pos: p,
                        dir: b.dir,
                        entry: m
                            .entries
                            .get(&id)
                            .filter(|(out, _)| *out == b.dir)
                            .map(|(_, entry)| *entry)
                            .unwrap_or(fallback),
                        item: b.item,
                        progress: b.progress,
                        observed: None,
                    },
                );
                m.cells.insert((p.x, p.y), id);
            }
        }
    }
    #[test]
    fn lazy_snapshot_matches_eager_for_merges_rotation_blocking_and_new_arrivals() {
        for out in [Dir::East, Dir::South, Dir::West, Dir::North] {
            let mut w = World::new();
            let p = Position { x: 12, y: 12 };
            let dst = w.spawn_belt(p.x, p.y, out);
            let mut sources = Vec::new();
            for side in [out.opposite(), out.ccw(), out.cw()] {
                let (dx, dy) = side.delta();
                sources.push(w.spawn_belt(p.x + dx, p.y + dy, side.opposite()));
            }
            let mut fast = BeltMotion::default();
            let mut eager = BeltMotion::default();
            for tick in 0..120 {
                if tick % 7 == 0 {
                    for (n, id) in sources.iter().enumerate() {
                        let b = w.belts.get_mut(*id).unwrap();
                        b.item = Some(if n % 2 == 0 {
                            ItemType::Ore
                        } else {
                            ItemType::Plate
                        });
                        b.progress = 0.95;
                    }
                }
                if tick == 30 {
                    w.disabled_entities.insert(sources[0]);
                }
                if tick == 45 {
                    w.disabled_entities.remove(&sources[0]);
                }
                if tick == 50 {
                    w.belts.get_mut(dst).unwrap().dir = out.cw();
                }
                if tick == 70 {
                    w.belts.get_mut(dst).unwrap().dir = out;
                }
                if tick % 13 == 0 {
                    w.belts.get_mut(dst).unwrap().item = None;
                }
                let save = w.save_to_string();
                fast.before_step(&w);
                eager_before(&mut eager, &w);
                assert_eq!(save, w.save_to_string());
                autofact_core::systems::belt_system(&mut w, autofact_core::TICK_DT);
                fast.after_step(&w);
                eager.after_step(&w);
                assert_eq!(fast.entries, eager.entries);
                for (pos, id) in w.spatial_entries() {
                    for alpha in [0., 0.25, 0.5, 0.75, 1.] {
                        for paused in [false, true] {
                            assert_eq!(
                                fast.sample(&w, id, pos, alpha, paused),
                                eager.sample(&w, id, pos, alpha, paused),
                                "tick={tick} alpha={alpha} paused={paused}"
                            );
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn empty_snapshot_still_delays_arrival_without_topology_lookup() {
        let mut w = World::new();
        let id = w.spawn_belt(5, 5, Dir::East);
        let p = Position { x: 5, y: 5 };
        let mut m = BeltMotion::default();
        m.before_step(&w);
        assert!(m.cells.is_empty());
        assert_eq!(m.previous.len(), 1);
        let b = w.belts.get_mut(id).unwrap();
        b.item = Some(ItemType::Ore);
        b.progress = 0.1;
        m.after_step(&w);
        assert!(m.sample(&w, id, p, 0.5, false).is_none());
        assert!(m.sample(&w, id, p, 1., true).is_none()); // Pause preserves delayed empty phase.
        m.before_step(&w);
        assert_eq!(m.cells.len(), 1);
    }
}

#[cfg(test)]
mod machine_portal_tests {
    use super::*;
    use autofact_core::RecipeId;
    fn dot(v: &CargoVisual, g: Gate) -> f32 {
        let (x, y) = g.normal.delta();
        v.x * x as f32 + v.y * y as f32
    }
    #[test]
    fn observed_outputs_are_continuous_for_miner_furnace_assembler_and_four_rotations() {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for kind in 0..3 {
                let mut w = World::new();
                let p = Position { x: 12, y: 12 };
                let (cell, item) = match kind {
                    0 => {
                        w.spawn_miner(p.x, p.y, 0.05, ItemType::Ore);
                        let id = w.miner_at(p.x, p.y).unwrap();
                        w.miners.get_mut(id).unwrap().dir = dir;
                        let (dx, dy) = dir.delta();
                        ((p.x + dx, p.y + dy), ItemType::Ore)
                    }
                    1 => {
                        let id = w.spawn_smelter(p.x, p.y, dir, 100.);
                        w.smelters.get_mut(id).unwrap().output_plates = 1;
                        (
                            autofact_core::systems::smelter_output_cells(p, dir)[0],
                            ItemType::Plate,
                        )
                    }
                    _ => {
                        let id = w.spawn_assembler(p.x, p.y, dir, RecipeId::IronGear);
                        w.assemblers.get_mut(id).unwrap().out_count = 1;
                        let mut cells = [(0, 0); 4];
                        autofact_core::systems::machine_output_cells(
                            p,
                            autofact_core::Footprint::TWO,
                            dir,
                            &mut cells,
                        );
                        (cells[0], ItemType::IronGear)
                    }
                };
                let pos = Position {
                    x: cell.0,
                    y: cell.1,
                };
                let belt = w.spawn_belt(pos.x, pos.y, dir);
                let mut m = BeltMotion::default();
                let save = w.save_to_string();
                m.before_step(&w);
                assert_eq!(save, w.save_to_string());
                w.step(autofact_core::TICK_DT);
                m.after_step(&w);
                assert_eq!(w.belts.get(belt).unwrap().item, Some(item));
                assert!(m.visual(&w, belt, pos, 0.5, false).is_none());
                let start = m.arrival_visual(&w, belt, pos, 0., false).unwrap();
                let mid = m.arrival_visual(&w, belt, pos, 0.5, false).unwrap();
                let end = m.arrival_visual(&w, belt, pos, 1., false).unwrap();
                let g = start.clip.unwrap();
                assert!(dot(&start, g) < g.distance - 0.39);
                assert!((dot(&mid, g) - g.distance + 0.2).abs() < 0.0001);
                assert!((dot(&end, g) - g.distance).abs() < 0.0001);
                assert_eq!(
                    g.instance_code(),
                    64. + dir.quarter_turns_from_east() as f32
                );
                let frozen = m.arrival_visual(&w, belt, pos, 0.5, true).unwrap();
                assert_eq!((frozen.x, frozen.y), (mid.x, mid.y));
                m.before_step(&w);
                w.step(autofact_core::TICK_DT);
                m.after_step(&w);
                let next = m.visual(&w, belt, pos, 0., false).unwrap();
                assert!((end.x - next.x).hypot(end.y - next.y) < 0.0001);
                assert_eq!(end.item, next.item);
            }
        }
    }
    #[test]
    fn receiver_tail_enters_fully_but_blocked_receivers_do_not_fake_a_transfer() {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for blocked in [false, true] {
                let mut w = World::new();
                let p = Position { x: 12, y: 12 };
                let machine = w.spawn_smelter(p.x, p.y, dir, 100.);
                if blocked {
                    w.smelters.get_mut(machine).unwrap().input_ore =
                        autofact_core::systems::SMELTER_MAX_INPUT;
                }
                let cell = autofact_core::systems::smelter_output_cells(p, dir.opposite())[0];
                let p = Position {
                    x: cell.0,
                    y: cell.1,
                };
                let id = w.spawn_belt(p.x, p.y, dir);
                let b = w.belts.get_mut(id).unwrap();
                b.item = Some(ItemType::Ore);
                b.progress = 0.95;
                let mut m = BeltMotion::default();
                m.before_step(&w);
                w.step(autofact_core::TICK_DT);
                m.after_step(&w);
                let v = m.visual(&w, id, p, 1., false).unwrap();
                let g = v.clip.unwrap();
                if blocked {
                    assert_eq!(w.belts.get(id).unwrap().item, Some(ItemType::Ore));
                    assert!((dot(&v, g) - g.distance).abs() < 0.0001);
                } else {
                    assert!(w.belts.get(id).unwrap().item.is_none());
                    assert!(dot(&v, g) < g.distance - 0.39);
                }
            }
        }
    }
    #[test]
    fn an_empty_belt_feeder_does_not_hide_observed_machine_arrival_and_rotation_cancels_it() {
        let mut w = World::new();
        let miner = w.spawn_miner(5, 5, 0.05, ItemType::Ore);
        w.miners.get_mut(miner).unwrap().dir = Dir::East;
        let belt = w.spawn_belt(6, 5, Dir::East);
        let p = Position { x: 6, y: 5 };
        let mut m = BeltMotion::default();
        m.before_step(&w);
        w.step(autofact_core::TICK_DT);
        m.after_step(&w);
        assert!(m.arrival_visual(&w, belt, p, 0.5, false).is_some());
        w.belts.get_mut(belt).unwrap().dir = Dir::South;
        assert!(m.arrival_visual(&w, belt, p, 0.5, false).is_none());
        w.belts.get_mut(belt).unwrap().item = None;
        w.belts.get_mut(belt).unwrap().dir = Dir::East;
        w.spawn_belt(6, 4, Dir::South);
        m.before_step(&w);
        w.step(autofact_core::TICK_DT);
        m.after_step(&w);
        assert!(m.arrival_visual(&w, belt, p, 0.5, false).is_some());
        m.clear();
        assert!(m.machine_ports.is_empty() && m.arrivals.is_empty());
    }
}

#[cfg(test)]
mod pause_phase_tests {
    use super::*;
    fn signature(
        m: &BeltMotion,
        w: &World,
        id: EntityId,
        p: Position,
        a: f32,
        paused: bool,
    ) -> Vec<(ItemType, f32, f32, Dir, f32, Option<(Dir, f32)>)> {
        [
            m.visual(w, id, p, a, paused),
            m.arrival_visual(w, id, p, a, paused),
        ]
        .into_iter()
        .flatten()
        .map(|v| {
            (
                v.item,
                v.x,
                v.y,
                v.entry,
                v.progress,
                v.clip.map(|g| (g.normal, g.distance)),
            )
        })
        .collect()
    }
    #[test]
    fn pause_resume_keeps_emission_departure_and_empty_samples_for_every_phase_and_rotation() {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for incoming in [false, true] {
                let mut w = World::new();
                let anchor = Position { x: 12, y: 12 };
                let sm = w.spawn_smelter(anchor.x, anchor.y, dir, 100.);
                let cell = autofact_core::systems::smelter_output_cells(
                    anchor,
                    if incoming { dir.opposite() } else { dir },
                )[0];
                let p = Position {
                    x: cell.0,
                    y: cell.1,
                };
                let id = w.spawn_belt(p.x, p.y, dir);
                if incoming {
                    let b = w.belts.get_mut(id).unwrap();
                    b.item = Some(ItemType::Ore);
                    b.progress = 0.95;
                } else {
                    w.smelters.get_mut(sm).unwrap().output_plates = 1;
                }
                let mut m = BeltMotion::default();
                m.before_step(&w);
                w.step(autofact_core::TICK_DT);
                m.after_step(&w);
                let save = w.save_to_string();
                for a in [0., 0.01, 0.25, 0.5, 0.99, 1.] {
                    let moving = signature(&m, &w, id, p, a, false);
                    assert!(!moving.is_empty());
                    for _ in 0..8 {
                        assert_eq!(moving, signature(&m, &w, id, p, a, true));
                        assert_eq!(moving, signature(&m, &w, id, p, a, false));
                    }
                    if !incoming {
                        assert!(m.sample(&w, id, p, a, true).is_none());
                    }
                }
                assert_eq!(save, w.save_to_string());
            }
        }
    }
    #[test]
    fn paused_inventory_edits_and_rotation_invalidate_old_cargo_but_do_not_change_world() {
        let mut w = World::new();
        let p = Position { x: 6, y: 5 };
        let mid = w.spawn_miner(5, 5, 0.05, ItemType::Ore);
        w.miners.get_mut(mid).unwrap().dir = Dir::East;
        let id = w.spawn_belt(p.x, p.y, Dir::East);
        let mut m = BeltMotion::default();
        m.before_step(&w);
        w.step(autofact_core::TICK_DT);
        m.after_step(&w);
        assert!(m.arrival_visual(&w, id, p, 0.5, true).is_some());
        w.belts.get_mut(id).unwrap().item = None;
        assert!(signature(&m, &w, id, p, 0.5, true).is_empty());
        let b = w.belts.get_mut(id).unwrap();
        b.item = Some(ItemType::CopperOre);
        b.progress = 0.7;
        assert_eq!(
            m.sample(&w, id, p, 0.5, true).unwrap().0,
            ItemType::CopperOre
        );
        assert!(m.arrival_visual(&w, id, p, 0.5, true).is_none());
        w.belts.get_mut(id).unwrap().dir = Dir::South;
        assert_eq!(m.sample(&w, id, p, 0.5, true).unwrap().2, 0.7);
        m.clear();
        assert_eq!(m.sample(&w, id, p, 0.5, true).unwrap().2, 0.7);
    }
}

#[cfg(test)]
mod feeder_evidence_tests {
    use super::*;
    #[test]
    fn belt_release_wins_over_potential_miner_but_unreleased_belt_does_not() {
        for ready in [false, true] {
            let mut w = World::new();
            let m = w.spawn_miner(5, 5, 0.05, ItemType::Ore);
            w.miners.get_mut(m).unwrap().dir = Dir::East;
            let dst = w.spawn_belt(6, 5, Dir::East);
            let src = w.spawn_belt(6, 4, Dir::South);
            let b = w.belts.get_mut(src).unwrap();
            b.item = Some(ItemType::Ore);
            b.progress = if ready { 0.95 } else { 0.1 };
            let mut motion = BeltMotion::default();
            motion.before_step(&w);
            w.step(autofact_core::TICK_DT);
            motion.after_step(&w);
            assert_eq!(w.belts.get(dst).unwrap().item, Some(ItemType::Ore));
            assert_eq!(
                motion
                    .arrival_visual(&w, dst, Position { x: 6, y: 5 }, 0.5, false)
                    .is_some(),
                !ready
            );
            assert_eq!(
                motion.entries.get(&dst).unwrap().1,
                if ready { Dir::North } else { Dir::West }
            );
        }
    }
    #[test]
    fn two_machine_ports_remain_ambiguous_without_an_event_log() {
        let mut w = World::new();
        let a = w.spawn_miner(5, 5, 0.05, ItemType::Ore);
        w.miners.get_mut(a).unwrap().dir = Dir::East;
        let b = w.spawn_miner(6, 4, 0.05, ItemType::Ore);
        w.miners.get_mut(b).unwrap().dir = Dir::South;
        let dst = w.spawn_belt(6, 5, Dir::East);
        let mut m = BeltMotion::default();
        m.before_step(&w);
        w.step(autofact_core::TICK_DT);
        m.after_step(&w);
        assert!(w.belts.get(dst).unwrap().item.is_some());
        assert!(m
            .arrival_visual(&w, dst, Position { x: 6, y: 5 }, 0.5, false)
            .is_none());
    }
}

#[cfg(test)]
mod unknown_source_tests {
    use super::*;
    #[test]
    fn adjacent_inserter_prevents_falsely_attributing_its_delivery_to_a_miner() {
        let mut w = World::new();
        let mid = w.spawn_miner(5, 5, 20., ItemType::Ore);
        w.miners.get_mut(mid).unwrap().dir = Dir::East;
        let dst = w.spawn_belt(6, 5, Dir::East);
        let ins = w.spawn_inserter(6, 4, Dir::South, None);
        let i = w.inserters.get_mut(ins).unwrap();
        i.held = Some(ItemType::Ore);
        i.swing = 1.;
        let mut m = BeltMotion::default();
        m.before_step(&w);
        w.step(autofact_core::TICK_DT);
        m.after_step(&w);
        assert_eq!(w.belts.get(dst).unwrap().item, Some(ItemType::Ore));
        assert!(m
            .arrival_visual(&w, dst, Position { x: 6, y: 5 }, 0.5, false)
            .is_none());
    }
}

#[cfg(test)]
mod exact_transfer_tests {
    use super::*;
    use autofact_core::{BeltTransfer, Footprint, RecipeId};
    fn producer(w: &mut World, p: Position, dir: Dir, kind: u8) -> EntityId {
        let fp = if kind == 0 {
            Footprint::ONE
        } else if kind == 1 {
            Footprint::TWO
        } else {
            Footprint::for_tier(kind - 1)
        };
        let mut cells = [(0, 0); 4];
        autofact_core::systems::machine_output_cells(Position { x: 0, y: 0 }, fp, dir, &mut cells);
        let (x, y) = (p.x - cells[0].0, p.y - cells[0].1);
        match kind {
            0 => w.spawn_miner_dir(x, y, dir, 0.05, ItemType::Ore),
            1 => {
                let id = w.spawn_smelter(x, y, dir, 100.);
                w.smelters.get_mut(id).unwrap().output_plates = 2;
                id
            }
            _ => {
                let id = w.spawn_assembler_tier(x, y, kind - 1, dir, RecipeId::IronGear);
                w.assemblers.get_mut(id).unwrap().out_count = 4;
                id
            }
        }
    }
    #[test]
    fn exact_facts_resolve_competing_producers_in_four_rotations_and_all_assembler_tiers() {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for kind in 0..5 {
                for disable_first in [false, true] {
                    let mut w = World::new();
                    let p = Position { x: 40, y: 40 };
                    let a = producer(&mut w, p, dir, kind);
                    let c = producer(&mut w, p, dir.cw(), kind);
                    let belt = w.spawn_belt(p.x, p.y, dir.cw());
                    if disable_first {
                        w.disabled_entities.insert(a);
                    }
                    let mut m = BeltMotion::default();
                    let mut events = Vec::new();
                    m.before_step(&w);
                    w.step_with_belt_transfers(autofact_core::TICK_DT, &mut events);
                    m.after_step_with_transfers(&w, &events);
                    assert_eq!(events.len(), 1, "kind={kind} dir={dir:?}");
                    let event = events[0];
                    assert!(event.source == a || event.source == c);
                    if disable_first {
                        assert_eq!(event.source, c);
                    }
                    assert_eq!(m.entries[&belt].1, event.direction.opposite());
                    let save = w.save_to_string();
                    for phase in [0., 0.25, 0.5, 0.75, 1.] {
                        assert!(m.visual(&w, belt, p, phase, false).is_none()); // previous empty, not duplicated
                        let v = m.arrival_visual(&w, belt, p, phase, false).unwrap();
                        let frozen = m.arrival_visual(&w, belt, p, phase, true).unwrap();
                        assert_eq!((v.x, v.y), (frozen.x, frozen.y));
                        assert_eq!(v.entry, event.direction.opposite());
                        assert_eq!(v.clip.unwrap().normal, event.direction);
                    }
                    assert_eq!(save, w.save_to_string());
                    m.before_step(&w);
                    w.step_with_belt_transfers(autofact_core::TICK_DT, &mut events);
                    m.after_step_with_transfers(&w, &events);
                    assert!(events.is_empty());
                    assert!(m.arrival_visual(&w, belt, p, 0.5, false).is_none());
                }
            }
        }
    }
    #[test]
    fn exact_path_rejects_stale_belt_generation_rotation_inventory_and_no_fact() {
        let mut w = World::new();
        let p = Position { x: 6, y: 5 };
        let source = w.spawn_miner_dir(5, 5, Dir::East, 0.05, ItemType::Ore);
        let belt = w.spawn_belt(6, 5, Dir::East);
        let mut m = BeltMotion::default();
        let mut events = Vec::new();
        m.before_step(&w);
        w.step_with_belt_transfers(autofact_core::TICK_DT, &mut events);
        m.after_step_with_transfers(&w, &events);
        assert!(m.arrival_visual(&w, belt, p, 0.5, false).is_some());
        w.belts.get_mut(belt).unwrap().dir = Dir::South;
        assert!(m.arrival_visual(&w, belt, p, 0.5, true).is_none());
        w.belts.get_mut(belt).unwrap().dir = Dir::East;
        w.belts.get_mut(belt).unwrap().item = Some(ItemType::CopperOre);
        m.after_step_with_transfers(&w, &events);
        assert!(m.arrival_visual(&w, belt, p, 0.5, true).is_none());
        let stale = BeltTransfer {
            source,
            destination: EntityId::new(belt.index() as u32, belt.generation() + 1),
            target: p,
            direction: Dir::East,
            item: ItemType::CopperOre,
        };
        m.after_step_with_transfers(&w, &[stale]);
        assert!(m.arrival_visual(&w, belt, p, 0.5, true).is_none());
        m.after_step_with_transfers(&w, &[]);
        assert!(m.arrival_visual(&w, belt, p, 0.5, true).is_none());
    }
}

// r6: bounded inventories make loss/duplication checks independent of pictures.
#[cfg(test)]
mod r6_transport_conservation {
    use super::*;
    use autofact_core::{Footprint, RecipeId};
    fn source(w: &mut World, p: Position, dir: Dir, kind: u8) -> EntityId {
        let fp = match kind {
            0 => Footprint::ONE,
            1 => Footprint::TWO,
            _ => Footprint::for_tier(kind - 1),
        };
        let mut ports = [(0, 0); 4];
        autofact_core::systems::machine_output_cells(Position { x: 0, y: 0 }, fp, dir, &mut ports);
        let (x, y) = (p.x - ports[0].0, p.y - ports[0].1);
        match kind {
            0 => {
                w.set_resource(x, y, ItemType::Ore);
                w.vein_stock.insert((x, y), 4);
                w.spawn_miner_dir(x, y, dir, 0.1, ItemType::Ore)
            }
            1 => {
                let id = w.spawn_smelter(x, y, dir, 100.);
                w.smelters.get_mut(id).unwrap().output_plates = 4;
                id
            }
            _ => {
                let id = w.spawn_assembler_tier(x, y, kind - 1, dir, RecipeId::IronGear);
                w.assemblers.get_mut(id).unwrap().out_count = 4;
                id
            }
        }
    }
    fn remaining(w: &World, ids: &[EntityId], kind: u8) -> u32 {
        ids.iter()
            .map(|&id| match kind {
                0 => {
                    let p = w.positions.get(id).unwrap();
                    w.vein_stock[&(p.x, p.y)]
                }
                1 => w.smelters.get(id).unwrap().output_plates as u32,
                _ => w.assemblers.get(id).unwrap().out_count as u32,
            })
            .sum()
    }
    fn total(w: &World, ids: &[EntityId], kind: u8, belt: EntityId, sink: Option<EntityId>) -> u32 {
        remaining(w, ids, kind)
            + u32::from(w.belts.get(belt).unwrap().item.is_some())
            + sink.map(|id| w.silos.get(id).unwrap().total()).unwrap_or(0)
    }
    #[test]
    fn r6_finite_competition_conserves_every_tick_all_directions_tiers_and_both_winners() {
        let mut scenes = 0;
        let mut ticks = 0;
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for kind in 0..5 {
                for disable_first in [false, true] {
                    let mut w = World::new();
                    let p = Position { x: 40, y: 40 };
                    let a = source(&mut w, p, dir, kind);
                    let b = source(&mut w, p, dir.cw(), kind);
                    if disable_first {
                        w.disabled_entities.insert(a);
                    }
                    let belt = w.spawn_belt(p.x, p.y, dir);
                    let (dx, dy) = dir.delta();
                    let sink = w.spawn_silo(p.x + dx, p.y + dy);
                    let mut motion = BeltMotion::default();
                    let mut facts = Vec::new();
                    let mut wins = [0, 0];
                    for _ in 0..240 {
                        motion.before_step(&w);
                        w.step_with_belt_transfers(autofact_core::TICK_DT, &mut facts);
                        motion.after_step_with_transfers(&w, &facts);
                        assert!(
                            facts.len() <= 1,
                            "one receiver cannot accept twice in one tick"
                        );
                        for event in &facts {
                            assert_eq!(event.destination, belt);
                            wins[usize::from(event.source == b)] += 1;
                            assert_eq!(motion.entries[&belt].1, event.direction.opposite());
                        }
                        assert_eq!(
                            total(&w, &[a, b], kind, belt, Some(sink)),
                            8,
                            "loss/duplication kind={kind} dir={dir:?}"
                        );
                        let saved = w.save_to_string();
                        for alpha in [0., 0.25, 0.5, 0.75, 1.] {
                            let moving = motion.visual(&w, belt, p, alpha, false);
                            let arriving = motion.arrival_visual(&w, belt, p, alpha, false);
                            let frozen = motion.visual(&w, belt, p, alpha, true);
                            let frozen_arrival = motion.arrival_visual(&w, belt, p, alpha, true);
                            let coords = |v: &Option<CargoVisual>| {
                                v.as_ref().map(|c| (c.item, c.x, c.y, c.progress, c.entry))
                            };
                            assert_eq!(coords(&moving), coords(&frozen));
                            assert_eq!(coords(&arriving), coords(&frozen_arrival));
                            // Pure sampling is also the zero-elapsed resume path.
                            assert_eq!(
                                coords(&arriving),
                                coords(&motion.arrival_visual(&w, belt, p, alpha, false))
                            );
                        }
                        assert_eq!(saved, w.save_to_string());
                        ticks += 1;
                    }
                    assert_eq!(wins, if disable_first { [0, 4] } else { [4, 4] });
                    assert_eq!(
                        w.silos.get(sink).unwrap().total(),
                        if disable_first { 4 } else { 8 }
                    );
                    scenes += 1;
                }
            }
        }
        println!("R6_COMPETITION scenes={scenes} ticks={ticks} five_phases_per_tick=5 conservation=PASS both_winners=PASS");
    }
    #[test]
    fn r6_blocked_receiver_stays_fixed_and_recovers_without_loss_all_directions_tiers() {
        let mut scenes = 0;
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            for kind in 0..5 {
                let mut w = World::new();
                let p = Position { x: 40, y: 40 };
                let a = source(&mut w, p, dir, kind);
                let belt = w.spawn_belt(p.x, p.y, dir);
                let item = match kind {
                    0 => ItemType::Ore,
                    1 => ItemType::Plate,
                    _ => ItemType::IronGear,
                };
                w.belts.get_mut(belt).unwrap().item = Some(item);
                w.belts.get_mut(belt).unwrap().progress = 1.;
                let mut motion = BeltMotion::default();
                let mut facts = Vec::new();
                for _ in 0..40 {
                    motion.before_step(&w);
                    w.step_with_belt_transfers(autofact_core::TICK_DT, &mut facts);
                    motion.after_step_with_transfers(&w, &facts);
                    assert!(facts.is_empty());
                    assert_eq!(total(&w, &[a], kind, belt, None), 5);
                    for alpha in [0., 0.25, 0.5, 0.75, 1.] {
                        assert!(motion.arrival_visual(&w, belt, p, alpha, false).is_none());
                        let v = motion.visual(&w, belt, p, alpha, false).unwrap();
                        let paused = motion.visual(&w, belt, p, alpha, true).unwrap();
                        assert_eq!(
                            (v.x, v.y, v.progress),
                            (paused.x, paused.y, paused.progress)
                        );
                        assert_eq!(v.progress, 1.);
                    }
                }
                let (dx, dy) = dir.delta();
                let sink = w.spawn_silo(p.x + dx, p.y + dy);
                for _ in 0..160 {
                    motion.before_step(&w);
                    w.step_with_belt_transfers(autofact_core::TICK_DT, &mut facts);
                    motion.after_step_with_transfers(&w, &facts);
                    assert_eq!(total(&w, &[a], kind, belt, Some(sink)), 5);
                }
                assert_eq!(w.silos.get(sink).unwrap().total(), 5);
                scenes += 1;
            }
        }
        println!(
            "R6_BLOCKED scenes={scenes} blocked_ticks=800 recovery_ticks=3200 conservation=PASS"
        );
    }
}
