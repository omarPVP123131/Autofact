// Included only inside Linux EGL test module. Full presentation A/B/A, not just world FBO.
unsafe fn run_hud_equivalence(
    pipe: &mut GlPipeline, sprites: &Sprites, presentation: glow::NativeFramebuffer,
    vw: usize, vh: usize, root: &str,
) {
    use crate::desktop_ui::hud_ab_tests::{reference, setup};
    let root=std::path::Path::new(root);std::fs::create_dir_all(root).unwrap();
    let read=|pipe:&GlPipeline| {
        pipe.gl.bind_framebuffer(glow::FRAMEBUFFER,Some(presentation));
        let mut rgba=vec![0u8;vw*vh*4];
        pipe.gl.read_pixels(0,0,vw as i32,vh as i32,glow::RGBA,glow::UNSIGNED_BYTE,glow::PixelPackData::Slice(Some(&mut rgba)));
        rgba
    };
    let mut lines=vec!["width,height,scale,state,night,changed_pixels,reference_repeat_changed,max_channel_delta".to_string()];
    let mut failures=0;
    let blur=std::env::var("AUTOFACT_HUD_BLUR_EQUIVALENCE").as_deref()==Ok("1");
    let states: &[usize]=if blur { &[0,1,2,3,4,5,6,7,8,9,10,11] } else { &[0,1,3,4,5,8] };
    for scale in [100,125,150] { for &state in states { for night in [false,true] {
        let (mut s,ui)=setup(vw,vh,scale,state);
        s.enable_3d_camera(vw,vh);s.cam_follow=false;
        s.cam.zoom=0.59092224;s.cam.yaw=0.22;s.cam.pitch=0.82;
        s.cam.center_on(14.*32.,9.*32.,vw as f32,vh as f32);
        s.solar_mode=if night {crate::SolarMode::FixedNight} else {crate::SolarMode::FixedDay};
        s.sim_time=2.5;s.canvas_hotbar_enabled=false;
        let before=s.world.save_to_string();pipe.native_ui=ui;
        if blur {pipe.blur_programs.reference=true;}
        for _ in 0..2 {reference(true,||pipe.render_frame(&mut s,sprites,vw as u32,vh as u32).unwrap());}
        reference(true,||pipe.render_frame(&mut s,sprites,vw as u32,vh as u32).unwrap());let a=read(pipe);
        if blur {pipe.blur_programs.reference=false;}
        reference(false,||pipe.render_frame(&mut s,sprites,vw as u32,vh as u32).unwrap());let b=read(pipe);
        if blur {pipe.blur_programs.reference=true;}
        reference(true,||pipe.render_frame(&mut s,sprites,vw as u32,vh as u32).unwrap());let again=read(pipe);
        let changed=a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(a,b)|a!=b).count();
        let repeat=a.chunks_exact(4).zip(again.chunks_exact(4)).filter(|(a,b)|a!=b).count();
        let max=a.iter().zip(&b).map(|(a,b)|a.abs_diff(*b)).max().unwrap();
        if changed!=0||repeat!=0 {failures+=1;}
        lines.push(format!("{vw},{vh},{scale},{state},{night},{changed},{repeat},{max}"));
        assert_eq!(before,s.world.save_to_string());assert_eq!(pipe.gl.get_error(),glow::NO_ERROR);
        if scale==100 && state==0 {
            let mut ppm=format!("P6\n{vw} {vh}\n255\n").into_bytes();
            for y in (0..vh).rev() {for x in 0..vw {let k=(y*vw+x)*4;ppm.extend_from_slice(&b[k..k+3]);}}
            std::fs::write(root.join(format!("candidate-night{night}.ppm")),ppm).unwrap();
        }
    } } }
    std::fs::write(root.join("comparison.csv"),lines.join("\n")+"\n").unwrap();
    println!("R9_HUD_GL_EQUIVALENCE cases={} failures={failures} full_presentation={vw}x{vh} renderer={}",lines.len()-1,pipe.gl.get_parameter_string(glow::RENDERER));
    assert_eq!(failures,0,"full HUD presentation differs from reference");
}
