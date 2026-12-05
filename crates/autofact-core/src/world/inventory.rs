//! World: inventory responsibility.
use super::*;

impl World {
    // ---- Sistema de construcción unificado + Economía Progresiva (Mochila -> Red de Silos) ----

    /// Suma determinista de cualquier `ItemType` almacenado en todos los Silos del mapa.
    pub fn total_item_in_silos(&self, item: ItemType) -> u32 {
        let mut sum = 0u32;
        for &id in self.anchors.values() {
            if let Some(s) = self.silos.get(id) {
                sum = sum.saturating_add(s.count_of(item));
            }
        }
        sum
    }

    /// Suma determinista de todas las Placas de Hierro en Silos.
    pub fn total_plates_in_silos(&self) -> u32 {
        self.total_item_in_silos(ItemType::Plate)
    }

    /// Suma determinista de todo el Mineral de Hierro en Silos.
    pub fn total_ore_in_silos(&self) -> u32 {
        self.total_item_in_silos(ItemType::Ore)
    }

    /// Cantidad de `item` disponible para construir ahora mismo:
    /// - Siempre incluye la **Mochila del Ingeniero** (`self.backpack`).
    /// - Si `logistic_network_unlocked == true`, suma además todos los Silos del mapa.
    pub fn available_for_build(&self, item: ItemType) -> u32 {
        let bag = self.backpack.get(item);
        if self.logistic_network_unlocked {
            bag.saturating_add(self.total_item_in_silos(item))
        } else {
            bag
        }
    }

    /// Descuenta `amount` de `item` (primero de `backpack`, y si `logistic_network_unlocked`, del resto de Silos).
    pub fn spend_item(&mut self, item: ItemType, amount: u32) -> bool {
        if amount == 0 {
            return true;
        }
        if self.available_for_build(item) < amount {
            return false;
        }
        let from_bag = self.backpack.take(item, amount);
        let mut rem = amount - from_bag;
        if rem > 0 && self.logistic_network_unlocked {
            let silo_ids: Vec<EntityId> = self
                .anchors
                .values()
                .copied()
                .filter(|&id| self.silos.get(id).is_some())
                .collect();
            for id in silo_ids {
                if rem == 0 {
                    break;
                }
                if let Some(s) = self.silos.get_mut(id) {
                    rem -= s.take_item(item, rem);
                }
            }
        }
        rem == 0
    }

    /// Reembolsa `amount` de `item` (a Silos si `logistic_network_unlocked` y hay alguno; si no, directo a la Mochila).
    pub fn refund_item(&mut self, item: ItemType, amount: u32) {
        if amount == 0 {
            return;
        }
        if self.logistic_network_unlocked {
            for &id in self.anchors.values() {
                if let Some(s) = self.silos.get_mut(id) {
                    s.add_item(item, amount);
                    return;
                }
            }
        }
        self.backpack.add(item, amount);
    }

    /// Compatibilidad directa para gastar Placas de Hierro.
    pub fn spend_plates(&mut self, amount: u32) -> bool {
        self.spend_item(ItemType::Plate, amount)
    }

    /// Compatibilidad directa para reembolsar Placas de Hierro.
    pub fn refund_plates(&mut self, amount: u32) -> bool {
        if amount == 0 {
            return true;
        }
        self.refund_item(ItemType::Plate, amount);
        true
    }

    /// Recoge productos/materiales almacenados en `id` (`Silo`, `Fundición`, `Ensambladora`, `Cinta`)
    /// hacia la **Mochila del Ingeniero**, devolviendo el número total de ítems transferidos.
    pub fn collect_entity_to_backpack(&mut self, id: EntityId) -> u32 {
        let mut moved = 0u32;
        if let Some(dep) = self.depots.get_mut(id) {
            for it in ItemType::ALL {
                let n = dep.storage.take(it, u32::MAX);
                self.backpack.add(it, n);
                moved += n;
            }
            return moved;
        }
        if let Some(silo) = self.silos.get_mut(id) {
            for it in ItemType::ALL {
                let c = silo.count_of(it);
                if c > 0 {
                    let got = silo.take_item(it, c);
                    self.backpack.add(it, got);
                    moved = moved.saturating_add(got);
                }
            }
            return moved;
        }
        if let Some(sm) = self.smelters.get_mut(id) {
            if sm.output_plates > 0 {
                let out_it = sm.current_output_item();
                let n = sm.output_plates as u32;
                sm.output_plates = 0;
                if sm.mode == SmelterMode::Auto && sm.input_ore == 0 && sm.timer <= 0.0001 {
                    sm.active_ore = None;
                }
                self.backpack.add(out_it, n);
                return n;
            }
            return 0;
        }
        if let Some(asm) = self.assemblers.get_mut(id) {
            if asm.out_count > 0 {
                let out_it = asm.recipe.def().output.0;
                let n = asm.out_count as u32;
                asm.out_count = 0;
                self.backpack.add(out_it, n);
                return n;
            }
            return 0;
        }
        if let Some(b) = self.belts.get_mut(id) {
            if let Some(it) = b.item.take() {
                b.progress = 0.0;
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(ug) = self.undergrounds.get_mut(id) {
            if let Some(it) = ug.item.take() {
                ug.progress = 0.0;
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(lab) = self.labs.get_mut(id) {
            if lab.modules > 0 {
                let n = lab.modules as u32;
                lab.modules = 0;
                lab.timer = 0.0;
                self.backpack.add(ItemType::Circuit, n);
                return n;
            }
        }
        if let Some(gen) = self.coal_generators.get_mut(id) {
            let coal = gen.coal as u32;
            let wood = gen.wood as u32;
            gen.coal = 0;
            gen.wood = 0;
            self.backpack.add(ItemType::Coal, coal);
            self.backpack.add(ItemType::Wood, wood);
            self.refresh_power();
            return coal + wood;
        }
        if let Some(ins) = self.inserters.get_mut(id) {
            if let Some(it) = ins.held.take() {
                self.backpack.add(it, 1);
                return 1;
            }
        }
        if let Some(sp) = self.splitters.get_mut(id) {
            if let Some(it) = sp.buffer.take() {
                self.backpack.add(it, 1);
                return 1;
            }
        }
        0
    }

    /// Recoge todos los productos disponibles en un radio `radius` alrededor de `(gx, gy)` hacia la Mochila (`[G]`).
    pub fn collect_nearby_to_backpack(&mut self, gx: i32, gy: i32, radius: i32) -> u32 {
        let mut ids: Vec<EntityId> = Vec::new();
        let mut near_ev07 = false;
        for y in (gy - radius)..=(gy + radius) {
            for x in (gx - radius)..=(gx + radius) {
                if is_ev07_cell(x, y) {
                    near_ev07 = true;
                }
                if let Some(id) = self.entity_at(x, y) {
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
            }
        }
        let mut total = 0u32;
        if near_ev07 && !self.pod_cargo.is_empty() {
            total = total.saturating_add(self.claim_pod_cargo());
        }
        for id in ids {
            // En barrido por cercanía recogemos de Silos, Fundiciones y Ensambladoras (sin vaciar cintas por accidente)
            if self.depots.get(id).is_some()
                || self.silos.get(id).is_some()
                || self.smelters.get(id).is_some()
                || self.assemblers.get(id).is_some()
            {
                total = total.saturating_add(self.collect_entity_to_backpack(id));
            }
        }
        total
    }

    /// Cambia el modo metalúrgico de una Fundición 2×2 devolviendo a la Mochila cualquier lote incompatible.
    pub fn set_smelter_mode(&mut self, id: EntityId, new_mode: SmelterMode) {
        let Some(mut sm) = self.smelters.get(id).copied() else {
            return;
        };
        if sm.mode == new_mode {
            return;
        }
        let incompatible = match (new_mode, sm.active_ore) {
            (SmelterMode::Iron, Some(ItemType::CopperOre)) => true,
            (SmelterMode::Copper, Some(ItemType::Ore)) => true,
            _ => false,
        };
        if incompatible {
            if let Some(ore) = sm.active_ore {
                if sm.input_ore > 0 {
                    self.backpack.add(ore, sm.input_ore as u32);
                }
                if sm.output_plates > 0 {
                    self.backpack
                        .add(sm.current_output_item(), sm.output_plates as u32);
                }
            }
            sm.input_ore = 0;
            sm.output_plates = 0;
            sm.timer = 0.0;
            sm.active_ore = None;
        }
        sm.mode = new_mode;
        if sm.input_ore == 0 && sm.output_plates == 0 && sm.mode == SmelterMode::Auto {
            sm.active_ore = None;
        }
        self.smelters.insert(id, sm);
    }

    /// Cambia la receta de una Ensambladora devolviendo íntegramente a la Mochila sus insumos/salidas previos.
    pub fn set_assembler_recipe(&mut self, id: EntityId, new_recipe: RecipeId) {
        let Some(mut asm) = self.assemblers.get(id).copied() else {
            return;
        };
        if asm.recipe == new_recipe {
            return;
        }
        let old_def = asm.recipe.def();
        if asm.in_a > 0 {
            if let Some(&(it, _)) = old_def.inputs.first() {
                self.backpack.add(it, asm.in_a as u32);
            }
        }
        if asm.in_b > 0 {
            if let Some(&(it, _)) = old_def.inputs.get(1) {
                self.backpack.add(it, asm.in_b as u32);
            }
        }
        if asm.in_c > 0 {
            if let Some(&(it, _)) = old_def.inputs.get(2) {
                self.backpack.add(it, asm.in_c as u32);
            }
        }
        if asm.out_count > 0 {
            self.backpack.add(old_def.output.0, asm.out_count as u32);
        }
        asm.recipe = new_recipe;
        asm.timer = 0.0;
        asm.in_a = 0;
        asm.in_b = 0;
        asm.in_c = 0;
        asm.out_count = 0;
        self.assemblers.insert(id, asm);
    }
}
