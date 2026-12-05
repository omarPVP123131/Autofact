//! Disjoint ordered-GL intervals; uses the same bounded, opt-in timer collector as HUD.
//! CPU packing has no GL work: its GL interval may be idle time, never GPU busy time.
pub(super) const PACK: usize = 0;
pub(super) const UPLOAD: usize = 1;
pub(super) const SHADOW: usize = 2;
pub(super) const OPAQUE: usize = 3;
pub(super) const TRANSPARENT: usize = 4;
pub(super) const PARTICLES: usize = 5;
pub(super) const HUD_CPU: usize = 6;
pub(super) const HUD_GL: usize = 7;
pub(super) const NAMES: [&str; 8] = [
    "scene_pack",
    "instance_upload",
    "shadow",
    "opaque",
    "transparent",
    "particles",
    "hud_background_cpu",
    "hud_tail",
];
#[cfg(test)]
mod tests {
    #[test]
    fn independent_world_stages_are_unique_and_bounded() {
        let mut names = super::NAMES.to_vec();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 8);
        assert_eq!(
            [
                super::PACK,
                super::UPLOAD,
                super::SHADOW,
                super::OPAQUE,
                super::TRANSPARENT,
                super::PARTICLES,
                super::HUD_CPU,
                super::HUD_GL
            ],
            [0, 1, 2, 3, 4, 5, 6, 7]
        );
    }
}
