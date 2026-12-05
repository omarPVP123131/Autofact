use super::*;
use crate::{
    protocol::{decode, encode},
    Packet,
};
#[test]
fn all_typed_results_roundtrip_truncate_and_reject_trailing_bytes() {
    use BeltFailure::*;
    let mut outcomes = vec![
        BeltOutcome::Applied {
            count: 64,
            materials: [u32::MAX; RESULT_MATERIALS],
        },
        BeltOutcome::Applied {
            count: 1,
            materials: [0; RESULT_MATERIALS],
        },
    ];
    for e in [
        Invalid,
        ModeChanged,
        TooLong,
        Occupied {
            cell: (i32::MIN, i32::MAX),
        },
        Pod { cell: (-4, 8) },
        Terrain { cell: (40, 40) },
        Materials {
            item: 8,
            needed: 64,
            available: 63,
        },
        Changed,
        NotBelt { cell: (2, 3) },
        Loaded { cell: (4, 5) },
        RefundOverflow,
    ] {
        outcomes.push(BeltOutcome::Rejected(e));
    }
    for kind in [BeltResultKind::Build, BeltResultKind::Remove] {
        for outcome in &outcomes {
            let p = Packet::BeltResult {
                seq: 42,
                result: BeltResult {
                    kind,
                    outcome: *outcome,
                },
            };
            let b = encode(&p).unwrap();
            assert!(b.len() <= 48);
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
#[test]
fn result_domains_strict_on_both_paths() {
    let packet = |outcome| Packet::BeltResult {
        seq: 7,
        result: BeltResult {
            kind: BeltResultKind::Build,
            outcome,
        },
    };
    for count in [0, 65, 255] {
        assert!(encode(&packet(BeltOutcome::Applied {
            count,
            materials: [0; RESULT_MATERIALS]
        }))
        .is_err());
    }
    for (item, needed, available) in [(9, 3, 0), (0, 0, 0), (0, 2, 2), (0, 2, 3)] {
        assert!(
            encode(&packet(BeltOutcome::Rejected(BeltFailure::Materials {
                item,
                needed,
                available
            })))
            .is_err()
        );
    }
    let b = encode(&packet(BeltOutcome::Applied {
        count: 3,
        materials: [0; RESULT_MATERIALS],
    }))
    .unwrap();
    for (i, v) in [(9, 2), (10, 12), (11, 0), (11, 65)] {
        let mut bad = b.clone();
        bad[i] = v;
        assert!(decode(&bad).is_err());
    }
}
