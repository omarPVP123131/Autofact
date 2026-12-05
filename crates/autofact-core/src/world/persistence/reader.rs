//! Transactional decode: construct and validate a separate World, commit only on success.
use super::*;

pub(super) fn decode(data: &str) -> Result<World, String> {
    let mut state = parse(data)?;
    migration::restore_legacy_planet(&mut state.world, state.has_planet_tag);
    state.world.refresh_power();
    fixups::resolve(&mut state.world, state.links, state.truck_lines)?;
    migration::restore_legacy_research(&mut state.world, data);
    Ok(state.world)
}

// Component-only batches contain no deferred links, terrain or power topology.
// Use the same record validators without constructing derived full-world caches.
pub(super) fn decode_components(data: &str) -> Result<World, String> {
    let state = parse(data)?;
    if !state.links.is_empty() || !state.truck_lines.is_empty() {
        return Err("Lote de componentes inválido".into());
    }
    Ok(state.world)
}
fn parse(data: &str) -> Result<LoadState, String> {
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
    Ok(state)
}
