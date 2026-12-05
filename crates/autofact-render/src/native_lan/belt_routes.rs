//! Compatibility entry points; rules/results are owned by the application contract.
#[cfg(test)]
use crate::BuildMode;
use crate::Session;
#[cfg(test)]
use autofact_core::{BeltAction, BeltRoute};
use autofact_net::{BeltRouteRequest, Command};
#[cfg(test)]
pub(crate) fn queue(s: &mut Session, route: BeltRoute, mode: BuildMode) -> bool {
    super::belt_results::queue(
        s,
        BeltAction::Build {
            route,
            observed_mode: mode,
        },
    )
}
pub(super) fn apply(s: &mut Session, r: BeltRouteRequest) -> bool {
    super::belt_results::execute(s, Command::BeltRoute(r)).is_ok()
}
#[cfg(test)]
#[path = "belt_routes_tests.rs"]
mod tests;
