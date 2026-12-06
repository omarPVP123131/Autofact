//! Cámara 2D / 3D orbital y proyección con ray-picking exacto al plano `z = 0`.
//!
//! - `Projection::TopDown`: vista cenital 2D usada por el fallback CPU (`draw.rs`) y tests unitarios.
//! - `Projection::Orbit3D`: cámara 3D con perspectiva teleobjetivo industrial (`FOV = 30°`),
//!   rotación horizontal suave (`yaw`) e inclinación (`pitch` en `28°..79°`, por defecto `~47°`),
//!   compartida 1:1 entre el ejecutable nativo OpenGL 3.3 Core y WebGL2.

mod first_person;

pub const DEFAULT_ORBIT_YAW: f32 = 0.22; // ~12.6° vista tres-cuartos limpia (Norte arriba, Sur-Oeste al frente)
pub const DEFAULT_ORBIT_PITCH: f32 = 0.82; // ~47.0° inclinación industrial clásica
pub const MIN_ORBIT_PITCH: f32 = 0.50; // ~28.6° rasante cinematográfica
pub const MAX_ORBIT_PITCH: f32 = 1.38; // ~79.1° casi cenital para planificar trazados
const FOV_Y_RAD: f32 = 0.523_598_8; // 30.0° teleobjetivo sin deformación en bordes
const CELL_PX_REF: f32 = 32.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Projection {
    /// Vista cenital 2D (fallback CPU).
    TopDown,
    /// Cámara 3D con órbita (`yaw`) e inclinación (`pitch`) y desproyección exacta a `z = 0`.
    Orbit3D,
}

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    /// Esquina superior-izquierda equivalente del viewport en coordenadas de mundo (px).
    pub x: f32,
    /// Esquina superior-izquierda equivalente del viewport en coordenadas de mundo (px).
    pub y: f32,
    /// Zoom (`1.0` = `32 px` por celda en el foco).
    pub zoom: f32,
    pub projection: Projection,
    /// Local perspective mode; keeps the shared 3D projection and movement axes.
    pub first_person: bool,
    pub first_person_height: f32,
    /// Ángulo horizontal de órbita en radianes (`0` = Norte arriba).
    pub yaw: f32,
    /// Ángulo de elevación sobre el suelo en radianes (`PI/4` ≈ `45°`).
    pub pitch: f32,
    /// Dimensiones actuales del viewport en píxeles (para proyección/picking 3D).
    pub view_w: f32,
    pub view_h: f32,
}

/// Paquete de matrices `4×4` (column-major para OpenGL / WebGL2) y posición de ojo en celdas.
#[derive(Clone, Copy, Debug)]
pub struct Camera3dMatrices {
    pub view_proj: [f32; 16],
    pub sun_view_proj: [f32; 16],
    pub eye_cells: [f32; 3],
    pub focus_cells: [f32; 3],
    pub sun_dir: [f32; 3],
}

impl Camera {
    pub fn new(x: f32, y: f32, zoom: f32) -> Self {
        Camera {
            x,
            y,
            zoom,
            projection: Projection::TopDown,
            first_person: false,
            first_person_height: 1.08,
            yaw: DEFAULT_ORBIT_YAW,
            pitch: DEFAULT_ORBIT_PITCH,
            view_w: 1024.0,
            view_h: 640.0,
        }
    }

    pub fn set_viewport(&mut self, view_w: f32, view_h: f32) {
        let (fx, fy) = self.focus_world_px();
        self.view_w = view_w.max(64.0);
        self.view_h = view_h.max(64.0);
        self.x = fx - (self.view_w * 0.5) / self.zoom;
        self.y = fy - (self.view_h * 0.5) / self.zoom;
    }

    /// Punto focal en el plano del suelo (`z = 0`) en píxeles de mundo.
    #[inline]
    pub fn focus_world_px(&self) -> (f32, f32) {
        (
            self.x + (self.view_w * 0.5) / self.zoom,
            self.y + (self.view_h * 0.5) / self.zoom,
        )
    }

    /// Activa la cámara 3D preservando el punto focal actual.
    pub fn enable_orbit_3d(&mut self, view_w: f32, view_h: f32) {
        let (fx, fy) = self.focus_world_px();
        self.projection = Projection::Orbit3D;
        self.view_w = view_w.max(64.0);
        self.view_h = view_h.max(64.0);
        self.center_on(fx, fy, self.view_w, self.view_h);
    }

    /// Vectores base ortonormales `(right, up, back)` de la cámara en espacio de celdas `(X=Este, Y=Sur, Z=Arriba)`.
    #[inline]
    fn basis_3d(&self) -> ([f32; 3], [f32; 3], [f32; 3]) {
        let (sy, cy) = self.yaw.sin_cos();
        let (min, max) = self.pitch_limits();
        let p = self.pitch.clamp(min, max);
        let (sp, cp) = p.sin_cos();
        let right = [cy, sy, 0.0];
        let back = [-sy * cp, cy * cp, sp];
        let up = [sy * sp, -cy * sp, cp];
        (right, up, back)
    }

    #[inline]
    fn dist_cells(&self) -> f32 {
        let t_half = (self.perspective_fov() * 0.5).tan();
        let vh = self.view_h.max(64.0);
        (0.5 * vh) / (CELL_PX_REF * self.zoom.max(0.20) * t_half)
    }

    /// Convierte un desplazamiento de pantalla `(dsx, dsy)` en píxeles al desplazamiento correspondiente
    /// sobre el plano del suelo `(dwx, dwy)` respetando `yaw`, `pitch` y `zoom`.
    pub fn screen_delta_to_world(&self, dsx: f32, dsy: f32) -> (f32, f32) {
        match self.projection {
            Projection::TopDown => (dsx / self.zoom, dsy / self.zoom),
            Projection::Orbit3D => {
                let (sy, cy) = self.yaw.sin_cos();
                let sp = self.pitch.clamp(MIN_ORBIT_PITCH, MAX_ORBIT_PITCH).sin();
                let u = dsx / self.zoom;
                let v = dsy / (self.zoom * sp.max(0.35));
                // +dsx es derecha (`right = (cy, sy)`), +dsy es abajo en pantalla (`south_ground = (-sy, cy)`)
                (u * cy - v * sy, u * sy + v * cy)
            }
        }
    }

    /// Proyecta un punto 3D `(wx_px, wy_px, wz_px)` a coordenadas de pantalla `(sx, sy)`.
    pub fn world3_to_screen(&self, wx: f32, wy: f32, wz: f32) -> (f32, f32) {
        match self.projection {
            Projection::TopDown => ((wx - self.x) * self.zoom, (wy - self.y) * self.zoom),
            Projection::Orbit3D => {
                let (right, up, back) = self.basis_3d();
                let eye = self.perspective_eye();
                let rel = [
                    wx / CELL_PX_REF - eye[0],
                    wy / CELL_PX_REF - eye[1],
                    wz / CELL_PX_REF - eye[2],
                ];
                let ex = dot3(rel, right);
                let ey = dot3(rel, up);
                let ez_fwd = -dot3(rel, back);
                if self.first_person && ez_fwd <= 0.04 {
                    return (f32::NAN, f32::NAN);
                }
                let z_safe = ez_fwd.max(if self.first_person { 0.04 } else { 0.25 });
                let t_half = (self.perspective_fov() * 0.5).tan();
                let aspect = (self.view_w / self.view_h.max(1.0)).max(0.2);
                let ndc_x = ex / (z_safe * aspect * t_half);
                let ndc_y = ey / (z_safe * t_half);
                (
                    (ndc_x * 0.5 + 0.5) * self.view_w,
                    (0.5 - ndc_y * 0.5) * self.view_h,
                )
            }
        }
    }

    /// Mapea coordenadas de mundo `(wx, wy)` en el suelo (`z = 0`) a pantalla `(sx, sy)`.
    pub fn world_to_screen(&self, wx: f32, wy: f32) -> (f32, f32) {
        self.world3_to_screen(wx, wy, 0.0)
    }

    /// Inversa exacta de `world_to_screen`: intersecta el rayo de cámara con el plano del suelo `z = 0`.
    pub fn screen_to_world(&self, sx: f32, sy: f32) -> (f32, f32) {
        if self.first_person {
            return self.ground_hit(sx, sy).unwrap_or((f32::NAN, f32::NAN));
        }
        match self.projection {
            Projection::TopDown => (self.x + sx / self.zoom, self.y + sy / self.zoom),
            Projection::Orbit3D => {
                let vw = self.view_w.max(1.0);
                let vh = self.view_h.max(1.0);
                let ndc_x = (sx / vw) * 2.0 - 1.0;
                let ndc_y = 1.0 - (sy / vh) * 2.0;
                let aspect = vw / vh;
                let t_half = (self.perspective_fov() * 0.5).tan();

                let (right, up, back) = self.basis_3d();
                let eye = self.perspective_eye();
                let rx = -back[0] + right[0] * (ndc_x * aspect * t_half) + up[0] * (ndc_y * t_half);
                let ry = -back[1] + right[1] * (ndc_x * aspect * t_half) + up[1] * (ndc_y * t_half);
                let rz = -back[2] + right[2] * (ndc_x * aspect * t_half) + up[2] * (ndc_y * t_half);

                let denom = if rz < -0.01 { rz } else { -0.01 };
                let s = -eye[2] / denom;
                let hit_x = (eye[0] + s * rx) * CELL_PX_REF;
                let hit_y = (eye[1] + s * ry) * CELL_PX_REF;
                (hit_x, hit_y)
            }
        }
    }

    /// Convierte coordenadas de pantalla (px) a celda entera `(cx, cy)` de la rejilla.
    pub fn screen_to_cell(&self, sx: f32, sy: f32, cell_px: f32) -> (i32, i32) {
        let (wx, wy) = self.screen_to_world(sx, sy);
        ((wx / cell_px).floor() as i32, (wy / cell_px).floor() as i32)
    }

    /// Centra la cámara en un punto de mundo (lo deja en el centro exacto del viewport).
    pub fn center_on(&mut self, wx: f32, wy: f32, view_w: f32, view_h: f32) {
        self.view_w = view_w.max(64.0);
        self.view_h = view_h.max(64.0);
        self.x = wx - (self.view_w / self.zoom) * 0.5;
        self.y = wy - (self.view_h / self.zoom) * 0.5;
    }

    /// Encaja un volumen de mundo en un rectángulo físico libre de HUD.
    /// Mantiene órbita/proyección y no cambia el mundo ni el jugador.
    pub fn fit_world_box(&mut self, bounds: [f32; 4], height: f32, safe: [f32; 4], view: [f32; 2]) {
        let [x0, y0, x1, y1] = bounds;
        let [left, top, right, bottom] = safe;
        let (cx, cy) = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        let place = |cam: &mut Self, zoom: f32| {
            cam.zoom = zoom;
            cam.center_on(cx, cy, view[0], view[1]);
            let (wx, wy) = cam.screen_to_world((left + right) * 0.5, (top + bottom) * 0.5);
            cam.x += cx - wx;
            cam.y += cy - wy;
        };
        let mut low = 0.38;
        let mut high = 2.35;
        for _ in 0..18 {
            let zoom = (low + high) * 0.5;
            place(self, zoom);
            let mut fits = true;
            for x in [x0, x1] {
                for y in [y0, y1] {
                    for z in [0.0, height] {
                        let (sx, sy) = self.world3_to_screen(x, y, z);
                        fits &= sx >= left && sx <= right && sy >= top && sy <= bottom;
                    }
                }
            }
            if fits {
                low = zoom;
            } else {
                high = zoom;
            }
        }
        place(self, low);
    }

    /// Construye las matrices `view_proj` (perspectiva 3D) y `sun_view_proj` (shadow map ortográfico
    /// cuantizado a texels para cero parpadeo al desplazar la cámara) en unidades de celda (`1.0 = 32 px`).
    pub fn matrices_3d(&self, shadow_map_res: f32) -> Camera3dMatrices {
        self.matrices_3d_with_sun(shadow_map_res, [0.38, 0.52, 0.765])
    }

    /// Variante con dirección solar orbital dinámica para el ciclo día/atardecer/noche.
    pub fn matrices_3d_with_sun(
        &self,
        shadow_map_res: f32,
        raw_sun_dir: [f32; 3],
    ) -> Camera3dMatrices {
        let vw = self.view_w.max(64.0);
        let vh = self.view_h.max(64.0);
        let aspect = vw / vh;
        let (fx, fy) = self.focus_world_px();
        let focus_cells = [fx / CELL_PX_REF, fy / CELL_PX_REF, 0.0];

        let (right, up, back) = self.basis_3d();
        let dist = self.dist_cells();
        let eye_cells = self.perspective_eye();

        let view = view_from_basis(eye_cells, right, up, back);
        let near = if self.first_person {
            0.04
        } else {
            (dist - 36.0).max(1.2)
        };
        let far = dist + 96.0;
        let proj = perspective_gl(self.perspective_fov(), aspect, near, far);
        let view_proj = mul_mat4(proj, view);

        // Sol orbital (con elevación mínima de seguridad para que el shadow map nunca estire texels al infinito)
        let mut sx = raw_sun_dir[0];
        let mut sy = raw_sun_dir[1];
        if sx * sx + sy * sy < 0.02 {
            sx = 0.38;
            sy = 0.52;
        }
        let sz = raw_sun_dir[2].max(0.32);
        let sun_dir = normalize3([sx, sy, sz]);
        let sun_right = normalize3([sun_dir[1], -sun_dir[0], 0.0]);
        // `sun_right × sun_up = -sun_dir` para mantener la misma orientación `GL_CCW` que la cámara principal
        let sun_up = normalize3(cross3(sun_right, sun_dir));

        // Radio de sombra adaptado al zoom, cuantizado al tamaño de texel en espacio de luz (0 shimmer!)
        let radius = (22.0 / self.zoom.clamp(0.42, 2.2)).clamp(11.0, 34.0);
        let texel = (radius * 2.0) / shadow_map_res.max(256.0);
        let cx_l = dot3(focus_cells, sun_right);
        let cy_l = dot3(focus_cells, sun_up);
        let cx_snap = (cx_l / texel).round() * texel;
        let cy_snap = (cy_l / texel).round() * texel;
        let snapped_center = [
            focus_cells[0] + sun_right[0] * (cx_snap - cx_l) + sun_up[0] * (cy_snap - cy_l),
            focus_cells[1] + sun_right[1] * (cx_snap - cx_l) + sun_up[1] * (cy_snap - cy_l),
            focus_cells[2] + sun_right[2] * (cx_snap - cx_l) + sun_up[2] * (cy_snap - cy_l),
        ];

        let sun_dist = 32.0;
        let sun_eye = [
            snapped_center[0] + sun_dir[0] * sun_dist,
            snapped_center[1] + sun_dir[1] * sun_dist,
            snapped_center[2] + sun_dir[2] * sun_dist,
        ];
        let sun_view = view_from_basis(sun_eye, sun_right, sun_up, sun_dir);
        let sun_proj = ortho_gl(-radius, radius, -radius, radius, 2.0, 68.0);
        let sun_view_proj = mul_mat4(sun_proj, sun_view);

        Camera3dMatrices {
            view_proj,
            sun_view_proj,
            eye_cells,
            focus_cells,
            sun_dir,
        }
    }
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn normalize3(v: [f32; 3]) -> [f32; 3] {
    let l = dot3(v, v).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

/// Matriz View column-major donde `eye_space = (dot(p - eye, right), dot(p - eye, up), dot(p - eye, back))`.
/// En OpenGL estándar la cámara mira hacia `-Z_eye`, que coincide con `-back = forward` (`ez = dot(p - eye, back) < 0`).
fn view_from_basis(eye: [f32; 3], right: [f32; 3], up: [f32; 3], back: [f32; 3]) -> [f32; 16] {
    let tx = -dot3(eye, right);
    let ty = -dot3(eye, up);
    let tz = -dot3(eye, back);
    [
        right[0], up[0], back[0], 0.0, right[1], up[1], back[1], 0.0, right[2], up[2], back[2],
        0.0, tx, ty, tz, 1.0,
    ]
}

/// Matriz Perspective OpenGL / WebGL2 (`NDC z` en `[-1, +1]`), column-major.
fn perspective_gl(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> [f32; 16] {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let nf = 1.0 / (near - far);
    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (far + near) * nf,
        -1.0,
        0.0,
        0.0,
        2.0 * far * near * nf,
        0.0,
    ]
}

/// Matriz Orthographic OpenGL / WebGL2 (`NDC z` en `[-1, +1]`), column-major.
fn ortho_gl(left: f32, right: f32, bottom: f32, top: f32, near: f32, far: f32) -> [f32; 16] {
    let rl = 1.0 / (right - left);
    let tb = 1.0 / (top - bottom);
    let fn_inv = 1.0 / (far - near);
    [
        2.0 * rl,
        0.0,
        0.0,
        0.0,
        0.0,
        2.0 * tb,
        0.0,
        0.0,
        0.0,
        0.0,
        -2.0 * fn_inv,
        0.0,
        -(right + left) * rl,
        -(top + bottom) * tb,
        -(far + near) * fn_inv,
        1.0,
    ]
}

/// Producto de matrices `4×4` column-major (`a * b`).
fn mul_mat4(a: [f32; 16], b: [f32; 16]) -> [f32; 16] {
    let mut out = [0.0f32; 16];
    for col in 0..4 {
        for row in 0..4 {
            let mut sum = 0.0;
            for k in 0..4 {
                sum += a[k * 4 + row] * b[col * 4 + k];
            }
            out[col * 4 + row] = sum;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_box_fits_free_hud_area_across_scales_and_orbits() {
        for projection in [Projection::TopDown, Projection::Orbit3D] {
            for (w, h) in [
                (1100.0f32, 820.0f32),
                (1600.0, 1200.0),
                (1280.0, 720.0),
                (1920.0, 1080.0),
            ] {
                for wanted in [1.0f32, 1.25, 1.5] {
                    let scale = wanted.min(w / 800.0).min(h / 600.0);
                    let safe = [
                        20.0 * scale,
                        112.0 * scale,
                        w - 256.0 * scale,
                        h - 116.0 * scale,
                    ];
                    for yaw in [DEFAULT_ORBIT_YAW, -0.63, 1.10] {
                        let mut cam = Camera::new(0.0, 0.0, 2.35);
                        cam.projection = projection;
                        cam.yaw = yaw;
                        cam.fit_world_box([-144.0, -32.0, 1008.0, 672.0], 96.0, safe, [w, h]);
                        for x in [-144.0, 1008.0] {
                            for y in [-32.0, 672.0] {
                                for z in [0.0, 96.0] {
                                    let (sx, sy) = cam.world3_to_screen(x, y, z);
                                    assert!(sx>=safe[0]-0.1 && sx<=safe[2]+0.1 && sy>=safe[1]-0.1 && sy<=safe[3]+0.1,
                                    "box outside safe area: {projection:?} {w}x{h} scale={scale} yaw={yaw} zoom={} point={sx},{sy} safe={safe:?}",cam.zoom);
                                }
                            }
                        }
                        let (wx, wy) = cam
                            .screen_to_world((safe[0] + safe[2]) * 0.5, (safe[1] + safe[3]) * 0.5);
                        assert!((wx - 432.0).abs() < 0.01 && (wy - 320.0).abs() < 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn orbit3d_screen_world_roundtrip_exact() {
        let mut cam = Camera::new(0.0, 0.0, 1.85);
        cam.enable_orbit_3d(1280.0, 720.0);
        cam.yaw = -0.63;
        cam.pitch = 0.74;
        cam.center_on(412.0, 308.0, 1280.0, 720.0);

        for (sx, sy) in [
            (640.0, 360.0),
            (210.0, 180.0),
            (1040.0, 560.0),
            (95.0, 610.0),
        ] {
            let (wx, wy) = cam.screen_to_world(sx, sy);
            let (rx, ry) = cam.world_to_screen(wx, wy);
            assert!((rx - sx).abs() < 1e-2, "sx mismatch: {} vs {}", rx, sx);
            assert!((ry - sy).abs() < 1e-2, "sy mismatch: {} vs {}", ry, sy);
        }
    }
}
