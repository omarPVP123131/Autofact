//! TEST-ONLY prototype: conservative light/geometry contracts, not a render optimization.
//! Coarse orientation-independent bounds deliberately keep false positives.
//! No shader, draw call, scene packet or production light list uses these functions.
use crate::mesh3d::{MeshLibrary, VERT_FLOATS};

const DOMAIN: f64 = 1_000_000.0;
#[derive(Clone, Copy, Debug)]
struct Bounds {
    center: [f64; 3],
    extent: f64,
}

fn local_envelope(lib: &MeshLibrary, mesh: usize) -> Option<[f64; 3]> {
    let range = lib.ranges.get(mesh)?;
    let indices = lib
        .indices
        .get(range.index_offset as usize..(range.index_offset + range.index_count) as usize)?;
    if indices.is_empty() {
        return None;
    }
    // Connection shader may collapse aprons to local origin or lower rail z to .078.
    let mut envelope = [0.0f64, 0.0, 0.078];
    for &index in indices {
        let pos = lib
            .verts
            .get(index as usize * VERT_FLOATS..index as usize * VERT_FLOATS + 3)?;
        for axis in 0..3 {
            if !pos[axis].is_finite() {
                return None;
            }
            envelope[axis] = envelope[axis].max(f64::from(pos[axis]).abs());
        }
    }
    Some(envelope)
}

fn instance_bounds(envelope: [f64; 3], inst: &[f32; 12]) -> Option<Bounds> {
    if !inst.iter().all(|x| x.is_finite()) || !envelope.iter().all(|x| x.is_finite() && *x >= 0.0) {
        return None;
    }
    // Each component after pitch/yaw is bounded by sum(abs(local_i * scale_i)).
    // Works for signed/zero/nonuniform scales and cargo's special zero pitch.
    let extent = (0..3)
        .map(|i| envelope[i] * f64::from(inst[i + 4]).abs())
        .sum::<f64>();
    let center = [f64::from(inst[0]), f64::from(inst[1]), f64::from(inst[2])];
    let magnitude = center.iter().map(|x| x.abs()).fold(extent, f64::max);
    if magnitude + extent >= DOMAIN {
        return None;
    }
    let padding = 64.0 * f64::from(f32::EPSILON) * (1.0 + magnitude + extent);
    Some(Bounds {
        center,
        extent: extent + padding,
    })
}

fn may_influence(bounds: Option<Bounds>, light: [f32; 4]) -> bool {
    let Some(bounds) = bounds else {
        return true;
    };
    if !light
        .iter()
        .all(|x| x.is_finite() && f64::from(*x).abs() < DOMAIN)
    {
        return true;
    }
    let radius = f64::from(light[3].max(0.1)); // Exactly the shader radius floor.
    let magnitude = light
        .iter()
        .map(|x| f64::from(*x).abs())
        .fold(radius + bounds.extent, f64::max)
        + bounds.center.iter().map(|x| x.abs()).fold(0.0, f64::max);
    let padding = 64.0 * f64::from(f32::EPSILON) * (1.0 + magnitude);
    let mut distance2 = 0.0;
    for (axis, value) in light.iter().take(3).enumerate() {
        let delta = (f64::from(*value) - bounds.center[axis]).abs() - bounds.extent;
        distance2 += delta.max(0.0).powi(2);
    }
    // Keep tangent and uncertain cases; shader uses strict distance2 < radius2.
    distance2 <= (radius + padding).powi(2)
}

fn ordered_mask(bounds: Option<Bounds>, lights: &[[f32; 4]]) -> Option<u32> {
    if lights.len() > 24 {
        return None;
    } // Unsupported schema: caller must use original path.
    Some(lights.iter().enumerate().fold(0, |mask, (i, light)| {
        mask | (u32::from(may_influence(bounds, *light)) << i)
    }))
}

#[path = "light_bounds_contract_tests.rs"]
mod tests;

#[path = "light_opportunity_audit.rs"]
pub(crate) mod opportunity;

#[cfg(all(feature = "gpu-window", unix, not(target_os = "macos")))]
#[path = "gpu_instance_light_masks.rs"]
pub(crate) mod gpu_masks;
