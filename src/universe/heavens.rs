//! What the sky does to the ground: the shadow of the moon and of the rings,
//! the brightest moon, the stones of a meteor shower and the days when a whole
//! world flowers. The calendar of `atlas` says on which day; here is where and
//! at what hour. Nothing is stored: a place and a day always give the same.
use super::{atlas::{self, SkyEvent}, climate_v10, space_v10, v10::unit};
use crate::core::seed::{mix64, spatial_seed, unit_float};
use glam::DVec3;
use std::f64::consts::TAU;

/// Half of the eclipse seen from one place, in days.
pub const ECLIPSE_HALF: f64 = 0.08;
/// Apparent radius of the brightest moon, in radians; a giant one is larger.
const MOON_RAD: f64 = 0.030;
/// And of a gas giant seen from one of its moons.
pub const GIANT_RAD: f64 = 0.17;
/// Shower: moments of a day when stones may fall, and the regions they pick.
const MOMENTS: i64 = 90;
const REGION_M: f64 = 1000.0;
/// Seconds a stone burns in the air before it lands.
pub const BURN_S: f64 = 3.0;

/// Sunlight left by the moon at a place whose noon falls at `noon` (0..1) of
/// each day. The shadow goes round the world with the noon, so an eclipse of
/// the calendar is seen once from everywhere.
pub fn eclipse(seed: u64, moon: bool, day: f64, noon: f64) -> f64 {
    eclipse_hour(seed, moon, day, noon).map_or(1.0, |x| {
        let t = (1.0 - (x / ECLIPSE_HALF).abs()).max(0.0);
        1.0 - 0.92 * t * t * (3.0 - 2.0 * t)
    })
}

/// Days from the middle of today's eclipse here, if there is one.
fn eclipse_hour(seed: u64, moon: bool, day: f64, noon: f64) -> Option<f64> {
    let nearest = (day - noon).round();
    let happens = atlas::happens(seed, moon, false, SkyEvent::Eclipse, nearest as i64);
    happens.then_some(day - noon - nearest)
}

/// Middle of the next eclipse here, within so many days.
pub fn next_eclipse(seed: u64, moon: bool, day: f64, noon: f64, within: i64) -> Option<f64> {
    let first = (day - noon).ceil() as i64;
    (first..first + within).find(|d| atlas::happens(seed, moon, false, SkyEvent::Eclipse, *d)).map(|d| d as f64 + noon)
}

/// Sunlight left by the rings.
pub fn ring(seed: u64, position: DVec3, sun: DVec3) -> f64 {
    // On the ground: the distance to the middle is the radius of the world.
    space_v10::ring(seed).filter(|_| !space_v10::is_rogue(seed)).map_or(1.0, |r| 1.0 - space_v10::ring_shadow(&r, position.length().max(1.0), position, sun.normalize_or_zero()))
}

/// The brightest moon as seen from one place: its angle ahead of the sun and
/// its apparent radius. From a moon it is the gas giant (`body.1`) that is seen.
pub fn moon(seed: u64, body: (bool, bool), day: f64, noon: f64) -> Option<(f64, f64)> {
    let (moon, giant) = body;
    let (size, swollen) = if giant { (GIANT_RAD, 1.2) } else { (MOON_RAD, 1.7) };
    let period = atlas::moon_period(seed, moon)?;
    let close = atlas::happens(seed, moon, false, SkyEvent::GiantMoon, day.floor() as i64);
    let orbit = ((day / period + 0.5).rem_euclid(1.0) - 0.5) * TAU;
    let angle = eclipse_hour(seed, moon, day, noon).map_or(orbit, |x| {
        // Crosses the sun while the light fails, then rejoins its orbit
        // without a jump.
        let t = ((x.abs() - ECLIPSE_HALF) / (0.5 - ECLIPSE_HALF)).clamp(0.0, 1.0);
        let away = t * t * (3.0 - 2.0 * t);
        x / ECLIPSE_HALF * 1.5 * size * (1.0 - away) + orbit * away
    });
    Some((angle, if close { size * swollen } else { size }))
}

/// One stone of a shower.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fall {
    pub hash: u64,
    /// Direction of the place it hits.
    pub to: DVec3,
    /// When it lands, in local days.
    pub day: f64,
    /// Radius of the crater, metres.
    pub size: f64,
}

/// Stones that land in (from, to], in days, in the regions around a place.
pub fn falls(seed: u64, radius: f64, near: DVec3, from: f64, to: f64) -> Vec<Fall> {
    let mut out = Vec::new();
    let steps = MOMENTS as f64;
    let (first, last) = ((from * steps).floor() as i64, (to * steps).floor() as i64);
    let here = (near.normalize() * radius / REGION_M).floor().as_i64vec3();
    for moment in first..=last {
        if !atlas::happens(seed, false, false, SkyEvent::MeteorShower, moment.div_euclid(MOMENTS)) {
            continue;
        }
        for i in 0..27 {
            let c = here + glam::I64Vec3::new(i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1);
            let hash = mix64(spatial_seed(seed, 0x4641_4c4c, c.x, c.y, c.z) ^ moment as u64);
            let roll = |salt: u64| unit_float(mix64(hash ^ salt));
            let day = (moment as f64 + roll(1)) / steps;
            if day <= from || day > to || roll(2) > 0.4 {
                continue;
            }
            let p = (c.as_dvec3() + DVec3::new(roll(3), roll(4), roll(5))) * REGION_M;
            // Only regions that the ground crosses, each stone once.
            let to = p.normalize();
            if (to * radius / REGION_M).floor().as_i64vec3() == c {
                out.push(Fall { hash, to, day, size: 2.0 + 2.5 * roll(6).powi(3) });
            }
        }
    }
    out.sort_by(|a, b| a.day.total_cmp(&b.day));
    out
}

/// How much of a living world is in flower at a place, 0..1. With seasons, a
/// few days of each spring (or of the first rains); without them, the plants
/// answer to the giant moon.
pub fn bloom(seed: u64, moon: bool, dir: DVec3, day: f64) -> f64 {
    if !super::ecology::biosphere(seed) || !super::formation::v10(seed) {
        return 0.0;
    }
    let year = climate_v10::year_days(seed);
    let phase = (day / year).rem_euclid(1.0);
    let since = match climate_v10::seasons(seed) {
        0 => {
            let d = day.floor();
            return if atlas::happens(seed, moon, false, SkyEvent::GiantMoon, d as i64) { swell(day - d) } else { 0.0 };
        }
        2 => phase,
        // Spring opens the year of the north and the second half in the south.
        _ if climate_v10::latitude(seed, dir) >= 0.0 => phase,
        _ => (phase + 0.5).rem_euclid(1.0),
    };
    // Between a tenth and a quarter of the year after the season turned.
    let length = 0.10 + 0.06 * unit(seed, 0x424c_4f4f);
    swell((since - 0.03) / length)
}

/// Rises and falls inside 0..1.
fn swell(t: f64) -> f64 {
    if !(0.0..=1.0).contains(&t) {
        return 0.0;
    }
    let edge = (t.min(1.0 - t) / 0.2).min(1.0);
    edge * edge * (3.0 - 2.0 * edge)
}

/// First day from now on when a place is in flower, looking half a day at a time.
pub fn next_bloom(seed: u64, moon: bool, dir: DVec3, day: f64, within: f64) -> Option<f64> {
    (0..(within * 4.0) as i64).map(|i| day + i as f64 * 0.25).find(|d| bloom(seed, moon, dir, *d) > 0.3)
}

/// The flowers of the season: part of the low plants shows them. Identity,
/// place and yield stay, so picking and regrowth do not change.
pub fn flower(props: &mut [super::props::Prop], planet: u64, share: f64) {
    use super::{cover_species as cover, props::{PropKind, SOLID_PROP}};
    if share <= 0.0 {
        return;
    }
    let generator = super::planet::PlanetGenerator::new(planet);
    for p in props {
        let leafy = matches!(p.kind, PropKind::Grass | PropKind::Fern) && p.cutout != SOLID_PROP;
        if !leafy || unit_float(mix64(p.id ^ 0x42_4c4f_4f4d)) >= share * 0.55 {
            continue;
        }
        let biome = generator.biome_at(crate::core::math::Vec3d::new(p.position.x, p.position.y, p.position.z));
        let id = cover::at(planet, biome.surface_id(), PropKind::Flower, p.position, p.id);
        let genes = cover::genes(planet, id, PropKind::Flower);
        p.kind = PropKind::Flower;
        // One in three lies as a carpet of petals; the rest stand at their
        // best, above the grass they grew from.
        if mix64(p.id ^ 0x5045_5441) % 3 == 0 {
            p.cutout = u16::from(super::props::PETAL_CUTOUT);
            p.params.width = 1.1 + genes.width_m * 0.5;
            p.species = None;
            continue;
        }
        p.cutout = cover::sprite(id, PropKind::Flower);
        p.params.height = (genes.height_m * 1.3).clamp(0.5, 1.2);
        p.params.width = genes.width_m * 1.4;
        p.species = Some(cover::Species { id, genes });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation::V10_MARKER, props::PropKind, star_system::StarSystem};

    fn world(i: u64) -> u64 {
        V10_MARKER | (2 << 40) | (288 << 28) | i
    }

    #[test]
    fn a_world_without_a_star_has_nothing_to_eclipse() {
        let rogues: Vec<u64> = (0..60_u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5247), 17, false).planets)
            .map(|p| p.seed)
            .filter(|s| space_v10::is_rogue(*s))
            .collect();
        assert!(!rogues.is_empty());
        for seed in rogues {
            assert!(next_eclipse(seed, true, 0.0, 0.5, 400).is_none() && moon(seed, (true, true), 3.0, 0.5).is_none());
            assert_eq!(ring(seed, DVec3::X * 6.0e6, DVec3::Y), 1.0);
        }
    }

    #[test]
    fn every_place_sees_the_eclipse_of_the_calendar_once_at_its_noon() {
        let seed = (0..500).map(world).find(|s| (0..200).any(|d| atlas::happens(*s, true, false, SkyEvent::Eclipse, d))).unwrap();
        let day = (0..200).find(|d| atlas::happens(seed, true, false, SkyEvent::Eclipse, *d)).unwrap() as f64;
        for noon in [0.0, 0.25, 0.5, 0.93] {
            assert!(eclipse(seed, true, day + noon, noon) < 0.1, "noon {noon}");
            assert!(eclipse(seed, true, day + noon + 0.1, noon) == 1.0 && eclipse(seed, true, day + noon - 0.1, noon) == 1.0);
            assert_eq!(eclipse(seed, false, day + noon, noon), 1.0, "moonless world eclipsed");
            assert!((next_eclipse(seed, true, day - 0.5, noon, 5).unwrap() - day - noon).abs() < 1e-9);
            // The disc never jumps on its way there and back.
            for i in 0..2000 {
                let t = day + noon - 1.0 + f64::from(i) * 0.001;
                let at = |t: f64| moon(seed, (true, true), t, noon).unwrap().0;
                let step = (at(t + 0.001) - at(t) + TAU / 2.0).rem_euclid(TAU) - TAU / 2.0;
                assert!(step.abs() < 0.05, "jump of {step} at {t}");
            }
            // The disc that is drawn covers the sun just then.
            for giant in [false, true] {
                assert!(moon(seed, (true, giant), day + noon, noon).unwrap().0.abs() < 1e-9);
                let (angle, size) = moon(seed, (true, giant), day + noon + ECLIPSE_HALF, noon).unwrap();
                assert!(angle.abs() > size * 1.2);
            }
        }
    }

    #[test]
    fn stones_fall_only_on_shower_days_and_the_same_for_everybody() {
        let seed = world(3);
        let day = (0..60).find(|d| atlas::happens(seed, false, false, SkyEvent::MeteorShower, *d)).unwrap() as f64;
        let radius = 900_000.0;
        let near = DVec3::new(0.4, 0.7, -0.6).normalize() * radius;
        let all = falls(seed, radius, near, day, day + 1.0);
        let close = all.iter().filter(|f| (f.to * radius).distance(near) < 500.0).count();
        assert!((5..80).contains(&close), "{close} within 500 m");
        assert!(falls(seed, radius, near, day - 3.0, day).is_empty());
        // Cut in slices, or seen by somebody 300 m away: the same stones.
        let mut cut: Vec<Fall> = (0..200).flat_map(|i| falls(seed, radius, near, day + f64::from(i) / 200.0, day + f64::from(i + 1) / 200.0)).collect();
        cut.sort_by(|a, b| a.day.total_cmp(&b.day));
        assert_eq!(cut, all);
        let friend = (near + near.any_orthonormal_vector() * 300.0).normalize() * radius;
        let theirs = falls(seed, radius, friend, day, day + 1.0);
        assert!(all.iter().filter(|f| (f.to * radius).distance(near) < 500.0).all(|f| theirs.contains(f)));
    }

    #[test]
    fn a_living_world_flowers_for_a_few_days_of_its_year() {
        let planets: Vec<_> = (0..60).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x51), 17, false).planets).filter(|p| crate::universe::ecology::biosphere(p.seed)).collect();
        let seasonal = planets.iter().find(|p| climate_v10::seasons(p.seed) == 4).unwrap().seed;
        let year = climate_v10::year_days(seasonal);
        let pole = climate_v10::pole(seasonal);
        let days = |dir: DVec3| (0..400).filter(|i| bloom(seasonal, false, dir, f64::from(*i) / 400.0 * year) > 0.3).map(|i| i / 200).collect::<Vec<_>>();
        let (north, south) = (days(pole), days(-pole));
        assert!((20..80).contains(&north.len()), "{} of 400", north.len());
        assert!(north.iter().all(|h| *h == 0) && south.iter().all(|h| *h == 1), "spring in each half of the year");
        let dead = (0..60).flat_map(|s| StarSystem::generate_version(mix64(s), 17, false).planets).find(|p| !crate::universe::ecology::biosphere(p.seed)).unwrap().seed;
        assert!((0..100).all(|d| bloom(dead, true, DVec3::X, f64::from(d) * 0.3) == 0.0));
    }

    #[test]
    fn flowers_open_without_moving_or_renaming_a_plant() {
        let p = (0..60).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x51), 17, false).planets).find(|p| {
            crate::universe::ecology::biosphere(p.seed) && !crate::universe::ground_cover::discover(p.seed, p.radius_m, DVec3::X * p.radius_m).is_empty()
        }).unwrap();
        let wild = crate::universe::ground_cover::discover(p.seed, p.radius_m, DVec3::X * p.radius_m);
        let count = |v: &[crate::universe::props::Prop]| v.iter().filter(|p| p.kind == PropKind::Flower).count();
        let (mut half, mut full, mut none) = (wild.clone(), wild.clone(), wild.clone());
        flower(&mut none, p.seed, 0.0);
        flower(&mut half, p.seed, 0.5);
        flower(&mut full, p.seed, 1.0);
        assert_eq!(count(&none), count(&wild));
        assert!(count(&wild) < count(&half) && count(&half) < count(&full));
        assert!(wild.iter().zip(&full).all(|(a, b)| a.id == b.id && a.position == b.position && a.yields == b.yields));
    }
}
