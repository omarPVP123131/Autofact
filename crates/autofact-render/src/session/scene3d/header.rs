//! Scene assembly phase: header.
use super::*;

impl Session {
    pub(super) fn pack_scene_header(
        &mut self,
        mats: &Camera3dMatrices,
        night_f: f32,
        twilight_f: f32,
        solar_hours: f32,
        out: &mut Vec<f32>,
    ) {
        let cell_f = CELL as f32;
        let tool_idx = match self.tool {
            Tool::Inspect => 0.0,
            Tool::Build(BuildKind::Belt) => 1.0,
            Tool::Build(BuildKind::Underground) => 2.0,
            Tool::Build(BuildKind::Inserter) => 3.0,
            Tool::Build(BuildKind::Splitter) => 4.0,
            Tool::Build(BuildKind::Miner) => 5.0,
            Tool::Build(BuildKind::Smelter) => 6.0,
            Tool::Build(BuildKind::Assembler) => 7.0,
            Tool::Build(BuildKind::Silo) => 8.0,
            Tool::Build(BuildKind::Lab) => 9.0,
            Tool::Build(BuildKind::PowerPole) => 10.0,
            Tool::Build(BuildKind::CoalGenerator) => 11.0,
            Tool::Build(BuildKind::Depot) => 14.0,
            Tool::Slab => 12.0,
            Tool::Demolish => 13.0,
        };
        let build_dir_f = self.build_dir.quarter_turns_from_east() as f32;
        let hud_mode_f = match self.hud.mode {
            HudMode::Maximal => 0.0,
            HudMode::Immersive => 1.0,
            HudMode::Minimal => 2.0,
        };

        // Rendering must not generate persistent terrain or resource records.
        // Materialization follows the engineer in update(), never camera-only navigation.

        let (mm_x0, mm_y0) = self.minimap_origin();
        let pgx_hdr = (self.player_x / cell_f).floor() as i32;
        let pgy_hdr = (self.player_y / cell_f).floor() as i32;
        let player_on_slab = self.world.has_slab(pgx_hdr, pgy_hdr);

        out.resize(SCENE3D_HEADER_FLOATS, 0.0);
        out[0..16].copy_from_slice(&mats.view_proj);
        out[16..32].copy_from_slice(&mats.sun_view_proj);
        out[32..35].copy_from_slice(&mats.eye_cells);
        out[35..38].copy_from_slice(&mats.sun_dir);
        out[38..41].copy_from_slice(&mats.focus_cells);
        out[41] = self.sim_time;
        out[42] = self.cam.zoom;
        out[43] = self.cam.yaw;
        out[44] = self.cam.pitch;
        out[45] = self.world.total_plates_in_silos() as f32;
        out[46] = self.plates_per_min;
        out[47] = PHASE1_GOAL_PLATES_PER_MIN;
        out[48] = if self.goal_reached { 1.0 } else { 0.0 };
        out[49] = tool_idx;
        out[50] = build_dir_f;
        out[51] = if self.build_mode == BuildMode::Cost {
            1.0
        } else {
            0.0
        };
        out[52] = if self.paused { 1.0 } else { 0.0 };
        out[53] = hud_mode_f;
        out[54] = (if self.cam_follow { 1.0 } else { 0.0 })
            + (if self.flow_overlay { 2.0 } else { 0.0 })
            + (if self.night_mode { 4.0 } else { 0.0 })
            + (self.solar_mode.code() as f32) * 8.0;
        out[55] = self.world.entities.alive as f32;
        out[112] = night_f;
        out[113] = twilight_f;
        out[114] = solar_hours;
        out[115] = (self.sfx_seq as f32) * 16.0 + (self.sfx_kind as f32);

        // Telemetría global de Mochila, I+D y Planeta Abierto (`out[121..=152]`)
        out[121] = self.world.backpack.get(ItemType::Plate) as f32;
        out[122] = self.world.backpack.get(ItemType::CopperPlate) as f32;
        out[123] = self.world.backpack.get(ItemType::CopperWire) as f32;
        out[124] = self.world.backpack.get(ItemType::IronGear) as f32;
        out[125] = self.world.backpack.get(ItemType::Circuit) as f32;
        out[126] = self.world.total_item_in_silos(ItemType::CopperPlate) as f32;
        out[127] = self.world.total_item_in_silos(ItemType::Circuit) as f32;
        out[128] = if self.world.logistic_network_unlocked {
            1.0
        } else {
            0.0
        };
        out[129] = self.world.available_for_build(ItemType::Plate) as f32;
        out[130] = self.world.available_for_build(ItemType::CopperPlate) as f32;
        out[136] = self.world.research.unlocked_mask as f32;
        out[137] =
            self.world
                .research
                .active_tech
                .or_else(|| {
                    self.world.labs.iter().find_map(|(_, l)| {
                        l.project.filter(|&t| self.world.research.can_research(t))
                    })
                })
                .map(|t| t.index() as f32)
                .unwrap_or(-1.0);
        for ti in 0..TechId::COUNT {
            out[138 + ti] = self.world.research.progress[ti] as f32;
        }
        out[142] = self.world.pod_lab.modules as f32;
        out[143] = self.world.backpack.get(ItemType::Coal) as f32;
        out[144] = self.world.total_item_in_silos(ItemType::Coal) as f32;
        out[146] = (self.world.planet_seed & 0xFF_FFFF) as f32;
        out[147] = self.world.explored_chunk_count() as f32;
        out[148] = mm_x0 as f32;
        out[149] = mm_y0 as f32;
        out[150] = MINIMAP_CELL_STEP as f32;
        out[151] = if player_on_slab { 1.0 } else { 0.0 };

        // Telemetría global de Red Eléctrica Industrial 3D (`out[153..=159]`)
        if !self.world.require_power {
            out[156] = 0.0; // Modo Libre sin consumo obligatorio
        } else if let Some(net) = self.world.power.main_network() {
            out[153] = net.capacity_mw;
            out[154] = net.demand_mw;
            out[155] = net.peak_mw;
            out[156] = if net.tripped {
                3.0
            } else if net.capacity_mw <= 0.005 {
                4.0
            } else if net.demand_mw > net.capacity_mw * 0.80 {
                2.0
            } else {
                1.0
            };
        } else {
            out[153] = EV07_REACTOR_MW;
            out[156] = 1.0;
        }

        // Telemetría Fase 3.5: Xeno-Madera, Mena en Mochila, Bodega EV-07, Taller Portátil y Láser (`out[160..=183]`)
        out[160] = self.world.backpack.get(ItemType::Ore) as f32;
        out[161] = self.world.backpack.get(ItemType::CopperOre) as f32;
        out[162] = self.world.backpack.get(ItemType::Wood) as f32;
        out[163] = self.world.total_item_in_silos(ItemType::Wood) as f32;
        out[164] = self.world.total_item_in_silos(ItemType::CopperWire) as f32;
        out[165] = self.world.total_item_in_silos(ItemType::IronGear) as f32;
        out[166] = self.world.total_item_in_silos(ItemType::CopperOre) as f32;
        out[167] = self.world.pod_cargo.total() as f32;
        out[168] = self.world.hand_craft.total_queued() as f32;
        out[169] = self
            .world
            .hand_craft
            .queue
            .first()
            .map(|j| j.recipe.index() as f32)
            .unwrap_or(-1.0);
        out[170] = self.world.hand_craft.active_progress();
        out[171] = self.laser_active_kind as f32;
        out[172] = self.laser_progress_norm;
        out[173] = self.loot_popup_seq as f32;
        out[174] = self.loot_popup_gx;
        out[175] = self.loot_popup_gy;
        out[176] = self.loot_popup_item as f32;
        out[177] = self.loot_popup_count as f32;
        for qi in 0..4 {
            out[179 + qi] = if let Some(job) = self.world.hand_craft.queue.get(qi) {
                (job.recipe.index() as u32 * 1000 + (job.count.min(999) as u32)) as f32
            } else {
                -1.0
            };
        }
        out[183] = if let Some((hx, hy)) = self.hover_cell {
            match self.world.laser_target_at(hx, hy) {
                Some(LaserTarget::Vein(ItemType::Ore)) => 1.0,
                Some(LaserTarget::Vein(ItemType::CopperOre)) => 2.0,
                Some(LaserTarget::Vein(ItemType::Coal)) => 3.0,
                Some(LaserTarget::Vein(_)) => 1.0,
                Some(LaserTarget::Prop(pk)) => (10 + pk as u8) as f32,
                None => 0.0,
            }
        } else {
            0.0
        };
    }
}
