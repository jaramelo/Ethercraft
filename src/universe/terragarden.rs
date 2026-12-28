//! Abandoned terraforming gardens (worldgen v18). People set them up on worlds
//! with air to spare: three processor towers, eight beds under glass and a
//! core that would mend the land around it. Each project stopped halfway for
//! one of three reasons. The core still answers (see `game::terragarden`), and
//! until somebody gives it what it lacked, its worn machines let the beds dry
//! and come back over the decades; all of it is worked out from the hash.
use crate::core::math::SameHypot;
use super::{
    builders, formation, landmarks_v9, megaslots,
    planet::{Planet, PlanetGenerator},
    resonance, ruins, ruins_v9, structures_v10,
    v10::{frame, unit},
    vegetation::{BARK, FOLIAGE},
    wonders,
};
use crate::{
    core::{math::Vec3d, seed::mix64},
    rendering::building_blocks::{GLASS_FIRST, LAMP_FIRST, RESTORATION},
    simulation::turf::LOAM,
    voxel::{
        block::{Voxel, CHEST},
        chunk::{ChunkData, ChunkPos},
        cubesphere::Grid,
        interaction::Cell,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    f64::consts::TAU,
    sync::{Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4741_5244_454e;
const CELL: f64 = 2400.0;
const MARGIN: f64 = 50.0;
pub const BEDS: u8 = 8;
/// Edge of the paved ground.
const WIDE: f64 = 26.0;
/// Ring of the beds, and the glass tunnel over it.
const BED: (f64, f64) = (13.0, 23.0);
const TUNNEL: f64 = 6.4;
/// Tallest tower, and lowest voxel of the footing.
const TALL: f64 = 31.0;
const DEEP: f64 = -8.0;
/// Farthest a garden reaches from its centre.
pub const REACH: f64 = 34.0;
const CHUNK_HALF: f64 = 27.8;
const CONCRETE: u16 = 1037;
const MOSSY: u16 = 1131;
const RUBBLE: u16 = 1132;
const STEEL: u16 = 1124;
const OXIDE: u16 = 1126;
/// Red lamps on the towers that still have power.
const BEACON: u16 = LAMP_FIRST + 5;
/// Emerald turf, the one restoration stations lay too.
const GRASS: u16 = 149;
/// Mean temperature of the places where they tried, kelvin.
const CLIMATE_K: (f64, f64) = (210.0, 312.0);
const AIR_PA: f64 = 8000.0;
/// Share of its cycle that a bed left alone spends dry.
const DRY: f64 = 0.4;

/// Why the people of a garden left it halfway.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cause {
    /// Called to the War in the Sky before the last seeds came.
    War,
    /// The soil fell ill and everything planted died.
    Soil,
    /// The cell that kept the ground warm ran out.
    Cold,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Garden {
    pub hash: u64,
    /// Centre at ground level.
    pub base: DVec3,
    pub cause: Cause,
}

/// What a cell of the garden holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Set(Voxel),
    /// Only where the land has a hole.
    Footing,
    /// Turf or leaves of a bed: changes with the years.
    Living(u8, bool),
}

fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

/// A living cell of a bed, green or dry. `leaf` tells leaves from turf.
pub fn living(leaf: bool, green: bool) -> Voxel {
    match (leaf, green) {
        (true, true) => block(FOLIAGE),
        (true, false) => Voxel::AIR,
        (false, true) => block(GRASS),
        (false, false) => block(LOAM),
    }
}

impl Garden {
    /// `p` as (east, north, up) from the base.
    pub fn local(&self, p: DVec3) -> DVec3 {
        let up = self.base.normalize();
        let (east, north) = frame(up);
        let d = p - self.base;
        DVec3::new(d.dot(east), d.dot(north), d.dot(up))
    }

    pub fn world(&self, q: DVec3) -> DVec3 {
        let up = self.base.normalize();
        let (east, north) = frame(up);
        self.base + east * q.x + north * q.y + up * q.z
    }

    /// The cell of the core.
    pub fn core(&self, radius: f64) -> Cell {
        Cell::at(Grid::new(radius), self.world(DVec3::Z * 0.5))
    }

    fn chest(&self, radius: f64) -> Cell {
        let a = TAU * unit(self.hash, 31);
        Cell::at(Grid::new(radius), self.world(DVec3::new(a.cos() * 4.5, a.sin() * 4.5, 0.5)))
    }

    /// Kinds of plant that had arrived when it stopped.
    pub fn kinds(&self) -> u8 {
        match self.cause {
            Cause::War => 2 + (mix64(self.hash ^ 21) % 4) as u8,
            Cause::Soil => BEDS,
            Cause::Cold => 5 + (mix64(self.hash ^ 22) % 3) as u8,
        }
    }

    /// Fertiliser still in the ground, of `restoration::HUMUS`.
    pub fn humus(&self) -> u8 {
        if self.cause == Cause::Soil { 1 } else { crate::restoration::HUMUS }
    }

    /// Beds that are green in `year` with nobody there, one bit each.
    pub fn wild(&self, year: f64) -> u8 {
        if self.cause != Cause::War {
            return 0;
        }
        (0..self.kinds()).filter(|k| self.phase(*k, year) >= DRY).fold(0, |m, k| m | 1 << k)
    }

    /// Where a bed stands in its cycle, 0 to 1: dry first, then green.
    fn phase(&self, bed: u8, year: f64) -> f64 {
        let period = 130.0 + 150.0 * unit(self.hash, 23);
        (year / period + unit(self.hash, 24) + 0.035 * f64::from(bed)).rem_euclid(1.0)
    }

    /// Centre, radius at the foot and height of a tower; one is broken.
    fn tower(&self, i: u32) -> (f64, f64, f64, f64) {
        let a = TAU * (unit(self.hash, 25) + f64::from(i) / 3.0);
        let broken = i == (mix64(self.hash ^ 26) % 3) as u32;
        let height = if broken { 6.0 + 5.0 * unit(self.hash, 27) } else { 20.0 + 10.0 * unit(self.hash, 28 + u64::from(i)) };
        (a.cos() * 8.0, a.sin() * 8.0, 2.3, height)
    }

    fn roofed(&self, bed: u8) -> bool {
        !mix64(self.hash ^ 0x5246 ^ u64::from(bed)).is_multiple_of(3)
    }

    /// The part of the garden at `q`, or `None` where the land stays.
    pub fn part(&self, q: DVec3) -> Option<Part> {
        let r = q.x.same_hypot(q.y);
        if r > WIDE || q.z < DEEP || q.z > TALL + 1.0 {
            return None;
        }
        if q.z < -1.0 {
            return Some(Part::Footing);
        }
        let set = |id| Some(Part::Set(block(id)));
        let grain = mix64(self.hash ^ (q.x.floor() as i64 as u64) << 42 ^ (q.y.floor() as i64 as u64 & 0x1f_ffff) << 21 ^ (q.z.floor() as i64 as u64 & 0x1f_ffff));
        for i in 0..3 {
            let (x, y, wide, tall) = self.tower(i);
            let away = (q.x - x).same_hypot(q.y - y);
            // The top of the broken one is ragged.
            let top = if tall < 12.0 { tall - 2.5 * unit(grain, 1) } else { tall };
            if (0.0..top).contains(&q.z) && away < wide - 0.9 * (q.z / TALL) {
                let ring = (q.z.floor() as i64).rem_euclid(6) == 5;
                return set(if ring { OXIDE } else { STEEL });
            }
            if tall > 12.0 && (tall..tall + 1.0).contains(&q.z) && away < 0.8 {
                return set(BEACON);
            }
        }
        let turn = q.y.atan2(q.x).rem_euclid(TAU) / TAU * f64::from(BEDS);
        let bed = (turn as u8).min(BEDS - 1);
        // Metres to the middle of the closest path between two beds.
        let aside = (turn - turn.round()).abs() * TAU / f64::from(BEDS) * r;
        let on_bed = aside > 1.6 && (BED.0..BED.1).contains(&r);
        if q.z < 0.0 {
            return if on_bed {
                Some(Part::Living(bed, false))
            } else {
                set(match grain % 11 {
                    0 | 1 => MOSSY,
                    2 => RUBBLE,
                    _ => CONCRETE,
                })
            };
        }
        let middle = (BED.0 + BED.1) * 0.5;
        let across = r - middle;
        if aside > 1.6 && self.roofed(bed) {
            let shell = across.same_hypot(q.z);
            if (TUNNEL - 1.0..TUNNEL).contains(&shell) {
                // Steel at both ends and in the middle; the glass between
                // them has holes that grow from one place.
                let along = (turn.fract() - 0.5).abs() * TAU / f64::from(BEDS) * middle;
                let end = aside < 2.8;
                let hole = unit(mix64(self.hash ^ u64::from(bed) ^ 0x484f), 1);
                let worn = (turn.fract() - hole).abs() < 0.16 || grain % 100 < 14;
                return match (end || along < 0.6, worn) {
                    (true, _) => set(STEEL),
                    (false, true) => Some(Part::Set(Voxel::AIR)),
                    (false, false) => set(GLASS_FIRST),
                };
            }
        }
        // Two trees to a bed.
        for side in [0.32, 0.68] {
            let a = (f64::from(bed) + side) * TAU / f64::from(BEDS);
            let away = (q.x - a.cos() * middle).same_hypot(q.y - a.sin() * middle);
            if q.z < 3.0 && away < 0.6 {
                return set(BARK);
            }
            if DVec3::new(away, 0.0, (q.z - 3.6) * 1.2).length() < 1.9 && q.z >= 2.0 {
                return Some(Part::Living(bed, true));
            }
        }
        // Whatever hill was there, they levelled it.
        (q.z < 9.0).then_some(Part::Set(Voxel::AIR))
    }

    /// The cells that live and die with the beds: which bed, and leaf or turf.
    pub fn living_cells(&self, radius: f64) -> Vec<(ChunkPos, [u8; 3], u8, bool)> {
        let grid = Grid::new(radius);
        let core = self.core(radius);
        let wide = WIDE as i32 + 2;
        let mut out = Vec::new();
        for a in -wide..=wide {
            for b in -wide..=wide {
                for h in -3..=7 {
                    let (chunk, xyz) = grid.offset(core.chunk, core.xyz, [a, b, h]);
                    if let Some(Part::Living(bed, leaf)) = self.part(self.local(Cell { chunk, xyz }.center(grid))) {
                        out.push((chunk, xyz, bed, leaf));
                    }
                }
            }
        }
        out
    }

    fn silhouette(&self) -> Vec<landmarks_v9::Part> {
        let up = self.base.normalize();
        (0..3)
            .map(|i| {
                let (x, y, wide, tall) = self.tower(i);
                landmarks_v9::Part { base: self.world(DVec3::new(x, y, 0.0)), axis: up, length: tall, base_r: wide, top_r: wide - 0.9 * tall / TALL, block: STEEL }
            })
            .collect()
    }
}

/// Worlds worth the trouble: rock, air and a bearable cold. Dead ones were
/// tried far more often.
fn hosts(seed: u64, radius: f64) -> bool {
    if !formation::v18(seed) || radius <= 200_000.0 || formation::is_flesh_world(seed) || matches!(super::planet_class::class_of(seed).id, 5..=8 | 21 | 41 | 42) {
        return false;
    }
    let air = Planet::atmosphere_from_seed(seed);
    let share = match air.surface_temperature_k {
        // Frozen worlds are the most common; few were tried.
        k if k < crate::restoration::FROZEN_K => 0.35,
        _ if super::ecology::biosphere(seed) => 0.4,
        _ => 0.85,
    };
    air.surface_pressure_pa >= AIR_PA && (CLIMATE_K.0 - 25.0..=CLIMATE_K.1 + 20.0).contains(&air.surface_temperature_k) && unit(seed, DOMAIN) < share
}

pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3, reach: f64) -> Option<Garden> {
    let seed = generator.seed();
    if !hosts(seed, radius) {
        return None;
    }
    let q = p.normalize_or_zero() * radius;
    let (hash, center) = megaslots::cell_of(seed, DOMAIN, radius, q, CELL, MARGIN);
    if center.distance(q) > reach {
        return None;
    }
    settle(generator, radius, hash, center)
}

/// Every garden within `reach_m` of `near`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Garden> {
    let seed = generator.seed();
    if !hosts(seed, radius) {
        return Vec::new();
    }
    let q = near.normalize_or_zero() * radius;
    let mut centers = megaslots::cells_near(seed, DOMAIN, radius, q, reach_m, CELL, MARGIN);
    centers.sort_by(|a, b| a.1.distance_squared(q).total_cmp(&b.1.distance_squared(q)));
    centers.into_iter().filter_map(|(hash, center)| settle(generator, radius, hash, center)).collect()
}

/// Kept apart from the lookup: judging the ground is slow, and done once.
fn settle(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Garden> {
    type Key = (u64, u64, u64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Garden>>>> = OnceLock::new();
    if unit(hash, 7) > 0.7 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), hash);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(found) = known.lock().ok().and_then(|k| k.get(&key).copied()) {
        return found;
    }
    let found = judge(generator, radius, hash, center);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 8192 {
            k.clear();
        }
        k.insert(key, found);
    }
    found
}

fn judge(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Garden> {
    // Nobody lands on top of one.
    if center.distance(DVec3::X * radius) < 160.0 {
        return None;
    }
    let up = center.normalize();
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    let column = generator.column(core(up), radius);
    let ground = (column.ground() - radius).floor();
    if column.liquid().is_some_and(|(_, level)| level > column.ground() - 2.0) || generator.sea().is_some_and(|(_, level)| ground < level + 6.0) {
        return None;
    }
    let base = up * (radius + ground);
    let k = super::food_plants::temperature(generator.seed(), radius, base);
    if !(CLIMATE_K.0..=CLIMATE_K.1).contains(&k) {
        return None;
    }
    let cause = if k < crate::restoration::FROZEN_K {
        Cause::Cold
    } else if unit(hash, 9) < 0.62 {
        Cause::War
    } else {
        Cause::Soil
    };
    let garden = Garden { hash, base, cause };
    let level = (0..16).all(|i| {
        let a = f64::from(i) * TAU / 8.0;
        let r = if i < 8 { WIDE } else { WIDE * 0.5 };
        let d = garden.world(DVec3::new(a.cos() * r, a.sin() * r, 0.0)).normalize();
        (generator.surface_radius(core(d), radius) - radius - ground).abs() < 4.5 && generator.liquid_over(core(d), radius).is_none()
    });
    if !level {
        return None;
    }
    // Ground taken by others, wonders, giants, nests or basalt.
    let taken = megaslots::slot_at(generator, radius, center).is_some_and(|s| match s.kind {
        megaslots::Use::Tree => s.center.distance(center) < 520.0,
        megaslots::Use::Nest => s.center.distance(center) < 350.0,
        _ => false,
    }) || !structures_v10::nearby(generator, radius, base, 140.0).is_empty()
        || !ruins_v9::sites_within(generator, radius, base, 75.0).is_empty()
        || !landmarks_v9::sites_within(generator, radius, base, 65.0).is_empty()
        || !builders::near(generator, radius, base, REACH + builders::REACH + 10.0).is_empty()
        || !resonance::near(generator, radius, base, REACH + resonance::REACH + 10.0).is_empty()
        || wonders::nearest_info(generator, radius, base, 1).is_some_and(|w| w.0.distance(base) < 160.0)
        || ruins::nearest(generator, radius, base, 1).is_some_and(|p| p.distance(base) < 110.0);
    (!taken).then_some(garden)
}

/// Ground where nothing grows by itself: the pavement and a crown around it.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    at(generator, radius, p, REACH).is_some_and(|g| {
        let q = g.local(p);
        q.x.same_hypot(q.y) < WIDE + 4.0
    })
}

/// High chunks of a garden, which the surface shell would skip as sky.
pub fn chunk_has_tower(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    at(generator, radius, chunk_center, REACH + CHUNK_HALF).is_some_and(|g| {
        let q = g.local(chunk_center);
        q.z > -CHUNK_HALF && q.z < TALL + CHUNK_HALF && q.x.same_hypot(q.y) < WIDE + CHUNK_HALF
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v18(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let middle = grid.chunk_center(pos);
    let Some(g) = at(generator, radius, middle, REACH + CHUNK_HALF) else { return };
    let z = g.local(middle).z;
    if z < DEEP - CHUNK_HALF || z > TALL + CHUNK_HALF {
        return;
    }
    let green = g.wild(0.0);
    for ([x, y, z], p) in builders::cells(grid, pos) {
        let (x, y, z) = (x.into(), y.into(), z.into());
        match g.part(g.local(p)) {
            Some(Part::Set(v)) => chunk.set(x, y, z, v),
            Some(Part::Living(bed, leaf)) => chunk.set(x, y, z, living(leaf, green & 1 << bed != 0)),
            Some(Part::Footing) if !chunk.get(x, y, z).is_solid() => chunk.set(x, y, z, block(RUBBLE)),
            _ => {}
        }
    }
    let mut put = |cell: Cell, v: Voxel| {
        if cell.chunk == pos {
            chunk.set(cell.xyz[0].into(), cell.xyz[1].into(), cell.xyz[2].into(), v);
        }
    };
    put(g.core(radius), block(RESTORATION));
    put(g.chest(radius), Voxel { state_data: ruins::LOOT_CHEST, ..block(CHEST) });
}

pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<landmarks_v9::Part> {
    near(generator, radius, from, reach_m).iter().flat_map(Garden::silhouette).collect()
}

/// The closest garden to `from`, looked for in ever wider rings.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Garden> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    if let Some(g) = near(generator, radius, from, 9000.0).into_iter().next() {
        return Some(g);
    }
    let up = from.normalize();
    let (east, north) = frame(up);
    (1..400).find_map(|i| {
        let (r, a) = (f64::from(i).sqrt() * 9000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * a.cos() + north * a.sin()) * r).normalize() * radius;
        near(generator, radius, p, 4000.0).into_iter().next()
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::star_system::StarSystem;

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..60_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4741), formation::V18, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    pub fn gardens() -> Vec<(PlanetGenerator, f64, Garden)> {
        worlds()
            .take(12)
            .flat_map(|p| {
                let g = PlanetGenerator::new(p.seed);
                near(&g, p.radius_m, DVec3::X * p.radius_m, 14_000.0).into_iter().map(move |f| (PlanetGenerator::new(p.seed), p.radius_m, f)).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn gardens_stand_on_some_v18_worlds_and_on_nothing_older() {
        let all = gardens();
        let count = |c: Cause| all.iter().filter(|g| g.2.cause == c).count();
        println!("GARDENS {} war {} soil {} cold {} of {} worlds", all.len(), count(Cause::War), count(Cause::Soil), count(Cause::Cold), worlds().count());
        assert!(count(Cause::War) > 5 && count(Cause::Soil) > 2 && count(Cause::Cold) > 2);
        for (g, r, f) in &all {
            assert_eq!(at(g, *r, f.world(DVec3::new(20.0, -20.0, 5.0)), REACH + CHUNK_HALF), Some(*f));
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA381 << 48);
            assert!(near(&old, *r, f.base, 500.0).is_empty(), "v17 keeps its land");
            assert!(f.local(f.core(*r).center(Grid::new(*r))).length() < 2.0);
        }
    }

    #[test]
    fn a_visitor_walks_from_outside_to_the_core() {
        for (_, _, g) in gardens().iter().take(12) {
            let open = |x: i32, y: i32, z: i32| match g.part(DVec3::new(f64::from(x) + 0.5, f64::from(y) + 0.5, f64::from(z) + 0.5)) {
                Some(Part::Set(v)) => v == Voxel::AIR,
                Some(Part::Living(_, leaf)) => leaf,
                _ => z >= 0,
            };
            let mut seen = std::collections::HashSet::from([(0_i32, 0_i32)]);
            let mut next = vec![(0_i32, 0_i32)];
            while let Some((x, y)) = next.pop() {
                for (a, b) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                    if a.abs() < 40 && b.abs() < 40 && open(a, b, 0) && open(a, b, 1) && seen.insert((a, b)) {
                        next.push((a, b));
                    }
                }
            }
            assert!(seen.contains(&(39, 39)), "no way in at {:x}", g.hash);
        }
    }

    #[test]
    fn beds_left_alone_dry_and_come_back_over_the_decades() {
        let all = gardens();
        let (_, radius, war) = all.iter().find(|g| g.2.cause == Cause::War).unwrap();
        let masks: Vec<u8> = (0..600).map(|y| war.wild(f64::from(y))).collect();
        let full = (1_u16 << war.kinds()) as u8 - 1;
        assert!(masks.contains(&0) && masks.contains(&full));
        assert!(masks.windows(2).all(|w| (w[0] ^ w[1]).count_ones() <= 2), "one after the other, not all at once");
        assert!(all.iter().filter(|g| g.2.cause != Cause::War).all(|g| g.2.wild(77.0) == 0));
        let cells = war.living_cells(*radius);
        for bed in 0..BEDS {
            assert!(cells.iter().filter(|c| c.2 == bed && !c.3).count() > 60 && cells.iter().filter(|c| c.2 == bed && c.3).count() > 15, "bed {bed}");
        }
    }

    #[test]
    fn the_land_holds_what_the_garden_says() {
        for cause in [Cause::War, Cause::Cold] {
            let (g, radius, f) = gardens().into_iter().find(|g| g.2.cause == cause).unwrap();
            let mut land: HashMap<ChunkPos, ChunkData> = HashMap::new();
            let mut get = |c: ChunkPos, x: [u8; 3]| land.entry(c).or_insert_with(|| ChunkData::generate(c, &g, radius)).get(x[0].into(), x[1].into(), x[2].into());
            let core = f.core(radius);
            assert_eq!(get(core.chunk, core.xyz).id, RESTORATION);
            let chest = f.chest(radius);
            assert_eq!((get(chest.chunk, chest.xyz).id, get(chest.chunk, chest.xyz).state_data), (CHEST, ruins::LOOT_CHEST));
            for (chunk, xyz, bed, leaf) in f.living_cells(radius) {
                assert_eq!(get(chunk, xyz), living(leaf, f.wild(0.0) & 1 << bed != 0));
            }
        }
    }
}
