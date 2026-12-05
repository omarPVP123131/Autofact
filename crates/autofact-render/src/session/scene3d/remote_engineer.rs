//! Remote articulated engineer, cyan equipment for player identity. Render-only.
use super::*;
impl Session {
    pub(super) fn pack_remote_engineer(&mut self) {
        let Some([x, y, angle, phase]) = self.remote_engineer else {
            return;
        };
        let x = x / CELL as f32;
        let y = y / CELL as f32;
        let z = if self
            .world
            .belt_at(x.floor() as i32, y.floor() as i32)
            .is_some()
        {
            0.176
        } else {
            0.004
        };
        let (s, c) = angle.sin_cos();
        for (mesh, lx, ly, stride) in [
            (MeshId::EngTorsoHead, 0., 0., 0.),
            (MeshId::EngLeg, 0., -0.09, phase.sin() * 0.45),
            (MeshId::EngLeg, 0., 0.09, -phase.sin() * 0.45),
            (MeshId::EngArmL, 0., -0.20, -phase.sin() * 0.3),
            (MeshId::EngArmR, 0., 0.20, phase.sin() * 0.3),
        ] {
            push_inst(
                &mut self.mesh_buckets_buf,
                mesh,
                x + lx * c - ly * s,
                y + lx * s + ly * c,
                z + 0.45,
                angle,
                1.,
                1.,
                1.,
                stride,
                0.35,
                0.85,
                1.,
                0.12,
            );
        }
    }
}
