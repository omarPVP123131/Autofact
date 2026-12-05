//! Empty-belt removal: bounded read-only preflight followed by one commit.
use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
static REVISION: AtomicU64 = AtomicU64::new(1);
pub(super) fn next_topology_revision() -> u64 {
    REVISION
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
        .expect("topology revision exhausted")
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltRemovalError {
    TooLong,
    Changed,
    NotBelt { cell: (i32, i32) },
    Loaded { cell: (i32, i32) },
    RefundOverflow,
}
impl World {
    /// Process-local, nonpersistent, opaque identity epoch. Any spawn/despawn invalidates it.
    pub fn topology_revision(&self) -> u64 {
        self.topology_revision
    }
    /// 1..8 = empty belt direction + enabled flag. Zero means not an eligible empty belt.
    pub fn empty_belt_state(&self, x: i32, y: i32) -> u8 {
        let Some(id) = self.belt_at(x, y) else {
            return 0;
        };
        let Some(b) = self.belts.get(id) else {
            return 0;
        };
        if b.item.is_some() {
            return 0;
        }
        1 + b.dir as u8 + 4 * u8::from(self.disabled_entities.contains(&id))
    }
    pub fn validate_belt_removal(
        &self,
        route: BeltRoute,
        revision: u64,
        expected: &[u8],
        mode: BuildMode,
    ) -> Result<Vec<EntityId>, BeltRemovalError> {
        let cells = route.cells().map_err(|_| BeltRemovalError::TooLong)?;
        if revision != self.topology_revision || expected.len() != cells.len() {
            return Err(BeltRemovalError::Changed);
        }
        let mut ids = Vec::with_capacity(cells.len());
        for ((x, y, _), &state) in cells.into_iter().zip(expected) {
            let cell = (x, y);
            let id = self
                .belt_at(x, y)
                .ok_or(BeltRemovalError::NotBelt { cell })?;
            if self.belts.get(id).unwrap().item.is_some() {
                return Err(BeltRemovalError::Loaded { cell });
            }
            if state == 0 || self.empty_belt_state(x, y) != state {
                return Err(BeltRemovalError::Changed);
            }
            ids.push(id);
        }
        // Same destination as refund_item, but refuse overflow rather than lose material.
        if mode == BuildMode::Cost {
            for c in BuildKind::Belt.build_costs() {
                let mut balance = self.backpack.get(c.item);
                if self.logistic_network_unlocked {
                    if let Some(s) = self.anchors.values().find_map(|&id| self.silos.get(id)) {
                        balance = s.count_of(c.item);
                    }
                }
                if balance.checked_add(c.amount * ids.len() as u32).is_none() {
                    return Err(BeltRemovalError::RefundOverflow);
                }
            }
        }
        Ok(ids)
    }
    /// No ticks/callbacks between validation and despawn/refund. Not crash recovery or undo.
    pub fn remove_belt_route(
        &mut self,
        route: BeltRoute,
        revision: u64,
        expected: &[u8],
        mode: BuildMode,
    ) -> Result<usize, BeltRemovalError> {
        let ids = self.validate_belt_removal(route, revision, expected, mode)?;
        for &id in &ids {
            assert!(self.despawn(id));
        }
        if mode == BuildMode::Cost {
            for c in BuildKind::Belt.build_costs() {
                self.refund_item(c.item, c.amount * ids.len() as u32);
            }
        }
        self.refresh_power();
        Ok(ids.len())
    }
}
#[cfg(test)]
#[path = "belt_removal_tests.rs"]
mod tests;
