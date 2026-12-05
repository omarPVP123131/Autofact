//! Fixed-size route intent; never a client-supplied cell list, cost, budget or world.
pub const MAX_ROUTE_CELLS: i64 = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltRouteRequest {
    pub start: (i32, i32),
    pub end: (i32, i32),
    pub dir: u8,
    pub vertical_first: bool,
    /// Compare-and-set the observed construction mode; this cannot grant free builds.
    pub costs: bool,
}
impl BeltRouteRequest {
    pub fn valid(self) -> bool {
        self.dir < 4
            && (i64::from(self.start.0) - i64::from(self.end.0)).abs()
                + (i64::from(self.start.1) - i64::from(self.end.1)).abs()
                + 1
                <= MAX_ROUTE_CELLS
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        protocol::{decode, encode},
        Command, Packet,
    };
    fn packet(r: BeltRouteRequest) -> Packet {
        Packet::Request {
            seq: 7,
            command: Command::BeltRoute(r),
        }
    }
    #[test]
    fn route_wire_roundtrip_all_flags_quadrants_boundaries_and_truncations() {
        for dir in 0..4 {
            for vertical_first in [false, true] {
                for costs in [false, true] {
                    for end in [(40, 40), (43, 42), (37, 38), (40, 103), (103, 40)] {
                        let r = BeltRouteRequest {
                            start: (40, 40),
                            end,
                            dir,
                            vertical_first,
                            costs,
                        };
                        let p = packet(r);
                        let b = encode(&p).unwrap();
                        assert_eq!(b.len(), 29);
                        assert_eq!(decode(&b).unwrap(), p);
                        for n in 0..b.len() {
                            assert!(decode(&b[..n]).is_err());
                        }
                        let mut extra = b;
                        extra.push(0);
                        assert!(decode(&extra).is_err());
                    }
                }
            }
        }
    }
    #[test]
    fn route_invalid_domains_and_oversize_rejected_on_both_paths() {
        let r = BeltRouteRequest {
            start: (0, 0),
            end: (63, 0),
            dir: 1,
            vertical_first: false,
            costs: true,
        };
        for bad in [
            BeltRouteRequest { dir: 4, ..r },
            BeltRouteRequest { end: (64, 0), ..r },
            BeltRouteRequest {
                start: (i32::MIN, 0),
                end: (i32::MAX, 0),
                ..r
            },
        ] {
            assert!(!bad.valid());
            assert!(encode(&packet(bad)).is_err());
        }
        let b = encode(&packet(r)).unwrap();
        for (i, v) in [(26, 4), (27, 2), (28, 2)] {
            let mut bad = b.clone();
            bad[i] = v;
            assert!(decode(&bad).is_err());
        }
        let mut bad = b;
        bad[18..22].copy_from_slice(&64i32.to_le_bytes());
        assert!(decode(&bad).is_err());
    }
}
