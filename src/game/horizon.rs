//! One place on the horizon that calls the player: an unexplored ruin that
//! echoes Earth, a wonder, or the highest peak around. Seen, never read.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallKind {
    Echo,
    Wonder,
    Peak,
}

#[derive(Clone, Copy, Debug)]
pub struct Call {
    pub at: DVec3,
    pub kind: CallKind,
    key: u64,
}

/// Runtime only: chosen again after a landing or a load.
#[derive(Default)]
pub struct Horizon {
    pub call: Option<Call>,
    reached: Vec<u64>,
    wait: f64,
    /// Just landed: the first look faces the call.
    face: bool,
}

impl Horizon {
    /// For a landing. A loaded game keeps the view it was saved with.
    pub fn landed() -> Self {
        Self { face: true, ..Default::default() }
    }
}

const REACHED_M: f64 = 40.0;
const MAX_M: f64 = 2_500.0;

impl Game {
    pub(super) fn tick_horizon(&mut self, dt: f64) {
        self.horizon.wait -= dt;
        if self.horizon.wait > 0.0 {
            return;
        }
        self.horizon.wait = 2.0;
        if let Some(call) = self.horizon.call {
            let flat = call.at.normalize() * self.astronaut.length();
            // Leaving a ruin's chest closed keeps its echo alive.
            let answered = call.kind != CallKind::Echo || self.progress.ruin_planets.contains(&self.planet.seed);
            if answered && flat.distance(self.astronaut) < REACHED_M || flat.distance(self.astronaut) > MAX_M * 1.5 {
                self.horizon.reached.push(call.key);
                self.horizon.call = None;
            }
            return;
        }
        self.horizon.call = self.find_call();
        // Later than the first moment, turning the view would take it from the
        // player's hand.
        let face = std::mem::take(&mut self.horizon.face);
        match self.horizon.call {
            Some(call) if face => {
                let (east, _, north) = self.basis();
                let to = call.at - self.astronaut;
                self.yaw = to.dot(east).atan2(to.dot(north));
            }
            Some(_) => {}
            None => self.horizon.wait = 30.0,
        }
    }

    fn find_call(&self) -> Option<Call> {
        let (here, radius) = (self.astronaut, self.planet.radius_m);
        let open = |call: &Call| {
            let d = call.at.distance(here);
            d > REACHED_M * 1.5 && d < MAX_M && !self.horizon.reached.contains(&call.key)
        };
        let echo = (!self.progress.ruin_planets.contains(&self.planet.seed))
            .then(|| crate::universe::ruins::nearest_info(&self.generator, radius, here, 2))
            .flatten()
            .map(|(at, _, key)| Call { at, kind: CallKind::Echo, key });
        echo.filter(open)
            .or_else(|| {
                crate::universe::wonders::nearest_info(&self.generator, radius, here, 2)
                    .map(|(at, _, key)| Call { at, kind: CallKind::Wonder, key })
                    .filter(open)
            })
            .or_else(|| self.highest_peak().filter(open))
    }

    /// Highest ground among 64 points up to 900 m away.
    fn highest_peak(&self) -> Option<Call> {
        let up = self.astronaut.normalize();
        let side = up.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
        let other = up.cross(side);
        let height = |d: DVec3| self.generator.surface_radius(to_core(d), self.planet.radius_m);
        let home = height(up);
        (0..64)
            .map(|i| {
                let angle = f64::from(i % 16) * std::f64::consts::TAU / 16.0;
                let far = 225.0 * f64::from(i / 16 + 1);
                let d = (self.astronaut + (side * angle.cos() + other * angle.sin()) * far).normalize();
                d * height(d)
            })
            .max_by(|a, b| a.length().total_cmp(&b.length()))
            .filter(|p| p.length() > home + 20.0)
            .map(|at| {
                let cell = (at / 64.0).round();
                let key = crate::core::seed::spatial_seed(self.planet.seed, 0x5045_414b, cell.x as i64, cell.y as i64, cell.z as i64);
                Call { at, kind: CallKind::Peak, key }
            })
    }
}
