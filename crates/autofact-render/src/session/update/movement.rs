//! Frame update: movement.
use super::*;

impl Session {
    pub(super) fn update_engineer(&mut self, dt: f32, input: &FrameInput) -> f32 {
        self.integrate_engineer(dt, input, false);
        // Exploración continua por chunks `32×32` alrededor del Ingeniero
        if self.world.procedural_planet {
            let pgx = (self.player_x / CELL as f32).floor() as i32;
            let pgy = (self.player_y / CELL as f32).floor() as i32;
            self.world.ensure_chunks_around(pgx, pgy, 3);
            self.world.explore_chunks_around(pgx, pgy, 1);
            // Camera navigation is observational; only the engineer reveals fog.
        }

        self.animate_engineer(dt, true)
    }
    /// Shared collision/movement step. World is read-only: safe to replay without simulating the factory.
    pub(crate) fn integrate_engineer(
        &mut self,
        dt: f32,
        input: &FrameInput,
        world_axes: bool,
    ) -> f32 {
        // --- Cinemática suave 360° e inercia del ingeniero (+35% velocidad sobre Losa FICSIT!) ---
        let foot_gx_pre = (self.player_x / CELL as f32).floor() as i32;
        let foot_gy_pre = (self.player_y / CELL as f32).floor() as i32;
        let slab_mult = if self.world.has_slab(foot_gx_pre, foot_gy_pre) {
            SLAB_SPEED_MULTIPLIER
        } else {
            1.0
        };
        let eff_player_speed = PLAYER_SPEED * slab_mult;

        let (target_vx, target_vy) = if input.move_x != 0.0 || input.move_y != 0.0 {
            let len = (input.move_x * input.move_x + input.move_y * input.move_y).sqrt();
            let mag = len.min(1.0);
            let ux = input.move_x / len;
            let uy = input.move_y / len;
            let (wx_dir, wy_dir) = if !world_axes && self.cam.projection == Projection::Orbit3D {
                let (sy, cy) = self.cam.yaw.sin_cos();
                (ux * cy - uy * sy, ux * sy + uy * cy)
            } else {
                (ux, uy)
            };
            (
                wx_dir * eff_player_speed * mag,
                wy_dir * eff_player_speed * mag,
            )
        } else {
            (0.0, 0.0)
        };
        let accel_rate = if target_vx != 0.0 || target_vy != 0.0 {
            15.0
        } else {
            11.5
        };
        let blend_k = (dt * accel_rate).min(1.0);
        self.player_vx += (target_vx - self.player_vx) * blend_k;
        self.player_vy += (target_vy - self.player_vy) * blend_k;
        if self.player_vx.hypot(self.player_vy) < 1.5 && target_vx == 0.0 && target_vy == 0.0 {
            self.player_vx = 0.0;
            self.player_vy = 0.0;
        }

        self.player_x += self.player_vx * dt;
        self.player_y += self.player_vy * dt;

        // Empuje clásico estilo Factorio al pisar cintas transportadoras en movimiento
        if !self.paused {
            let foot_gx = (self.player_x / CELL as f32).floor() as i32;
            let foot_gy = (self.player_y / CELL as f32).floor() as i32;
            if let Some(bid) = self.world.belt_at(foot_gx, foot_gy) {
                if let Some(b) = self.world.belts.get(bid) {
                    let (bdx, bdy) = b.dir.delta();
                    self.player_x += bdx as f32 * BELT_PUSH_SPEED * dt;
                    self.player_y += bdy as f32 * BELT_PUSH_SPEED * dt;
                }
            }
        }

        // Colisión física sólida con deslizamiento suave contra fábricas grandes y la cápsula estrellada
        self.resolve_player_collisions();

        (self.player_vx.hypot(self.player_vy) / PLAYER_SPEED).clamp(0.0, 1.0)
    }

    pub(crate) fn animate_engineer(&mut self, dt: f32, effects: bool) -> f32 {
        let cur_spd = self.player_vx.hypot(self.player_vy);
        let speed_norm = (cur_spd / PLAYER_SPEED).clamp(0.0, 1.0);
        if speed_norm > 0.04 {
            let desired_ang = self.player_vy.atan2(self.player_vx);
            self.player_angle = lerp_angle(self.player_angle, desired_ang, (dt * 16.0).min(1.0));
            self.walk_phase =
                (self.walk_phase + dt * (5.5 + 8.5 * speed_norm)).rem_euclid(std::f32::consts::TAU);

            if effects {
                self.footstep_acc += dt * speed_norm * 4.2;
                if self.footstep_acc >= 1.0 {
                    self.footstep_acc -= 1.0;
                    let dir_x = self.player_angle.cos();
                    let dir_y = self.player_angle.sin();
                    self.vfx.spawn_footstep_dust(
                        self.player_x - dir_x * 6.0,
                        self.player_y - dir_y * 6.0 + 4.0,
                        dir_x,
                        dir_y,
                    );
                }
            }
            if self.player_vx.abs() >= self.player_vy.abs() {
                self.player_facing = if self.player_vx >= 0.0 {
                    Dir::East
                } else {
                    Dir::West
                };
            } else {
                self.player_facing = if self.player_vy >= 0.0 {
                    Dir::South
                } else {
                    Dir::North
                };
            }
        }
        speed_norm
    }
}
