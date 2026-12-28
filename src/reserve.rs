//! Nature reserves: a marker, a circle and the date it was set. Nobody hunts
//! or digs inside; how full of life the land is at any later time is worked
//! out from the date, so a trip of decades costs nothing.
use crate::{
    ecomemory::{place, Memory, YEAR_S},
    net::proto::PlayerId,
    stations::StationKey,
};
use glam::DVec3;
use serde::{Deserialize, Serialize};

pub const MAX_RESERVES: usize = 24;
/// Radii the marker can be set to, metres.
pub const REACHES: [u16; 3] = [100, 200, 400];
/// Years without hunting until the land holds all the animals it can.
pub const FULL_YEARS: f64 = 20.0;
/// Thinned kinds of the region recover this many times faster.
pub const PACE: f64 = 3.0;
/// Seconds of world clock between two entries in the hunting notes.
const ROUND_S: f64 = 300.0;
/// Years worth telling, and the experience for each.
pub const AGES: [(f64, u32); 3] = [(5.0, 30), (20.0, 80), (50.0, 200)];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reserve {
    pub key: StationKey,
    /// Who set the marker, in the numbers of this world.
    pub by: PlayerId,
    pub name: String,
    /// World clock when the circle took its present size.
    pub since: f64,
    /// World clock up to which the hunting notes were helped.
    pub seen: f64,
    pub reach: u16,
    /// Kinds of animal in the region when it began.
    pub kinds: u8,
    /// Ages of `AGES` already told, one bit each.
    pub told: u8,
}

impl Reserve {
    pub fn valid(&self) -> bool {
        self.since.is_finite() && self.seen.is_finite() && REACHES.contains(&self.reach) && self.name.len() <= 80 && self.key.2.iter().all(|c| *c < 32)
    }

    pub fn years(&self, clock: f64) -> f64 {
        ((clock - self.since) / YEAR_S).max(0.0)
    }

    /// How close the land is to all the animals it can hold, in steps.
    pub fn fullness(&self, clock: f64) -> f64 {
        ((self.years(clock) / FULL_YEARS).min(1.0) * 20.0).floor() / 20.0
    }

    pub fn covers(&self, center: DVec3, at: DVec3) -> bool {
        center.distance(at) <= f64::from(self.reach)
    }

    /// The next size. Growing takes in land that was hunted until now, so
    /// the count of years starts again; shrinking keeps it.
    pub fn resize(&mut self, clock: f64) {
        let i = REACHES.iter().position(|r| *r == self.reach).unwrap_or(0);
        let next = REACHES[(i + 1) % REACHES.len()];
        if next > self.reach {
            (self.since, self.told) = (clock, 0);
        }
        self.reach = next;
    }
}

/// Writes the help of the reserves into the notes of what was hunted: inside
/// a reserve's region the years count `PACE` times. Returns the lost kinds
/// that this brought back, by biome.
pub fn shelter(memory: &mut Memory, planet: u64, clock: f64, spot: impl Fn(&Reserve) -> DVec3) -> Vec<(u16, u8)> {
    let due: Vec<([i64; 3], f64)> = memory
        .reserves
        .iter_mut()
        .filter(|r| r.key.0 == planet && (clock - r.seen >= ROUND_S || r.seen > clock))
        .map(|r| (place(0, spot(r)).1, std::mem::replace(&mut r.seen, clock)))
        .collect();
    let mut back = Vec::new();
    for patch in memory.patches.iter_mut().filter(|p| p.planet == planet) {
        // Two markers in one region help no more than the older of them.
        let Some(seen) = due.iter().filter(|d| d.0 == patch.place.1).map(|d| d.1).min_by(f64::total_cmp) else { continue };
        for loss in &mut patch.losses {
            let lost = loss.extinct(clock);
            loss.clock -= (PACE - 1.0) * (clock - seen.max(loss.clock)).max(0.0);
            if lost && !loss.extinct(clock) {
                back.push((patch.place.0, loss.niche));
            }
        }
    }
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ecomemory::{Loss, Patch, RECOLONIZE_YEARS}, voxel::chunk::ChunkPos};

    fn reserve(since: f64) -> Reserve {
        Reserve { key: (7, ChunkPos::new(0, 0, 0), [1, 2, 3]), by: 0, name: "Reserva".into(), since, seen: since, reach: 100, kinds: 9, told: 0 }
    }

    fn hunted(at: DVec3) -> Memory {
        let losses = vec![Loss { niche: 0, left: 0.0, clock: 0.0 }, Loss { niche: 1, left: 0.4, clock: 0.0 }];
        Memory { patches: vec![Patch { planet: 7, place: place(161, at), losses }], ..Default::default() }
    }

    #[test]
    fn lost_kinds_return_three_times_sooner_and_only_there() {
        let at = DVec3::new(5.0e6, 10.0, 10.0);
        let spot = |_: &Reserve| at;
        let years = |y: f64| y * YEAR_S;
        let mut m = hunted(at);
        m.reserves.push(reserve(0.0));
        assert!(shelter(&mut m, 7, years(12.0), spot).is_empty());
        assert_eq!(m.thinned(7, years(12.0))[&place(161, at)][0], 0.0);
        assert_eq!(shelter(&mut m, 7, years(RECOLONIZE_YEARS / PACE + 0.1), spot), [(161, 0)]);
        assert!(m.thinned(7, years(30.0))[&place(161, at)][0] > 0.5);
        // The next region and another planet wait the forty years.
        for (planet, far) in [(7, DVec3::Y * 9000.0), (8, DVec3::ZERO)] {
            let mut m = hunted(at);
            m.reserves.push(reserve(0.0));
            assert!(shelter(&mut m, planet, years(20.0), |_| at + far).is_empty());
            assert_eq!(m.thinned(7, years(20.0))[&place(161, at)][0], 0.0);
        }
    }

    #[test]
    fn one_look_or_many_give_the_same_land() {
        let at = DVec3::new(5.0e6, 10.0, 10.0);
        let (mut once, mut often) = (hunted(at), hunted(at));
        for m in [&mut once, &mut often] {
            m.reserves.extend([reserve(0.0), Reserve { since: 100.0, seen: 100.0, ..reserve(0.0) }]);
        }
        for k in 1..=100 {
            shelter(&mut often, 7, f64::from(k) * 1000.0, |_| at);
        }
        shelter(&mut once, 7, 100_000.0, |_| at);
        let (a, b) = (&once.patches[0].losses, &often.patches[0].losses);
        assert!(a.iter().zip(b).all(|(a, b)| (a.clock - b.clock).abs() < 1.0), "{a:?} {b:?}");
        assert!((a[0].clock + 200_000.0).abs() < 1.0, "two markers do not add up");
    }

    #[test]
    fn growing_starts_again_and_shrinking_keeps_the_years() {
        let mut r = reserve(0.0);
        let now = 30.0 * YEAR_S;
        assert_eq!((r.fullness(now), r.fullness(10.0 * YEAR_S), r.fullness(-5.0)), (1.0, 0.5, 0.0));
        r.reach = 400;
        r.resize(now);
        assert_eq!((r.reach, r.fullness(now)), (100, 1.0));
        r.resize(now);
        assert_eq!((r.reach, r.fullness(now)), (200, 0.0));
        assert!(r.valid() && !Reserve { reach: 5000, ..r }.valid());
    }
}
