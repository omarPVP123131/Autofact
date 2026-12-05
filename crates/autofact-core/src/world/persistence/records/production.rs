//! Save records: production.
use super::*;

pub(super) fn parse_production(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    match fields {
        ["MINER", x, y, rest @ ..] if rest.len() >= 2 => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let (dir, interval_str, out_str, timer_opt) = if let Ok(d) = parse_dir(rest[0], line_no)
            {
                if rest.len() < 3 {
                    return Err(format!("línea {}: MINER v2 incompleto", line_no));
                }
                (d, rest[1], rest[2], rest.get(3).copied())
            } else {
                (Dir::East, rest[0], rest[1], rest.get(2).copied())
            };
            let iv = parse_f32(interval_str, line_no, "interval")?;
            let ot = parse_item(out_str, line_no)?;
            let timer = match timer_opt {
                Some(t) => parse_f32(t, line_no, "timer")?,
                None => 0.0,
            };
            let id = next.spawn_miner_dir(ix, iy, dir, iv, ot);
            if let Some(m) = next.miners.get_mut(id) {
                m.timer = timer;
            }
        }
        ["SMELTER", x, y, dir, craft, timer, in_ore, out_pl, toggle] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let ct = parse_f32(craft, line_no, "craft_time")?;
            let tm = parse_f32(timer, line_no, "timer")?;
            let io: u8 = in_ore
                .parse()
                .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
            let op: u8 = out_pl
                .parse()
                .map_err(|e| format!("línea {}: output_plates inválido ({})", line_no, e))?;
            let tg: u8 = toggle
                .parse()
                .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
            let id = next.spawn_smelter(ix, iy, d, ct);
            next.smelters.insert(
                id,
                Smelter {
                    dir: d,
                    mode: SmelterMode::Auto,
                    active_ore: if io > 0 || op > 0 {
                        Some(ItemType::Ore)
                    } else {
                        None
                    },
                    timer: tm,
                    craft_time: ct,
                    input_ore: io,
                    output_plates: op,
                    out_toggle: tg & 1,
                },
            );
        }
        ["SMELTER2", x, y, dir, mode_s, act_s, craft, timer, in_ore, out_pl, toggle] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let mode = SmelterMode::from_code(mode_s)
                .ok_or_else(|| format!("línea {}: SmelterMode inválido '{}'", line_no, mode_s))?;
            let active_ore = parse_opt_item(act_s, line_no)?;
            let ct = parse_f32(craft, line_no, "craft_time")?;
            let tm = parse_f32(timer, line_no, "timer")?;
            let io: u8 = in_ore
                .parse()
                .map_err(|e| format!("línea {}: input_ore inválido ({})", line_no, e))?;
            let op: u8 = out_pl
                .parse()
                .map_err(|e| format!("línea {}: output_plates inválido ({})", line_no, e))?;
            let tg: u8 = toggle
                .parse()
                .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
            let id = next.spawn_smelter(ix, iy, d, ct);
            next.smelters.insert(
                id,
                Smelter {
                    dir: d,
                    mode,
                    active_ore,
                    timer: tm,
                    craft_time: ct,
                    input_ore: io,
                    output_plates: op,
                    out_toggle: tg & 1,
                },
            );
        }
        ["ASSEMBLER", x, y, tier_s, dir, rec_s, timer, ia, ib, ic, oc, tg] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let tier: u8 = tier_s
                .parse()
                .map_err(|e| format!("línea {}: tier inválido ({})", line_no, e))?;
            let d = parse_dir(dir, line_no)?;
            let recipe = RecipeId::from_code(rec_s).ok_or_else(|| {
                format!("línea {}: receta ASSEMBLER inválida '{}'", line_no, rec_s)
            })?;
            let tm = parse_f32(timer, line_no, "timer")?;
            let in_a: u8 = ia
                .parse()
                .map_err(|e| format!("línea {}: in_a inválido ({})", line_no, e))?;
            let in_b: u8 = ib
                .parse()
                .map_err(|e| format!("línea {}: in_b inválido ({})", line_no, e))?;
            let in_c: u8 = ic
                .parse()
                .map_err(|e| format!("línea {}: in_c inválido ({})", line_no, e))?;
            let out_count: u8 = oc
                .parse()
                .map_err(|e| format!("línea {}: out_count inválido ({})", line_no, e))?;
            let out_toggle: u8 = tg
                .parse()
                .map_err(|e| format!("línea {}: out_toggle inválido ({})", line_no, e))?;
            let id = next.spawn_assembler_tier(ix, iy, tier, d, recipe);
            next.assemblers.insert(
                id,
                Assembler {
                    tier: tier.max(1),
                    dir: d,
                    recipe,
                    timer: tm,
                    in_a,
                    in_b,
                    in_c,
                    out_count,
                    out_toggle,
                },
            );
        }
        ["LAB", x, y, dir, mods_s, tm_s, rt_s] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let mods: u8 = mods_s
                .parse()
                .map_err(|e| format!("línea {}: módulos LAB inválidos ({})", line_no, e))?;
            let tm = parse_f32(tm_s, line_no, "timer")?;
            let rt = parse_f32(rt_s, line_no, "research_time")?;
            let id = next.spawn_lab(ix, iy, d);
            next.labs.insert(
                id,
                Lab {
                    dir: d,
                    project: None,
                    modules: mods.min(LAB_MAX_MODULES),
                    timer: tm.max(0.0),
                    research_time: rt.max(0.1),
                },
            );
        }
        ["POWER_POLE", x, y] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            next.spawn_power_pole(ix, iy);
        }
        ["COAL_GEN", x, y, dir, coal_s, bt_s, rest @ ..] => {
            let ix = parse_i32(x, line_no, "x")?;
            let iy = parse_i32(y, line_no, "y")?;
            let d = parse_dir(dir, line_no)?;
            let coal: u8 = coal_s
                .parse()
                .map_err(|e| format!("línea {}: carbón COAL_GEN inválido ({})", line_no, e))?;
            let bt = parse_f32(bt_s, line_no, "burn_timer")?;
            let wood: u8 = if let Some(w_s) = rest.first() {
                w_s.parse()
                    .map_err(|e| format!("línea {}: madera COAL_GEN inválida ({})", line_no, e))?
            } else {
                0
            };
            let bmax: f32 = if let Some(bm_s) = rest.get(1) {
                parse_f32(bm_s, line_no, "burn_max")?
            } else {
                COAL_GEN_BURN_TIME
            };
            let id = next.spawn_coal_generator(ix, iy, d);
            next.coal_generators.insert(
                id,
                CoalGenerator {
                    dir: d,
                    coal: coal.min(COAL_GEN_MAX_COAL),
                    wood: wood.min(COAL_GEN_MAX_WOOD),
                    burn_timer: bt.max(0.0),
                    burn_max: bmax.max(0.1),
                },
            );
        }
        _ => return Ok(false),
    }
    Ok(true)
}
