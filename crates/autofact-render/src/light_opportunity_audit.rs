//! Read-only CPU opportunity audit. No masks are uploaded or used by a shader.
use super::*;
use crate::{
    FIRST_TRANSLUCENT_MESH, MESH_COUNT, SCENE3D_COUNTS_OFFSET, SCENE3D_HEADER_FLOATS,
    SCENE3D_INST_FLOATS, SCENE3D_LIGHT_FLOATS, SCENE3D_PARTICLE_FLOATS,
};
use std::{
    fs::File,
    io::{BufWriter, Write},
    path::Path,
    time::Instant,
};

struct Layout {
    batches: Vec<(usize, usize, usize)>, // mesh, first instance float, instance count
    lights: Vec<[f32; 4]>,
    instances: usize,
}
fn nat(x: f32) -> Result<usize, String> {
    if !x.is_finite() || x < 0.0 || x.fract() != 0.0 || x > 1_000_000.0 {
        return Err("Invalid scene count in light opportunity audit".into());
    }
    Ok(x as usize)
}
fn layout(scene: &[f32]) -> Result<Layout, String> {
    if scene.len() < SCENE3D_HEADER_FLOATS {
        return Err("Truncated scene header".into());
    }
    let n = nat(scene[94])?;
    if n > 24 {
        return Err("More than 24 lights in scene schema".into());
    }
    let mut batches = Vec::new();
    let mut cursor = SCENE3D_HEADER_FLOATS;
    let mut instances = 0;
    for mesh in 0..MESH_COUNT {
        let count = nat(scene[SCENE3D_COUNTS_OFFSET + mesh])?;
        if mesh < FIRST_TRANSLUCENT_MESH && count > 0 {
            batches.push((mesh, cursor, count));
            instances += count;
        }
        cursor += count * SCENE3D_INST_FLOATS;
    }
    if cursor + n * SCENE3D_LIGHT_FLOATS + nat(scene[95])? * SCENE3D_PARTICLE_FLOATS != scene.len()
    {
        return Err("Scene instance/light/particle length mismatch".into());
    }
    let lights = (0..n)
        .map(|i| {
            scene[cursor + i * SCENE3D_LIGHT_FLOATS..][..4]
                .try_into()
                .unwrap()
        })
        .collect();
    Ok(Layout {
        batches,
        lights,
        instances,
    })
}
struct Masks {
    per_instance: Vec<u32>,
    per_draw: [u32; MESH_COUNT],
    fallbacks: usize,
}
fn calculate(
    scene: &[f32],
    layout: &Layout,
    envelopes: &[Option<[f64; 3]>; MESH_COUNT],
    masks: &mut Masks,
) {
    masks.per_instance.clear();
    masks.per_draw.fill(0);
    masks.fallbacks = 0;
    for &(mesh, first, count) in &layout.batches {
        for i in 0..count {
            let inst = scene[first + i * SCENE3D_INST_FLOATS..][..12]
                .try_into()
                .unwrap();
            let bounds = envelopes[mesh].and_then(|e| instance_bounds(e, inst));
            masks.fallbacks += usize::from(bounds.is_none());
            let mask = ordered_mask(bounds, &layout.lights).expect("validated schema");
            masks.per_instance.push(mask);
            masks.per_draw[mesh] |= mask;
        }
    }
}
// Shared only with the Linux test GPU prototype; production never consumes it.
pub(super) fn prototype_masks(
    scene: &[f32],
    envelopes: &[Option<[f64; 3]>; MESH_COUNT],
    out: &mut Vec<u32>,
) -> Result<(), String> {
    let l = layout(scene)?;
    let total = (0..MESH_COUNT)
        .map(|m| scene[SCENE3D_COUNTS_OFFSET + m] as usize)
        .sum();
    out.clear();
    out.resize(total, u32::MAX); // Transparent draws retain original lighting.
    for &(mesh, first, count) in &l.batches {
        for i in 0..count {
            let offset = first + i * SCENE3D_INST_FLOATS;
            let inst = scene[offset..offset + 12].try_into().unwrap();
            let bounds = envelopes[mesh].and_then(|e| instance_bounds(e, inst));
            out[(offset - SCENE3D_HEADER_FLOATS) / SCENE3D_INST_FLOATS] =
                ordered_mask(bounds, &l.lights).expect("validated lights");
        }
    }
    Ok(())
}

pub(crate) struct Audit {
    envelopes: [Option<[f64; 3]>; MESH_COUNT],
    indices: [u32; MESH_COUNT],
    cases: BufWriter<File>,
    meshes: BufWriter<File>,
    cpu: BufWriter<File>,
}
impl Audit {
    pub(crate) fn new(root: &Path) -> Self {
        let lib = MeshLibrary::build();
        let start = Instant::now();
        let envelopes = std::array::from_fn(|m| local_envelope(&lib, m));
        let cache_ms = start.elapsed().as_secs_f64() * 1000.0;
        std::fs::write(root.join("light-opportunity-meta.txt"),format!("TEST ONLY; opaque instances; no mask reaches renderer\ncache_envelopes_ms={cache_ms:.6}; mesh library construction excluded\n8warmup;128samples/case;cached layout/envelopes and reused masks;excludes uploads/shader cost/validation\nPair/index weights are NOT fragments or GPU time. Draw masks are OR across instances of each mesh, not reordered or regrouped draws.\nRender-frame timings from opportunity runs are not an A/B throughput comparison.\n")).unwrap();
        let mut cases =
            BufWriter::new(File::create(root.join("light-opportunity-cases.csv")).unwrap());
        writeln!(cases,"case,opaque_instances,lights,instance_pairs,instance_kept_pairs,draw_kept_pairs,index_pairs,index_instance_kept_pairs,index_draw_kept_pairs,zero_instance_masks,mesh_draws,zero_draw_masks,bounds_fallbacks,instance_mask_bytes").unwrap();
        let mut meshes =
            BufWriter::new(File::create(root.join("light-opportunity-meshes.csv")).unwrap());
        writeln!(meshes,"case,mesh,instances,indices_per_instance,instance_kept_pairs,draw_kept_pairs,draw_mask").unwrap();
        let mut cpu = BufWriter::new(File::create(root.join("light-opportunity-cpu.csv")).unwrap());
        writeln!(cpu, "case,sample,mask_ms").unwrap();
        Self {
            envelopes,
            indices: std::array::from_fn(|m| lib.ranges[m].index_count),
            cases,
            meshes,
            cpu,
        }
    }
    pub(crate) fn record(&mut self, name: &str, scene: &[f32]) -> Result<(), String> {
        let layout = layout(scene)?;
        let mut masks = Masks {
            per_instance: Vec::with_capacity(layout.instances),
            per_draw: [0; MESH_COUNT],
            fallbacks: 0,
        };
        for _ in 0..8 {
            calculate(
                std::hint::black_box(scene),
                &layout,
                &self.envelopes,
                &mut masks,
            );
            std::hint::black_box(&masks);
        }
        let expected = masks.per_instance.clone();
        let mut timing = Vec::with_capacity(128);
        for _ in 0..128 {
            let start = Instant::now();
            calculate(
                std::hint::black_box(scene),
                std::hint::black_box(&layout),
                &self.envelopes,
                &mut masks,
            );
            std::hint::black_box(&masks);
            timing.push(start.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(
                expected, masks.per_instance,
                "opportunity mask is not deterministic"
            );
        }
        let mut offset = 0;
        let (
            mut kept,
            mut draw_kept,
            mut weighted,
            mut weighted_kept,
            mut weighted_draw,
            mut zero_draws,
        ) = (0u64, 0u64, 0u64, 0u64, 0u64, 0usize);
        for &(mesh, _, count) in &layout.batches {
            let k = masks.per_instance[offset..offset + count]
                .iter()
                .map(|m| u64::from(m.count_ones()))
                .sum::<u64>();
            let d = u64::from(masks.per_draw[mesh].count_ones()) * count as u64;
            let w = u64::from(self.indices[mesh]);
            kept += k;
            draw_kept += d;
            weighted += w * count as u64 * layout.lights.len() as u64;
            weighted_kept += w * k;
            weighted_draw += w * d;
            zero_draws += usize::from(masks.per_draw[mesh] == 0);
            writeln!(
                self.meshes,
                "{name},{mesh},{count},{},{k},{d},{}",
                self.indices[mesh], masks.per_draw[mesh]
            )
            .unwrap();
            offset += count;
        }
        assert!(
            kept <= draw_kept && draw_kept <= layout.instances as u64 * layout.lights.len() as u64
        );
        writeln!(self.cases,"{name},{},{},{},{kept},{draw_kept},{weighted},{weighted_kept},{weighted_draw},{},{},{zero_draws},{},{}",layout.instances,layout.lights.len(),layout.instances*layout.lights.len(),masks.per_instance.iter().filter(|m|**m==0).count(),layout.batches.len(),masks.fallbacks,layout.instances*4).unwrap();
        for (i, ms) in timing.iter().enumerate() {
            writeln!(self.cpu, "{name},{i},{ms:.6}").unwrap();
        }
        Ok(())
    }
    pub(crate) fn finish(mut self) {
        self.cases.flush().unwrap();
        self.meshes.flush().unwrap();
        self.cpu.flush().unwrap();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scene() -> Vec<f32> {
        let mut s = vec![0.; SCENE3D_HEADER_FLOATS];
        s[94] = 2.;
        s[SCENE3D_COUNTS_OFFSET] = 2.;
        for x in [0., 100.] {
            s.extend([x, 0., 0., 0., 1., 1., 1., 0., 1., 1., 1., 0.]);
        }
        for x in [0., 100.] {
            s.extend([x, 0., 0., 1., 1., 1., 1., 1.]);
        }
        s
    }
    #[test]
    fn draw_union_can_erase_per_instance_savings_without_reordering() {
        let s = scene();
        let l = layout(&s).unwrap();
        let mut masks = Masks {
            per_instance: Vec::new(),
            per_draw: [0; MESH_COUNT],
            fallbacks: 0,
        };
        calculate(&s, &l, &[Some([0.5; 3]); MESH_COUNT], &mut masks);
        assert_eq!(masks.per_instance, vec![1, 2]);
        assert_eq!(masks.per_draw[0], 3);
        assert_eq!(masks.fallbacks, 0);
        let mut uncertain = s.clone();
        uncertain[SCENE3D_HEADER_FLOATS] = f32::NAN;
        calculate(&uncertain, &l, &[Some([0.5; 3]); MESH_COUNT], &mut masks);
        assert_eq!(masks.per_instance, vec![3, 2]);
        assert_eq!(masks.fallbacks, 1);
    }
    #[test]
    fn malformed_layout_never_becomes_savings() {
        let s = scene();
        assert!(layout(&s).is_ok());
        assert!(layout(&s[..s.len() - 1]).is_err());
        for count in [f32::NAN, -1., 1.5, 25.] {
            let mut a = s.clone();
            a[94] = count;
            assert!(layout(&a).is_err());
        }
        let mut extra = s.clone();
        extra.push(0.);
        assert!(layout(&extra).is_err());
    }
}
