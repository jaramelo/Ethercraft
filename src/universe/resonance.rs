//! Continents of resonant basalt (worldgen v16): fields of six-sided columns
//! and, among them, hollow mountains with one pipe open to the sky. Wind over
//! the pipe sounds its note, which follows from the pipe's real length and
//! the planet's air (see `game::resonance`). Under each hall lies a sealed
//! chamber that only that note opens. Silt shuts and frees the pipes as the
//! decades pass; like the nests, all of it is worked out from the hash.
use crate::core::math::SameHypot;
use super::{
    builders, formation, landmarks_v9, megaslots,
    planet::{value_noise, Planet, PlanetGenerator},
    ruins, ruins_v9, structures_v10,
    v10::{frame, unit},
    wonders,
};
use crate::{
    core::math::Vec3d,
    core::seed::mix64,
    voxel::{
        block::{Voxel, BIOLUM_LAMP},
        chunk::{ChunkData, ChunkPos},
        cubesphere::Grid,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    f64::consts::TAU,
    sync::{Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4241_5341_4c54;
const CELL: f64 = 420.0;
const MARGIN: f64 = 65.0;
/// Farthest a formation reaches from its centre.
pub const REACH: f64 = 44.0;
const CHUNK_HALF: f64 = 27.8;
/// Lowest voxels a mountain may touch, under its base.
const DEEP: f64 = -20.0;
/// Centre to corner of a basalt column.
const COLUMN: f64 = 2.7;
const PIPE_R: f64 = 1.5;
/// Rock over the way down to the sealed chamber.
const SEAL: f64 = 3.2;
/// Metres of silt that shut a pipe.
const SILT_M: f64 = 1.0;
const SILT_SHARE: f64 = 0.35;
const SEDIMENT: u16 = 26;
/// Scorched basalt: volcanic rock would glow.
const SEAM: u16 = 25;
const CRYSTAL: u16 = 11;
const GOLD: u16 = 9;

/// Metres over which the basalt comes and goes.
const REGION_M: f64 = 26_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Hollow mountain with a voice.
    Organ,
    /// Solid field of columns.
    Colonnade,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Formation {
    pub hash: u64,
    pub kind: Kind,
    /// Centre at ground level.
    pub base: DVec3,
    /// Direction of the way in, on the lowest side, and the ground there.
    turn: f64,
    mouth: f64,
}

fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

/// Six-sided grid: centre of the column under a point, and how far the point
/// is from the seam with the next one.
fn column(x: f64, y: f64) -> (f64, f64, f64) {
    let (r, q) = (y / (1.5 * COLUMN), x / (3.0_f64.sqrt() * COLUMN) - y / (3.0 * COLUMN));
    let (rq, rr, rs) = (q.round(), r.round(), (-q - r).round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs + q + r).abs());
    let (q, r) = if dq > dr && dq > ds { (-rr - rs, rr) } else if dr > ds { (rq, -rq - rs) } else { (rq, rr) };
    let (cx, cy) = (3.0_f64.sqrt() * COLUMN * (q + r / 2.0), 1.5 * COLUMN * r);
    let inner = COLUMN * 0.75_f64.sqrt();
    let (dx, dy) = (x - cx, y - cy);
    let out = [0.0, 1.0, 2.0].map(|k: f64| {
        let a = k * TAU / 6.0;
        (dx * a.cos() + dy * a.sin()).abs()
    });
    (cx, cy, inner - out.into_iter().fold(0.0, f64::max))
}

impl Formation {
    fn size(&self) -> (f64, f64) {
        let (a, b) = (unit(self.hash, 41), unit(self.hash, 42));
        match self.kind {
            Kind::Organ => (27.0 + 9.0 * a, 34.0 + 20.0 * b),
            Kind::Colonnade => (10.0 + 12.0 * a, 5.0 + 12.0 * b),
        }
    }

    /// Length of the pipe over the hall, metres.
    pub fn pipe_m(&self) -> f64 {
        2.2 + 3.8 * unit(self.hash, 43)
    }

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

    /// Top of the pipe, where the wind blows across.
    pub fn summit(&self) -> DVec3 {
        self.world(DVec3::Z * self.size().1)
    }

    pub fn radius_m(&self) -> f64 {
        self.size().0
    }

    /// Just outside the way in.
    pub fn door(&self) -> DVec3 {
        let r = self.size().0 + 5.0;
        self.world(DVec3::new(self.turn.cos() * r, self.turn.sin() * r, self.mouth))
    }

    /// Height of the column that holds a point.
    fn top(&self, x: f64, y: f64) -> Option<f64> {
        let (radius, height) = self.size();
        let (cx, cy, _) = column(x, y);
        let t = cx.same_hypot(cy) / radius;
        if t >= 1.0 {
            return None;
        }
        let spot = mix64(self.hash ^ (cx.round() as i64 as u64) << 20 ^ cy.round() as i64 as u64);
        // The column of the pipe stands whole; the others broke off anywhere.
        let broken = if t < 0.01 { 0.0 } else { unit(spot, 1) };
        Some(match self.kind {
            Kind::Organ => height * (1.0 - t * t).powf(0.8) - 3.0 * broken,
            Kind::Colonnade => height * (1.0 - t * t).powf(0.5) * (1.0 - 0.6 * broken),
        })
    }

    /// Axis of the way down from the hall to the sealed chamber.
    fn stair(&self) -> (DVec3, DVec3) {
        let a = self.turn + TAU * 0.5;
        let at = |r: f64, z: f64| DVec3::new(a.cos() * r, a.sin() * r, z);
        (at(1.0, 1.6), at(18.0, -13.0))
    }

    /// Middle of the sealed chamber, past the foot of the way down.
    fn heart(&self) -> DVec3 {
        let (_, b) = self.stair();
        b * DVec3::new(22.0 / 18.0, 22.0 / 18.0, 1.0)
    }

    /// Is `q` in the rock that hides the way down?
    pub fn sealed(&self, q: DVec3) -> bool {
        self.kind == Kind::Organ && (-SEAL..0.0).contains(&q.z) && {
            let (a, b) = self.stair();
            tube(q, a, b, 1.7) < 0.0
        }
    }

    /// Metres of rock between `q` and the nearest hollow; below 0 inside.
    fn void(&self, q: DVec3) -> f64 {
        let (radius, height) = self.size();
        let hall_top = height - self.pipe_m();
        let round = |d: DVec3, wide: f64, tall: f64| (DVec3::new(d.x / wide, d.y / wide, d.z / tall).length() - 1.0) * wide.min(tall);
        let hall = round(q, radius * 0.5, hall_top).max(-q.z);
        let pipe = tube(q, DVec3::Z * (hall_top - 2.0), DVec3::Z * (height + 3.0), PIPE_R);
        let out = |r: f64, z: f64| DVec3::new(self.turn.cos() * r, self.turn.sin() * r, z);
        let way = tube(q, out(radius + 4.0, self.mouth + 1.5), out(radius * 0.3, 1.5), 2.0);
        let (a, b) = self.stair();
        let vault = round(q - self.heart(), 5.6, 4.4).max(-14.6 - q.z);
        // A tall gate, and a cut that climbs from it through whatever ledge
        // stands in front, so the way in is seen and walked from afar.
        let (ahead, aside) = (q.x * self.turn.cos() + q.y * self.turn.sin(), q.y * self.turn.cos() - q.x * self.turn.sin());
        // Level with the way in, which climbs from the mouth to the hall.
        let inward = ((radius + 4.0 - ahead) / (radius * 0.7 + 4.0)).max(0.0);
        let floor = self.mouth * (1.0 - inward) - 0.5 + (ahead - radius - 4.0).max(0.0) * 0.8;
        let lid = if ahead > radius { 14.0 } else { 5.5 - 0.5 * aside.abs() };
        let cut = (aside.abs() - 2.6).max(radius * 0.8 - ahead).max(ahead - REACH).max(floor - q.z).max(q.z - floor - lid);
        hall.min(pipe).min(way).min(cut).min(tube(q, a, b, 1.7)).min(vault)
    }

    /// Is the pipe shut by silt in `year`, as far as nature goes?
    pub fn silted(&self, year: f64) -> bool {
        let (since, period) = self.silting(year);
        since / period < SILT_SHARE
    }

    /// Years since dust last began to shut the pipe, and between two times.
    pub fn silting(&self, year: f64) -> (f64, f64) {
        let period = 110.0 + 170.0 * unit(self.hash, 51);
        ((year / period + unit(self.hash, 52)).rem_euclid(1.0) * period, period)
    }

    fn silt(&self, q: DVec3) -> bool {
        let height = self.size().1;
        self.kind == Kind::Organ && (height - SILT_M..height).contains(&q.z) && q.x.same_hypot(q.y) < PIPE_R
    }

    /// The voxel at `q` in a year, or `None` where the land stays as it was.
    pub fn cell(&self, q: DVec3, silted: bool) -> Option<Voxel> {
        if q.z < DEEP || q.z > self.size().1 + 3.0 {
            return None;
        }
        let seam = || if column(q.x, q.y).2 < 0.45 { block(SEAM) } else { Voxel::BASALT };
        if self.kind == Kind::Organ {
            if self.silt(q) {
                return Some(if silted { block(SEDIMENT) } else { Voxel::AIR });
            }
            if self.sealed(q) {
                return Some(seam());
            }
            let void = self.void(q);
            if void < 0.0 {
                let deep = q.z < -9.0;
                let spot = mix64(self.hash ^ (q.x.floor() as i64 as u64) << 20 ^ q.y.floor() as i64 as u64);
                return Some(if deep && q.z < -13.6 && spot.is_multiple_of(13) { block(BIOLUM_LAMP) } else { Voxel::AIR });
            }
            // Glowing growths show the way in from outside.
            let ahead = q.x * self.turn.cos() + q.y * self.turn.sin();
            if void < 1.0 && q.z > self.mouth.min(0.0) + 1.0 && ahead > self.size().0 * 0.55 && ahead < self.size().0 && (ahead.floor() as i64).rem_euclid(4) == 0 && (q.z.floor() as i64).rem_euclid(3) == 0 {
                return Some(block(BIOLUM_LAMP));
            }
            // The chamber grew crystals while nothing disturbed it.
            if q.z < -8.0 {
                let grain = mix64(self.hash ^ (q.x.floor() as i64 as u64) << 40 ^ (q.y.floor() as i64 as u64 & 0xf_ffff) << 20 ^ q.z.floor() as i64 as u64 & 0xf_ffff);
                return (void < 1.4).then(|| match grain % 100 {
                    0..=21 => block(CRYSTAL),
                    22..=27 => block(GOLD),
                    _ => Voxel::BASALT,
                });
            }
        }
        let top = self.top(q.x, q.y)?;
        // On a slope the columns go down to meet the ground.
        (q.z <= top && q.z > -10.0).then(seam)
    }

    /// Cells of the seal, or of the silt.
    fn pick(&self, radius: f64, want: impl Fn(DVec3) -> bool, around: DVec3, reach: i32) -> Vec<(ChunkPos, [u8; 3])> {
        let grid = Grid::new(radius);
        let mut all = std::collections::BTreeSet::new();
        // Half steps, so that no cell of the bent grid is stepped over.
        for i in 0..(4 * reach + 1).pow(3) {
            let n = 4 * reach + 1;
            let step = |k: i32| f64::from(k - 2 * reach) * 0.5;
            let (pos, xyz) = grid.cell(self.world(around + DVec3::new(step(i % n), step(i / n % n), step(i / n / n))));
            let at = grid.chunk_point(pos, f64::from(xyz[0]) + 0.5, f64::from(xyz[1]) + 0.5, f64::from(xyz[2]) + 0.5);
            if want(self.local(at)) {
                all.insert(((pos.x, pos.y, pos.z), xyz));
            }
        }
        all.into_iter().map(|((x, y, z), xyz)| (ChunkPos::new(x, y, z), xyz)).collect()
    }

    pub fn seal_cells(&self, radius: f64) -> Vec<(ChunkPos, [u8; 3])> {
        let (a, b) = self.stair();
        self.pick(radius, |q| self.sealed(q), a + (b - a) * 0.22, 6)
    }

    pub fn silt_cells(&self, radius: f64) -> Vec<(ChunkPos, [u8; 3])> {
        self.pick(radius, |q| self.silt(q), DVec3::Z * (self.size().1 - 0.5), 2)
    }

    /// What `silt_cells` hold in a year.
    pub fn silt_voxel(silted: bool) -> Voxel {
        if silted { block(SEDIMENT) } else { Voxel::AIR }
    }

    /// Note of the pipe, Hz: open at both ends, or shut at the top, where it
    /// sounds as a stopped pipe about an octave lower.
    pub fn note(&self, sound_m_s: f64, shut: bool) -> f64 {
        let l = self.pipe_m();
        if shut { sound_m_s / (4.0 * (l - SILT_M + 0.6 * PIPE_R)) } else { sound_m_s / (2.0 * (l + 1.2 * PIPE_R)) }
    }

    fn silhouette(&self) -> Vec<landmarks_v9::Part> {
        let (radius, height) = self.size();
        let up = self.base.normalize();
        let at = |t: f64| match self.kind {
            Kind::Organ => radius * (1.0 - t.powf(1.25)).sqrt(),
            Kind::Colonnade => radius * (1.0 - t * t).sqrt(),
        };
        [(0.0, 0.4), (0.4, 0.75), (0.75, 0.97)]
            .map(|(a, b)| landmarks_v9::Part { base: self.world(DVec3::Z * a * height), axis: up, length: (b - a) * height, base_r: at(a), top_r: at(b), block: Voxel::BASALT.id })
            .into()
    }
}

fn tube(q: DVec3, a: DVec3, b: DVec3, r: f64) -> f64 {
    let ab = b - a;
    let t = ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
    q.distance(a + ab * t) - r
}

/// Speed of sound in the planet's air, or `None` where there is none to speak
/// of: √(γRT/M), breathable air or carbon dioxide. Colder than 60 K the gas
/// would lie frozen on the ground.
pub fn sound_m_s(planet: &Planet, temperature_k: f64) -> Option<f64> {
    let air = planet.atmosphere();
    let (gamma, molar) = if air.oxygen_fraction > 0.1 { (1.4, 0.029) } else { (1.29, 0.044) };
    (air.surface_pressure_pa > 1000.0).then(|| (gamma * 8.314 * temperature_k.max(60.0) / molar).sqrt())
}

fn hosts(seed: u64, radius: f64) -> bool {
    // Ice and gas have no basalt to show; without air nothing sings.
    formation::v16(seed) && radius > 200_000.0 && Planet::atmosphere_from_seed(seed).surface_pressure_pa > 1000.0 && !matches!(super::planet_class::class_of(seed).id, 5..=8 | 21 | 41 | 42)
}

/// Does this ground belong to one of the basalt continents?
pub fn region(seed: u64, radius: f64, p: DVec3) -> bool {
    let q = p.normalize_or_zero() * radius;
    hosts(seed, radius) && value_noise(seed, DOMAIN, Vec3d::new(q.x, q.y, q.z), 1.0 / REGION_M) > 0.34
}

pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3, reach: f64) -> Option<Formation> {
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

/// Ground where no tree or bush takes root: the rock, a crown's width around
/// it and the way in.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    at(generator, radius, p, REACH + 8.0).is_some_and(|f| {
        let q = f.local(p);
        let (ahead, aside) = (q.x * f.turn.cos() + q.y * f.turn.sin(), q.y * f.turn.cos() - q.x * f.turn.sin());
        q.x.same_hypot(q.y) < f.radius_m() + 7.0 || f.kind == Kind::Organ && ahead > 0.0 && aside.abs() < 9.0
    })
}

/// Every formation within `reach_m` of `near`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Formation> {
    let seed = generator.seed();
    if !hosts(seed, radius) {
        return Vec::new();
    }
    let q = near.normalize_or_zero() * radius;
    let mut centers = megaslots::cells_near(seed, DOMAIN, radius, q, reach_m, CELL, MARGIN);
    centers.sort_by(|a, b| a.1.distance_squared(q).total_cmp(&b.1.distance_squared(q)));
    centers.into_iter().filter_map(|(hash, center)| settle(generator, radius, hash, center)).collect()
}

fn settle(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Formation> {
    type Key = (u64, u64, u64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Formation>>>> = OnceLock::new();
    if unit(hash, 7) > 0.8 || !region(generator.seed(), radius, center) {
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

fn judge(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Formation> {
    // Nobody lands on top of one.
    if center.distance(DVec3::X * radius) < 160.0 {
        return None;
    }
    let up = center.normalize();
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    let column = generator.column(core(up), radius);
    let ground = column.ground() - radius;
    if column.liquid().is_some_and(|(_, level)| level > column.ground() - 2.0) || generator.sea().is_some_and(|(_, level)| ground < level + 14.0) {
        return None;
    }
    let base = up * (radius + ground);
    let kind = if unit(hash, 8) < 0.42 { Kind::Organ } else { Kind::Colonnade };
    let mut f = Formation { hash, kind, base, turn: 0.0, mouth: 0.0 };
    let edge = f.size().0 + 4.0;
    let sides: [f64; 12] = std::array::from_fn(|i| {
        let a = i as f64 * TAU / 12.0;
        let d = f.world(DVec3::new(a.cos() * edge, a.sin() * edge, 0.0)).normalize();
        generator.surface_radius(core(d), radius) - radius - ground
    });
    if sides.iter().any(|h| h.abs() > 7.0) {
        return None;
    }
    let lowest = (0..12).min_by(|a, b| sides[*a].total_cmp(&sides[*b])).unwrap_or(0);
    (f.turn, f.mouth) = (lowest as f64 * TAU / 12.0, sides[lowest]);
    // Ground taken by people, wonders, giants or nests.
    let taken = megaslots::slot_at(generator, radius, center).is_some_and(|s| match s.kind {
        megaslots::Use::Tree => s.center.distance(center) < 520.0,
        megaslots::Use::Nest => s.center.distance(center) < 350.0,
        _ => false,
    }) || !structures_v10::nearby(generator, radius, base, 140.0).is_empty()
        || !ruins_v9::sites_within(generator, radius, base, 75.0).is_empty()
        || !landmarks_v9::sites_within(generator, radius, base, 65.0).is_empty()
        || !builders::near(generator, radius, base, REACH + builders::REACH + 10.0).is_empty()
        || wonders::nearest_info(generator, radius, base, 1).is_some_and(|w| w.0.distance(base) < 160.0)
        || ruins::nearest(generator, radius, base, 1).is_some_and(|p| p.distance(base) < 110.0);
    (!taken).then_some(f)
}

/// High chunks of a formation, which the surface shell would skip as sky.
pub fn chunk_has_rock(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    at(generator, radius, chunk_center, REACH + CHUNK_HALF).is_some_and(|f| {
        let (q, (wide, height)) = (f.local(chunk_center), f.size());
        q.z > -CHUNK_HALF && q.z < height + CHUNK_HALF && q.x.same_hypot(q.y) < wide + CHUNK_HALF
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v16(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let middle = grid.chunk_center(pos);
    let Some(f) = at(generator, radius, middle, REACH + CHUNK_HALF) else { return };
    let z = f.local(middle).z;
    if z < DEEP - CHUNK_HALF || z > f.size().1 + 3.0 + CHUNK_HALF {
        return;
    }
    let silted = f.silted(0.0);
    for ([x, y, z], p) in builders::cells(grid, pos) {
        if let Some(v) = f.cell(f.local(p), silted) {
            chunk.set(x.into(), y.into(), z.into(), v);
        }
    }
}

pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<landmarks_v9::Part> {
    near(generator, radius, from, reach_m).iter().flat_map(Formation::silhouette).collect()
}

/// The ground of the closest basalt continent to `from`, looked for in ever
/// wider rings.
pub fn closest_region(seed: u64, radius: f64, from: DVec3) -> Option<DVec3> {
    if !hosts(seed, radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = frame(up);
    (0..4000).find_map(|i| {
        let (r, a) = (f64::from(i).sqrt() * 3000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * a.cos() + north * a.sin()) * r).normalize() * radius;
        region(seed, radius, p).then_some(p)
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::star_system::StarSystem;

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..40_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4241), formation::V16, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    fn formations() -> Vec<(PlanetGenerator, f64, Formation)> {
        worlds()
            .take(8)
            .flat_map(|p| {
                let g = PlanetGenerator::new(p.seed);
                let found = closest_region(p.seed, p.radius_m, DVec3::X).map(|at| near(&g, p.radius_m, at, 3000.0)).unwrap_or_default();
                found.into_iter().map(move |f| (PlanetGenerator::new(p.seed), p.radius_m, f)).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn basalt_covers_part_of_v16_worlds_and_nothing_older() {
        let p = worlds().next().unwrap();
        let dirs: Vec<DVec3> = (0..6000).map(|i| {
            let (z, a) = (1.0 - 2.0 * (f64::from(i) + 0.5) / 6000.0, f64::from(i) * 2.399_963);
            DVec3::new((1.0 - z * z).sqrt() * a.cos(), (1.0 - z * z).sqrt() * a.sin(), z)
        }).collect();
        let share = |seed: u64| dirs.iter().filter(|d| region(seed, p.radius_m, **d)).count() as f64 / 6000.0;
        let now = share(p.seed);
        println!("SHARE {now}");
        assert!((0.10..0.35).contains(&now), "{now}");
        assert_eq!(share(p.seed & 0x0000_ffff_ffff_ffff | 0xA37F << 48), 0.0, "v15 keeps its land");
        let all = formations();
        let count = |k: Kind| all.iter().filter(|f| f.2.kind == k).count();
        println!("ORGANS {} COLONNADES {}", count(Kind::Organ), count(Kind::Colonnade));
        assert!(count(Kind::Organ) > 15 && count(Kind::Colonnade) > 15);
        for (g, r, f) in &all {
            assert!(f.base.distance(DVec3::X * *r) > 150.0);
            assert_eq!(at(g, *r, f.world(DVec3::new(20.0, -20.0, 5.0)), REACH + CHUNK_HALF), Some(*f));
        }
    }

    #[test]
    fn the_columns_have_six_sides_and_one_size() {
        let mut centers = std::collections::HashSet::new();
        for i in 0..80_i32 {
            for j in 0..80_i32 {
                let (x, y) = (f64::from(i) * 0.5 - 20.0, f64::from(j) * 0.5 - 20.0);
                let (cx, cy, wall) = column(x, y);
                assert!(wall > -1e-9 && (x - cx).same_hypot(y - cy) <= COLUMN + 1e-9, "{x} {y}");
                centers.insert(((cx * 100.0).round() as i64, (cy * 100.0).round() as i64));
            }
        }
        // 40 m x 40 m over 3√3/2·s² each, plus those cut by the edge.
        assert!((84..=125).contains(&centers.len()), "{}", centers.len());
    }

    /// Someone two blocks tall, from the door: every place reached on foot.
    fn walk(f: &Formation, unsealed: bool) -> std::collections::HashSet<[i32; 3]> {
        let open = |p: [i32; 3]| {
            let q = DVec3::new(f64::from(p[0]) + 0.5, f64::from(p[1]) + 0.5, f64::from(p[2]) + 0.5);
            if unsealed && f.sealed(q) {
                return true;
            }
            match f.cell(q, false) {
                Some(v) => v == Voxel::AIR,
                None => q.z > f.mouth,
            }
        };
        let stand = |[x, y, z]: [i32; 3]| open([x, y, z]) && open([x, y, z + 1]) && !open([x, y, z - 1]);
        let r = f.size().0;
        let door = [(f.turn.cos() * r).floor() as i32, (f.turn.sin() * r).floor() as i32];
        let start = (-12..12).map(|z| [door[0], door[1], z]).find(|p| stand(*p)).expect("a floor at the door");
        let mut seen = std::collections::HashSet::from([start]);
        let mut line = vec![start];
        while let Some([x, y, z]) = line.pop() {
            for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                for dz in -3..=1 {
                    let next = [x + dx, y + dy, z + dz];
                    if (x + dx).abs().max((y + dy).abs()) < 40 && stand(next) && (dz < 1 || open([x, y, z + 2])) && (dz >= 0 || open([x + dx, y + dy, z + 1])) && seen.insert(next) {
                        line.push(next);
                    }
                }
            }
        }
        seen
    }

    #[test]
    fn the_hall_is_open_and_the_chamber_only_without_its_seal() {
        let organs: Vec<Formation> = formations().into_iter().map(|f| f.2).filter(|f| f.kind == Kind::Organ).take(30).collect();
        for f in &organs {
            let close = |seen: &std::collections::HashSet<[i32; 3]>, q: DVec3, m: f64| seen.iter().any(|p| DVec3::new(f64::from(p[0]) + 0.5, f64::from(p[1]) + 0.5, f64::from(p[2])).distance(q) < m);
            let shut = walk(f, false);
            let vault = f.heart() - DVec3::Z * 1.5;
            assert!(close(&shut, DVec3::new(0.0, 0.0, 0.5), 3.0), "{f:?}: the hall is shut");
            assert!(!close(&shut, vault, 6.0), "{f:?}: the chamber stands open");
            let down = walk(f, true);
            let low = down.iter().min_by_key(|p| p[2]);
            assert!(close(&down, vault, 3.0), "{f:?}: no way down, {low:?} of {vault}");
        }
    }

    #[test]
    fn the_door_is_open_on_the_real_ground() {
        let mut shut = 0;
        let all = formations();
        let organs: Vec<_> = all.iter().filter(|f| f.2.kind == Kind::Organ).take(16).collect();
        for (g, r, f) in &organs {
            let grid = Grid::new(*r);
            let mut chunks = HashMap::new();
            let mut open = |q: DVec3| {
                let (pos, x) = grid.cell(f.world(q));
                !chunks.entry((pos.x, pos.y, pos.z)).or_insert_with(|| ChunkData::generate(pos, g, *r)).get(x[0].into(), x[1].into(), x[2].into()).is_solid()
            };
            // Straight in from outside, feet following the floor.
            let from = f.size().0 + 10.0;
            let out = DVec3::new(f.turn.cos(), f.turn.sin(), 0.0);
            let mut z = (-24..24).rev().map(f64::from).find(|z| !open(out * from + DVec3::Z * (z - 1.0))).unwrap();
            let mut steps = Vec::new();
            for i in 0..=(from as i32 - 3) {
                let at = out * (from - f64::from(i));
                let floor = (-3..=2).map(|d| z + f64::from(d)).filter(|h| open(at + DVec3::Z * *h) && open(at + DVec3::Z * (h + 1.0)) && !open(at + DVec3::Z * (h - 1.0))).last();
                steps.push(floor);
                match floor {
                    Some(h) => z = h,
                    None => break,
                }
            }
            if steps.last().unwrap().is_none() {
                shut += 1;
                println!("SHUT mouth {:.1} radius {:.1}: {steps:?}", f.mouth, f.size().0);
            }
        }
        assert_eq!(shut, 0, "of {}", organs.len());
    }

    #[test]
    fn nothing_grows_on_the_rock_or_in_the_gate() {
        let all = formations();
        for (g, r, f) in all.iter().filter(|f| f.2.kind == Kind::Organ).take(6) {
            assert!(claims(g, *r, f.base) && claims(g, *r, f.door()) && !claims(g, *r, f.world(-f.local(f.door()) * 1.6)));
            let trees = crate::universe::vegetation::footprints_near(g, *r, f.base, 60.0);
            let props = crate::universe::props::discover(g.seed(), *r, crate::universe::props::site_key(f.base));
            for p in trees.iter().map(|t| t.root).chain(props.iter().map(|p| p.position)) {
                assert!(!claims(g, *r, p), "{:?}", f.local(p));
            }
        }
    }

    #[test]
    fn the_pipe_joins_the_hall_and_the_sky() {
        for (_, _, f) in formations().iter().filter(|f| f.2.kind == Kind::Organ).take(30) {
            let height = f.size().1;
            for i in 0..(height as i32 + 2) {
                let q = DVec3::new(0.3, 0.2, f64::from(i) + 0.5);
                assert_eq!(f.cell(q, false), Some(Voxel::AIR), "{f:?} at {i}");
            }
            assert!(f.cell(DVec3::new(0.0, 0.0, height - 0.5), true).is_some_and(|v| v.id == SEDIMENT));
            // The walls hold: nothing else opens the hall to the outside.
            let (radius, _) = f.size();
            for a in 0..36 {
                let a = f64::from(a) * TAU / 36.0;
                if (a - f.turn).cos() > 0.8 {
                    continue;
                }
                for z in [2.0, height * 0.4, height * 0.7] {
                    let solid = (0..radius as i32 + 2).any(|r| f.cell(DVec3::new(a.cos() * f64::from(r), a.sin() * f64::from(r), z), false).is_some_and(|v| v != Voxel::AIR));
                    assert!(solid, "{f:?}: a hole at {a} {z}");
                }
            }
        }
    }

    #[test]
    fn longer_pipes_and_heavier_air_sound_lower_and_silt_an_octave_down() {
        let p = Planet::generate(12, 0);
        let mut last = f64::MAX;
        let mut all: Vec<Formation> = formations().into_iter().map(|f| f.2).filter(|f| f.kind == Kind::Organ).collect();
        all.sort_by(|a, b| a.pipe_m().total_cmp(&b.pipe_m()));
        for f in &all {
            let hz = f.note(343.0, false);
            assert!(hz <= last && (18.0..48.0).contains(&hz), "{hz}");
            last = hz;
            assert!((0.45..1.05).contains(&(f.note(343.0, true) / hz)));
        }
        if let (Some(cold), Some(hot)) = (sound_m_s(&p, 200.0), sound_m_s(&p, 400.0)) {
            assert!((hot / cold - 2.0_f64.sqrt()).abs() < 1e-9);
        }
        let turns = all.iter().filter(|f| (0..200).any(|y| f.silted(f64::from(y)) != f.silted(0.0))).count();
        assert_eq!(turns, all.len(), "every pipe shuts and frees within two centuries");
    }

    #[test]
    fn the_generator_stamps_the_plan() {
        for (g, r, f) in formations().iter().filter(|f| f.2.kind == Kind::Organ).take(3) {
            let read = |cells: Vec<(ChunkPos, [u8; 3])>| -> Vec<Voxel> {
                let mut chunks = HashMap::new();
                cells.iter().map(|(pos, x)| chunks.entry((pos.x, pos.y, pos.z)).or_insert_with(|| ChunkData::generate(*pos, g, *r)).get(x[0].into(), x[1].into(), x[2].into())).collect()
            };
            let seal = read(f.seal_cells(*r));
            assert!((12..90).contains(&seal.len()) && seal.iter().all(|v| v.is_solid()), "{}", seal.len());
            let silt = read(f.silt_cells(*r));
            assert!((4..=16).contains(&silt.len()) && silt.iter().all(|v| *v == Formation::silt_voxel(f.silted(0.0))), "{silt:?}");
        }
    }

    #[test]
    #[ignore]
    fn cost() {
        let (g, r, f) = formations().into_iter().find(|f| f.2.kind == Kind::Organ).unwrap();
        let grid = Grid::new(r);
        for (name, p) in [("mountain", f.world(DVec3::Z * 10.0)), ("beside", f.world(DVec3::new(250.0, 0.0, 0.0)))] {
            let pos = grid.chunk(p);
            let mut c = ChunkData::generate(pos, &g, r);
            let t = std::time::Instant::now();
            (0..20).for_each(|_| stamp(&mut c, pos, &g, r));
            let one = t.elapsed() / 20;
            let t = std::time::Instant::now();
            (0..20).for_each(|_| drop(ChunkData::generate(pos, &g, r)));
            println!("COST {name}: stamp {one:?} of {:?}", t.elapsed() / 20);
        }
    }
}
