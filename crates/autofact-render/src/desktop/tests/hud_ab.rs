//! Differential tests and opt-in CPU-only benchmark; never part of game binaries.
use super::*;
use std::cell::Cell;
thread_local! { static REFERENCE: Cell<bool> = const { Cell::new(false) }; }
pub(crate) fn use_reference() -> bool {
    REFERENCE.with(Cell::get)
}
pub(crate) fn reference<T>(on: bool, f: impl FnOnce() -> T) -> T {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) {
            REFERENCE.with(|r| r.set(self.0));
        }
    }
    let _reset = Reset(REFERENCE.with(|r| r.replace(on)));
    f()
}
pub(crate) fn setup(w: usize, h: usize, scale: u16, state: usize) -> (Session, DesktopUi) {
    let mut s = Session::new(
        crate::World::demo(),
        crate::HudConfig::from_preset("immersive"),
        w,
        h,
    );
    let mut ui = DesktopUi::default();
    ui.ui_scale = scale;
    match state {
        1 => s.paused = true,
        2 => ui.large_hud_text = true,
        3 => ui.settings = true,
        4 => ui.inventory = true,
        5 => ui.atlas.open = true,
        6 => ui.system = true,
        7 => ui.enable_native_lifecycle(),
        8 => {
            s.world.spawn_lab(4, 4, crate::Dir::East);
            s.selected_cell = Some((4, 4));
        }
        9 => {
            s.flow_overlay = true;
        }
        10 => {
            s.tool = Tool::Build(BuildKind::Belt);
        }
        11 => {
            ui.focused = Some(0);
        }
        _ => (),
    }
    (s, ui)
}
#[test]
fn full_ui_layers_pixels_hits_and_state_match_reference() {
    let mut count = 0;
    for (w, h) in [(640, 480), (800, 600), (1280, 720), (1920, 1080)] {
        for scale in [100, 125, 150] {
            for state in 0..12 {
                let (s, mut old) = setup(w, h, scale, state);
                let (_, mut new) = setup(w, h, scale, state);
                let world = s.world.save_to_string();
                let camera = format!("{:?}", s.cam);
                for layer in 0..3 {
                    let mut a = vec![0x17012345; w * h];
                    let mut b = a.clone();
                    reference(true, || match layer {
                        0 => old.draw_background(&s, &mut a, w, h),
                        1 => old.draw_foreground(&s, &mut a, w, h),
                        _ => old.draw(&s, &mut a, w, h),
                    });
                    reference(false, || match layer {
                        0 => new.draw_background(&s, &mut b, w, h),
                        1 => new.draw_foreground(&s, &mut b, w, h),
                        _ => new.draw(&s, &mut b, w, h),
                    });
                    assert!(a==b,"pixel mismatch {w}x{h} scale={scale} state={state} layer={layer}; {} differences",a.iter().zip(&b).filter(|(x,y)|x!=y).count());
                    assert_eq!(
                        format!("{:?}", old.hits),
                        format!("{:?}", new.hits),
                        "hits {w}x{h} {scale} {state} {layer}"
                    );
                    assert_eq!(old.viewport, new.viewport);
                    assert_eq!(old.physical_viewport, new.physical_viewport);
                    count += 1;
                }
                assert_eq!(world, s.world.save_to_string());
                assert_eq!(camera, format!("{:?}", s.cam));
            }
        }
    }
    println!("HUD_MINIMAP_EQUIVALENCE layer_comparisons={count}");
}
#[test]
#[ignore = "CPU-only microbenchmark: run alone in release, not a game FPS benchmark"]
fn benchmark_hud_minimap_abba() {
    use std::{hint::black_box, time::Instant};
    for (w, h, scale) in [(1280, 720, 100), (1920, 1080, 100), (1280, 720, 150)] {
        let (s, mut ui) = setup(w, h, scale, 0);
        let mut buf = vec![0; w * h];
        for on in [true, false] {
            reference(on, || {
                for _ in 0..40 {
                    ui.draw_background(black_box(&s), black_box(&mut buf), w, h);
                }
            });
        }
        let mut before = Vec::new();
        let mut after = Vec::new();
        for block in 0..8 {
            let order = if block % 2 == 0 {
                [true, false, false, true]
            } else {
                [false, true, true, false]
            };
            for on in order {
                let t = Instant::now();
                reference(on, || {
                    for _ in 0..60 {
                        ui.draw_background(black_box(&s), black_box(&mut buf), w, h);
                    }
                });
                let ms = t.elapsed().as_secs_f64() * 1000. / 60.;
                if on {
                    before.push(ms)
                } else {
                    after.push(ms)
                }
                black_box(&buf);
                black_box(&ui.hits);
            }
        }
        println!("HUD_MINIMAP_BENCH {{\"width\":{w},\"height\":{h},\"scale\":{scale},\"frames_per_batch\":60,\"reference_ms\":{before:?},\"candidate_ms\":{after:?}}}");
    }
}
