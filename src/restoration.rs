//! Restoration stations: what each one was given and since when. Like the
//! rest of the memory of a universe, a station is a note with a date; soil,
//! plants and animals at any later time are worked out from it, so a trip of
//! decades costs nothing and gives the same land however often one looks.
use crate::{ecomemory::YEAR_S, stations::StationKey};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const MAX_PLOTS: usize = 48;
/// Fertiliser for the whole soil, and kinds of plant for a full cover.
pub const HUMUS: u8 = 4;
pub const KINDS: usize = 8;
/// Seconds to mend the soil, years to close the cover and to fill it with
/// animals, at the best climate and with no neighbour.
const SOIL_S: f64 = 900.0;
const PLANTS_YEARS: f64 = 12.0;
const FAUNA_YEARS: f64 = 16.0;
/// Animals come once the plants cover this much.
const SHELTER: f64 = 0.5;
/// Stations closer than this trade seeds and pollen.
pub const LINK_M: f64 = 600.0;
const LINKS_THAT_COUNT: u8 = 4;
/// Turf reaches this far from the station.
pub const TURF_M: f64 = 24.0;
/// Years of growth that a full cover stands for: a mature wood.
const CARE_YEARS: f64 = 40.0;
/// Colder than this the soil water never melts by itself.
pub const FROZEN_K: f64 = 266.0;
const CORRIDOR_M: f64 = 60.0;
/// Stations of one finished group that make a reserve.
pub const RESERVE: usize = 4;

pub const SOIL_TOLD: u8 = 1;
pub const PLANTS_TOLD: u8 = 2;
pub const FAUNA_TOLD: u8 = 4;
pub const RESERVE_TOLD: u8 = 8;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Plot {
    pub key: StationKey,
    pub number: u16,
    /// World clock when the rest was true.
    pub clock: f64,
    /// How well the climate of the place serves, 0 (nothing grows) to 1.
    pub fit: f64,
    /// Too cold for liquid water: the bed waits for a cell that warms it.
    pub cold: bool,
    pub warmed: bool,
    /// Animals of this world can walk in.
    pub living: bool,
    /// Shares done, 0 to 1.
    pub soil: f64,
    pub plants: f64,
    pub fauna: f64,
    /// Fertiliser given, up to `HUMUS`.
    pub humus: u8,
    /// Seeds given, one of each kind counts.
    pub seeds: Vec<u16>,
    /// Other stations close enough to trade seeds.
    pub links: u8,
    /// Lineage of the last sapling given.
    pub lineage: Option<u8>,
    /// Trees already set, one bit each.
    pub stood: u16,
    pub told: u8,
    /// World clock when the animals were all back.
    pub whole: Option<f64>,
    /// The core of an abandoned garden (see `universe::terragarden`).
    #[serde(default)]
    pub garden: bool,
}

impl Plot {
    pub fn new(key: StationKey, number: u16, clock: f64, fit: f64, living: bool) -> Self {
        Self { key, number, clock, fit, cold: false, warmed: false, living, soil: 0.0, plants: 0.0, fauna: 0.0, humus: 0, seeds: Vec::new(), links: 0, lineage: None, stood: 0, told: 0, whole: None, garden: false }
    }

    pub fn name(&self) -> String {
        format!("{} {}", if self.garden { "Jardim" } else { "Estação de restauração" }, self.number)
    }

    pub fn valid(&self) -> bool {
        let share = |x: f64| (0.0..=1.0).contains(&x);
        self.clock.is_finite() && share(self.fit) && share(self.soil) && share(self.plants) && share(self.fauna)
            && self.humus <= HUMUS && self.seeds.len() <= KINDS
            && self.key.2.iter().all(|c| *c < 32)
            && self.lineage.is_none_or(|l| usize::from(l) < crate::universe::arbor::ARBORS.len())
            && self.whole.is_none_or(f64::is_finite)
    }

    /// Speed of everything here: climate, and neighbours up to twice as fast.
    pub fn pace(&self) -> f64 {
        self.fit * (1.0 + 0.25 * f64::from(self.links.min(LINKS_THAT_COUNT)))
    }

    /// The most the soil and the plants can reach with what was given.
    pub fn limits(&self) -> (f64, f64) {
        let soil = if self.cold && !self.warmed { 0.0 } else { f64::from(self.humus) / f64::from(HUMUS) };
        (soil, self.seeds.len() as f64 / KINDS as f64)
    }

    /// The same station at another time, left to itself since the note.
    pub fn at(&self, clock: f64) -> Self {
        let mut p = Self { clock: self.clock.max(clock), ..self.clone() };
        let (mut left, pace) = ((clock - self.clock).max(0.0), self.pace());
        if pace <= 0.0 {
            return p;
        }
        let (soil, plants) = self.limits();
        // One thing after the other: `goal` at `rate` per second.
        let grow = |share: &mut f64, goal: f64, rate: f64, left: &mut f64| {
            let need = ((goal - *share) / rate).max(0.0);
            if need <= *left {
                *share = share.max(goal);
                *left -= need;
                true
            } else {
                *share += *left * rate;
                *left = 0.0;
                false
            }
        };
        if !grow(&mut p.soil, soil, pace / SOIL_S, &mut left) || p.soil < 1.0 {
            return p;
        }
        let rate = pace / (PLANTS_YEARS * YEAR_S);
        if !grow(&mut p.plants, plants.min(SHELTER), rate, &mut left) || p.plants < SHELTER {
            return p;
        }
        if self.living && p.fauna < 1.0 {
            let mut rest = left;
            if grow(&mut p.fauna, 1.0, pace / (FAUNA_YEARS * YEAR_S), &mut rest) {
                p.whole = Some(p.clock - rest);
            }
        }
        grow(&mut p.plants, plants, rate, &mut left);
        p
    }

    /// Nothing more will change here without a new gift.
    pub fn complete(&self) -> bool {
        self.plants >= 1.0 && (self.fauna >= 1.0 || !self.living)
    }

    /// Years until this station is complete, if it was given all it needs.
    pub fn years_left(&self) -> Option<f64> {
        let pace = self.pace();
        if pace <= 0.0 || self.limits() != (1.0, 1.0) {
            return None;
        }
        let soil = (1.0 - self.soil) * SOIL_S / YEAR_S;
        let plants = (1.0 - self.plants) * PLANTS_YEARS;
        let fauna = if self.living { (SHELTER - self.plants).max(0.0) * PLANTS_YEARS + (1.0 - self.fauna) * FAUNA_YEARS } else { 0.0 };
        Some((soil + plants.max(fauna)) / pace)
    }

    /// Radius of the land that answers to it.
    pub fn reach_m(&self) -> f64 {
        // The machines of a garden reach twice as far.
        (40.0 + 160.0 * self.plants) * if self.garden { 2.0 } else { 1.0 }
    }

    pub fn turf_m(&self) -> f64 {
        TURF_M * self.soil
    }
}

/// Counts the neighbours of every station of a planet again; one whose count
/// changed is first brought up to date at the old pace.
pub fn relink(plots: &mut [Plot], planet: u64, clock: f64, place: impl Fn(&Plot) -> DVec3) {
    let at: Vec<Option<DVec3>> = plots.iter().map(|p| (p.key.0 == planet && p.fit > 0.0).then(|| place(p))).collect();
    for i in 0..plots.len() {
        let Some(here) = at[i] else { continue };
        let links = at.iter().enumerate().filter(|(j, q)| *j != i && q.is_some_and(|q| q.distance(here) < LINK_M)).count().min(255) as u8;
        if links != plots[i].links {
            plots[i] = Plot { links, ..plots[i].at(clock) };
        }
    }
}

/// Stations tied to one another, straight or through others.
pub fn groups(at: &[DVec3]) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    let mut seen = vec![false; at.len()];
    for i in 0..at.len() {
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let mut group = vec![i];
        let mut next = 0;
        while let Some(&k) = group.get(next) {
            for j in 0..at.len() {
                if !seen[j] && at[j].distance(at[k]) < LINK_M {
                    seen[j] = true;
                    group.push(j);
                }
            }
            next += 1;
        }
        out.push(group);
    }
    out
}

/// Land looked after: a disc, or the corridor between two stations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Care {
    pub a: DVec3,
    pub b: DVec3,
    pub reach: f64,
    /// Years of growth it is ahead of the wild land.
    pub years: f64,
    /// How far the wildlife is above that of the wild land, 0 to 1.
    pub full: f64,
}

/// The land that the stations look after, given up to date.
pub fn care(plots: &[(Plot, DVec3)]) -> Vec<Care> {
    let mut out = Vec::new();
    for (i, (p, a)) in plots.iter().enumerate().filter(|(_, (p, _))| p.plants > 0.0) {
        out.push(Care { a: *a, b: *a, reach: p.reach_m(), years: CARE_YEARS * p.plants, full: 0.0 });
        for (q, b) in plots[i + 1..].iter().filter(|(q, b)| p.plants.min(q.plants) >= SHELTER && a.distance(*b) < LINK_M) {
            out.push(Care { a: *a, b: *b, reach: CORRIDOR_M, years: CARE_YEARS * p.plants.min(q.plants), full: 0.0 });
        }
    }
    out
}

/// Years of growth that care gives a place.
pub fn head_start(care: &[Care], at: DVec3) -> f64 {
    care.iter().filter(|c| c.covers(at)).map(|c| c.years).fold(0.0, f64::max)
}

/// How far the wildlife of a place is above that of the wild land.
pub fn fullness(care: &[Care], at: DVec3) -> f64 {
    care.iter().filter(|c| c.full > 0.0 && c.covers(at)).map(|c| c.full).fold(0.0, f64::max)
}

impl Care {
    fn covers(&self, at: DVec3) -> bool {
        let at = at.normalize() * self.a.length();
        let along = self.b - self.a;
        let t = if along == DVec3::ZERO { 0.0 } else { ((at - self.a).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
        at.distance(self.a + along * t) < self.reach
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::chunk::ChunkPos;

    fn plot() -> Plot {
        let mut p = Plot::new((1, ChunkPos::new(0, 0, 0), [1, 2, 3]), 1, 50.0, 1.0, true);
        p.humus = HUMUS;
        p.seeds = (0..KINDS as u16).collect();
        p
    }

    #[test]
    fn soil_comes_before_plants_and_plants_before_animals() {
        let p = plot();
        let minutes = p.at(50.0 + SOIL_S * 0.5);
        assert!((minutes.soil - 0.5).abs() < 1e-9 && minutes.plants == 0.0 && minutes.turf_m() == 12.0);
        let few = p.at(4.0 * YEAR_S);
        assert!(few.soil == 1.0 && (0.3..0.35).contains(&few.plants) && few.fauna == 0.0);
        let more = p.at(12.5 * YEAR_S);
        assert!(more.plants == 1.0 && (0.3..0.45).contains(&more.fauna) && more.whole.is_none());
        let trip = p.at(60.0 * YEAR_S);
        assert!(trip.complete() && trip.valid());
        assert!((trip.whole.unwrap() / YEAR_S - 22.0).abs() < 0.01, "{:?}", trip.whole);
        assert!((p.years_left().unwrap() - 22.0).abs() < 0.01 && trip.years_left() == Some(0.0));
    }

    #[test]
    fn looking_more_often_changes_nothing() {
        for (humus, kinds, living) in [(4, 8, true), (4, 3, true), (2, 8, true), (4, 8, false)] {
            let mut p = plot();
            (p.humus, p.living) = (humus, living);
            p.seeds.truncate(kinds);
            for end in [300.0, 2.0 * YEAR_S, 9.0 * YEAR_S, 70.0 * YEAR_S] {
                let once = p.at(end);
                let often = (1..=50).fold(p.clone(), |q, i| q.at(50.0 + (end - 50.0) * f64::from(i) / 50.0));
                for (a, b) in [(once.soil, often.soil), (once.plants, often.plants), (once.fauna, often.fauna), (once.whole.unwrap_or(0.0) / YEAR_S, often.whole.unwrap_or(0.0) / YEAR_S)] {
                    assert!((a - b).abs() < 1e-6, "{a} {b}");
                }
            }
        }
        assert_eq!(plot().at(3.0), plot(), "the clock never runs backwards");
    }

    #[test]
    fn it_goes_no_further_than_what_it_was_given() {
        let mut p = plot();
        p.humus = 2;
        let far = 90.0 * YEAR_S;
        assert_eq!((p.at(far).soil, p.at(far).plants), (0.5, 0.0));
        p.humus = HUMUS;
        p.seeds.truncate(2);
        assert_eq!((p.at(far).plants, p.at(far).fauna, p.years_left()), (0.25, 0.0, None));
        // A gift after decades starts from there.
        let mut late = p.at(far);
        late.seeds = (0..KINDS as u16).collect();
        assert!((late.at(far + 3.0 * YEAR_S).plants - 0.5).abs() < 1e-6);
        let hostile = Plot { fit: 0.0, ..plot() };
        assert_eq!(hostile.at(far).soil, 0.0);
        let cold = Plot { cold: true, ..plot() };
        assert_eq!((cold.at(far).soil, cold.years_left()), (0.0, None));
        assert!(Plot { warmed: true, ..cold }.at(far).complete());
        let dead = Plot { living: false, ..plot() };
        assert!(dead.at(far).complete() && dead.at(far).fauna == 0.0);
    }

    #[test]
    fn neighbours_hurry_each_other_from_the_day_they_meet() {
        let place = |p: &Plot| DVec3::new(6.0e6, f64::from(p.number) * 500.0, 0.0);
        let mut all = vec![plot()];
        relink(&mut all, 1, 6.0 * YEAR_S, place);
        assert_eq!(all[0], plot(), "alone, the note stays as it was");
        all.push(Plot { number: 2, ..plot() });
        all.push(Plot { number: 9, ..plot() });
        relink(&mut all, 1, 6.0 * YEAR_S, place);
        assert_eq!(all.iter().map(|p| p.links).collect::<Vec<_>>(), [1, 1, 0]);
        assert!((all[0].plants - 0.5).abs() < 1e-3, "what was done at the old pace stays");
        assert!(all[0].at(8.0 * YEAR_S).plants > all[2].at(8.0 * YEAR_S).plants + 0.03);
        let at: Vec<DVec3> = all.iter().map(place).collect();
        assert_eq!(groups(&at), [vec![0, 1], vec![2]]);
    }

    #[test]
    fn care_covers_the_station_and_the_corridor_between_two() {
        let r = 6.0e6;
        let spot = |y: f64| DVec3::new(r, y, 0.0).normalize() * r;
        let full = plot().at(60.0 * YEAR_S);
        let pair = vec![(full.clone(), spot(0.0)), (full.clone(), spot(550.0))];
        let tended = care(&pair);
        assert_eq!(tended.len(), 3);
        assert_eq!(head_start(&tended, spot(275.0)), CARE_YEARS);
        assert_eq!(head_start(&tended[..1], spot(275.0)), 0.0);
        assert_eq!(head_start(&tended, spot(-250.0)), 0.0);
        assert!(care(&[(plot(), spot(0.0))]).is_empty(), "bare soil shelters nobody");
    }
}
