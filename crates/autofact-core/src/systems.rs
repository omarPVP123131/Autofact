//! Sistemas de simulación determinista.
//!
//! Orden del tick en `World::step`:
//! 1. `belt_system` & `underground_system`: avanzan cintas y entregan a silos, fundiciones, ensambladoras y splitters.
//! 2. `inserter_system`: brazos 3D extraen (respetando filtro) y cargan por cualquier cara.
//! 3. `splitter_system`: reparte en *round-robin* determinista o desvía por filtro izquierdo.
//! 4. `assembler_system`: ensambla recetas multi-ingrediente data-driven (`2×2` Mk.1, escalable a `3×3` / `4×4`).
//! 5. `smelter_system`: funde `Ore -> Plate` o `CopperOre -> CopperPlate` (`Auto` o bloqueado).
//! 6. `miner_system`: extrae mineral sobre vetas y lo empuja hacia `miner.dir`.

use crate::components::*;
use crate::ecs::EntityId;
use crate::grid::Dir;
use crate::power::{COAL_GEN_MAX_COAL, COAL_GEN_MAX_WOOD};
use crate::world::World;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Read-only fact emitted only after a producer successfully put an item on a
/// belt. Ephemeral caller-owned observation: never serialized or used by rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltTransfer {
    pub source: EntityId,
    pub destination: EntityId,
    pub target: Position,
    pub direction: Dir,
    pub item: ItemType,
}
#[inline]
fn observe_belt_delivery(
    w: &World,
    source: EntityId,
    tx: i32,
    ty: i32,
    direction: Dir,
    item: ItemType,
    observe: &mut impl FnMut(BeltTransfer),
) {
    if let Some(destination) = w.belt_at(tx, ty) {
        observe(BeltTransfer {
            source,
            destination,
            target: Position { x: tx, y: ty },
            direction,
            item,
        });
    }
}

/// Velocidad de las cintas en celdas por segundo (`120 ítems/min` a saturación).
pub const BELT_SPEED: f32 = 2.0;
/// Capacidad máxima de mineral en la tolva de entrada de una Fundición 2×2.
pub const SMELTER_MAX_INPUT: u8 = 8;
/// Capacidad máxima de placas acumuladas en la salida de una Fundición 2×2.
pub const SMELTER_MAX_OUTPUT: u8 = 8;
/// Capacidad máxima por ranura de insumo en una Ensambladora Industrial.
pub const ASSEMBLER_MAX_INPUT: u8 = 10;
/// Capacidad máxima de productos terminados en una Ensambladora Industrial.
pub const ASSEMBLER_MAX_OUTPUT: u8 = 10;

/// Intenta insertar `item` en las ranuras de ingredientes de `asm` según su receta activa.
#[inline]
pub fn try_feed_assembler_slot(asm: &mut Assembler, item: ItemType) -> bool {
    let def = asm.recipe.def();
    if let Some(&(req_a, _)) = def.inputs.first() {
        if req_a == item && asm.in_a < ASSEMBLER_MAX_INPUT {
            asm.in_a += 1;
            return true;
        }
    }
    if let Some(&(req_b, _)) = def.inputs.get(1) {
        if req_b == item && asm.in_b < ASSEMBLER_MAX_INPUT {
            asm.in_b += 1;
            return true;
        }
    }
    if let Some(&(req_c, _)) = def.inputs.get(2) {
        if req_c == item && asm.in_c < ASSEMBLER_MAX_INPUT {
            asm.in_c += 1;
            return true;
        }
    }
    false
}

/// Intenta entregar `item` moviéndose en dirección `incoming_dir` hacia la celda `(tx, ty)`.
/// Soporta Silos multi-recurso, Fundiciones 2×2 (Fe/Cu), Ensambladoras, Splitters 1×1, Cintas Subterráneas y Cintas.
pub fn try_accept_item(w: &mut World, tx: i32, ty: i32, incoming_dir: Dir, item: ItemType) -> bool {
    // 1) ¿Cápsula estrellada EV-07 (`(-4..=-1, 8..=11)`)? Acepta `Módulos de Telemetría Mk.1` (`Circuit`) por cualquiera de sus puertos físicos.
    if is_ev07_cell(tx, ty) {
        if item == ItemType::Circuit && w.pod_lab.modules < LAB_MAX_MODULES {
            w.pod_lab.modules += 1;
            return true;
        }
        return false;
    }

    // 2) ¿Laboratorio Modular `2×2`? Acepta `Módulos de Telemetría Mk.1` (`Circuit`) por cualquiera de sus 4 caras.
    if let Some(lab_id) = w.lab_at(tx, ty) {
        if item == ItemType::Circuit {
            if let Some(lab) = w.labs.get_mut(lab_id) {
                if lab.modules < LAB_MAX_MODULES {
                    lab.modules += 1;
                    return true;
                }
            }
        }
        return false;
    }

    // 2.5) ¿Generador Térmico `2×2`? Acepta `Carbón Antracita` (`Coal`) o `Xeno-Madera` (`Wood`) por cualquiera de sus 4 caras.
    if let Some(gen_id) = w.coal_generator_at(tx, ty) {
        if item == ItemType::Coal {
            if let Some(gen) = w.coal_generators.get_mut(gen_id) {
                if gen.coal < COAL_GEN_MAX_COAL {
                    gen.coal += 1;
                    return true;
                }
            }
        } else if item == ItemType::Wood {
            if let Some(gen) = w.coal_generators.get_mut(gen_id) {
                if gen.wood < COAL_GEN_MAX_WOOD {
                    gen.wood += 1;
                    return true;
                }
            }
        }
        return false;
    }

    // 3) ¿Silo multi-recurso?
    if let Some(silo_id) = w.silo_at(tx, ty) {
        if let Some(silo) = w.silos.get_mut(silo_id) {
            silo.add_item(item, 1);
            return true;
        }
    }

    // 3b) ¿Estación Logística de Camiones (`2×2`, `Depot`)?
    if let Some(dep_id) = w.depot_at(tx, ty) {
        if let Some(dep) = w.depots.get_mut(dep_id) {
            let blocked_front =
                dep.role == DepotRole::Receive && incoming_dir == dep.dir.opposite();
            let filter_ok = dep.filter.map_or(true, |f| f == item);
            if !blocked_front && filter_ok && dep.storage.total() < DEPOT_MAX_ITEMS {
                dep.storage.add(item, 1);
                return true;
            }
        }
        return false;
    }

    // 2) ¿Fundición 2×2? Acepta `Ore` o `CopperOre` compatibles con su `SmelterMode` (nunca a contramano frontal).
    if let Some(smelter_id) = w.smelter_at(tx, ty) {
        if let Some(sm) = w.smelters.get_mut(smelter_id) {
            if incoming_dir != sm.dir.opposite()
                && sm.input_ore < SMELTER_MAX_INPUT
                && sm.accepts_ore(item)
            {
                sm.active_ore = Some(item);
                sm.input_ore += 1;
                return true;
            }
        }
        return false;
    }

    // 3) ¿Ensambladora Industrial (`2×2` / `3×3` / `4×4`)? Acepta ingredientes de su receta activa salvo a contramano frontal.
    if let Some(asm_id) = w.assembler_at(tx, ty) {
        if let Some(asm) = w.assemblers.get_mut(asm_id) {
            if incoming_dir != asm.dir.opposite() && try_feed_assembler_slot(asm, item) {
                return true;
            }
        }
        return false;
    }

    // 4) ¿Splitter direccional 1×1? Recibe únicamente por su entrada trasera (`incoming_dir == splitter.dir`).
    if let Some(sp_id) = w.splitter_at(tx, ty) {
        if let Some(sp) = w.splitters.get_mut(sp_id) {
            if incoming_dir == sp.dir && sp.buffer.is_none() {
                sp.buffer = Some(item);
                return true;
            }
        }
        return false;
    }

    // 5) ¿Entrada de Cinta Subterránea (`!is_exit`) alineada con `incoming_dir`?
    if let Some(ug_id) = w.underground_at(tx, ty) {
        if let Some(ug) = w.undergrounds.get_mut(ug_id) {
            if !ug.is_exit && incoming_dir == ug.dir && ug.item.is_none() {
                ug.item = Some(item);
                ug.progress = 0.0;
                return true;
            }
        }
        return false;
    }

    // 6) ¿Cinta vacía?
    if let Some(belt_id) = w.belt_at(tx, ty) {
        if let Some(belt) = w.belts.get_mut(belt_id) {
            if belt.item.is_none() {
                belt.item = Some(item);
                belt.progress = 0.0;
                return true;
            }
        }
    }

    false
}

/// Variante de entrega para Brazos Insertadores 3D: permite cargar Fundiciones y Ensambladoras por cualquier cara.
fn try_accept_from_inserter(
    w: &mut World,
    tx: i32,
    ty: i32,
    incoming_dir: Dir,
    item: ItemType,
) -> bool {
    if let Some(smelter_id) = w.smelter_at(tx, ty) {
        if let Some(sm) = w.smelters.get_mut(smelter_id) {
            if sm.input_ore < SMELTER_MAX_INPUT && sm.accepts_ore(item) {
                sm.active_ore = Some(item);
                sm.input_ore += 1;
                return true;
            }
        }
        return false;
    }
    if let Some(asm_id) = w.assembler_at(tx, ty) {
        if let Some(asm) = w.assemblers.get_mut(asm_id) {
            if try_feed_assembler_slot(asm, item) {
                return true;
            }
        }
        return false;
    }
    try_accept_item(w, tx, ty, incoming_dir, item)
}

/// Extrae un ítem desde `(sx, sy)` compatible con `filter` (para Brazos Insertadores 3D).
pub fn try_extract_item(
    w: &mut World,
    sx: i32,
    sy: i32,
    filter: Option<ItemType>,
) -> Option<ItemType> {
    #[inline]
    fn ok(filter: Option<ItemType>, item: ItemType) -> bool {
        filter.map_or(true, |f| f == item)
    }

    // 1) Cinta superficial
    if let Some(bid) = w.belt_at(sx, sy) {
        if let Some(b) = w.belts.get_mut(bid) {
            if let Some(it) = b.item {
                if ok(filter, it) {
                    b.item = None;
                    b.progress = 0.0;
                    return Some(it);
                }
            }
        }
        return None;
    }

    // 2) Salida de Cinta Subterránea (`is_exit`)
    if let Some(uid) = w.underground_at(sx, sy) {
        if let Some(ug) = w.undergrounds.get_mut(uid) {
            if ug.is_exit {
                if let Some(it) = ug.item {
                    if ok(filter, it) {
                        ug.item = None;
                        ug.progress = 0.0;
                        return Some(it);
                    }
                }
            }
        }
        return None;
    }

    // 3) Fundición 2×2 (extrae `Plate` o `CopperPlate` terminadas)
    if let Some(smid) = w.smelter_at(sx, sy) {
        if let Some(sm) = w.smelters.get_mut(smid) {
            let out_item = sm.current_output_item();
            if sm.output_plates > 0 && ok(filter, out_item) {
                sm.output_plates -= 1;
                if sm.input_ore == 0
                    && sm.output_plates == 0
                    && sm.timer <= 0.0001
                    && sm.mode == SmelterMode::Auto
                {
                    sm.active_ore = None;
                }
                return Some(out_item);
            }
        }
        return None;
    }

    // 4) Ensambladora Industrial (extrae el producto terminado de su receta)
    if let Some(aid) = w.assembler_at(sx, sy) {
        if let Some(asm) = w.assemblers.get_mut(aid) {
            let out_item = asm.recipe.def().output.0;
            if asm.out_count > 0 && ok(filter, out_item) {
                asm.out_count -= 1;
                return Some(out_item);
            }
        }
        return None;
    }

    // 4.5) Laboratorio Modular `2×2` (encadenamiento Lab-a-Lab estilo Factorio: conserva 1 módulo si hay investigación activa y cede el excedente)
    if let Some(lid) = w.lab_at(sx, sy) {
        let min_keep = if w.research.active_tech.is_some() {
            1
        } else {
            0
        };
        if ok(filter, ItemType::Circuit) {
            if let Some(lab) = w.labs.get_mut(lid) {
                if lab.modules > min_keep {
                    lab.modules -= 1;
                    return Some(ItemType::Circuit);
                }
            }
        }
        return None;
    }

    // 5) Silo multi-recurso
    if let Some(sid) = w.silo_at(sx, sy) {
        if let Some(silo) = w.silos.get_mut(sid) {
            if let Some(target) = filter {
                if silo.take_item(target, 1) > 0 {
                    return Some(target);
                }
            } else {
                // Sin filtro: priorizar manufacturados y placas antes que mena cruda
                let priority = [
                    ItemType::Circuit,
                    ItemType::IronGear,
                    ItemType::CopperWire,
                    ItemType::CopperPlate,
                    ItemType::Plate,
                    ItemType::Coal,
                    ItemType::Wood,
                    ItemType::CopperOre,
                    ItemType::Ore,
                ];
                for it in priority {
                    if silo.take_item(it, 1) > 0 {
                        return Some(it);
                    }
                }
            }
        }
        return None;
    }

    // 5b) Estación Logística de Camiones (`Depot`)
    if let Some(did) = w.depot_at(sx, sy) {
        if let Some(dep) = w.depots.get_mut(did) {
            if let Some(target) = filter {
                if dep.storage.take(target, 1) > 0 {
                    return Some(target);
                }
            } else {
                for it in ItemType::ALL {
                    if dep.storage.take(it, 1) > 0 {
                        return Some(it);
                    }
                }
            }
        }
        return None;
    }

    // 6) Splitter con ítem retenido
    if let Some(spid) = w.splitter_at(sx, sy) {
        if let Some(sp) = w.splitters.get_mut(spid) {
            if let Some(it) = sp.buffer {
                if ok(filter, it) {
                    sp.buffer = None;
                    return Some(it);
                }
            }
        }
    }

    None
}

fn try_deliver_to_machine(
    w: &mut World,
    tx: i32,
    ty: i32,
    incoming_dir: Dir,
    item: ItemType,
) -> bool {
    if w.belt_at(tx, ty).is_some() {
        return false;
    }
    try_accept_item(w, tx, ty, incoming_dir, item)
}

/// Devuelve las 2 celdas externas inmediatamente delante de la cara frontal de una máquina `2×2`
/// (`Fundición 2×2` o `Ensambladora Mk.1 2×2`).
pub fn smelter_output_cells(anchor: Position, dir: Dir) -> [(i32, i32); 2] {
    let ax = anchor.x;
    let ay = anchor.y;
    match dir {
        Dir::East => [(ax + 2, ay), (ax + 2, ay + 1)],
        Dir::South => [(ax + 1, ay + 2), (ax, ay + 2)],
        Dir::West => [(ax - 1, ay + 1), (ax - 1, ay)],
        Dir::North => [(ax, ay - 1), (ax + 1, ay - 1)],
    }
}

/// Devuelve todas las celdas externas de salida frente a cualquier máquina de huella `fp` (`2×2`, `3×3`, `4×4`).
pub fn machine_output_cells(
    anchor: Position,
    fp: Footprint,
    dir: Dir,
    out: &mut [(i32, i32); 4],
) -> usize {
    let w = fp.w.min(4) as i32;
    let h = fp.h.min(4) as i32;
    let ax = anchor.x;
    let ay = anchor.y;
    match dir {
        Dir::East => {
            for i in 0..h {
                out[i as usize] = (ax + w, ay + i);
            }
            h as usize
        }
        Dir::South => {
            for i in 0..w {
                out[i as usize] = (ax + (w - 1 - i), ay + h);
            }
            w as usize
        }
        Dir::West => {
            for i in 0..h {
                out[i as usize] = (ax - 1, ay + (h - 1 - i));
            }
            h as usize
        }
        Dir::North => {
            for i in 0..w {
                out[i as usize] = (ax + i, ay - 1);
            }
            w as usize
        }
    }
}

/// Los mineros extraen mineral (`Ore` o `CopperOre`) según la veta geológica bajo su cabezal.
pub fn miner_system(w: &mut World, dt: f32) {
    miner_system_observed(w, dt, &mut |_| {});
}
pub(crate) fn miner_system_observed(
    w: &mut World,
    dt: f32,
    observe: &mut impl FnMut(BeltTransfer),
) {
    let miners: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.miners.get(id).map(|_| (pos, id)))
        .collect();

    for (pos, id) in miners {
        let Some(mut miner) = w.miners.get(id).copied() else {
            continue;
        };

        if w.vein_stock.get(&(pos.x, pos.y)) == Some(&0) {
            continue;
        }
        let produced_item = if w.require_veins {
            match w.resource_at(pos.x, pos.y) {
                Some(res) => {
                    miner.output = res;
                    res
                }
                None => continue,
            }
        } else {
            w.resource_at(pos.x, pos.y).unwrap_or(miner.output)
        };

        if !w.entity_can_operate(id) {
            w.miners.insert(id, miner);
            continue;
        }

        miner.timer = (miner.timer + dt).min(miner.interval);
        if miner.timer >= miner.interval {
            let (dx, dy) = miner.dir.delta();
            if try_accept_item(w, pos.x + dx, pos.y + dy, miner.dir, produced_item) {
                observe_belt_delivery(
                    w,
                    id,
                    pos.x + dx,
                    pos.y + dy,
                    miner.dir,
                    produced_item,
                    observe,
                );
                if w.resource_at(pos.x, pos.y).is_some() {
                    w.extract_vein_unit(pos.x, pos.y);
                }
                miner.timer = 0.0;
            }
        }
        w.miners.insert(id, miner);
    }
}

/// Las Fundiciones 2×2 transforman `1 Ore -> 1 Plate` o `1 CopperOre -> 1 CopperPlate`
/// y reparten las placas producidas entre sus 2 puertos frontales.
pub fn smelter_system(w: &mut World, dt: f32) {
    smelter_system_observed(w, dt, &mut |_| {});
}
pub(crate) fn smelter_system_observed(
    w: &mut World,
    dt: f32,
    observe: &mut impl FnMut(BeltTransfer),
) {
    let smelters: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.smelters.get(id).map(|_| (pos, id)))
        .collect();

    for (anchor, id) in smelters {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        let Some(mut sm) = w.smelters.get(id).copied() else {
            continue;
        };

        if sm.active_ore.is_none() && sm.input_ore > 0 {
            sm.active_ore = Some(match sm.mode {
                SmelterMode::Copper => ItemType::CopperOre,
                SmelterMode::Auto | SmelterMode::Iron => ItemType::Ore,
            });
        }

        // 1) Producir placa si hay mineral en tolva, espacio de salida y energía en red
        let powered = w.entity_can_operate(id);
        if powered && sm.input_ore > 0 && sm.output_plates < SMELTER_MAX_OUTPUT {
            sm.timer += dt;
            while sm.input_ore > 0
                && sm.output_plates < SMELTER_MAX_OUTPUT
                && sm.timer >= sm.craft_time
            {
                sm.timer -= sm.craft_time;
                sm.input_ore -= 1;
                sm.output_plates += 1;
            }
        } else if sm.input_ore == 0 {
            sm.timer = 0.0;
        }

        // 2) Intentar expulsar placas por los 2 puertos frontales
        let out_item = sm.current_output_item();
        if sm.output_plates > 0 {
            let outs = smelter_output_cells(anchor, sm.dir);
            for attempt in 0..2u8 {
                if sm.output_plates == 0 {
                    break;
                }
                let port = ((sm.out_toggle + attempt) & 1) as usize;
                let (tx, ty) = outs[port];
                if try_accept_item(w, tx, ty, sm.dir, out_item) {
                    observe_belt_delivery(w, id, tx, ty, sm.dir, out_item, observe);
                    sm.output_plates -= 1;
                    sm.out_toggle = ((port as u8) + 1) & 1;
                }
            }
        }

        // En modo Auto, al vaciarse por completo queda lista para aceptar cualquier mineral nuevo
        if sm.mode == SmelterMode::Auto
            && sm.input_ore == 0
            && sm.output_plates == 0
            && sm.timer <= 0.0001
        {
            sm.active_ore = None;
        }

        w.smelters.insert(id, sm);
    }
}

/// Las Ensambladoras Industriales procesan recetas multi-insumo data-driven (`RecipeDef`)
/// y expulsan el producto terminado por sus bocas frontales.
pub fn assembler_system(w: &mut World, dt: f32) {
    assembler_system_observed(w, dt, &mut |_| {});
}
pub(crate) fn assembler_system_observed(
    w: &mut World,
    dt: f32,
    observe: &mut impl FnMut(BeltTransfer),
) {
    let assemblers: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.assemblers.get(id).map(|_| (pos, id)))
        .collect();

    for (anchor, id) in assemblers {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        let Some(mut asm) = w.assemblers.get(id).copied() else {
            continue;
        };
        let def = asm.recipe.def();
        let req_a = def.inputs.first().map(|x| x.1).unwrap_or(0);
        let req_b = def.inputs.get(1).map(|x| x.1).unwrap_or(0);
        let req_c = def.inputs.get(2).map(|x| x.1).unwrap_or(0);
        let (out_item, out_batch) = def.output;

        let has_inputs = asm.in_a >= req_a && asm.in_b >= req_b && asm.in_c >= req_c;
        let powered = w.entity_can_operate(id);
        if powered && has_inputs && asm.out_count.saturating_add(out_batch) <= ASSEMBLER_MAX_OUTPUT
        {
            asm.timer += dt * asm.speed_multiplier();
            while asm.in_a >= req_a
                && asm.in_b >= req_b
                && asm.in_c >= req_c
                && asm.out_count.saturating_add(out_batch) <= ASSEMBLER_MAX_OUTPUT
                && asm.timer >= def.craft_time
            {
                asm.timer -= def.craft_time;
                asm.in_a -= req_a;
                asm.in_b -= req_b;
                asm.in_c -= req_c;
                asm.out_count += out_batch;
            }
        } else if !has_inputs {
            asm.timer = 0.0;
        }

        if asm.out_count > 0 {
            let mut ports = [(0i32, 0i32); 4];
            let port_cnt = machine_output_cells(anchor, asm.footprint(), asm.dir, &mut ports);
            if port_cnt > 0 {
                for attempt in 0..port_cnt {
                    if asm.out_count == 0 {
                        break;
                    }
                    let p_idx = ((asm.out_toggle as usize) + attempt) % port_cnt;
                    let (tx, ty) = ports[p_idx];
                    if try_accept_item(w, tx, ty, asm.dir, out_item) {
                        observe_belt_delivery(w, id, tx, ty, asm.dir, out_item, observe);
                        asm.out_count -= 1;
                        asm.out_toggle = ((p_idx + 1) % port_cnt) as u8;
                    }
                }
            }
        }

        w.assemblers.insert(id, asm);
    }
}

/// Investigación en 2 Etapas (Fase 2B.2):
/// - Etapa 1: Núcleo integrado en la cápsula `EV-07` (`w.pod_lab`, `1.5 s/módulo`).
/// - Etapa 2: Laboratorios Modulares `2×2` (`w.labs`, `1.0 s/módulo` en paralelo).
pub fn research_system(w: &mut World, dt: f32) {
    if w.research
        .active_tech
        .map_or(false, |t| !w.research.can_research(t))
    {
        w.research.active_tech = None;
        w.pod_lab.timer = 0.0;
    }
    // 1) Núcleo de análisis en EV-07 (requiere selección explícita y energía)
    if w.ev07_can_operate() && w.research.active_tech.is_some() && w.pod_lab.modules > 0 {
        w.pod_lab.timer += dt;
        while w.research.active_tech.is_some()
            && w.pod_lab.modules > 0
            && w.pod_lab.timer >= POD_RESEARCH_TIME
        {
            w.pod_lab.timer -= POD_RESEARCH_TIME;
            w.pod_lab.modules -= 1;
            w.advance_research_point();
        }
        if w.pod_lab.modules == 0 || w.research.active_tech.is_none() {
            w.pod_lab.timer = 0.0;
        }
    } else if w.pod_lab.modules == 0 || w.research.active_tech.is_none() {
        w.pod_lab.timer = 0.0;
    }

    // 2) Laboratorios Modulares 2×2 en orden espacial determinista
    let labs: Vec<EntityId> = w
        .spatial_entries()
        .filter_map(|(_pos, id)| w.labs.get(id).map(|_| id))
        .collect();

    for id in labs {
        let Some(mut lab) = w.labs.get(id).copied() else {
            continue;
        };
        if lab.project.map_or(false, |t| !w.research.can_research(t)) {
            lab.project = None;
            lab.timer = 0.0;
            w.labs.insert(id, lab);
            continue;
        }
        if !w.entity_can_operate(id) {
            continue;
        }
        if let Some(tech) = lab.project {
            if !w.research.can_research(tech) {
                lab.project = None;
                lab.timer = 0.0;
            } else if lab.modules > 0 {
                let rt = lab.research_time.max(0.1);
                lab.timer += dt;
                while lab.timer >= rt && lab.modules > 0 && w.research.can_research(tech) {
                    lab.timer -= rt;
                    lab.modules -= 1;
                    w.research.contribute(tech);
                    w.sync_tech_effects();
                }
                if !w.research.can_research(tech) {
                    lab.project = None;
                    lab.timer = 0.0;
                } else if lab.modules == 0 {
                    lab.timer = 0.0;
                }
            } else {
                lab.timer = 0.0;
            }
        } else {
            lab.timer = 0.0;
        }
        w.labs.insert(id, lab);
    }
}

/// Los Splitters direccionales 1×1 reparten su item almacenado en orden *round-robin*
/// entre `[izquierda, frente, derecha]`, o desvían selectivamente según `filter_left`.
pub fn splitter_system(w: &mut World) {
    let splitters: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.splitters.get(id).map(|_| (pos, id)))
        .collect();

    for (pos, id) in splitters {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        let Some(mut sp) = w.splitters.get(id).copied() else {
            continue;
        };
        let Some(item) = sp.buffer else {
            continue;
        };

        if let Some(f_item) = sp.filter_left {
            if item == f_item {
                let out_dir = sp.dir.ccw();
                let (dx, dy) = out_dir.delta();
                if try_accept_item(w, pos.x + dx, pos.y + dy, out_dir, item) {
                    sp.buffer = None;
                }
            } else {
                let non_filtered = [sp.dir, sp.dir.cw()];
                for step in 0..2usize {
                    let idx = ((sp.rr_index as usize) + step) % 2;
                    let out_dir = non_filtered[idx];
                    let (dx, dy) = out_dir.delta();
                    if try_accept_item(w, pos.x + dx, pos.y + dy, out_dir, item) {
                        sp.buffer = None;
                        sp.rr_index = ((idx + 1) % 2) as u8;
                        break;
                    }
                }
            }
        } else {
            let candidates = [sp.dir.ccw(), sp.dir, sp.dir.cw()];
            for step in 0..3usize {
                let idx = ((sp.rr_index as usize) + step) % 3;
                let out_dir = candidates[idx];
                let (dx, dy) = out_dir.delta();
                if try_accept_item(w, pos.x + dx, pos.y + dy, out_dir, item) {
                    sp.buffer = None;
                    sp.rr_index = ((idx + 1) % 3) as u8;
                    break;
                }
            }
        }

        w.splitters.insert(id, sp);
    }
}

/// Procesa todas las bocas de Cinta Subterránea de forma determinista.
pub fn underground_system(w: &mut World, dt: f32) {
    let entries: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.undergrounds.get(id).map(|_| (pos, id)))
        .collect();

    for &(pos, id) in &entries {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        let Some(mut ug) = w.undergrounds.get(id).copied() else {
            continue;
        };
        if !ug.is_exit {
            continue;
        }
        if let Some(item) = ug.item {
            if ug.progress < 1.0 {
                ug.progress = (ug.progress + BELT_SPEED * dt).min(1.0);
            }
            if ug.progress >= 1.0 {
                let (dx, dy) = ug.dir.delta();
                if try_accept_item(w, pos.x + dx, pos.y + dy, ug.dir, item) {
                    ug.item = None;
                    ug.progress = 0.0;
                }
            }
            w.undergrounds.insert(id, ug);
        }
    }

    for &(pos, id) in &entries {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        let Some(mut ug) = w.undergrounds.get(id).copied() else {
            continue;
        };
        if ug.is_exit {
            continue;
        }
        if let Some(item) = ug.item {
            if ug.progress < 1.0 {
                ug.progress = (ug.progress + BELT_SPEED * dt).min(1.0);
            }
            if ug.progress >= 1.0 {
                if let Some((exit_id, _dist)) = w.find_underground_exit(pos, ug.dir) {
                    let can_send = w
                        .undergrounds
                        .get(exit_id)
                        .map(|ex| ex.item.is_none())
                        .unwrap_or(false);
                    if can_send {
                        if let Some(ex) = w.undergrounds.get_mut(exit_id) {
                            ex.item = Some(item);
                            ex.progress = 0.0;
                        }
                        ug.item = None;
                        ug.progress = 0.0;
                    }
                }
            }
            w.undergrounds.insert(id, ug);
        }
    }
}

/// Procesa todos los Brazos Insertadores 3D (`pos - dir` -> giro `180°` -> `pos + dir`) con soporte de filtro.
pub fn inserter_system(w: &mut World, dt: f32) {
    let inserters: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.inserters.get(id).map(|_| (pos, id)))
        .collect();

    for (pos, id) in inserters {
        if !w.entity_can_operate(id) {
            continue;
        }
        let Some(mut ins) = w.inserters.get(id).copied() else {
            continue;
        };
        let (dx, dy) = ins.dir.delta();

        if let Some(item) = ins.held {
            ins.swing = (ins.swing + ins.speed * dt).min(1.0);
            if ins.swing >= 1.0
                && try_accept_from_inserter(w, pos.x + dx, pos.y + dy, ins.dir, item)
            {
                ins.held = None;
            }
        } else {
            ins.swing = (ins.swing - ins.speed * 1.45 * dt).max(0.0);
            if ins.swing <= 0.001 {
                if let Some(picked) = try_extract_item(w, pos.x - dx, pos.y - dy, ins.filter) {
                    ins.held = Some(picked);
                    ins.swing = 0.0;
                }
            }
        }

        w.inserters.insert(id, ins);
    }
}

/// Las cintas avanzan sus items y los transfieren de forma 100% determinista.
pub fn belt_system(w: &mut World, dt: f32) {
    let belt_cells: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.belts.get(id).map(|_| (pos, id)))
        .collect();

    let mut ready: BTreeMap<(i32, i32), (EntityId, Dir, ItemType)> = BTreeMap::new();
    let mut empty_worklist: VecDeque<(i32, i32)> = VecDeque::new();
    let mut queued_empty: BTreeSet<(i32, i32)> = BTreeSet::new();

    for &(pos, id) in &belt_cells {
        if w.disabled_entities.contains(&id) {
            continue;
        }
        if let Some(belt) = w.belts.get_mut(id) {
            if let Some(item) = belt.item {
                if belt.progress < 1.0 {
                    belt.progress = (belt.progress + BELT_SPEED * dt).min(1.0);
                }
                if belt.progress >= 1.0 {
                    ready.insert((pos.x, pos.y), (id, belt.dir, item));
                }
            } else {
                queued_empty.insert((pos.x, pos.y));
                empty_worklist.push_back((pos.x, pos.y));
            }
        }
    }

    // 2) Entregar a máquinas/silos adyacentes (orden espacial determinista)
    let ready_keys: Vec<(i32, i32)> = ready.keys().copied().collect();
    for coord in ready_keys {
        let Some(&(id, dir, item)) = ready.get(&coord) else {
            continue;
        };
        let (dx, dy) = dir.delta();
        let nx = coord.0 + dx;
        let ny = coord.1 + dy;
        if try_deliver_to_machine(w, nx, ny, dir, item) {
            if let Some(belt) = w.belts.get_mut(id) {
                belt.item = None;
                belt.progress = 0.0;
            }
            ready.remove(&coord);
            if queued_empty.insert(coord) {
                empty_worklist.push_back(coord);
            }
        }
    }

    // 3) Propagación hacia atrás (*downstream-first*)
    while let Some((dx_cell, dy_cell)) = empty_worklist.pop_front() {
        let Some(dst_id) = w.belt_at(dx_cell, dy_cell) else {
            continue;
        };
        let Some(dst_belt) = w.belts.get(dst_id).copied() else {
            continue;
        };
        if dst_belt.item.is_some() {
            continue;
        }

        let priority_sides = [
            dst_belt.dir.opposite(),
            dst_belt.dir.ccw(),
            dst_belt.dir.cw(),
            dst_belt.dir,
        ];

        for side in priority_sides {
            let (sdx, sdy) = side.delta();
            let src_coord = (dx_cell + sdx, dy_cell + sdy);
            let Some(&(src_id, src_dir, item)) = ready.get(&src_coord) else {
                continue;
            };
            let (out_dx, out_dy) = src_dir.delta();
            if (src_coord.0 + out_dx, src_coord.1 + out_dy) != (dx_cell, dy_cell) {
                continue;
            }

            ready.remove(&src_coord);
            if let Some(dst_mut) = w.belts.get_mut(dst_id) {
                dst_mut.item = Some(item);
                dst_mut.progress = 0.0;
            }
            if let Some(src_mut) = w.belts.get_mut(src_id) {
                src_mut.item = None;
                src_mut.progress = 0.0;
            }
            empty_worklist.push_back(src_coord);
            break;
        }
    }

    // 4) Anillos cerrados llenos
    if !ready.is_empty() {
        let mut visited: BTreeSet<(i32, i32)> = BTreeSet::new();
        let candidates: Vec<(i32, i32)> = ready.keys().copied().collect();

        for start in candidates {
            if visited.contains(&start) || !ready.contains_key(&start) {
                continue;
            }
            let mut path: Vec<(i32, i32)> = Vec::new();
            let mut cur = start;

            loop {
                if let Some(pos_in_path) = path.iter().position(|&c| c == cur) {
                    let cycle = &path[pos_in_path..];
                    let snapshot: Vec<((i32, i32), EntityId, Dir, ItemType)> = cycle
                        .iter()
                        .filter_map(|&c| ready.get(&c).map(|&(id, d, it)| (c, id, d, it)))
                        .collect();

                    if snapshot.len() == cycle.len() && snapshot.len() >= 2 {
                        let n = snapshot.len();
                        for i in 0..n {
                            let (_src_c, _src_id, _src_dir, item) = snapshot[i];
                            let (_dst_c, dst_id, _dst_dir, _) = snapshot[(i + 1) % n];
                            if let Some(b) = w.belts.get_mut(dst_id) {
                                b.item = Some(item);
                                b.progress = 0.0;
                            }
                        }
                        for &(c, _, _, _) in &snapshot {
                            ready.remove(&c);
                        }
                    }
                    break;
                }

                if visited.contains(&cur) {
                    break;
                }
                let Some(&(_id, dir, _item)) = ready.get(&cur) else {
                    break;
                };
                path.push(cur);
                let (dx, dy) = dir.delta();
                cur = (cur.0 + dx, cur.1 + dy);
            }

            for c in path {
                visited.insert(c);
            }
        }
    }
}

/// Punto exterior de estacionamiento frente a la rampa de una Estación `2×2`.
#[inline]
pub fn depot_dock_cell(anchor: Position, dir: Dir) -> (i32, i32) {
    match dir {
        Dir::East => (anchor.x + 3, anchor.y),
        Dir::South => (anchor.x + 1, anchor.y + 3),
        Dir::West => (anchor.x - 2, anchor.y + 1),
        Dir::North => (anchor.x, anchor.y - 2),
    }
}

#[inline]
fn lerp_angle_det(cur: f32, target: f32, t: f32) -> f32 {
    let mut diff = (target - cur) % std::f32::consts::TAU;
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    } else if diff < -std::f32::consts::PI {
        diff += std::f32::consts::TAU;
    }
    cur + diff * t.clamp(0.0, 1.0)
}

/// Sistema determinista de Estaciones de Carga (`Depot`) y Camiones Autónomos 6×6 (`CargoTruck`, Fase 4A).
pub fn depot_and_truck_system(w: &mut World, dt: f32) {
    // 1) Estaciones en modo `Receive` expulsan carga hacia las 2 cintas frontales
    let depots_list: Vec<(Position, EntityId)> = w
        .spatial_entries()
        .filter_map(|(pos, id)| w.depots.get(id).map(|_| (pos, id)))
        .collect();

    for &(pos, did) in &depots_list {
        if w.disabled_entities.contains(&did) {
            continue;
        }
        let Some(dep_snap) = w.depots.get(did).copied() else {
            continue;
        };
        if dep_snap.role != DepotRole::Receive || dep_snap.storage.is_empty() {
            continue;
        }
        let front_cells = smelter_output_cells(pos, dep_snap.dir);
        for (ox, oy) in front_cells {
            let Some(bid) = w.belt_at(ox, oy) else {
                continue;
            };
            let can_push = w.belts.get(bid).map_or(false, |b| {
                b.item.is_none() && b.dir != dep_snap.dir.opposite()
            });
            if !can_push {
                continue;
            }
            let picked = if let Some(dep_mut) = w.depots.get_mut(did) {
                if let Some(flt) = dep_mut.filter {
                    if dep_mut.storage.take(flt, 1) > 0 {
                        Some(flt)
                    } else {
                        None
                    }
                } else {
                    let mut got = None;
                    for it in ItemType::ALL {
                        if dep_mut.storage.take(it, 1) > 0 {
                            got = Some(it);
                            break;
                        }
                    }
                    got
                }
            } else {
                None
            };
            if let Some(item) = picked {
                if let Some(b_mut) = w.belts.get_mut(bid) {
                    b_mut.item = Some(item);
                    b_mut.progress = 0.0;
                }
            }
        }
    }

    // 2) Sincronizar flota: cada Estación `Send` con `target_depot` válido mantiene 1 `CargoTruck` activo
    let mut valid_routes: std::collections::BTreeMap<EntityId, (Position, Dir, EntityId)> =
        std::collections::BTreeMap::new();
    for &(pos, did) in &depots_list {
        if let Some(dep) = w.depots.get(did) {
            if dep.role == DepotRole::Send {
                if let Some(tid) = dep.target_depot {
                    if tid != did && w.depots.get(tid).is_some() {
                        valid_routes.insert(did, (pos, dep.dir, tid));
                    }
                }
            }
        }
    }

    let existing_trucks: Vec<EntityId> = w.trucks.iter().map(|(tid, _)| tid).collect();
    let mut covered_homes: std::collections::BTreeSet<EntityId> = std::collections::BTreeSet::new();
    for tid in existing_trucks {
        let keep = if let Some(tr) = w.trucks.get(tid) {
            match valid_routes.get(&tr.home_depot) {
                Some(&(_, _, expected_dst))
                    if expected_dst == tr.target_depot
                        && !covered_homes.contains(&tr.home_depot) =>
                {
                    covered_homes.insert(tr.home_depot);
                    true
                }
                _ => false,
            }
        } else {
            false
        };
        if !keep {
            if let Some(tr) = w.trucks.remove(tid) {
                for it in ItemType::ALL {
                    let c = tr.cargo.get(it);
                    if c > 0 {
                        if let Some(hd) = w.depots.get_mut(tr.home_depot) {
                            hd.storage.add(it, c);
                        } else {
                            w.backpack.add(it, c);
                        }
                    }
                }
            }
            w.entities.free(tid);
        }
    }

    for (&home_id, &(_home_pos, home_dir, dst_id)) in &valid_routes {
        if !covered_homes.contains(&home_id) {
            let Some((dx, dy)) = w.truck_dock(home_id) else {
                continue;
            };
            let tid = w.entities.alloc();
            let yaw = match home_dir {
                Dir::East => 0.0,
                Dir::South => std::f32::consts::FRAC_PI_2,
                Dir::West => std::f32::consts::PI,
                Dir::North => -std::f32::consts::FRAC_PI_2,
            };
            w.trucks.insert(
                tid,
                CargoTruck {
                    home_depot: home_id,
                    target_depot: dst_id,
                    state: TruckState::Loading,
                    x: dx as f32 + 0.5,
                    y: dy as f32 + 0.5,
                    yaw,
                    wait_timer: 0.0,
                    wheel_spin: 0.0,
                    on_highway: w.has_slab(dx, dy),
                    cargo: ItemBag::default(),
                    waypoints: Vec::new(),
                    wp_index: 0,
                },
            );
        }
    }

    // 3) Avanzar estado y movimiento continuo de cada `CargoTruck`
    let truck_ids: Vec<EntityId> = w.trucks.iter().map(|(tid, _)| tid).collect();
    for tid in truck_ids {
        let Some(mut tr) = w.trucks.remove(tid) else {
            continue;
        };
        if w.disabled_entities.contains(&tr.home_depot)
            || w.disabled_entities.contains(&tr.target_depot)
        {
            w.trucks.insert(tid, tr);
            continue;
        }
        let Some(_home_pos) = w.positions.get(tr.home_depot).copied() else {
            w.entities.free(tid);
            continue;
        };
        let Some(_dst_pos) = w.positions.get(tr.target_depot).copied() else {
            w.entities.free(tid);
            continue;
        };
        let dst_filter = w.depots.get(tr.target_depot).and_then(|d| d.filter);

        match tr.state {
            TruckState::Loading => {
                tr.wait_timer += dt;
                if let Some(hd) = w.depots.get_mut(tr.home_depot) {
                    for it in ItemType::ALL {
                        if dst_filter.map_or(false, |f| f != it) {
                            let n = tr
                                .cargo
                                .take(it, DEPOT_MAX_ITEMS.saturating_sub(hd.storage.total()));
                            hd.storage.add(it, n);
                        }
                    }
                    let room = TRUCK_CAPACITY.saturating_sub(tr.cargo.total());
                    if room > 0 {
                        let effective_flt = hd.filter.or(dst_filter);
                        if let Some(flt) = effective_flt {
                            if dst_filter.map_or(true, |df| df == flt) {
                                let got = hd.storage.take(flt, room);
                                tr.cargo.add(flt, got);
                            }
                        } else {
                            let mut rem = room;
                            for it in ItemType::ALL {
                                if rem == 0 {
                                    break;
                                }
                                let got = hd.storage.take(it, rem);
                                tr.cargo.add(it, got);
                                rem -= got;
                            }
                        }
                    }
                }
                let ready_to_go = tr.cargo.total() > 0 && tr.wait_timer >= 1.0;
                if ready_to_go {
                    let start_c = (tr.x.floor() as i32, tr.y.floor() as i32);
                    let Some(goal_c) = w.truck_dock(tr.target_depot) else {
                        w.trucks.insert(tid, tr);
                        continue;
                    };
                    tr.waypoints = w.compute_truck_route(start_c, goal_c);
                    tr.wp_index = 0;
                    tr.wait_timer = 0.0;
                    if !tr.waypoints.is_empty() || start_c == goal_c {
                        tr.state = TruckState::ToTarget;
                    }
                }
            }
            TruckState::ToTarget | TruckState::Returning => {
                let Some(goal) = w.truck_dock(if tr.state == TruckState::ToTarget {
                    tr.target_depot
                } else {
                    tr.home_depot
                }) else {
                    w.trucks.insert(tid, tr);
                    continue;
                };
                let blocked = tr.waypoints.iter().skip(tr.wp_index).any(|&(x, y)| {
                    w.is_occupied(x.floor() as i32, y.floor() as i32)
                        || w.prop_at_cell(x.floor() as i32, y.floor() as i32).is_some()
                });
                if blocked || tr.waypoints.is_empty() {
                    tr.wait_timer += dt;
                    if tr.wait_timer < 1.0 {
                        w.trucks.insert(tid, tr);
                        continue;
                    }
                    if tr.wait_timer >= 1.0 {
                        tr.waypoints =
                            w.compute_truck_route((tr.x.floor() as i32, tr.y.floor() as i32), goal);
                        tr.wp_index = 0;
                        tr.wait_timer = 0.0;
                    }
                    if tr.waypoints.is_empty() && (tr.x.floor() as i32, tr.y.floor() as i32) != goal
                    {
                        w.trucks.insert(tid, tr);
                        continue;
                    }
                }
                let gx = tr.x.floor() as i32;
                let gy = tr.y.floor() as i32;
                tr.on_highway = w.has_slab(gx, gy);
                let speed = if tr.on_highway { 8.0 } else { 5.6 };
                let mut budget = speed * dt;

                while budget > 1e-4 && tr.wp_index < tr.waypoints.len() {
                    let (wx, wy) = tr.waypoints[tr.wp_index];
                    let dx = wx - tr.x;
                    let dy = wy - tr.y;
                    let dist = (dx * dx + dy * dy).sqrt();
                    if dist <= budget + 0.02 {
                        tr.x = wx;
                        tr.y = wy;
                        budget = (budget - dist).max(0.0);
                        tr.wheel_spin =
                            (tr.wheel_spin + dist * 2.5).rem_euclid(std::f32::consts::TAU);
                        tr.wp_index += 1;
                    } else {
                        let step = budget / dist;
                        tr.x += dx * step;
                        tr.y += dy * step;
                        let target_yaw = dy.atan2(dx);
                        tr.yaw = lerp_angle_det(tr.yaw, target_yaw, (dt * 10.0).min(1.0));
                        tr.wheel_spin =
                            (tr.wheel_spin + budget * 2.5).rem_euclid(std::f32::consts::TAU);
                        budget = 0.0;
                    }
                }

                if tr.wp_index >= tr.waypoints.len() {
                    tr.wait_timer = 0.0;
                    tr.state = if tr.state == TruckState::ToTarget {
                        TruckState::Unloading
                    } else {
                        TruckState::Loading
                    };
                }
            }
            TruckState::Unloading => {
                tr.wait_timer += dt;
                if let Some(dd) = w.depots.get_mut(tr.target_depot) {
                    let mut free_cap = DEPOT_MAX_ITEMS.saturating_sub(dd.storage.total());
                    if free_cap > 0 {
                        for it in ItemType::ALL {
                            if free_cap == 0 {
                                break;
                            }
                            if dd.filter.map_or(false, |f| f != it) {
                                continue;
                            }
                            let got = tr.cargo.take(it, free_cap);
                            if got > 0 {
                                dd.storage.add(it, got);
                                free_cap -= got;
                            }
                        }
                    }
                }
                // Si quedaron ítems rechazados por un cambio de filtro en destino, regresa a casa con ellos;
                // si destino está lleno de ítems aceptados, espera pacientemente como en Factorio/OpenTTD.
                let only_rejected_left =
                    !tr.cargo.is_empty() && dst_filter.map_or(false, |df| tr.cargo.get(df) == 0);
                if (tr.cargo.is_empty() || only_rejected_left) && tr.wait_timer >= 0.55 {
                    let start_c = (tr.x.floor() as i32, tr.y.floor() as i32);
                    let Some(goal_c) = w.truck_dock(tr.home_depot) else {
                        w.trucks.insert(tid, tr);
                        continue;
                    };
                    tr.waypoints = w.compute_truck_route(start_c, goal_c);
                    tr.wp_index = 0;
                    tr.wait_timer = 0.0;
                    if !tr.waypoints.is_empty() || start_c == goal_c {
                        tr.state = TruckState::Returning;
                    }
                }
            }
        }

        w.trucks.insert(tid, tr);
    }
}
