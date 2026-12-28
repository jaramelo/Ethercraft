//! Earthquakes: faults slip now and then, and the magma under a volcano
//! trembles harder and harder before it breaks out. Everything follows from
//! the seed and the day; the ground itself never changes.
use super::{megaslots, tectonics::{self, Volcano}, v10::{frame, unit}};
use crate::core::seed::mix64;
use glam::DVec3;

const DOMAIN: u64 = 0x5155_414b;
const FAULT_CELL_M: f64 = 6000.0;
/// Farthest any quake is noticed, by foot or by instrument.
pub const HEARD_M: f64 = 10_000.0;
/// The waves of the game are slow, so that there is time to act: the first,
/// weak one that instruments catch, and the one that shakes.
pub const FIRST_WAVE_M_S: f64 = 700.0;
pub const WAVE_M_S: f64 = 350.0;
/// Weakest shaking a person notices.
pub const FELT: f64 = 2.3;
/// Magma trembles this long before the eruption.
const SWARM_DAYS: f64 = 3.0;
const SWARM: i32 = 24;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quake {
    pub hash: u64,
    pub at: DVec3,
    /// When it breaks, in local days.
    pub day: f64,
    pub magnitude: f64,
    pub magma: bool,
}

impl Quake {
    /// Shaking at a distance.
    pub fn felt(&self, distance_m: f64) -> f64 {
        self.magnitude - 1.9 * (1.0 + distance_m / 400.0).log10()
    }

    /// Farthest instrument that records it.
    pub fn reach_m(&self) -> f64 {
        ((self.magnitude - 2.0) * 2000.0).clamp(0.0, HEARD_M)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Fault {
    hash: u64,
    at: DVec3,
    period_days: f64,
}

/// What can shake the land around a place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Region {
    faults: Vec<Fault>,
    pub volcanoes: Vec<Volcano>,
}

impl Region {
    pub fn around(seed: u64, radius: f64, at: DVec3) -> Self {
        if !super::formation::v10(seed) || radius < 200_000.0 {
            return Self::default();
        }
        let q = at.normalize_or_zero() * radius;
        let lively = tectonics::activity(seed);
        let faults = megaslots::cells_near(seed, DOMAIN, radius, q, HEARD_M, FAULT_CELL_M, 300.0)
            .into_iter()
            .filter(|(hash, _)| unit(*hash, 21) < 0.35 + 0.5 * lively)
            .map(|(hash, at)| Fault { hash, at, period_days: 1.0 + 5.0 * unit(hash, 22) * (1.2 - lively) })
            .collect();
        let (east, north) = frame(q.normalize());
        let mut volcanoes: Vec<Volcano> = Vec::new();
        const STEP: f64 = 1700.0;
        let k = (HEARD_M / STEP).ceil() as i32;
        for x in -k..=k {
            for y in -k..=k {
                let probe = (q + (east * f64::from(x) + north * f64::from(y)) * STEP).normalize() * radius;
                if let Some(v) = tectonics::volcano_near(seed, probe, radius).filter(|v| v.active && v.center.distance(q) < HEARD_M && !volcanoes.iter().any(|o| o.hash == v.hash)) {
                    volcanoes.push(v);
                }
            }
        }
        volcanoes.sort_by_key(|v| v.hash);
        Self { faults, volcanoes }
    }

    /// Every quake that breaks in `from..to`, in order.
    pub fn between(&self, from: f64, to: f64) -> Vec<Quake> {
        let mut out = Vec::new();
        for f in &self.faults {
            for slot in (from / f.period_days).floor() as i64..=(to / f.period_days).floor() as i64 {
                let hash = mix64(f.hash ^ (slot as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                let day = (slot as f64 + unit(hash, 1)) * f.period_days;
                if !(from..to).contains(&day) {
                    continue;
                }
                // Ten small ones for each one a degree stronger.
                let magnitude = 3.0 + (-(1.0 - unit(hash, 2)).max(1e-9).log10()).min(3.6);
                let (east, north) = frame(f.at.normalize());
                let at = (f.at + east * (unit(hash, 3) - 0.5) * 600.0 + north * (unit(hash, 4) - 0.5) * 600.0).normalize() * f.at.length();
                out.push(Quake { hash, at, day, magnitude, magma: false });
            }
        }
        for v in &self.volcanoes {
            let start = tectonics::next_eruption(v, from);
            for k in 0..SWARM {
                // Closer and closer together, stronger and stronger.
                let part = f64::from(k) / f64::from(SWARM);
                let day = start - SWARM_DAYS * (1.0 - part).powf(1.5);
                if (from..to).contains(&day) {
                    out.push(Quake { hash: mix64(v.hash ^ start.to_bits() ^ k as u64), at: v.center, day, magnitude: 2.6 + 2.6 * part, magma: true });
                }
            }
        }
        out.sort_by(|a, b| a.day.total_cmp(&b.day));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 400_000.0;

    fn world(k: u64) -> u64 {
        0xA380_0000_0000_0000 | (0x51 + k * 977)
    }

    #[test]
    fn the_same_days_bring_the_same_quakes_however_they_are_asked() {
        let mut total = 0;
        for k in 0..6 {
            let at = DVec3::new(0.4, 0.5, 0.7).normalize() * R;
            let land = Region::around(world(k), R, at);
            let all = land.between(0.0, 40.0);
            assert_eq!(all, Region::around(world(k), R, at).between(0.0, 40.0));
            let pieces: Vec<Quake> = (0..400).flat_map(|i| land.between(f64::from(i) * 0.1, f64::from(i + 1) * 0.1)).collect();
            assert_eq!(pieces.len(), all.len());
            total += all.len();
            assert!(all.iter().all(|q| (2.6..=6.6).contains(&q.magnitude) && q.at.distance(at) < HEARD_M + 500.0));
        }
        // Some a day, not one a minute.
        assert!((60..3000).contains(&total), "{total}");
        assert_eq!(Region::around(0xA379_0000_0000_0051 & 0x0000_ffff_ffff_ffff, R, DVec3::X * R), Region::default(), "old worlds stay still");
    }

    #[test]
    fn neighbours_agree_on_the_quake_between_them() {
        let at = DVec3::new(0.4, 0.5, 0.7).normalize() * R;
        let other = (at + frame(at.normalize()).0 * 1500.0).normalize() * R;
        let (a, b) = (Region::around(world(1), R, at), Region::around(world(1), R, other));
        let near = |l: &Region| l.between(0.0, 30.0).into_iter().filter(|q| q.at.distance(at) < 7000.0).map(|q| q.hash).collect::<Vec<_>>();
        assert!(!near(&a).is_empty());
        assert_eq!(near(&a), near(&b));
    }

    #[test]
    fn magma_trembles_harder_until_the_volcano_breaks() {
        let (seed, v) = (0..400)
            .find_map(|k| {
                let seed = world(k);
                (0..60).find_map(|i| {
                    let a = f64::from(i) * 0.41;
                    let at = DVec3::new(a.cos(), a.sin(), (a * 1.7).sin()).normalize() * R;
                    Region::around(seed, R, at).volcanoes.first().copied().map(|v| (seed, v))
                })
            })
            .expect("an active volcano");
        let land = Region::around(seed, R, v.center);
        let start = tectonics::next_eruption(&v, 10.0);
        assert!(tectonics::eruption(seed, v.center, R, start + 0.1).is_some());
        assert!(tectonics::eruption(seed, v.center, R, start - 0.01).is_none());
        let swarm: Vec<Quake> = land.between(start - 3.1, start).into_iter().filter(|q| q.magma && q.at == v.center).collect();
        assert_eq!(swarm.len(), SWARM as usize);
        assert!(swarm.windows(2).all(|w| w[1].magnitude > w[0].magnitude));
        assert!(swarm[23].day - swarm[22].day < swarm[1].day - swarm[0].day);
    }

    #[test]
    fn shaking_fades_with_distance() {
        let q = Quake { hash: 0, at: DVec3::ZERO, day: 0.0, magnitude: 5.0, magma: false };
        assert!(q.felt(0.0) == 5.0 && q.felt(2000.0) > FELT && q.felt(9000.0) < q.felt(2000.0));
    }
}
