//! Opt-in deterministic EGL profiling and full-presentation readback; no gameplay commands.
use super::*;
use crate::desktop_ui::hud_ab_tests::setup;
use std::{fs, path::Path, time::Instant};
pub(super) unsafe fn run(
    pipe: &mut GlPipeline,
    sprites: &Sprites,
    presentation: glow::Framebuffer,
    w: usize,
    h: usize,
    root: &Path,
) {
    fs::create_dir_all(root).unwrap();
    assert!(
        pipe.hud_profile.enabled(),
        "AUTOFACT_HUD_PROFILE must name a new CSV"
    );
    let mut rows = String::from("state,scale,start_frame,end_frame,sample,cpu_frame_ms\n");
    for (name, state) in [("playing", 0), ("inventory", 4), ("laboratory", 8)] {
        let (mut s, ui) = setup(w, h, 100, state);
        pipe.native_ui = ui;
        s.enable_3d_camera(w, h);
        s.cam_follow = false;
        s.sim_time = 2.5;
        s.solar_mode = crate::SolarMode::FixedDay;
        s.cam.zoom = 0.59092224;
        s.cam.yaw = 0.22;
        s.cam.pitch = 0.82;
        s.cam.center_on(14. * 32., 9. * 32., w as f32, h as f32);
        let original = s.world.save_to_string();
        for _ in 0..8 {
            pipe.profile.begin(&pipe.gl);
            pipe.render_frame(&mut s, sprites, w as u32, h as u32)
                .unwrap();
            pipe.gl.flush();
        }
        let start = pipe.hud_profile.frame_index();
        for sample in 0..24 {
            let now = Instant::now();
            pipe.profile.begin(&pipe.gl);
            pipe.render_frame(&mut s, sprites, w as u32, h as u32)
                .unwrap();
            pipe.gl.flush();
            let elapsed_ms = now.elapsed().as_secs_f64() * 1000.;
            pipe.profile.write(s.paused, w, h, 0);
            rows.push_str(&format!(
                "{name},100,{start},{},{sample},{:.6}\n",
                pipe.hud_profile.frame_index(),
                elapsed_ms
            ));
        }
        // Drain only after the measured interval; normal collection never waits.
        pipe.gl.finish();
        pipe.hud_profile.poll(&pipe.gl);
        pipe.gl
            .bind_framebuffer(glow::FRAMEBUFFER, Some(presentation));
        let mut rgba = vec![0; w * h * 4];
        pipe.gl.read_pixels(
            0,
            0,
            w as i32,
            h as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut rgba)),
        );
        fs::write(root.join(format!("{name}.rgba")), &rgba).unwrap();
        assert_eq!(original, s.world.save_to_string());
        assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
    }
    fs::write(root.join("cpu-frames.csv"), rows).unwrap();
    fs::write(root.join("renderer.txt"),format!("{}\n{}\n{}\nsize={w}x{h}\n24frames/state after8warmup;no present or native OS window\nquery interval includes ordered GL execution/idle/stalls,not isolated GPU busy time\nfinish drains only outside measured intervals unless explicit render-profile-sync requested\n",pipe.gl.get_parameter_string(glow::VENDOR),pipe.gl.get_parameter_string(glow::RENDERER),pipe.gl.get_parameter_string(glow::VERSION))).unwrap();
    println!("HUD_GL_DIAGNOSTIC_PASS {w}x{h}");
}
