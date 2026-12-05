//! One bounded intent, one authority transaction; no speculative client placement.
use crate::{BuildMode, Dir, Session};
use autofact_core::BeltRoute;
use autofact_net::{BeltRouteRequest, Command};
pub(crate) fn queue(s: &mut Session, route: BeltRoute, mode: BuildMode) -> bool {
    if s.remote_engineer.is_none() || s.lan_commands.len() >= 8 {
        s.set_status("LAN: espera sincronización o espacio en la cola");
        return false;
    }
    let request = BeltRouteRequest {
        start: route.start,
        end: route.end,
        dir: route.last as u8,
        vertical_first: route.vertical_first,
        costs: mode == BuildMode::Cost,
    };
    if !request.valid() || s.build_mode != mode {
        s.set_status("Tramo LAN inválido o modo de construcción cambiado; vuelve a revisar");
        return false;
    }
    s.lan_commands.push(Command::BeltRoute(request));
    s.set_status("Tramo enviado al anfitrión; todavía no se ha colocado");
    true
}
pub(super) fn apply(s: &mut Session, request: BeltRouteRequest) -> bool {
    if !request.valid() || request.costs != (s.build_mode == BuildMode::Cost) {
        return false;
    }
    let route = BeltRoute {
        start: request.start,
        end: request.end,
        last: [Dir::North, Dir::East, Dir::South, Dir::West][request.dir as usize],
        vertical_first: request.vertical_first,
    };
    s.world.build_belt_route(route, s.build_mode).is_ok()
}
#[cfg(test)]
#[path = "belt_routes_tests.rs"]
mod tests;
