//! Bounded removal intent. Expected states follow canonical elbow order, never arbitrary cells.
use crate::BeltRouteRequest;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BeltRemovalRequest {
    pub route: BeltRouteRequest,
    pub revision: u64,
    pub expected: [u8; 64],
}
impl BeltRemovalRequest {
    pub fn len(self) -> usize {
        ((i64::from(self.route.start.0) - i64::from(self.route.end.0)).abs()
            + (i64::from(self.route.start.1) - i64::from(self.route.end.1)).abs()
            + 1)
        .min(65) as usize
    }
    pub fn valid(self) -> bool {
        self.route.valid()
            && self.route.dir == 0
            && self.revision != 0
            && self.expected[..self.len()]
                .iter()
                .all(|s| (1..=8).contains(s))
            && self.expected[self.len()..].iter().all(|s| *s == 0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        protocol::{decode, encode},
        Command, Packet,
    };
    fn packet(r: BeltRemovalRequest) -> Packet {
        Packet::Request {
            seq: 10,
            command: Command::BeltRemoval(r),
        }
    }
    fn request() -> BeltRemovalRequest {
        let mut expected = [0; 64];
        expected[..3].fill(2);
        BeltRemovalRequest {
            route: BeltRouteRequest {
                start: (40, 40),
                end: (42, 40),
                dir: 0,
                vertical_first: false,
                costs: true,
            },
            revision: 12,
            expected,
        }
    }
    #[test]
    fn strict_removal_roundtrip_domains_bounds_and_no_arbitrary_cells() {
        for count in [1, 3, 64] {
            for vertical_first in [false, true] {
                for costs in [false, true] {
                    let mut r = request();
                    r.route.end = (40 + count - 1, 40);
                    r.route.vertical_first = vertical_first;
                    r.route.costs = costs;
                    r.expected = [0; 64];
                    r.expected[..count as usize].fill(8);
                    let p = packet(r);
                    let b = encode(&p).unwrap();
                    assert_eq!(b.len(), 100);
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
        let r = request();
        for bad in [
            BeltRemovalRequest { revision: 0, ..r },
            BeltRemovalRequest {
                route: BeltRouteRequest { dir: 1, ..r.route },
                ..r
            },
            BeltRemovalRequest {
                route: BeltRouteRequest {
                    end: (104, 40),
                    ..r.route
                },
                ..r
            },
        ] {
            assert!(encode(&packet(bad)).is_err());
        }
        let b = encode(&packet(r)).unwrap();
        for (i, v) in [(26, 2), (27, 2), (36, 0), (36, 9), (39, 1)] {
            let mut bad = b.clone();
            bad[i] = v;
            assert!(decode(&bad).is_err(), "{i} {v}");
        }
    }
}
