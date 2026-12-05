//! Transactional decode: construct and validate a separate World, commit only on success.
use super::*;

pub(super) fn decode(data: &str) -> Result<World, String> {
    let mut state = LoadState {
        world: World::new(),
        has_planet_tag: false,
        links: Vec::new(),
        truck_lines: Vec::new(),
    };
    for (line_idx, raw_line) in data.lines().enumerate() {
        let line_no = line_idx + 1;
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        records::parse_line(&mut state, &fields, line_no, line)?;
    }
    migration::restore_legacy_planet(&mut state.world, state.has_planet_tag);
    state.world.refresh_power();
    fixups::resolve(&mut state.world, state.links, state.truck_lines)?;
    migration::restore_legacy_research(&mut state.world, data);
    Ok(state.world)
}
