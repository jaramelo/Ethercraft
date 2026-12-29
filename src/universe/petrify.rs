//! Rain that turns what it wets to stone. In some places of the living worlds
//! of v19 the water of the rain is full of lime: leaves, wood and ground
//! under the open sky are covered, and the edge of the stone moves outward for
//! decades. The generator lays none of it, so the land of v19 is what
//! it was; `game::petrify` writes the change as edits.
use super::{
    climate_v10::{self, Precip},
    food_plants, formation,
    planet::PlanetGenerator,
    props::Prop,
    v10::{frame, noise, own_cell, unit},
};
use crate::core::{math::Vec3d, seed::mix64};
use glam::DVec3;

const DOMAIN: u64 = 0x5354_4f4e;
const CELL: f64 = 5000.0;
/// No stone reaches farther than this from the centre.
pub const WIDEST_M: f64 = 220.0;
/// Years in the rain until a trunk is stone, and until the ground is.
pub const WOOD_YEARS: f64 = 12.0;
pub const GROUND_YEARS: f64 = 3.0;
/// Years for a quarter of a block of crust, and how many quarters pile up.
const LAYER_YEARS: f64 = 9.0;
const THICKEST: f64 = 8.0;

/// A place where it rains lime.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub hash: u64,
    pub center: DVec3,
    start: f64,
    /// Metres that the edge moves in a year.
    pub pace: f64,
    widest: f64,
}

impl Region {
    /// How far the stone reaches in a year of the world.
    pub fn reach(&self, year: f64) -> f64 {
        (self.start + self.pace * year).min(self.widest)
    }

    pub fn grows(&self, year: f64) -> bool {
        self.reach(year) < self.widest
    }

    /// Metres from the centre along the ground, with an uneven edge.
    fn from_center(&self, p: DVec3) -> f64 {
        let q = p.normalize() * self.center.length();
        q.distance(self.center) + (noise(self.hash, DOMAIN, q, 1.0 / 23.0) - 0.5) * 24.0
    }

    /// Does it rain lime here, now or some day?
    pub fn covers(&self, p: DVec3) -> bool {
        self.from_center(p) < self.widest
    }

    /// Years that a place has been in the stone; negative before.
    pub fn age(&self, p: DVec3, year: f64) -> f64 {
        let far = self.from_center(p);
        if far > self.widest { f64::NEG_INFINITY } else { year + (self.start - far) / self.pace }
    }

    /// Quarters of a block of crust on ground that has been here this long.
    pub fn crust(&self, p: DVec3, age: f64) -> u8 {
        let q = p.normalize() * self.center.length();
        let uneven = 0.4 + 1.2 * noise(self.hash ^ 1, DOMAIN, q, 1.0 / 5.0);
        ((age - GROUND_YEARS) / LAYER_YEARS * uneven).clamp(0.0, THICKEST) as u8
    }
}

/// The region whose stone may reach this place. A place belongs to one only.
pub fn at(planet: u64, radius: f64, p: DVec3) -> Option<Region> {
    if !formation::v19(planet) || !super::ecology::biosphere(planet) || formation::is_flesh_world(planet) || p == DVec3::ZERO {
        return None;
    }
    let q = p.normalize() * radius;
    let cell = own_cell(planet, DOMAIN, q, radius, CELL, WIDEST_M + 40.0)?;
    let k = food_plants::temperature(planet, radius, cell.center);
    let rains = climate_v10::precipitation(super::planet_class::class_of(planet).id, k, false) == Precip::Rain && (276.0..330.0).contains(&k);
    // Nobody lands inside one.
    let clear = cell.center.distance(DVec3::X * radius) > WIDEST_M + 200.0;
    (rains && clear && unit(cell.hash, 4) < 0.7 && cell.center.distance(q) < WIDEST_M + 40.0).then(|| Region {
        hash: cell.hash,
        center: cell.center,
        start: 45.0 + 45.0 * unit(cell.hash, 5),
        pace: 0.8 + 1.2 * unit(cell.hash, 6),
        widest: 150.0 + (WIDEST_M - 150.0) * unit(cell.hash, 7),
    })
}

/// The closest one with its centre on dry land.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Region> {
    let planet = generator.seed();
    if !formation::v19(planet) || !super::ecology::biosphere(planet) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = frame(up);
    let dry = |r: &Region| {
        let d = r.center.normalize();
        generator.liquid_over(Vec3d::new(d.x, d.y, d.z), radius).is_none()
    };
    // Steps shorter than a region, in a spiral.
    (0..60_000).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 190.0, f64::from(i) * 2.399_963);
        let p = up * radius + (east * turn.cos() + north * turn.sin()) * r;
        at(planet, radius, p).filter(dry)
    })
}

/// Low plants do not live in the crust.
pub fn smother(props: &mut Vec<Prop>, planet: u64, radius: f64, anchor: DVec3, year: f64) {
    if !formation::v19(planet) || anchor == DVec3::ZERO {
        return;
    }
    // Plants reach 150 m from the anchor, so another region may touch them.
    let mut known: Vec<Region> = Vec::new();
    let (east, north) = frame(anchor.normalize());
    for x in -2..=2 {
        for y in -2..=2 {
            let probe = anchor + (east * f64::from(x) + north * f64::from(y)) * 90.0;
            known.extend(at(planet, radius, probe).filter(|r| !known.contains(r)).as_slice());
        }
    }
    if known.is_empty() {
        return;
    }
    props.retain(|p| p.species.is_none() || !known.iter().any(|r| r.age(p.position, year) > GROUND_YEARS * unit(mix64(p.id), 9)));
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..80_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5354), formation::V19, true).planets).filter(|p| p.landable() && super::super::ecology::biosphere(p.seed))
    }

    #[test]
    fn it_rains_stone_on_v19_worlds_and_on_nothing_older() {
        let mut found = 0;
        for p in worlds().take(20) {
            let g = PlanetGenerator::new(p.seed);
            let Some(r) = closest(&g, p.radius_m, DVec3::X) else { continue };
            found += 1;
            println!("STONE at {:.0} m, pace {:.2}", r.center.distance(DVec3::X * p.radius_m), r.pace);
            assert_eq!(at(p.seed, p.radius_m, r.center), Some(r));
            // Seen the same from everywhere it reaches.
            let (e, n) = frame(r.center.normalize());
            for k in 0..24 {
                let turn = f64::from(k) * 0.2618;
                let q = r.center + (e * turn.cos() + n * turn.sin()) * WIDEST_M;
                assert_eq!(at(p.seed, p.radius_m, q), Some(r));
            }
            assert!(at(p.seed & 0x0000_ffff_ffff_ffff | 0xA382 << 48, p.radius_m, r.center).is_none());
        }
        assert!(found > 8, "{found}");
    }

    #[test]
    fn the_edge_moves_outward_and_stops() {
        let (p, r) = worlds().find_map(|p| Some((p.clone(), closest(&PlanetGenerator::new(p.seed), p.radius_m, DVec3::X)?))).unwrap();
        let e = frame(r.center.normalize()).0;
        let out = |d: f64| (r.center + e * d).normalize() * p.radius_m;
        assert!(r.age(out(0.0), 0.0) > 15.0 && r.age(out(120.0), 0.0) < 0.0 && r.age(out(120.0), 150.0) > 0.0);
        assert!(r.age(out(260.0), 1e6) < 0.0 && !r.grows(1e4) && r.grows(0.0));
        assert!(r.reach(30.0) > r.reach(0.0) && r.reach(1e6) <= WIDEST_M);
        assert!((0..60).all(|d| r.crust(out(f64::from(d)), 1e4) <= 8 && r.crust(out(f64::from(d)), 2.0) == 0));
        assert!((0..60).any(|d| r.crust(out(f64::from(d)), 60.0) >= 3));
    }
}
