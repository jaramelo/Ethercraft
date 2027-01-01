//! Ways on foot to a mark: how long, how steep, how much water, and what the
//! suit and the stomach will have left. The relief comes from the survey the
//! mothership makes from orbit, so it is an estimate: trees, caves and what
//! players built are not in it.
use super::{to_core, Game};
use glam::DVec3;

/// Farther than this the ship is the answer.
pub const FAR_M: f64 = 25_000.0;
const WALK_M_S: f64 = 4.317;
/// Swimming, against walking.
const SWIM: f64 = 0.55;
/// Rise over run that jumping from block to block still climbs.
const STAIR: f64 = 1.0;
const SAMPLES: usize = 240;

#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub metres: f64,
    pub climb_m: f64,
    pub water_m: f64,
    /// Metres of rise that are walls: they ask for steps to be cut or a jetpack.
    pub walls_m: f64,
    pub seconds: f64,
    /// What is left on arrival, 0..100, starting from now.
    pub battery: f64,
    pub oxygen: f64,
    pub hunger: f64,
    pub dose_msv: f64,
    pub dark: bool,
    pub path: Vec<DVec3>,
}

impl Route {
    /// First thing that would go wrong, worst first.
    pub fn risk(&self) -> Option<&'static str> {
        match () {
            _ if self.oxygen < 5.0 => Some("o oxigênio não chega"),
            _ if self.battery < 5.0 => Some("a bateria do traje não chega"),
            _ if self.dose_msv > 300.0 => Some("a dose de radiação passa do limite"),
            _ if self.hunger < 10.0 => Some("leve comida: chega com fome"),
            _ if self.walls_m > 6.0 => Some("há paredões no caminho"),
            _ if self.water_m > 60.0 => Some("atravessa água funda ou longa"),
            _ if self.dark => Some("chega no escuro"),
            _ => None,
        }
    }
}

/// The ways found to one place, the shortest first.
#[derive(Clone, Debug)]
pub struct Plan {
    pub planet: u64,
    pub to: DVec3,
    pub title: String,
    pub ways: Vec<Route>,
    /// The one being followed.
    pub chosen: Option<usize>,
}

impl Game {
    /// Finds ways to `to`: straight, and the bowed one that saves most time
    /// or water when there is one worth the turn.
    pub fn plan_route(&mut self, to: DVec3, title: String) -> Result<(), String> {
        let from = self.position();
        let far = from.normalize().angle_between(to.normalize()) * self.planet.radius_m;
        if far > FAR_M {
            return Err(format!("{title}: {:.0} km é longe demais a pé. Use “Pousar aqui” e vá de nave.", far / 1000.0));
        }
        let straight = self.way(from, to, 0.0);
        let pain = |r: &Route| r.seconds + r.water_m * 2.0 + r.walls_m * 10.0;
        let other = [-0.45, -0.25, -0.12, 0.12, 0.25, 0.45].map(|bow| self.way(from, to, bow)).into_iter().min_by(|a, b| pain(a).total_cmp(&pain(b)));
        let mut ways = vec![straight];
        ways.extend(other.filter(|o| pain(o) < pain(&ways[0]) * 0.85));
        self.route = Some(Plan { planet: self.planet.seed, to, title, ways, chosen: None });
        Ok(())
    }

    /// One way, bowed to a side by `bow` of its length.
    fn way(&self, from: DVec3, to: DVec3, bow: f64) -> Route {
        let radius = self.planet.radius_m;
        let (a, b) = (from.normalize(), to.normalize());
        let side = a.cross(b).normalize_or_zero();
        let span = a.angle_between(b);
        let steps = ((span * radius / 6.0).ceil() as usize).clamp(1, SAMPLES);
        let mut path: Vec<DVec3> = Vec::with_capacity(steps + 1);
        let (mut metres, mut climb_m, mut water_m, mut walls_m, mut seconds) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for i in 0..=steps {
            let f = i as f64 / steps as f64;
            let d = (a.lerp(b, f) + side * (span * bow * (f * std::f64::consts::PI).sin())).normalize();
            let wet = self.generator.liquid_over(to_core(d), radius).is_some();
            let ground = self.generator.surface_radius(to_core(d), radius);
            let height = if wet { radius + self.generator.sea().map_or(0.0, |s| s.1) } else { ground }.max(ground);
            let here = d * height;
            if let Some(before) = path.last() {
                let run = before.normalize().angle_between(d) * radius;
                let rise = height - before.length();
                metres += run;
                climb_m += rise.max(0.0);
                let wall = (rise - run * STAIR).max(0.0);
                walls_m += wall;
                seconds += run / WALK_M_S * if wet { 1.0 / SWIM } else { 1.0 } + (rise.max(0.0) - wall) * 0.15 + wall * 2.5;
                if wet {
                    water_m += run;
                }
            }
            path.push(here);
        }
        self.spend(Route { metres, climb_m, water_m, walls_m, seconds, battery: 0.0, oxygen: 0.0, hunger: 0.0, dose_msv: 0.0, dark: false, path })
    }

    /// Runs the suit's own rules at a few points of the way, each at the hour
    /// it would be reached.
    fn spend(&self, mut route: Route) -> Route {
        const LOOKS: usize = 12;
        const TICK: f64 = 0.05;
        let env = &self.environment;
        let load = self.inventory.weight_kg() / self.inventory.capacity_kg;
        let (mut battery, mut oxygen, mut dose) = (0.0, 0.0, 0.0);
        let mut light = 1.0;
        for k in 0..LOOKS {
            let f = (k as f64 + 0.5) / LOOKS as f64;
            let at = route.path[(f * (route.path.len() - 1) as f64) as usize];
            let mut then = env.clone();
            // From the middle, so that neither end of the scale hides the rate.
            (then.battery, then.oxygen, then.dose_msv) = (50.0, 50.0, 0.0);
            then.time_s = env.time_s + f * route.seconds;
            (then.refuge_k, then.liquid_dps) = (None, 0.0);
            let day = then.time_s / then.day_period_s().max(1.0);
            let base = crate::universe::climate_v10::ambient_k(self.planet.seed, self.planet.atmosphere().surface_temperature_k, at, self.planet.radius_m, day);
            then.tick(TICK, at.to_array(), load, base, true);
            battery += then.battery - 50.0;
            oxygen += then.oxygen - 50.0;
            dose += then.dose_msv;
            light = then.daylight;
        }
        let over = route.seconds / TICK / LOOKS as f64;
        let creative = self.inventory.creative;
        let left = |now: f64, change: f64| if creative { now } else { (now + change * over).clamp(0.0, 100.0) };
        let saved = self.progress.research_battery_factor();
        route.battery = left(env.battery, if battery < 0.0 { battery * saved } else { battery });
        route.oxygen = left(env.oxygen, oxygen);
        route.dose_msv = if creative { 0.0 } else { env.dose_msv + dose * over };
        let (mut hunger, mut health) = (self.hunger, 100.0);
        if !creative {
            crate::simulation::nutrition::tick(&mut hunger, &mut health, route.seconds, true, false, false, self.progress.hunger_factor() * self.difficulty.factor(), false);
        }
        route.hunger = hunger;
        route.dark = light < 0.1;
        route
    }

    /// Where the followed way goes on from here, some way ahead.
    pub fn route_ahead(&self) -> Option<DVec3> {
        let plan = self.route.as_ref().filter(|p| p.planet == self.planet.seed)?;
        let path = &plan.ways.get(plan.chosen?)?.path;
        let me = self.position();
        let nearest = (0..path.len()).min_by(|a, b| path[*a].distance_squared(me).total_cmp(&path[*b].distance_squared(me)))?;
        path[nearest..].iter().find(|p| p.distance(me) > 60.0).or(path.last()).copied()
    }

    /// Arrived, or on another world: the way is done.
    pub(super) fn tick_route(&mut self) {
        let done = self.route.as_ref().is_some_and(|p| p.planet != self.planet.seed || p.chosen.is_some() && self.position().distance(p.to) < 12.0);
        if done {
            self.route = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::planet::Planet;

    fn walker() -> Game {
        let mut g = Game::new(Planet::generate(12, 0), 5);
        g.mode = crate::game::Mode::Foot;
        g.inventory.creative = false;
        g.inventory.slots.fill(Default::default());
        let d = g.dry_ground(DVec3::new(0.3, 0.2, 1.0).normalize());
        g.astronaut = d * (g.generator.surface_radius(to_core(d), g.planet.radius_m) + 1.8);
        g
    }

    fn off(g: &Game, metres: f64) -> DVec3 {
        let up = g.astronaut.normalize();
        (up + up.any_orthonormal_vector() * (metres / g.planet.radius_m)).normalize() * g.planet.radius_m
    }

    /// The forecast against the suit really worn for that long.
    #[test]
    fn what_the_way_costs_is_what_the_suit_spends() {
        let mut g = walker();
        let to = off(&g, 1500.0);
        g.plan_route(to, "teste".into()).unwrap();
        let way = g.route.as_ref().unwrap().ways[0].clone();
        assert!((way.metres - 1500.0).abs() < 60.0 && way.seconds > 1500.0 / WALK_M_S - 5.0, "{way:?}");
        let mut env = g.environment.clone();
        let mut t = 0.0;
        while t < way.seconds {
            let at = way.path[(t / way.seconds * (way.path.len() - 1) as f64) as usize];
            let day = env.time_s / env.day_period_s().max(1.0);
            let base = crate::universe::climate_v10::ambient_k(g.planet.seed, g.planet.atmosphere().surface_temperature_k, at, g.planet.radius_m, day);
            env.tick(0.05, at.to_array(), 0.0, base, true);
            t += 0.05;
        }
        assert!((env.oxygen - way.oxygen).abs() < 2.0, "{} vs {}", env.oxygen, way.oxygen);
        assert!((env.battery - way.battery).abs() < 6.0, "{} vs {}", env.battery, way.battery);
    }

    #[test]
    fn a_far_place_is_for_the_ship_and_the_way_ends_on_arrival() {
        let mut g = walker();
        let far = off(&g, 90_000.0);
        assert!(g.plan_route(far, "longe".into()).unwrap_err().contains("nave"));
        let to = off(&g, 400.0);
        g.plan_route(to, "perto".into()).unwrap();
        assert_eq!(g.route_ahead(), None, "nothing is followed before it is chosen");
        g.route.as_mut().unwrap().chosen = Some(0);
        let ahead = g.route_ahead().unwrap();
        assert!(ahead.distance(g.astronaut) > 50.0 && ahead.distance(g.route.as_ref().unwrap().to) < 400.0);
        g.astronaut = to;
        g.tick_route();
        assert!(g.route.is_none());
    }

    /// Bowed ways are only offered when they spare something.
    #[test]
    fn the_second_way_is_better_at_something() {
        let mut offered = 0;
        for k in 0..12 {
            let mut g = walker();
            let up = g.astronaut.normalize();
            let side = up.any_orthonormal_vector();
            let turn = f64::from(k) * std::f64::consts::TAU / 12.0;
            let to = (up + (side * turn.cos() + up.cross(side) * turn.sin()) * (3000.0 / g.planet.radius_m)).normalize() * g.planet.radius_m;
            g.plan_route(to, "x".into()).unwrap();
            let ways = &g.route.as_ref().unwrap().ways;
            if let [a, b] = &ways[..] {
                offered += 1;
                assert!(b.metres >= a.metres && (b.seconds < a.seconds || b.water_m < a.water_m || b.walls_m < a.walls_m), "{a:?} {b:?}");
            }
        }
        eprintln!("{offered} of 12 with a second way");
    }
}
