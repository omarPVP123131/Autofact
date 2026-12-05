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
            while let Ok(frame) = jobs.recv() {
                let started = Instant::now();
                let unchanged = previous.as_deref() == Some(&*frame.text);
                let world = if unchanged {
                    Ok(None)
                } else {
                    let mut w = World::new();
                    w.load_from_str(&frame.text).map(|_| Some(w))
                };
                let result = world.map(|world| {
                    previous = Some(frame.text.clone());
                    Prepared {
                        frame,
                        world,
                        parse_us: started.elapsed().as_micros(),
                    }
                });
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
