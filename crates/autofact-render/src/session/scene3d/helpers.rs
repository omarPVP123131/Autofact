//! Pure scene-packet geometry helpers.
use super::*;

#[inline]
pub(super) fn item_mesh_id(ik: ItemType) -> MeshId {
    match ik {
        ItemType::Ore => MeshId::ItemOre,
        ItemType::Plate => MeshId::ItemIngot,
        ItemType::CopperOre => MeshId::ItemCopperOre,
        ItemType::CopperPlate => MeshId::ItemCopperPlate,
        ItemType::CopperWire => MeshId::ItemWire,
        ItemType::IronGear => MeshId::ItemGear,
        ItemType::Circuit => MeshId::ItemCircuit,
        ItemType::Coal => MeshId::ItemCoal,
        ItemType::Wood => MeshId::ItemWood,
    }
}

#[inline]
pub(super) fn item_filter_tint(ik: ItemType) -> (f32, f32, f32) {
    match ik {
        ItemType::Ore => (1.00, 0.52, 0.16),
        ItemType::Plate => (0.42, 0.86, 1.00),
        ItemType::CopperOre => (0.18, 0.92, 0.68),
        ItemType::CopperPlate => (0.96, 0.54, 0.28),
        ItemType::CopperWire => (1.00, 0.64, 0.22),
        ItemType::IronGear => (0.72, 0.82, 0.96),
        ItemType::Circuit => (0.20, 0.98, 0.72),
        ItemType::Coal => (0.56, 0.68, 0.84),
        ItemType::Wood => (0.86, 0.58, 0.28),
    }
}

/// Frustum Culling 3D exacto en espacio de recorte (`mats.view_proj` column-major)
/// con margen horizontal de sombra solar (`pad = 5.0` celdas) para evitar popping de sombras.
#[inline]
pub(super) fn aabb_in_frustum(
    vp: &[f32; 16],
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
    max_z: f32,
) -> bool {
    let pad = 5.0f32;
    let xs = [min_x - pad, max_x + pad];
    let ys = [min_y - pad, max_y + pad];
    let zs = [-0.25f32, max_z];
    let mut out_left = 0u8;
    let mut out_right = 0u8;
    let mut out_bottom = 0u8;
    let mut out_top = 0u8;
    let mut out_behind = 0u8;
    for &x in &xs {
        for &y in &ys {
            for &z in &zs {
                let cx = vp[0] * x + vp[4] * y + vp[8] * z + vp[12];
                let cy = vp[1] * x + vp[5] * y + vp[9] * z + vp[13];
                let cw = vp[3] * x + vp[7] * y + vp[11] * z + vp[15];
                let lim = cw.abs() * 1.06 + 0.05;
                if cw <= 0.001 {
                    out_behind += 1;
                }
                if cx < -lim {
                    out_left += 1;
                }
                if cx > lim {
                    out_right += 1;
                }
                if cy < -lim {
                    out_bottom += 1;
                }
                if cy > lim {
                    out_top += 1;
                }
            }
        }
    }
    out_left < 8 && out_right < 8 && out_bottom < 8 && out_top < 8 && out_behind < 8
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn push_inst(
    buckets: &mut [Vec<f32>; MESH_COUNT],
    id: MeshId,
    tx: f32,
    ty: f32,
    tz: f32,
    yaw: f32,
    sx: f32,
    sy: f32,
    sz: f32,
    pitch: f32,
    tr: f32,
    tg: f32,
    tb: f32,
    glow: f32,
) {
    buckets[id as usize].extend_from_slice(&[tx, ty, tz, yaw, sx, sy, sz, pitch, tr, tg, tb, glow]);
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn push_laser_beam(
    buckets: &mut [Vec<f32>; MESH_COUNT],
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    tr: f32,
    tg: f32,
    tb: f32,
    alpha: f32,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    let horiz = dx.hypot(dy);
    let dist3d = (horiz * horiz + dz * dz).sqrt();
    if dist3d < 0.04 {
        return;
    }
    let yaw = dy.atan2(dx);
    let pitch = (-dz).atan2(horiz.max(1e-4));
    push_inst(
        buckets,
        MeshId::LaserBeam,
        a[0],
        a[1],
        a[2],
        yaw,
        dist3d,
        radius,
        radius,
        pitch,
        tr,
        tg,
        tb,
        -alpha.clamp(0.08, 0.98),
    );
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub(super) fn push_cable(
    buckets: &mut [Vec<f32>; MESH_COUNT],
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    tr: f32,
    tg: f32,
    tb: f32,
    glow: f32,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let dz = b[2] - a[2];
    let horiz = dx.hypot(dy);
    let dist3d = (horiz * horiz + dz * dz).sqrt();
    if dist3d < 0.08 {
        return;
    }
    let yaw = dy.atan2(dx);
    let pitch = (-dz).atan2(horiz.max(1e-4));
    let sag = (0.14 + 0.032 * dist3d).clamp(0.18, 0.56);
    push_inst(
        buckets,
        MeshId::PowerCable,
        a[0],
        a[1],
        a[2],
        yaw,
        dist3d,
        radius,
        sag,
        pitch,
        tr,
        tg,
        tb,
        glow,
    );
}
