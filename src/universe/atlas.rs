//! Worldgen v10 · atlas. Generated place names kept unique across a universe,
//! named and dated rock strata per planet, and the astronomical calendar
//! (eclipses, giant moons, meteor showers, seasonal auroras) the dossier
//! announces ahead of time.
use super::v10::{on, unit, Feature};
use crate::core::seed::mix64;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

// —— toponymy ——

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PlaceKind {
    River,
    Mountain,
    Sea,
    Lake,
    Canyon,
    Volcano,
    Plateau,
    Stratum,
}

impl PlaceKind {
    pub const fn prefix(self) -> &'static str {
        match self {
            PlaceKind::River => "Rio",
            PlaceKind::Mountain => "Monte",
            PlaceKind::Sea => "Mar de",
            PlaceKind::Lake => "Lago",
            PlaceKind::Canyon => "Cânion",
            PlaceKind::Volcano => "Vulcão",
            PlaceKind::Plateau => "Planalto",
            PlaceKind::Stratum => "Formação",
        }
    }
}

const ONSETS: [&str; 16] = ["k", "v", "t", "r", "m", "s", "l", "n", "d", "b", "g", "th", "z", "p", "h", "c"];
const VOWELS: [&str; 6] = ["a", "e", "i", "o", "u", "ae"];
const CODAS: [&str; 6] = ["", "n", "r", "l", "s", "th"];

/// Deterministic proper name of a feature id (2–3 syllables).
pub fn base_name(id: u64) -> String {
    let h = mix64(id ^ 0x544f_504f);
    let syllables = 2 + (h % 2) as usize;
    let mut s = String::new();
    for i in 0..syllables {
        let k = h >> (4 + i * 11);
        s.push_str(ONSETS[(k & 15) as usize]);
        s.push_str(VOWELS[((k >> 4) % 6) as usize]);
        if i + 1 == syllables {
            s.push_str(CODAS[((k >> 7) % 6) as usize]);
        }
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn roman(mut n: usize) -> String {
    const T: [(usize, &str); 9] = [(100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut s = String::new();
    for (v, r) in T {
        while n >= v {
            s.push_str(r);
            n -= v;
        }
    }
    s
}

/// Universe-wide gazetteer: every named feature gets a name no other feature
/// in the universe has. Saved with the dossier, so names survive reloads.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gazetteer {
    pub entries: Vec<(u64, PlaceKind, String)>,
    #[serde(skip)]
    taken: HashSet<String>,
}

impl Gazetteer {
    fn rebuild(&mut self) {
        if self.taken.len() != self.entries.len() {
            self.taken = self.entries.iter().map(|e| e.2.clone()).collect();
        }
    }

    /// Name of feature `id`; stable once given.
    pub fn name(&mut self, id: u64, kind: PlaceKind) -> String {
        if let Some(e) = self.entries.iter().find(|e| e.0 == id && e.1 == kind) {
            return e.2.clone();
        }
        self.rebuild();
        let base = format!("{} {}", kind.prefix(), base_name(id ^ kind as u64));
        let mut name = base.clone();
        let mut n = 2;
        while self.taken.contains(&name) {
            name = format!("{base} {}", roman(n));
            n += 1;
        }
        self.taken.insert(name.clone());
        self.entries.push((id, kind, name.clone()));
        name
    }
}

/// Stable id of a feature on a planet (kind + index along its lattice).
pub fn feature_id(planet_seed: u64, kind: PlaceKind, index: u64) -> u64 {
    mix64(planet_seed ^ (kind as u64) << 56 ^ index)
}

// —— strata ——

#[derive(Clone, Debug, PartialEq)]
pub struct Stratum {
    pub name: String,
    /// Age of the base of the layer, millions of years.
    pub age_ma: f64,
    /// Depth of the base below the surface, metres.
    pub base_m: f64,
    pub block: u16,
}

pub fn strata(seed: u64, gazetteer: &mut Gazetteer) -> Vec<Stratum> {
    if !on(seed, Feature::Atlas) {
        return Vec::new();
    }
    use super::geology::*;
    let rocks = [SANDSTONE, SHALE, LIMESTONE, GYPSUM, RHYOLITE, ANDESITE, SCHIST, GNEISS, MARBLE, GRANITE];
    let n = 6 + (mix64(seed ^ 0x5354_5241) % 4) as usize;
    let mut age = 0.0;
    let mut depth = 0.0;
    (0..n)
        .map(|i| {
            age += 20.0 + unit(seed, 0x4147_45 + i as u64) * 380.0;
            depth += 3.0 + unit(seed, 0x4445_50 + i as u64) * 9.0;
            // Deeper layers draw from the metamorphic end of the list.
            let pick = (i * rocks.len() / n + (mix64(seed ^ i as u64) % 2) as usize).min(rocks.len() - 1);
            Stratum {
                name: gazetteer.name(feature_id(seed, PlaceKind::Stratum, i as u64), PlaceKind::Stratum),
                age_ma: age.round(),
                base_m: depth,
                block: rocks[pick],
            }
        })
        .collect()
}

/// Rock of the stratum exposed at `altitude_m` on a cliff, without names
/// (cheap enough per column). Bands repeat every full stack, so tall walls
/// keep showing colour.
pub fn stratum_block(seed: u64, altitude_m: f64) -> u16 {
    use super::geology::*;
    let rocks = [SANDSTONE, SHALE, LIMESTONE, GYPSUM, RHYOLITE, ANDESITE, SCHIST, GNEISS, MARBLE, GRANITE];
    let n = 6 + (mix64(seed ^ 0x5354_5241) % 4) as usize;
    let mut bases = [0.0f64; 9];
    let mut depth = 0.0;
    for (i, b) in bases.iter_mut().enumerate().take(n) {
        depth += 3.0 + unit(seed, 0x4445_50 + i as u64) * 9.0;
        *b = depth;
    }
    let d = altitude_m.rem_euclid(depth);
    let i = bases[..n].iter().position(|b| d <= *b).unwrap_or(n - 1);
    let pick = (i * rocks.len() / n + (mix64(seed ^ i as u64) % 2) as usize).min(rocks.len() - 1);
    rocks[pick]
}

pub fn stratum_at(strata: &[Stratum], depth_m: f64) -> Option<&Stratum> {
    strata.iter().find(|s| depth_m <= s.base_m)
}

// —— astronomical calendar ——

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkyEvent {
    Eclipse,
    GiantMoon,
    MeteorShower,
    Aurora,
}

impl SkyEvent {
    pub const fn label(self) -> &'static str {
        match self {
            SkyEvent::Eclipse => "eclipse",
            SkyEvent::GiantMoon => "lua gigante",
            SkyEvent::MeteorShower => "chuva de meteoros",
            SkyEvent::Aurora => "aurora sazonal",
        }
    }
}

/// Orbit of the brightest moon in game days, if the world has one. Far from
/// any star no light shows it, and there is no sun for it to cover.
pub fn moon_period(seed: u64, has_moon: bool) -> Option<f64> {
    (has_moon && !super::space_v10::is_rogue(seed)).then(|| 3.0 + unit(seed, 0x4d4f_4f4e) * 9.0)
}

/// Whether `event` happens on integer game day `day`. This is the one rule
/// both the sky and the calendar read, so a prediction is always right.
pub fn happens(seed: u64, has_moon: bool, magnetic: bool, event: SkyEvent, day: i64) -> bool {
    if !on(seed, Feature::Atlas) {
        return false;
    }
    let d = day as f64;
    match event {
        SkyEvent::Eclipse => moon_period(seed, has_moon).is_some_and(|p| {
            // New moon on this day and the node lines up (every k-th orbit).
            let orbit = (d / p).floor();
            let new_moon = (d / p).fract() < 1.0 / p;
            let nodes = 2 + (mix64(seed ^ 0x4e4f_4445) % 4) as i64;
            new_moon && (orbit as i64).rem_euclid(nodes) == 0
        }),
        SkyEvent::GiantMoon => moon_period(seed, has_moon).is_some_and(|p| {
            let full = ((d / p) - 0.5).rem_euclid(1.0) < 1.0 / p;
            let perigee = (d / (p * 1.13)).fract() < 0.18;
            full && perigee
        }),
        SkyEvent::MeteorShower => {
            let year = super::climate_v10::year_days(seed);
            let at = unit(seed, 0x4d45_5445) * year;
            (d - at).rem_euclid(year) < 1.0
        }
        SkyEvent::Aurora => {
            magnetic && super::climate_v10::seasons(seed) == 4 && {
                // Equinoxes: a quarter and three quarters of the year.
                let year = super::climate_v10::year_days(seed);
                let phase = d.rem_euclid(year) / year;
                (phase - 0.25).abs() < 0.04 || (phase - 0.75).abs() < 0.04
            }
        }
    }
}

/// Events from `from_day` (inclusive) over the next `days`, in order.
pub fn calendar(seed: u64, has_moon: bool, magnetic: bool, from_day: i64, days: i64) -> Vec<(i64, SkyEvent)> {
    let mut out = Vec::new();
    for day in from_day..from_day + days {
        for e in [SkyEvent::Eclipse, SkyEvent::GiantMoon, SkyEvent::MeteorShower, SkyEvent::Aurora] {
            if happens(seed, has_moon, magnetic, e, day) {
                out.push((day, e));
            }
        }
    }
    out
}

#[cfg(test)]
/// Notice line for the next event within `lead` days, e.g. "eclipse em 3 dias".
pub fn upcoming(seed: u64, has_moon: bool, magnetic: bool, today: i64, lead: i64) -> Option<String> {
    calendar(seed, has_moon, magnetic, today + 1, lead)
        .first()
        .map(|(d, e)| format!("{} em {} dia{}", e.label(), d - today, if d - today == 1 { "" } else { "s" }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation, star_system::StarSystem};

    fn v10_seeds(n: u64) -> Vec<u64> {
        (0..n).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0xa7), formation::V10, false).planets).map(|p| p.seed).collect()
    }

    #[test]
    fn place_names_are_unique_across_a_universe() {
        let mut g = Gazetteer::default();
        let mut seen = HashSet::new();
        for seed in v10_seeds(40) {
            for kind in [PlaceKind::River, PlaceKind::Mountain, PlaceKind::Sea, PlaceKind::Lake] {
                for i in 0..30 {
                    let id = feature_id(seed, kind, i);
                    let name = g.name(id, kind);
                    assert!(seen.insert(name.clone()), "duplicate {name}");
                    assert_eq!(g.name(id, kind), name, "name not stable");
                }
            }
        }
        // Reload: names survive and stay unique.
        let json = ron::to_string(&g).unwrap();
        let mut back: Gazetteer = ron::from_str(&json).unwrap();
        let fresh = back.name(feature_id(1, PlaceKind::River, 0), PlaceKind::River);
        assert!(!seen.contains(&fresh));
    }

    #[test]
    fn strata_have_unique_names_and_ages_that_grow_with_depth() {
        let mut g = Gazetteer::default();
        let seed = v10_seeds(4).into_iter().find(|s| on(*s, Feature::Atlas)).unwrap();
        let layers = strata(seed, &mut g);
        assert!(layers.len() >= 6);
        let names: HashSet<_> = layers.iter().map(|s| s.name.clone()).collect();
        assert_eq!(names.len(), layers.len());
        assert!(layers.windows(2).all(|w| w[1].age_ma > w[0].age_ma && w[1].base_m > w[0].base_m));
        assert_eq!(stratum_at(&layers, 0.5).map(|s| &s.name), Some(&layers[0].name));
        assert_eq!(strata(seed, &mut g), layers, "strata not deterministic");
    }

    #[test]
    fn calendar_announces_events_that_then_happen() {
        let seed = v10_seeds(6).into_iter().find(|s| on(*s, Feature::Atlas)).unwrap();
        let events = calendar(seed, true, true, 0, 400);
        assert!(events.iter().any(|e| e.1 == SkyEvent::Eclipse), "no eclipse in 400 days");
        assert!(events.iter().any(|e| e.1 == SkyEvent::MeteorShower));
        for (day, e) in &events {
            assert!(happens(seed, true, true, *e, *day));
        }
        // An event with a quiet gap before it is announced 3 days ahead.
        let day = events.windows(2).find(|w| w[1].0 - w[0].0 > 3).map(|w| w[1].0).unwrap();
        let notice = upcoming(seed, true, true, day - 3, 10).unwrap();
        assert!(notice.contains("em 3 dias"), "{notice}");
        assert!(calendar(seed, false, false, 0, 400).iter().all(|e| !matches!(e.1, SkyEvent::Eclipse | SkyEvent::GiantMoon | SkyEvent::Aurora)));
    }
}
