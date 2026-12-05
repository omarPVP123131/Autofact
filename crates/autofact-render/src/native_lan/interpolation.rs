//! Presentation only: bounded interpolation, shortest angle, no collision or clock edits.
use autofact_net::Pose;
#[derive(Default)]
pub(super) struct RemoteMotion {
    shown: Option<Pose>,
    from: Pose,
    to: Pose,
    elapsed: f32,
}
impl RemoteMotion {
    pub fn push(&mut self, p: Pose) {
        let snap = self
            .shown
            .is_none_or(|s| (s.x - p.x).hypot(s.y - p.y) > 256.)
            || self.elapsed > 0.5;
        self.from = if snap { p } else { self.shown.unwrap() };
        self.to = p;
        self.elapsed = 0.;
        self.shown = Some(self.from);
    }
    pub fn advance(&mut self, dt: f32) -> Option<Pose> {
        self.shown?;
        self.elapsed += (if dt.is_finite() { dt.max(0.) } else { 0. }).min(1.);
        let t = (self.elapsed / 0.1).min(1.);
        let angle = |a: f32, b: f32| {
            a + ((b - a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI)
                * t
        };
        let p = Pose {
            x: self.from.x + (self.to.x - self.from.x) * t,
            y: self.from.y + (self.to.y - self.from.y) * t,
            angle: angle(self.from.angle, self.to.angle),
            phase: angle(self.from.phase, self.to.phase),
        };
        self.shown = Some(p);
        Some(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smooth_bounded_shortest_arc_freezes_without_extrapolation() {
        let mut m = RemoteMotion::default();
        m.push(Pose {
            angle: 3.1,
            ..Default::default()
        });
        m.advance(0.1);
        m.push(Pose {
            x: 100.,
            angle: -3.1,
            ..Default::default()
        });
        let p = m.advance(0.05).unwrap();
        assert!((p.x - 50.).abs() < 0.01);
        assert!(p.angle.abs() > 3.);
        assert_eq!(m.advance(1.).unwrap().x, 100.);
        assert_eq!(m.advance(1.).unwrap().x, 100.);
        m.push(Pose {
            x: 999.,
            ..Default::default()
        });
        assert_eq!(m.advance(0.).unwrap().x, 999.);
    }
    #[test]
    fn frame_partition_and_reset() {
        let mut a = RemoteMotion::default();
        let mut b = RemoteMotion::default();
        for m in [&mut a, &mut b] {
            m.push(Pose::default());
            m.push(Pose {
                x: 20.,
                ..Default::default()
            });
        }
        let p = a.advance(0.05).unwrap();
        b.advance(0.02);
        assert!((b.advance(0.03).unwrap().x - p.x).abs() < 0.001);
        assert!(RemoteMotion::default().advance(0.1).is_none());
    }
}
