//! Opt-in diagnostic wall-clock attribution. Never enabled for normal play.
//! `AUTOFACT_RENDER_PROFILE=/path.csv`; optional `AUTOFACT_RENDER_PROFILE_SYNC=1`
//! inserts glFinish at boundaries, serializing CPU + GL completion for attribution.
//! Submit mode measures CPU submission only; neither mode is a GPU timer query.
use glow::HasContext;
use std::{fs::File, io::Write, time::Instant};
pub(crate) const UPDATE: usize = 0;
pub(crate) const SCENE: usize = 1;
pub(crate) const UPLOAD: usize = 2;
pub(crate) const SHADOW: usize = 3;
pub(crate) const WORLD: usize = 4;
pub(crate) const PARTICLES: usize = 5;
pub(crate) const HUD_CPU: usize = 6;
pub(crate) const HUD_GL: usize = 7;
pub(crate) const QA: usize = 8;
pub(crate) const PRESENT: usize = 9;
pub(crate) const WINDOW: usize = 10;
const N: usize = 11;
pub(crate) const HEADER:&str="frame,mode,paused,width,height,instances,update_ms,scene_pack_ms,instance_upload_ms,shadow_ms,world_ms,particles_ms,hud_cpu_ms,hud_gl_ms,qa_ms,present_ms,window_ms\n";
pub(crate) struct RenderProfile {
    file: Option<File>,
    sync: bool,
    last: Option<Instant>,
    times: [f64; N],
    frame: u64,
}
impl RenderProfile {
    pub fn from_env() -> Self {
        let file =
            std::env::var_os("AUTOFACT_RENDER_PROFILE").and_then(|p| match File::create(p) {
                Ok(mut f) => {
                    let _ = f.write_all(HEADER.as_bytes());
                    Some(f)
                }
                Err(e) => {
                    eprintln!("Render profile disabled: {e}");
                    None
                }
            });
        Self {
            file,
            sync: std::env::var("AUTOFACT_RENDER_PROFILE_SYNC").as_deref() == Ok("1"),
            last: None,
            times: [0.; N],
            frame: 0,
        }
    }
    pub fn enabled(&self) -> bool {
        self.file.is_some()
    }
    pub unsafe fn begin(&mut self, gl: &glow::Context) {
        if self.file.is_none() {
            return;
        }
        if self.sync {
            gl.finish();
        }
        self.times.fill(0.);
        self.last = Some(Instant::now());
    }
    pub unsafe fn mark(&mut self, gl: &glow::Context, index: usize) {
        if self.file.is_none() {
            return;
        }
        if self.sync {
            gl.finish();
        }
        let now = Instant::now();
        if let Some(t) = self.last {
            self.times[index] += now.duration_since(t).as_secs_f64() * 1000.;
        }
        self.last = Some(now);
    }
    pub fn write(&mut self, paused: bool, w: usize, h: usize, instances: usize) {
        let Some(file) = self.file.as_mut() else {
            return;
        };
        let row = format!(
            "{},{},{},{},{},{},{}\n",
            self.frame,
            if self.sync {
                "serialized_finish"
            } else {
                "cpu_submit"
            },
            u8::from(paused),
            w,
            h,
            instances,
            self.times.map(|x| format!("{x:.6}")).join(",")
        );
        if let Err(e) = file.write_all(row.as_bytes()) {
            eprintln!("Render profile write: {e}");
            self.file = None;
        }
        self.frame += 1;
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn schema_is_explicit_and_all_stages_are_unique() {
        let names = super::HEADER.trim().split(',').collect::<Vec<_>>();
        assert_eq!(names.len(), 6 + super::N);
        let mut unique = names.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), names.len());
        assert!(
            names.contains(&"present_ms")
                && names.contains(&"shadow_ms")
                && names.contains(&"hud_cpu_ms")
        );
    }
}
