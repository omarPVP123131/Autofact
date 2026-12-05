//! Existing legacy-save defaults only. This refactor introduces no new schema.
use super::*;

pub(super) fn restore_legacy_planet(next: &mut World, has_planet_tag: bool) {
    if !has_planet_tag && next.require_veins {
        next.procedural_planet = true;
        next.pave_landing_zone();
        next.ensure_chunks_around(14, 10, 2);
        next.explore_chunks_around(14, 10, 1);
    }
}

pub(super) fn restore_legacy_research(next: &mut World, data: &str) {
    if !data.lines().any(|l| l.trim() == "# Autofact save v11") {
        next.research.active_tech = None;
        next.pod_lab.timer = 0.0;
    }
}
