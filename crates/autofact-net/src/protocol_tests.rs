use super::*;
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_roundtrip_and_every_truncation() {
        for p in [
            Packet::Hello(VERSION),
            Packet::Resync,
            Packet::Delta {
                topology: 1,
                base_tick: 1,
                tick: 2,
                host: Pose::default(),
                guest: Pose::default(),
                paused: false,
                costs: true,
                patch: crate::delta::Patch::between("a\nb", "a\nc").unwrap(),
            },
            Packet::Request {
                seq: 4,
                command: Command::Craft { recipe: 5 },
            },
            Packet::Request {
                seq: 5,
                command: Command::CancelCraft {
                    slot: 63,
                    expected: 99,
                },
            },
            Packet::Request {
                seq: 6,
                command: Command::Inventory {
                    kind: 6,
                    x: 10,
                    y: 10,
                    deposit: true,
                },
            },
            Packet::Request {
                seq: 7,
                command: Command::ClaimCargo,
            },
            Packet::Ping(123),
            Packet::Pong(123),
            Packet::Request {
                seq: 3,
                command: Command::Configure {
                    kind: 7,
                    x: -10,
                    y: 10,
                    setting: Setting::Recipe,
                    expected: 0,
                    value: 2,
                },
            },
            Packet::Move {
                seq: 9,
                x: -1.,
                y: 0.5,
            },
            Packet::Request {
                seq: 2,
                command: Command::Build {
                    kind: 6,
                    x: -9,
                    y: 30,
                    dir: 2,
                },
            },
            Packet::Snapshot {
                topology: 1,
                tick: 4,
                host: Pose::default(),
                guest: Pose::default(),
                paused: true,
                costs: false,
                world: "# fábrica ñ".into(),
            },
            Packet::Ack { seq: 4, ok: false },
            Packet::Error("Llena".into()),
        ] {
            let b = encode(&p).unwrap();
            assert_eq!(decode(&b).unwrap(), p);
            for n in 0..b.len() {
                assert!(decode(&b[..n]).is_err())
            }
            let mut extra = b;
            extra.push(0);
            assert!(decode(&extra).is_err())
        }
    }
    #[test]
    fn rejects_nan_bad_axes_kinds_and_unbounded_world() {
        assert!(encode(&Packet::Move {
            seq: 0,
            x: f32::NAN,
            y: 0.
        })
        .is_err());
        assert!(encode(&Packet::Move {
            seq: 0,
            x: 2.,
            y: 0.
        })
        .is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Build {
                kind: 255,
                x: 0,
                y: 0,
                dir: 0
            }
        })
        .is_err());
        assert!(decode(&vec![1; MAX_FRAME + 1]).is_err());
    }
}

#[cfg(test)]
mod setting_tests {
    use super::*;
    #[test]
    fn every_setting_value_kind_truncation_and_trailing_byte_is_checked() {
        for setting in [
            Setting::Direction,
            Setting::Filter,
            Setting::SmelterMode,
            Setting::Recipe,
            Setting::UndergroundExit,
            Setting::Enabled,
        ] {
            for value in 0..=255 {
                let p = Packet::Request {
                    seq: 1,
                    command: Command::Configure {
                        kind: 7,
                        x: 10,
                        y: -10,
                        setting,
                        expected: 0,
                        value,
                    },
                };
                assert_eq!(encode(&p).is_ok(), setting.valid(value));
                if let Ok(bytes) = encode(&p) {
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
        assert!(Setting::from_wire(0).is_err());
        assert!(Setting::from_wire(7).is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Configure {
                kind: 255,
                x: 0,
                y: 0,
                setting: Setting::Enabled,
                expected: 0,
                value: 1
            }
        })
        .is_err());
        assert!(encode(&Packet::Request {
            seq: 1,
            command: Command::Configure {
                kind: 7,
                x: 0,
                y: 0,
                setting: Setting::Recipe,
                expected: 255,
                value: 1
            }
        })
        .is_err());
    }
}

#[test]
fn new_commands_reject_invalid_domains() {
    for command in [
        Command::Craft { recipe: 6 },
        Command::CancelCraft {
            slot: 64,
            expected: 0,
        },
        Command::Inventory {
            kind: 255,
            x: 0,
            y: 0,
            deposit: true,
        },
    ] {
        assert!(encode(&Packet::Request { seq: 1, command }).is_err());
    }
}

#[test]
fn fast_snapshot_size_and_pose_validation_match_wire() {
    assert_eq!(snapshot_size(0).unwrap(), 55);
    assert_eq!(snapshot_size(MAX_FRAME - 55).unwrap(), MAX_FRAME);
    assert!(snapshot_size(MAX_FRAME - 54).is_err());
    assert!(snapshot_size(usize::MAX).is_err());
    for x in [f32::NAN, f32::INFINITY, 100_001_000.] {
        let p = Packet::Snapshot {
            topology: 1,
            tick: 1,
            host: Pose {
                x,
                ..Default::default()
            },
            guest: Pose::default(),
            paused: false,
            costs: false,
            world: String::new(),
        };
        assert!(encode(&p).is_err());
    }
}

#[test]
fn research_and_machine_wire_domains_roundtrip_and_truncate_strictly() {
    for command in [
        Command::Research {
            kind: 0,
            x: -4,
            y: 8,
            expected: 255,
            tech: 0,
        },
        Command::Research {
            kind: 9,
            x: 10,
            y: 10,
            expected: 1,
            tech: 255,
        },
        Command::Machine {
            operation: 1,
            kind: 0,
            x: -4,
            y: 8,
        },
        Command::Machine {
            operation: 2,
            kind: 7,
            x: 10,
            y: 10,
        },
        Command::Machine {
            operation: 3,
            kind: 11,
            x: 20,
            y: 20,
        },
        Command::Machine {
            operation: 4,
            kind: 10,
            x: 30,
            y: 30,
        },
    ] {
        let p = Packet::Request { seq: 1, command };
        let b = encode(&p).unwrap();
        assert_eq!(decode(&b).unwrap(), p);
        for n in 0..b.len() {
            assert!(decode(&b[..n]).is_err());
        }
        let mut extra = b;
        extra.push(0);
        assert!(decode(&extra).is_err());
    }
    for v in 0..=255 {
        assert_eq!(
            encode(&Packet::Request {
                seq: 1,
                command: Command::Research {
                    kind: 0,
                    x: -4,
                    y: 8,
                    expected: 255,
                    tech: v
                }
            })
            .is_ok(),
            v < 4 || v == 255
        );
        assert_eq!(
            encode(&Packet::Request {
                seq: 1,
                command: Command::Machine {
                    operation: v,
                    kind: 7,
                    x: 0,
                    y: 0
                }
            })
            .is_ok(),
            (1..=4).contains(&v)
        );
    }
    assert!(encode(&Packet::Request {
        seq: 1,
        command: Command::Research {
            kind: 7,
            x: 0,
            y: 0,
            expected: 255,
            tech: 0
        }
    })
    .is_err());
    assert!(encode(&Packet::Request {
        seq: 1,
        command: Command::Machine {
            operation: 1,
            kind: 255,
            x: 0,
            y: 0
        }
    })
    .is_err());
}
