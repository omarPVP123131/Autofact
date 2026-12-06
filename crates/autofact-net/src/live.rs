//! Small real-time state independent of factory text decoding. LAN v9.
use crate::Pose;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiveState {
    pub frame: u64,
    pub move_ack: u64,
    pub host: Pose,
    pub guest: Pose,
    pub velocity: [f32; 2],
    pub solar_mode: u8,
    pub solar_phase: f32,
    pub sim_time: f32,
    pub paused: bool,
}
impl LiveState {
    pub(crate) fn valid(&self) -> bool {
        self.frame > 0
            && self.solar_mode <= 2
            && self.solar_phase.is_finite()
            && (0.0..1.0).contains(&self.solar_phase)
            && self.sim_time.is_finite()
            && (0.0..=100_000_000.0).contains(&self.sim_time)
            && [
                self.host.x,
                self.host.y,
                self.host.angle,
                self.host.phase,
                self.guest.x,
                self.guest.y,
                self.guest.angle,
                self.guest.phase,
            ]
            .into_iter()
            .all(|x| x.is_finite() && x.abs() <= 100_000_000.0)
            && self
                .velocity
                .into_iter()
                .all(|x| x.is_finite() && x.abs() <= 4096.0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{protocol, Packet};
    #[test]
    fn small_live_frame_roundtrip_and_strict_validation() {
        let s = LiveState {
            frame: 7,
            move_ack: 91,
            host: Pose {
                x: -20.0,
                y: 5.0,
                angle: 1.0,
                phase: 0.4,
            },
            guest: Pose {
                x: 25.0,
                y: 9.0,
                angle: -1.0,
                phase: 0.9,
            },
            velocity: [100.0, -50.0],
            solar_mode: 2,
            solar_phase: 0.87,
            sim_time: 4321.0,
            paused: true,
        };
        let b = protocol::encode(&Packet::Live(s)).unwrap();
        assert!(b.len() < 100);
        assert_eq!(protocol::decode(&b).unwrap(), Packet::Live(s));
        for n in 0..b.len() {
            assert!(protocol::decode(&b[..n]).is_err());
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(protocol::decode(&extra).is_err());
        for bad in [
            LiveState {
                solar_phase: f32::NAN,
                ..s
            },
            LiveState {
                solar_phase: 1.0,
                ..s
            },
            LiveState { solar_mode: 3, ..s },
            LiveState {
                velocity: [f32::INFINITY, 0.0],
                ..s
            },
            LiveState {
                sim_time: -1.0,
                ..s
            },
        ] {
            assert!(protocol::encode(&Packet::Live(bad)).is_err());
        }
        let mut bad = b;
        bad[57] = 3;
        assert!(protocol::decode(&bad).is_err());
    }
}
