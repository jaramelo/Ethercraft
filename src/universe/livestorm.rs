//! Storms with something alive in them. Some rains over a living world glow
//! at night with what the clouds carry, and leave the plants shining; others
//! bring seeds from another part of the planet, which sprout for some days.
//! Greater ones, decades apart, settle newcomers on a piece of land for a
//! generation. All of it follows from the seed and the clock; the terrain
//! never changes.
use super::{
    climate_v10::{self, Extreme},
    cover_species as cover, food_plants, formation,
    planet::PlanetGenerator,
    props::{Prop, PropKind, PETAL_CUTOUT, SOLID_PROP},
    species,
    v10::{frame, noise, own_cell, unit},
};
use crate::{core::math::Vec3d, core::seed::mix64, simulation::environment::Weather};
use glam::DVec3;

const DOMAIN: u64 = 0x4c49_5645;
/// Seconds one kind of weather lasts, and metres it reaches, as in the sky.
pub const SHIFT_S: f64 = 120.0;
const FRONT_M: f64 = 2000.0;
/// Part of the shifts of rain that carry something, in common rains and in
/// extreme storms. Rare, so that the land mostly wears its own plants.
const ALIVE: f64 = 0.08;
const ALIVE_EXTREME: f64 = 0.16;
/// Local days until the plants of a passing rain are gone, or stop glowing.
pub const SPROUT_DAYS: f64 = 4.0;
pub const GLOW_DAYS: f64 = 1.0;
const CELL: f64 = 3600.0;
const WIDEST_M: f64 = 1400.0;
/// Years that settled newcomers hold the land, and until none is left.
const HOLD_YEARS: f64 = 30.0;
const GONE_YEARS: f64 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    Glow,
    Seeds,
}

impl Cargo {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Glow => "chuva luminosa",
            Self::Seeds => "chuva de sementes",
        }
    }
}

fn core(p: DVec3) -> Vec3d {
    Vec3d::new(p.x, p.y, p.z)
}

/// Key of the rain over a place at a time, the same for everybody under it.
pub fn shift_key(planet: u64, at: DVec3, time_s: f64) -> u64 {
    let front = (at.x / FRONT_M).floor() as i64;
    mix64(planet ^ DOMAIN ^ mix64((time_s / SHIFT_S).floor() as u64) ^ mix64(front as u64).rotate_left(21))
}

/// What the weather over a place carries, if anything.
pub fn cargo(planet: u64, at: DVec3, time_s: f64, sky: (Weather, Option<Extreme>)) -> Option<Cargo> {
    let wet = matches!(sky.0, Weather::Rain | Weather::ElectricStorm);
    if !wet || !formation::v10(planet) || !super::ecology::biosphere(planet) {
        return None;
    }
    let key = shift_key(planet, at, time_s);
    let chance = if sky.1.is_some() { ALIVE_EXTREME } else { ALIVE };
    (unit(key, 1) < chance).then_some(if unit(key, 2) < 0.5 { Cargo::Glow } else { Cargo::Seeds })
}

/// Living land up the wind that the seeds of `key` came from: its place and
/// biome. None when nothing there would stand the climate here.
pub fn origin(generator: &PlanetGenerator, radius: f64, at: DVec3, key: u64) -> Option<(DVec3, u16)> {
    let planet = generator.seed();
    let up = at.normalize();
    let warm = food_plants::temperature(planet, radius, up * radius);
    let blows = climate_v10::wind(planet, up, 0.0);
    let base = if blows.length_squared() > 0.5 { -blows } else { frame(up).0 };
    let own = generator.biome_at(core(up * radius)).surface_id();
    (0..10_u64).find_map(|k| {
        let h = mix64(key ^ k.wrapping_mul(0x9e37_79b9));
        let turn = (unit(h, 1) - 0.5) * 1.6;
        let side = base * turn.cos() + up.cross(base) * turn.sin();
        let far = radius * (0.02 + 0.16 * unit(h, 2));
        let place = (up * radius + side * far).normalize();
        let column = generator.column(core(place), radius);
        if column.liquid().is_some_and(|(_, level)| level > column.ground()) || !species::inhabited(planet, column.biome()) {
            return None;
        }
        let biome = generator.biome_at(core(place * column.ground())).surface_id();
        let fits = (food_plants::temperature(planet, radius, place * radius) - warm).abs() < 18.0;
        // Later tries settle for a neighbour of the same biome.
        (fits && (biome != own || k > 5)).then_some((place * column.ground(), biome))
    })
}

/// Newcomers on a piece of land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sown {
    pub key: u64,
    /// Where they are from.
    pub from: DVec3,
    pub biome: u16,
    /// Part of the low plants that are theirs.
    pub share: f64,
    /// Centre and reach; none when the rain fell everywhere around.
    pub bed: Option<(DVec3, f64)>,
}

impl Sown {
    /// Its share at a place: uneven, and thinner at the edge.
    pub fn at(&self, p: DVec3) -> f64 {
        let edge = self.bed.map_or(1.0, |(c, reach)| ((1.0 - p.distance(c) / reach) * 4.0).clamp(0.0, 1.0));
        if edge <= 0.0 {
            return 0.0;
        }
        let patch = 0.5 + noise(self.key, DOMAIN, p, 1.0 / 14.0) * 0.5;
        (self.share * edge * (0.35 + 1.3 * patch)).clamp(0.0, 0.95)
    }

    fn species(&self, planet: u64, kind: PropKind, id: u64) -> u64 {
        cover::at(planet, self.biome, kind, self.from, id)
    }

    /// Did this plant come with them?
    pub fn owns(&self, planet: u64, p: &Prop) -> bool {
        p.species.is_some_and(|s| s.id == self.species(planet, p.kind, p.id))
    }
}

/// How many of the plants are newcomers `days` after a passing rain began.
pub fn sprouting(days: f64) -> f64 {
    let grow = (days / 0.12).clamp(0.0, 1.0);
    0.5 * grow * (1.0 - days / SPROUT_DAYS).clamp(0.0, 1.0)
}

/// The same `years` after a great storm.
pub fn settled(years: f64) -> f64 {
    let grow = (years / 3.0).clamp(0.0, 1.0);
    let fade = ((GONE_YEARS - years) / (GONE_YEARS - HOLD_YEARS)).clamp(0.0, 1.0);
    0.7 * grow * fade
}

/// A piece of land that great storms sow again and again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    pub hash: u64,
    pub center: DVec3,
    pub reach: f64,
}

impl Bed {
    /// Years since the last great storm, and between two.
    pub fn since(&self, year: f64) -> (f64, f64) {
        let every = 70.0 + 130.0 * unit(self.hash, 5);
        ((year / every + unit(self.hash, 6)).rem_euclid(1.0) * every, every)
    }

    /// Each storm brings plants from somewhere else.
    pub fn key(&self, year: f64) -> u64 {
        let every = self.since(year).1;
        mix64(self.hash ^ ((year / every + unit(self.hash, 6)).floor() as i64 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
    }
}

/// Every bed that touches the ground within `reach` of `at`.
pub fn beds(planet: u64, radius: f64, at: DVec3, reach: f64) -> Vec<Bed> {
    // Newer worlds only, like every other change that decades bring.
    if !formation::v14(planet) || !super::ecology::biosphere(planet) {
        return Vec::new();
    }
    let q = at.normalize() * radius;
    let (east, north) = frame(q.normalize());
    let rings = ((reach + WIDEST_M) / CELL).ceil() as i32;
    let mut found: Vec<Bed> = Vec::new();
    for x in -2 * rings..=2 * rings {
        for y in -2 * rings..=2 * rings {
            let probe = (q + (east * f64::from(x) + north * f64::from(y)) * CELL * 0.5).normalize() * radius;
            let Some(cell) = own_cell(planet, DOMAIN, probe, radius, CELL, 0.0) else { continue };
            let size = 600.0 + (WIDEST_M - 600.0) * unit(cell.hash, 4);
            if cell.center.distance(q) < reach + size && !found.iter().any(|b| b.hash == cell.hash) {
                found.push(Bed { hash: cell.hash, center: cell.center, reach: size });
            }
        }
    }
    found.sort_by_key(|b| b.hash);
    found
}

fn low(p: &Prop) -> bool {
    p.cutout != SOLID_PROP && p.cutout != u16::from(PETAL_CUTOUT) && matches!(p.kind, PropKind::Grass | PropKind::Fern | PropKind::Flower)
}

/// Newcomers take the place of some low plants. Place, identity and yield of
/// each stay, so that picking and regrowth do not change.
pub fn sow(props: &mut [Prop], planet: u64, sown: &[Sown]) {
    for p in props.iter_mut().filter(|p| low(p) && p.species.is_some()) {
        let Some(s) = sown.iter().find(|s| unit(p.id ^ s.key, 7) < s.at(p.position)) else { continue };
        // What travels on the wind flowers first.
        if mix64(p.id ^ s.key) % 3 == 0 {
            p.kind = PropKind::Flower;
        }
        let id = s.species(planet, p.kind, p.id);
        let genes = cover::genes(planet, id, p.kind);
        p.cutout = cover::sprite(id, p.kind);
        p.params.height = (genes.height_m * 1.2).clamp(0.4, 1.6);
        p.params.width = genes.width_m * 1.2;
        p.species = Some(cover::Species { id, genes });
    }
}

/// Plants wet by a glowing rain shine for a night.
pub fn shines(id: u64, share: f64) -> bool {
    unit(id, 0x474c) < share
}

pub fn light(props: &mut [Prop], share: f64) {
    if share <= 0.0 {
        return;
    }
    for p in props.iter_mut().filter(|p| low(p) || p.cutout != SOLID_PROP && matches!(p.kind, PropKind::Reeds | PropKind::Fungus)) {
        if shines(p.id, share) {
            p.emissive = p.emissive.max(1.4);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worlds() -> impl Iterator<Item = crate::universe::planet::Planet> {
        (0..40_u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(mix64(s ^ 0x4c53), 17, true).planets)
            .filter(|p| p.landable() && super::super::ecology::biosphere(p.seed))
    }

    #[test]
    fn some_rains_are_alive_and_only_where_there_is_life() {
        let p = worlds().next().unwrap();
        let at = DVec3::new(1.0, 0.2, 0.3).normalize() * p.radius_m;
        let rain = |e| (Weather::Rain, e);
        let count = |c| (0..2000).filter(|k| cargo(p.seed, at, f64::from(*k) * SHIFT_S + 1.0, rain(None)) == Some(c)).count();
        let (glow, seeds) = (count(Cargo::Glow), count(Cargo::Seeds));
        assert!((45..125).contains(&glow) && (45..125).contains(&seeds), "{glow} {seeds}");
        assert_eq!(cargo(p.seed, at, 5.0, rain(None)), cargo(p.seed, at, 115.0, rain(None)), "a whole shift is the same");
        let wild = (0..2000).filter(|k| cargo(p.seed, at, f64::from(*k) * SHIFT_S, rain(Some(Extreme::Hurricane))).is_some()).count();
        assert!(wild > glow + seeds, "{wild}");
        assert_eq!(cargo(p.seed, at, 5.0, (Weather::Clear, None)), None);
        let dead = crate::universe::star_system::StarSystem::generate_version(3, 17, true).planets.into_iter().find(|p| !super::super::ecology::biosphere(p.seed)).unwrap();
        assert!((0..200).all(|k| cargo(dead.seed, at, f64::from(k) * SHIFT_S, rain(None)).is_none()));
    }

    #[test]
    fn newcomers_are_species_of_the_land_they_came_from() {
        let mut seen = 0;
        for p in worlds().take(12) {
            let generator = PlanetGenerator::new(p.seed);
            for i in 0..6 {
                let up = DVec3::new(1.0, 0.05 * f64::from(i), 0.2).normalize();
                let at = up * generator.surface_radius(core(up), p.radius_m);
                let Some((from, biome)) = origin(&generator, p.radius_m, at, mix64(i as u64)) else { continue };
                assert_eq!(origin(&generator, p.radius_m, at, mix64(i as u64)), Some((from, biome)));
                assert!(from.distance(at) > p.radius_m * 0.015);
                let s = Sown { key: 5, from, biome, share: 0.5, bed: None };
                let before = crate::universe::ground_cover::discover(p.seed, p.radius_m, at);
                if before.iter().filter(|p| low(p) && p.species.is_some()).count() < 200 {
                    continue;
                }
                let mut after = before.clone();
                sow(&mut after, p.seed, &[s]);
                let new: Vec<_> = after.iter().filter(|a| s.owns(p.seed, a)).collect();
                let plants = before.iter().filter(|p| low(p) && p.species.is_some()).count();
                assert!(new.len() * 5 > plants && new.len() * 5 < plants * 4, "{} of {plants}", new.len());
                assert!(before.iter().zip(&after).all(|(a, b)| a.id == b.id && a.position == b.position && a.yields == b.yields));
                // The species really lives there.
                let (id, kind, hash) = (new[0].species.unwrap().id, new[0].kind, new[0].id);
                assert_eq!(id, cover::at(p.seed, generator.biome_at(core(from)).surface_id(), kind, from, hash));
                let mut none = before.clone();
                sow(&mut none, p.seed, &[Sown { bed: Some((at + up.cross(DVec3::Y) * 5000.0, 900.0)), ..s }]);
                assert_eq!(none.iter().filter(|a| s.owns(p.seed, a)).count(), before.iter().filter(|a| s.owns(p.seed, a)).count());
                seen += 1;
            }
        }
        assert!(seen >= 5, "{seen}");
    }

    #[test]
    fn beds_are_the_same_from_every_side_and_change_over_decades() {
        let p = worlds().find(|p| formation::v14(p.seed)).unwrap();
        let at = DVec3::new(1.0, 0.1, 0.1).normalize() * p.radius_m;
        let near = beds(p.seed, p.radius_m, at, 6000.0);
        assert!(!near.is_empty());
        for b in &near {
            assert!(beds(p.seed, p.radius_m, b.center, 0.0).contains(b));
            let (since, every) = b.since(1000.0);
            let struck = 1000.0 - since;
            assert!(b.since(struck + 0.01).0 < 0.02 && b.key(struck + 1.0) == b.key(1000.0) && b.key(struck - 1.0) != b.key(1000.0));
            assert!((70.0..=200.0).contains(&every));
        }
        assert!(settled(0.0) == 0.0 && settled(10.0) > 0.6 && settled(45.0) < 0.5 && settled(61.0) == 0.0);
        assert!(sprouting(0.0) == 0.0 && sprouting(0.2) > 0.4 && sprouting(SPROUT_DAYS) == 0.0);
    }
}
