//! Scalar token conversion. Preserve historical acceptance and error wording.
use super::*;

pub(super) fn fmt_dir(d: Dir) -> &'static str {
    match d {
        Dir::North => "N",
        Dir::East => "E",
        Dir::South => "S",
        Dir::West => "W",
    }
}

pub(super) fn parse_dir(s: &str, line_no: usize) -> Result<Dir, String> {
    match s {
        "N" => Ok(Dir::North),
        "E" => Ok(Dir::East),
        "S" => Ok(Dir::South),
        "W" => Ok(Dir::West),
        _ => Err(format!("línea {}: dirección inválida '{}'", line_no, s)),
    }
}

pub(super) fn fmt_item(it: ItemType) -> &'static str {
    it.code()
}

pub(super) fn fmt_opt_item(it: Option<ItemType>) -> &'static str {
    match it {
        None => "none",
        Some(v) => fmt_item(v),
    }
}

pub(super) fn parse_item(s: &str, line_no: usize) -> Result<ItemType, String> {
    ItemType::from_code(s).ok_or_else(|| format!("línea {}: item inválido '{}'", line_no, s))
}

pub(super) fn parse_opt_item(s: &str, line_no: usize) -> Result<Option<ItemType>, String> {
    if s == "none" {
        Ok(None)
    } else {
        Ok(Some(parse_item(s, line_no)?))
    }
}

pub(super) fn parse_i32(s: &str, line_no: usize, field: &str) -> Result<i32, String> {
    s.parse()
        .map_err(|e| format!("línea {}: {} inválido ({})", line_no, field, e))
}

pub(super) fn parse_f32(s: &str, line_no: usize, field: &str) -> Result<f32, String> {
    s.parse()
        .map_err(|e| format!("línea {}: {} inválido ({})", line_no, field, e))
}
