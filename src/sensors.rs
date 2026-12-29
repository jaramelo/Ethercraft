//! Instruments the player leaves on the ground, and the geometry of
//! listening: one seismograph knows how far a tremor is, never from which
//! side; two leave a pair of places; three in a triangle settle it.
use crate::{core::seed::mix64, rendering::building_blocks, stations::StationKey};
use glam::{DVec2, DVec3};
use serde::{Deserialize, Serialize};

pub const MAX_INSTRUMENTS: usize = 64;
/// Two seismographs closer than this hear as one.
pub const APART_M: f64 = 250.0;
/// How well the distances must agree.
const AGREE_M: f64 = 60.0;
/// Seconds an instrument takes to settle after it is set down.
pub const SETTLE_S: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Seismograph,
    Weather,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Seismograph => "Sismógrafo",
            Self::Weather => "Estação ambiental",
        }
    }

    pub const fn block(self) -> u16 {
        match self {
            Self::Seismograph => building_blocks::SEISMOGRAPH,
            Self::Weather => building_blocks::WEATHER_STATION,
        }
    }

    pub fn of(block: u16) -> Option<Self> {
        [Self::Seismograph, Self::Weather].into_iter().find(|k| k.block() == block)
    }
}

/// One instrument set down by a player. What it reads is worked out from the
/// world, so only its place and its age are kept.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Instrument {
    pub key: StationKey,
    pub kind: Kind,
    /// Local time when it was set down, seconds.
    pub since: f64,
    /// Number told to the player.
    pub number: u16,
}

impl Instrument {
    pub fn valid(&self) -> bool {
        self.since.is_finite() && self.key.2.iter().all(|c| *c < 32)
    }

    pub fn name(&self) -> String {
        format!("{} {}", self.kind.label(), self.number)
    }

    /// Settled, and listening since when.
    pub fn listens_since(&self, now: f64) -> Option<f64> {
        // The clock was set back: it listens from now on.
        let since = if self.since > now { now - SETTLE_S } else { self.since };
        (now - since >= SETTLE_S).then_some(since + SETTLE_S)
    }
}

/// Where a tremor heard at these places and distances can have come from:
/// nothing for one listener, two mirrored places, or the only one.
pub fn locate(heard: &[(DVec3, f64)]) -> Vec<DVec3> {
    let mut apart: Vec<(DVec3, f64)> = Vec::new();
    for h in heard {
        if apart.iter().all(|a| a.0.distance(h.0) >= APART_M) {
            apart.push(*h);
        }
    }
    if apart.len() < 2 {
        return Vec::new();
    }
    // The widest pair crosses best.
    let mut pair = (0, 1);
    for i in 0..apart.len() {
        for j in i + 1..apart.len() {
            if apart[i].0.distance(apart[j].0) > apart[pair.0].0.distance(apart[pair.1].0) {
                pair = (i, j);
            }
        }
    }
    let home = apart[pair.0].0;
    let up = home.normalize();
    let (east, north) = crate::universe::v10::frame(up);
    let flat = |p: DVec3| DVec2::new((p - home).dot(east), (p - home).dot(north));
    let (b, ra, rb) = (flat(apart[pair.1].0), apart[pair.0].1, apart[pair.1].1);
    let d = b.length();
    let along = (ra * ra - rb * rb + d * d) / (2.0 * d);
    let side = (ra * ra - along * along).max(0.0).sqrt();
    let (x, y) = (b / d, DVec2::new(-b.y, b.x) / d);
    let radius = home.length();
    let place = |s: f64| {
        let q = x * along + y * s;
        (home + east * q.x + north * q.y).normalize() * radius
    };
    let mut spots = vec![place(side), place(-side)];
    if side * 2.0 < AGREE_M {
        spots.truncate(1);
    }
    // Whoever else heard it tells the two apart.
    let off = |p: &DVec3| apart.iter().map(|(at, r)| (p.distance(*at) - r).abs()).fold(0.0, f64::max);
    if spots.len() == 2 && apart.len() > 2 && (off(&spots[0]) - off(&spots[1])).abs() > AGREE_M {
        spots.sort_by(|a, b| off(a).total_cmp(&off(b)));
        spots.truncate(1);
    }
    spots
}

/// Key of something heard, once and for all.
pub fn found_key(planet: u64, hash: u64) -> u64 {
    mix64(planet ^ hash.rotate_left(17) ^ 0x5345_4e53)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: f64 = 400_000.0;

    fn at(x: f64, y: f64) -> DVec3 {
        let up = DVec3::new(0.3, 0.8, 0.52).normalize();
        let (e, n) = crate::universe::v10::frame(up);
        (up * R + e * x + n * y).normalize() * R
    }

    fn hear(from: &[(f64, f64)], source: DVec3) -> Vec<(DVec3, f64)> {
        from.iter().map(|(x, y)| (at(*x, *y), at(*x, *y).distance(source))).collect()
    }

    #[test]
    fn three_listeners_in_a_triangle_find_the_source() {
        let source = at(5200.0, -2600.0);
        assert!(locate(&hear(&[(0.0, 0.0)], source)).is_empty());
        assert!(locate(&hear(&[(0.0, 0.0), (100.0, 40.0)], source)).is_empty(), "side by side they are one");
        let two = locate(&hear(&[(0.0, 0.0), (900.0, 0.0)], source));
        assert_eq!(two.len(), 2);
        assert!(two.iter().any(|p| p.distance(source) < 30.0));
        // In a line the mirrored place stays possible.
        assert_eq!(locate(&hear(&[(0.0, 0.0), (900.0, 0.0), (1800.0, 0.0)], source)).len(), 2);
        let three = locate(&hear(&[(0.0, 0.0), (900.0, 0.0), (300.0, 800.0)], source));
        assert_eq!(three.len(), 1);
        assert!(three[0].distance(source) < 30.0, "{}", three[0].distance(source));
    }

    #[test]
    fn it_settles_first_and_survives_a_clock_set_back() {
        let i = Instrument { key: (1, crate::voxel::chunk::ChunkPos::new(0, 0, 0), [0; 3]), kind: Kind::Weather, since: 100.0, number: 1 };
        assert_eq!(i.listens_since(110.0), None);
        assert_eq!(i.listens_since(130.0), Some(120.0));
        assert!(i.listens_since(5.0).is_some());
        assert_eq!(Kind::of(Kind::Weather.block()), Some(Kind::Weather));
        assert_eq!(Kind::of(1), None);
    }
}
