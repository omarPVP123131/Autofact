//! Session: crafting responsibility.
use super::*;

impl Session {
    #[inline]
    pub fn trigger_loot_popup(&mut self, gx: f32, gy: f32, item_code: u8, count: u32) {
        if count == 0 {
            return;
        }
        self.loot_popup_seq = self.loot_popup_seq.wrapping_add(1);
        if self.loot_popup_seq == 0 {
            self.loot_popup_seq = 1;
        }
        self.loot_popup_gx = gx;
        self.loot_popup_gy = gy;
        self.loot_popup_item = item_code;
        self.loot_popup_count = count;
    }

    /// Reclama la Bodega de Emergencia de `EV-07` hacia la Mochila del Pionero.
    pub fn claim_pod_cargo_action(&mut self) -> u32 {
        let claimed = self.world.claim_pod_cargo();
        if claimed > 0 {
            self.emit_sfx(8);
            self.trigger_loot_popup(-2.0, 9.5, 99, claimed);
            self.set_status(format!(
                "★ Bodega de Emergencia EV-07 recuperada: +{} suministros en tu Mochila [I]",
                claimed
            ));
        } else {
            self.emit_sfx(7);
            self.set_status("La Bodega de Emergencia de EV-07 ya fue reclamada");
        }
        claimed
    }

    /// Encola `qty` unidades de `recipe_idx` (`0..=5`) en el Taller Portátil del Pionero (`[I]`).
    pub fn enqueue_hand_craft_action(&mut self, recipe_idx: u8, qty: u16) -> u16 {
        let Some(recipe) = HandRecipeId::from_index(recipe_idx as usize) else {
            return 0;
        };
        let added = self.world.enqueue_hand_craft_smart(recipe, qty);
        if added > 0 {
            self.emit_sfx(1);
            self.set_status(format!(
                "Taller Portátil: encolado ×{} {} ({})",
                added,
                recipe.def().short_es,
                recipe.def().formula_es
            ));
        } else {
            self.emit_sfx(7);
            self.set_status(format!(
                "Faltan materiales en Mochila para '{}' ({})",
                recipe.def().short_es,
                recipe.def().formula_es
            ));
        }
        added
    }

    /// Cancela `1` o todo un lote (`cancel_all`) de la cola del Taller Portátil, reembolsando los materiales.
    pub fn cancel_hand_craft_action(&mut self, slot_idx: usize, cancel_all: bool) -> u16 {
        let refunded = self.world.cancel_hand_craft(slot_idx, cancel_all);
        if refunded > 0 {
            self.emit_sfx(2);
            self.set_status(format!(
                "Lote cancelado (×{} reembolsado al 100 % en Mochila)",
                refunded
            ));
        }
        refunded
    }

    #[inline]
    pub(crate) fn emit_sfx(&mut self, kind: u8) {
        self.sfx_seq = self.sfx_seq.wrapping_add(1) & 0x0FFF;
        if self.sfx_seq == 0 {
            self.sfx_seq = 1;
        }
        self.sfx_kind = kind;
    }
}
