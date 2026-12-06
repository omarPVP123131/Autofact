//! Session: navigation responsibility.
use super::*;

impl Session {
    /// Activa la cámara 3D orbital con perspectiva teleobjetivo y ray-picking exacto al suelo `z = 0`.
    pub fn enable_3d_camera(&mut self, view_w: usize, view_h: usize) {
        self.cam.enable_orbit_3d(view_w as f32, view_h as f32);
        self.target_yaw = self.cam.yaw;
        self.target_pitch = self.cam.pitch;
    }

    /// Rota/inclina suavemente la cámara 3D alrededor del punto focal sobre el suelo.
    pub fn orbit_camera(&mut self, dyaw: f32, dpitch: f32) {
        self.target_yaw += dyaw;
        let (min, max) = self.cam.pitch_limits();
        self.target_pitch = (self.target_pitch + dpitch).clamp(min, max);
    }

    /// Restablece el ángulo clásico `45°` tres-cuartos (`yaw = 12.6°`, `pitch = 47°`) y zoom estándar.
    pub fn reset_camera_3d(&mut self, view_w: usize, view_h: usize) {
        self.target_yaw = DEFAULT_ORBIT_YAW;
        self.target_pitch = if self.cam.first_person {
            0.0
        } else {
            DEFAULT_ORBIT_PITCH
        };
        self.target_zoom = DEFAULT_ZOOM;
        self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
        self.set_status(if self.cam.first_person {
            "Mirada restablecida · primera persona"
        } else {
            "Vista 3D restablecida (47° industrial)"
        });
    }

    /// Ajusta suavemente el zoom objetivo (p. ej. vista orbital lejana `0.58x` o primer plano 3D `2.90x`).
    pub fn set_zoom_preset(&mut self, zoom: f32, view_w: usize, view_h: usize) {
        self.leave_first_person(view_w, view_h);
        self.target_zoom = zoom.clamp(0.38, 4.50);
        self.zoom_anchor = (view_w as f32 * 0.5, view_h as f32 * 0.5);
    }

    /// Enfoca la cámara sobre la Cápsula de Evacuación Estrellada `EV-07` al Oeste de la base.
    pub fn focus_escape_pod(&mut self, view_w: usize, view_h: usize) {
        self.leave_first_person(view_w, view_h);
        self.cam_follow = false;
        self.cam.zoom = 2.35;
        self.target_zoom = 2.35;
        self.cam.center_on(
            ESCAPE_POD_WORLD_X,
            ESCAPE_POD_WORLD_Y - 8.0,
            view_w as f32,
            view_h as f32,
        );
        self.selected_cell = Some((-3, 9));
        self.set_status(
            "Cápsula EV-07 seleccionada · Transceptor de rescate esperando suministro industrial",
        );
    }

    /// Vista general de la instalación inicial, no primer plano de la cápsula.
    /// El área física útil ya excluye el HUD; la cámara nunca teletransporta al ingeniero.
    pub fn frame_home_factory(&mut self, view_w: usize, view_h: usize, safe: [f32; 4]) {
        self.leave_first_person(view_w, view_h);
        self.cam_follow = false;
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        let c = CELL as f32;
        // Include nearby built annexes (demo power/coal branch), never resource deposits
        // or arbitrary remote outposts that would shrink the entire base to a dot.
        let mut bounds = [-4.5f32, -1.0, 31.5, 21.0];
        for (id, p) in self.world.positions.iter() {
            if (-8..=48).contains(&p.x) && (-8..=30).contains(&p.y) {
                let fp = self.world.footprint_of(id);
                bounds[0] = bounds[0].min(p.x as f32 - 0.75);
                bounds[1] = bounds[1].min(p.y as f32 - 0.75);
                bounds[2] = bounds[2].max((p.x + fp.w as i32) as f32 + 0.75);
                bounds[3] = bounds[3].max((p.y + fp.h as i32) as f32 + 0.75);
            }
        }
        self.cam.fit_world_box(
            bounds.map(|v| v * c),
            3.0 * c,
            safe,
            [view_w as f32, view_h as f32],
        );
        self.target_zoom = self.cam.zoom;
        self.selected_cell = None;
        self.set_status("Vista general de fábrica EV-07 · El ingeniero no se ha movido");
    }

    /// Centra suavemente la cámara en la celda `(cx, cy)` (usado por clic/arrastre en el Minimapa).
    pub fn pan_to_cell(&mut self, cx: f32, cy: f32, view_w: usize, view_h: usize) {
        self.leave_first_person(view_w, view_h);
        self.cam_follow = false;
        self.cam_vx = 0.0;
        self.cam_vy = 0.0;
        self.cam.center_on(
            cx * CELL as f32,
            cy * CELL as f32,
            view_w as f32,
            view_h as f32,
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Session {
    /// Continuity stamp of the installed factory, not the replica decoder's temporary World.
    pub(crate) fn observed_topology(&self) -> u64 {
        if self.lan_client {
            self.lan_topology
        } else {
            self.world.topology_revision()
        }
    }
}
