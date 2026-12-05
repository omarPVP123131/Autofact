//! Save records: logistics.
use super::*;

pub(super) fn parse_logistics(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    let links = &mut state.links;
    let truck_lines = &mut state.truck_lines;
    match fields {
        ["DEPOT", x, y, dir, role, filter, tx, ty, counts @ ..] => {
            let x = parse_i32(x, line_no, "x")?;
            let y = parse_i32(y, line_no, "y")?;
            let id = next
                .try_spawn_depot(x, y, parse_dir(dir, line_no)?)
                .map_err(|e| format!("{:?}", e))?;
            let d = next.depots.get_mut(id).unwrap();
            d.role = DepotRole::from_code(role).ok_or("modo estación inválido")?;
            d.filter = parse_opt_item(filter, line_no)?;
            for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                d.storage.counts[i] = c.parse().map_err(|_| "carga inválida")?;
            }
            links.push((
                id,
                parse_i32(tx, line_no, "tx")?,
                parse_i32(ty, line_no, "ty")?,
            ));
        }
        ["TRUCK", rest @ ..] => {
            truck_lines.push((
                line_no,
                rest.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
            ));
        }
        ["BELT", x, y, dir, item, prog] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let it = parse_opt_item(item, line_no)?;
            let pr = parse_f32(prog, line_no, "progress")?;
            let id = next.spawn_belt(ix, iy, d);
            next.belts.insert(
                id,
                Belt {
                    dir: d,
                    item: it,
                    progress: pr,
                },
            );
        }
        ["UNDERGROUND", x, y, dir, mode_str, item, prog] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let is_exit = match *mode_str {
                "exit" | "out" | "1" => true,
                "in" | "entry" | "0" => false,
                _ => {
                    return Err(format!(
                        "línea {}: modo UNDERGROUND inválido '{}'",
                        line_no, mode_str
                    ))
                }
            };
            let it = parse_opt_item(item, line_no)?;
            let pr = parse_f32(prog, line_no, "progress")?;
            let id = next.spawn_underground(ix, iy, d, is_exit);
            next.undergrounds.insert(
                id,
                UndergroundBelt {
                    dir: d,
                    is_exit,
                    item: it,
                    progress: pr,
                },
            );
        }
        ["INSERTER", x, y, dir, held_str, swing_str, speed_str, filter_str] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let held = parse_opt_item(held_str, line_no)?;
            let swing = parse_f32(swing_str, line_no, "swing")?.clamp(0.0, 1.0);
            let speed = parse_f32(speed_str, line_no, "speed")?.max(0.1);
            let filter = parse_opt_item(filter_str, line_no)?;
            let id = next.spawn_inserter(ix, iy, d, filter);
            next.inserters.insert(
                id,
                Inserter {
                    dir: d,
                    held,
                    swing,
                    speed,
                    filter,
                },
            );
        }
        ["SPLITTER", x, y, dir, buf, rr] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let buffer = parse_opt_item(buf, line_no)?;
            let rr_idx: u8 = rr
                .parse()
                .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
            let id = next.spawn_splitter(ix, iy, d);
            next.splitters.insert(
                id,
                Splitter {
                    dir: d,
                    buffer,
                    rr_index: rr_idx % 3,
                    filter_left: None,
                },
            );
        }
        ["SPLITTER", x, y, dir, buf, rr, flt] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let buffer = parse_opt_item(buf, line_no)?;
            let rr_idx: u8 = rr
                .parse()
                .map_err(|e| format!("línea {}: rr_index inválido ({})", line_no, e))?;
            let filter_left = parse_opt_item(flt, line_no)?;
            let id = next.spawn_splitter(ix, iy, d);
            next.splitters.insert(
                id,
                Splitter {
                    dir: d,
                    buffer,
                    rr_index: rr_idx % 3,
                    filter_left,
                },
            );
        }
        ["SILO", x, y, count] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let c: u32 = count
                .parse()
                .map_err(|e| format!("línea {}: count inválido ({})", line_no, e))?;
            let id = next.spawn_silo(ix, iy);
            next.silos.insert(
                id,
                Silo {
                    ore_count: c,
                    plate_count: 0,
                    extra: ItemBag::new(),
                },
            );
        }
        ["SILO", x, y, ore_c, plate_c] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let oc: u32 = ore_c
                .parse()
                .map_err(|e| format!("línea {}: ore_count inválido ({})", line_no, e))?;
            let pc: u32 = plate_c
                .parse()
                .map_err(|e| format!("línea {}: plate_count inválido ({})", line_no, e))?;
            let id = next.spawn_silo(ix, iy);
            next.silos.insert(
                id,
                Silo {
                    ore_count: oc,
                    plate_count: pc,
                    extra: ItemBag::new(),
                },
            );
        }
        ["SILO2", x, y, counts @ ..] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let id = next.spawn_silo(ix, iy);
            let mut silo = Silo::default();
            for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                let v: u32 = tok
                    .parse()
                    .map_err(|e| format!("línea {}: cuenta SILO2 inválida ({})", line_no, e))?;
                if let Some(it) = ItemType::from_index(idx) {
                    silo.add_item(it, v);
                }
            }
            next.silos.insert(id, silo);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
