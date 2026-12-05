//! Opt-in bounded asynchronous timestamp diagnostics, never waits for a GPU result.
//! CPU call duration and ordered GL timestamp intervals are different observations.
use glow::HasContext;
use std::{fs::File, io::Write, time::Instant};
pub(crate) const WORLD: usize = 0;
pub(crate) const UPLOAD: usize = 1;
pub(crate) const BLIT: usize = 2;
pub(crate) const BLEND: usize = 3;
pub(crate) const BLUR_H: usize = 4;
pub(crate) const BLUR_V: usize = 5;
pub(crate) const FG_UPLOAD: usize = 6;
pub(crate) const FG_BLEND: usize = 7;
const STAGES: usize = 8;
const RING: usize = 8;
const NAMES: [&str; STAGES] = [
    "world_and_particles",
    "background_upload",
    "scene_blit",
    "background_blend",
    "blur_horizontal",
    "blur_vertical",
    "foreground_upload",
    "foreground_blend",
];
struct Sample {
    queries: [[glow::Query; 2]; STAGES],
    cpu: [f64; STAGES],
    used: [bool; STAGES],
    frame: u64,
    pending: bool,
    size: (i32, i32),
    modal: bool,
}
pub(crate) struct HudProfile {
    file: Option<File>,
    names: &'static [&'static str; STAGES],
    samples: Vec<Sample>,
    next: usize,
    frame: u64,
    active: Option<usize>,
    start: Option<Instant>,
    skipped: u64,
}
impl HudProfile {
    #[cfg(test)]
    pub fn enabled(&self) -> bool {
        self.file.is_some()
    }
    #[cfg(test)]
    pub fn frame_index(&self) -> u64 {
        self.frame
    }
    pub unsafe fn from_env(gl: &glow::Context) -> Self {
        Self::for_env(gl, "AUTOFACT_HUD_PROFILE", &NAMES)
    }
    pub unsafe fn for_env(
        gl: &glow::Context,
        env: &str,
        names: &'static [&'static str; STAGES],
    ) -> Self {
        let mut result = Self {
            file: None,
            names,
            samples: Vec::new(),
            next: 0,
            frame: 0,
            active: None,
            start: None,
            skipped: 0,
        };
        let Some(path) = std::env::var_os(env) else {
            return result;
        };
        let file = (|| -> Result<File, String> {
            let mut file = File::create(path).map_err(|e| e.to_string())?;
            writeln!(
                file,
                "frame,width,height,modal,stage,cpu_call_ms,gl_interval_ms,skipped_frames"
            )
            .map_err(|e| e.to_string())?;
            Ok(file)
        })();
        let Ok(file) = file else {
            eprintln!("{env} disabled: unable to create profile file");
            return result;
        };
        result.file = Some(file);
        let mut allocated = Vec::new();
        for _ in 0..RING {
            let mut pairs = Vec::new();
            for _ in 0..STAGES {
                let mut pair = Vec::new();
                for _ in 0..2 {
                    match gl.create_query() {
                        Ok(q) => {
                            allocated.push(q);
                            pair.push(q);
                        }
                        Err(e) => {
                            for q in allocated {
                                gl.delete_query(q);
                            }
                            result.samples.clear();
                            result.file = None;
                            eprintln!("{env} timestamp queries unavailable: {e}");
                            return result;
                        }
                    }
                }
                pairs.push([pair[0], pair[1]]);
            }
            result.samples.push(Sample {
                queries: pairs.try_into().unwrap(),
                cpu: [0.; STAGES],
                used: [false; STAGES],
                frame: 0,
                pending: false,
                size: (0, 0),
                modal: false,
            });
        }
        result
    }
    pub unsafe fn begin_frame(&mut self, gl: &glow::Context, w: i32, h: i32, modal: bool) {
        self.active = None;
        if self.file.is_none() {
            return;
        }
        self.poll(gl);
        let s = &mut self.samples[self.next];
        if s.pending {
            self.skipped += 1;
        } else {
            s.used.fill(false);
            s.cpu.fill(0.);
            s.frame = self.frame;
            s.size = (w, h);
            s.modal = modal;
            self.active = Some(self.next);
            self.next = (self.next + 1) % RING;
        }
        self.frame += 1;
    }
    pub unsafe fn start(&mut self, gl: &glow::Context, stage: usize) {
        let Some(i) = self.active else { return };
        let s = &mut self.samples[i];
        if !s.used[stage] {
            gl.query_counter(s.queries[stage][0], glow::TIMESTAMP);
        }
        self.start = Some(Instant::now());
    }
    pub unsafe fn end(&mut self, gl: &glow::Context, stage: usize) {
        let Some(i) = self.active else { return };
        let s = &mut self.samples[i];
        s.cpu[stage] += self.start.take().unwrap().elapsed().as_secs_f64() * 1000.;
        gl.query_counter(s.queries[stage][1], glow::TIMESTAMP);
        s.used[stage] = true;
    }
    pub fn finish_frame(&mut self) {
        if let Some(i) = self.active.take() {
            self.samples[i].pending = true;
        }
    }
    pub unsafe fn poll(&mut self, gl: &glow::Context) {
        let Some(file) = self.file.as_mut() else {
            return;
        };
        for s in &mut self.samples {
            if !s.pending {
                continue;
            }
            if (0..STAGES).any(|i| {
                s.used[i]
                    && gl.get_query_parameter_u32(s.queries[i][1], glow::QUERY_RESULT_AVAILABLE)
                        == 0
            }) {
                continue;
            }
            for (i, name) in self.names.iter().enumerate() {
                if !s.used[i] {
                    continue;
                }
                let a = gl.get_query_parameter_u64(s.queries[i][0], glow::QUERY_RESULT);
                let b = gl.get_query_parameter_u64(s.queries[i][1], glow::QUERY_RESULT);
                let _ = writeln!(
                    file,
                    "{},{},{},{},{},{:.6},{:.6},{}",
                    s.frame,
                    s.size.0,
                    s.size.1,
                    u8::from(s.modal),
                    name,
                    s.cpu[i],
                    b.saturating_sub(a) as f64 / 1_000_000.,
                    self.skipped
                );
            }
            s.pending = false;
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn unique_stages_and_bounded_timestamp_ring() {
        let mut names = super::NAMES.to_vec();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), super::STAGES);
        assert_eq!(super::RING * super::STAGES * 2, 128);
    }
}
