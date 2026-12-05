//! Actual TCP bytes (including frame prefixes), not estimates from serialized worlds.
use std::sync::atomic::{AtomicU64, Ordering};
#[derive(Default)]
pub(crate) struct Counters {
    pub tx: AtomicU64,
    pub rx: AtomicU64,
    pub sent: AtomicU64,
    pub received: AtomicU64,
    pub full: AtomicU64,
    pub pending: AtomicU64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub tx: u64,
    pub rx: u64,
    pub sent: u64,
    pub received: u64,
    pub full: u64,
    /// Queued plus currently writing frames; bounded by outgoing channel + one.
    pub pending: u64,
}
impl Counters {
    pub fn snapshot(&self) -> Traffic {
        Traffic {
            tx: self.tx.load(Ordering::Relaxed),
            rx: self.rx.load(Ordering::Relaxed),
            sent: self.sent.load(Ordering::Relaxed),
            received: self.received.load(Ordering::Relaxed),
            full: self.full.load(Ordering::Relaxed),
            pending: self.pending.load(Ordering::Relaxed),
        }
    }
}
