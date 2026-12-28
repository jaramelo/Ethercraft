//! Animal architects (worldgen v15): termite cathedrals on dry land and the
//! underground cities of social rodents elsewhere. The generator stamps what
//! stands in year 0; a living colony adds to it over the decades and mends
//! what is broken (see `game::builders`). What a colony is doing in a given
//! year is worked out from its hash: nothing about it is stored.
use crate::core::math::SameHypot;
use super::{
    exobio::{self, Id},
    formation, landmarks_v9, megaslots,
    planet::PlanetGenerator,
    ruins, ruins_v9, structures_v10,
    v10::{frame, unit},
    wonders,
};
use crate::{
    core::math::Vec3d,
    rendering::building_blocks::MUSHROOM_BED,
    voxel::{
        block::{Voxel, BIOLUM_LAMP},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    f64::consts::TAU,
    sync::{Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4255_494c_4445;
const CELL: f64 = 1000.0;
/// Cell units kept clear at each edge; a unit is worth 0.71 m at worst.
const MARGIN: f64 = 120.0;
/// Farthest a colony builds from its centre.
pub const REACH: f64 = 46.0;
/// Half the diagonal of a chunk.
const CHUNK_HALF: f64 = 27.8;
/// Most works any colony may have standing at once.
const MAX_WORKS: u32 = 9;
/// Years of work for one more spire or gallery.
const WORK_YEARS: f64 = 18.0;
/// Share of its cycle in which a nest is lived in.
const LIVED: f64 = 0.78;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Tower of baked mud over galleries and a fungus garden.
    Cathedral,
    /// City of tunnels with a common larder.
    Warren,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Cathedral => "Catedral de cupins",
            Self::Warren => "Cidade subterrânea de roedores",
        }
    }

    /// What it adds with the years, one and many.
    pub const fn work(self) -> (&'static str, &'static str) {
        match self {
            Self::Cathedral => ("torre", "torres"),
            Self::Warren => ("galeria", "galerias"),
        }
    }

    const fn most_works(self) -> u32 {
        match self {
            Self::Cathedral => MAX_WORKS,
            // More would run into each other underground.
            Self::Warren => 5,
        }
    }

    const fn first_works(self) -> u32 {
        match self {
            Self::Cathedral => 3,
            Self::Warren => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colony {
    pub hash: u64,
    pub kind: Kind,
    /// Centre of the nest at ground level.
    pub base: DVec3,
    /// Height of the ground over `base` at each doorway, by its number.
    mouths: [f64; MAX_WORKS as usize],
    /// Turn of the first doorway.
    turn: f64,
}

/// Who lives there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cast {
    pub worker: Id,
    pub guard: Id,
    pub queen: Id,
}

impl Cast {
    pub fn has(&self, id: Id) -> bool {
        [self.worker, self.guard, self.queen].contains(&id)
    }
}

impl Colony {
    fn period(&self) -> f64 {
        160.0 + 240.0 * unit(self.hash, 31)
    }

    fn cycle(&self, year: f64) -> f64 {
        year / self.period() + unit(self.hash, 32)
    }

    /// Lived in, as far as nature goes.
    pub fn thrives(&self, year: f64) -> bool {
        self.cycle(year).rem_euclid(1.0) < LIVED
    }

    /// Years until it is abandoned, or settled again.
    pub fn turns_in(&self, year: f64) -> f64 {
        let at = self.cycle(year).rem_euclid(1.0);
        (if at < LIVED { LIVED - at } else { 1.0 - at }) * self.period()
    }

    /// Years of work done between year 0 and `year`.
    fn worked(&self, year: f64) -> f64 {
        let done = |c: f64| c.floor() * LIVED + c.rem_euclid(1.0).min(LIVED);
        (done(self.cycle(year)) - done(self.cycle(0.0))) * self.period()
    }

    /// Spires or galleries standing in `year`. Never fewer than before.
    pub fn works(&self, year: f64) -> u32 {
        let more = (self.worked(year.max(0.0)) / WORK_YEARS) as u32;
        (self.kind.first_works() + more).min(self.kind.most_works())
    }

    pub fn cast(&self) -> Cast {
        let (herd, farm) = ("pherota", "farmota");
        let tail = if self.hash >> 17 & 1 == 0 { herd } else { farm };
        let id = |stem: &str| exobio::find(&format!("{stem}{tail}"));
        match self.kind {
            Kind::Cathedral => Cast { worker: id("EusoTermitotrail"), guard: id("EusoTermitoworker"), queen: id("EusoTermitoqueen") },
            Kind::Warren => Cast { worker: id("EusoRodentthermo"), guard: id("EusoRodentqueen"), queen: id("EusoRodentqueen") },
        }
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

    fn mound(&self) -> (f64, f64) {
        match self.kind {
            Kind::Cathedral => {
                let height = 24.0 + 20.0 * unit(self.hash, 41);
                (height, 8.0 + 0.22 * height)
            }
            Kind::Warren => (0.0, 0.0),
        }
    }

    /// Way out number `i`: its direction and its distance from the centre.
    fn doorway(&self, i: u32) -> (f64, f64) {
        match self.kind {
            Kind::Cathedral => (self.turn, self.mound().1 + 5.0),
            Kind::Warren => (self.turn + f64::from(i * 2) * TAU / 5.0, 24.0 + 12.0 * unit(self.hash, 60 + u64::from(i))),
        }
    }

    /// Just outside the first doorway.
    pub fn door(&self) -> DVec3 {
        let (a, r) = self.doorway(0);
        self.world(DVec3::new(a.cos() * (r + 3.0), a.sin() * (r + 3.0), self.mouths[0]))
    }

    /// Every doorway open with `works` works.
    pub fn doors(&self, works: u32) -> Vec<DVec3> {
        let count = if self.kind == Kind::Warren { works } else { 1 };
        (0..count).map(|i| {
            let (a, r) = self.doorway(i);
            self.world(DVec3::new(a.cos() * r, a.sin() * r, self.mouths[i as usize]))
        }).collect()
    }

    /// The nest as it stands with `works` spires or galleries.
    pub fn plan(&self, works: u32) -> Plan {
        let (height, foot) = self.mound();
        let mut plan = Plan { height, foot, phase: unit(self.hash, 42) * TAU, spires: Vec::new(), halls: Vec::new(), tubes: Vec::new(), craters: Vec::new(), wall: self.wall(), hash: self.hash };
        let around = |a: f64, r: f64, z: f64| DVec3::new(a.cos() * r, a.sin() * r, z);
        match self.kind {
            Kind::Cathedral => {
                for i in 0..works {
                    let u = |s: u64| unit(self.hash, 100 + u64::from(i) * 5 + s);
                    // Clear of the doorway, which stays at `turn`.
                    let a = self.turn + 0.55 + (TAU - 1.1) * (f64::from(i) * 0.618 + u(0) * 0.1).fract();
                    plan.spires.push((around(a, foot * (0.80 + 0.22 * u(1)), 0.0), 2.4 + 1.2 * u(2), height * (0.32 + 0.34 * u(3))));
                }
                let (a, far) = self.doorway(0);
                let ring = foot * 0.62;
                let deep = -13.0;
                // The doorway, then a ramp once around down to the garden.
                plan.tubes.push((around(a, far, self.mouths[0] + 1.4), around(a, ring, 1.4), 1.8));
                plan.tubes.push((around(a, ring, 1.4), DVec3::new(0.0, 0.0, 2.6), 1.7));
                const TURNS: u32 = 14;
                let ramp = |k: u32| {
                    let t = f64::from(k) / f64::from(TURNS);
                    around(a + t * TAU, ring, 1.4 + (deep + 0.2 - 1.4) * t)
                };
                plan.tubes.extend((0..TURNS).map(|k| (ramp(k), ramp(k + 1), 1.7)));
                plan.tubes.push((ramp(TURNS), DVec3::new(0.0, 0.0, deep + 0.2), 1.7));
                // Nursery at ground level, garden and royal chamber below.
                plan.halls.push(Hall { at: DVec3::new(0.0, 0.0, 2.0), wide: foot * 0.42, tall: 4.5, floor: 0.0, use_: Use::Nursery });
                plan.halls.push(Hall { at: DVec3::new(0.0, 0.0, deep), wide: foot * 0.55, tall: 4.5, floor: deep - 1.6, use_: Use::Garden });
                let royal = around(a + TAU * 0.5, foot * 0.55 + 9.0, deep - 1.0);
                plan.tubes.push((DVec3::new(0.0, 0.0, deep), royal, 1.6));
                plan.halls.push(Hall { at: royal, wide: 4.6, tall: 3.4, floor: deep - 2.6, use_: Use::Royal });
                // The chimney draws the warm air of the garden to the top.
                plan.tubes.push((DVec3::new(0.0, 0.0, deep + 2.0), DVec3::new(0.0, 0.0, height + 2.0), 1.25));
            }
            Kind::Warren => {
                let deep = -9.0;
                plan.halls.push(Hall { at: DVec3::new(0.0, 0.0, deep), wide: 6.5, tall: 3.4, floor: deep - 1.6, use_: Use::Nursery });
                for i in 0..works {
                    let (a, far) = self.doorway(i);
                    let ground = self.mouths[i as usize];
                    plan.tubes.push((around(a, far, ground + 1.0), around(a, 4.0, deep), 1.6));
                    plan.craters.push(around(a, far, ground));
                    // Between two galleries, a store.
                    let b = a + TAU / 10.0;
                    let store = around(b, 13.0, deep);
                    plan.tubes.push((around(b, 4.0, deep), store, 1.5));
                    let use_ = if i == 0 { Use::Royal } else { Use::Garden };
                    plan.halls.push(Hall { at: store, wide: 3.8, tall: 2.8, floor: deep - 1.6, use_ });
                }
            }
        }
        plan
    }

    fn wall(&self) -> Voxel {
        let id = match self.kind {
            Kind::Cathedral => super::geology::SANDSTONE,
            Kind::Warren => super::geology::SHALE,
        };
        Voxel { id, orientation: 0, state_data: 0 }
    }

    /// Chunks the whole nest may touch.
    fn chunks(&self, grid: Grid) -> Vec<ChunkPos> {
        let (top, side) = (self.mound().0 + 6.0, REACH as i32);
        let mut all = Vec::new();
        for x in (-side..=side).step_by(12) {
            for y in (-side..=side).step_by(12) {
                for z in (-24..=top as i32 + 12).step_by(12) {
                    all.push(grid.chunk(self.world(DVec3::new(x.into(), y.into(), z.into()))));
                }
            }
        }
        all.sort_unstable_by_key(|p| (p.z, p.x, p.y));
        all.dedup();
        all
    }

    /// What a colony with `works` works looks after, from the bottom up.
    pub fn upkeep(&self, radius: f64, works: u32) -> Vec<Task> {
        let grid = Grid::new(radius);
        let (first, now) = (self.plan(self.kind.first_works()), self.plan(works));
        let mut tasks = Vec::new();
        for pos in self.chunks(grid) {
            for (xyz, p) in cells(grid, pos) {
                let q = self.local(p);
                let Some(new) = now.cell(q) else { continue };
                let grown = first.cell(q) != Some(new);
                if grown || new != Voxel::AIR {
                    tasks.push(Task { cell: (pos, xyz), voxel: new, grown });
                }
            }
        }
        tasks
    }

    /// Far view, as it stood in year 0.
    fn silhouette(&self) -> Vec<landmarks_v9::Part> {
        let plan = self.plan(self.kind.first_works());
        let up = self.base.normalize();
        let part = |at: DVec3, low: f64, high: f64, base_r: f64, top_r: f64| landmarks_v9::Part { base: self.world(at + DVec3::Z * low), axis: up, length: high - low, base_r, top_r, block: plan.wall.id };
        if plan.height <= 0.0 {
            return Vec::new();
        }
        let h = plan.height;
        let mut parts: Vec<_> = [(0.0, 0.25), (0.25, 0.6), (0.6, 1.0)].map(|(a, b)| part(DVec3::ZERO, a * h, b * h, plan.girth(a * h), plan.girth(b * h))).into();
        parts.extend(plan.spires.iter().map(|(at, r, tall)| part(*at, 0.0, *tall, *r, 0.5)));
        parts
    }
}

/// One cell the colony looks after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Task {
    pub cell: (ChunkPos, [u8; 3]),
    pub voxel: Voxel,
    /// Built, or dug, after year 0.
    pub grown: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Use {
    Nursery,
    Garden,
    Royal,
}

#[derive(Clone, Copy, Debug)]
struct Hall {
    at: DVec3,
    wide: f64,
    tall: f64,
    floor: f64,
    use_: Use,
}

/// Shape of a nest, in its own frame.
pub struct Plan {
    height: f64,
    foot: f64,
    phase: f64,
    /// Foot, radius and height.
    spires: Vec<(DVec3, f64, f64)>,
    halls: Vec<Hall>,
    /// Two ends and a radius.
    tubes: Vec<(DVec3, DVec3, f64)>,
    /// Rings of dug earth around the doorways of a warren.
    craters: Vec<DVec3>,
    wall: Voxel,
    hash: u64,
}

impl Plan {
    fn girth(&self, h: f64) -> f64 {
        let t = (h / self.height).clamp(0.0, 1.0);
        self.foot * (0.78 * (1.0 - t).powf(0.75) + 0.22 * (-h.max(0.0) / 4.0).exp())
    }

    /// Metres from the nearest room or gallery; below 0 inside one.
    pub fn void(&self, q: DVec3) -> f64 {
        let tube = |(a, b, r): &(DVec3, DVec3, f64)| {
            let ab = *b - *a;
            let t = ((q - *a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            q.distance(*a + ab * t) - r
        };
        let hall = |h: &Hall| {
            let d = q - h.at;
            let round = (DVec3::new(d.x / h.wide, d.y / h.wide, d.z / h.tall).length() - 1.0) * h.tall;
            round.max(h.floor - q.z)
        };
        self.tubes.iter().map(tube).chain(self.halls.iter().map(hall)).fold(f64::MAX, f64::min)
    }

    /// Middle of the floor of each hall below ground, and whether it is the
    /// queen's.
    pub fn deep_halls(&self) -> impl Iterator<Item = (DVec3, bool)> + '_ {
        self.halls.iter().filter(|h| h.floor < -5.0).map(|h| (DVec3::new(h.at.x, h.at.y, h.floor + 1.1), h.use_ == Use::Royal))
    }

    /// Inside the tower or one of its spires.
    fn body(&self, q: DVec3) -> bool {
        if self.height <= 0.0 || q.z < -7.0 {
            return false;
        }
        let a = q.y.atan2(q.x);
        let ribs = 1.0 + 0.09 * (a * 5.0 + self.phase).sin() + 0.05 * (a * 9.0 - self.phase + q.z * 0.12).sin();
        q.z <= self.height && q.x.same_hypot(q.y) <= self.girth(q.z) * ribs
            || self.spires.iter().any(|(at, r, tall)| {
                q.z <= *tall && (q.x - at.x).same_hypot(q.y - at.y) <= 0.4 + r * (1.0 - (q.z / tall).clamp(0.0, 1.0)).sqrt()
            })
    }

    /// The voxel at `q`, or `None` where the nest leaves the land alone.
    pub fn cell(&self, q: DVec3) -> Option<Voxel> {
        let block = |id, state_data| Voxel { id, orientation: 0, state_data };
        let void = self.void(q);
        if void < 0.0 {
            // The lowest layer of a hall is its floor.
            let hall = self.halls.iter().find(|h| (h.floor..h.floor + 1.0).contains(&q.z) && (q.x - h.at.x).same_hypot(q.y - h.at.y) < h.wide);
            let Some(h) = hall else { return Some(Voxel::AIR) };
            let spot = crate::core::seed::mix64(self.hash ^ (q.x.floor() as i64 as u64) << 20 ^ q.y.floor() as i64 as u64);
            return Some(match h.use_ {
                Use::Garden if spot % 19 == 0 => block(BIOLUM_LAMP, 0),
                Use::Garden if spot % 19 < 9 => block(MUSHROOM_BED, 3),
                Use::Royal if spot % 7 == 0 => block(BIOLUM_LAMP, 0),
                _ => Voxel::MYCELIAL_TURF,
            });
        }
        if self.body(q) || void < 1.3 && q.z < -0.5 {
            return Some(self.wall);
        }
        let heap = self.craters.iter().any(|c| {
            let d = q - *c;
            let ring = (d.x.same_hypot(d.y) - 3.4).abs();
            d.z > -2.0 && d.z < 1.7 - ring * 1.1
        });
        heap.then_some(self.wall)
    }
}

/// Every cell of a chunk with the centre of it.
pub(super) fn cells(grid: Grid, pos: ChunkPos) -> impl Iterator<Item = ([u8; 3], DVec3)> {
    (0..CHUNK_SIZE.pow(3)).map(move |i| {
        let (x, y, z) = (i % CHUNK_SIZE, i / CHUNK_SIZE % CHUNK_SIZE, i / CHUNK_SIZE / CHUNK_SIZE);
        ([x as u8, y as u8, z as u8], grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5))
    })
}

fn hosts(seed: u64, radius: f64) -> bool {
    formation::v15(seed) && radius > 200_000.0 && super::ecology::biosphere(seed) && !matches!(super::planet_class::class_of(seed).id, 41 | 42)
}

/// The colony whose ground covers `p`, if any.
pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3, reach: f64) -> Option<Colony> {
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

/// Every colony within `reach_m` of `near`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Colony> {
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
fn settle(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Colony> {
    type Key = (u64, u64, u64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Colony>>>> = OnceLock::new();
    if unit(hash, 7) > 0.85 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), hash);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(colony) = known.lock().ok().and_then(|k| k.get(&key).copied()) {
        return colony;
    }
    let colony = judge(generator, radius, hash, center);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 8192 {
            k.clear();
        }
        k.insert(key, colony);
    }
    colony
}

fn judge(generator: &PlanetGenerator, radius: f64, hash: u64, center: DVec3) -> Option<Colony> {
    let seed = generator.seed();
    let up = center.normalize();
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    // Nobody lands on top of one.
    if center.distance(DVec3::X * radius) < 180.0 {
        return None;
    }
    let column = generator.column(core(up), radius);
    if column.liquid().is_some_and(|(_, level)| level > column.ground() - 2.0) || !super::species::inhabited(seed, column.biome()) {
        return None;
    }
    let ground = column.ground() - radius;
    if generator.sea().is_some_and(|(_, level)| ground < level + 18.0) {
        return None;
    }
    let mean = super::climate_v10::mean_temperature(seed, formation::temperature(seed).unwrap_or(288.0), up, ground);
    if !(272.0..325.0).contains(&mean) {
        return None;
    }
    let dry = super::climate_v10::aridity(seed, up, true) > 0.42;
    let kind = if dry != (unit(hash, 8) < 0.2) { Kind::Cathedral } else { Kind::Warren };
    let base = up * (radius + ground);
    let mut colony = Colony { hash, kind, base, mouths: [0.0; MAX_WORKS as usize], turn: 0.0 };
    let level = |a: f64, r: f64| {
        let d = colony.world(DVec3::new(a.cos() * r, a.sin() * r, 0.0)).normalize();
        generator.surface_radius(core(d), radius) - radius - ground
    };
    // Even ground, and the doorway on its lowest side.
    let far = colony.doorway(0).1;
    let sides: Vec<f64> = (0..12).map(|i| level(f64::from(i) * TAU / 12.0, far)).collect();
    if sides.iter().any(|h| h.abs() > 6.0) {
        return None;
    }
    let lowest = (0..12).min_by(|a, b| sides[*a].total_cmp(&sides[*b])).unwrap_or(0);
    let turn = lowest as f64 * TAU / 12.0;
    let placed = Colony { turn, ..colony };
    let mouths: [f64; MAX_WORKS as usize] = std::array::from_fn(|i| {
        let (a, r) = placed.doorway(i as u32);
        level(a, r)
    });
    if kind == Kind::Warren && mouths.iter().any(|h| h.abs() > 7.0) {
        return None;
    }
    // Ground taken by people, wonders or giants.
    let taken = megaslots::slot_at(generator, radius, center).is_some_and(|s| match s.kind {
        megaslots::Use::Tree => s.center.distance(center) < 520.0,
        megaslots::Use::Nest => s.center.distance(center) < 350.0,
        _ => false,
    }) || !structures_v10::nearby(generator, radius, base, 140.0).is_empty()
        || !ruins_v9::sites_within(generator, radius, base, 70.0).is_empty()
        || !landmarks_v9::sites_within(generator, radius, base, 60.0).is_empty()
        || wonders::nearest_info(generator, radius, base, 1).is_some_and(|w| w.0.distance(base) < 160.0)
        || ruins::nearest(generator, radius, base, 1).is_some_and(|p| p.distance(base) < 110.0);
    if taken {
        return None;
    }
    (colony.turn, colony.mouths) = (turn, mouths);
    Some(colony)
}

/// High chunks of a cathedral, which the surface shell would skip as sky.
pub fn chunk_has_tower(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    at(generator, radius, chunk_center, REACH + CHUNK_HALF).is_some_and(|c| {
        let q = c.local(chunk_center);
        let (height, foot) = c.mound();
        height > 0.0 && q.z > -CHUNK_HALF && q.z < height + CHUNK_HALF && q.x.same_hypot(q.y) < foot * 1.3 + CHUNK_HALF
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v15(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let Some(colony) = at(generator, radius, grid.chunk_center(pos), REACH + CHUNK_HALF) else { return };
    let z = colony.local(grid.chunk_center(pos)).z;
    if z < -24.0 - CHUNK_HALF || z > colony.mound().0 + 10.0 + CHUNK_HALF {
        return;
    }
    let plan = colony.plan(colony.kind.first_works());
    for ([x, y, z], p) in cells(grid, pos) {
        if let Some(v) = plan.cell(colony.local(p)) {
            chunk.set(x.into(), y.into(), z.into(), v);
        }
    }
}

/// Far view of the cathedrals around `from`.
pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<landmarks_v9::Part> {
    near(generator, radius, from, reach_m).iter().flat_map(Colony::silhouette).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, universe::star_system::StarSystem};

    /// Colonies of the living worlds of some v15 systems.
    fn colonies() -> Vec<(PlanetGenerator, f64, Colony)> {
        (0..30_u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4255), formation::V15, true).planets)
            .filter(|p| p.landable() && hosts(p.seed, p.radius_m))
            .take(12)
            .flat_map(|p| {
                let g = PlanetGenerator::new(p.seed);
                let found: Vec<Colony> = [DVec3::X, DVec3::new(0.6, 0.7, -0.2), DVec3::new(-0.3, 0.2, 0.9)].into_iter().flat_map(|d| near(&g, p.radius_m, d, 4000.0)).collect();
                found.into_iter().map(move |c| (PlanetGenerator::new(p.seed), p.radius_m, c)).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn both_nests_are_found_on_v15_only_and_clear_of_the_landing_site() {
        let all = colonies();
        for kind in [Kind::Cathedral, Kind::Warren] {
            assert!(all.iter().filter(|c| c.2.kind == kind).count() > 5, "{kind:?} of {}", all.len());
        }
        for (g, r, c) in &all {
            assert!(c.base.distance(DVec3::X * *r) > 170.0);
            assert_eq!(at(g, *r, c.world(DVec3::new(30.0, -30.0, 5.0)), REACH + CHUNK_HALF), Some(*c));
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA37E << 48);
            assert!(near(&old, *r, c.base, 4000.0).is_empty(), "v14 keeps its land");
        }
    }

    /// Someone two blocks tall walks from the doorway to every hall.
    #[test]
    fn every_hall_can_be_reached_on_foot() {
        for (_, _, c) in colonies().iter().take(40) {
            for works in [c.kind.first_works(), c.kind.most_works()] {
                let plan = c.plan(works);
                let open = |p: [i32; 3]| plan.cell(DVec3::new(f64::from(p[0]) + 0.5, f64::from(p[1]) + 0.5, f64::from(p[2]) + 0.5)).is_some_and(|v| v == Voxel::AIR);
                let stand = |[x, y, z]: [i32; 3]| open([x, y, z]) && open([x, y, z + 1]) && !open([x, y, z - 1]);
                let (a, r) = c.doorway(0);
                let door = [(a.cos() * r).floor() as i32, (a.sin() * r).floor() as i32];
                let start = (-12..12).map(|z| [door[0], door[1], z]).find(|p| stand(*p)).expect("a floor at the door");
                let mut seen = std::collections::HashSet::from([start]);
                let mut line = vec![start];
                while let Some([x, y, z]) = line.pop() {
                    for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                        for dz in -3..=1 {
                            let next = [x + dx, y + dy, z + dz];
                            // Up one step at a time, with headroom for the jump.
                            if stand(next) && (dz < 1 || open([x, y, z + 2])) && (dz >= 0 || open([x + dx, y + dy, z + 1])) && seen.insert(next) {
                                line.push(next);
                            }
                        }
                    }
                }
                for h in &plan.halls {
                    let reached = seen.iter().any(|p| (DVec3::new(f64::from(p[0]), f64::from(p[1]), f64::from(p[2])) - h.at).length() < h.wide + 1.0 && f64::from(p[2]) < h.floor + 2.5);
                    assert!(reached, "{:?} {:?} of {:?} is shut", c.kind, h.use_, c.hash);
                }
            }
        }
    }

    #[test]
    fn the_generator_builds_what_the_colony_looks_after() {
        for kind in [Kind::Cathedral, Kind::Warren] {
            let (g, r, c) = colonies().into_iter().find(|c| c.2.kind == kind).unwrap();
            let first = kind.first_works();
            let tasks = c.upkeep(r, first);
            let mut chunks = HashMap::new();
            assert!(tasks.len() > 800, "{}", tasks.len());
            for t in &tasks {
                let chunk = chunks.entry(t.cell.0).or_insert_with(|| ChunkData::generate(t.cell.0, &g, r));
                let [x, y, z] = t.cell.1.map(usize::from);
                assert!(!t.grown && chunk.get(x, y, z) == t.voxel);
            }
            // More works only add to it.
            let grown = c.upkeep(r, first + 3).iter().filter(|t| t.grown).count();
            assert!(grown > 60, "{kind:?} {grown}");
            let block = |id| tasks.iter().filter(|t| t.voxel.id == id).count();
            assert!(block(MUSHROOM_BED) > 3 && block(BIOLUM_LAMP) > 0, "a garden with light");
        }
    }

    #[test]
    fn colonies_come_and_go_and_never_unbuild() {
        let all = colonies();
        let year = |i: i32| f64::from(i) * 7.0;
        for (_, _, c) in &all {
            let works: Vec<u32> = (0..100).map(|i| c.works(year(i))).collect();
            assert!(works[0] == c.kind.first_works() && works.windows(2).all(|w| w[0] <= w[1]) && works[99] > works[0]);
            let now = c.thrives(50.0);
            assert_eq!(c.thrives(50.0 + c.turns_in(50.0) - 0.5), now);
            assert_ne!(c.thrives(50.0 + c.turns_in(50.0) + 0.5), now);
        }
        let lived = all.iter().filter(|c| c.2.thrives(0.0)).count() as f64 / all.len() as f64;
        assert!((0.5..0.95).contains(&lived), "{lived}");
    }

    /// Cost of the lookup and of the stamp for ordinary chunks.
    #[test]
    #[ignore = "timing, run by hand"]
    fn cost() {
        let (g, r, c) = colonies().into_iter().find(|c| c.2.kind == Kind::Cathedral).unwrap();
        let grid = Grid::new(r);
        for (name, p) in [("nest", c.base), ("far", c.world(DVec3::new(300.0, 0.0, 0.0)))] {
            let pos = grid.chunk(p);
            let clock = std::time::Instant::now();
            (0..20).for_each(|_| stamp(&mut ChunkData::empty(), pos, &g, r));
            let stamped = clock.elapsed() / 20;
            let clock = std::time::Instant::now();
            (0..5).for_each(|_| drop(ChunkData::generate(pos, &g, r)));
            println!("{name}: stamp {stamped:?} of {:?}", clock.elapsed() / 5);
        }
        let clock = std::time::Instant::now();
        println!("upkeep {} in {:?}", c.upkeep(r, MAX_WORKS).len(), clock.elapsed());
    }
}
