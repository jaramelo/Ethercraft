//! Life beyond the animals in sight (worldgen v14): who lives off whom in each
//! biome, and how many of each kind every 2 km cell holds on a given day.
//! Nothing is stored: the same planet, cell, day and losses always give the
//! same answer, on every machine. What hunting took is kept by `ecomemory`.
use super::{biome::Biome, climate_v10, species::{self, BodyPlan, Diet, FaunaSpecies}};
use crate::core::seed::{mix64, spatial_seed, unit_float};
use glam::DVec3;
use std::f64::consts::TAU;

pub const CELL_M: f64 = 2048.0;
pub const PLANTS: usize = 3;
/// Days that shape today's numbers; older ones have been forgotten.
const MEMORY: i64 = 60;
const MOST: f64 = 2.0;
const LEAST: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tie {
    Grazes,
    Pollinates,
    Disperses,
    Decomposes,
    Hunts,
    Parasitizes,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Plant(u8),
    Animal(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: u8,
    pub tie: Tie,
    pub to: Who,
}

pub struct Web {
    pub animals: Vec<FaunaSpecies>,
    pub links: Vec<Link>,
}

impl Web {
    pub fn new(planet: u64, biome: Biome) -> Self {
        let animals: Vec<_> = (0..super::wildlife::land_niches(planet)).map(|n| species::fauna(planet, biome, n)).collect();
        let mut links = Vec::new();
        let biggest = (0..animals.len()).max_by(|a, b| animals[*a].size_m.total_cmp(&animals[*b].size_m)).unwrap_or(0);
        for (i, a) in animals.iter().enumerate() {
            let from = i as u8;
            let gene = mix64(a.id ^ 0x5745_42);
            let mut tie = |tie, to| links.push(Link { from, tie, to });
            let plant = Who::Plant((gene % PLANTS as u64) as u8);
            if hunts(a) {
                // The three animals closest to a comfortable meal: half its size.
                let mut prey: Vec<usize> = (0..animals.len()).filter(|j| *j != i && !hunts(&animals[*j]) && animals[*j].size_m <= a.size_m * 1.8).collect();
                if prey.is_empty() {
                    prey = (0..animals.len()).filter(|j| *j != i && !hunts(&animals[*j])).collect();
                }
                let odd = |j: &usize| (animals[*j].size_m / a.size_m / 0.5).ln().abs();
                prey.sort_by(|x, y| odd(x).total_cmp(&odd(y)));
                for j in prey.into_iter().take(3) {
                    tie(Tie::Hunts, Who::Animal(j as u8));
                }
                continue;
            }
            match (a.body, a.diet) {
                (BodyPlan::Crawler, _) if gene % 5 == 0 && biggest != i => tie(Tie::Parasitizes, Who::Animal(biggest as u8)),
                _ if nectar(a) => tie(Tie::Pollinates, plant),
                (_, Diet::Detritivore) => tie(Tie::Decomposes, plant),
                _ => {
                    tie(Tie::Grazes, plant);
                    if gene % 3 == 0 {
                        tie(Tie::Disperses, plant);
                    }
                }
            }
        }
        Self { animals, links }
    }

    /// Plenty of each animal in the cell at `at` on `day`: 1 is the usual
    /// number, always within `LEAST..=MOST`.
    #[cfg(test)]
    pub fn numbers(&self, planet: u64, at: DVec3, day: i64) -> Vec<f64> {
        self.numbers_with(planet, at, day, &[])
    }

    /// The same, where only a share `left` of each kind survived the hunt
    /// (missing = all). Those who ate a lost kind starve, those it ate thrive.
    pub fn numbers_with(&self, planet: u64, at: DVec3, day: i64, left: &[f64]) -> Vec<f64> {
        let share = |i: usize| left.get(i).copied().unwrap_or(1.0);
        let least = |i: usize| if share(i) <= 0.0 { 0.0 } else { LEAST };
        let cell = (at / CELL_M).floor();
        let seed = spatial_seed(planet, 0x5745_4243, cell.x as i64, cell.y as i64, cell.z as i64);
        // Some ground simply suits a kind better.
        let suits: Vec<f64> = self.animals.iter().enumerate().map(|(i, a)| (0.6 + 0.8 * unit_float(mix64(seed ^ a.id))) * share(i)).collect();
        let year = climate_v10::year_days(planet);
        let latitude = climate_v10::latitude(planet, at).sin();
        let seasonal = if climate_v10::seasons(planet) == 0 { 0.0 } else { latitude };
        let summer = |d: i64| (TAU * d as f64 / year).sin() * seasonal;
        let mut n = suits.clone();
        for d in day - MEMORY..day {
            let green = 1.0 + 0.5 * summer(d);
            let before = n.clone();
            for (i, a) in self.animals.iter().enumerate() {
                let mine = || self.links.iter().filter(move |l| usize::from(l.from) == i);
                let (mut food, mut meals) = (0.0, 0.0);
                for l in mine() {
                    food += match l.to { Who::Plant(_) => green, Who::Animal(j) => before[usize::from(j)] };
                    meals += 1.0;
                }
                let eaten: f64 = self.links.iter().filter(|l| l.to == Who::Animal(i as u8) && l.tie == Tie::Hunts).map(|l| before[usize::from(l.from)]).sum();
                // Small bodies answer to a good season sooner.
                let pace = (0.30 / a.size_m.max(0.2)).clamp(0.10, 0.45);
                let room = suits[i] * food / f64::max(meals, 1.0);
                n[i] = (before[i] * (1.0 + pace * (room - before[i]) - 0.04 * eaten)).clamp(least(i), MOST);
            }
        }
        for (i, (count, a)) in n.iter_mut().zip(&self.animals).enumerate() {
            if migrates(a) {
                // They leave the winter behind.
                *count = (*count * (1.0 + 0.8 * summer(day))).clamp(least(i), MOST);
            }
        }
        n
    }
}

/// The kind that lives at one site: hardly any site changes hands when the
/// numbers shift a little. None: the site stands empty today.
pub fn settler(numbers: &[f64], site: u64) -> Option<u8> {
    let mean = numbers.iter().sum::<f64>() / numbers.len() as f64;
    if unit_float(mix64(site ^ 0x454d_5054)) > mean + 0.25 {
        return None;
    }
    let bid = |i: usize| -unit_float(mix64(site ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15))).max(1e-12).ln() / numbers[i];
    (0..numbers.len()).filter(|i| numbers[*i] > 0.0).min_by(|a, b| bid(*a).total_cmp(&bid(*b))).map(|i| i as u8)
}

/// Which way the migrating kinds walk over this ground on `day`: towards the
/// coming summer, in the weeks around each equinox.
pub fn passage(planet: u64, at: DVec3, day: i64) -> Option<DVec3> {
    let latitude = climate_v10::latitude(planet, at).abs();
    if !super::formation::v14(planet) || climate_v10::seasons(planet) != 4 || !(0.1..1.1).contains(&latitude) {
        return None;
    }
    let turn = (TAU * day as f64 / climate_v10::year_days(planet)).cos();
    if turn.abs() < 0.82 {
        return None;
    }
    let up = at.normalize();
    let toward = climate_v10::pole(planet) * turn.signum();
    Some((toward - up * toward.dot(up)).normalize())
}

pub fn migrates(a: &FaunaSpecies) -> bool {
    matches!(a.body, BodyPlan::Grazer | BodyPlan::Glider) && a.id >> 20 & 1 == 0
}
/// Butterflies and bees live on nectar whatever their build says; so do some birds.
fn nectar(a: &FaunaSpecies) -> bool {
    a.body == BodyPlan::Glider && (a.taxon.class == "Insecta" || a.id >> 24 & 3 == 0)
}
pub(super) fn hunts(a: &FaunaSpecies) -> bool {
    !nectar(a) && (a.body == BodyPlan::Predator || matches!(a.diet, Diet::Carnivore | Diet::Insectivore))
}

impl Tie {
    pub const fn verb(self) -> &'static str {
        match self {
            Tie::Grazes => "come",
            Tie::Pollinates => "poliniza",
            Tie::Disperses => "espalha sementes de",
            Tie::Decomposes => "decompõe restos de",
            Tie::Hunts => "caça",
            Tie::Parasitizes => "parasita",
        }
    }
}
pub fn plenty(n: f64) -> &'static str {
    match n {
        n if n <= 0.0 => "extinto",
        n if n < 0.35 => "raro",
        n if n < 0.8 => "pouco comum",
        n if n < 1.25 => "comum",
        _ => "abundante",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worlds() -> impl Iterator<Item = (u64, Biome)> {
        (0..40_u64).flat_map(|k| [161, 160, 168].map(|b| (0xA37E << 48 | k * 7919, Biome::from_surface_id(b).unwrap())))
    }

    #[test]
    fn everybody_has_a_living_and_every_tie_a_partner() {
        let mut ties = std::collections::HashSet::new();
        for (planet, biome) in worlds() {
            let web = Web::new(planet, biome);
            assert_eq!(web.animals.len(), 15);
            for (i, a) in web.animals.iter().enumerate() {
                assert!(web.links.iter().any(|l| usize::from(l.from) == i), "{} lives on nothing", a.name);
            }
            for l in &web.links {
                ties.insert(l.tie);
                match (l.tie, l.to) {
                    (Tie::Hunts | Tie::Parasitizes, Who::Animal(j)) => {
                        assert!(j != l.from && usize::from(j) < web.animals.len());
                        assert!(l.tie == Tie::Parasitizes || !hunts(&web.animals[usize::from(j)]));
                    }
                    (Tie::Grazes | Tie::Pollinates | Tie::Disperses | Tie::Decomposes, Who::Plant(p)) => assert!(usize::from(p) < PLANTS),
                    other => panic!("{other:?}"),
                }
            }
        }
        assert_eq!(ties.len(), 6);
    }

    #[test]
    fn numbers_repeat_stay_bounded_drift_slowly_and_differ_by_place() {
        let mut moved = 0.0_f64;
        for (planet, biome) in worlds().step_by(7) {
            let web = Web::new(planet, biome);
            let at = DVec3::new(3.0e6, 5.0e6, 3.6e6);
            let today = web.numbers(planet, at, 500);
            assert_eq!(today, web.numbers(planet, at, 500));
            assert_ne!(today, web.numbers(planet, at + DVec3::X * 40_000.0, 500));
            let mut last = today;
            for day in 501..540 {
                let now = web.numbers(planet, at, day);
                for (a, b) in now.iter().zip(&last) {
                    assert!((LEAST..=MOST).contains(a));
                    assert!((a - b).abs() < 0.75, "{a} after {b}");
                    moved = moved.max((a - b).abs());
                }
                last = now;
            }
        }
        assert!(moved > 0.01, "nothing ever changes");
    }

    #[test]
    fn herds_leave_the_winter_side() {
        let planet = (0..999).map(|k| 0xA37E << 48 | k).find(|s| climate_v10::seasons(*s) == 4).unwrap();
        let web = Web::new(planet, Biome::from_surface_id(161).unwrap());
        let pole = climate_v10::pole(planet) * 6.9e6;
        let year = climate_v10::year_days(planet);
        let base = (1000.0 * year) as i64;
        let of = |at, d: f64| {
            let n = web.numbers(planet, at, base + (d * year) as i64);
            web.animals.iter().zip(n).filter(|(a, _)| migrates(a)).map(|(_, n)| n).sum::<f64>()
        };
        assert!(of(pole, 0.25) > of(pole, 0.75) * 1.5);
        assert!(of(-pole, 0.75) > of(-pole, 0.25) * 1.5);
    }

    #[test]
    fn herds_walk_to_the_coming_summer_twice_a_year() {
        let planet = (0..999).map(|k| 0xA37E << 48 | k).find(|s| climate_v10::seasons(*s) == 4 && climate_v10::year_days(*s) > 16.0).unwrap();
        let (pole, year) = (climate_v10::pole(planet), climate_v10::year_days(planet));
        let at = (pole * 0.5 + pole.any_orthonormal_vector()).normalize() * 6.0e6;
        let on = |d: f64| passage(planet, at, (100.0 * year + d * year).round() as i64);
        assert!(on(0.0).unwrap().dot(pole) > 0.5, "spring: to the pole");
        assert!(on(0.5).unwrap().dot(pole) < -0.5, "autumn: away from it");
        assert!(on(0.25).is_none() && on(0.75).is_none(), "settled in summer and winter");
        assert!(on(0.0).unwrap().dot(at).abs() < 1.0, "along the ground");
        assert!(passage(planet, pole * 6.0e6, 0).is_none() && passage(0xA37D << 48, at, 0).is_none());
    }

    #[test]
    fn losses_run_through_the_web() {
        let (mut starved, mut relieved) = (0, 0);
        for (planet, biome) in worlds().step_by(5) {
            let web = Web::new(planet, biome);
            let at = DVec3::new(3.0e6, 5.0e6, 3.6e6);
            let whole = web.numbers(planet, at, 500);
            assert_eq!(whole, web.numbers_with(planet, at, 500, &vec![1.0; 15]));
            let hunting: Vec<_> = web.links.iter().filter(|l| l.tie == Tie::Hunts).collect();
            let Some(hunter) = hunting.first().map(|l| l.from) else { continue };
            // Every prey of one hunter is wiped out: it goes hungry.
            let mut left = vec![1.0; 15];
            for l in hunting.iter().filter(|l| l.from == hunter) {
                if let Who::Animal(j) = l.to { left[usize::from(j)] = 0.0; }
            }
            let after = web.numbers_with(planet, at, 500, &left);
            for (i, share) in left.iter().enumerate() {
                assert_eq!(*share == 0.0, after[i] == 0.0);
            }
            starved += usize::from(after[usize::from(hunter)] < whole[usize::from(hunter)] * 0.6);
            // The hunters are wiped out: what they ate multiplies.
            let mut left = vec![1.0; 15];
            for l in &hunting { left[usize::from(l.from)] = 0.0; }
            let after = web.numbers_with(planet, at, 500, &left);
            relieved += usize::from(hunting.iter().any(|l| matches!(l.to, Who::Animal(j) if after[usize::from(j)] > whole[usize::from(j)])));
        }
        assert!(starved > 10 && relieved > 10, "{starved} {relieved}");
        assert_eq!(settler(&[0.0, 0.0], 3), None, "an empty land stays empty");
    }

    #[test]
    fn sites_follow_the_numbers() {
        let numbers = [2.0, 0.1, 1.0, 1.0];
        let mut tally = [0; 4];
        for site in 0..4000 {
            if let Some(i) = settler(&numbers, mix64(site)) {
                tally[usize::from(i)] += 1;
            }
        }
        assert!(tally[0] > tally[2] && tally[2] > tally[1] * 4, "{tally:?}");
        // One more of a kind moves few sites.
        let nudged = [2.0, 0.1, 1.1, 1.0];
        let changed = (0..4000).filter(|s| settler(&numbers, mix64(*s)) != settler(&nudged, mix64(*s))).count();
        assert!(changed < 200, "{changed}");
    }
}
