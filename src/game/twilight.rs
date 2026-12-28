//! Life on a world locked by the tide: where the astronaut stands between the
//! two faces, the way back to the belt and what Vesper says about it.
use super::*;
use crate::{
    universe::{twilight::{self, Zone}, v10::frame},
    vesper::Mood,
};

const CROSSING_XP: u32 = 40;

/// Whole number with dots between thousands, as the game writes it.
fn km(metres: f64) -> String {
    let n = (metres / 1000.0).round() as u64;
    if n >= 1000 { format!("{}.{:03} km", n / 1000, n % 1000) } else { format!("{n} km") }
}

impl Game {
    fn twilight_air(&self) -> f64 {
        twilight::air_k(self.planet.seed, self.astronaut)
    }

    /// Says when the astronaut crosses into another part of a locked world.
    pub(super) fn tick_twilight(&mut self) {
        let seed = self.planet.seed;
        if self.mode != Mode::Foot || !twilight::locked(seed) {
            return;
        }
        let zone = twilight::zone(self.twilight_air());
        let before = self.twilight_zone.replace((seed, zone));
        if before == Some((seed, zone)) {
            return;
        }
        let first = matches!(zone, Zone::Day | Zone::Night) && self.awakened_ruins.insert(crate::core::seed::mix64(seed ^ 0x5457_5a00 ^ zone as u64));
        let text = match (before.is_some_and(|b| b.0 == seed), zone) {
            (false, Zone::Belt) => "Este planeta mostra sempre a mesma face para a estrela. Aqui, na faixa de crepúsculo, o Sol nunca sai do horizonte.",
            (_, Zone::Belt) => "De volta à faixa de crepúsculo: água líquida e ar suportável.",
            (_, Zone::Warm) => "O Sol está mais alto e os rios secaram. Adiante fica o lado do dia.",
            (_, Zone::Cold) => "O Sol sumiu atrás do horizonte. Adiante a água congela.",
            (_, Zone::Day) => "Lado do dia. O Sol nunca se põe, os mares viraram sal e o calor só aumenta na direção dele.",
            (_, Zone::Night) => "Lado da noite. Aqui nunca amanhece, e há mar embaixo do gelo.",
        };
        let mut text = text.to_string();
        if first {
            self.progress.xp += CROSSING_XP;
            text += &format!(" +{CROSSING_XP} XP pela travessia.");
        }
        self.vesper.announce("twilight_zone", if matches!(zone, Zone::Day | Zone::Night) { Mood::Warn } else { Mood::Info }, text);
    }

    /// Lines about a locked world for the field guide; `None` elsewhere.
    pub fn twilight_reading(&self) -> Option<Vec<String>> {
        let seed = self.planet.seed;
        if !twilight::locked(seed) {
            return None;
        }
        let zone = twilight::zone(self.twilight_air());
        let sun = self.environment.sun_elevation(self.astronaut.to_array()).clamp(-1.0, 1.0).asin().to_degrees();
        let mut lines = vec![format!(
            "Você está: {} · Sol {:.0}° {} do horizonte",
            zone.label(),
            sun.abs(),
            if sun < 0.0 { "abaixo" } else { "acima" }
        )];
        lines.push(match twilight::way_to(seed, self.planet.radius_m, self.astronaut, Zone::Belt) {
            Some((_, m, toward)) => format!("Faixa de crepúsculo: {} {}", km(m), if toward { "na direção do Sol" } else { "de costas para o Sol" }),
            None => {
                let far = |z| twilight::way_to(seed, self.planet.radius_m, self.astronaut, z).map_or("longe".into(), |w| km(w.1));
                format!("Lado do dia a {}, na direção do Sol; lado da noite a {}, de costas para ele", far(Zone::Day), far(Zone::Night))
            }
        });
        let up = self.astronaut.normalize_or_zero();
        let (east, north) = frame(up);
        let to = twilight::wind(seed, up);
        const POINTS: [&str; 8] = ["norte", "nordeste", "leste", "sudeste", "sul", "sudoeste", "oeste", "noroeste"];
        let way = to.dot(east).atan2(to.dot(north)).to_degrees().rem_euclid(360.0);
        lines.push(format!("O Sol fica a {} e o vento frio sopra para lá", POINTS[(way / 45.0).round() as usize % 8]));
        Some(lines)
    }

    /// `/tp crepusculo | dia | noite` on a locked world.
    pub fn visit_twilight(&mut self, goal: Zone) -> String {
        let (seed, radius) = (self.planet.seed, self.planet.radius_m);
        if !twilight::locked(seed) {
            return "Este planeta gira como os outros. Procure um Mundo de Crepúsculo Eterno (só em universos v17 ou mais novos).".into();
        }
        let Some((dir, _, _)) = twilight::way_to(seed, radius, self.astronaut, goal) else {
            return format!("Você já está: {}.", goal.label());
        };
        // Well inside the zone, not on its edge, and on solid ground.
        let on = twilight::wind(seed, dir) * if goal > Zone::Belt || goal == Zone::Belt && twilight::zone(self.twilight_air()) < goal { 1.0 } else { -1.0 };
        let deep = |k: i32| (dir * (f64::from(k) * 0.002).cos() + on * (f64::from(k) * 0.002).sin()).normalize();
        let dir = match goal {
            // The middle of the belt, where the star sits on the horizon.
            Zone::Belt => (0..200).map(deep).find(|d| (285.0..292.0).contains(&twilight::air_k(seed, *d))).unwrap_or(dir),
            _ => deep(60),
        };
        let dir = crate::travel::dry_landing(&self.generator, radius, dir).map_or(dir, |d| d.0);
        self.astronaut = dir * (self.generator.surface_radius(to_core(dir), radius) + 2.0);
        self.foot_velocity = DVec3::ZERO;
        format!("Teleportado: {}.", goal.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation, star_system::StarSystem};

    fn game() -> Game {
        let world = (0..400_u64)
            .flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5457), formation::V17, true).planets)
            .find(|p| twilight::locked(p.seed))
            .unwrap();
        let mut g = Game::new(world, 7);
        g.mode = Mode::Foot;
        g
    }

    #[test]
    fn the_sun_never_leaves_the_belt_nor_reaches_the_night_side() {
        let mut g = game();
        for goal in [Zone::Day, Zone::Night, Zone::Belt] {
            g.visit_twilight(goal);
            assert_eq!(twilight::zone(g.twilight_air()), goal);
            let at = g.astronaut.to_array();
            let heights: Vec<f64> = (0..48).map(|k| { g.environment.set_day_fraction(f64::from(k) / 48.0, at); g.environment.sun_elevation(at) }).collect();
            let (lo, hi) = (heights.iter().copied().fold(1.0, f64::min), heights.iter().copied().fold(-1.0, f64::max));
            assert!(hi - lo < 0.08, "the sun moved from {lo} to {hi}");
            match goal {
                Zone::Day => assert!(lo > 0.1),
                Zone::Night => assert!(hi < -0.02),
                _ => assert!(lo > -0.25 && hi < 0.25),
            }
        }
    }

    #[test]
    fn heat_and_cold_hurt_away_from_the_belt() {
        let mut g = game();
        let mut feel = |goal| {
            if goal == Zone::Belt { g.astronaut = DVec3::X * g.planet.radius_m } else { g.visit_twilight(goal); }
            let (p, seed, r) = (g.astronaut, g.planet.seed, g.planet.radius_m);
            let k = crate::universe::climate_v10::ambient_k(seed, g.planet.atmosphere().surface_temperature_k, p, r, 0.0);
            g.environment.tick(0.05, p.to_array(), 0.0, k, true);
            (g.environment.temperature_k, g.environment.hazards)
        };
        let (day, night, belt) = (feel(Zone::Day), feel(Zone::Night), feel(Zone::Belt));
        println!("DAY {day:?} NIGHT {night:?} BELT {belt:?}");
        assert!(day.0 > 335.0 && day.1[0] >= 1);
        assert!(night.0 < 245.0 && night.1[1] >= 1);
        assert!((255.0..312.0).contains(&belt.0) && belt.1[0] == 0 && belt.1[1] == 0);
    }

    #[test]
    fn crossing_is_told_once_per_zone_and_rewarded_once() {
        let mut g = game();
        let xp = g.progress.xp;
        for _ in 0..2 {
            for goal in [Zone::Day, Zone::Night] {
                g.visit_twilight(goal);
                g.tick_twilight();
                g.tick_twilight();
            }
        }
        assert_eq!(g.progress.xp, xp + 2 * CROSSING_XP);
        assert!(g.twilight_reading().unwrap()[1].contains("na direção do Sol"));
    }

    #[test]
    fn rest_follows_the_rocking_of_the_sun() {
        let mut g = game();
        g.astronaut = DVec3::X * (g.generator.surface_radius(to_core(DVec3::X), g.planet.radius_m) + 1.0);
        let at = g.astronaut.to_array();
        g.environment.set_day_fraction(0.1, at);
        assert!(!g.environment.resting_time(0.25));
        g.environment.set_day_fraction(0.4, at);
        assert!(g.environment.resting_time(0.25));
        let before = g.environment.time_s;
        assert!(g.use_sleeping_bag());
        let slept = (g.environment.time_s - before) / g.environment.day_period_s();
        assert!((0.2..0.5).contains(&slept), "slept {slept} of a day");
        assert!(!g.environment.resting_time(0.25), "one night of rest per day");
    }
}
