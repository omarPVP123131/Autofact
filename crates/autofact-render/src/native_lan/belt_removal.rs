//! Compatibility entry points; no independent gameplay rules here.
#[cfg(test)]
use crate::BuildMode;
use crate::Session;
#[cfg(test)]
use autofact_core::{BeltAction, BeltRoute};
#[cfg(test)]
use autofact_net::BeltRouteRequest;
use autofact_net::{BeltRemovalRequest, Command};
#[cfg(test)]
pub(crate) fn queue(
    s: &mut Session,
    route: BeltRoute,
    revision: u64,
    expected: [u8; 64],
    mode: BuildMode,
) -> bool {
    super::belt_results::queue(
        s,
        BeltAction::Remove {
            route,
            observed_mode: mode,
            revision,
            expected,
        },
    )
}
pub(super) fn apply(s: &mut Session, r: BeltRemovalRequest) -> bool {
    super::belt_results::execute(s, Command::BeltRemoval(r)).is_ok()
}
#[cfg(test)]
#[path = "belt_removal_tests.rs"]
mod tests;
