//! Deliver a human-readable rejection before retiring a peer; never stop the host factory.
use super::*;
pub(super) struct Closing {
    started: Instant,
    reason: String,
    queued: bool,
}
impl NativeLan {
    pub(super) fn reject_peer(&mut self, s: &mut Session, reason: String) {
        self.status = reason.clone();
        s.set_status(reason.clone());
        self.ready = false;
        self.guest = None;
        s.remote_engineer = None;
        self.closing = Some(Closing {
            started: Instant::now(),
            reason,
            queued: false,
        });
        self.poll_closing(s);
    }
    pub(super) fn poll_closing(&mut self, _s: &mut Session) {
        let Some(c) = self.closing.as_mut() else {
            return;
        };
        if !c.queued {
            c.queued = self
                .peer
                .as_ref()
                .is_some_and(|p| p.finish(Packet::Error(c.reason.clone())));
        }
        if self.peer.as_ref().is_none_or(|p| !p.alive())
            || c.started.elapsed() > Duration::from_secs(2)
        {
            self.peer = None;
            self.closing = None;
            self.reset_replication();
        }
    }
}
