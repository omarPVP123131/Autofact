use super::*;
use crate::mesh3d::MESH_COUNT;

fn inst() -> [f32; 12] {
    [0., 0., 0., 0., 1., 1., 1., 0., 1., 1., 1., 0.]
}

// CPU reference of POSITION operations only in mesh3d.vert.glsl. Not a GPU certificate.
fn reference_position(mut p: [f32; 3], material: f32, i: &[f32; 12]) -> [f32; 3] {
    if i[11] >= 8.0 && i[11] < 12.0 {
        let mask = (i[11] - 8.0 + 0.1) as i32;
        let bit = if p[1] < 0.0 { 1 } else { 2 };
        let inlet = mask & bit != 0;
        if (material - 0.186).abs() < 0.001 {
            if !inlet {
                p = [0.0; 3];
            }
        } else if inlet && p[1].abs() > 0.28 && p[2] > 0.065 && p[2] < 0.22 {
            p[2] = p[2].min(0.078);
        }
    } else if (material - 0.186).abs() < 0.001 {
        p = [0.0; 3];
    }
    let p = [p[0] * i[4], p[1] * i[5], p[2] * i[6]];
    let pitch = if i[11] >= 64.0 && i[11] < 68.0 {
        0.0
    } else {
        i[7]
    };
    let (sp, cp) = pitch.sin_cos();
    let q = [p[0] * cp + p[2] * sp, p[1], -p[0] * sp + p[2] * cp];
    let (sy, cy) = i[3].sin_cos();
    [
        q[0] * cy - q[1] * sy + i[0],
        q[0] * sy + q[1] * cy + i[1],
        q[2] + i[2],
    ]
}

#[test]
fn all_mesh_vertices_fit_across_rotations_reflections_connections_and_cargo() {
    let lib = MeshLibrary::build();
    let mut samples = vec![inst()];
    for glow in [0., 8., 9., 10., 11., 64., 65., 66., 67.] {
        samples.push([
            123.0, -234.0, 3.0, 1.43, 2.0, -3.0, 0.1, -0.91, 1., 1., 1., glow,
        ]);
    }
    samples.push([
        -50., 300., -20., -3.14159, -0.2, 0., -5., 2.7, 1., 1., 1., 0.,
    ]);
    samples.push([0., 0., 0., 1000., 0., 0., 0., -1000., 1., 1., 1., 0.]);
    let mut checked = 0;
    for mesh in 0..MESH_COUNT {
        let envelope = local_envelope(&lib, mesh).expect("all current meshes have finite geometry");
        let range = lib.ranges[mesh];
        for sample in &samples {
            let b = instance_bounds(envelope, sample).unwrap();
            for &index in &lib.indices
                [range.index_offset as usize..(range.index_offset + range.index_count) as usize]
            {
                let v = &lib.verts[index as usize * VERT_FLOATS..][..VERT_FLOATS];
                let p = reference_position([v[0], v[1], v[2]], v[9], sample);
                assert!(
                    p.iter()
                        .enumerate()
                        .all(|(a, v)| (f64::from(*v) - b.center[a]).abs() <= b.extent),
                    "mesh={mesh} sample={sample:?} vertex={p:?} bounds={b:?}"
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 100_000);
    println!(
        "LIGHT_BOUNDS_VERTEX_CASES={checked} meshes={MESH_COUNT} transforms={}",
        samples.len()
    );
}

#[test]
fn keeps_tangent_inside_and_drops_only_clearly_separated_spheres() {
    let b = Some(Bounds {
        center: [0.; 3],
        extent: 1.,
    });
    assert!(may_influence(b, [2., 0., 0., 1.]));
    assert!(may_influence(b, [1.9999, 0., 0., 1.]));
    assert!(may_influence(b, [1.5, 1.5, 1.5, 1.]));
    assert!(!may_influence(b, [3., 0., 0., 1.]));
    assert!(!may_influence(b, [2., 2., 2., 1.]));
    assert!(may_influence(b, [0., 0., 0., 0.]));
}

#[test]
fn uncertain_or_unsupported_inputs_keep_original_lights() {
    assert!(may_influence(None, [100., 0., 0., 1.]));
    let b = instance_bounds([1.; 3], &inst());
    for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e20] {
        for axis in 0..4 {
            let mut light = [100., 0., 0., 1.];
            light[axis] = value;
            assert!(may_influence(b, light));
        }
        let mut sample = inst();
        sample[0] = value;
        assert!(instance_bounds([1.; 3], &sample).is_none());
    }
    assert!(instance_bounds([f64::NAN, 1., 1.], &inst()).is_none());
    let mut sample = inst();
    sample[4] = f32::MAX;
    assert!(instance_bounds([10.; 3], &sample).is_none());
    assert!(ordered_mask(b, &[[0.; 4]; 25]).is_none());
    assert_eq!(
        ordered_mask(None, &[[100., 0., 0., 1.]; 24]),
        Some(0x00ff_ffff)
    );
}

#[test]
fn negative_and_zero_radius_use_shader_floor_not_an_empty_sphere() {
    let b = Some(Bounds {
        center: [0.; 3],
        extent: 0.,
    });
    for r in [-2., -0., 0., 0.01, 0.1] {
        assert!(may_influence(b, [0.099, 0., 0., r]));
        assert!(!may_influence(b, [0.2, 0., 0., r]));
    }
}

#[test]
fn bits_preserve_original_slots_and_accumulation_order() {
    let b = Some(Bounds {
        center: [0.; 3],
        extent: 1.,
    });
    let lights = [
        [100., 0., 0., 1.],
        [0., 0., 0., 1.],
        [0., 100., 0., 1.],
        [0., 0., 0., 1.],
    ];
    assert_eq!(ordered_mask(b, &lights), Some(0b1010));
    let kept: Vec<_> = (0..lights.len())
        .filter(|i| ordered_mask(b, &lights).unwrap() & (1 << i) != 0)
        .collect();
    assert_eq!(kept, vec![1, 3]);
    assert_eq!(ordered_mask(b, &[]), Some(0));
}

#[test]
fn sampled_f32_shader_influences_are_never_rejected_near_boundaries() {
    let b = Some(Bounds {
        center: [10., -20., 2.],
        extent: 1.,
    });
    let mut influencing = 0;
    for x in -12..=12 {
        for y in -12..=12 {
            let light = [10.0 + x as f32 * 0.2, -20.0 + y as f32 * 0.2, 2.0, 0.83];
            for vertex in [
                [9f32, -21., 1.],
                [11., -19., 3.],
                [10., -20., 2.],
                [11., -20., 2.],
            ] {
                let d = [
                    light[0] - vertex[0],
                    light[1] - vertex[1],
                    light[2] - vertex[2],
                ];
                let dist2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                if dist2 < light[3] * light[3] {
                    influencing += 1;
                    assert!(may_influence(b, light));
                }
            }
        }
    }
    assert!(influencing > 100);
}

#[test]
fn bounds_are_translation_covariant_in_validated_domain() {
    let a = instance_bounds([1., 2., 3.], &inst()).unwrap();
    let mut translated = inst();
    translated[..3].copy_from_slice(&[500., -200., 3.]);
    let b = instance_bounds([1., 2., 3.], &translated).unwrap();
    for light in [[20., 0., 0., 1.], [0., 0., 0., 1.]] {
        let moved = [light[0] + 500., light[1] - 200., light[2] + 3., light[3]];
        assert_eq!(may_influence(Some(a), light), may_influence(Some(b), moved));
    }
}

#[test]
fn triangle_interior_can_be_lit_even_when_all_vertices_are_outside() {
    let triangle = [[-10.0f32, -10.0, 0.0], [10.0, -10.0, 0.0], [0.0, 10.0, 0.0]];
    assert!(triangle.iter().all(|v| v[0] * v[0] + v[1] * v[1] > 1.0));
    let b = Some(Bounds {
        center: [0.; 3],
        extent: 10.0,
    });
    assert!(may_influence(b, [0., 0., 0., 1.]));
    // Never use "none of the vertices is lit" to discard a light for a triangle.
}

#[test]
fn invalid_mesh_index_never_produces_a_rejection_bound() {
    let lib = MeshLibrary::build();
    assert!(local_envelope(&lib, MESH_COUNT).is_none());
}

fn position_shader_fingerprint(shader: &str) -> u64 {
    // Git Windows checkout may use CRLF. Normalize only that representation;
    // do not trim whitespace, comments, standalone CR or actual shader edits.
    shader
        .replace("\r\n", "\n")
        .bytes()
        .fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn position_reference_requires_review_when_vertex_shader_changes() {
    let shader = include_str!("../shaders/mesh3d.vert.glsl");
    // Change-detection gate, not a security hash. Review the position model, apron
    // lowering, cargo special pitch and padding before updating this fingerprint.
    let fingerprint = position_shader_fingerprint(shader);
    assert_eq!(
        fingerprint, 0x4ce70bd3797654df,
        "Vertex shader changed: review geometric contracts before accepting"
    );
}

#[test]
fn position_fingerprint_normalizes_crlf_but_still_detects_shader_edits() {
    let lf = include_str!("../shaders/mesh3d.vert.glsl").replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    assert_eq!(position_shader_fingerprint(&lf), 0x4ce70bd3797654df);
    assert_eq!(
        position_shader_fingerprint(&lf),
        position_shader_fingerprint(&crlf)
    );
    let edited = lf.replacen("0.078", "0.079", 1);
    assert_ne!(edited, lf, "Regression mutation must change the shader");
    assert_ne!(
        position_shader_fingerprint(&lf),
        position_shader_fingerprint(&edited)
    );
    assert_ne!(
        position_shader_fingerprint(&lf),
        position_shader_fingerprint(&(lf + "\r"))
    );
}
