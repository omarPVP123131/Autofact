//! Motor GPU 3D Nativo de Escritorio (OpenGL 3.3 Core sobre `minifb` + `glutin` + `glow`).
//!
//! Renderiza en tiempo real las mallas poligonales hard-surface (`MeshLibrary`, `glDrawElementsInstanced`),
//! shadow-mapping solar `2048×2048` (`3×3` PCF), iluminación física PBR de metales/ladrillo/lona,
//! partículas 3D con altura real (`z`) y el HUD técnico vectorial en español, compartiendo **1:1**
//! la geometría Rust y los shaders `.glsl` con la previsualización móvil WebGL2 (`jugar_autofact.html`).

#![cfg(feature = "gpu-window")]

#[path = "gpu_blur.rs"]
mod modal_blur;
use crate::hud_profile as hp;
#[cfg(all(test, unix, not(target_os = "macos")))]
#[path = "gpu_world_diagnostic.rs"]
mod world_diagnostic;
#[path = "gpu_world_profile.rs"]
mod wp;
use crate::mesh3d::{MeshLibrary, SubMeshRange, FIRST_TRANSLUCENT_MESH, MESH_COUNT, VERT_FLOATS};
use crate::render_profile as rp;
use crate::{
    FrameInput, HudConfig, Projection, Session, SCENE3D_COUNTS_OFFSET, SCENE3D_HEADER_FLOATS,
    SCENE3D_INST_FLOATS, SCENE3D_LIGHT_FLOATS, SCENE3D_PARTICLE_FLOATS,
};
use autofact_assets::Sprites;
use autofact_core::World;
use glow::HasContext;
use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, Version,
};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Window, WindowOptions};
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::num::NonZeroU32;
use std::time::Instant;

// Research switch is opt-in. R8 measurements did not establish a robust gain;
// normal play keeps the r7 path. Never enable this merely because it compiles.
fn r8_prepass_requested(value: Option<&str>) -> bool {
    value == Some("1")
}
fn r8_large_occluder(id: usize) -> bool {
    use crate::mesh3d::MeshId::*;
    [
        MinerBase,
        SmelterHall,
        SiloBase,
        EscapePod,
        AssemblerBody,
        LabBody,
        PodDockBay,
        CoalGenBody,
        DepotBase,
        AssemblerBodyMk2,
        AssemblerBodyMk3,
    ]
    .iter()
    .any(|m| *m as usize == id)
}

const GLSL_HEADER: &str = "#version 330 core\n#define AUTOFACT_NATIVE_CLIP 1\n";

const SH_SHADOW_VERT: &str = include_str!("../shaders/shadow3d.vert.glsl");
const SH_SHADOW_FRAG: &str = include_str!("../shaders/shadow3d.frag.glsl");
const SH_MESH_VERT: &str = include_str!("../shaders/mesh3d.vert.glsl");
const SH_MESH_FRAG: &str = include_str!("../shaders/mesh3d.frag.glsl");
const SH_PART_VERT: &str = include_str!("../shaders/particle3d.vert.glsl");
const SH_PART_FRAG: &str = include_str!("../shaders/particle3d.frag.glsl");
const SH_FULLSCREEN_VERT: &str = include_str!("../shaders/fullscreen.vert.glsl");
const SH_HUD_FRAG: &str = include_str!("../shaders/hud_overlay.frag.glsl");

const SHADOW_RES: i32 = 2048;
const MAX_INSTANCES_CAP: usize = 16384;
const MAX_PARTICLES_CAP: usize = 2048;

use crate::native_storage::FileSaveStorage;

struct ViewportTargets {
    w: i32,
    h: i32,
    fbo_scene: glow::Framebuffer,
    tex_scene: glow::Texture,
    rbo_depth: glow::Renderbuffer,
    tex_hud: glow::Texture,
    fbo_backdrop: glow::Framebuffer,
    tex_backdrop: glow::Texture,
    fbo_blur: glow::Framebuffer,
    tex_blur: glow::Texture,
}

struct GlPipeline {
    gl: glow::Context,
    prog_shadow: glow::Program,
    prog_mesh: glow::Program,
    prog_part: glow::Program,
    prog_blit: glow::Program,
    prog_hud: glow::Program,
    blur_programs: modal_blur::BlurPrograms,

    vao_mesh: glow::VertexArray,
    vbo_mesh_verts: glow::Buffer,
    ebo_mesh_idx: glow::Buffer,
    vbo_mesh_inst: glow::Buffer,
    inst_cap_floats: usize,
    #[cfg(all(test, unix, not(target_os = "macos")))]
    instance_masks: Option<crate::light_bounds_contract::gpu_masks::Prototype>,
    mesh_ranges: [SubMeshRange; MESH_COUNT],

    vao_part: glow::VertexArray,
    vbo_part_inst: glow::Buffer,
    vao_empty: glow::VertexArray,

    fbo_shadow: glow::Framebuffer,
    tex_shadow: glow::Texture,
    targets: Option<ViewportTargets>,

    scene_buf: Vec<f32>,
    hud_u32: Vec<u32>,
    native_ui: crate::desktop_ui::DesktopUi,
    shadow_res: i32,
    presentation_target: Option<glow::Framebuffer>,
    profile: rp::RenderProfile,
    hud_profile: hp::HudProfile,
    world_profile: hp::HudProfile,
    enable_depth_prepass: bool,
}

const SH_BLIT_FRAG: &str = "
in vec2 vUV;
uniform sampler2D uTex;
out vec4 fragColor;
void main() {
    fragColor = vec4(texture(uTex, vUV).rgb, 1.0);
}
";

unsafe fn compile_prog(
    gl: &glow::Context,
    vs_body: &str,
    fs_body: &str,
) -> Result<glow::Program, String> {
    let vs_src = format!("{}{}", GLSL_HEADER, vs_body);
    let fs_src = format!("{}{}", GLSL_HEADER, fs_body);

    let vs = gl.create_shader(glow::VERTEX_SHADER)?;
    gl.shader_source(vs, &vs_src);
    gl.compile_shader(vs);
    if !gl.get_shader_compile_status(vs) {
        let log = gl.get_shader_info_log(vs);
        gl.delete_shader(vs);
        return Err(format!("Error compilando VS OpenGL 3.3: {}", log));
    }

    let fs = gl.create_shader(glow::FRAGMENT_SHADER)?;
    gl.shader_source(fs, &fs_src);
    gl.compile_shader(fs);
    if !gl.get_shader_compile_status(fs) {
        let log = gl.get_shader_info_log(fs);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        return Err(format!("Error compilando FS OpenGL 3.3: {}", log));
    }

    let prog = gl.create_program()?;
    gl.attach_shader(prog, vs);
    gl.attach_shader(prog, fs);
    gl.link_program(prog);
    gl.delete_shader(vs);
    gl.delete_shader(fs);

    if !gl.get_program_link_status(prog) {
        let log = gl.get_program_info_log(prog);
        gl.delete_program(prog);
        return Err(format!("Error enlazando programa OpenGL 3.3: {}", log));
    }
    Ok(prog)
}

unsafe fn create_tex_2d(
    gl: &glow::Context,
    internal_fmt: i32,
    w: i32,
    h: i32,
    fmt: u32,
    ty: u32,
    linear: bool,
) -> Result<glow::Texture, String> {
    let tex = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    let filt = if linear { glow::LINEAR } else { glow::NEAREST } as i32;
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, filt);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, filt);
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_S,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_parameter_i32(
        glow::TEXTURE_2D,
        glow::TEXTURE_WRAP_T,
        glow::CLAMP_TO_EDGE as i32,
    );
    gl.tex_image_2d(
        glow::TEXTURE_2D,
        0,
        internal_fmt,
        w,
        h,
        0,
        fmt,
        ty,
        glow::PixelUnpackData::Slice(None),
    );
    Ok(tex)
}

unsafe fn create_color_target(
    gl: &glow::Context,
    w: i32,
    h: i32,
) -> Result<(glow::Framebuffer, glow::Texture), String> {
    let texture = create_tex_2d(
        gl,
        glow::RGBA8 as i32,
        w,
        h,
        glow::RGBA,
        glow::UNSIGNED_BYTE,
        true,
    )?;
    let framebuffer = gl.create_framebuffer()?;
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(framebuffer));
    gl.framebuffer_texture_2d(
        glow::FRAMEBUFFER,
        glow::COLOR_ATTACHMENT0,
        glow::TEXTURE_2D,
        Some(texture),
        0,
    );
    if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
        gl.delete_framebuffer(framebuffer);
        gl.delete_texture(texture);
        return Err("Modal composition FBO incomplete".into());
    }
    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    Ok((framebuffer, texture))
}

impl GlPipeline {
    unsafe fn new(gl: glow::Context) -> Result<Self, String> {
        let prog_shadow = compile_prog(&gl, SH_SHADOW_VERT, SH_SHADOW_FRAG)?;
        // Destructive ablations exist only in Linux/Unix test binaries, never the game.
        #[cfg(all(test, unix, not(target_os = "macos")))]
        let diagnostic_source = world_diagnostic::from_env(SH_MESH_FRAG)?;
        #[cfg(all(test, unix, not(target_os = "macos")))]
        let mesh_source = diagnostic_source.as_str();
        #[cfg(not(all(test, unix, not(target_os = "macos"))))]
        let mesh_source = SH_MESH_FRAG;
        #[cfg(all(test, unix, not(target_os = "macos")))]
        let (mask_vertex, mask_fragment) =
            crate::light_bounds_contract::gpu_masks::shader_sources(SH_MESH_VERT, mesh_source)?;
        #[cfg(all(test, unix, not(target_os = "macos")))]
        let prog_mesh = compile_prog(&gl, &mask_vertex, &mask_fragment)?;
        #[cfg(not(all(test, unix, not(target_os = "macos"))))]
        let prog_mesh = compile_prog(&gl, SH_MESH_VERT, mesh_source)?;
        let prog_part = compile_prog(&gl, SH_PART_VERT, SH_PART_FRAG)?;
        let prog_blit = compile_prog(&gl, SH_FULLSCREEN_VERT, SH_BLIT_FRAG)?;
        let prog_hud = compile_prog(&gl, SH_FULLSCREEN_VERT, SH_HUD_FRAG)?;
        let blur_programs = modal_blur::BlurPrograms::new(&gl)?;

        let lib = MeshLibrary::build();
        let mesh_ranges = lib.ranges;
        #[cfg(all(test, unix, not(target_os = "macos")))]
        let instance_masks = crate::light_bounds_contract::gpu_masks::Prototype::new(&gl, &lib)?;

        let vao_mesh = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao_mesh));

        let vbo_mesh_verts = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo_mesh_verts));
        gl.buffer_data_u8_slice(
            glow::ARRAY_BUFFER,
            f32_as_bytes(&lib.verts),
            glow::STATIC_DRAW,
        );

        let ebo_mesh_idx = gl.create_buffer()?;
        gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo_mesh_idx));
        gl.buffer_data_u8_slice(
            glow::ELEMENT_ARRAY_BUFFER,
            u32_as_bytes(&lib.indices),
            glow::STATIC_DRAW,
        );

        let v_stride = (VERT_FLOATS * 4) as i32;
        // 0: aPos (vec3), 1: aNorm (vec3), 2: aColor (vec3), 3: aMat (float)
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, v_stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, v_stride, 12);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 3, glow::FLOAT, false, v_stride, 24);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 1, glow::FLOAT, false, v_stride, 36);

        let inst_cap_floats = MAX_INSTANCES_CAP * SCENE3D_INST_FLOATS;
        let vbo_mesh_inst = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo_mesh_inst));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (inst_cap_floats * 4) as i32,
            glow::DYNAMIC_DRAW,
        );
        let i_stride = (SCENE3D_INST_FLOATS * 4) as i32;
        for &(loc, off) in &[(4u32, 0i32), (5, 16), (6, 32)] {
            gl.enable_vertex_attrib_array(loc);
            gl.vertex_attrib_pointer_f32(loc, 4, glow::FLOAT, false, i_stride, off);
            gl.vertex_attrib_divisor(loc, 1);
        }

        // VAO Partículas 3D
        let vao_part = gl.create_vertex_array()?;
        gl.bind_vertex_array(Some(vao_part));
        let vbo_part_inst = gl.create_buffer()?;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo_part_inst));
        gl.buffer_data_size(
            glow::ARRAY_BUFFER,
            (MAX_PARTICLES_CAP * SCENE3D_PARTICLE_FLOATS * 4) as i32,
            glow::DYNAMIC_DRAW,
        );
        let p_stride = (SCENE3D_PARTICLE_FLOATS * 4) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 4, glow::FLOAT, false, p_stride, 0);
        gl.vertex_attrib_divisor(0, 1);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, p_stride, 16);
        gl.vertex_attrib_divisor(1, 1);

        let vao_empty = gl.create_vertex_array()?;
        gl.bind_vertex_array(None);

        // Shadow-Map FBO `2048×2048` (`DEPTH_COMPONENT24`, `NEAREST` para `3×3` PCF manual)
        let tex_shadow = create_tex_2d(
            &gl,
            glow::DEPTH_COMPONENT24 as i32,
            SHADOW_RES,
            SHADOW_RES,
            glow::DEPTH_COMPONENT,
            glow::UNSIGNED_INT,
            false,
        )?;
        let fbo_shadow = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo_shadow));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::TEXTURE_2D,
            Some(tex_shadow),
            0,
        );
        gl.draw_buffer(glow::NONE);
        gl.read_buffer(glow::NONE);
        if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            return Err("Shadow FBO incompleto en OpenGL 3.3".to_string());
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);

        let hud_profile = hp::HudProfile::from_env(&gl);
        let world_profile = hp::HudProfile::for_env(&gl, "AUTOFACT_WORLD_PROFILE", &wp::NAMES);
        Ok(Self {
            gl,
            prog_shadow,
            prog_mesh,
            prog_part,
            prog_blit,
            prog_hud,
            blur_programs,
            vao_mesh,
            vbo_mesh_verts,
            ebo_mesh_idx,
            vbo_mesh_inst,
            inst_cap_floats,
            #[cfg(all(test, unix, not(target_os = "macos")))]
            instance_masks,
            mesh_ranges,
            vao_part,
            vbo_part_inst,
            vao_empty,
            fbo_shadow,
            tex_shadow,
            targets: None,
            scene_buf: Vec::with_capacity(32768),
            hud_u32: Vec::new(),
            native_ui: crate::desktop_ui::DesktopUi::default(),
            shadow_res: SHADOW_RES,
            presentation_target: None,
            profile: rp::RenderProfile::from_env(),
            hud_profile,
            world_profile,
            enable_depth_prepass: r8_prepass_requested(
                std::env::var("AUTOFACT_R8_PREPASS").as_deref().ok(),
            ),
        })
    }

    unsafe fn ensure_targets(&mut self, w: i32, h: i32) -> Result<(), String> {
        let w = w.max(64);
        let h = h.max(64);
        if let Some(ref t) = self.targets {
            if t.w == w && t.h == h {
                return Ok(());
            }
            self.gl.delete_framebuffer(t.fbo_scene);
            self.gl.delete_texture(t.tex_scene);
            self.gl.delete_renderbuffer(t.rbo_depth);
            self.gl.delete_texture(t.tex_hud);
            self.gl.delete_framebuffer(t.fbo_backdrop);
            self.gl.delete_texture(t.tex_backdrop);
            self.gl.delete_framebuffer(t.fbo_blur);
            self.gl.delete_texture(t.tex_blur);
            self.targets = None;
        }

        let tex_scene = create_tex_2d(
            &self.gl,
            glow::RGBA8 as i32,
            w,
            h,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            true,
        )?;
        let rbo_depth = self.gl.create_renderbuffer()?;
        self.gl
            .bind_renderbuffer(glow::RENDERBUFFER, Some(rbo_depth));
        self.gl
            .renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);

        let fbo_scene = self.gl.create_framebuffer()?;
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo_scene));
        self.gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex_scene),
            0,
        );
        self.gl.framebuffer_renderbuffer(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::RENDERBUFFER,
            Some(rbo_depth),
        );
        if self.gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
            return Err("Scene 3D FBO incompleto".to_string());
        }
        self.gl.bind_framebuffer(glow::FRAMEBUFFER, None);

        let tex_hud = create_tex_2d(
            &self.gl,
            glow::RGBA8 as i32,
            w,
            h,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            false,
        )?;

        let (fbo_backdrop, tex_backdrop) = create_color_target(&self.gl, w, h)?;
        let (fbo_blur, tex_blur) = create_color_target(&self.gl, w, h)?;
        self.targets = Some(ViewportTargets {
            w,
            h,
            fbo_scene,
            tex_scene,
            rbo_depth,
            tex_hud,
            fbo_backdrop,
            tex_backdrop,
            fbo_blur,
            tex_blur,
        });
        Ok(())
    }

    unsafe fn upload_hud_layer(&self, t: &ViewportTargets) {
        let gl = &self.gl;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(t.tex_hud));
        gl.tex_sub_image_2d(
            glow::TEXTURE_2D,
            0,
            0,
            0,
            t.w,
            t.h,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(u32_as_bytes(&self.hud_u32))),
        );
    }
    unsafe fn compose_hud_layer(&self, t: &ViewportTargets) {
        let gl = &self.gl;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(t.tex_hud));
        gl.enable(glow::BLEND);
        gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        gl.use_program(Some(self.prog_hud));
        set_u1i(gl, self.prog_hud, "uHudTex", 0);
        gl.bind_vertex_array(Some(self.vao_empty));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
        gl.disable(glow::BLEND);
    }
    unsafe fn blur_pass(
        &self,
        t: &ViewportTargets,
        source: glow::Texture,
        target: Option<glow::Framebuffer>,
        sigma: f32,
        horizontal: bool,
    ) {
        let gl = &self.gl;
        gl.bind_framebuffer(glow::FRAMEBUFFER, target);
        gl.viewport(0, 0, t.w, t.h);
        gl.disable(glow::BLEND);
        gl.disable(glow::DEPTH_TEST);
        let program = self.blur_programs.program(sigma);
        gl.use_program(Some(program));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(source));
        set_u1i(gl, program, "uTex", 0);
        set_u1f(gl, program, "uSigma", sigma);
        if let Some(loc) = gl.get_uniform_location(program, "uStep") {
            gl.uniform_2_f32(
                Some(&loc),
                if horizontal { 1.0 / t.w as f32 } else { 0.0 },
                if horizontal { 0.0 } else { 1.0 / t.h as f32 },
            );
        }
        gl.bind_vertex_array(Some(self.vao_empty));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
    }

    unsafe fn bind_inst_offset(&self, first_inst: usize) {
        let _ = (self.vbo_mesh_verts, self.ebo_mesh_idx);
        let gl = &self.gl;
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo_mesh_inst));
        let base_bytes = (first_inst * SCENE3D_INST_FLOATS * 4) as i32;
        let i_stride = (SCENE3D_INST_FLOATS * 4) as i32;
        gl.vertex_attrib_pointer_f32(4, 4, glow::FLOAT, false, i_stride, base_bytes);
        gl.vertex_attrib_pointer_f32(5, 4, glow::FLOAT, false, i_stride, base_bytes + 16);
        gl.vertex_attrib_pointer_f32(6, 4, glow::FLOAT, false, i_stride, base_bytes + 32);
        #[cfg(all(test, unix, not(target_os = "macos")))]
        if let Some(masks) = &self.instance_masks {
            masks.bind(gl, first_inst);
        }
    }

    unsafe fn set_shadow_resolution(&mut self, size: i32) -> Result<(), String> {
        let gl = &self.gl;
        if size > gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) {
            self.native_ui.high_quality = self.shadow_res > 2048;
            return Ok(());
        }
        let candidate = create_tex_2d(
            gl,
            glow::DEPTH_COMPONENT24 as i32,
            size,
            size,
            glow::DEPTH_COMPONENT,
            glow::UNSIGNED_INT,
            false,
        )?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo_shadow));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::DEPTH_ATTACHMENT,
            glow::TEXTURE_2D,
            Some(candidate),
            0,
        );
        let ok = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE
            && gl.get_error() == glow::NO_ERROR;
        if ok {
            gl.delete_texture(self.tex_shadow);
            self.tex_shadow = candidate;
            self.shadow_res = size;
        } else {
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::DEPTH_ATTACHMENT,
                glow::TEXTURE_2D,
                Some(self.tex_shadow),
                0,
            );
            gl.delete_texture(candidate);
            self.native_ui.high_quality = self.shadow_res > 2048;
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        Ok(())
    }

    unsafe fn render_frame(
        &mut self,
        session: &mut Session,
        sprites: &Sprites,
        view_w: u32,
        view_h: u32,
    ) -> Result<(), String> {
        self.ensure_targets(view_w as i32, view_h as i32)?;
        let wanted = if self.native_ui.high_quality {
            4096
        } else {
            2048
        };
        if wanted != self.shadow_res {
            self.set_shadow_resolution(wanted)?;
        }
        self.world_profile.begin_frame(
            &self.gl,
            view_w as i32,
            view_h as i32,
            self.native_ui.modal(session),
        );
        self.world_profile.start(&self.gl, wp::PACK);
        session.pack_3d_scene(self.shadow_res as f32, &mut self.scene_buf);
        self.world_profile.end(&self.gl, wp::PACK);
        self.profile.mark(&self.gl, rp::SCENE);

        let s = &self.scene_buf;
        if s.len() < SCENE3D_HEADER_FLOATS {
            return Ok(());
        }

        let mut view_proj = [0.0f32; 16];
        let mut sun_view_proj = [0.0f32; 16];
        view_proj.copy_from_slice(&s[0..16]);
        sun_view_proj.copy_from_slice(&s[16..32]);
        let eye = [s[32], s[33], s[34]];
        let sun_dir = [s[35], s[36], s[37]];
        let sim_time = s[41];
        let cam_yaw = s[43];
        let cam_pitch = s[44];

        let mut counts = [0usize; MESH_COUNT];
        let mut total_inst = 0usize;
        for i in 0..MESH_COUNT {
            counts[i] = s[SCENE3D_COUNTS_OFFSET + i] as usize;
            total_inst += counts[i];
        }
        let light_count = (s[94] as usize).min(24);
        let part_count = (s[95] as usize).min(MAX_PARTICLES_CAP);

        let inst_start = SCENE3D_HEADER_FLOATS;
        let inst_floats = total_inst * SCENE3D_INST_FLOATS;
        let light_start = inst_start + inst_floats;
        let part_start = light_start + light_count * SCENE3D_LIGHT_FLOATS;

        let gl = &self.gl;
        self.hud_profile.begin_frame(
            gl,
            view_w as i32,
            view_h as i32,
            self.native_ui.modal(session),
        );
        self.hud_profile.start(gl, hp::WORLD);

        self.world_profile.start(gl, wp::UPLOAD);
        // Subir todas las instancias 3D de este fotograma en una sola transferencia a GPU
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo_mesh_inst));
        if inst_floats > self.inst_cap_floats {
            self.inst_cap_floats = inst_floats.next_power_of_two();
            gl.buffer_data_size(
                glow::ARRAY_BUFFER,
                (self.inst_cap_floats * 4) as i32,
                glow::DYNAMIC_DRAW,
            );
        }
        if inst_floats > 0 {
            gl.buffer_sub_data_u8_slice(
                glow::ARRAY_BUFFER,
                0,
                f32_as_bytes(&s[inst_start..inst_start + inst_floats]),
            );
        }

        #[cfg(all(test, unix, not(target_os = "macos")))]
        if let Some(masks) = &mut self.instance_masks {
            masks.upload(gl, s, total_inst);
        }
        self.world_profile.end(gl, wp::UPLOAD);
        self.profile.mark(gl, rp::UPLOAD);
        self.world_profile.start(gl, wp::SHADOW);
        // ====================================================================
        // PASE 1: Mapa de Sombras Direccional Solar `2048×2048`
        // ====================================================================
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, None);
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo_shadow));
        gl.viewport(0, 0, self.shadow_res, self.shadow_res);
        gl.enable(glow::DEPTH_TEST);
        gl.depth_func(glow::LESS);
        gl.depth_mask(true);
        gl.disable(glow::BLEND);
        gl.disable(glow::CULL_FACE);
        gl.clear(glow::DEPTH_BUFFER_BIT);

        // Hardware plane clipping avoids fragment discard in depth-only shadow
        // rendering. Enable only for mesh passes that explicitly write distance.
        gl.enable(glow::CLIP_DISTANCE0);
        gl.use_program(Some(self.prog_shadow));
        set_mat4(gl, self.prog_shadow, "uSunViewProj", &sun_view_proj);
        gl.bind_vertex_array(Some(self.vao_mesh));

        let mut running_inst = 0usize;
        for mesh_id in 0..MESH_COUNT {
            let cnt = counts[mesh_id];
            // Omitir `AlienTerrain` (1), `SlabTile` (42), `PowerCable` (49) y marcadores translúcidos (`>= FIRST_TRANSLUCENT_MESH`) como emisores de sombra
            if cnt > 0
                && mesh_id != 1
                && mesh_id != 42
                && mesh_id != 49
                && mesh_id < FIRST_TRANSLUCENT_MESH
            {
                self.bind_inst_offset(running_inst);
                let r = self.mesh_ranges[mesh_id];
                gl.draw_elements_instanced(
                    glow::TRIANGLES,
                    r.index_count as i32,
                    glow::UNSIGNED_INT,
                    (r.index_offset * 4) as i32,
                    cnt as i32,
                );
            }
            running_inst += cnt;
        }

        self.world_profile.end(gl, wp::SHADOW);
        self.profile.mark(gl, rp::SHADOW);
        self.world_profile.start(gl, wp::OPAQUE);
        // ====================================================================
        // PASE 2: Escena Principal 3D PBR Hard-Surface + Sombras `3×3` PCF
        // ====================================================================
        let t = self.targets.as_ref().unwrap();
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(t.fbo_scene));
        gl.viewport(0, 0, t.w, t.h);
        let night_f = s[112].clamp(0.0, 1.0);
        let twi_f = s[113].clamp(0.0, 1.0) * (1.0 - night_f * 0.85);
        let day_r = 0.062 + twi_f * 0.075;
        let day_g = 0.072 - twi_f * 0.014;
        let day_b = 0.092 - twi_f * 0.032;
        let clr_r = day_r * (1.0 - night_f) + 0.012 * night_f;
        let clr_g = day_g * (1.0 - night_f) + 0.016 * night_f;
        let clr_b = day_b * (1.0 - night_f) + 0.026 * night_f;
        gl.clear_color(clr_r, clr_g, clr_b, 1.0);
        gl.depth_mask(true);
        gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

        // r8 experiment: inexpensive opaque depth fill before expensive PBR.
        // Positive polygon offset puts provisional depth BEHIND real surfaces:
        // the original LESS-tested color pass retains its first-writer tie order
        // and overwrites the provisional surface with its exact original depth.
        // No mesh, resolution, light, material or shadow setting is reduced.
        if self.enable_depth_prepass {
            gl.color_mask(false, false, false, false);
            gl.enable(glow::POLYGON_OFFSET_FILL);
            gl.polygon_offset(1.0, 1.0);
            gl.use_program(Some(self.prog_shadow));
            set_mat4(gl, self.prog_shadow, "uSunViewProj", &view_proj);
            gl.bind_vertex_array(Some(self.vao_mesh));
            let mut offset = 0;
            for mesh_id in 0..FIRST_TRANSLUCENT_MESH {
                let cnt = counts[mesh_id];
                // Large solid occluders only: do not pre-rasterize terrain,
                // individual belt rollers, vegetation or tiny accessory parts.
                if cnt > 0 && r8_large_occluder(mesh_id) {
                    self.bind_inst_offset(offset);
                    let r = self.mesh_ranges[mesh_id];
                    gl.draw_elements_instanced(
                        glow::TRIANGLES,
                        r.index_count as i32,
                        glow::UNSIGNED_INT,
                        (r.index_offset * 4) as i32,
                        cnt as i32,
                    );
                }
                offset += cnt;
            }
            gl.disable(glow::POLYGON_OFFSET_FILL);
            gl.color_mask(true, true, true, true);
        }

        gl.use_program(Some(self.prog_mesh));
        set_mat4(gl, self.prog_mesh, "uViewProj", &view_proj);
        set_mat4(gl, self.prog_mesh, "uSunViewProj", &sun_view_proj);
        set_u3f(gl, self.prog_mesh, "uEyePos", eye[0], eye[1], eye[2]);
        set_u3f(
            gl,
            self.prog_mesh,
            "uSunDir",
            sun_dir[0],
            sun_dir[1],
            sun_dir[2],
        );
        set_u1f(gl, self.prog_mesh, "uTime", sim_time);
        set_u1f(gl, self.prog_mesh, "uNight", night_f);
        set_u1f(gl, self.prog_mesh, "uTwilight", twi_f);
        set_u3f(gl, self.prog_mesh, "uFlashPos", s[96], s[97], s[98]);
        if let Some(loc) = gl.get_uniform_location(self.prog_mesh, "uFlashDir") {
            gl.uniform_4_f32(Some(&loc), s[99], s[100], s[101], s[102]);
        }
        set_u1f(
            gl,
            self.prog_mesh,
            "uShadowTexel",
            1.0 / self.shadow_res as f32,
        );
        set_u1i(gl, self.prog_mesh, "uLightCount", light_count as i32);
        if light_count > 0 {
            let loc = gl
                .get_uniform_location(self.prog_mesh, "uLights[0]")
                .or_else(|| gl.get_uniform_location(self.prog_mesh, "uLights"));
            if let Some(loc) = loc {
                gl.uniform_4_f32_slice(
                    Some(&loc),
                    &s[light_start..light_start + light_count * SCENE3D_LIGHT_FLOATS],
                );
            }
        }
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_shadow));
        set_u1i(gl, self.prog_mesh, "uShadowMap", 0);

        gl.bind_vertex_array(Some(self.vao_mesh));
        let mut running_inst = 0usize;
        for mesh_id in 0..MESH_COUNT {
            if mesh_id == FIRST_TRANSLUCENT_MESH {
                self.world_profile.end(gl, wp::OPAQUE);
                self.world_profile.start(gl, wp::TRANSPARENT);
            }
            let cnt = counts[mesh_id];
            if cnt > 0 {
                if mesh_id >= FIRST_TRANSLUCENT_MESH {
                    // `GhostBox` y `PortChevron` translúcidos al final sobre las mallas sólidas
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);
                }
                self.bind_inst_offset(running_inst);
                let r = self.mesh_ranges[mesh_id];
                gl.draw_elements_instanced(
                    glow::TRIANGLES,
                    r.index_count as i32,
                    glow::UNSIGNED_INT,
                    (r.index_offset * 4) as i32,
                    cnt as i32,
                );
                if mesh_id >= FIRST_TRANSLUCENT_MESH {
                    gl.depth_mask(true);
                    gl.disable(glow::BLEND);
                }
            }
            running_inst += cnt;
        }

        gl.disable(glow::CLIP_DISTANCE0);
        self.world_profile.end(gl, wp::TRANSPARENT);
        self.profile.mark(gl, rp::WORLD);
        self.world_profile.start(gl, wp::PARTICLES);
        // ====================================================================
        // PASE 3: Partículas 3D con Oclusión Real de Profundidad
        // ====================================================================
        if part_count > 0 && part_start + part_count * SCENE3D_PARTICLE_FLOATS <= s.len() {
            let (sy, cy) = cam_yaw.sin_cos();
            let (sp, cp) = cam_pitch.sin_cos();
            let cam_right = [cy, sy, 0.0];
            let cam_up = [sy * sp, -cy * sp, cp];

            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.depth_mask(false);
            gl.use_program(Some(self.prog_part));
            set_mat4(gl, self.prog_part, "uViewProj", &view_proj);
            set_u3f(
                gl,
                self.prog_part,
                "uCamRight",
                cam_right[0],
                cam_right[1],
                cam_right[2],
            );
            set_u3f(
                gl,
                self.prog_part,
                "uCamUp",
                cam_up[0],
                cam_up[1],
                cam_up[2],
            );

            gl.bind_vertex_array(Some(self.vao_part));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo_part_inst));
            gl.buffer_sub_data_u8_slice(
                glow::ARRAY_BUFFER,
                0,
                f32_as_bytes(&s[part_start..part_start + part_count * SCENE3D_PARTICLE_FLOATS]),
            );
            gl.draw_arrays_instanced(glow::TRIANGLES, 0, 6, part_count as i32);
            gl.depth_mask(true);
            gl.disable(glow::BLEND);
        }

        self.world_profile.end(gl, wp::PARTICLES);
        self.profile.mark(gl, rp::PARTICLES);
        self.world_profile.start(gl, wp::HUD_CPU);
        self.hud_profile.end(gl, hp::WORLD);
        // ====================================================================
        // PASE 4: native world/HUD backdrop -> optional CSS blur -> sharp modal.
        // The world framebuffer is NEVER overwritten or sampled from its own render target.
        gl.viewport(0, 0, t.w, t.h);
        gl.disable(glow::DEPTH_TEST);
        gl.disable(glow::BLEND);
        let hud_len = t.w as usize * t.h as usize;
        self.hud_u32.resize(hud_len, 0);
        let _ = sprites;
        self.native_ui
            .draw_background(session, &mut self.hud_u32, t.w as usize, t.h as usize);
        self.world_profile.end(gl, wp::HUD_CPU);
        self.profile.mark(gl, rp::HUD_CPU);
        self.world_profile.start(gl, wp::HUD_GL);
        self.hud_profile.start(gl, hp::UPLOAD);
        self.upload_hud_layer(t);
        self.hud_profile.end(gl, hp::UPLOAD);
        self.hud_profile.start(gl, hp::BLIT);
        let sigma = self.native_ui.backdrop_sigma(session);
        gl.bind_framebuffer(
            glow::FRAMEBUFFER,
            if sigma > 0.0 {
                Some(t.fbo_backdrop)
            } else {
                self.presentation_target
            },
        );
        gl.use_program(Some(self.prog_blit));
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(t.tex_scene));
        set_u1i(gl, self.prog_blit, "uTex", 0);
        gl.bind_vertex_array(Some(self.vao_empty));
        gl.draw_arrays(glow::TRIANGLES, 0, 6);
        self.hud_profile.end(gl, hp::BLIT);
        self.hud_profile.start(gl, hp::BLEND);
        self.compose_hud_layer(t);
        self.hud_profile.end(gl, hp::BLEND);
        if sigma > 0.0 {
            self.hud_profile.start(gl, hp::BLUR_H);
            self.blur_pass(t, t.tex_backdrop, Some(t.fbo_blur), sigma, true);
            self.hud_profile.end(gl, hp::BLUR_H);
            self.hud_profile.start(gl, hp::BLUR_V);
            self.blur_pass(t, t.tex_blur, self.presentation_target, sigma, false);
            self.hud_profile.end(gl, hp::BLUR_V);
            self.profile.mark(gl, rp::HUD_GL);
            self.native_ui
                .draw_foreground(session, &mut self.hud_u32, t.w as usize, t.h as usize);
            self.profile.mark(gl, rp::HUD_CPU);
            self.hud_profile.start(gl, hp::FG_UPLOAD);
            self.upload_hud_layer(t);
            self.hud_profile.end(gl, hp::FG_UPLOAD);
            self.hud_profile.start(gl, hp::FG_BLEND);
            self.compose_hud_layer(t);
            self.hud_profile.end(gl, hp::FG_BLEND);
        }

        self.profile.mark(gl, rp::HUD_GL);
        self.hud_profile.finish_frame();
        self.world_profile.end(gl, wp::HUD_GL);
        self.world_profile.finish_frame();
        Ok(())
    }
}

#[inline]
unsafe fn f32_as_bytes(slice: &[f32]) -> &[u8] {
    std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 4)
}

#[inline]
unsafe fn u32_as_bytes(slice: &[u32]) -> &[u8] {
    std::slice::from_raw_parts(slice.as_ptr() as *const u8, slice.len() * 4)
}

unsafe fn set_u1i(gl: &glow::Context, p: glow::Program, name: &str, v: i32) {
    if let Some(loc) = gl.get_uniform_location(p, name) {
        gl.uniform_1_i32(Some(&loc), v);
    }
}
unsafe fn set_u1f(gl: &glow::Context, p: glow::Program, name: &str, v: f32) {
    if let Some(loc) = gl.get_uniform_location(p, name) {
        gl.uniform_1_f32(Some(&loc), v);
    }
}
unsafe fn set_u3f(gl: &glow::Context, p: glow::Program, name: &str, x: f32, y: f32, z: f32) {
    if let Some(loc) = gl.get_uniform_location(p, name) {
        gl.uniform_3_f32(Some(&loc), x, y, z);
    }
}
unsafe fn set_mat4(gl: &glow::Context, p: glow::Program, name: &str, m: &[f32; 16]) {
    if let Some(loc) = gl.get_uniform_location(p, name) {
        gl.uniform_matrix_4_f32_slice(Some(&loc), false, m);
    }
}

/// Arranca el ejecutable nativo de escritorio acelerado por GPU (OpenGL 3.3 Core sobre `minifb` + `glutin` + `glow`).
/// Si el sistema no dispone de driver OpenGL 3.3, devuelve `Err((world, motivo))` intacto para activar el respaldo CPU.
pub fn run_world_gpu(
    world: World,
    sprites: &Sprites,
    hud: &HudConfig,
) -> Result<(), (World, String)> {
    let paths = match crate::native_paths::NativePaths::discover() {
        Ok(p) => p,
        Err(e) => return Err((world, e)),
    };
    if let Err(e) = paths.prepare() {
        return Err((world, e));
    }
    let mut window = match Window::new(
        "Autofact — Escritorio nativo · OpenGL 3.3",
        1100,
        820,
        WindowOptions {
            resize: true,
            ..WindowOptions::default()
        },
    ) {
        Ok(w) => w,
        Err(e) => return Err((world, format!("minifb Window::new: {:?}", e))),
    };
    window.set_target_fps(60);
    let text_input = crate::desktop_ui::NativeTextInput::install(&mut window);

    let init_res =
        (|| -> Result<(PossiblyCurrentContext, Surface<WindowSurface>, GlPipeline), String> {
            let raw_dh = window
                .display_handle()
                .map_err(|e| format!("display_handle: {}", e))?
                .as_raw();
            let raw_wh = window
                .window_handle()
                .map_err(|e| format!("window_handle: {}", e))?
                .as_raw();

            #[cfg(target_os = "windows")]
            let pref = DisplayApiPreference::WglThenEgl(Some(raw_wh));
            #[cfg(target_os = "macos")]
            let pref = DisplayApiPreference::Cgl;
            #[cfg(all(unix, not(target_os = "macos")))]
            let pref = DisplayApiPreference::EglThenGlx(Box::new(|_| {}));

            let gl_display = unsafe {
                Display::new(raw_dh, pref).map_err(|e| format!("glutin Display::new: {}", e))?
            };

            let template = ConfigTemplateBuilder::new().with_alpha_size(8).build();
            let gl_config = unsafe {
                gl_display
                    .find_configs(template)
                    .map_err(|e| format!("find_configs: {}", e))?
                    .reduce(|accum, cfg| {
                        if cfg.num_samples() < accum.num_samples() {
                            cfg
                        } else {
                            accum
                        }
                    })
                    .ok_or_else(|| "sin configuración OpenGL compatible".to_string())?
            };

            let ctx_attrs = ContextAttributesBuilder::new()
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
                .build(Some(raw_wh));

            let not_current = unsafe {
                gl_display
                    .create_context(&gl_config, &ctx_attrs)
                    .map_err(|e| format!("create_context OpenGL 3.3: {}", e))?
            };

            let (sw, sh) = window.get_size();
            let surf_attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
                raw_wh,
                NonZeroU32::new((sw as u32).max(1)).unwrap(),
                NonZeroU32::new((sh as u32).max(1)).unwrap(),
            );
            let surface = unsafe {
                gl_display
                    .create_window_surface(&gl_config, &surf_attrs)
                    .map_err(|e| format!("create_window_surface: {}", e))?
            };
            let current = not_current
                .make_current(&surface)
                .map_err(|e| format!("make_current: {}", e))?;
            let _ = surface
                .set_swap_interval(&current, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));

            let gl = unsafe {
                glow::Context::from_loader_function_cstr(|name| gl_display.get_proc_address(name))
            };
            let pipeline = unsafe { GlPipeline::new(gl)? };
            Ok((current, surface, pipeline))
        })();

    let (gl_ctx, gl_surf, mut pipe) = match init_res {
        Ok(t) => t,
        Err(e) => return Err((world, e)),
    };

    eprintln!("[Autofact] Renderer: OpenGL 3.3; {}", unsafe {
        pipe.gl.get_parameter_string(glow::RENDERER)
    });
    let (initial_w, initial_h) = window.get_size();
    let mut session = Session::new(world, *hud, initial_w, initial_h);
    session.enable_3d_camera(initial_w, initial_h);
    session.canvas_hotbar_enabled = false;
    pipe.native_ui.set_save_path(&paths.save);
    pipe.native_ui.enable_native_lifecycle();
    pipe.native_ui.load_preferences(&paths.preferences);
    pipe.native_ui.init_native_lan(&mut session);
    if std::env::args().any(|a| a == "--hq") {
        pipe.native_ui.high_quality = true;
    }
    let mut storage = FileSaveStorage::new(&paths.save);
    let mut last_instant = Instant::now();
    let mut prev_left_down = false;
    let mut focus = crate::native_focus::FocusGate::default();
    let mut audio = crate::native_audio::NativeAudio::start();
    let mut prev_mid_pos: Option<(f32, f32)> = None;
    let mut mid_press_origin: Option<(f32, f32)> = None;
    let mut mid_dragged = false;
    let mut was_mid_btn = false;
    let mut prev_size = window.get_size();

    loop {
        if window.take_close_request() {
            pipe.native_ui.request_native_exit(&mut session);
        }
        if pipe.native_ui.native_exit_ready() {
            break;
        }
        let esc_pressed = window.is_key_pressed(Key::Escape, KeyRepeat::No);

        let now = Instant::now();
        let raw_dt = now.duration_since(last_instant).as_secs_f32();
        last_instant = now;
        let dt_clamped = raw_dt.clamp(0.0, 0.10);

        let (cur_w, cur_h) = window.get_size();
        let (vw, vh) = crate::native_focus::drawable_size(cur_w, cur_h);
        if (cur_w, cur_h) != prev_size {
            prev_size = (cur_w, cur_h);
            if let (Some(nw), Some(nh)) = (NonZeroU32::new(vw as u32), NonZeroU32::new(vh as u32)) {
                gl_surf.resize(&gl_ctx, nw, nh);
            }
        }
        if session.cam.projection != Projection::Orbit3D {
            session.enable_3d_camera(vw, vh);
        }

        let mut mx = 0.0f32;
        let mut my = 0.0f32;
        if window.is_key_down(Key::W) || window.is_key_down(Key::Up) {
            my -= 1.0;
        }
        if window.is_key_down(Key::S) || window.is_key_down(Key::Down) {
            my += 1.0;
        }
        if window.is_key_down(Key::A) || window.is_key_down(Key::Left) {
            mx -= 1.0;
        }
        if window.is_key_down(Key::D) || window.is_key_down(Key::Right) {
            mx += 1.0;
        }

        let scroll_y = window.get_scroll_wheel().map(|(_, y)| y).unwrap_or(0.0);
        let mouse_pos = window.get_mouse_pos(MouseMode::Pass);
        let alt_down = window.is_key_down(Key::LeftAlt) || window.is_key_down(Key::RightAlt);
        let mid_btn_only = window.get_mouse_down(MouseButton::Middle);
        let mid_down = mid_btn_only || (alt_down && window.get_mouse_down(MouseButton::Left));

        // Órbita e inclinación 3D suaves con botón central (`Middle-Drag`), `Alt+Drag`, `E/Z` y `PgUp/PgDn`
        // + Pipeta Factorio si se hace clic corto con la rueda sin arrastrar!
        let mut orbit_yaw_delta = 0.0f32;
        let mut orbit_pitch_delta = 0.0f32;
        let mut mid_click_pipette = false;
        if mid_btn_only && !was_mid_btn {
            mid_press_origin = mouse_pos;
            mid_dragged = false;
        } else if mid_btn_only {
            if let (Some((px, py)), Some((ox0, oy0))) = (mouse_pos, mid_press_origin) {
                if (px - ox0).hypot(py - oy0) > 6.0 {
                    mid_dragged = true;
                }
            }
        } else if !mid_btn_only && was_mid_btn && !mid_dragged {
            mid_click_pipette = true;
        }
        was_mid_btn = mid_btn_only;

        if mid_down {
            if let Some((px, py)) = mouse_pos {
                if let Some((ox, oy)) = prev_mid_pos {
                    orbit_yaw_delta += (px - ox) * 0.0065;
                    orbit_pitch_delta += (py - oy) * 0.0050;
                }
                prev_mid_pos = Some((px, py));
            }
        } else {
            prev_mid_pos = None;
        }
        let any_tripped = session.world.power.any_tripped();
        if window.is_key_down(Key::U) || (window.is_key_down(Key::E) && !any_tripped) {
            orbit_yaw_delta += 1.45 * dt_clamped;
        }
        if window.is_key_down(Key::Z) {
            orbit_yaw_delta -= 1.45 * dt_clamped;
        }
        if window.is_key_down(Key::PageUp) {
            orbit_pitch_delta += 0.95 * dt_clamped;
        }
        if window.is_key_down(Key::PageDown) {
            orbit_pitch_delta -= 0.95 * dt_clamped;
        }

        let left_raw = window.get_mouse_down(MouseButton::Left) && !alt_down;
        let left_pressed = left_raw && !prev_left_down;
        prev_left_down = left_raw;

        let pipette_pressed = window.is_key_pressed(Key::Q, KeyRepeat::No) || mid_click_pipette;
        let tool_hotkey = if window.is_key_pressed(Key::Key1, KeyRepeat::No) {
            Some(1)
        } else if window.is_key_pressed(Key::Key2, KeyRepeat::No) {
            Some(2)
        } else if window.is_key_pressed(Key::Key3, KeyRepeat::No) {
            Some(3)
        } else if window.is_key_pressed(Key::Key4, KeyRepeat::No) {
            Some(4)
        } else if window.is_key_pressed(Key::Key5, KeyRepeat::No) {
            Some(5)
        } else if window.is_key_pressed(Key::Key6, KeyRepeat::No) {
            Some(6)
        } else if window.is_key_pressed(Key::Key7, KeyRepeat::No) {
            Some(7)
        } else if window.is_key_pressed(Key::Key8, KeyRepeat::No) {
            Some(8)
        } else if window.is_key_pressed(Key::Key9, KeyRepeat::No) {
            Some(pipe.native_ui.quickbar[8])
        } else if window.is_key_pressed(Key::Key0, KeyRepeat::No) {
            Some(pipe.native_ui.quickbar[9])
        } else if window.is_key_pressed(Key::B, KeyRepeat::No) {
            Some(12)
        } else if window.is_key_pressed(Key::X, KeyRepeat::No)
            || window.is_key_pressed(Key::Backspace, KeyRepeat::No)
            || window.is_key_pressed(Key::Delete, KeyRepeat::No)
        {
            Some(13)
        } else {
            None
        };

        let mut input = FrameInput {
            move_x: mx,
            move_y: my,
            mouse_pos,
            scroll_y,
            left_down: left_raw,
            left_pressed,
            right_down: window.get_mouse_down(MouseButton::Right),
            tool_hotkey,
            pipette_pressed,
            rotate_pressed: window.is_key_pressed(Key::R, KeyRepeat::No),
            toggle_mode_pressed: window.is_key_pressed(Key::M, KeyRepeat::No),
            new_starter_pressed: window.is_key_pressed(Key::N, KeyRepeat::No),
            save_pressed: window.is_key_pressed(Key::F5, KeyRepeat::No),
            load_pressed: window.is_key_pressed(Key::F9, KeyRepeat::No),
            cycle_hud_pressed: window.is_key_pressed(Key::H, KeyRepeat::No),
            center_cam_pressed: window.is_key_pressed(Key::C, KeyRepeat::No),
            reset_zoom_pressed: false,
            toggle_pause_pressed: window.is_key_pressed(Key::Space, KeyRepeat::No),
            toggle_flow_overlay_pressed: window.is_key_pressed(Key::Tab, KeyRepeat::No),
            cycle_filter_pressed: window.is_key_pressed(Key::F, KeyRepeat::No),
            collect_pressed: window.is_key_pressed(Key::G, KeyRepeat::No),
            tech_tree_pressed: window.is_key_pressed(Key::T, KeyRepeat::No),
            reset_fuse_pressed: window.is_key_pressed(Key::K, KeyRepeat::No)
                || (any_tripped && window.is_key_pressed(Key::E, KeyRepeat::No)),
            laser_held: window.is_key_down(Key::V),
            escape_pressed: esc_pressed,
            toggle_night_pressed: window.is_key_pressed(Key::L, KeyRepeat::No),
            orbit_yaw_delta,
            orbit_pitch_delta,
        };

        let digits = [
            Key::Key1,
            Key::Key2,
            Key::Key3,
            Key::Key4,
            Key::Key5,
            Key::Key6,
            Key::Key7,
            Key::Key8,
            Key::Key9,
            Key::Key0,
        ];
        let (text, text_len) = text_input.take();
        let mut ui_keys = crate::desktop_ui::Keys {
            inventory: window.is_key_pressed(Key::I, KeyRepeat::No),
            orbit_drag: mid_down,
            map: window.is_key_pressed(Key::F4, KeyRepeat::No),
            character: None,
            text,
            text_len,
            backspace: window.is_key_pressed(Key::Backspace, KeyRepeat::No),
            escape: esc_pressed,
            tab: window.is_key_pressed(Key::Tab, KeyRepeat::No),
            shift: window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift),
            activate: window.is_key_pressed(Key::Enter, KeyRepeat::No),
            digit: digits
                .iter()
                .position(|&k| window.is_key_pressed(k, KeyRepeat::No)),
        };
        let focused = focus.apply(
            window.is_active(),
            window.get_keys().is_empty()
                && !window.get_mouse_down(MouseButton::Left)
                && !window.get_mouse_down(MouseButton::Right)
                && !mid_btn_only,
            &mut pipe.native_ui,
            &mut session,
            &mut input,
            &mut ui_keys,
        );
        if !focused {
            prev_mid_pos = None;
            mid_press_origin = None;
            mid_dragged = true;
            was_mid_btn = false;
        }
        unsafe {
            pipe.profile.begin(&pipe.gl);
        }
        let ui_owned = pipe
            .native_ui
            .input_at_viewport(&mut session, &mut input, ui_keys, vw, vh);
        // Route first: I/F4/Escape and resize may claim this very frame.
        if !ui_owned && focused {
            if window.is_key_pressed(Key::P, KeyRepeat::No) {
                session.focus_escape_pod(vw, vh);
            }
            if window.is_key_pressed(Key::Home, KeyRepeat::No) {
                session.reset_camera_3d(vw, vh);
            }
        }
        pipe.native_ui
            .update_native(&mut session, raw_dt, vw, vh, &input, &mut storage);

        audio.update(&session, window.is_active() && !pipe.native_ui.audio_muted);
        unsafe {
            pipe.profile.mark(&pipe.gl, rp::UPDATE);
        }
        if let Err(e) = unsafe { pipe.render_frame(&mut session, sprites, vw as u32, vh as u32) } {
            eprintln!("Error en render_frame OpenGL 3.3: {}", e);
            break;
        }
        pipe.native_ui.qa_snapshot(&session);
        unsafe {
            pipe.profile.mark(&pipe.gl, rp::QA);
        }
        let _ = gl_surf.swap_buffers(&gl_ctx);
        unsafe {
            pipe.profile.mark(&pipe.gl, rp::PRESENT);
        }
        window.update();
        unsafe {
            pipe.profile.mark(&pipe.gl, rp::WINDOW);
        }
        if pipe.profile.enabled() {
            let instances = (0..MESH_COUNT)
                .map(|i| {
                    pipe.scene_buf
                        .get(SCENE3D_COUNTS_OFFSET + i)
                        .copied()
                        .unwrap_or(0.) as usize
                })
                .sum();
            pipe.profile.write(session.paused, vw, vh, instances);
        }
    }

    if let Err(e) = pipe.native_ui.save_preferences(&paths.preferences) {
        eprintln!("No se pudieron guardar preferencias: {e}");
    }
    Ok(())
}

#[cfg(all(test, unix, not(target_os = "macos")))]
#[path = "gpu_world_audit.rs"]
mod world_audit;

#[cfg(all(test, unix, not(target_os = "macos")))]
#[path = "gpu_hud_audit.rs"]
mod hud_audit;

#[cfg(all(test, unix, not(target_os = "macos")))]
mod tests {
    use super::*;
    use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};

    include!("gpu_hud_equivalence_test.rs");

    #[test]
    fn egl_headless_phase2b1_verify() {
        if std::env::var("AUTOFACT_DUMP_EGL").as_deref() != Ok("1") {
            return;
        }
        unsafe {
            extern "C" {
                fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
                fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
            }
            let lib_name = CString::new("libEGL.so.1").unwrap();
            let lib = dlopen(lib_name.as_ptr(), 2 /* RTLD_NOW */);
            assert!(!lib.is_null(), "dlopen libEGL.so.1 null");

            macro_rules! sym {
                ($name:literal, $ty:ty) => {{
                    let c = CString::new($name).unwrap();
                    let p = dlsym(lib, c.as_ptr());
                    assert!(!p.is_null(), concat!("dlsym missing: ", $name));
                    std::mem::transmute::<*mut c_void, $ty>(p)
                }};
            }

            let egl_get_platform_display = sym!(
                "eglGetPlatformDisplay",
                unsafe extern "C" fn(c_uint, *mut c_void, *const isize) -> *mut c_void
            );
            let egl_initialize = sym!(
                "eglInitialize",
                unsafe extern "C" fn(*mut c_void, *mut c_int, *mut c_int) -> c_uint
            );
            let egl_bind_api = sym!("eglBindAPI", unsafe extern "C" fn(c_uint) -> c_uint);
            let egl_choose_config = sym!(
                "eglChooseConfig",
                unsafe extern "C" fn(
                    *mut c_void,
                    *const c_int,
                    *mut *mut c_void,
                    c_int,
                    *mut c_int,
                ) -> c_uint
            );
            let egl_create_context = sym!(
                "eglCreateContext",
                unsafe extern "C" fn(
                    *mut c_void,
                    *mut c_void,
                    *mut c_void,
                    *const c_int,
                ) -> *mut c_void
            );
            let egl_make_current = sym!(
                "eglMakeCurrent",
                unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> c_uint
            );
            let egl_get_proc_address = sym!(
                "eglGetProcAddress",
                unsafe extern "C" fn(*const c_char) -> *const c_void
            );

            // EGL_PLATFORM_SURFACELESS_MESA = 0x31DD
            let dpy = egl_get_platform_display(0x31DD, std::ptr::null_mut(), std::ptr::null());
            assert!(!dpy.is_null(), "eglGetPlatformDisplay surfaceless null");
            let mut maj = 0;
            let mut min = 0;
            assert_ne!(egl_initialize(dpy, &mut maj, &mut min), 0, "eglInitialize");
            assert_ne!(egl_bind_api(0x30A2), 0, "eglBindAPI OpenGL");

            let cfg_attribs = [
                0x3033, 0, // EGL_SURFACE_TYPE = 0 (surfaceless)
                0x3040, 0x0008, // EGL_RENDERABLE_TYPE = EGL_OPENGL_BIT
                0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3025, 24, 0x3038,
            ];
            let mut cfg: *mut c_void = std::ptr::null_mut();
            let mut ncfg = 0;
            assert_ne!(
                egl_choose_config(dpy, cfg_attribs.as_ptr(), &mut cfg, 1, &mut ncfg),
                0
            );
            assert!(ncfg > 0, "sin EGLConfig surfaceless");

            let ctx_attribs = [0x3098, 3, 0x30FB, 3, 0x30FD, 1, 0x3038];
            let ctx = egl_create_context(dpy, cfg, std::ptr::null_mut(), ctx_attribs.as_ptr());
            assert!(!ctx.is_null(), "eglCreateContext 3.3 Core null");
            assert_ne!(
                egl_make_current(dpy, std::ptr::null_mut(), std::ptr::null_mut(), ctx),
                0,
                "eglMakeCurrent surfaceless"
            );

            let gl = glow::Context::from_loader_function_cstr(|name: &CStr| {
                egl_get_proc_address(name.as_ptr())
            });
            let mut pipe = GlPipeline::new(gl).expect("GlPipeline::new");
            let sprites = Sprites::load();

            let audit = std::env::var("AUTOFACT_AUDIT_SOURCE").is_ok();
            let r8eq = std::env::var("AUTOFACT_R8_EQUIVALENCE").is_ok();
            let r9eq = std::env::var("AUTOFACT_R9_HUD_EQUIVALENCE").is_ok();
            let hd = std::env::var("AUTOFACT_HUD_EQ_1080").is_ok();
            let hud_audit = std::env::var_os("AUTOFACT_HUD_AUDIT");
            let world_audit = std::env::var_os("AUTOFACT_WORLD_AUDIT");
            let vw: usize =
                if r8eq || ((r9eq || hud_audit.is_some() || world_audit.is_some()) && hd) {
                    1920
                } else if audit {
                    1100
                } else {
                    1280
                };
            let vh: usize =
                if r8eq || ((r9eq || hud_audit.is_some() || world_audit.is_some()) && hd) {
                    1080
                } else if r9eq || hud_audit.is_some() || world_audit.is_some() {
                    720
                } else if audit {
                    820
                } else {
                    800
                };
            // A surfaceless EGL context has no default framebuffer. Render the
            // presentation pass into a real target too; errors must not be ignored.
            let presentation = pipe.gl.create_framebuffer().unwrap();
            let presentation_texture = create_tex_2d(
                &pipe.gl,
                glow::RGBA8 as i32,
                vw as i32,
                vh as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                false,
            )
            .unwrap();
            pipe.gl
                .bind_framebuffer(glow::FRAMEBUFFER, Some(presentation));
            pipe.gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(presentation_texture),
                0,
            );
            assert_eq!(
                pipe.gl.check_framebuffer_status(glow::FRAMEBUFFER),
                glow::FRAMEBUFFER_COMPLETE
            );
            pipe.presentation_target = Some(presentation);

            if let Some(root) = world_audit {
                super::world_audit::run(
                    &mut pipe,
                    &sprites,
                    presentation,
                    vw,
                    vh,
                    std::path::Path::new(&root),
                );
                return;
            }
            if let Some(root) = hud_audit {
                super::hud_audit::run(
                    &mut pipe,
                    &sprites,
                    presentation,
                    vw,
                    vh,
                    std::path::Path::new(&root),
                );
                return;
            }

            if let Ok(root) = std::env::var("AUTOFACT_R9_HUD_EQUIVALENCE") {
                run_hud_equivalence(&mut pipe, &sprites, presentation, vw, vh, &root);
                return;
            }

            let mut session =
                Session::new(World::demo(), HudConfig::from_preset("immersive"), vw, vh);
            session.enable_3d_camera(vw, vh);
            let mut dummy = FileSaveStorage::new("/tmp/autofact_test_unused.map");

            if let Ok(root) = std::env::var("AUTOFACT_R8_EQUIVALENCE") {
                let root = std::path::Path::new(&root);
                std::fs::create_dir_all(root).unwrap();
                let read = |pipe: &GlPipeline| {
                    // Compare the actual scene target: presentation HUD has real-time toast expiry,
                    // which can change an A/B/A repeat without any scene change.
                    pipe.gl.bind_framebuffer(
                        glow::FRAMEBUFFER,
                        Some(pipe.targets.as_ref().unwrap().fbo_scene),
                    );
                    let mut rgba = vec![0u8; vw * vh * 4];
                    pipe.gl.read_pixels(
                        0,
                        0,
                        vw as i32,
                        vh as i32,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut rgba)),
                    );
                    rgba
                };
                let save = |name: String, rgba: &[u8]| {
                    let mut ppm = format!("P6\n{vw} {vh}\n255\n").into_bytes();
                    for y in (0..vh).rev() {
                        for x in 0..vw {
                            let k = (y * vw + x) * 4;
                            ppm.extend_from_slice(&rgba[k..k + 3]);
                        }
                    }
                    std::fs::write(root.join(name), ppm).unwrap();
                };
                let mut lines = vec![
                    "case,changed_pixels,max_channel_delta,legacy_repeat_changed,instances"
                        .to_owned(),
                ];
                let mut failures = 0;
                for world_kind in 0..if std::env::var("AUTOFACT_R8_EQ_SMOKE").is_ok() {
                    1
                } else {
                    3
                } {
                    for yaw in 0..if std::env::var("AUTOFACT_R8_EQ_SMOKE").is_ok() {
                        1
                    } else {
                        4
                    } {
                        for night in [false, true] {
                            for zoom in [1.25, 3.0] {
                                let mut world = World::demo();
                                if world_kind > 0 {
                                    world.spawn_assembler_tier(
                                        12,
                                        10,
                                        world_kind + 1,
                                        crate::Dir::East,
                                        autofact_core::RecipeId::IronGear,
                                    );
                                }
                                for _ in 0..75 {
                                    world.step(crate::TICK_DT);
                                }
                                let mut s = Session::new(
                                    world,
                                    HudConfig::from_preset("immersive"),
                                    vw,
                                    vh,
                                );
                                s.enable_3d_camera(vw, vh);
                                s.cam_follow = false;
                                s.cam.zoom = zoom;
                                s.cam.yaw = 0.22 + yaw as f32 * std::f32::consts::FRAC_PI_2;
                                s.cam.center_on(10. * 32., 9. * 32., vw as f32, vh as f32);
                                s.solar_mode = if night {
                                    crate::SolarMode::FixedNight
                                } else {
                                    crate::SolarMode::FixedDay
                                };
                                s.canvas_hotbar_enabled = false;
                                s.sim_time = 2.5;
                                s.paused = true;
                                let saved = s.world.save_to_string();
                                pipe.enable_depth_prepass = false;
                                pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                                    .unwrap();
                                pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                                    .unwrap();
                                let a = read(&pipe);
                                let scene = pipe.scene_buf.clone();
                                pipe.enable_depth_prepass = true;
                                pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                                    .unwrap();
                                let b = read(&pipe);
                                assert_eq!(scene, pipe.scene_buf, "scene changed by depth prepass");
                                pipe.enable_depth_prepass = false;
                                pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                                    .unwrap();
                                let again = read(&pipe);
                                let changed = a
                                    .chunks_exact(4)
                                    .zip(b.chunks_exact(4))
                                    .filter(|(a, b)| a != b)
                                    .count();
                                let max =
                                    a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                                let repeat = a
                                    .chunks_exact(4)
                                    .zip(again.chunks_exact(4))
                                    .filter(|(a, b)| a != b)
                                    .count();
                                let name = format!(
                                    "w{world_kind}-yaw{yaw}-night{}-zoom{zoom}",
                                    u8::from(night)
                                );
                                save(format!("{name}-legacy.ppm"), &a);
                                save(format!("{name}-candidate.ppm"), &b);
                                lines.push(format!(
                                    "{name},{changed},{max},{repeat},{}",
                                    scene
                                        [SCENE3D_COUNTS_OFFSET..SCENE3D_COUNTS_OFFSET + MESH_COUNT]
                                        .iter()
                                        .sum::<f32>()
                                ));
                                if changed > 0 || repeat > 0 {
                                    failures += 1;
                                }
                                assert_eq!(saved, s.world.save_to_string());
                                assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
                            }
                        }
                    }
                }
                std::fs::write(root.join("comparison.csv"), lines.join("\n")).unwrap();
                println!(
                    "R8_EQUIVALENCE cases={} failures={failures} native={vw}x{vh}",
                    lines.len() - 1
                );
                assert_eq!(
                    failures, 0,
                    "depth prepass changed pixels; keep archived r7 default"
                );
                return;
            }

            // Explicit deterministic GL sub-tick sweep. A fixture, not a movie
            // of a player game; records real raster output at the five phases.
            if let Ok(root) = std::env::var("AUTOFACT_PORTAL_CAPTURE") {
                let root = std::path::Path::new(&root);
                std::fs::create_dir_all(root).unwrap();
                let mut samples = Vec::new();
                for scenario in 0..4 {
                    let incoming = scenario == 1;
                    let mut w = World::new();
                    let sm = w.spawn_smelter(8, 8, crate::Dir::East, 100.);
                    let bx = if incoming { 7 } else { 10 };
                    let bid = w.spawn_belt(bx, 8, crate::Dir::East);
                    if incoming {
                        let b = w.belts.get_mut(bid).unwrap();
                        b.item = Some(crate::ItemType::Ore);
                        b.progress = 0.95;
                    } else {
                        w.smelters.get_mut(sm).unwrap().output_plates = 1;
                    }
                    if scenario >= 2 {
                        let other = w.spawn_smelter(10, 6, crate::Dir::South, 100.);
                        w.smelters.get_mut(other).unwrap().output_plates = 1;
                        if scenario == 3 {
                            w.disabled_entities.insert(sm);
                        }
                    }
                    let mut s = Session::new(w, HudConfig::from_preset("immersive"), vw, vh);
                    s.enable_3d_camera(vw, vh);
                    s.cam_follow = false;
                    s.cam.zoom = 3.;
                    s.cam.center_on(9. * 32., 9. * 32., vw as f32, vh as f32);
                    s.solar_mode = crate::SolarMode::FixedDay;
                    s.canvas_hotbar_enabled = false;
                    s.belt_motion.before_step(&s.world);
                    s.world
                        .step_with_belt_transfers(crate::TICK_DT, &mut s.belt_transfers);
                    s.belt_motion
                        .after_step_with_transfers(&s.world, &s.belt_transfers);
                    if scenario >= 2 {
                        assert_eq!(s.belt_transfers.len(), 1);
                        assert_eq!(
                            s.belt_transfers[0].direction,
                            if scenario == 2 {
                                crate::Dir::East
                            } else {
                                crate::Dir::South
                            }
                        );
                    }
                    let saved = s.world.save_to_string();
                    for (i, alpha) in [0., 0.25, 0.5, 0.75, 1.].into_iter().enumerate() {
                        s.acc = alpha * crate::TICK_DT;
                        let p = autofact_core::Position { x: bx, y: 8 };
                        let cargo = if incoming {
                            s.belt_motion.visual(&s.world, bid, p, alpha, false)
                        } else {
                            s.belt_motion.arrival_visual(&s.world, bid, p, alpha, false)
                        }
                        .unwrap();
                        let g = cargo.clip.unwrap();
                        pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                            .unwrap();
                        let bucket = if incoming {
                            crate::mesh3d::MeshId::ItemOre
                        } else {
                            crate::mesh3d::MeshId::ItemIngot
                        } as usize;
                        let moving_cargo = s.mesh_buckets_buf[bucket].clone();
                        assert!(!moving_cargo.is_empty());
                        s.paused = true;
                        pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                            .unwrap();
                        assert_eq!(
                            moving_cargo, s.mesh_buckets_buf[bucket],
                            "pause changed cargo geometry at {alpha}"
                        );
                        s.paused = false;
                        pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                            .unwrap();
                        assert_eq!(
                            moving_cargo, s.mesh_buckets_buf[bucket],
                            "resume changed cargo geometry at {alpha}"
                        );
                        pipe.gl
                            .bind_framebuffer(glow::FRAMEBUFFER, Some(presentation));
                        let mut rgba = vec![0u8; vw * vh * 4];
                        pipe.gl.read_pixels(
                            0,
                            0,
                            vw as i32,
                            vh as i32,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelPackData::Slice(Some(&mut rgba)),
                        );
                        let mut ppm = format!("P6\n{vw} {vh}\n255\n").into_bytes();
                        for y in (0..vh).rev() {
                            for x in 0..vw {
                                let k = (y * vw + x) * 4;
                                ppm.extend_from_slice(&rgba[k..k + 3]);
                            }
                        }
                        let name = format!(
                            "{}-{i}.ppm",
                            match scenario {
                                0 => "salida",
                                1 => "entrada",
                                2 => "competencia-este",
                                _ => "competencia-sur",
                            }
                        );
                        std::fs::write(root.join(&name), ppm).unwrap();
                        samples.push(format!(
                            "{name} alpha={alpha} x={} y={} gate={:?} distance={}",
                            cargo.x, cargo.y, g.normal, g.distance
                        ));
                        assert_eq!(saved, s.world.save_to_string());
                        assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
                    }
                }
                std::fs::write(root.join("muestras.txt"), samples.join("\n")).unwrap();
                println!("PORTAL_GL_SWEEP passed: 60 real GL renders, 20 recorded frames; moving/paused/resumed cargo instance buffers identical at five phases in four scenarios, including two competing producers and both winners; world unchanged, GL error 0");
                return;
            }

            if let Ok(source) = std::env::var("AUTOFACT_AUDIT_SOURCE") {
                let source = std::path::Path::new(&source);
                let output = std::env::var("AUTOFACT_AUDIT_OUTPUT")
                    .unwrap_or_else(|_| "auditoria/desktop-antes".into());
                std::fs::create_dir_all(&output).unwrap();
                let read_scene = |path: std::path::PathBuf| -> Vec<f32> {
                    std::fs::read(path)
                        .unwrap()
                        .chunks_exact(4)
                        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                        .collect()
                };
                let save_fbo =
                    |pipe: &GlPipeline, fbo: glow::Framebuffer, path: std::path::PathBuf| {
                        let mut rgba = vec![0u8; vw * vh * 4];
                        pipe.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                        pipe.gl.read_pixels(
                            0,
                            0,
                            vw as i32,
                            vh as i32,
                            glow::RGBA,
                            glow::UNSIGNED_BYTE,
                            glow::PixelPackData::Slice(Some(&mut rgba)),
                        );
                        let mut ppm = format!("P6\n{vw} {vh}\n255\n").into_bytes();
                        for y in (0..vh).rev() {
                            for x in 0..vw {
                                let p = (y * vw + x) * 4;
                                ppm.extend_from_slice(&rgba[p..p + 3]);
                            }
                        }
                        std::fs::write(path, ppm).unwrap();
                        rgba
                    };
                for name in [
                    "mundo",
                    "inventario",
                    "construccion",
                    "investigacion",
                    "ensambladora",
                    "estacion",
                ] {
                    let reference = read_scene(source.join(format!("{name}.scene.f32")));
                    let map = std::fs::read_to_string(source.join(format!("{name}.map"))).unwrap();
                    let mut world = World::new();
                    world.load_from_str(&map).unwrap();
                    let mut s = Session::new(world, HudConfig::from_preset("immersive"), vw, vh);
                    s.enable_3d_camera(vw, vh);
                    s.canvas_hotbar_enabled = false;
                    s.cam_follow = false;
                    s.tool = crate::Tool::Inspect;
                    s.cam.zoom = reference[42];
                    s.cam.yaw = reference[43];
                    s.cam.pitch = reference[44];
                    s.cam.center_on(
                        reference[38] * 32.0,
                        reference[39] * 32.0,
                        vw as f32,
                        vh as f32,
                    );
                    s.sim_time = reference[41];
                    s.solar_phase = reference[114] / 24.0;
                    s.solar_mode = match (reference[54] as u32 >> 3) & 3 {
                        1 => crate::SolarMode::FixedDay,
                        2 => crate::SolarMode::FixedNight,
                        _ => crate::SolarMode::AutoCycle,
                    };
                    s.build_mode = if reference[51] > 0.5 {
                        crate::BuildMode::Cost
                    } else {
                        crate::BuildMode::Sandbox
                    };
                    s.paused = reference[52] > 0.5;
                    if reference[103] > 0.0 {
                        s.selected_cell = Some((reference[104] as i32, reference[105] as i32));
                    }
                    pipe.native_ui = crate::desktop_ui::DesktopUi::default();
                    pipe.native_ui.inventory = name == "inventario" || name == "construccion";
                    pipe.native_ui.catalog = name == "construccion";
                    let world_before = s.world.save_to_string();
                    pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                        .unwrap();
                    if name == "investigacion" {
                        pipe.native_ui.research_choice = Some(1);
                        pipe.render_frame(&mut s, &sprites, vw as u32, vh as u32)
                            .unwrap();
                    }
                    let output = std::path::Path::new(&output);
                    assert_eq!(
                        s.world.save_to_string(),
                        world_before,
                        "compositor changed game rules/state"
                    );
                    let frame = save_fbo(&pipe, presentation, output.join(format!("{name}.ppm")));
                    let mut opaque = 0usize;
                    for (i, &pixel) in pipe.hud_u32.iter().enumerate() {
                        if pixel >> 24 == 255 {
                            let x = i % vw;
                            let y = i / vw;
                            let j = ((vh - 1 - y) * vw + x) * 4;
                            assert_eq!(
                                &frame[j..j + 3],
                                &[(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8],
                                "sharp foreground pixel changed: {name} ({x},{y})"
                            );
                            opaque += 1;
                        }
                    }
                    std::fs::write(output.join(format!("{name}.compositor.txt")),format!("opaque_foreground_pixels_verified={opaque}\nsigma={}\nworld_save_unchanged=true\n",pipe.native_ui.backdrop_sigma(&s))).unwrap();
                    save_fbo(
                        &pipe,
                        pipe.targets.as_ref().unwrap().fbo_scene,
                        output.join(format!("{name}.mundo.ppm")),
                    );
                    let bytes: Vec<u8> = pipe
                        .scene_buf
                        .iter()
                        .flat_map(|f| f.to_le_bytes())
                        .collect();
                    std::fs::write(output.join(format!("{name}.scene.f32")), bytes).unwrap();
                    let boxes = pipe
                        .native_ui
                        .hits
                        .iter()
                        .map(|h| {
                            format!(
                                "{:?}\t{}\t{}\t{}\t{}\t{}",
                                h.action, h.rect.x, h.rect.y, h.rect.w, h.rect.h, h.label
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("\n");
                    std::fs::write(output.join(format!("{name}.hitboxes.tsv")), boxes).unwrap();
                    assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
                    println!(
                        "Native actual GL framebuffer captured: {name}, {} floats",
                        pipe.scene_buf.len()
                    );
                }
                // Exercise allocation/deletion on resize, both Gaussian radii and a
                // constant-color invariant. These targets do not contain the web image.
                pipe.ensure_targets(64, 64).unwrap();
                let t = pipe.targets.as_ref().unwrap();
                let constant: Vec<u8> = [64u8, 128, 192, 255].repeat(64 * 64);
                pipe.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex_backdrop));
                pipe.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    64,
                    64,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&constant)),
                );
                for sigma in [3.0, 5.0] {
                    pipe.blur_pass(t, t.tex_backdrop, Some(t.fbo_blur), sigma, true);
                    pipe.blur_pass(t, t.tex_blur, Some(presentation), sigma, false);
                    let mut pixel = [0u8; 4];
                    pipe.gl.read_pixels(
                        32,
                        32,
                        1,
                        1,
                        glow::RGBA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelPackData::Slice(Some(&mut pixel)),
                    );
                    assert_eq!(
                        pixel,
                        [64, 128, 192, 255],
                        "Gaussian changed a constant color"
                    );
                }
                let mut impulse = vec![0u8; 64 * 64 * 4];
                for p in impulse.chunks_exact_mut(4) {
                    p[3] = 255;
                }
                impulse[(32 * 64 + 32) * 4..(32 * 64 + 32) * 4 + 3].fill(255);
                pipe.gl.bind_texture(glow::TEXTURE_2D, Some(t.tex_backdrop));
                pipe.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    0,
                    64,
                    64,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&impulse)),
                );
                pipe.blur_pass(t, t.tex_backdrop, Some(t.fbo_blur), 3.0, true);
                pipe.blur_pass(t, t.tex_blur, Some(presentation), 3.0, false);
                let mut samples = [0u8; 5 * 4];
                pipe.gl.read_pixels(
                    30,
                    32,
                    5,
                    1,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut samples)),
                );
                assert!(samples[8] > 0 && samples[8] < 255);
                assert_eq!(samples[0], samples[16]);
                assert_eq!(samples[4], samples[12]);
                pipe.ensure_targets(vw as i32, vh as i32).unwrap();
                assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
                std::fs::write(std::path::Path::new(&output).join("compositor-gl.txt"),"resize_1100x820_64x64_1100x820=passed\nconstant_RGB_64_128_192_sigma3_sigma5=exact\nimpulse_spreads_and_is_symmetric=passed\nGL_error=0\n").unwrap();
                std::fs::write(
                    std::path::Path::new(&output).join("renderer.txt"),
                    pipe.gl.get_parameter_string(glow::RENDERER),
                )
                .unwrap();
                return;
            }

            for _ in 0..320 {
                session.update(1.0 / 20.0, vw, vh, &FrameInput::default(), &mut dummy);
            }

            // Read the real presentation FBO: includes backdrop blur, shadows and HUD.
            let dump_composite_ppm = |pipe: &mut GlPipeline, path: &str| {
                pipe.gl
                    .bind_framebuffer(glow::FRAMEBUFFER, pipe.presentation_target);
                let mut rgba = vec![0u8; vw * vh * 4];
                pipe.gl.read_pixels(
                    0,
                    0,
                    vw as i32,
                    vh as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelPackData::Slice(Some(&mut rgba)),
                );
                let mut ppm = format!("P6\n{vw} {vh}\n255\n").into_bytes();
                for y in (0..vh).rev() {
                    for x in 0..vw {
                        let i = (y * vw + x) * 4;
                        ppm.extend_from_slice(&rgba[i..i + 3]);
                    }
                }
                let root = std::env::var("AUTOFACT_CAPTURE_DIR")
                    .unwrap_or_else(|_| "verification/gpu".into());
                std::fs::create_dir_all(&root).unwrap();
                std::fs::write(
                    std::path::Path::new(&root)
                        .join(std::path::Path::new(path).file_name().unwrap()),
                    ppm,
                )
                .unwrap();
                assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
            };

            // Captura 1: Complejo Este de 2 Laboratorios Modulares 2×2 encadenados por Brazo 3D + Árbol Tecnológico abierto
            session.cam_follow = false;
            session.cam.zoom = 2.45;
            session
                .cam
                .center_on(24.5 * 32.0, 8.8 * 32.0, vw as f32, vh as f32);
            session.selected_cell = Some((26, 7));
            session.flow_overlay = true;
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render labs daisy");
            dump_composite_ppm(&mut pipe, "/tmp/phase2b2_labs_daisy.ppm");

            // Captura 2: Cápsula EV-07 con Bahía Receptora Este (`PodDockBay`), puertos `x=0` y Haz Orbital activo!
            session
                .world
                .research
                .unlock(autofact_core::TechId::OrbitalTransponder);
            session.cam.zoom = 2.30;
            session
                .cam
                .center_on(-1.0 * 32.0, 9.6 * 32.0, vw as f32, vh as f32);
            session.selected_cell = Some((-3, 9));
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render ev07 orbital");
            dump_composite_ppm(&mut pipe, "/tmp/phase2b2_ev07_orbital.ppm");

            // Captura 3 (Fase 3A): Puesto Avanzado de Carbón Antracita Este (`chunk (1,0)`) + UI Minero + Losas FICSIT
            session.flow_overlay = false;
            session.tool = crate::hud::Tool::Slab;
            let coal_miner_pos = session
                .world
                .miners
                .iter()
                .find(|(_, m)| m.output == autofact_core::ItemType::Coal)
                .and_then(|(eid, _)| session.world.positions.get(eid))
                .map(|p| (p.x, p.y))
                .unwrap_or((36, 11));
            session.selected_cell = Some(coal_miner_pos);
            session.cam.zoom = 2.45;
            session.cam.center_on(
                (coal_miner_pos.0 as f32 + 1.2) * 32.0,
                (coal_miner_pos.1 as f32 + 0.5) * 32.0,
                vw as f32,
                vh as f32,
            );
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render phase3a coal outpost");
            dump_composite_ppm(&mut pipe, "/tmp/phase3a_coal_outpost.ppm");

            // Captura 4 (Fase 3A): Exploración de Planeta Abierto 32×32 + Calzada FICSIT + Radar Planetario Dinámico
            session.selected_cell = None;
            for gx in 41..=56 {
                let _ = session
                    .world
                    .place_slab(gx, 10, autofact_core::BuildMode::Sandbox);
                let _ = session
                    .world
                    .place_slab(gx, 11, autofact_core::BuildMode::Sandbox);
            }
            session.world.explore_chunks_around(54, 18, 2);
            session.player_x = 50.5 * 32.0;
            session.player_y = 10.5 * 32.0;
            session.cam.zoom = 1.38;
            session
                .cam
                .center_on(47.0 * 32.0, 13.5 * 32.0, vw as f32, vh as f32);
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render phase3a open planet");
            dump_composite_ppm(&mut pipe, "/tmp/phase3a_open_planet.ppm");

            // Captura 5 (Fase 3B): Dorsal Eléctrica 3D — EV-07 + Postes Eléctricos + Catenarias Colgantes + Zonas 7x7 + UI Poste
            session.tool = crate::hud::Tool::Build(autofact_core::BuildKind::PowerPole);
            session.selected_cell = Some((6, 9));
            session.flow_overlay = true;
            session.cam.zoom = 1.95;
            session
                .cam
                .center_on(7.5 * 32.0, 9.5 * 32.0, vw as f32, vh as f32);
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render phase3b power grid");
            dump_composite_ppm(&mut pipe, "/tmp/phase3b_power_grid.ppm");

            // Captura 6 (Fase 3B): Central Térmica de Carbón 2x2 — Calderas gemelas + Rueda Volante + Humo 3D + Catenarias + UI Generador
            session.flow_overlay = false;
            session.tool = crate::hud::Tool::Inspect;
            let coal_gen_pos = session
                .world
                .spatial_entries()
                .find(|&(_, id)| session.world.coal_generators.get(id).is_some())
                .map(|(p, _)| (p.x, p.y))
                .unwrap_or((37, 9));
            session.selected_cell = Some(coal_gen_pos);
            session.cam.zoom = 2.55;
            session.cam.center_on(
                (coal_gen_pos.0 as f32 + 1.0) * 32.0,
                (coal_gen_pos.1 as f32 + 0.8) * 32.0,
                vw as f32,
                vh as f32,
            );
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render phase3b coal power plant");
            dump_composite_ppm(&mut pipe, "/tmp/phase3b_coal_power_plant.ppm");

            // Captura 7 (Fase 3.5): Xeno-Bosque + Resto Orbital + Pionero disparando el Láser Extractor 3D
            session.selected_cell = None;
            session.player_x = 3.8 * 32.0;
            session.player_y = 19.4 * 32.0;
            session.player_angle = (21.5_f32 - 19.4).atan2(5.5 - 3.8);
            session.laser_active_cell = Some((5, 21));
            session.laser_active_kind = 4;
            session.laser_progress_norm = 0.65;
            session.sim_time = 2.4;
            session.cam.zoom = 2.05;
            session
                .cam
                .center_on(4.2 * 32.0, 21.2 * 32.0, vw as f32, vh as u32 as f32);
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render phase35 flora wreck laser");
            dump_composite_ppm(&mut pipe, "/tmp/phase35_flora_laser.ppm");
            let world_before = session.world.save_to_string();
            pipe.native_ui.high_quality = true;
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("render HQ shadows");
            assert_eq!(
                session.world.save_to_string(),
                world_before,
                "graphics setting modified simulation"
            );
            assert!(pipe.shadow_res == 4096 || !pipe.native_ui.high_quality);
            assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
            dump_composite_ppm(&mut pipe, "/tmp/native_high_quality.ppm");
            println!(
                "Native GL renderer: {}; shadow map: {}",
                pipe.gl.get_parameter_string(glow::RENDERER),
                pipe.shadow_res
            );
            pipe.native_ui.high_quality = false;
            pipe.render_frame(&mut session, &sprites, vw as u32, vh as u32)
                .expect("restore reference shadows");
            assert_eq!(pipe.shadow_res, 2048);
        }
    }
}

#[cfg(test)]
mod r8_prepass_tests {
    use super::*;
    #[test]
    fn r8_rejected_optimization_is_opt_in_and_uses_only_large_opaque_bodies() {
        assert!(!r8_prepass_requested(None));
        assert!(!r8_prepass_requested(Some("0")));
        assert!(!r8_prepass_requested(Some("true")));
        assert!(r8_prepass_requested(Some("1")));
        let selected: Vec<_> = (0..MESH_COUNT).filter(|i| r8_large_occluder(*i)).collect();
        assert_eq!(selected.len(), 11);
        assert!(selected.iter().all(|i| *i < FIRST_TRANSLUCENT_MESH));
        assert!(![0, 1, 3, 6, 7, 42, 49]
            .iter()
            .any(|i| r8_large_occluder(*i)));
    }
}
