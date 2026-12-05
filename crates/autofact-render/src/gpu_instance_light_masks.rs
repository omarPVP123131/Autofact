//! Linux TEST binary only: separate integer instance attribute, never shipping shaders.
use super::*;
use glow::HasContext;
use std::path::Path;
const ATTR: u32 = 7;

fn mode() -> Result<String, String> {
    let mode = std::env::var("AUTOFACT_INSTANCE_MASK").unwrap_or_else(|_| "off".into());
    if !["off", "all", "culled", "zero"].contains(&mode.as_str()) {
        return Err("Unknown TEST instance mask mode".into());
    }
    if mode != "off"
        && (std::env::var_os("AUTOFACT_WORLD_AUDIT").is_none()
            || std::env::var("AUTOFACT_WORLD_DIAGNOSTIC").unwrap_or_else(|_| "reference".into())
                != "reference"
            || std::env::var_os("AUTOFACT_LIGHT_OPPORTUNITY").is_some())
    {
        return Err("Instance masks require standalone reference world audit".into());
    }
    Ok(mode)
}
fn sources(vertex: &str, fragment: &str, mode: &str) -> Result<(String, String), String> {
    if mode == "off" {
        return Ok((vertex.into(), fragment.into()));
    }
    if !["all", "culled", "zero"].contains(&mode) {
        return Err("Unknown mask shader mode".into());
    }
    let main = "void main() {";
    let point = "        vec4 lp = uLights[i * 2];";
    if vertex.matches(main).count() != 1 || fragment.matches(point).count() != 1 {
        return Err("Instance mask shader anchors changed".into());
    }
    Ok((format!("layout(location = 7) in uint aLightMask;\nflat out uint vLightMask;\n{}",vertex.replacen(main,"void main() {\n    vLightMask = aLightMask;",1)),
        format!("flat in uint vLightMask;\n{}",fragment.replacen(point,"        if ((vLightMask & (1u << uint(i))) == 0u) { continue; }\n        vec4 lp = uLights[i * 2];",1))))
}
pub(crate) fn shader_sources(vertex: &str, fragment: &str) -> Result<(String, String), String> {
    sources(vertex, fragment, &mode()?)
}
pub(crate) struct Prototype {
    mode: String,
    buffer: glow::Buffer,
    envelopes: [Option<[f64; 3]>; crate::MESH_COUNT],
    masks: Vec<u32>,
    frames: usize,
    fallbacks: usize,
}
impl Prototype {
    pub(crate) unsafe fn new(
        gl: &glow::Context,
        lib: &MeshLibrary,
    ) -> Result<Option<Self>, String> {
        let mode = mode()?;
        if mode == "off" {
            return Ok(None);
        }
        if gl.get_parameter_i32(glow::MAX_VERTEX_ATTRIBS) <= ATTR as i32 {
            return Err("Test prototype needs attribute 7".into());
        }
        Ok(Some(Self {
            mode,
            buffer: gl.create_buffer()?,
            envelopes: std::array::from_fn(|m| local_envelope(lib, m)),
            masks: Vec::new(),
            frames: 0,
            fallbacks: 0,
        }))
    }
    pub(crate) unsafe fn upload(&mut self, gl: &glow::Context, scene: &[f32], total: usize) {
        self.masks.clear();
        self.masks.resize(total, u32::MAX);
        if self.mode == "culled" {
            if opportunity::prototype_masks(scene, &self.envelopes, &mut self.masks).is_err()
                || self.masks.len() != total
            {
                self.masks.clear();
                self.masks.resize(total, u32::MAX);
                self.fallbacks += 1;
            }
        } else if self.mode == "zero" {
            self.masks.fill(0); // Deliberately destructive negative control, NEVER a candidate.
        }
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
        gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytemap(&self.masks), glow::STREAM_DRAW);
        self.frames += 1;
    }
    pub(crate) unsafe fn bind(&self, gl: &glow::Context, first: usize) {
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
        gl.enable_vertex_attrib_array(ATTR);
        gl.vertex_attrib_pointer_i32(ATTR, 1, glow::UNSIGNED_INT, 4, (first * 4) as i32);
        gl.vertex_attrib_divisor(ATTR, 1);
    }
    pub(crate) fn record(&self, root: &Path, case: &str, lights: usize) {
        let keep: u64 = self
            .masks
            .iter()
            .map(|m| u64::from((m & ((1u32 << lights) - 1)).count_ones()))
            .sum();
        std::fs::write(root.join(format!("{case}.mask.txt")),format!("TEST_ONLY mode={} frames={} instances={} slots={} kept_pairs={} scene_fallbacks={}\n",self.mode,self.frames,self.masks.len(),lights,keep,self.fallbacks)).unwrap();
    }
}
fn bytemap(masks: &[u32]) -> &[u8] {
    // Same POD representation used by the renderer, no float conversion of bits.
    unsafe { std::slice::from_raw_parts(masks.as_ptr().cast(), std::mem::size_of_val(masks)) }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn injection_preserves_reference_and_light_order_and_requires_anchors() {
        let v = include_str!("../shaders/mesh3d.vert.glsl");
        let f = include_str!("../shaders/mesh3d.frag.glsl");
        assert_eq!(sources(v, f, "off").unwrap(), (v.into(), f.into()));
        let (mv, mf) = sources(v, f, "culled").unwrap();
        assert!(mv.contains("flat out uint vLightMask;"));
        assert!(mf.contains("flat in uint vLightMask;"));
        assert_eq!(mf.matches("vLightMask &").count(), 1);
        assert!(mf.find("i >= uLightCount").unwrap() < mf.find("vLightMask &").unwrap());
        assert!(mf.find("vLightMask &").unwrap() < mf.find("vec4 lp = uLights[i * 2]").unwrap());
        assert!(sources("void wrong() {}", f, "culled").is_err());
        assert!(sources(v, "void main() {}", "culled").is_err());
        assert!(sources(v, f, "typo").is_err());
    }
    #[test]
    fn full_scene_masks_keep_transparent_and_unknown_geometry_slots() {
        use crate::{
            FIRST_TRANSLUCENT_MESH, MESH_COUNT, SCENE3D_COUNTS_OFFSET, SCENE3D_HEADER_FLOATS,
        };
        let mut scene = vec![0.; SCENE3D_HEADER_FLOATS];
        scene[94] = 2.;
        scene[SCENE3D_COUNTS_OFFSET] = 2.;
        scene[SCENE3D_COUNTS_OFFSET + FIRST_TRANSLUCENT_MESH] = 1.;
        for x in [0., 100., 100.] {
            scene.extend([x, 0., 0., 0., 1., 1., 1., 0., 1., 1., 1., 0.]);
        }
        for x in [0., 100.] {
            scene.extend([x, 0., 0., 1., 1., 1., 1., 1.]);
        }
        let mut masks = Vec::new();
        let mut e = [Some([0.5; 3]); MESH_COUNT];
        opportunity::prototype_masks(&scene, &e, &mut masks).unwrap();
        assert_eq!(masks, vec![1, 2, u32::MAX]);
        e[0] = None;
        opportunity::prototype_masks(&scene, &e, &mut masks).unwrap();
        assert_eq!(masks, vec![3, 3, u32::MAX]);
        scene[94] = 25.;
        assert!(opportunity::prototype_masks(&scene, &e, &mut masks).is_err());
    }
}
