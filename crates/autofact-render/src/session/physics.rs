//! Session: physics responsibility.
use super::*;

impl Session {
    /// Resuelve colisiones circulares con deslizamiento suave contra estructuras sólidas
    /// (`Minero`, `Fundición 2×2`, `Splitter`, `Silo` y la Cápsula Estrellada), dejando libres las Cintas.
    pub(crate) fn resolve_player_collisions(&mut self) {
        let cell_f = CELL as f32;
        for _ in 0..3 {
            let cgx = (self.player_x / cell_f).floor() as i32;
            let cgy = (self.player_y / cell_f).floor() as i32;
            let mut visited = [None; 16];
            let mut v_len = 0usize;

            for gy in (cgy - 2)..=(cgy + 2) {
                for gx in (cgx - 2)..=(cgx + 2) {
                    let Some(id) = self.world.entity_at(gx, gy) else {
                        continue;
                    };
                    // Las cintas, bocas subterráneas y brazos 1×1 nunca bloquean el paso del ingeniero
                    if self.world.belts.get(id).is_some()
                        || self.world.undergrounds.get(id).is_some()
                        || self.world.inserters.get(id).is_some()
                    {
                        continue;
                    }
                    if visited[..v_len].contains(&Some(id)) {
                        continue;
                    }
                    if v_len < visited.len() {
                        visited[v_len] = Some(id);
                        v_len += 1;
                    }
                    let Some(&anchor) = self.world.positions.get(id) else {
                        continue;
                    };
                    let fp = self.world.footprint_of(id);
                    let inset = 2.2;
                    let min_x = anchor.x as f32 * cell_f + inset;
                    let min_y = anchor.y as f32 * cell_f + inset;
                    let max_x = (anchor.x + fp.w as i32) as f32 * cell_f - inset;
                    let max_y = (anchor.y + fp.h as i32) as f32 * cell_f - inset;
                    Self::push_circle_out_of_aabb(
                        &mut self.player_x,
                        &mut self.player_y,
                        &mut self.player_vx,
                        &mut self.player_vy,
                        PLAYER_RADIUS,
                        min_x,
                        min_y,
                        max_x,
                        max_y,
                    );
                }
            }

            // Casco sólido de la Cápsula de Evacuación Estrellada al Oeste de la plataforma
            Self::push_circle_out_of_aabb(
                &mut self.player_x,
                &mut self.player_y,
                &mut self.player_vx,
                &mut self.player_vy,
                PLAYER_RADIUS,
                ESCAPE_POD_WORLD_X - 30.0,
                ESCAPE_POD_WORLD_Y - 26.0,
                ESCAPE_POD_WORLD_X + 30.0,
                ESCAPE_POD_WORLD_Y + 26.0,
            );

            // Planeta abierto continuo: solo cota de seguridad numérica IEEE-754 (±32,768 celdas)
            self.player_x = self.player_x.clamp(-32_768.0 * cell_f, 32_768.0 * cell_f);
            self.player_y = self.player_y.clamp(-32_768.0 * cell_f, 32_768.0 * cell_f);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn push_circle_out_of_aabb(
        px: &mut f32,
        py: &mut f32,
        vx: &mut f32,
        vy: &mut f32,
        radius: f32,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
    ) {
        let closest_x = px.clamp(min_x, max_x);
        let closest_y = py.clamp(min_y, max_y);
        let dx = *px - closest_x;
        let dy = *py - closest_y;
        let dist2 = dx * dx + dy * dy;

        if dist2 > 0.0001 {
            if dist2 < radius * radius {
                let dist = dist2.sqrt();
                let nx = dx / dist;
                let ny = dy / dist;
                let pen = radius - dist;
                *px += nx * pen;
                *py += ny * pen;
                let vn = *vx * nx + *vy * ny;
                if vn < 0.0 {
                    *vx -= vn * nx;
                    *vy -= vn * ny;
                }
            }
        } else {
            // Centro exactamente dentro del AABB (ej. recién colocado encima del jugador): expulsar por la cara más cercana
            let left = *px - min_x;
            let right = max_x - *px;
            let top = *py - min_y;
            let bottom = max_y - *py;
            let m = left.min(right).min(top).min(bottom);
            if (m - left).abs() < 0.001 {
                *px = min_x - radius;
                *vx = vx.min(0.0);
            } else if (m - right).abs() < 0.001 {
                *px = max_x + radius;
                *vx = vx.max(0.0);
            } else if (m - top).abs() < 0.001 {
                *py = min_y - radius;
                *vy = vy.min(0.0);
            } else {
                *py = max_y + radius;
                *vy = vy.max(0.0);
            }
        }
    }
}
