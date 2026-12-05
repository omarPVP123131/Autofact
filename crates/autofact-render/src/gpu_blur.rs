//! Native modal blur programs. Unknown sigma values always retain the reference.
use super::*;
pub(super) struct BlurPrograms {
    reference_program: glow::Program,
    sigma3: glow::Program,
    sigma5: glow::Program,
    pub reference: bool,
}
impl BlurPrograms {
    pub unsafe fn new(gl: &glow::Context) -> Result<Self, String> {
        let source = include_str!("../shaders/modal_blur.frag.glsl");
        Ok(Self {
            reference_program: compile_prog(gl, SH_FULLSCREEN_VERT, source)?,
            sigma3: compile_prog(
                gl,
                SH_FULLSCREEN_VERT,
                &format!("#define AUTOFACT_FIXED_RADIUS 9\n{source}"),
            )?,
            sigma5: compile_prog(
                gl,
                SH_FULLSCREEN_VERT,
                &format!("#define AUTOFACT_FIXED_RADIUS 15\n{source}"),
            )?,
            reference: std::env::var("AUTOFACT_HUD_BLUR_REFERENCE").as_deref() == Ok("1"),
        })
    }
    pub fn program(&self, sigma: f32) -> glow::Program {
        if self.reference {
            self.reference_program
        } else if sigma.to_bits() == 3.0f32.to_bits() {
            self.sigma3
        } else if sigma.to_bits() == 5.0f32.to_bits() {
            self.sigma5
        } else {
            self.reference_program
        }
    }
}
