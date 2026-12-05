//! Anti-corruption adapter: wire DTOs <-> application actions/results. No placement rules.
use crate::{BuildMode, Dir, Session};
use autofact_core::{
    BeltAction, BeltActionError as E, BeltActionKind as K, BeltActionResult, BeltApplied, BeltRoute,
};
use autofact_net::{
    BeltFailure as F, BeltOutcome, BeltRemovalRequest, BeltResult, BeltResultKind as W,
    BeltRouteRequest, Command,
};
pub(super) fn kind(c: Command) -> Option<K> {
    match c {
        Command::BeltRoute(_) => Some(K::Build),
        Command::BeltRemoval(_) => Some(K::Remove),
        _ => None,
    }
}
pub(super) fn action(c: Command) -> Result<BeltAction, E> {
    let route = |r: BeltRouteRequest| BeltRoute {
        start: r.start,
        end: r.end,
        last: [Dir::North, Dir::East, Dir::South, Dir::West][r.dir as usize],
        vertical_first: r.vertical_first,
    };
    let mode = |costs| {
        if costs {
            BuildMode::Cost
        } else {
            BuildMode::Sandbox
        }
    };
    match c {
        Command::BeltRoute(r) if r.valid() => Ok(BeltAction::Build {
            route: route(r),
            observed_mode: mode(r.costs),
        }),
        Command::BeltRemoval(r) if r.valid() => Ok(BeltAction::Remove {
            route: route(r.route),
            observed_mode: mode(r.route.costs),
            revision: r.revision,
            expected: r.expected,
        }),
        _ => Err(E::Invalid),
    }
}
pub(super) fn command(a: BeltAction) -> Command {
    let r = a.route();
    let route = BeltRouteRequest {
        start: r.start,
        end: r.end,
        dir: if a.kind() == K::Remove {
            0
        } else {
            r.last as u8
        },
        vertical_first: r.vertical_first,
        costs: a.mode() == BuildMode::Cost,
    };
    match a {
        BeltAction::Build { .. } => Command::BeltRoute(route),
        BeltAction::Remove {
            revision, expected, ..
        } => Command::BeltRemoval(BeltRemovalRequest {
            route,
            revision,
            expected,
        }),
    }
}
pub(crate) fn queue(s: &mut Session, a: BeltAction) -> bool {
    let c = command(a);
    let valid = action(c).is_ok()
        && a.mode() == s.build_mode
        && match a {
            BeltAction::Remove { revision, .. } => revision == s.lan_topology,
            _ => true,
        };
    if !s.lan_client || s.remote_engineer.is_none() || s.lan_commands.len() >= 8 || !valid {
        s.set_status("Tramo no enviado: espera sincronización/cola o vuelve a revisar el modo y la selección");
        return false;
    }
    s.lan_commands.push(c);
    s.set_status("Tramo en cola; todavía no está confirmado");
    true
}
pub(super) fn execute(s: &mut Session, c: Command) -> BeltActionResult {
    let a = action(c)?;
    s.world.execute_belt_action(a, s.build_mode)
}
pub(super) fn to_wire(kind: K, result: BeltActionResult) -> BeltResult {
    let kind = match kind {
        K::Build => W::Build,
        K::Remove => W::Remove,
    };
    let outcome = match result {
        Ok(BeltApplied { count, materials }) => BeltOutcome::Applied { count, materials },
        Err(e) => BeltOutcome::Rejected(match e {
            E::Invalid => F::Invalid,
            E::ModeChanged => F::ModeChanged,
            E::TooLong => F::TooLong,
            E::Occupied { cell } => F::Occupied { cell },
            E::Pod { cell } => F::Pod { cell },
            E::Terrain { cell } => F::Terrain { cell },
            E::Materials {
                item,
                needed,
                available,
            } => F::Materials {
                item: item.index() as u8,
                needed,
                available,
            },
            E::Changed => F::Changed,
            E::NotBelt { cell } => F::NotBelt { cell },
            E::Loaded { cell } => F::Loaded { cell },
            E::RefundOverflow => F::RefundOverflow,
        }),
    };
    BeltResult { kind, outcome }
}
pub(super) fn from_wire(r: BeltResult) -> (K, BeltActionResult) {
    let kind = match r.kind {
        W::Build => K::Build,
        W::Remove => K::Remove,
    };
    let result = match r.outcome {
        BeltOutcome::Applied { count, materials } => Ok(BeltApplied { count, materials }),
        BeltOutcome::Rejected(e) => Err(match e {
            F::Invalid => E::Invalid,
            F::ModeChanged => E::ModeChanged,
            F::TooLong => E::TooLong,
            F::Occupied { cell } => E::Occupied { cell },
            F::Pod { cell } => E::Pod { cell },
            F::Terrain { cell } => E::Terrain { cell },
            F::Materials {
                item,
                needed,
                available,
            } => {
                let Some(item) = autofact_core::ItemType::from_index(item as usize) else {
                    return (kind, Err(E::Invalid));
                };
                E::Materials {
                    item,
                    needed,
                    available,
                }
            }
            F::Changed => E::Changed,
            F::NotBelt { cell } => E::NotBelt { cell },
            F::Loaded { cell } => E::Loaded { cell },
            F::RefundOverflow => E::RefundOverflow,
        }),
    };
    (kind, result)
}
pub(super) fn not_sent(s: &mut Session, c: Command) {
    if let Some(kind) = kind(c) {
        let ticket = s.belt_feedback.start(kind);
        s.belt_feedback
            .finish(ticket, crate::action_feedback::State::NotSent);
    }
}
#[derive(Clone, Copy)]
pub(super) struct Pending {
    pub ticket: u64,
    pub action: BeltAction,
}
#[cfg(test)]
#[path = "belt_results_tests.rs"]
mod tests;
