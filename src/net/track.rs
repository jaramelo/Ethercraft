//! A creature or player simulated on another machine: smooth motion between
//! the positions it reports.
use super::proto::PlayerId;
use glam::DVec3;

/// Reports come every 0.1 s; drawing one interval behind hides their gaps.
const SPAN_S: f64 = 0.12;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Track {
    pub owner: PlayerId,
    from: (DVec3, f64),
    to: (DVec3, f64),
    clock: f64,
    /// The owner has spoken of it at least once.
    pub known: bool,
    /// Seconds since the owner last mentioned it.
    pub silence: f64,
}

impl Track {
    pub fn new(owner: PlayerId, at: DVec3, heading: f64) -> Self {
        Self { owner, from: (at, heading), to: (at, heading), clock: 0.0, known: false, silence: 0.0 }
    }

    /// `now` is where it is drawn at this moment.
    pub fn report(&mut self, owner: PlayerId, now: (DVec3, f64), at: DVec3, heading: f64) {
        let far = now.0.distance_squared(at) > 12.0 * 12.0;
        *self = Self { owner, from: if far { (at, heading) } else { now }, to: (at, heading), clock: 0.0, known: true, silence: 0.0 };
    }

    pub fn glide(&mut self, dt: f64) -> (DVec3, f64) {
        self.clock += dt;
        self.silence += dt;
        // A late report: go on a little at the same pace, then wait.
        let t = (self.clock / SPAN_S).min(1.5);
        let turn = (self.to.1 - self.from.1 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
        (self.from.0.lerp(self.to.0, t), self.from.1 + turn * t.min(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_reached_in_one_span_and_a_teleport_is_not_smeared() {
        let mut t = Track::new(1, DVec3::ZERO, 3.0);
        t.report(1, (DVec3::ZERO, 3.0), DVec3::X, -3.0);
        let (half, turn) = t.glide(SPAN_S / 2.0);
        assert!((half.x - 0.5).abs() < 1e-9 && (turn - 3.14159).abs() < 0.01, "the short way round: {turn}");
        assert!((t.glide(SPAN_S / 2.0).0.x - 1.0).abs() < 1e-9);
        assert!(t.glide(60.0).0.x < 1.6, "a silent owner does not send it flying");
        t.report(1, (DVec3::X, 0.0), DVec3::X * 500.0, 0.0);
        assert_eq!(t.glide(0.001).0, DVec3::X * 500.0);
    }
}
