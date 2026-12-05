//! Bounded, connection-owned canonical decoder. No simulation ticks and no disk I/O.
use autofact_core::World;
use autofact_net::Pose;
use std::{
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Arc,
    },
    time::Instant,
};
#[derive(Clone)]
pub struct Frame {
    pub topology: u64,
    pub tick: u64,
    pub host: Pose,
    pub guest: Pose,
    pub paused: bool,
    pub costs: bool,
    pub text: Arc<str>,
}
pub struct Prepared {
    pub frame: Frame,
    pub world: Option<World>,
    pub edits: Option<autofact_core::world::ReplicaEdits>,
    pub parse_us: u128,
}
pub struct Decoder {
    tx: SyncSender<Frame>,
    rx: Receiver<Result<Prepared, String>>,
}
impl Default for Decoder {
    fn default() -> Self {
        Self::new()
    }
}
impl Decoder {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::sync_channel::<Frame>(1);
        let (done, rx) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut previous: Option<Arc<str>> = None;
            let mut layout = None;
            while let Ok(frame) = jobs.recv() {
                let started = Instant::now();
                let unchanged = previous.as_deref() == Some(&*frame.text);
                let result = (|| {
                    let edits = if !unchanged {
                        match previous.as_deref() {
                            Some(old) => {
                                autofact_core::world::ReplicaEdits::between(old, &frame.text)?
                            }
                            None => None,
                        }
                    } else {
                        None
                    };
                    let edits = edits
                        .map(|e| e.bind(layout.as_ref().ok_or("Falta topología de réplica")?))
                        .transpose()?;
                    let world = if unchanged || edits.is_some() {
                        None
                    } else {
                        let mut w = World::new();
                        w.load_from_str(&frame.text)?;
                        layout = Some(autofact_core::world::ReplicaLayout::new(&w));
                        Some(w)
                    };
                    previous = Some(frame.text.clone());
                    Ok::<_, String>(Prepared {
                        frame,
                        world,
                        edits,
                        parse_us: started.elapsed().as_micros(),
                    })
                })();
                let failed = result.is_err();
                if done.send(result).is_err() || failed {
                    break;
                }
            }
        });
        Self { tx, rx }
    }
    /// Queue saturation skips presentation work, not the verified raw delta baseline.
    pub fn submit(&self, frame: Frame) -> bool {
        self.tx.try_send(frame).is_ok()
    }
    pub fn poll(&self) -> Option<Result<Prepared, String>> {
        self.rx.try_recv().ok()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(tick: u64, text: &str) -> Frame {
        Frame {
            topology: 1,
            tick,
            host: Pose::default(),
            guest: Pose::default(),
            paused: false,
            costs: false,
            text: text.into(),
        }
    }
    fn wait(d: &Decoder) -> Result<Prepared, String> {
        let t = Instant::now();
        loop {
            if let Some(p) = d.poll() {
                return p;
            }
            assert!(t.elapsed().as_secs() < 5);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    #[test]
    fn ordered_atomic_decode_and_identical_world_reuses_replica() {
        let d = Decoder::new();
        let s = World::new().save_to_string();
        assert!(d.submit(frame(1, &s)));
        let p = wait(&d).unwrap();
        assert!(p.world.is_some());
        assert!(d.submit(frame(2, &s)));
        let p = wait(&d).unwrap();
        assert_eq!(p.frame.tick, 2);
        assert!(p.world.is_none());
        assert!(d.submit(frame(3, "BELT 0 0 Z none 0\n")));
        assert!(wait(&d).is_err());
    }
    #[test]
    fn retiring_attempt_cannot_deliver_to_new_connection() {
        let old = Decoder::new();
        assert!(old.submit(frame(99, &World::demo().save_to_string())));
        drop(old);
        let fresh = Decoder::new();
        assert!(fresh.submit(frame(1, &World::new().save_to_string())));
        assert_eq!(wait(&fresh).unwrap().frame.tick, 1);
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn queues_are_bounded_even_when_renderer_stops_polling() {
        let d = Decoder::new();
        let text = World::new().save_to_string();
        let accepted = (1..1000)
            .filter(|tick| {
                d.submit(Frame {
                    topology: 1,
                    tick: *tick,
                    host: Pose::default(),
                    guest: Pose::default(),
                    paused: false,
                    costs: false,
                    text: text.clone().into(),
                })
            })
            .count();
        assert!(
            accepted > 0 && accepted <= 3,
            "one request, one in-flight, one result; got {accepted}"
        );
    }
}

#[cfg(test)]
mod incremental_tests {
    use super::*;
    fn frame(tick: u64, progress: f32) -> Frame {
        Frame {topology:1,tick,host:Pose::default(),guest:Pose::default(),paused:false,costs:false,
            text:format!("# Autofact save v11\nPLANET 0000000000000001 0\nBELT 10 10 E plate {progress:.4}\n").into()}
    }
    fn wait(d: &Decoder) -> Prepared {
        let started = Instant::now();
        loop {
            if let Some(v) = d.poll() {
                return v.unwrap();
            }
            assert!(started.elapsed().as_secs() < 10);
            std::thread::yield_now();
        }
    }
    #[test]
    fn skipped_jobs_diff_against_last_delivered_decode_not_last_submitted_frame() {
        let d = Decoder::new();
        assert!(d.submit(frame(1, 0.)));
        let mut w = wait(&d).world.unwrap();
        let id = w.entity_at(10, 10).unwrap();
        let mut accepted = 0;
        for n in 2..1000 {
            if d.submit(frame(n, n as f32 / 1000.)) {
                accepted += 1;
            }
        }
        assert!(accepted > 0 && accepted <= 3);
        for _ in 0..accepted {
            let p = wait(&d);
            assert!(p.world.is_none());
            assert_eq!(p.edits.as_ref().unwrap().len(), 1);
            p.edits.unwrap().apply(&mut w).unwrap();
            let mut canonical = World::new();
            canonical.load_from_str(&p.frame.text).unwrap();
            assert_eq!(w.save_to_string(), canonical.save_to_string());
            assert_eq!(w.entity_at(10, 10), Some(id));
        }
        assert!(d.submit(frame(2000, 0.4)));
        let p = wait(&d);
        p.edits.unwrap().apply(&mut w).unwrap();
        assert_eq!(w.belts.get(id).unwrap().progress, 0.4);
    }
}
