//! World: crafting responsibility.
use super::*;

impl World {
    // ---- Investigación Tecnológica (EV-07 + Laboratorios Modulares) y Mejora Mk.2 ----

    /// Sincroniza efectos globales permanentes cuando se desbloquean tecnologías.
    pub fn sync_tech_effects(&mut self) {
        if self.research.is_unlocked(TechId::LogisticNetwork) {
            self.logistic_network_unlocked = true;
        }
    }

    /// Registra `1` punto de análisis (`Módulo Mk.1` consumido) y aplica los efectos de desbloqueo.
    pub fn advance_research_point(&mut self) -> Option<TechId> {
        let unlocked = self.research.add_research_point();
        self.sync_tech_effects();
        unlocked
    }

    /// Carga `Módulos de Telemetría Mk.1` desde la Mochila del Ingeniero directamente a la cápsula `EV-07`.
    pub fn deposit_backpack_to_pod(&mut self) -> u32 {
        let free = LAB_MAX_MODULES.saturating_sub(self.pod_lab.modules) as u32;
        if free == 0 {
            return 0;
        }
        let got = self.backpack.take(ItemType::Circuit, free);
        self.pod_lab.modules = self.pod_lab.modules.saturating_add(got as u8);
        got
    }

    /// Carga `Módulos de Telemetría Mk.1` desde la Mochila del Ingeniero hacia un `Laboratorio Modular 2×2`.
    pub fn deposit_backpack_to_lab(&mut self, id: EntityId) -> u32 {
        let Some(lab) = self.labs.get(id).copied() else {
            return 0;
        };
        let free = LAB_MAX_MODULES.saturating_sub(lab.modules) as u32;
        if free == 0 {
            return 0;
        }
        let got = self.backpack.take(ItemType::Circuit, free);
        if got > 0 {
            if let Some(lm) = self.labs.get_mut(id) {
                lm.modules = lm.modules.saturating_add(got as u8);
            }
        }
        got
    }

    /// Reclama todo el contenido restante de la Bodega de Emergencia de `EV-07` hacia la Mochila del Ingeniero.
    pub fn claim_pod_cargo(&mut self) -> u32 {
        let mut total = 0u32;
        for it in ItemType::ALL {
            let c = self.pod_cargo.get(it);
            if c > 0 {
                self.pod_cargo.set(it, 0);
                self.backpack.add(it, c);
                total = total.saturating_add(c);
            }
        }
        total
    }

    /// Cuántas unidades de `recipe` puede encolar ahora mismo el Pionero con sus recursos disponibles.
    pub fn max_hand_craftable(&self, recipe: HandRecipeId) -> u32 {
        let def = recipe.def();
        let mut max_n = u32::MAX;
        for &(it, amt) in def.inputs {
            if amt == 0 {
                continue;
            }
            let avail = self.available_for_build(it);
            max_n = max_n.min(avail / (amt as u32));
        }
        if max_n == u32::MAX {
            0
        } else {
            max_n
        }
    }

    /// Planifica de forma transaccional: reserva materias primas y crea pasos previos reales.
    pub(in crate::world) fn smart_plan(
        &self,
        recipe: HandRecipeId,
    ) -> Option<(ItemBag, Vec<HandCraftJob>)> {
        fn need(
            it: ItemType,
            n: u32,
            stock: &mut ItemBag,
            made: &mut ItemBag,
            used: &mut ItemBag,
            jobs: &mut Vec<HandCraftJob>,
            depth: u8,
        ) -> Option<()> {
            if depth > 8 {
                return None;
            }
            let n = n - made.take(it, n);
            let got = stock.take(it, n);
            used.add(it, got);
            let mut missing = n - got;
            while missing > 0 {
                let r = (0..6)
                    .filter_map(HandRecipeId::from_index)
                    .find(|r| r.def().output.0 == it)?;
                for &(input, amount) in r.def().inputs {
                    need(input, amount as u32, stock, made, used, jobs, depth + 1)?;
                }
                jobs.push(HandCraftJob {
                    recipe: r,
                    count: 1,
                    is_intermediate: true,
                    staged: true,
                });
                made.add(it, r.def().output.1 as u32);
                missing -= made.take(it, missing);
            }
            Some(())
        }
        let mut stock = ItemBag::new();
        for it in ItemType::ALL {
            stock.set(it, self.available_for_build(it));
        }
        let mut made = ItemBag::new();
        let mut used = ItemBag::new();
        let mut jobs = Vec::new();
        for &(it, n) in recipe.def().inputs {
            need(it, n as u32, &mut stock, &mut made, &mut used, &mut jobs, 0)?;
        }
        jobs.push(HandCraftJob {
            recipe,
            count: 1,
            is_intermediate: false,
            staged: true,
        });
        Some((used, jobs))
    }
    pub fn max_smart_craftable(&self, recipe: HandRecipeId) -> u32 {
        // La interfaz ofrece una creación por clic, sin cantidades ambiguas.
        u32::from(self.smart_plan(recipe).is_some())
    }
    pub fn enqueue_hand_craft_smart(&mut self, recipe: HandRecipeId, qty: u16) -> u16 {
        self.enqueue_hand_craft_bounded(recipe, qty, usize::MAX)
    }
    /// Same transactional planner, with a caller-supplied queue budget before spending.
    pub fn enqueue_hand_craft_bounded(
        &mut self,
        recipe: HandRecipeId,
        qty: u16,
        max_jobs: usize,
    ) -> u16 {
        let mut done = 0;
        for _ in 0..qty.min(100) {
            let Some((used, jobs)) = self.smart_plan(recipe) else {
                break;
            };
            if self.hand_craft.queue.len().saturating_add(jobs.len()) > max_jobs {
                break;
            }
            for it in ItemType::ALL {
                let n = used.get(it);
                if n > 0 {
                    let ok = self.spend_item(it, n);
                    debug_assert!(ok);
                    self.hand_craft.staging.add(it, n);
                }
            }
            self.hand_craft.queue.extend(jobs);
            done += 1;
        }
        done
    }

    /// Encola hasta `qty` lotes en el Taller Portátil del Pionero, descontando los materiales al instante.
    pub fn enqueue_hand_craft(&mut self, recipe: HandRecipeId, qty: u16) -> u16 {
        if qty == 0 {
            return 0;
        }
        let possible = self.max_hand_craftable(recipe).min(qty as u32) as u16;
        if possible == 0 {
            return 0;
        }
        let def = recipe.def();
        for &(it, amt) in def.inputs {
            let need = (amt as u32) * (possible as u32);
            let ok = self.spend_item(it, need);
            debug_assert!(ok);
        }
        if let Some(last) = self.hand_craft.queue.last_mut() {
            if last.recipe == recipe && !last.staged {
                last.count = last.count.saturating_add(possible);
                return possible;
            }
        }
        self.hand_craft.queue.push(HandCraftJob {
            recipe,
            count: possible,
            is_intermediate: false,
            staged: false,
        });
        possible
    }

    /// Cancela `1` unidad (o todo el lote si `cancel_all` es `true`) en la ranura `slot_idx` de la cola manual,
    /// reembolsando el 100 % de sus materias primas a la Mochila.
    pub fn cancel_hand_craft(&mut self, slot_idx: usize, cancel_all: bool) -> u16 {
        if slot_idx >= self.hand_craft.queue.len() {
            return 0;
        }
        let job = self.hand_craft.queue[slot_idx];
        if job.staged {
            let n = self
                .hand_craft
                .queue
                .iter()
                .filter(|j| j.staged)
                .map(|j| j.count as u32)
                .sum::<u32>();
            self.hand_craft.queue.retain(|j| !j.staged);
            for it in ItemType::ALL {
                self.backpack
                    .add(it, self.hand_craft.staging.take(it, u32::MAX));
            }
            self.hand_craft.timer = 0.0;
            return n.min(u16::MAX as u32) as u16;
        }
        let to_cancel = if cancel_all {
            job.count
        } else {
            1.min(job.count)
        };
        if to_cancel == 0 {
            return 0;
        }
        let def = job.recipe.def();
        for &(it, amt) in def.inputs {
            self.backpack.add(it, (amt as u32) * (to_cancel as u32));
        }
        if to_cancel >= job.count {
            self.hand_craft.queue.remove(slot_idx);
            if slot_idx == 0 {
                self.hand_craft.timer = 0.0;
            }
        } else {
            self.hand_craft.queue[slot_idx].count -= to_cancel;
        }
        to_cancel
    }

    /// Avanza el Taller Portátil del Pionero (`dt` segundos).
    pub fn hand_craft_tick(&mut self, dt: f32) {
        if self.hand_craft.queue.is_empty() || dt <= 0.0 {
            return;
        }
        self.hand_craft.timer += dt;
        while let Some(front) = self.hand_craft.queue.first().copied() {
            let def = front.recipe.def();
            let ct = def.craft_time.max(0.05);
            if self.hand_craft.timer + 1e-6 < ct {
                break;
            }
            self.hand_craft.timer = (self.hand_craft.timer - ct).max(0.0);
            let (out_item, out_cnt) = def.output;
            if front.staged {
                for &(it, n) in def.inputs {
                    self.hand_craft.staging.take(it, n as u32);
                }
            }
            if front.is_intermediate {
                self.hand_craft.staging.add(out_item, out_cnt as u32);
            } else {
                self.backpack.add(out_item, out_cnt as u32);
            }
            self.hand_craft.completed_seq = self.hand_craft.completed_seq.wrapping_add(1);
            self.hand_craft.last_completed = Some((out_item, out_cnt));
            if front.count <= 1 {
                self.hand_craft.queue.remove(0);
                if self.hand_craft.queue.is_empty() {
                    self.hand_craft.timer = 0.0;
                    for it in ItemType::ALL {
                        self.backpack
                            .add(it, self.hand_craft.staging.take(it, u32::MAX));
                    }
                    break;
                }
            } else {
                self.hand_craft.queue[0].count -= 1;
            }
        }
    }

    /// Carga `Carbón Antracita` (o `Xeno-Madera` si no hay carbón) desde la Mochila hacia un `Generador Térmico 2×2`.
    pub fn deposit_backpack_to_generator(&mut self, id: EntityId) -> u32 {
        let Some(gen) = self.coal_generators.get(id).copied() else {
            return 0;
        };
        let free_coal = COAL_GEN_MAX_COAL.saturating_sub(gen.coal) as u32;
        if free_coal > 0 && self.backpack.get(ItemType::Coal) > 0 {
            let got = self.backpack.take(ItemType::Coal, free_coal);
            if got > 0 {
                if let Some(gm) = self.coal_generators.get_mut(id) {
                    gm.coal = gm.coal.saturating_add(got as u8);
                }
                self.refresh_power();
                return got;
            }
        }
        let free_wood = COAL_GEN_MAX_WOOD.saturating_sub(gen.wood) as u32;
        if free_wood > 0 && self.backpack.get(ItemType::Wood) > 0 {
            let got = self.backpack.take(ItemType::Wood, free_wood);
            if got > 0 {
                if let Some(gm) = self.coal_generators.get_mut(id) {
                    gm.wood = gm.wood.saturating_add(got as u8);
                }
                self.refresh_power();
                return got;
            }
        }
        0
    }

    /// Amplía en sitio una Ensambladora `Mk.1 (2×2)` a `Mk.2 (3×3 · 1.5× velocidad)`.
    pub fn upgrade_assembler_mk2(
        &mut self,
        id: EntityId,
        mode: BuildMode,
    ) -> Result<(), PlaceError> {
        let Some(mut asm) = self.assemblers.get(id).copied() else {
            return Ok(());
        };
        if asm.tier >= 2 {
            return Ok(());
        }
        if mode == BuildMode::Cost && !self.research.is_unlocked(TechId::AssemblerMk2) {
            return Err(PlaceError::TechLocked(TechId::AssemblerMk2));
        }
        let Some(anchor) = self.positions.get(id).copied() else {
            return Ok(());
        };
        let fp3 = Footprint::THREE;
        for dy in 0..(fp3.h as i32) {
            for dx in 0..(fp3.w as i32) {
                let cx = anchor.x + dx;
                let cy = anchor.y + dy;
                if is_ev07_cell(cx, cy) {
                    return Err(PlaceError::ReservedByPod);
                }
                if let Some(&occ) = self.spatial.get(&(cx, cy)) {
                    if occ != id {
                        return Err(PlaceError::Occupied(occ));
                    }
                }
            }
        }
        if mode == BuildMode::Cost {
            for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                let available = self.available_for_build(item);
                if available < amount {
                    if item == ItemType::Plate {
                        return Err(PlaceError::InsufficientPlates {
                            needed: amount,
                            available,
                        });
                    } else {
                        return Err(PlaceError::InsufficientResource {
                            item,
                            needed: amount,
                            available,
                        });
                    }
                }
            }
            for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                let ok = self.spend_item(item, amount);
                debug_assert!(ok);
            }
        }
        self.footprints.insert(id, fp3);
        for dy in 0..(fp3.h as i32) {
            for dx in 0..(fp3.w as i32) {
                self.spatial.insert((anchor.x + dx, anchor.y + dy), id);
            }
        }
        asm.tier = 2;
        self.assemblers.insert(id, asm);
        Ok(())
    }
}
