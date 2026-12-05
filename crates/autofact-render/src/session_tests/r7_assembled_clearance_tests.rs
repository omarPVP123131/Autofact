use super::*;
use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
// Mirror the shared main/shadow vertex transform, including pitch and yaw.
fn transformed(v: &[f32], i: &[f32], cx: f32, cy: f32, yaw: f32) -> [f32; 3] {
    let p = [v[0] * i[4], v[1] * i[5], v[2] * i[6]];
    let (sp, cp) = i[7].sin_cos();
    let (s, c) = i[3].sin_cos();
    let q = [p[0] * cp + p[2] * sp, p[1], -p[0] * sp + p[2] * cp];
    let x = q[0] * c - q[1] * s + i[0] - cx;
    let y = q[0] * s + q[1] * c + i[1] - cy;
    let (s, c) = yaw.sin_cos();
    [x * c + y * s, -x * s + y * c, q[2] + i[2]]
}
#[test]
fn r7_actual_assembled_parts_clear_sampled_port_throats() {
    use mesh3d::{MeshId, MeshLibrary, VERT_FLOATS};
    let lib = MeshLibrary::build();
    let mut hits: BTreeMap<String, u64> = BTreeMap::new();
    let mut poses = 0;
    let mut examples = Vec::new();
    for kind in 0..5 {
        for dir in [Dir::East, Dir::South, Dir::West, Dir::North] {
            let mut w = World::new();
            let size = if kind == 0 {
                1
            } else if kind == 1 {
                2
            } else {
                kind
            };
            let id = match kind {
                0 => w.spawn_miner_dir(8, 8, dir, 0.2, ItemType::Ore),
                1 => w.spawn_smelter(8, 8, dir, 100.),
                _ => w.spawn_assembler_tier(
                    8,
                    8,
                    kind as u8 - 1,
                    dir,
                    autofact_core::RecipeId::IronGear,
                ),
            };
            let size = if kind >= 2 { kind } else { size };
            let mut s = Session::new(w, HudConfig::from_preset("immersive"), 1920, 1080);
            s.enable_3d_camera(1920, 1080);
            let mut scene = Vec::new();
            let half = size as f32 / 2.;
            let (cx, cy) = (8. + half, 8. + half);
            let yaw = dir.quarter_turns_from_east() as f32 * FRAC_PI_2;
            let parts: &[MeshId] = match kind {
                0 => &[
                    MeshId::MinerBase,
                    MeshId::MinerAuger,
                    MeshId::MinerRam,
                    MeshId::MinerGear,
                ],
                1 => &[
                    MeshId::SmelterHall,
                    MeshId::SmelterCrucible,
                    MeshId::SmelterFan,
                ],
                2 => &[MeshId::AssemblerBody, MeshId::AssemblerWelder],
                3 => &[MeshId::AssemblerBodyMk2, MeshId::AssemblerWelder],
                _ => &[MeshId::AssemblerBodyMk3, MeshId::AssemblerWelder],
            };
            for phase in 0..16 {
                s.machine_motion.insert(id, phase as f32 * 0.137);
                s.pack_3d_scene(2048., &mut scene);
                poses += 1;
                for &mesh in parts {
                    let key = format!("{mesh:?}");
                    hits.entry(key.clone()).or_default();
                    let r = lib.ranges[mesh as usize];
                    let insts = &s.mesh_buckets_buf[mesh as usize];
                    assert_eq!(insts.len(), 12, "missing/culled part {mesh:?}");
                    for tri in lib.indices
                        [r.index_offset as usize..(r.index_offset + r.index_count) as usize]
                        .chunks_exact(3)
                    {
                        let pts: Vec<_> = tri
                            .iter()
                            .map(|&j| {
                                transformed(
                                    &lib.verts[j as usize * VERT_FLOATS..],
                                    insts,
                                    cx,
                                    cy,
                                    yaw,
                                )
                            })
                            .collect();
                        if pts.iter().all(|p| p[2] <= 0.181 + 1e-5)
                            || pts.iter().all(|p| p[2] >= 0.419 - 1e-5)
                        {
                            continue;
                        }
                        for (axis, sign) in [(0, 1.0f32), (0, -1.), (1, 1.), (1, -1.)] {
                            if kind == 0 && (axis != 0 || sign < 0.) {
                                continue;
                            }
                            for k in 0..size {
                                let t = k as f32 + 0.5 - half;
                                let mut lo = [0.; 3];
                                let mut hi = [0.; 3];
                                lo[axis] = ((half - 0.39) * sign).min((half + 0.001) * sign);
                                hi[axis] = ((half - 0.39) * sign).max((half + 0.001) * sign);
                                lo[1 - axis] = t - 0.245;
                                hi[1 - axis] = t + 0.245;
                                lo[2] = 0.181;
                                hi[2] = 0.419;
                                let separated = (0..3).any(|j| {
                                    pts.iter().all(|p| p[j] <= lo[j] + 1e-5)
                                        || pts.iter().all(|p| p[j] >= hi[j] - 1e-5)
                                });
                                if !separated {
                                    *hits.get_mut(&key).unwrap() += 1;
                                    if examples.len() < 12 {
                                        examples.push(format!("{mesh:?} dir={dir:?} phase={phase} axis={axis} sign={sign} cell_port={k} {pts:?}"));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let total: u64 = hits.values().sum();
    let json = format!(
        "{{\"poses\":{poses},\"overlap_candidates\":{total},\"by_part\":{{{}}}}}\n",
        hits.iter()
            .map(|(k, v)| format!("\"{k}\":{v}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    if let Ok(path) = std::env::var("AUTOFACT_R7_AUDIT") {
        std::fs::write(path, &json).unwrap();
    }
    println!("R7_ASSEMBLED {json}");
    assert_eq!(
        total, 0,
        "conservative triangle/throat overlap candidates: {examples:#?}"
    );
}
