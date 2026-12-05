//! Bounded application journal. No network DTOs, sockets, frame clocks or UI strings.
use autofact_core::{BeltActionKind, BeltActionResult};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicU64, Ordering},
};
static SCOPE: AtomicU64 = AtomicU64::new(1);
pub(crate) const CAPACITY: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
    Pending,
    Finished(BeltActionResult),
    Unknown,
    NotSent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Entry {
    scope: u64,
    pub id: u64,
    pub kind: BeltActionKind,
    pub state: State,
}
#[derive(Clone)]
pub(crate) struct Journal {
    scope: u64,
    next: u64,
    attention: Option<u64>,
    entries: VecDeque<Entry>,
}
impl Default for Journal {
    fn default() -> Self {
        Self {
            scope: SCOPE
                .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
                .expect("journal scope exhausted"),
            next: 0,
            attention: None,
            entries: VecDeque::new(),
        }
    }
}
impl Journal {
    pub fn recent(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter()
    }
    pub fn visible(&self) -> Option<Entry> {
        self.attention
            .and_then(|id| self.entries.iter().find(|e| e.id == id).copied())
            .or_else(|| self.latest())
    }
    pub fn latest(&self) -> Option<Entry> {
        self.entries.back().copied()
    }
    pub fn start(&mut self, kind: BeltActionKind) -> u64 {
        self.attention = None;
        self.next = self.next.checked_add(1).expect("action ticket exhausted");
        if self.entries.len() == CAPACITY {
            let i = self
                .entries
                .iter()
                .position(|e| e.state != State::Pending)
                .unwrap_or(0);
            self.entries.remove(i);
        }
        self.entries.push_back(Entry {
            scope: self.scope,
            id: self.next,
            kind,
            state: State::Pending,
        });
        self.next
    }
    pub fn finish(&mut self, id: u64, state: State) -> bool {
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else {
            return false;
        };
        if e.state != State::Pending || state == State::Pending {
            return false;
        }
        e.state = state;
        true
    }
    pub fn disconnect(&mut self) {
        for e in &mut self.entries {
            if e.state == State::Pending {
                e.state = State::Unknown;
                self.attention = Some(e.id);
            }
        }
    }
    #[cfg(test)]
    pub fn get(&self, id: u64) -> Option<Entry> {
        self.entries.iter().find(|e| e.id == id).copied()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_duplicate_and_disconnect_never_overwrite_newer_action() {
        let mut j = Journal::default();
        let a = j.start(BeltActionKind::Build);
        let b = j.start(BeltActionKind::Remove);
        assert!(j.finish(
            a,
            State::Finished(Err(autofact_core::BeltActionError::Changed))
        ));
        assert_eq!(j.latest().unwrap().id, b);
        assert!(!j.finish(a, State::Unknown));
        j.disconnect();
        assert_eq!(j.latest().unwrap().state, State::Unknown);
        assert!(!j.finish(
            b,
            State::Finished(Err(autofact_core::BeltActionError::Changed))
        ));
    }
    #[test]
    fn journal_is_bounded_and_tickets_survive_clone_not_sequence_reset() {
        let mut j = Journal::default();
        for _ in 0..100 {
            j.start(BeltActionKind::Build);
        }
        assert_eq!(j.entries.len(), CAPACITY);
        assert!(j.get(1).is_none());
        let mut next = j.clone();
        assert_eq!(next.start(BeltActionKind::Remove), 101);
    }
}
