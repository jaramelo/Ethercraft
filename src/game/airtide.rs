//! The tide of the air around the player (see `universe::airtide`): what the
//! wind carries, what the barometer says and when the next strong wind comes.
use super::*;
use crate::{
    universe::airtide::{point, Tide, STRONG},
    vesper::Mood,
};

/// Fall of the pressure, share per day, that wakes the fish.
const FALLS: f64 = 0.2;
/// The next wind is looked for this far ahead, in this many steps a day.
pub(super) const AHEAD_DAYS: f64 = 1.5;
const STEPS: f64 = 120.0;

/// The air as it was at the last look.
#[derive(Default)]
pub struct Air {
    pub tide: Tide,
    /// All the wind here: the tide over the steady one of the belt.
    pub wind: DVec3,
    /// Change of the pressure, share of the mean per day.
    pub trend: f64,
    /// The astronaut stands under the open sky.
    pub open: bool,
    /// What the page of the expedition says.
    pub lines: Vec<String>,
    round: f64,
}

impl Air {
    /// The wind that reaches the astronaut and carries the smell away.
    pub fn felt(&self) -> DVec3 {
        if self.open { self.wind } else { DVec3::ZERO }
    }
    pub fn strong(&self) -> bool {
        self.wind.length() >= STRONG
    }
    pub fn falling(&self) -> bool {
        self.trend < -FALLS
    }
}

fn blows(strength: f64) -> &'static str {
    match strength {
        s if s < 0.15 => "Ar parado",
        s if s < 0.35 => "Brisa",
        s if s < STRONG => "Vento moderado",
        s if s < 1.0 => "Vento forte",
        _ => "Ventania",
    }
}

impl Game {
    pub(super) fn tick_airtide(&mut self, dt: f64) {
        self.air.round -= dt;
        if self.air.round <= 0.0 {
            self.air.round = 0.5;
            let (at, now) = (self.astronaut, self.environment.time_s);
            let open = self.mode == Mode::Foot && self.eye_liquid.is_none() && at.length() > self.generator.surface_radius(to_core(at), self.planet.radius_m) - 3.0;
            let tide = self.environment.air_tide(at, now);
            self.air = Air { tide, wind: self.environment.wind_at(at, now), trend: self.pressure_trend(at, now), open, lines: self.air_lines(at), round: 0.5 };
        }
        self.biosphere.wind = self.air.felt();
        let winded = std::mem::take(&mut self.biosphere.winded);
        if !self.air.open || self.vesper.current.is_some() || !self.air.strong() {
            return;
        }
        let to = point(self.astronaut, self.air.wind);
        if self.seen_changes.insert(crate::core::seed::mix64(self.planet.seed ^ 0x4149_5254)) {
            self.vesper.announce("air_tide", Mood::Info, format!("O gigante que este mundo orbita puxa o ar como puxaria um mar: duas vezes por dia o vento acorda, e agora sopra para {to}."));
        } else if winded && self.seen_changes.insert(crate::core::seed::mix64(self.planet.seed ^ 0x5343_4e54)) {
            self.vesper.announce("scent", Mood::Info, format!("Eles sentiram o seu cheiro de longe. O vento sopra para {to}: chegue pelo outro lado e só vão notar você bem de perto."));
        }
    }

    fn pressure_trend(&self, at: DVec3, time_s: f64) -> f64 {
        let step = 0.01;
        (self.environment.air_tide(at, time_s + step * self.environment.day_period_s()).press - self.environment.air_tide(at, time_s).press) / step
    }

    /// Time and wind of the next strong peak of the tide over a place.
    pub(crate) fn next_wind(&self, at: DVec3, from: f64, days: f64) -> Option<(f64, DVec3)> {
        let step = self.environment.day_period_s() / STEPS;
        let wind = |i: i32| self.environment.wind_at(at, from + f64::from(i) * step);
        (1..(days * STEPS) as i32).find_map(|i| {
            let now = wind(i);
            let s = now.length();
            (s >= STRONG && s >= wind(i - 1).length() && s > wind(i + 1).length()).then(|| (from + f64::from(i) * step, now))
        })
    }

    /// What the instruments say of the air over a place; none without air.
    pub(crate) fn air_lines(&self, at: DVec3) -> Vec<String> {
        let now = self.environment.time_s;
        if self.environment.airless || !crate::universe::formation::v10(self.planet.seed) {
            return Vec::new();
        }
        let atm = self.planet.atmosphere().surface_pressure_pa / 101_325.0 * (1.0 + self.environment.air_tide(at, now).press);
        let trend = match self.pressure_trend(at, now) {
            t if t > 0.03 => "subindo",
            t if t < -0.03 => "caindo",
            _ => "estável",
        };
        let wind = self.environment.wind_at(at, now);
        let mut lines = vec![format!("Pressão {atm:.3} atm, {trend}").replace('.', ",")];
        let strength = wind.length();
        lines.push(if strength < 0.15 { blows(strength).into() } else { format!("{} soprando para {}", blows(strength), point(at, wind)) });
        lines.push(match self.next_wind(at, now, AHEAD_DAYS) {
            Some((when, wind)) => format!("Próximo pico de vento em {}, para {}", super::sensors::minutes(when - now), point(at, wind)),
            None if self.environment.giant => "Sem vento forte no próximo dia".into(),
            None => "Só brisas: nenhum gigante puxa o ar deste mundo".into(),
        });
        lines
    }

    /// `/ceu vento`: a little before the next strong wind.
    pub(super) fn day_of_wind(&self) -> Option<f64> {
        let day = self.environment.day_period_s();
        self.next_wind(self.astronaut, self.environment.time_s + 0.05 * day, 30.0).map(|w| w.0 / day - 0.03)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{navigation::MothershipNavigationController, universe::planet::Planet};

    /// On foot on a world that passes the test.
    fn on(test: impl Fn(&Planet) -> bool) -> Game {
        for seed in 0..80 {
            let nav = MothershipNavigationController::new(seed);
            let Some(i) = nav.planets().iter().position(|p| p.landable() && !crate::universe::twilight::locked(p.seed) && !crate::universe::space_v10::is_rogue(p.seed) && test(p)) else { continue };
            let mut g = Game::new(nav.planets()[i].clone(), seed);
            g.travel_planet(i).unwrap();
            g.mode = Mode::Foot;
            g.astronaut = DVec3::X * (g.generator.surface_radius(to_core(DVec3::X), g.planet.radius_m) + 1.0);
            (g.environment.moon, g.environment.giant) = (g.has_moon(), g.is_moon());
            g.vesper.current = None;
            return g;
        }
        panic!("no such world");
    }
    fn airy(p: &Planet) -> bool {
        p.atmosphere().surface_pressure_pa > 20_000.0
    }
    fn strongest(g: &Game) -> f64 {
        let day = g.environment.day_period_s();
        (0..2000).map(|i| g.environment.wind_at(g.astronaut, f64::from(i) / 100.0 * day).length()).fold(0.0, f64::max)
    }

    #[test]
    fn a_giant_raises_strong_winds_and_a_planet_alone_only_breezes() {
        let mut g = on(|p| p.is_moon() && airy(p));
        assert!(strongest(&g) > STRONG, "{}", strongest(&g));
        let (when, wind) = g.next_wind(g.astronaut, g.environment.time_s, 30.0).expect("a windy hour within thirty days");
        assert!(when > g.environment.time_s && wind.dot(g.astronaut.normalize()).abs() < 1e-6);
        // The clock of `/ceu vento` stops just before it.
        let said = g.await_sky("vento");
        assert!(said.contains("andou"), "{said}");
        let left = g.next_wind(g.astronaut, g.environment.time_s, 1.0).unwrap().0 - g.environment.time_s;
        assert!(left < 0.06 * g.environment.day_period_s(), "{left}");
        g.environment.time_s += left;
        g.tick_airtide(1.0);
        assert!(g.air.strong() && g.biosphere.wind == g.air.wind && g.senses().wind == g.air.wind);
        assert!(g.vesper.current.as_ref().is_some_and(|l| l.text.contains("gigante")));
        assert!(g.air.lines.len() == 3 && g.air.lines[1].contains("soprando"), "{:?}", g.air.lines);
        // Under the ground no wind arrives.
        g.astronaut -= g.astronaut.normalize() * 12.0;
        g.tick_airtide(1.0);
        assert!(g.air.strong() && g.senses().wind == DVec3::ZERO);

        let mut g = on(|p| !p.is_moon() && airy(p));
        assert!((0.1..STRONG).contains(&strongest(&g)), "{}", strongest(&g));
        assert!(g.next_wind(g.astronaut, 0.0, 30.0).is_none() && !g.await_sky("vento").contains("andou"));
        g.tick_airtide(1.0);
        assert!(g.air.lines[2].contains("brisas"), "{:?}", g.air.lines);
    }

    #[test]
    fn the_pressure_swings_a_little_and_never_where_there_is_no_air() {
        let g = on(|p| p.is_moon() && airy(p));
        let day = g.environment.day_period_s();
        let press: Vec<f64> = (0..6000).map(|i| g.environment.air_tide(g.astronaut, f64::from(i) / 100.0 * day).press).collect();
        let (low, high) = press.iter().fold((0.0_f64, 0.0_f64), |(a, b), p| (a.min(*p), b.max(*p)));
        // Strong wind is an hour of the day, not the weather of every hour.
        let strong = (0..6000).filter(|i| g.environment.wind_at(g.astronaut, f64::from(*i) / 100.0 * day).length() >= STRONG).count();
        println!("strong {strong} of 6000, pressure {low:.3} to {high:.3}");
        assert!((300..3000).contains(&strong), "{strong}");
        assert!(low > -0.06 && high < 0.12 && high - low > 0.03, "{low} {high}");
        assert!(press.windows(2).all(|w| (w[0] - w[1]).abs() < 0.02), "it never jumps");
        let mut g = on(|p| p.atmosphere().surface_pressure_pa < 100.0);
        g.environment.airless = true;
        g.tick_airtide(1.0);
        assert!(g.air.lines.is_empty() && g.air.wind == DVec3::ZERO && g.air.tide == Tide::default());
    }
}
