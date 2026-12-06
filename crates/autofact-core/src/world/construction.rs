//! World: construction responsibility.
use super::*;

impl World {
    /// Devuelve el tipo de estructura viva asociada a `id`.
    pub fn kind_of(&self, id: EntityId) -> Option<BuildKind> {
        if !self.entities.is_alive(id) {
            return None;
        }
        if self.belts.get(id).is_some() {
            Some(BuildKind::Belt)
        } else if self.undergrounds.get(id).is_some() {
            Some(BuildKind::Underground)
        } else if self.inserters.get(id).is_some() {
            Some(BuildKind::Inserter)
        } else if self.miners.get(id).is_some() {
            Some(BuildKind::Miner)
        } else if self.smelters.get(id).is_some() {
            Some(BuildKind::Smelter)
        } else if self.assemblers.get(id).is_some() {
            Some(BuildKind::Assembler)
        } else if self.splitters.get(id).is_some() {
            Some(BuildKind::Splitter)
        } else if self.silos.get(id).is_some() {
            Some(BuildKind::Silo)
        } else if self.labs.get(id).is_some() {
            Some(BuildKind::Lab)
        } else if self.power_poles.get(id).is_some() {
            Some(BuildKind::PowerPole)
        } else if self.coal_generators.get(id).is_some() {
            Some(BuildKind::CoalGenerator)
        } else if self.depots.get(id).is_some() {
            Some(BuildKind::Depot)
        } else {
            None
        }
    }

    /// Valida sin mutar si se puede colocar `kind` en `(x, y)` con dirección `dir` y `mode`.
    /// Permite reorientar gratuitamente cintas, cintas subterráneas o brazos existentes.
    pub fn can_build(
        &self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        mode: BuildMode,
    ) -> Result<(), PlaceError> {
        if kind == BuildKind::Belt {
            if let Some(bid) = self.belt_at(x, y) {
                if self.belts.get(bid).map(|b| b.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(bid));
            }
        } else if kind == BuildKind::Underground {
            if let Some(uid) = self.underground_at(x, y) {
                if self.undergrounds.get(uid).map(|u| u.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(uid));
            }
        } else if kind == BuildKind::Inserter {
            if let Some(iid) = self.inserter_at(x, y) {
                if self.inserters.get(iid).map(|ins| ins.dir) != Some(dir) {
                    return Ok(());
                }
                return Err(PlaceError::Occupied(iid));
            }
        }
        if mode == BuildMode::Cost
            && kind == BuildKind::Lab
            && !self.research.is_unlocked(TechId::ModularLabs)
        {
            return Err(PlaceError::TechLocked(TechId::ModularLabs));
        }
        self.check_rect_free(x, y, kind.footprint())?;
        if kind == BuildKind::Miner && self.require_veins && self.resource_at(x, y).is_none() {
            return Err(PlaceError::MissingResourceVein);
        }
        if mode == BuildMode::Cost {
            // Poste Eléctrico temprano: acepta `2 Placa Fe + 2 Placa Cu` O `2 Xeno-Madera + 2 Bobinas Cu` (estilo Factorio)
            if kind == BuildKind::PowerPole
                && self.available_for_build(ItemType::Wood) >= 2
                && self.available_for_build(ItemType::CopperWire) >= 2
                && (self.available_for_build(ItemType::Plate) < 2
                    || self.available_for_build(ItemType::CopperPlate) < 2)
            {
                return Ok(());
            }
            for &CostEntry { item, amount } in kind.build_costs() {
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
        }
        Ok(())
    }

    /// Coloca `kind` validando colisiones, vetas y costos; si es cinta, subterránea o brazo
    /// sobre el mismo tipo con distinta orientación, gira en el sitio sin costo.
    pub fn build_structure(
        &mut self,
        kind: BuildKind,
        x: i32,
        y: i32,
        dir: Dir,
        mode: BuildMode,
    ) -> Result<EntityId, PlaceError> {
        self.can_build(kind, x, y, dir, mode)?;

        if kind == BuildKind::Belt {
            if let Some(bid) = self.belt_at(x, y) {
                if let Some(b) = self.belts.get_mut(bid) {
                    b.dir = dir;
                }
                return Ok(bid);
            }
        } else if kind == BuildKind::Underground {
            if let Some(uid) = self.underground_at(x, y) {
                let is_exit = self.infer_underground_is_exit(x, y, dir);
                if let Some(u) = self.undergrounds.get_mut(uid) {
                    u.dir = dir;
                    u.is_exit = is_exit;
                }
                return Ok(uid);
            }
        } else if kind == BuildKind::Inserter {
            if let Some(iid) = self.inserter_at(x, y) {
                if let Some(ins) = self.inserters.get_mut(iid) {
                    ins.dir = dir;
                }
                return Ok(iid);
            }
        }

        if mode == BuildMode::Cost {
            if kind == BuildKind::PowerPole
                && self.available_for_build(ItemType::Wood) >= 2
                && self.available_for_build(ItemType::CopperWire) >= 2
                && (self.available_for_build(ItemType::Plate) < 2
                    || self.available_for_build(ItemType::CopperPlate) < 2)
            {
                let ok_w = self.spend_item(ItemType::Wood, 2);
                let ok_c = self.spend_item(ItemType::CopperWire, 2);
                debug_assert!(ok_w && ok_c);
            } else {
                for &CostEntry { item, amount } in kind.build_costs() {
                    let ok = self.spend_item(item, amount);
                    debug_assert!(ok);
                }
            }
        }

        // Si construimos encima de vegetación o afloramientos bajos (`XenoTree`, `BioShrub`, `RockOutcrop`),
        // se despejan limpiamente entregando su biomasa/mena a la Mochila en `BuildMode::Cost`.
        self.clear_construction_props(x, y, kind.footprint(), mode);

        let res = match kind {
            BuildKind::Belt => self.try_spawn_belt(x, y, dir),
            BuildKind::Underground => {
                let is_exit = self.infer_underground_is_exit(x, y, dir);
                self.try_spawn_underground(x, y, dir, is_exit)
            }
            BuildKind::Inserter => self.try_spawn_inserter(x, y, dir, None),
            BuildKind::Miner => {
                self.try_spawn_miner(x, y, dir, DEFAULT_MINER_INTERVAL, ItemType::Ore)
            }
            BuildKind::Smelter => self.try_spawn_smelter(x, y, dir, DEFAULT_SMELTER_CRAFT_TIME),
            BuildKind::Assembler => self.try_spawn_assembler(x, y, dir, RecipeId::CopperWire),
            BuildKind::Splitter => self.try_spawn_splitter(x, y, dir),
            BuildKind::Silo => self.try_spawn_silo(x, y),
            BuildKind::Lab => self.try_spawn_lab(x, y, dir),
            BuildKind::PowerPole => self.try_spawn_power_pole(x, y),
            BuildKind::CoalGenerator => self.try_spawn_coal_generator(x, y, dir),
            BuildKind::Depot => self.try_spawn_depot(x, y, dir),
        };
        if res.is_ok() {
            self.refresh_power();
        }
        res
    }

    /// Shared single/batch placement side effect, invoked only after full validation.
    pub(in crate::world) fn clear_construction_props(
        &mut self,
        x: i32,
        y: i32,
        fp: Footprint,
        mode: BuildMode,
    ) {
        for dy in 0..(fp.h as i32) {
            for dx in 0..(fp.w as i32) {
                if self.prop_at_cell(x + dx, y + dy).is_some() {
                    let _ = self.clear_prop_at_cell(x + dx, y + dy, mode == BuildMode::Cost);
                }
            }
        }
    }

    /// Demuele la estructura que cubre `(x, y)`, preserva todo su contenido interno
    /// y, en `BuildMode::Cost`, reembolsa el 100 % de sus materiales.
    pub fn demolish_at(&mut self, x: i32, y: i32, mode: BuildMode) -> Option<(BuildKind, u32)> {
        let id = self.entity_at(x, y)?;
        let kind = self.kind_of(id)?;
        let asm_tier = self.assemblers.get(id).map(|a| a.tier).unwrap_or(1);

        // Preservar cualquier ítem almacenado dentro del edificio demolido
        let mut rescued = ItemBag::new();
        // Transit items are real inventory too. Snapshot before despawn removes
        // the component; filters/directions/progress never create extra cargo.
        let carried = match kind {
            BuildKind::Belt => self.belts.get(id).and_then(|b| b.item),
            BuildKind::Underground => self.undergrounds.get(id).and_then(|b| b.item),
            BuildKind::Inserter => self.inserters.get(id).and_then(|b| b.held),
            BuildKind::Splitter => self.splitters.get(id).and_then(|b| b.buffer),
            _ => None,
        };
        if let Some(item) = carried {
            rescued.add(item, 1);
        }
        if let Some(s) = self.silos.get(id) {
            for it in ItemType::ALL {
                rescued.add(it, s.count_of(it));
            }
        } else if let Some(sm) = self.smelters.get(id) {
            if let Some(ore) = sm.active_ore {
                rescued.add(ore, sm.input_ore as u32);
            } else if sm.input_ore > 0 {
                rescued.add(ItemType::Ore, sm.input_ore as u32);
            }
            if sm.output_plates > 0 {
                rescued.add(sm.current_output_item(), sm.output_plates as u32);
            }
        } else if let Some(asm) = self.assemblers.get(id) {
            let def = asm.recipe.def();
            if let Some(&(it, _)) = def.inputs.first() {
                rescued.add(it, asm.in_a as u32);
            }
            if let Some(&(it, _)) = def.inputs.get(1) {
                rescued.add(it, asm.in_b as u32);
            }
            if let Some(&(it, _)) = def.inputs.get(2) {
                rescued.add(it, asm.in_c as u32);
            }
            rescued.add(def.output.0, asm.out_count as u32);
        } else if let Some(lab) = self.labs.get(id) {
            rescued.add(ItemType::Circuit, lab.modules as u32);
        } else if let Some(gen) = self.coal_generators.get(id) {
            rescued.add(ItemType::Coal, gen.coal as u32);
            rescued.add(ItemType::Wood, gen.wood as u32);
        }

        self.despawn(id);
        self.refresh_power();

        for it in ItemType::ALL {
            let c = rescued.get(it);
            if c > 0 {
                self.refund_item(it, c);
            }
        }

        let refunded = if mode == BuildMode::Cost {
            let mut total_units = 0u32;
            for &CostEntry { item, amount } in kind.build_costs() {
                self.refund_item(item, amount);
                total_units += amount;
            }
            if kind == BuildKind::Assembler && asm_tier >= 2 {
                for &CostEntry { item, amount } in &COST_UPGRADE_ASM_MK2 {
                    self.refund_item(item, amount);
                    total_units += amount;
                }
            }
            total_units
        } else {
            0
        };
        Some((kind, refunded))
    }
}

#[cfg(test)]
#[path = "demolition_cargo_tests.rs"]
mod demolition_cargo_tests;
