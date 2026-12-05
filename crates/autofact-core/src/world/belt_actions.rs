//! Application contract for bounded belt actions. No transport, UI, clocks or persistence.
use super::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltActionKind {
    Build,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltAction {
    Build {
        route: BeltRoute,
        observed_mode: BuildMode,
    },
    Remove {
        route: BeltRoute,
        observed_mode: BuildMode,
        revision: u64,
        expected: [u8; 64],
    },
}
impl BeltAction {
    pub fn kind(self) -> BeltActionKind {
        match self {
            Self::Build { .. } => BeltActionKind::Build,
            Self::Remove { .. } => BeltActionKind::Remove,
        }
    }
    pub fn route(self) -> BeltRoute {
        match self {
            Self::Build { route, .. } | Self::Remove { route, .. } => route,
        }
    }
    pub fn mode(self) -> BuildMode {
        match self {
            Self::Build { observed_mode, .. } | Self::Remove { observed_mode, .. } => observed_mode,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltApplied {
    pub count: u8,
    /// Charged for Build, refunded for Remove. Not inventory deltas (flora loot is separate).
    pub materials: [u32; ItemType::COUNT],
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltActionError {
    Invalid,
    ModeChanged,
    TooLong,
    Occupied {
        cell: (i32, i32),
    },
    Pod {
        cell: (i32, i32),
    },
    Terrain {
        cell: (i32, i32),
    },
    Materials {
        item: ItemType,
        needed: u32,
        available: u32,
    },
    Changed,
    NotBelt {
        cell: (i32, i32),
    },
    Loaded {
        cell: (i32, i32),
    },
    RefundOverflow,
}
pub type BeltActionResult = Result<BeltApplied, BeltActionError>;
impl From<BeltRouteError> for BeltActionError {
    fn from(e: BeltRouteError) -> Self {
        match e {
            BeltRouteError::TooLong => Self::TooLong,
            BeltRouteError::Materials {
                item,
                needed,
                available,
            } => Self::Materials {
                item,
                needed,
                available,
            },
            BeltRouteError::Blocked { cell, reason } => match reason {
                PlaceError::Occupied(_) => Self::Occupied { cell },
                PlaceError::ReservedByPod => Self::Pod { cell },
                _ => Self::Terrain { cell },
            },
        }
    }
}
impl From<BeltRemovalError> for BeltActionError {
    fn from(e: BeltRemovalError) -> Self {
        match e {
            BeltRemovalError::TooLong => Self::TooLong,
            BeltRemovalError::Changed => Self::Changed,
            BeltRemovalError::NotBelt { cell } => Self::NotBelt { cell },
            BeltRemovalError::Loaded { cell } => Self::Loaded { cell },
            BeltRemovalError::RefundOverflow => Self::RefundOverflow,
        }
    }
}
impl World {
    /// Same entry point for local and authoritative adapters. Uses only canonical transactions.
    pub fn execute_belt_action(
        &mut self,
        action: BeltAction,
        authority_mode: BuildMode,
    ) -> BeltActionResult {
        if action.mode() != authority_mode {
            return Err(BeltActionError::ModeChanged);
        }
        let route = action.route();
        let count = match action {
            BeltAction::Build { .. } => self
                .build_belt_route(route, authority_mode)
                .map(|v| v.len())
                .map_err(BeltActionError::from)?,
            BeltAction::Remove {
                revision, expected, ..
            } => {
                let len = route.cells().map_err(BeltActionError::from)?.len();
                self.remove_belt_route(route, revision, &expected[..len], authority_mode)
                    .map_err(BeltActionError::from)?
            }
        };
        let mut materials = [0; ItemType::COUNT];
        if authority_mode == BuildMode::Cost {
            for c in BuildKind::Belt.build_costs() {
                materials[c.item.index()] += c.amount * count as u32;
            }
        }
        Ok(BeltApplied {
            count: count as u8,
            materials,
        })
    }
}
#[cfg(test)]
#[path = "belt_actions_tests.rs"]
mod tests;
