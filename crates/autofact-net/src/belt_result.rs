//! Versioned wire DTO only. Gameplay rules and localized messages live elsewhere.
use std::io::{Cursor, Read};
pub const RESULT_MATERIALS: usize = 9;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltResultKind {
    Build,
    Remove,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltFailure {
    Invalid,
    ModeChanged,
    TooLong,
    Occupied {
        cell: (i32, i32),
    },
    Pod {
        cell: (i32, i32),
    },
    Terrain {
        cell: (i32, i32),
    },
    Materials {
        item: u8,
        needed: u32,
        available: u32,
    },
    Changed,
    NotBelt {
        cell: (i32, i32),
    },
    Loaded {
        cell: (i32, i32),
    },
    RefundOverflow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeltOutcome {
    Applied {
        count: u8,
        materials: [u32; RESULT_MATERIALS],
    },
    Rejected(BeltFailure),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltResult {
    pub kind: BeltResultKind,
    pub outcome: BeltOutcome,
}
impl BeltResult {
    pub(crate) fn encode(self, o: &mut Vec<u8>) -> Result<(), String> {
        o.push(match self.kind {
            BeltResultKind::Build => 0,
            BeltResultKind::Remove => 1,
        });
        match self.outcome {
            BeltOutcome::Applied { count, materials } => {
                if !(1..=64).contains(&count) {
                    return Err("Cantidad de resultado inválida".into());
                }
                o.extend([0, count]);
                for amount in materials {
                    o.extend(amount.to_le_bytes());
                }
            }
            BeltOutcome::Rejected(e) => {
                use BeltFailure::*;
                let code = match e {
                    Invalid => 1,
                    ModeChanged => 2,
                    TooLong => 3,
                    Occupied { .. } => 4,
                    Pod { .. } => 5,
                    Terrain { .. } => 6,
                    Materials { .. } => 7,
                    Changed => 8,
                    NotBelt { .. } => 9,
                    Loaded { .. } => 10,
                    RefundOverflow => 11,
                };
                o.push(code);
                match e {
                    Occupied { cell }
                    | Pod { cell }
                    | Terrain { cell }
                    | NotBelt { cell }
                    | Loaded { cell } => {
                        o.extend(cell.0.to_le_bytes());
                        o.extend(cell.1.to_le_bytes());
                    }
                    Materials {
                        item,
                        needed,
                        available,
                    } => {
                        if item as usize >= RESULT_MATERIALS || needed == 0 || available >= needed {
                            return Err("Material de rechazo inválido".into());
                        }
                        o.push(item);
                        o.extend(needed.to_le_bytes());
                        o.extend(available.to_le_bytes());
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        fn take<const N: usize>(r: &mut Cursor<&[u8]>) -> Result<[u8; N], String> {
            let mut b = [0; N];
            r.read_exact(&mut b)
                .map_err(|_| "Resultado truncado".to_string())?;
            Ok(b)
        }
        fn cell(r: &mut Cursor<&[u8]>) -> Result<(i32, i32), String> {
            Ok((i32::from_le_bytes(take(r)?), i32::from_le_bytes(take(r)?)))
        }
        let mut r = Cursor::new(bytes);
        let kind = match take::<1>(&mut r)?[0] {
            0 => BeltResultKind::Build,
            1 => BeltResultKind::Remove,
            _ => return Err("Tipo de resultado inválido".into()),
        };
        let code = take::<1>(&mut r)?[0];
        let outcome = if code == 0 {
            let count = take::<1>(&mut r)?[0];
            let mut materials = [0; RESULT_MATERIALS];
            for amount in &mut materials {
                *amount = u32::from_le_bytes(take(&mut r)?);
            }
            BeltOutcome::Applied { count, materials }
        } else {
            use BeltFailure::*;
            BeltOutcome::Rejected(match code {
                1 => Invalid,
                2 => ModeChanged,
                3 => TooLong,
                4 => Occupied {
                    cell: cell(&mut r)?,
                },
                5 => Pod {
                    cell: cell(&mut r)?,
                },
                6 => Terrain {
                    cell: cell(&mut r)?,
                },
                7 => Materials {
                    item: take::<1>(&mut r)?[0],
                    needed: u32::from_le_bytes(take(&mut r)?),
                    available: u32::from_le_bytes(take(&mut r)?),
                },
                8 => Changed,
                9 => NotBelt {
                    cell: cell(&mut r)?,
                },
                10 => Loaded {
                    cell: cell(&mut r)?,
                },
                11 => RefundOverflow,
                _ => return Err("Código de resultado inválido".into()),
            })
        };
        if r.position() as usize != bytes.len() {
            return Err("Bytes sobrantes en resultado".into());
        }
        let result = Self { kind, outcome };
        result.encode(&mut vec![])?;
        Ok(result)
    }
}
#[cfg(test)]
#[path = "belt_result_tests.rs"]
mod tests;
