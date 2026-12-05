//! Save records: settings.
use super::*;

pub(super) fn parse_settings(
    state: &mut LoadState,
    fields: &[&str],
    line_no: usize,
) -> Result<bool, String> {
    let next = &mut state.world;
    match fields {
        ["CONFIG", "require_veins", flag] => {
            next.require_veins = match *flag {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => {
                    return Err(format!(
                        "línea {}: valor require_veins inválido '{}'",
                        line_no, flag
                    ))
                }
            };
        }
        ["CONFIG", "require_power", flag] => {
            next.require_power = match *flag {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => {
                    return Err(format!(
                        "línea {}: valor require_power inválido '{}'",
                        line_no, flag
                    ))
                }
            };
        }
        ["POWER_TRIP", tx_s, ty_s] => {
            let tx = parse_i32(tx_s, line_no, "tx")?;
            let ty = parse_i32(ty_s, line_no, "ty")?;
            next.power.tripped_anchors.insert((tx, ty));
        }
        ["CONFIG", "logistic_net", flag] => {
            next.logistic_network_unlocked = match *flag {
                "1" | "true" => true,
                "0" | "false" => false,
                _ => {
                    return Err(format!(
                        "línea {}: valor logistic_net inválido '{}'",
                        line_no, flag
                    ))
                }
            };
        }
        _ => return Ok(false),
    }
    Ok(true)
}
