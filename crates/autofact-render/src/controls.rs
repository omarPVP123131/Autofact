//! Commands and contextual queries shared by the DOM and native clients.
//! Numeric wire IDs are kept compatible with the published v0.9 WebAssembly ABI.
use crate::*;
impl Session {
    pub fn control_action(&mut self, action: u32) {
        match action {
            0 => self.clear_selection(),
            1 => self.rotate_selected(),
            2 => self.demolish_selected(),
            3 => self.pipette_selected(),
            4 => self.set_selected_filter(None),
            5 => self.set_selected_filter(Some(ItemType::Ore)),
            6 => self.set_selected_filter(Some(ItemType::Plate)),
            7 => self.set_selected_underground_exit(false),
            8 => self.set_selected_underground_exit(true),
            9 => self.cycle_selected_filter(),
            10 => self.set_selected_filter(Some(ItemType::CopperOre)),
            11 => self.set_selected_filter(Some(ItemType::CopperPlate)),
            12 => self.set_selected_filter(Some(ItemType::CopperWire)),
            13 => self.set_selected_filter(Some(ItemType::IronGear)),
            14 => self.set_selected_filter(Some(ItemType::Circuit)),
            15 => self.set_selected_smelter_mode(SmelterMode::Auto),
            16 => self.set_selected_smelter_mode(SmelterMode::Iron),
            17 => self.set_selected_smelter_mode(SmelterMode::Copper),
            18 => self.set_selected_assembler_recipe(RecipeId::CopperWire),
            19 => self.set_selected_assembler_recipe(RecipeId::IronGear),
            20 => self.set_selected_assembler_recipe(RecipeId::TelemetryModule),
            21 => self.collect_selected_to_backpack(),
            22 => self.collect_nearby_action(),
            23 => self.set_research_tech(TechId::ModularLabs),
            24 => self.set_research_tech(TechId::LogisticNetwork),
            25 => self.set_research_tech(TechId::AssemblerMk2),
            26 => self.set_research_tech(TechId::OrbitalTransponder),
            27 => self.deposit_selected_research_modules(),
            28 => self.upgrade_selected_assembler_mk2(),
            29 => self.toggle_tech_tree_ui(),
            30 => self.set_selected_filter(Some(ItemType::Coal)),
            31 => self.reset_power_fuse_action(),
            32 => self.deposit_selected_coal(),
            33 => {
                let _ = self.claim_pod_cargo_action();
            }
            34 => self.set_selected_filter(Some(ItemType::Wood)),
            35 => self.clear_selected_project(),
            36 => {
                if let Some(id) = self.selected_entity_id() {
                    if !self.world.disabled_entities.remove(&id) {
                        self.world.disabled_entities.insert(id);
                    }
                    self.world.refresh_power();
                }
            }
            37 => {
                if let Some(id) = self.selected_entity_id() {
                    self.world.deposit_backpack_to_machine(id);
                } else {
                    self.world.deposit_backpack_to_pod();
                }
            }
            38 => {
                self.copy_machine_configuration();
            }
            39 => {
                self.paste_machine_configuration();
            }
            _ => {}
        }
    }
    pub fn machine_item(&self, index: u32, flow: u32) -> u32 {
        let w = &self.world;
        let Some(it) = ItemType::from_index(index as usize) else {
            return 0;
        };
        let Some(id) = self.selected_entity_id() else {
            return if it == ItemType::Circuit && flow == 0 {
                w.pod_lab.modules as u32
            } else {
                0
            };
        };
        if let Some(d) = w.depots.get(id) {
            return if flow == 0 { d.storage.get(it) } else { 0 };
        }
        if let Some(s) = w.silos.get(id) {
            return if flow == 0 { s.count_of(it) } else { 0 };
        }
        if let Some(l) = w.labs.get(id) {
            return u32::from(it == ItemType::Circuit && flow == 0) * l.modules as u32;
        }
        if let Some(g) = w.coal_generators.get(id) {
            return if flow != 0 {
                0
            } else if it == ItemType::Coal {
                g.coal as u32
            } else if it == ItemType::Wood {
                g.wood as u32
            } else {
                0
            };
        }
        if let Some(sm) = w.smelters.get(id) {
            return if flow == 1 && it == sm.current_output_item() {
                sm.output_plates as u32
            } else if flow == 0 && Some(it) == sm.active_ore {
                sm.input_ore as u32
            } else {
                0
            };
        }
        if let Some(m) = w.assemblers.get(id) {
            let d = m.recipe.def();
            if flow == 1 {
                return if it == d.output.0 {
                    m.out_count as u32
                } else {
                    0
                };
            }
            for (i, &(input, _)) in d.inputs.iter().enumerate() {
                if input == it {
                    return [m.in_a, m.in_b, m.in_c][i] as u32;
                }
            }
            return 0;
        }
        if flow != 0 {
            return 0;
        }
        let held = w
            .belts
            .get(id)
            .and_then(|b| b.item)
            .or_else(|| w.undergrounds.get(id).and_then(|b| b.item))
            .or_else(|| w.inserters.get(id).and_then(|b| b.held))
            .or_else(|| w.splitters.get(id).and_then(|b| b.buffer));
        u32::from(held == Some(it))
    }
    pub fn machine_info(&self, field: u32) -> i32 {
        let w = &self.world;
        if field == 3 {
            return self
                .selected_project()
                .map(|t| t.index() as i32)
                .unwrap_or(-1);
        }
        let Some(id) = self.selected_entity_id() else {
            return if field == 4 {
                w.pod_lab.modules as i32
            } else {
                0
            };
        };
        let p = *w.positions.get(id).unwrap();
        match field {
            0 => i32::from(w.disabled_entities.contains(&id)),
            1 => w.vein_remaining(p.x, p.y) as i32,
            2 => w.initial_vein_amount(p.x, p.y) as i32,
            4 => w.labs.get(id).map(|l| l.modules as i32).unwrap_or(0),
            5 => i32::from(w.entity_can_operate(id)),
            _ => 0,
        }
    }
}
