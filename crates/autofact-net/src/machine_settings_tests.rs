use crate::{
    protocol::{decode, encode},
    Command, MachineSettings as M, Packet,
};
#[test]
fn all_settings_roundtrip_strict_frames_and_every_truncation() {
    for kind in [3, 4, 6, 7] {
        let max = if kind < 5 { 9 } else { 2 };
        for v in 0..=max {
            for enabled in [0, 1] {
                for direction in 0..4 {
                    let expected = M::from_wire([kind, 0, 1, 0]).unwrap();
                    let value = M::from_wire([kind, v, enabled, direction]).unwrap();
                    let p = Packet::Request {
                        seq: 4,
                        command: Command::Paste {
                            x: -17,
                            y: 23,
                            expected,
                            value,
                        },
                    };
                    let bytes = encode(&p).unwrap();
                    assert_eq!(decode(&bytes).unwrap(), p);
                    for n in 0..bytes.len() {
                        assert!(decode(&bytes[..n]).is_err());
                    }
                    let mut extra = bytes;
                    extra.push(0);
                    assert!(decode(&extra).is_err());
                }
            }
        }
    }
}
#[test]
fn malformed_pastes_rejected_on_decode_and_encode() {
    let m = M::Inserter {
        filter: 0,
        enabled: true,
        direction: 0,
    };
    let packet = |value| Packet::Request {
        seq: 1,
        command: Command::Paste {
            x: 30,
            y: 30,
            expected: m,
            value,
        },
    };
    for bad in [
        M::Inserter {
            filter: 10,
            enabled: true,
            direction: 0,
        },
        M::Smelter {
            mode: 0,
            enabled: true,
            direction: 0,
        },
    ] {
        assert!(encode(&packet(bad)).is_err());
    }
    let b = encode(&packet(m)).unwrap();
    // Packet tag + sequence + command tag; two independently checked 4-byte settings.
    for (index, value) in [
        (10, 255),
        (11, 10),
        (12, 2),
        (13, 4),
        (14, 6),
        (15, 255),
        (16, 2),
        (17, 4),
    ] {
        let mut invalid = b.clone();
        invalid[index] = value;
        assert!(decode(&invalid).is_err());
    }
}
