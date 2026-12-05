//! Save records: inventory.
use super::*;

pub(super) fn parse_inventory(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    match fields {
        ["BACKPACK", counts @ ..] => {
            for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                let v: u32 = tok
                    .parse()
                    .map_err(|e| format!("línea {}: cuenta BACKPACK inválida ({})", line_no, e))?;
                if let Some(it) = ItemType::from_index(idx) {
                    next.backpack.set(it, v);
                }
            }
        }
        ["POD_CARGO", counts @ ..] => {
            for (idx, tok) in counts.iter().take(ItemType::COUNT).enumerate() {
                let v: u32 = tok
                    .parse()
                    .map_err(|e| format!("línea {}: cuenta POD_CARGO inválida ({})", line_no, e))?;
                if let Some(it) = ItemType::from_index(idx) {
                    next.pod_cargo.set(it, v);
                }
            }
        }
        ["CRAFT_STAGING", counts @ ..] => {
            for (i, c) in counts.iter().take(ItemType::COUNT).enumerate() {
                next.hand_craft.staging.counts[i] = c.parse().map_err(|_| "reserva inválida")?;
            }
        }
        ["CRAFT_FLAGS", idx, flag] => {
            let i: usize = idx.parse().map_err(|_| "trabajo inválido")?;
            if let Some(j) = next.hand_craft.queue.get_mut(i) {
                j.staged = true;
                j.is_intermediate = *flag == "1";
            }
        }
        ["HAND_CRAFT", tm_s, jobs @ ..] => {
            next.hand_craft.timer = parse_f32(tm_s, line_no, "hand_timer")?.max(0.0);
            for tok in jobs {
                if let Some((code_s, cnt_s)) = tok.split_once(':') {
                    if let (Some(recipe), Ok(cnt)) =
                        (HandRecipeId::from_code(code_s), cnt_s.parse::<u16>())
                    {
                        if cnt > 0 {
                            next.hand_craft.queue.push(HandCraftJob {
                                recipe,
                                count: cnt,
                                is_intermediate: false,
                                staged: false,
                            });
                        }
                    }
                }
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
