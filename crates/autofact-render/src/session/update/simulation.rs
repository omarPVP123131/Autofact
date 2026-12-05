//! Frame update: simulation.
use super::*;

impl Session {
    pub(super) fn advance_simulation(&mut self, dt: f32) {
        // --- Simulación determinista a timestep fijo (TICK_DT = 1/20 s) ---
        if !self.paused {
            self.acc += dt;
            while self.acc >= TICK_DT {
                self.silo_snap_buf.clear();
                for (p, id) in self.world.spatial_entries() {
                    if let Some(s) = self.world.silos.get(id) {
                        self.silo_snap_buf.push(((p.x, p.y), s.total()));
                    }
                }

                let plates_before = self.world.total_plates_in_silos();
                self.belt_motion.before_step(&self.world);
                self.world
                    .step_with_belt_transfers(TICK_DT, &mut self.belt_transfers);
                self.belt_motion
                    .after_step_with_transfers(&self.world, &self.belt_transfers);
                self.machine_motion
                    .retain(|id, _| self.world.positions.get(*id).is_some());
                for (_, id) in self.world.spatial_entries() {
                    if (self.world.miners.get(id).is_some()
                        || self.world.smelters.get(id).is_some()
                        || self.world.assemblers.get(id).is_some()
                        || self.world.labs.get(id).is_some())
                        && factory_motion::machine_state(&self.world, id)
                            == factory_motion::MachineState::Ready
                    {
                        *self.machine_motion.entry(id).or_insert(0.0) += TICK_DT;
                    }
                }
                if self.world.hand_craft.completed_seq != self.last_hand_craft_seq {
                    self.last_hand_craft_seq = self.world.hand_craft.completed_seq;
                    if let Some((out_it, out_cnt)) = self.world.hand_craft.last_completed {
                        self.emit_sfx(12);
                        self.trigger_loot_popup(
                            self.player_x / CELL as f32,
                            self.player_y / CELL as f32,
                            out_it.index() as u8,
                            out_cnt as u32,
                        );
                    }
                }
                let now_tripped = self.world.power.any_tripped();
                if now_tripped && !self.prev_any_tripped {
                    self.emit_sfx(9);
                    self.set_status(
                        "⚡ ¡DISYUNTOR SALTADO! Sobrecarga o falta de Carbón — amplía generadores y pulsa [E] para rearmar",
                    );
                }
                self.prev_any_tripped = now_tripped;
                if let Some(unlocked) = self.world.research.last_unlocked.take() {
                    self.emit_sfx(8);
                    self.set_status(format!(
                        "★ Tecnología completada: {} — {}!",
                        unlocked.def().name_es,
                        unlocked.def().effect_es
                    ));
                }
                let plates_after = self.world.total_plates_in_silos();
                if plates_after > plates_before {
                    self.total_plates_produced += (plates_after - plates_before) as u64;
                }
                for i in 0..self.silo_snap_buf.len() {
                    let ((sx, sy), old_cnt) = self.silo_snap_buf[i];
                    if let Some(sid) = self.world.silo_at(sx, sy) {
                        if let Some(s) = self.world.silos.get(sid) {
                            if s.total() > old_cnt {
                                self.vfx.trigger_silo_delivery(sx, sy, CELL as f32);
                            }
                        }
                    }
                }
                self.sim_time += TICK_DT;
                self.acc -= TICK_DT;
                self.record_throughput_sample();
            }

            // Partículas ambientales cálidas (pavesas/humo en hornos 2×2 y chispas mineras) sin reservar Vec
            self.active_smelters_buf.clear();
            self.active_miners_buf.clear();
            for (pos, id) in self.world.spatial_entries() {
                if self.world.smelters.get(id).is_some() {
                    if smelter_visual_active(&self.world, id) {
                        self.active_smelters_buf.push((
                            (pos.x as f32 + 1.0) * CELL as f32,
                            (pos.y as f32 + 1.0) * CELL as f32,
                        ));
                    }
                } else if self.world.miners.get(id).is_some()
                    && factory_motion::machine_state(&self.world, id)
                        == factory_motion::MachineState::Ready
                {
                    self.active_miners_buf.push((
                        (pos.x as f32 + 0.5) * CELL as f32,
                        (pos.y as f32 + 0.5) * CELL as f32,
                    ));
                }
            }
            self.vfx
                .emit_machine_ambient(dt, &self.active_smelters_buf, &self.active_miners_buf);
        }

        self.vfx.update(dt);
    }

    pub(crate) fn record_throughput_sample(&mut self) {
        self.plate_history
            .push_back((self.sim_time, self.total_plates_produced));
        let window_secs = 12.0;
        while let Some(&(t_old, _)) = self.plate_history.front() {
            if self.sim_time - t_old > window_secs && self.plate_history.len() > 2 {
                self.plate_history.pop_front();
            } else {
                break;
            }
        }
        if let (Some(&(t0, c0)), Some(&(t1, c1))) =
            (self.plate_history.front(), self.plate_history.back())
        {
            let elapsed = t1 - t0;
            if elapsed >= 0.5 && c1 >= c0 {
                self.plates_per_min = ((c1 - c0) as f32 / elapsed) * 60.0;
                if !self.goal_reached
                    && elapsed >= 4.0
                    && self.plates_per_min >= PHASE1_GOAL_PLATES_PER_MIN
                {
                    self.goal_reached = true;
                    self.set_status("★ ¡Meta de Fase 1 lograda (30+ placas/min sostenidas)! ★");
                }
            }
        }
    }
}
