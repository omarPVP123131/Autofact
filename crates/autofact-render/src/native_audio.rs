//! Procedural native SFX. Device ownership and opening live off the game thread.
//! Failure means silence, never a startup/gameplay failure. No external assets.
use crate::Session;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, SyncSender},
    Arc,
};
pub(crate) struct NativeAudio {
    tx: SyncSender<u8>,
    enabled: Arc<AtomicBool>,
    last: u16,
    alive: Arc<AtomicBool>,
}
impl NativeAudio {
    pub fn start() -> Self {
        let (tx, rx) = mpsc::sync_channel(16);
        let enabled = Arc::new(AtomicBool::new(true));
        let flag = enabled.clone();
        let alive = Arc::new(AtomicBool::new(true));
        let live = alive.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let device = cpal::default_host()
                    .default_output_device()
                    .ok_or("Sin dispositivo de audio")?;
                let supported = device
                    .default_output_config()
                    .map_err(|_| "Sin configuración de audio")?;
                let format = supported.sample_format();
                let cfg: cpal::StreamConfig = supported.into();
                let stream = match format {
                    cpal::SampleFormat::F32 => output::<f32>(&device, &cfg, rx, flag),
                    cpal::SampleFormat::I16 => output::<i16>(&device, &cfg, rx, flag),
                    cpal::SampleFormat::U16 => output::<u16>(&device, &cfg, rx, flag),
                    _ => return Err("Formato de audio no compatible".into()),
                }?;
                stream.play().map_err(|e| e.to_string())?;
                while live.load(Ordering::Relaxed) {
                    std::thread::park_timeout(std::time::Duration::from_millis(100));
                }
                Ok::<(), String>(())
            })();
            if let Err(e) = result {
                eprintln!("[Autofact] Audio desactivado: {e}")
            }
        });
        Self {
            tx,
            enabled,
            last: 0,
            alive,
        }
    }
    pub fn update(&mut self, s: &Session, audible: bool) {
        self.enabled.store(audible, Ordering::Relaxed);
        if self.last != s.sfx_seq {
            self.last = s.sfx_seq;
            if audible {
                let _ = self.tx.try_send(s.sfx_kind);
            }
        }
    }
}
impl Drop for NativeAudio {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}
#[derive(Clone, Copy, Default)]
struct Tone {
    phase: f32,
    left: f32,
    duration: f32,
    freq: f32,
    volume: f32,
}
impl Tone {
    fn new(kind: u8) -> Self {
        let (freq, duration, volume) = match kind {
            1 => (395., 0.04, 0.08),   // steel belt
            2 => (610., 0.06, 0.09),   // ratchet
            3 => (90., 0.13, 0.13),    // heavy anchor
            4 => (95., 0.14, 0.12),    // demolition
            5 => (860., 0.055, 0.065), // pipette/UI
            6 => (510., 0.065, 0.08),  // rotation
            7 => (120., 0.095, 0.09),  // blocked
            8 => (1046., 0.38, 0.11),  // technology
            9 => (58., 0.42, 0.16),    // fuse trip
            10 => (690., 0.22, 0.12),  // fuse restored
            11 => (920., 0.14, 0.08),  // laser harvest
            12 => (880., 0.17, 0.08),  // craft complete
            _ => (640., 0.08, 0.08),
        };
        Self {
            phase: 0.,
            left: duration,
            duration,
            freq,
            volume,
        }
    }
    fn next(&mut self, rate: f32) -> f32 {
        if self.left <= 0. {
            return 0.;
        }
        let envelope = (self.left / self.duration).clamp(0., 1.)
            * ((self.duration - self.left) * 180.).min(1.);
        let v = (self.phase * std::f32::consts::TAU).sin() * self.volume * envelope;
        self.phase = (self.phase + self.freq / rate).fract();
        self.left -= 1. / rate;
        v
    }
}
fn output<T>(
    device: &cpal::Device,
    cfg: &cpal::StreamConfig,
    rx: mpsc::Receiver<u8>,
    flag: Arc<AtomicBool>,
) -> Result<cpal::Stream, String>
where
    T: cpal::SizedSample + cpal::FromSample<f32>,
{
    let channels = cfg.channels as usize;
    let rate = cfg.sample_rate.0 as f32;
    let mut voices = [Tone::default(); 8];
    let mut cursor = 0;
    device
        .build_output_stream(
            cfg,
            move |data: &mut [T], _| {
                for _ in 0..16 {
                    match rx.try_recv() {
                        Ok(k) => {
                            voices[cursor] = Tone::new(k);
                            cursor = (cursor + 1) % voices.len()
                        }
                        Err(_) => break,
                    }
                }
                let enabled = flag.load(Ordering::Relaxed);
                for frame in data.chunks_mut(channels) {
                    let value = voices
                        .iter_mut()
                        .map(|v| v.next(rate))
                        .sum::<f32>()
                        .clamp(-0.6, 0.6);
                    let value = if enabled { value } else { 0. };
                    for sample in frame {
                        *sample = T::from_sample(value);
                    }
                }
            },
            |e| eprintln!("[Autofact] Audio: {e}"),
            None,
        )
        .map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn synthesized_effects_are_finite_bounded_and_end() {
        for k in 0..12 {
            let mut tone = Tone::new(k);
            let mut peak = 0f32;
            for _ in 0..48000 {
                let v = tone.next(48000.);
                assert!(v.is_finite() && v.abs() <= 0.2);
                peak = peak.max(v.abs());
            }
            assert!(peak > 0.);
            assert_eq!(tone.next(48000.), 0.);
        }
    }
}

#[cfg(test)]
mod delivery_tests {
    use super::*;
    #[test]
    fn muted_and_unfocused_events_are_not_replayed_on_return() {
        let (tx, rx) = mpsc::sync_channel(16);
        let mut audio = NativeAudio {
            tx,
            enabled: Arc::new(AtomicBool::new(true)),
            last: 0,
            alive: Arc::new(AtomicBool::new(true)),
        };
        let mut s = Session::new(crate::World::new(), crate::HudConfig::immersive(), 800, 600);
        s.emit_sfx(3);
        audio.update(&s, false);
        assert!(rx.try_recv().is_err());
        audio.update(&s, true);
        assert!(rx.try_recv().is_err());
        s.emit_sfx(4);
        audio.update(&s, true);
        assert_eq!(rx.try_recv().unwrap(), 4);
        assert!(rx.try_recv().is_err());
    }
}
