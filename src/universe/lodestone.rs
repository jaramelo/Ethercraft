//! Magnetic lodes (worldgen v20): a mountain of magnetite with needles around
//! it, all leaning toward it. The field bends every compass within
//! [`FIELD_M`], turns over once in some decades, and draws filings to the
//! needles, which grow. Position, field and growth come from the hash of the
//! place and the year; `game::lodestone` is what the player meets.
use super::{
    builders, formation, landmarks_v9, megaslots,
    planet::PlanetGenerator,
    resonance, ruins_v9, structures_v10, tell, terragarden,
    v10::{frame, own_cell, unit},
};
use crate::{
    core::{
        math::{SameHypot, Vec3d},
        seed::mix64,
    },
    rendering::building_blocks::MAGNETITE,
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
        interaction::Cell,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4c4f_4445;
const CELL: f64 = 6500.0;
/// Needles stand this close to the mother needle; the field goes farther.
const SPREAD_M: f64 = 210.0;
pub const FIELD_M: f64 = 520.0;
const NEEDLES: u64 = 46;
/// Dark ground around a foot.
const SKIRT: f64 = 3.5;
/// Years for a needle to grow a metre, and how many it may grow.
const GROW_YEARS: f64 = 12.0;
pub const GROWS: u8 = 8;
/// How deep a foot goes, for slopes.
const FOOT: i64 = 5;
/// Seconds that one state of the field lasts, and part that are storms.
pub const SHIFT_S: f64 = 120.0;
const STORMS: f64 = 0.14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Needle {
    pub hash: u64,
    /// Grid cell of the foot and height of the ground there.
    pub at: (i64, i64),
    pub floor: i64,
    height: f64,
    wide: f64,
    /// Cells it moves sideways for each one it rises.
    lean: (f64, f64),
}

impl Needle {
    pub fn height(&self, grown: u8) -> f64 {
        self.height + f64::from(grown)
    }

    /// Is this cell, counted from the foot, part of it?
    pub fn holds(&self, (dx, dy, h): (i64, i64, i64), grown: u8) -> bool {
        let tall = self.height(grown);
        if h < -FOOT || h as f64 >= tall {
            return false;
        }
        let z = h.max(0) as f64;
        let (x, y) = (dx as f64 - self.lean.0 * z, dy as f64 - self.lean.1 * z);
        let wide = self.wide + f64::from(grown) * 0.08;
        x.same_hypot(y) <= wide * (1.0 - z / tall) + 0.45
    }

    /// Cells sideways that it can take.
    pub fn span(&self) -> i64 {
        let lean = self.lean.0.abs().max(self.lean.1.abs());
        (self.wide + 1.5 + lean * self.height(GROWS)).ceil() as i64
    }

    fn voxel(&self, at: (i64, i64, i64)) -> Voxel {
        let grain = crate::core::seed::spatial_seed(self.hash, 0x4f52_4553, at.0, at.1, at.2);
        if grain % 9 == 0 { Voxel::IRON_ORE } else { MAGNET }
    }
}

const MAGNET: Voxel = Voxel { id: MAGNETITE, orientation: 0, state_data: 0 };

#[derive(Clone, Debug, PartialEq)]
pub struct Lode {
    pub hash: u64,
    pub face: usize,
    /// The mother needle first.
    pub needles: Vec<Needle>,
    /// Foot of the mother needle.
    pub base: DVec3,
}

impl Lode {
    /// Middle of a needle, `h` over its foot.
    pub fn point(&self, grid: Grid, n: &Needle, h: f64) -> DVec3 {
        let lean = |a: i64, l: f64| a as f64 + 0.5 + l * h;
        grid.world(self.face, lean(n.at.0, n.lean.0), lean(n.at.1, n.lean.1), n.floor as f64 + h)
    }

    pub fn cell(&self, grid: Grid, n: &Needle, (dx, dy, h): (i64, i64, i64)) -> Cell {
        Cell::at(grid, grid.world(self.face, (n.at.0 + dx) as f64 + 0.5, (n.at.1 + dy) as f64 + 0.5, (n.floor + h) as f64 + 0.5))
    }

    /// Strength of the field at a place, 0..1.
    pub fn strength(&self, p: DVec3) -> f64 {
        (1.0 - p.distance(self.base) / FIELD_M).clamp(0.0, 1.0)
    }

    /// Years between two turns of the field.
    pub fn period(&self) -> f64 {
        55.0 + 75.0 * unit(self.hash, 21)
    }

    /// Turns of the field up to a year; odd ones push the needle away.
    pub fn turns(&self, year: f64) -> i64 {
        (year / self.period() + unit(self.hash, 22)).floor() as i64
    }

    pub fn draws(&self, year: f64) -> bool {
        self.turns(year).rem_euclid(2) == 0
    }

    /// Radians that a compass is off at `p`, clockwise: `east` and `north`
    /// are the true ones there.
    pub fn deviation(&self, p: DVec3, year: f64, (east, north): (DVec3, DVec3)) -> f64 {
        let s = self.strength(p);
        let to = self.base - p;
        let flat = DVec3::new(to.dot(east), to.dot(north), 0.0).normalize_or_zero();
        let pull = 4.0 * s * s * if self.draws(year) { 1.0 } else { -1.0 };
        (flat.x * pull).atan2(1.0 + flat.y * pull)
    }

    /// Is the field in a storm at this time of the world?
    pub fn storm(&self, time_s: f64) -> bool {
        unit(mix64(self.hash ^ (time_s / SHIFT_S).floor() as i64 as u64), 23) < STORMS
    }

    /// Metres that a needle has grown by a year.
    pub fn grown(&self, n: &Needle, year: f64) -> u8 {
        ((year / GROW_YEARS * (0.6 + 0.8 * unit(n.hash, 5))).max(0.0) as u64).min(u64::from(GROWS)) as u8
    }
}

fn hosts(planet: u64, radius: f64) -> bool {
    formation::v20(planet) && radius > 200_000.0 && !formation::is_flesh_world(planet) && !matches!(super::planet_class::class_of(planet).id, 5..=8 | 21 | 41 | 42)
}

/// The lode whose field reaches a place (cached).
pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Arc<Lode>> {
    type Key = (u64, u64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Arc<Lode>>>>> = OnceLock::new();
    let planet = generator.seed();
    if p == DVec3::ZERO || !hosts(planet, radius) {
        return None;
    }
    let q = p.normalize() * radius;
    let cell = own_cell(planet, DOMAIN, q, radius, CELL, FIELD_M + 40.0)?;
    // The land rises a little over the sphere: 40 m of slack for it.
    if unit(cell.hash, 4) >= 0.75 || cell.center.distance(q) > FIELD_M + 40.0 {
        return None;
    }
    let known = KNOWN.get_or_init(Default::default);
    let key = (cell.hash, radius.to_bits());
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).cloned()) {
        return hit;
    }
    let found = resolve(generator, radius, cell.center, cell.hash).map(Arc::new);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 256 {
            k.clear();
        }
        k.insert(key, found.clone());
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, center: DVec3, hash: u64) -> Option<Lode> {
    // Nobody lands among the needles.
    if center.distance(DVec3::X * radius) < SPREAD_M + 120.0 {
        return None;
    }
    let grid = Grid::new(radius);
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    let up = center.normalize();
    let (east, north) = frame(up);
    let home = grid.locate(center);
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let middle = (home.a.floor() as i64, home.b.floor() as i64);
    if [middle.0, middle.1].iter().any(|c| *c < 300 || *c >= edge - 300) {
        return None;
    }
    let mut needles: Vec<Needle> = Vec::new();
    for i in 0..NEEDLES {
        let h = mix64(hash ^ i.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x4e45);
        let far = if i == 0 { 0.0 } else { 16.0 + (SPREAD_M - 16.0) * unit(h, 1).powf(0.8) };
        let turn = unit(h, 2) * std::f64::consts::TAU;
        let q = (center + (east * turn.cos() + north * turn.sin()) * far).normalize();
        let ground = generator.surface_radius(core(q), radius);
        let wet = generator.liquid_over(core(q), radius).is_some() || generator.sea().is_some_and(|(_, level)| ground - radius < level + 1.5);
        let p = q * ground;
        let spot = grid.locate(p);
        if wet || spot.face != home.face {
            if i == 0 {
                return None;
            }
            continue;
        }
        let at = (spot.a.floor() as i64, spot.b.floor() as i64);
        // Closer to the middle they are taller.
        let near = 1.0 - far / SPREAD_M;
        let (height, wide) = if i == 0 { (24.0 + 9.0 * unit(h, 3), 5.0) } else { (4.0 + 9.0 * near + 3.0 * unit(h, 3), 1.0 + 1.3 * near) };
        let to = ((middle.0 - at.0) as f64, (middle.1 - at.1) as f64);
        let long = to.0.same_hypot(to.1).max(1.0);
        let tilt = if i == 0 { 0.0 } else { 0.18 + 0.27 * unit(h, 4) };
        let n = Needle { hash: h, at, floor: ground.floor() as i64 - 1, height, wide, lean: (to.0 / long * tilt, to.1 / long * tilt) };
        let crowded = needles.iter().any(|o| ((o.at.0 - at.0) as f64).same_hypot((o.at.1 - at.1) as f64) < o.wide + wide + 5.0);
        if crowded || taken(generator, radius, p, wide + 8.0) {
            if i == 0 {
                return None;
            }
            continue;
        }
        needles.push(n);
    }
    let base = grid.world(home.face, middle.0 as f64 + 0.5, middle.1 as f64 + 0.5, needles[0].floor as f64 + 1.0);
    (needles.len() > 14).then_some(Lode { hash, face: home.face, needles, base })
}

/// Something else already stands here.
fn taken(generator: &PlanetGenerator, radius: f64, p: DVec3, reach: f64) -> bool {
    megaslots::slot_at(generator, radius, p.normalize() * radius).is_some_and(|s| matches!(s.kind, megaslots::Use::Tree | megaslots::Use::Nest) && s.center.distance(p.normalize() * radius) < 350.0)
        || !structures_v10::nearby(generator, radius, p, 90.0 + reach).is_empty()
        || !ruins_v9::sites_within(generator, radius, p, 45.0 + reach).is_empty()
        || !landmarks_v9::sites_within(generator, radius, p, 40.0 + reach).is_empty()
        || !builders::near(generator, radius, p, builders::REACH + reach).is_empty()
        || !resonance::near(generator, radius, p, resonance::REACH + reach).is_empty()
        || !terragarden::near(generator, radius, p, terragarden::REACH + reach).is_empty()
        || !tell::near(generator, radius, p, tell::REACH + reach).is_empty()
}

/// Ground where nothing grows: the needles and their dark skirts.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    let Some(l) = at(generator, radius, p) else { return false };
    if p.distance(l.base) > SPREAD_M + 60.0 {
        return false;
    }
    let q = Grid::new(radius).locate(p);
    q.face == l.face && l.needles.iter().any(|n| (q.a - n.at.0 as f64).same_hypot(q.b - n.at.1 as f64) < n.wide + SKIRT + 1.0)
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v20(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let middle = grid.chunk_center(pos);
    let Some(l) = at(generator, radius, middle).filter(|l| l.base.distance(middle) < SPREAD_M + 90.0) else { return };
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    if face != l.face {
        return;
    }
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    for n in &l.needles {
        let span = n.span().max((n.wide + SKIRT).ceil() as i64);
        let (dx, dy, dz) = (origin[0] - n.at.0, origin[1] - n.at.1, origin[2] - n.floor);
        if dx > span || dx + size < -span || dy > span || dy + size < -span || dz > n.height as i64 + 1 || dz + size < -FOOT {
            continue;
        }
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                let (a, b) = (dx + x as i64, dy + y as i64);
                if a.abs() > span || b.abs() > span {
                    continue;
                }
                let far = (a as f64).same_hypot(b as f64);
                let stained = far < n.wide + SKIRT && unit(mix64(n.hash ^ (a as u64) << 20 ^ b as u64 & 0xfffff), 6) > (far - n.wide) / SKIRT;
                for z in 0..CHUNK_SIZE {
                    let h = dz + z as i64;
                    if n.holds((a, b, h), 0) {
                        chunk.set(x, y, z, n.voxel((a, b, h)));
                    } else if stained && (-FOOT..=2).contains(&h) {
                        let v = chunk.get(x, y, z);
                        if v.is_solid() && !v.is_shaped() && !matches!(v.id, super::vegetation::BARK | super::vegetation::FOLIAGE | super::vegetation::VINE) {
                            chunk.set(x, y, z, MAGNET.with_quarters(v.quarters()));
                        }
                    }
                }
            }
        }
    }
}

/// The closest one, looked for in a spiral.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Arc<Lode>> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = frame(up);
    (0..12_000).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 480.0, f64::from(i) * 2.399_963);
        at(generator, radius, up * radius + (east * turn.cos() + north * turn.sin()) * r)
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..60_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4c44), formation::V20, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    pub fn lodes() -> Vec<(PlanetGenerator, f64, Arc<Lode>)> {
        worlds().take(20).filter_map(|p| { let g = PlanetGenerator::new(p.seed); let l = closest(&g, p.radius_m, DVec3::X)?; Some((g, p.radius_m, l)) }).collect()
    }

    #[test]
    fn lodes_stand_on_v20_worlds_and_on_nothing_older() {
        let all = lodes();
        println!("LODES {} of 20 worlds, km {:?}, needles {:?}", all.len(), all.iter().map(|l| (l.2.base.distance(DVec3::X * l.1) / 100.0).round() / 10.0).collect::<Vec<_>>(), all.iter().map(|l| l.2.needles.len()).collect::<Vec<_>>());
        assert!(all.len() > 12);
        for (g, r, l) in &all {
            let (e, n) = frame(l.base.normalize());
            for k in 0..12 {
                let turn = f64::from(k) * 0.5236;
                let q = l.base + (e * turn.cos() + n * turn.sin()) * (FIELD_M - 5.0);
                assert_eq!(at(g, *r, q).as_ref(), Some(l), "the same from every side");
            }
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA383 << 48);
            assert!(at(&old, *r, l.base).is_none(), "v19 keeps its land");
            assert!(claims(g, *r, l.base));
        }
    }

    #[test]
    fn a_compass_turns_to_the_lode_or_away_from_it() {
        for (_, _, l) in lodes() {
            let up = l.base.normalize();
            let axes = frame(up);
            let year = (0..400).map(f64::from).find(|y| l.draws(*y)).unwrap();
            let other = year + l.period();
            assert!(l.draws(year) && !l.draws(other));
            for k in 0..8 {
                let turn = f64::from(k) * 0.7854;
                let (sin, cos) = turn.sin_cos();
                // The player stands `turn` clockwise of north from the lode.
                let p = l.base + (axes.0 * sin + axes.1 * cos) * 40.0;
                let to = turn + std::f64::consts::PI;
                let off = |d: f64, want: f64| ((d - want + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI).abs();
                assert!(off(l.deviation(p, year, axes), to) < 0.45, "points to it");
                assert!(off(l.deviation(p, other, axes), turn) < 0.45, "points away");
                let far = l.base + (axes.0 * sin + axes.1 * cos) * (FIELD_M + 5.0);
                assert_eq!(l.deviation(far, year, axes), 0.0);
            }
            let storms = (0..2000).filter(|k| l.storm(f64::from(*k) * SHIFT_S)).count();
            assert!((160..420).contains(&storms), "{storms}");
        }
    }

    #[test]
    fn needles_only_gain_with_the_years() {
        for (_, _, l) in lodes().into_iter().take(6) {
            for n in l.needles.iter() {
                assert_eq!(l.grown(n, 0.0), 0);
                assert_eq!(l.grown(n, 1e6), GROWS);
                let s = n.span();
                for x in -s..=s {
                    for y in -s..=s {
                        for h in 0..45 {
                            assert!(!n.holds((x, y, h), 0) || n.holds((x, y, h), 3));
                        }
                    }
                }
                assert!((-s..=s).all(|k| !n.holds((s + 1, k, 10), GROWS) && !n.holds((k, -s - 1, 10), GROWS)));
            }
        }
    }

    #[test]
    fn the_land_holds_the_needles() {
        for (g, radius, l) in lodes().into_iter().step_by(4).take(3) {
            let grid = Grid::new(radius);
            let mut land: HashMap<ChunkPos, ChunkData> = HashMap::new();
            for n in l.needles.iter().take(8) {
                for h in 0..n.height(0) as i64 {
                    let c = Cell::at(grid, l.point(grid, n, h as f64 + 0.5));
                    let v = land.entry(c.chunk).or_insert_with(|| ChunkData::generate(c.chunk, &g, radius)).get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into());
                    assert!(matches!(v.id, MAGNETITE | 20), "{v:?} at {h}");
                }
            }
        }
    }
}
