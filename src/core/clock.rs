//! Fixed-timestep simulation clock (accumulator pattern, as in Horizon's
//! `clock.rs`). Physics, AI and timers advance in constant `STEP_S` ticks
//! regardless of frame rate; rendering interpolates between the last two
//! simulated states with `alpha()`.
use glam::DVec3;

/// Simulation rate: 60 Hz.
pub const STEP_S: f64 = 1.0 / 60.0;
/// Catch-up cap per frame. Beyond it the backlog is dropped (slow motion)
/// instead of spiralling into ever longer frames.
pub const MAX_STEPS: u32 = 5;

#[derive(Debug, Default)]
pub struct Clock {
    accumulator: f64,
}

impl Clock {
    /// Adds a frame's elapsed time and returns how many fixed ticks to run.
    pub fn advance(&mut self, frame_s: f64) -> u32 {
        self.accumulator += frame_s.clamp(0.0, 0.25);
        let mut steps = 0;
        while self.accumulator >= STEP_S && steps < MAX_STEPS {
            self.accumulator -= STEP_S;
            steps += 1;
        }
        if steps == MAX_STEPS {
            self.accumulator = self.accumulator.min(STEP_S);
        }
        steps
    }

    /// Fraction of the next tick already elapsed, in `[0, 1)`.
    pub fn alpha(&self) -> f64 {
        (self.accumulator / STEP_S).clamp(0.0, 1.0)
    }

    /// Forget any backlog (after loading, pausing or teleporting).
    pub fn reset(&mut self) {
        self.accumulator = 0.0;
    }
}

/// Render-time blend between two simulated positions. Large jumps
/// (teleport, respawn, planet change) snap instead of smearing a frame.
pub fn blend(previous: DVec3, current: DVec3, alpha: f64) -> DVec3 {
    if previous.distance_squared(current) > 50.0 * 50.0 {
        current
    } else {
        previous.lerp(current, alpha)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ticks_are_independent_of_frame_rate() {
        for fps in [30.0, 60.0, 144.0, 240.0] {
            let mut clock = Clock::default();
            let steps: u32 = (0..(fps as usize)).map(|_| clock.advance(1.0 / fps)).sum();
            assert!((59..=61).contains(&steps), "{fps} fps gave {steps} ticks");
        }
    }

    #[test]
    fn a_frame_hitch_is_capped() {
        let mut clock = Clock::default();
        assert_eq!(clock.advance(2.0), MAX_STEPS);
        assert!(clock.advance(0.0) <= 1, "backlog must be dropped");
    }

    #[test]
    fn blend_snaps_on_teleport() {
        let a = DVec3::ZERO;
        assert_eq!(blend(a, DVec3::X * 2.0, 0.5), DVec3::X);
        assert_eq!(blend(a, DVec3::X * 1000.0, 0.5), DVec3::X * 1000.0);
    }
}
