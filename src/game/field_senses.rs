//! What the suit senses around the astronaut: water pressure by depth,
//! movement nearby and the storm that is coming.
use super::*;
use crate::{equipment::PRESSURE, simulation::environment::{planet_hazards, Weather}};

/// Metres of liquid for each level of pressure hazard: a bare suit dives one
/// step, each Mark one more, the last Mark as deep as the seas go.
pub const DEPTH_STEP_M: f64 = 50.0;
/// Reach of the motion detector.
pub const MOTION_M: f64 = 45.0;
const STORM_WARNING_S: f64 = 120.0;

pub fn depth_hazard(depth_m: f64) -> u8 {
    (depth_m.max(0.0) / DEPTH_STEP_M).min(5.0) as u8
}

impl Game {
    /// Metres below the sea surface; 0 out of it and in pools.
    pub(super) fn measure_depth(&self) -> f64 {
        if !self.swimming {
            return 0.0;
        }
        let at = self.astronaut;
        self.generator.column(to_core(at.normalize()), self.planet.radius_m).liquid().map_or(0.0, |(_, level)| (level - at.length()).max(0.0))
    }

    /// Water weighs on the suit like a dense atmosphere does.
    pub(super) fn tick_depth(&mut self) {
        let was = depth_hazard(self.depth_m);
        self.depth_m = self.measure_depth();
        let now = depth_hazard(self.depth_m);
        if was > 0 || now > 0 {
            self.environment.hazards[PRESSURE] = planet_hazards(&self.planet)[PRESSURE].max(now);
        }
    }

    /// Distance to the nearest thing worth looking back for: a live hostile,
    /// or, under water, a big swimmer on the move.
    pub fn motion_nearby(&self) -> Option<f64> {
        if self.mode != Mode::Foot {
            return None;
        }
        let hostile = self.enemies.items.iter().filter(|e| e.health > 0.0).map(|e| e.position);
        let swimmers = self
            .biosphere
            .animals
            .iter()
            .filter(|a| self.swimming && a.spawn.water.is_some() && a.motion.speed > 0.3 && a.spawn.species.size_m >= 1.5)
            .map(|a| a.position);
        hostile.chain(swimmers).map(|p| p.distance(self.astronaut)).filter(|d| *d < MOTION_M + self.kit.stats.get(crate::compendium::K::Sense)).min_by(f64::total_cmp)
    }

    /// The storm due in the next minutes, and in how many seconds.
    pub fn storm_ahead(&self) -> Option<(Weather, f64)> {
        let calm = |w: Weather| matches!(w, Weather::Clear | Weather::Fog | Weather::Rain | Weather::VolatileSnow);
        let env = &self.environment;
        if self.mode != Mode::Foot || env.airless || !calm(env.weather) {
            return None;
        }
        let day = env.time_s / env.day_period_s().max(1.0);
        env.next_weather(self.astronaut.to_array(), self.air_at(self.astronaut, day)).filter(|(w, s)| !calm(*w) && *s <= STORM_WARNING_S)
    }

    /// Air pressure outside, in atmospheres.
    pub fn outside_atm(&self) -> f64 {
        self.planet.atmosphere().surface_pressure_pa / 101_325.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_suit_mark_dives_one_step_deeper() {
        assert_eq!([0.0, 49.0, 50.0, 148.0, 5000.0].map(depth_hazard), [0, 0, 1, 2, 5]);
    }

    #[test]
    fn pressure_grows_with_depth_and_leaves_at_the_surface() {
        let planet = (0..200).map(|s| Planet::generate(s, 0)).find(|p| {
            planet_hazards(p)[PRESSURE] == 0 && crate::universe::planet::PlanetGenerator::new(p.seed).sea().is_some()
        });
        let mut g = Game::new(planet.expect("a mild world with a sea"), 7);
        g.mode = Mode::Foot;
        let radius = g.planet.radius_m;
        let (up, level) = (0..40_000)
            .find_map(|i| {
                let (y, turn) = (1.0 - f64::from(i) / 20_000.0, f64::from(i) * 2.399_963);
                let r = (1.0 - y * y).max(0.0).sqrt();
                let up = DVec3::new(r * turn.cos(), y, r * turn.sin()).normalize();
                let c = g.generator.column(to_core(up), radius);
                c.liquid().filter(|(_, level)| level - c.ground() > 70.0).map(|l| (up, l.1))
            })
            .expect("somewhere deeper than 70 m");
        g.astronaut = up * (level - 60.0);
        g.tick_depth();
        assert_eq!((g.depth_m, g.environment.hazards[PRESSURE]), (0.0, 0), "dry: not swimming");
        g.swimming = true;
        g.tick_depth();
        assert!((g.depth_m - 60.0).abs() < 0.01);
        assert_eq!(g.environment.hazards[PRESSURE], 1);
        g.astronaut = up * (level - 2.0);
        g.tick_depth();
        assert_eq!(g.environment.hazards[PRESSURE], 0);
    }

    #[test]
    fn the_detector_hears_the_living_and_the_near() {
        use crate::simulation::enemies::EnemyKind;
        let mut g = Game::new(Planet::generate(12, 0), 42);
        g.mode = Mode::Foot;
        assert!(g.motion_nearby().is_none());
        let side = g.astronaut.normalize().any_orthonormal_vector();
        g.enemies.spawn(EnemyKind::Wendigo, g.astronaut + side * 200.0);
        assert!(g.motion_nearby().is_none());
        g.enemies.spawn(EnemyKind::Wendigo, g.astronaut + side * 20.0);
        assert!(g.motion_nearby().is_some_and(|d| (d - 20.0).abs() < 1.0));
        g.enemies.items.iter_mut().for_each(|e| e.health = 0.0);
        assert!(g.motion_nearby().is_none());
    }
}
