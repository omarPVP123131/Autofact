//! Save records: progression.
use super::*;

pub(super) fn parse_progression(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    match fields {
        ["RESEARCH", mask_s, act_s, p0, p1, p2, p3, tot_s] => {
            let mask: u8 = mask_s
                .parse()
                .map_err(|e| format!("línea {}: máscara RESEARCH inválida ({})", line_no, e))?;
            let active_tech = if *act_s == "none" {
                None
            } else {
                Some(
                    TechId::from_code(act_s)
                        .ok_or_else(|| format!("línea {}: TechId inválido '{}'", line_no, act_s))?,
                )
            };
            let mut prog = [0u32; TechId::COUNT];
            for (i, tok) in [p0, p1, p2, p3].iter().enumerate() {
                prog[i] = tok.parse().map_err(|e| {
                    format!("línea {}: progreso RESEARCH inválido ({})", line_no, e)
                })?;
            }
            let tot: u32 = tot_s
                .parse()
                .map_err(|e| format!("línea {}: total RESEARCH inválido ({})", line_no, e))?;
            next.research.unlocked_mask = mask & 0x0F;
            next.research.progress = prog;
            next.research.active_tech = active_tech;
            next.research.total_modules_consumed = tot;
            next.sync_tech_effects();
        }
        ["POD_LAB", mods_s, tm_s] => {
            let mods: u8 = mods_s
                .parse()
                .map_err(|e| format!("línea {}: módulos POD_LAB inválidos ({})", line_no, e))?;
            let tm = parse_f32(tm_s, line_no, "timer")?;
            next.pod_lab = PodResearchCore {
                modules: mods.min(LAB_MAX_MODULES),
                timer: tm.max(0.0),
            };
        }
        ["LAB_PROJECT", x, y, tech] => {
            let x = parse_i32(x, line_no, "x")?;
            let y = parse_i32(y, line_no, "y")?;
            let id = next.lab_at(x, y).ok_or("laboratorio ausente")?;
            next.labs.get_mut(id).unwrap().project =
                Some(TechId::from_code(tech).ok_or("proyecto inválido")?);
        }
        ["STANDBY", x, y] => {
            let id = next
                .entity_at(parse_i32(x, line_no, "x")?, parse_i32(y, line_no, "y")?)
                .ok_or("máquina ausente")?;
            next.disabled_entities.insert(id);
        }
        _ => return Ok(false),
    }
    Ok(true)
}
