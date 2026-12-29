//! The mistress of the woods: a parasite that takes a forest over from one
//! mother root. It puts its own leaves in the crowns, and after two decades
//! the trees live only through it: cut the root early and they recover, cut
//! it late and they die with it. The generator lays none of it, so the land
//! of v20 is what it was; `game::strangler` writes the change as edits.
use super::{
    formation, petrify,
    planet::PlanetGenerator,
    props::Prop,
    v10::{frame, noise, own_cell, unit},
};
use crate::core::{math::Vec3d, seed::mix64};
use glam::DVec3;

const DOMAIN: u64 = 0x4d49_5354;
/// The usual radius of a world falls in the middle of a cell of this size,
/// not on its border, where no region fits.
const CELL: f64 = 4300.0;
pub const WIDEST_M: f64 = 200.0;
/// How far around a region it is looked at.
const MARGIN_M: f64 = 60.0;
/// Years until a tree cannot live without the parasite.
pub const HOLD_YEARS: f64 = 20.0;
/// After the root dies: the trees that lived by it lose their leaves within
/// the first year, fall after these, and wild ones stand there after those.
pub const FALL_YEARS: f64 = 14.0;
pub const RETURN_YEARS: f64 = 30.0;
/// Share of trees that a place needs to feed one.
const WOODED: f64 = 0.15;
/// Part of the low plants that live in its shade.
const SHADE_KEEPS: f64 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub hash: u64,
    pub center: DVec3,
    start: f64,
    /// Metres that the edge moves in a year.
    pub pace: f64,
    widest: f64,
}

/// What the parasite does to a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    Free,
    /// Its leaves among those of the tree.
    Taken,
    /// The tree lives by it.
    Held,
    /// The root died early: the tree is itself again.
    Recovered,
    /// The root died late: a bare hollow trunk.
    Bare,
    Fallen,
    /// A wild forest grew again.
    Returned,
}

impl Region {
    pub fn reach(&self, year: f64) -> f64 {
        (self.start + self.pace * year).min(self.widest)
    }

    pub fn grows(&self, year: f64) -> bool {
        self.reach(year) < self.widest
    }

    fn from_center(&self, p: DVec3) -> f64 {
        let q = p.normalize() * self.center.length();
        q.distance(self.center) + (noise(self.hash, DOMAIN, q, 1.0 / 31.0) - 0.5) * 30.0
    }

    /// Years that a place has been under it; negative before.
    pub fn age(&self, p: DVec3, year: f64) -> f64 {
        let far = self.from_center(p);
        if far > self.widest { f64::NEG_INFINITY } else { year + (self.start - far) / self.pace }
    }

    /// State of the trees at a place, if the root died in the year `killed`.
    pub fn tree(&self, p: DVec3, year: f64, killed: Option<f64>) -> Tree {
        let end = killed.map_or(year, |k| k.min(year));
        let age = self.age(p, end);
        match killed.filter(|k| *k <= year).map(|k| year - k) {
            _ if age <= 0.0 => Tree::Free,
            None if age < HOLD_YEARS => Tree::Taken,
            None => Tree::Held,
            Some(since) if age < HOLD_YEARS => if since < 1.0 { Tree::Taken } else { Tree::Recovered },
            Some(since) if since >= RETURN_YEARS => Tree::Returned,
            Some(since) if since >= FALL_YEARS => Tree::Fallen,
            Some(_) => Tree::Bare,
        }
    }

    /// Part of the taken land where the trees live by the parasite.
    pub fn held_share(&self, year: f64) -> f64 {
        let old = (self.reach(year - HOLD_YEARS).max(0.0) / self.reach(year)).powi(2);
        // The edge that has stopped keeps ageing.
        if self.age(self.center, year) < HOLD_YEARS { 0.0 } else { old.min(1.0) }
    }
}

/// The region that may reach this place, in a forest that can feed it.
pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Region> {
    let planet = generator.seed();
    if !formation::v20(planet) || !super::ecology::biosphere(planet) || formation::is_flesh_world(planet) || p == DVec3::ZERO {
        return None;
    }
    let q = p.normalize() * radius;
    let cell = own_cell(planet, DOMAIN, q, radius, CELL, WIDEST_M + MARGIN_M)?;
    if cell.center.distance(q) >= WIDEST_M + MARGIN_M || cell.center.distance(DVec3::X * radius) < WIDEST_M + 200.0 {
        return None;
    }
    // Stone rain kills what it would live on.
    if petrify::at(planet, radius, cell.center).is_some() || !wooded(generator, radius, cell.center) {
        return None;
    }
    Some(Region {
        hash: cell.hash,
        center: cell.center,
        start: 30.0 + 25.0 * unit(cell.hash, 5),
        pace: 0.9 + 1.1 * unit(cell.hash, 6),
        widest: 140.0 + (WIDEST_M - 140.0) * unit(cell.hash, 7),
    })
}

fn wooded(generator: &PlanetGenerator, radius: f64, center: DVec3) -> bool {
    let (east, north) = frame(center.normalize());
    let trees = |x: f64, y: f64| {
        let up = (center + east * x + north * y).normalize();
        let core = Vec3d::new(up.x, up.y, up.z);
        if generator.liquid_over(core, radius).is_some() {
            return 0.0;
        }
        super::ecology::community(generator, radius, up * generator.surface_radius(core, radius)).trees
    };
    trees(0.0, 0.0) > 0.0 && [(0.0, 0.0), (40.0, 0.0), (-40.0, 0.0), (0.0, 40.0), (0.0, -40.0)].iter().map(|(x, y)| trees(*x, *y)).sum::<f64>() / 5.0 > WOODED
}

pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Region> {
    if !formation::v20(generator.seed()) || !super::ecology::biosphere(generator.seed()) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = frame(up);
    // Steps shorter than a region, in a spiral.
    (0..60_000).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 200.0, f64::from(i) * 2.399_963);
        at(generator, radius, up * radius + (east * turn.cos() + north * turn.sin()) * r)
    })
}

/// Few low plants live in the shade of the trees it holds.
pub fn shade(props: &mut Vec<Prop>, held: Option<(Region, Option<f64>)>, year: f64) {
    let Some((r, killed)) = held else { return };
    props.retain(|p| p.species.is_none() || unit(mix64(p.id), 11) < SHADE_KEEPS || r.tree(p.position, year, killed) != Tree::Held);
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..80_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4d49), formation::V20, true).planets).filter(|p| p.landable() && super::super::ecology::biosphere(p.seed))
    }

    #[test]
    fn it_lives_in_the_forests_of_v20_and_of_nothing_older() {
        let mut found = 0;
        for p in worlds().take(20) {
            let g = PlanetGenerator::new(p.seed);
            let Some(r) = closest(&g, p.radius_m, DVec3::X) else { continue };
            found += 1;
            println!("WOODS at {:.0} m, start {:.0} pace {:.2} widest {:.0}", r.center.distance(DVec3::X * p.radius_m), r.start, r.pace, r.widest);
            let (e, n) = frame(r.center.normalize());
            for k in 0..24 {
                let turn = f64::from(k) * 0.2618;
                assert_eq!(at(&g, p.radius_m, r.center + (e * turn.cos() + n * turn.sin()) * WIDEST_M), Some(r), "the same from everywhere it reaches");
            }
            let old = PlanetGenerator::new(p.seed & 0x0000_ffff_ffff_ffff | 0xA383 << 48);
            assert!(at(&old, p.radius_m, r.center).is_none());
        }
        assert!(found > 8, "{found}");
    }

    #[test]
    fn an_early_cut_saves_the_trees_and_a_late_one_fells_them() {
        let r = Region { hash: 5, center: DVec3::X * 6.0e6, start: 40.0, pace: 1.0, widest: 180.0 };
        let edge = (r.center + DVec3::Y * 90.0).normalize() * 6.0e6;
        assert_eq!((r.tree(edge, 0.0, None), r.tree(r.center, 0.0, None)), (Tree::Free, Tree::Held));
        let came = (0..200).map(f64::from).find(|y| r.tree(edge, *y, None) == Tree::Taken).unwrap();
        assert_eq!(r.tree(edge, came + 25.0, None), Tree::Held);
        let early = Some(came + 5.0);
        assert_eq!((r.tree(edge, came + 5.5, early), r.tree(edge, came + 7.0, early), r.tree(edge, came + 90.0, early)), (Tree::Taken, Tree::Recovered, Tree::Recovered));
        let late = came + 30.0;
        let at = |since: f64| r.tree(edge, late + since, Some(late));
        assert_eq!((at(0.5), at(13.0), at(20.0), at(31.0)), (Tree::Bare, Tree::Bare, Tree::Fallen, Tree::Returned));
        // A root cut before the edge came never reaches the place.
        assert_eq!(r.tree(edge, 500.0, Some(came - 1.0)), Tree::Free);
        assert!(r.held_share(0.0) < r.held_share(60.0) && r.held_share(400.0) == 1.0);
    }
}
