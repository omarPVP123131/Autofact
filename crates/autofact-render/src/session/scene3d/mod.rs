//! Scene-packet orchestrator. Phases retain the original instance/light ordering.
use super::*;
use std::f32::consts::{FRAC_PI_2, TAU};
mod helpers;
use helpers::*;
mod engineer;
mod header;
mod infrastructure;
mod machines;
mod overlays;
mod particles;
mod remote_engineer;
mod terrain;

#[derive(Default)]
struct SceneLights {
    values: [[f32; SCENE3D_LIGHT_FLOATS]; 24],
    len: usize,
}
impl SceneLights {
    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, x: f32, y: f32, z: f32, radius: f32, r: f32, g: f32, b: f32, intensity: f32) {
        if self.len < self.values.len() {
            self.values[self.len] = [x, y, z, radius, r, g, b, intensity];
            self.len += 1;
        }
    }
}
impl Session {
    /// Assemble the shared OpenGL/WebGL packet without mutating the simulation.
    pub fn pack_3d_scene(&mut self, shadow_map_res: f32, out: &mut Vec<f32>) {
        out.clear();
        for bucket in &mut self.mesh_buckets_buf {
            bucket.clear();
        }
        let (night, twilight, hours, sun) = self.solar_state();
        self.night_mode = night > 0.45;
        let mats = self.cam.matrices_3d_with_sun(shadow_map_res, sun);
        self.pack_scene_header(&mats, night, twilight, hours, out);
        self.pack_scene_terrain(&mats, night, out);
        let mut lights = SceneLights::default();
        self.pack_scene_machines(&mats, night, &mut lights);
        self.pack_scene_infrastructure(&mats, &mut lights);
        self.pack_scene_engineer(night, &mut lights, out);
        self.pack_remote_engineer();
        self.pack_scene_overlays(out);
        // Volcar conteos e instancias contiguas por `MeshId` (`0..MESH_COUNT` -> `out[SCENE3D_COUNTS_OFFSET..]`)
        let mut total_inst_floats = 0usize;
        for (i, b) in self.mesh_buckets_buf.iter().enumerate() {
            out[SCENE3D_COUNTS_OFFSET + i] = (b.len() / SCENE3D_INST_FLOATS) as f32;
            total_inst_floats += b.len();
        }
        out.reserve(
            total_inst_floats
                + lights.len * SCENE3D_LIGHT_FLOATS
                + self.vfx.particles.len() * SCENE3D_PARTICLE_FLOATS
                + 256,
        );
        for b in &self.mesh_buckets_buf {
            out.extend_from_slice(b);
        }

        // Volcar luces puntuales físicas cálidas (`out[94]`)
        out[94] = lights.len as f32;
        for l in &lights.values[..lights.len] {
            out.extend_from_slice(l);
        }

        self.append_scene_particles(&mats, out);
    }
}
