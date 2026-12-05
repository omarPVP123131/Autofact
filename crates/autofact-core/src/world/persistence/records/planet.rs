//! Save records: planet.
use super::*;

pub(super) fn parse_planet(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    match fields {
        ["PLANET", seed_hex, proc_flag] => {
            state.has_planet_tag = true;
            next.planet_seed = u64::from_str_radix(seed_hex, 16)
                .map_err(|e| format!("línea {}: semilla PLANET inválida ({})", line_no, e))?;
            next.procedural_planet = match *proc_flag {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => {
                    return Err(format!(
                        "línea {}: valor procedural PLANET inválido '{}'",
                        line_no, proc_flag
                    ))
                }
            };
        }
        ["GENERATED", cx_s, cy_s] => {
            let cx = parse_i32(cx_s, line_no, "cx")?;
            let cy = parse_i32(cy_s, line_no, "cy")?;
            let coord = ChunkCoord::new(cx, cy);
            next.generated_chunks.insert(coord);
            let (gen_chunk, _veins) = generate_chunk(next.planet_seed, coord);
            if let Some(existing) = next.chunks.get_mut(&coord) {
                existing.biome = gen_chunk.biome;
                existing.props = gen_chunk.props;
            } else {
                next.chunks.insert(coord, gen_chunk);
            }
        }
        ["CLEARED_PROPS", cx_s, cy_s, pairs @ ..] => {
            let cx = parse_i32(cx_s, line_no, "cx")?;
            let cy = parse_i32(cy_s, line_no, "cy")?;
            let coord = ChunkCoord::new(cx, cy);
            let seed = next.planet_seed;
            let proc_on = next.procedural_planet;
            let ch = next.chunks.entry(coord).or_insert_with(|| {
                if proc_on {
                    generate_chunk(seed, coord).0
                } else {
                    ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                }
            });
            for tok in pairs {
                if let Some((lx_s, ly_s)) = tok.split_once(',') {
                    if let (Ok(lx), Ok(ly)) = (lx_s.parse::<u8>(), ly_s.parse::<u8>()) {
                        ch.cleared_props.insert((lx, ly));
                    }
                }
            }
        }
        ["EXPLORED", cx_s, cy_s] => {
            let cx = parse_i32(cx_s, line_no, "cx")?;
            let cy = parse_i32(cy_s, line_no, "cy")?;
            next.explored_chunks.insert(ChunkCoord::new(cx, cy));
        }
        ["SLAB_CHUNK", cx_s, cy_s, words @ ..] if words.len() == 16 => {
            let cx = parse_i32(cx_s, line_no, "cx")?;
            let cy = parse_i32(cy_s, line_no, "cy")?;
            let coord = ChunkCoord::new(cx, cy);
            let mut parsed_words = [0u64; 16];
            for (wi, tok) in words.iter().enumerate() {
                parsed_words[wi] = u64::from_str_radix(tok, 16).map_err(|e| {
                    format!("línea {}: palabra SLAB_CHUNK inválida ({})", line_no, e)
                })?;
            }
            let seed = next.planet_seed;
            let proc_on = next.procedural_planet;
            let ch = next.chunks.entry(coord).or_insert_with(|| {
                if proc_on {
                    generate_chunk(seed, coord).0
                } else {
                    ChunkData::new_empty(coord, biome_at_chunk(seed, coord))
                }
            });
            ch.slabs = parsed_words;
        }
        ["VEIN_STOCK", x, y, n] => {
            let x = parse_i32(x, line_no, "x")?;
            let y = parse_i32(y, line_no, "y")?;
            let n: u32 = n.parse().map_err(|_| "reserva de mineral inválida")?;
            next.vein_stock.insert((x, y), n);
            if n == 0 {
                next.resources.remove(&(x, y));
            }
        }
        ["VEIN", x, y, kind] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let it = parse_item(kind, line_no)?;
            next.set_resource(ix, iy, it);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
