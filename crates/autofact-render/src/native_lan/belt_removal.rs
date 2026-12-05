//! Host stamp is carried with the installed replica, never a client-local EntityId.
use crate::{BuildMode, Session};
use autofact_core::BeltRoute;
use autofact_net::{BeltRemovalRequest, BeltRouteRequest, Command};
pub(crate) fn queue(
    s: &mut Session,
    route: BeltRoute,
    revision: u64,
    expected: [u8; 64],
    mode: BuildMode,
) -> bool {
    let r = BeltRemovalRequest {
        route: BeltRouteRequest {
            start: route.start,
            end: route.end,
            dir: 0,
            vertical_first: route.vertical_first,
            costs: mode == BuildMode::Cost,
        },
        revision,
        expected,
    };
    if !s.lan_client
        || s.remote_engineer.is_none()
        || s.lan_commands.len() >= 8
        || !r.valid()
        || s.build_mode != mode
        || s.lan_topology != revision
    {
        s.set_status("Retirada no enviada: réplica cambió, cola llena o tramo inválido; revisa");
        return false;
    }
    s.lan_commands.push(Command::BeltRemoval(r));
    true
}
pub(super) fn apply(s: &mut Session, r: BeltRemovalRequest) -> bool {
    if !r.valid() || r.route.costs != (s.build_mode == BuildMode::Cost) {
        return false;
    }
    let route = BeltRoute {
        start: r.route.start,
        end: r.route.end,
        last: crate::Dir::North,
        vertical_first: r.route.vertical_first,
    };
    s.world
        .remove_belt_route(route, r.revision, &r.expected[..r.len()], s.build_mode)
        .is_ok()
}
#[cfg(test)]
#[path = "belt_removal_tests.rs"]
mod tests;
