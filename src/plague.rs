//! Diseases of the plants: strains, the spores that stick to boots and the
//! outbreaks they start. An outbreak is a note with a place and a year; how
//! far it has come is worked out from it, so a trip of decades costs nothing.
use crate::{core::seed::{mix64, unit_float}, universe::succession::{Scar, Spread, Upset}};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const MAX_OUTBREAKS: usize = 48;
/// An outbreak never grows past this.
pub const WIDEST_M: f64 = 1500.0;
/// Ground sick from the first day.
pub const SEED_M: f64 = 25.0;
/// Two outbreaks never start closer than this.
pub const APART_M: f64 = 3000.0;
/// Sick plants to read before a strain is understood.
pub const SAMPLES: u8 = 5;
/// Spores only take where the air is this close to where they came from.
const TOLERANCE_K: f64 = 25.0;
/// A natural blight still sheds spores this long.
pub const SHEDS_YEARS: f64 = 4.0;
/// Years after which the oldest ring has long grown over.
const FORGOTTEN_YEARS: f64 = 60.0;
const DOSE_M: f64 = 400.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Strain {
    pub id: u64,
    /// Temperature of the ground it came from.
    pub k: f64,
}

impl Strain {
    /// The strain behind a natural blight.
    pub fn wild(planet: u64, scar: u64, k: f64) -> Self {
        Self { id: mix64(planet ^ mix64(scar ^ 0x5354_5241_494e)), k }
    }

    pub fn upset(&self) -> Upset {
        match self.id % 5 {
            0 | 1 => Upset::Rust,
            2 | 3 => Upset::Wilt,
            _ => Upset::Rot,
        }
    }

    pub fn name(&self) -> String {
        let kind = match self.upset() {
            Upset::Rust => "Ferrugem",
            Upset::Wilt => "Murcha",
            _ => "Podridão",
        };
        format!("{kind}-de-{}", crate::universe::taxonomy::proper_name(self.id))
    }

    pub fn victims(&self) -> &'static str {
        match self.upset() {
            Upset::Rust => "capins e juncos",
            Upset::Wilt => "flores, samambaias e arbustos",
            _ => "todas as plantas baixas",
        }
    }

    /// Metres a year.
    pub fn pace(&self) -> f64 {
        30.0 + 50.0 * unit_float(mix64(self.id ^ 7))
    }

    pub fn takes_at(&self, k: f64) -> bool {
        (k - self.k).abs() < TOLERANCE_K
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Outbreak {
    pub planet: u64,
    pub strain: Strain,
    pub at: DVec3,
    /// Years of the world.
    pub began: f64,
    pub ended: Option<f64>,
    pub doses: u8,
}

impl Outbreak {
    pub fn key(&self) -> u64 {
        mix64(self.strain.id ^ self.at.x.to_bits() ^ self.at.y.to_bits().rotate_left(21) ^ self.at.z.to_bits().rotate_left(42))
    }

    pub fn valid(&self) -> bool {
        self.at.is_finite() && self.at.length() > 1.0 && self.strain.k.is_finite() && self.began.is_finite() && self.ended.is_none_or(f64::is_finite)
    }

    /// How far the front has come, on average.
    pub fn front(&self, year: f64) -> f64 {
        let years = self.ended.map_or(year, |e| e.min(year)) - self.began;
        (SEED_M + years.max(0.0) * self.strain.pace()).min(WIDEST_M)
    }

    /// Still on the move.
    pub fn alive(&self, year: f64) -> bool {
        self.ended.is_none() && self.front(year) < WIDEST_M
    }

    pub fn scar(&self) -> Scar {
        Scar::spreading(self.key(), self.at, self.strain.upset(), WIDEST_M, Spread { began: self.began, ended: self.ended, pace: self.strain.pace(), seed: SEED_M })
    }

    /// Doses that end it: the later, the more.
    pub fn cure(&self, year: f64) -> u8 {
        (self.front(year) / DOSE_M).ceil().clamp(1.0, 4.0) as u8
    }

    /// Nothing is left to see.
    fn over(&self, year: f64) -> bool {
        let last = self.ended.unwrap_or(self.began + (WIDEST_M - SEED_M) / self.strain.pace());
        year - last > FORGOTTEN_YEARS
    }
}

/// Spores on the boots of the player.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spores {
    pub strain: Strain,
    pub planet: u64,
    pub at: DVec3,
    /// 1 when fresh; they die little by little.
    pub load: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Archive {
    #[serde(default)]
    pub outbreaks: Vec<Outbreak>,
    #[serde(default)]
    pub spores: Option<Spores>,
    /// Sick plants read, by strain.
    #[serde(default)]
    pub samples: Vec<(u64, u8)>,
    /// Strains that no longer stick to the suit.
    #[serde(default)]
    pub immune: Vec<u64>,
}

impl Archive {
    pub fn read(&self, strain: u64) -> u8 {
        self.samples.iter().find(|s| s.0 == strain).map_or(0, |s| s.1)
    }

    pub fn understood(&self, strain: u64) -> bool {
        self.read(strain) >= SAMPLES
    }

    /// Reads one more sick plant. True when that was the last one needed.
    pub fn sample(&mut self, strain: u64) -> bool {
        match self.samples.iter_mut().find(|s| s.0 == strain) {
            Some(s) if s.1 >= SAMPLES => false,
            Some(s) => {
                s.1 += 1;
                s.1 == SAMPLES
            }
            None => {
                if self.samples.len() >= 256 {
                    self.samples.remove(0);
                }
                self.samples.push((strain, 1));
                SAMPLES == 1
            }
        }
    }

    /// Starts an outbreak, unless one is close or the list is full of live ones.
    pub fn start(&mut self, planet: u64, strain: Strain, at: DVec3, year: f64) -> bool {
        self.outbreaks.retain(|o| !o.over(year));
        if self.outbreaks.len() >= MAX_OUTBREAKS || self.outbreaks.iter().any(|o| o.planet == planet && o.at.distance(at) < APART_M) {
            return false;
        }
        self.outbreaks.push(Outbreak { planet, strain, at, began: year, ended: None, doses: 0 });
        true
    }
}

/// The outbreaks of a planet as the rest of the ecology reads them.
pub fn scars(all: &[Outbreak], planet: u64) -> Vec<Scar> {
    all.iter().filter(|o| o.planet == planet && o.valid()).map(Outbreak::scar).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{props::PropKind, succession::{self, Stage}, v10::frame};

    const R: f64 = 6.0e6;

    fn outbreak() -> Outbreak {
        Outbreak { planet: 1, strain: Strain::wild(1, 9, 290.0), at: DVec3::X * R, began: 100.0, ended: None, doses: 0 }
    }

    fn off(d: f64) -> DVec3 {
        (DVec3::X * R + frame(DVec3::X).0 * d).normalize() * R
    }

    fn stage(o: &Outbreak, d: f64, year: f64) -> Stage {
        succession::over(&[o.scar()], &[], off(d), year).map_or(Stage::Mature, |s| s.1)
    }

    #[test]
    fn the_front_moves_out_and_the_middle_heals_behind_it() {
        let o = outbreak();
        assert_eq!(stage(&o, 0.0, 99.0), Stage::Mature, "before it began");
        assert_eq!(stage(&o, 0.0, 100.5), Stage::Bare);
        assert_eq!(stage(&o, 600.0, 100.5), Stage::Mature);
        assert_eq!(stage(&o, 0.0, 106.0), Stage::Pioneer);
        assert_eq!(stage(&o, 0.0, 120.0), Stage::Thicket);
        let far = (0..3000).map(|i| 100.0 + f64::from(i) * 0.05).find(|y| stage(&o, 600.0, *y) == Stage::Bare).expect("the front never came");
        assert!((100.0 + 400.0 / o.strain.pace()..100.0 + 1100.0 / o.strain.pace()).contains(&far), "{far}");
        assert_eq!(stage(&o, 1600.0, 400.0), Stage::Mature, "never past its widest");
        assert_eq!(stage(&o, 0.0, 200.0), Stage::Mature);
    }

    #[test]
    fn a_cure_stops_the_front_and_speeds_what_was_sick() {
        let (wild, mut cured) = (outbreak(), outbreak());
        cured.ended = Some(104.0);
        let after = 104.0 + 1200.0 / wild.strain.pace();
        assert!((0..300).all(|i| stage(&cured, 800.0, 100.0 + f64::from(i)) == Stage::Mature));
        assert!((0..300).any(|i| stage(&wild, 800.0, 100.0 + f64::from(i)) != Stage::Mature));
        assert_eq!((cured.front(150.0), cured.alive(110.0)), (cured.front(104.0), false));
        assert_eq!((stage(&wild, 0.0, 109.0), stage(&cured, 0.0, 109.0)), (Stage::Pioneer, Stage::Thicket));
        assert!(wild.cure(100.0) < wild.cure(after));
    }

    #[test]
    fn each_strain_has_its_own_victims() {
        let find = |u: Upset| (0..99).map(|i| Strain::wild(3, i, 290.0)).find(|s| s.upset() == u).unwrap();
        for (upset, dead, safe) in [(Upset::Rust, PropKind::Grass, PropKind::Shrub), (Upset::Wilt, PropKind::Flower, PropKind::Grass)] {
            let strain = find(upset);
            assert!(upset.takes(dead) && !upset.takes(safe) && !strain.name().is_empty());
        }
        let rot = find(Upset::Rot).upset();
        assert!(rot.takes(PropKind::Grass) && rot.takes(PropKind::Shrub));
        let s = find(Upset::Rot);
        assert!(s.takes_at(300.0) && !s.takes_at(330.0));
    }

    #[test]
    fn notes_are_bounded_kept_and_forgotten() {
        let (mut a, s) = (Archive::default(), Strain::wild(1, 2, 290.0));
        assert!(a.start(1, s, off(0.0), 5.0));
        assert!(!a.start(1, s, off(1000.0), 5.0) && a.start(1, s, off(9000.0), 5.0) && a.start(2, s, off(0.0), 5.0));
        assert_eq!((0..9).filter(|_| a.sample(s.id)).count(), 1);
        assert!(a.understood(s.id) && !a.understood(7) && a.outbreaks.iter().all(Outbreak::valid));
        a.spores = Some(Spores { strain: s, planet: 1, at: off(0.0), load: 0.5 });
        assert_eq!(ron::from_str::<Archive>(&ron::to_string(&a).unwrap()).unwrap(), a);
        for i in 0..200 {
            a.start(1, s, off(2.0e4 + 4000.0 * f64::from(i)), 5.0);
        }
        assert_eq!(a.outbreaks.len(), MAX_OUTBREAKS);
        assert!(a.start(1, s, off(0.0), 300.0));
        assert_eq!(a.outbreaks.len(), 1, "old ones had grown over");
    }
}
