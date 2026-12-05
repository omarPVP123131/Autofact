//! Deterministic offscreen world profiling. Not native presentation or gameplay throughput.
use super::*;
use std::{fs, path::Path, time::Instant};
fn fixture(lines: usize) -> String {
    let mut text=String::from("# Autofact save v11\nCONFIG require_power 0\nCONFIG require_veins 0\nPLANET 0000000000000001 0\n");
    for i in 0..lines {
        let (x, y) = (6 + (i % 32) * 10, 4 + (i / 32) * 4);
        text.push_str(&format!("MINER {x} {y} E 0.2 ore 0\nBELT {} {y} E ore 0.4\nSMELTER2 {} {y} E auto ore 0.25 0 1 0 0\nBELT {} {y} E plate 0.6\nBELT {} {y} E none 0\nSILO2 {} {y} 0 0 0 0 0 0 0 0 0\n",x+1,x+2,x+4,x+5,x+6));
    }
    text
}
pub(super) unsafe fn run(
    pipe: &mut GlPipeline,
    sprites: &Sprites,
    presentation: glow::Framebuffer,
    w: usize,
    h: usize,
    root: &Path,
) {
    fs::create_dir_all(root).unwrap();
    let samples: usize = std::env::var("AUTOFACT_WORLD_SAMPLES")
        .ok()
        .map(|s| s.parse().unwrap())
        .unwrap_or(48);
    assert!((12..=600).contains(&samples));
    let mut cpu =
        String::from("case,frame,sample,cpu_frame_ms,instances,lights,particles,entities\n");
    let mut cases = String::from("case,start_frame,end_frame,completed_block_ms,samples\n");
    let mut opportunity = std::env::var_os("AUTOFACT_LIGHT_OPPORTUNITY")
        .map(|_| crate::light_bounds_contract::opportunity::Audit::new(root));
    let view = std::env::var("AUTOFACT_WORLD_VIEW").unwrap_or_else(|_| "base".into());
    let (zoom, yaw, pitch, cx, cy) = match view.as_str() {
        "base" => (0.59092224, 0.22, 0.82, 14., 9.),
        "rotated" => (0.75, -0.55, 1.02, 18., 11.),
        _ => panic!("Unknown test world camera"),
    };
    let mut logical_frame = 0u64;
    for lines in [16, 128, 1024] {
        for night in [false, true] {
            let name = format!(
                "entities{}-{}",
                lines * 6,
                if night { "night" } else { "day" }
            );
            let mut world = World::new();
            world.load_from_str(&fixture(lines)).unwrap();
            assert_eq!(world.positions.iter().count(), lines * 6);
            let mut s = Session::new(world, HudConfig::from_preset("immersive"), w, h);
            pipe.native_ui = crate::desktop_ui::DesktopUi::default();
            s.enable_3d_camera(w, h);
            s.cam_follow = false;
            s.paused = true;
            s.sim_time = 2.5;
            s.solar_mode = if night {
                crate::SolarMode::FixedNight
            } else {
                crate::SolarMode::FixedDay
            };
            s.cam.zoom = zoom;
            s.cam.yaw = yaw;
            s.cam.pitch = pitch;
            s.cam.center_on(cx * 32., cy * 32., w as f32, h as f32);
            let original = s.world.save_to_string();
            fs::write(root.join(format!("{name}.map")), &original).unwrap();
            for _ in 0..8 {
                pipe.profile.begin(&pipe.gl);
                pipe.render_frame(&mut s, sprites, w as u32, h as u32)
                    .unwrap();
                pipe.gl.flush();
                logical_frame += 1;
            }
            // Drain warmup before timing a completed block; no per-stage completion waits.
            pipe.gl.finish();
            pipe.world_profile.poll(&pipe.gl);
            let start = logical_frame;
            let block = Instant::now();
            for sample in 0..samples {
                pipe.profile.begin(&pipe.gl);
                let now = Instant::now();
                pipe.render_frame(&mut s, sprites, w as u32, h as u32)
                    .unwrap();
                pipe.gl.flush();
                let ms = now.elapsed().as_secs_f64() * 1000.;
                let instances: usize = (0..MESH_COUNT)
                    .map(|i| pipe.scene_buf[SCENE3D_COUNTS_OFFSET + i] as usize)
                    .sum();
                cpu.push_str(&format!(
                    "{name},{},{sample},{ms:.6},{instances},{},{},{}\n",
                    logical_frame,
                    pipe.scene_buf[94],
                    pipe.scene_buf[95],
                    lines * 6
                ));
                pipe.profile.write(true, w, h, instances);
                logical_frame += 1;
            }
            assert!(
                pipe.scene_buf[95] > 0.0,
                "active furnace fixture must exercise particles"
            );
            pipe.gl.finish();
            let elapsed = block.elapsed().as_secs_f64() * 1000.;
            pipe.world_profile.poll(&pipe.gl);
            cases.push_str(&format!(
                "{name},{start},{},{elapsed:.6},{samples}\n",
                logical_frame
            ));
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
            fs::write(root.join(format!("{name}.rgba")), rgba).unwrap();
            if let Some(masks) = &pipe.instance_masks {
                masks.record(root, &name, pipe.scene_buf[94] as usize);
            }
            if let Some(audit) = &mut opportunity {
                audit.record(&name, &pipe.scene_buf).unwrap();
            }
            assert_eq!(original, s.world.save_to_string());
            assert_eq!(pipe.gl.get_error(), glow::NO_ERROR);
        }
    }
    if let Some(audit) = opportunity {
        audit.finish();
    }
    fs::write(root.join("cpu.csv"), cpu).unwrap();
    fs::write(root.join("cases.csv"), cases).unwrap();
    fs::write(root.join("renderer.txt"),format!("{}\n{}\n{}\nviewport={w}x{h};shadow={}\ncamera=({cx},{cy}),zoom={zoom},yaw={yaw},pitch={pitch},view={view},time=2.5;paused;no modals\n8warmup;{samples}frames/case;finish only outside measured block except final completion drain included\nGL timestamps include queue idle/stalls;not isolated GPU busy time;no OS presentation\n",pipe.gl.get_parameter_string(glow::VENDOR),pipe.gl.get_parameter_string(glow::RENDERER),pipe.gl.get_parameter_string(glow::VERSION),pipe.shadow_res)).unwrap();
    println!("WORLD_GL_AUDIT_PASS cases=6 samples={samples} pixels={w}x{h}");
}
#[cfg(test)]
mod tests {
    #[test]
    fn fixture_is_valid_and_reproducible() {
        for lines in [16, 128, 1024] {
            let text = super::fixture(lines);
            let mut a = World::new();
            a.load_from_str(&text).unwrap();
            assert_eq!(a.positions.iter().count(), lines * 6);
            let saved = a.save_to_string();
            let mut b = World::new();
            b.load_from_str(&saved).unwrap();
            assert_eq!(saved, b.save_to_string());
        }
    }
    use super::World;
}
