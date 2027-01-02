//! Dead metropolises (worldgen v23): cities kilometres wide, as large as a
//! biome. Streets follow the land; on every lot stands what is left of a
//! tower that can be walked up, a heap or a square. Half of them were taken
//! back by the forest, the others are bare dust and concrete.
use super::{
    formation, hulk, lodestone,
    planet::PlanetGenerator,
    resonance, ruins, tell, terragarden,
    v10::unit,
    vegetation::{BARK, FOLIAGE, VINE},
    warren,
};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed},
    },
    rendering::building_blocks::{GLASS_FIRST, LAMP_FIRST, MOSSY_PLATE},
    voxel::{
        block::{Voxel, BOOKSHELF, CHEST},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

const DOMAIN: u64 = 0x4d45_5452;
/// One may lie in every square of the land this wide.
const STEP: i64 = 22_000;
const SMALLEST: i64 = 1800;
const LARGEST: i64 = 3200;
/// From one street to the next, and how much of it the street takes.
pub const PITCH: i64 = 48;
const STREET: i64 = 12;
const SIDE: i64 = PITCH - STREET;
const STOREY: i64 = 6;
/// No tower is taller: the loaded land ends there.
pub const TALLEST: i64 = 132;
/// Steepest lot that is built on.
const RELIEF: i64 = 18;
const WHITE: u16 = 1036;
const PALE: u16 = 1037;
const GREY: u16 = 1038;
const BLACK: u16 = 1039;
const STEEL: u16 = 1124;
const OLD_COPPER: u16 = 1126;
const RUBBLE: u16 = 1132;

/// Bricks with moss between them.
fn mossy() -> u16 {
    static ID: OnceLock<u16> = OnceLock::new();
    *ID.get_or_init(|| crate::rendering::building_blocks::id_of("Tijolos musgosos").unwrap_or(MOSSY_PLATE))
}

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metropolis {
    pub hash: u64,
    pub face: usize,
    pub center: (i64, i64),
    pub radius: i64,
    /// Taken back by the forest.
    pub wooded: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Nothing,
    Square,
    Heap,
    Tower,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Thing {
    Tree { tall: i64, crown: f64 },
    Post { lit: bool },
    Wreck { paint: u16 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lot {
    pub hash: u64,
    pub used: Use,
    /// Cell height of the ground floor.
    pub base: i64,
    /// Blocks the tower had over it.
    pub height: i64,
    inset: i64,
    /// Lowest and highest land of it.
    land: (i64, i64),
    /// What stands on it: cell in the lot, height of the land under it.
    things: Vec<((i64, i64), i64, Thing)>,
}

enum Part {
    Set(Voxel),
    /// Only where there is air.
    Growth(Voxel),
}

const NAMES: [&str; 12] = ["Nova São Paulo", "Ctesifonte", "Alta Brasília", "Kowloon Perdida", "Teotihuacan Nova", "Grão-Recife", "Angkor de Aço", "Babel Meridional", "Porto Ícaro", "Cahokia Maior", "Tiahuanaco Alta", "Mandala Industrial"];

/// Smooth 0..1 over some cells.
fn patchy(hash: u64, a: f64, b: f64) -> f64 {
    let (i, j) = (a.floor(), b.floor());
    let ease = |t: f64| t * t * (3.0 - 2.0 * t);
    let (s, t) = (ease(a - i), ease(b - j));
    let at = |x: f64, y: f64| unit(spatial_seed(hash, 0x5041_5443, (i + x) as i64, (j + y) as i64, 0), 1);
    let low = at(0.0, 0.0) * (1.0 - s) + at(1.0, 0.0) * s;
    let high = at(0.0, 1.0) * (1.0 - s) + at(1.0, 1.0) * s;
    low * (1.0 - t) + high * t
}

impl Metropolis {
    pub fn name(&self) -> &'static str {
        NAMES[(self.hash >> 9) as usize % NAMES.len()]
    }

    /// What was planned on a lot: use and height. Needs no land.
    fn plan(&self, i: i64, j: i64) -> (u64, Use, i64) {
        let hash = spatial_seed(self.hash, 0x4c4f_5453, i, j, 0);
        let (x, y) = ((i * PITCH + 30) as f64, (j * PITCH + 30) as f64);
        let out = (x * x + y * y).sqrt() / self.radius as f64;
        // The edge frays: the outer lots thin out.
        if out > 1.0 || unit(hash, 1) < (out - 0.72) * 2.6 {
            return (hash, Use::Nothing, 0);
        }
        let roll = unit(hash, 2);
        if roll < 0.10 {
            return (hash, Use::Square, 0);
        }
        if roll < 0.22 {
            return (hash, Use::Heap, 0);
        }
        let most = 24.0 + (TALLEST - 24) as f64 * (1.0 - out).powf(0.8);
        let tall = 12.0 + (most - 12.0) * unit(hash, 3).powf(1.4);
        (hash, Use::Tower, tall as i64 / STOREY * STOREY)
    }

    pub fn position(&self, grid: Grid, x: i64, y: i64, height: i64) -> DVec3 {
        grid.world(self.face, (self.center.0 + x) as f64 + 0.5, (self.center.1 + y) as f64 + 0.5, height as f64 + 0.5)
    }

    /// Cells from the middle of the city, if `p` is on its face.
    fn flat(&self, grid: Grid, p: DVec3) -> Option<(i64, i64)> {
        (grid.owner(p) == self.face).then(|| {
            let q = grid.locate(p);
            (q.a.floor() as i64 - self.center.0, q.b.floor() as i64 - self.center.1)
        })
    }

    pub fn holds(&self, grid: Grid, p: DVec3) -> bool {
        self.flat(grid, p).is_some_and(|(x, y)| x * x + y * y < self.radius * self.radius)
    }

    /// The lot with its land (cached).
    pub fn lot(&self, generator: &PlanetGenerator, radius: f64, i: i64, j: i64) -> Arc<Lot> {
        type Key = (u64, u64, u64, i64, i64);
        static KNOWN: OnceLock<Mutex<HashMap<Key, Arc<Lot>>>> = OnceLock::new();
        let key = (generator.seed(), radius.to_bits(), self.hash, i, j);
        let known = KNOWN.get_or_init(Default::default);
        if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).cloned()) {
            return hit;
        }
        let lot = Arc::new(self.survey(generator, radius, i, j));
        if let Ok(mut k) = known.lock() {
            if k.len() >= 16_384 {
                k.clear();
            }
            k.insert(key, lot.clone());
        }
        lot
    }

    fn survey(&self, generator: &PlanetGenerator, radius: f64, i: i64, j: i64) -> Lot {
        let grid = Grid::new(radius);
        let (hash, mut used, height) = self.plan(i, j);
        let nothing = Lot { hash, used: Use::Nothing, base: 0, height: 0, inset: 0, land: (0, 0), things: Vec::new() };
        if used == Use::Nothing {
            return nothing;
        }
        // Height of the highest solid cell of a column of the lot.
        let ground = |x: i64, y: i64| {
            let p = self.position(grid, i * PITCH + x, j * PITCH + y, radius as i64);
            let up = p.normalize();
            let up = Vec3d::new(up.x, up.y, up.z);
            (grid.owner(p) == self.face && generator.liquid_over(up, radius).is_none()).then(|| (generator.surface_radius(up, radius) - 0.5).floor() as i64)
        };
        let corners = [(STREET, STREET), (PITCH - 1, STREET), (STREET, PITCH - 1), (PITCH - 1, PITCH - 1), (30, 30), (5, 5)].map(|(x, y)| ground(x, y));
        if corners.iter().any(Option::is_none) {
            return nothing;
        }
        let all = corners.map(|c| c.expect("just checked"));
        let (low, high) = (all.into_iter().min().expect("six"), all.into_iter().max().expect("six"));
        let middle = self.position(grid, i * PITCH + 30, j * PITCH + 30, all[4]);
        if [resonance::claims, terragarden::claims, tell::claims, lodestone::claims].iter().any(|taken| taken(generator, radius, middle))
            || !hulk::near(generator, radius, middle, hulk::REACH + 40.0).is_empty()
            || !warren::near(generator, radius, middle, warren::REACH + 36.0).is_empty()
        {
            return nothing;
        }
        if used == Use::Tower && high - low > RELIEF {
            used = Use::Heap;
        }
        let mut things = Vec::new();
        let mut put = |x: i64, y: i64, t: Thing| {
            if let Some(g) = ground(x, y) {
                things.push(((x, y), g, t));
            }
        };
        put(1, 22, Thing::Post { lit: hash >> 11 & 3 == 0 });
        if hash >> 13 & 3 == 0 {
            put(6, 16 + (hash >> 20) as i64 % 24, Thing::Wreck { paint: [1046, 1041, 1043, WHITE][(hash >> 26) as usize % 4] });
        }
        if self.wooded {
            let tree = |k: u64| Thing::Tree { tall: 8 + (mix64(hash ^ k) % 11) as i64, crown: 3.0 + unit(hash ^ k, 5) * 2.0 };
            put(8, 4 + (hash >> 30) as i64 % 6, tree(1));
            put(16 + (hash >> 34) as i64 % 26, 6, tree(2));
            if used == Use::Square {
                for (k, (x, y)) in [(18, 20), (40, 18), (20, 41), (41, 40)].into_iter().enumerate() {
                    put(x, y, tree(3 + k as u64));
                }
            }
        }
        Lot { hash, used, base: low, height, inset: (hash >> 40) as i64 % 5, land: (low, high), things }
    }

    /// The pavement of a street cell; `None` where the earth shows.
    fn paving(&self, x: i64, y: i64) -> Option<u16> {
        let (lx, ly) = (x.rem_euclid(PITCH), y.rem_euclid(PITCH));
        if lx >= STREET && ly >= STREET {
            return None;
        }
        let worn = patchy(self.hash ^ 0x574f, x as f64 / 9.0, y as f64 / 9.0);
        let speck = unit(spatial_seed(self.hash, 0x5350_4543, x, y, 1), 1);
        if worn + speck * 0.25 > if self.wooded { 0.52 } else { 0.88 } {
            return None;
        }
        // Across the street, and along it.
        let (across, along) = if lx < STREET && ly < STREET { (5, 4) } else if lx < STREET { (lx, ly) } else { (ly, lx) };
        Some(match across {
            0 | 1 | 10 | 11 => if speck < 0.1 { RUBBLE } else { PALE },
            6 if along % 6 < 3 => WHITE,
            _ if speck < 0.06 => RUBBLE,
            _ => BLACK,
        })
    }
}

impl Lot {
    /// Blocks above the ground floor still standing over a cell of the tower.
    fn standing(&self, fx: i64, fy: i64) -> i64 {
        let ruin = 0.25 + 0.75 * unit(self.hash, 7);
        let bite = patchy(self.hash ^ 0x4249, fx as f64 / 10.0, fy as f64 / 10.0);
        let speck = unit(spatial_seed(self.hash, 0x544f_5053, fx, fy, 0), 1);
        self.height - (self.height as f64 * 0.8 * ruin * bite * bite + speck * 3.0) as i64
    }

    /// Highest cell of anything on it.
    fn top(&self) -> i64 {
        let things = self.things.iter().map(|(_, g, t)| g + match t {
            Thing::Tree { tall, .. } => tall + 6,
            Thing::Post { .. } => 7,
            Thing::Wreck { .. } => 2,
        });
        things.max().unwrap_or(i64::MIN).max(self.base + match self.used {
            Use::Tower => self.height + 1,
            Use::Nothing => 0,
            _ => 16,
        })
    }

    /// What the lot puts in a cell; `lx`, `ly` from the corner of its streets.
    fn part(&self, lx: i64, ly: i64, z: i64, wooded: bool) -> Option<Part> {
        self.thing(lx, ly, z).or_else(|| match self.used {
            Use::Tower => self.tower(lx - STREET - self.inset, ly - STREET - self.inset, z - self.base, wooded),
            Use::Heap => self.heap(lx, ly, z - self.base, wooded),
            Use::Square => self.monument(lx, ly, z - self.base),
            Use::Nothing => None,
        })
    }

    fn thing(&self, lx: i64, ly: i64, z: i64) -> Option<Part> {
        self.things.iter().find_map(|((x, y), ground, t)| {
            let (dx, dy, h) = (lx - x, ly - y, z - ground);
            if h < 1 {
                return None;
            }
            match *t {
                Thing::Post { lit } => match (dx, dy, h) {
                    (0, 0, 1..=6) => Some(Part::Growth(block(STEEL))),
                    (1, 0, 6) => Some(Part::Growth(block(if lit { LAMP_FIRST } else { STEEL }))),
                    _ => None,
                },
                Thing::Wreck { paint } => {
                    let inside = dx.abs() <= 1 && dy.abs() <= 2;
                    (inside && (h == 1 || h == 2 && dy.abs() <= 1)).then(|| {
                        Part::Growth(block(match h {
                            2 if dx == 0 => GLASS_FIRST,
                            1 if dx != 0 && dy.abs() == 2 => BLACK,
                            _ if spatial_seed(self.hash, 3, dx, dy, h) % 3 == 0 => OLD_COPPER,
                            _ => paint,
                        }))
                    })
                }
                Thing::Tree { tall, crown } => {
                    if dx == 0 && dy == 0 && h <= tall {
                        return Some(Part::Growth(block(BARK)));
                    }
                    let up = (h - tall) as f64 / 0.8;
                    let d = ((dx * dx + dy * dy) as f64 + up * up).sqrt() / crown;
                    (d < 0.8 + 0.3 * unit(spatial_seed(self.hash, 4, dx, dy, h), 1)).then_some(Part::Growth(block(FOLIAGE)))
                }
            }
        })
    }

    fn heap(&self, lx: i64, ly: i64, h: i64, wooded: bool) -> Option<Part> {
        let (x, y) = ((lx - 30) as f64, (ly - 30) as f64);
        let out = (x * x + y * y).sqrt() / 17.0;
        let high = (1.0 - out * out) * (4.0 + 9.0 * patchy(self.hash, lx as f64 / 5.0, ly as f64 / 5.0));
        // Counted from the lowest land: the slope drowns the rest.
        let speck = unit(spatial_seed(self.hash, 5, lx, ly, h), 1);
        let beam = (lx + ly * 2).rem_euclid(13) == 0 && speck < 0.7;
        ((h as f64) < high + (self.land.1 - self.land.0) as f64 * 0.5 && out < 1.0).then(|| {
            Part::Growth(block(match speck {
                _ if beam => STEEL,
                s if s < 0.45 => RUBBLE,
                s if wooded && s < 0.75 => mossy(),
                _ => GREY,
            }))
        })
    }

    fn monument(&self, lx: i64, ly: i64, h: i64) -> Option<Part> {
        let d = (lx - 30).abs().max((ly - 30).abs());
        let own = match h {
            -6..=1 => d <= 5,
            2 => d <= 3,
            3..=15 => d <= 1 && h < 9 + (self.hash >> 50) as i64 % 7,
            _ => false,
        };
        own.then(|| Part::Growth(block(if h > 2 && self.hash >> 47 & 1 == 0 { OLD_COPPER } else { WHITE })))
    }

    fn tower(&self, fx: i64, fy: i64, h: i64, wooded: bool) -> Option<Part> {
        let s = SIDE - 2 * self.inset;
        let wall = [GREY, WHITE, PALE, 1040, GREY, 1038][(self.hash >> 44) as usize % 6];
        let speck = unit(spatial_seed(self.hash, 0x5350_4543, fx, fy, h), 1);
        let clear = (0..s).contains(&fx) && (0..s).contains(&fy);
        if !clear {
            // Curtains of vine hang down the walls.
            let beside = (-1..=s).contains(&fx) && (-1..=s).contains(&fy) && ((0..s).contains(&fx) || (0..s).contains(&fy));
            if !wooded || !beside || h < 1 {
                return None;
            }
            let (ix, iy) = (fx.clamp(0, s - 1), fy.clamp(0, s - 1));
            let strand = spatial_seed(self.hash, 0x5649_4e45, fx, fy, 0);
            let top = self.standing(ix, iy);
            return (strand % 7 == 0 && h <= top && top - h < 6 + (strand >> 8) as i64 % 40 && speck > 0.12).then_some(Part::Growth(block(VINE)));
        }
        if h < 0 {
            return (h > -20).then_some(Part::Growth(block(GREY)));
        }
        let top = self.standing(fx, fy);
        if h > top {
            // A garden on what is left of the roof.
            return (wooded && h == top + 1 && speck < 0.35).then_some(Part::Growth(block(FOLIAGE)));
        }
        let old = |v: u16| {
            // Moss comes in stains, not evenly.
            let stain = patchy(self.hash ^ 0x4d4f, (fx + fy) as f64 / 7.0, h as f64 / 8.0);
            let moss = if wooded { (stain - 0.3).max(0.0) * 1.5 } else { 0.02 };
            Part::Set(block(if speck < 0.05 { RUBBLE } else if speck < 0.05 + moss { mossy() } else { v }))
        };
        let air = Part::Set(Voxel::AIR);
        let (storey, r) = (h / STOREY, h % STOREY);
        let own = mix64(self.hash ^ (storey as u64) << 32 ^ 0xF10);
        let stairs = (1..=2).contains(&fy) && (1..=8).contains(&fx);
        let edge = fx == 0 || fy == 0 || fx == s - 1 || fy == s - 1;
        if r == 0 {
            let well = (1..=2).contains(&fy) && (3..=6).contains(&fx);
            let fallen = !edge && !stairs && patchy(own, fx as f64 / 6.0, fy as f64 / 6.0) > 0.74;
            return Some(if storey > 0 && (well || fallen) { air } else { old(if storey == 0 { PALE } else { GREY }) });
        }
        if edge {
            let along = if fx == 0 || fx == s - 1 { fy } else { fx };
            let corner = along == 0 || along == s - 1;
            let door = storey == 0 && (along - s / 2).abs() <= 2 && r <= 4;
            let blown = !corner && patchy(self.hash ^ u64::from(fx == 0) ^ u64::from(fy == 0) << 1 ^ 0x424c, along as f64 / 7.0 + if fx == s - 1 || fy == s - 1 { 50.0 } else { 0.0 }, h as f64 / 9.0) > 0.77;
            let window = (2..=4).contains(&r) && along % 4 != 0 && along > 1 && along < s - 2;
            return Some(match () {
                () if door || blown => air,
                () if window => if speck < 0.16 { Part::Set(block(GLASS_FIRST)) } else { air },
                () if along % 8 == 0 => old(STEEL),
                () => old(wall),
            });
        }
        if stairs {
            return Some(if r == fx - 1 && fx >= 2 { Part::Set(block(STEEL)) } else { air });
        }
        let chest = |state_data| Part::Set(Voxel { state_data, ..block(CHEST) });
        let half = s / 2;
        Some(match () {
            () if fx % 9 == 5 && fy % 9 == 6 => old(wall),
            () if own & 1 == 0 && fx == half && fy > 4 && fy % 9 > 2 => old(wall),
            () if r == 1 && (fx, fy) == (s - 3, s - 3) && own >> 8 & 127 < 20 => chest(if storey > 6 && own >> 16 & 3 == 0 { ruins::RELIC_CHEST } else { ruins::LOOT_CHEST }),
            () if r <= 2 && fx == s - 2 && (6..=9).contains(&fy) && own >> 20 & 3 == 0 => Part::Set(Voxel { state_data: ruins::LOOT_CHEST, ..block(BOOKSHELF) }),
            () if r == STOREY - 1 && (fx, fy) == (half - 3, half) && own >> 24 & 7 == 0 => Part::Set(block(LAMP_FIRST)),
            () if r == 1 && wooded && patchy(own ^ 7, fx as f64 / 4.0, fy as f64 / 4.0) > 0.66 && speck < 0.6 => Part::Set(block(FOLIAGE)),
            () if r == 1 && speck < 0.03 => Part::Set(block(RUBBLE)),
            () => air,
        })
    }
}

pub fn hosts(planet: u64, radius: f64) -> bool {
    formation::v23(planet) && radius > 200_000.0 && !formation::is_flesh_world(planet)
}

fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Metropolis> {
    type Key = (u64, u64, usize, i64, i64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Metropolis>>>> = OnceLock::new();
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).copied()) {
        return hit;
    }
    let base = spatial_seed(generator.seed(), DOMAIN, face as i64, sx, sy);
    let found = (base % 100 < 65).then(|| (0..14).find_map(|k| resolve(generator, radius, grid, face, (sx, sy), mix64(base ^ k << 40)))).flatten();
    if let Ok(mut k) = known.lock() {
        if k.len() >= 1024 {
            k.clear();
        }
        k.insert(key, found);
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, (sx, sy): (i64, i64), hash: u64) -> Option<Metropolis> {
    let wide = SMALLEST + ((hash >> 4) % (LARGEST - SMALLEST) as u64) as i64;
    let span = (STEP - 2 * LARGEST) as u64;
    let a = sx * STEP + LARGEST + ((hash >> 16) % span) as i64;
    let b = sy * STEP + LARGEST + ((hash >> 36) % span) as i64;
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    if a < wide || b < wide || a >= edge - wide || b >= edge - wide {
        return None;
    }
    // Most of it has to be dry and walkable.
    let (mut dry, mut all) = (0, 0);
    for x in -3..=3 {
        for y in -3..=3 {
            let at = |dx: f64| {
                let p = grid.world(face, (a + x * wide / 4) as f64 + dx, (b + y * wide / 4) as f64, radius);
                let up = p.normalize();
                let up = Vec3d::new(up.x, up.y, up.z);
                (grid.owner(p) == face && generator.liquid_over(up, radius).is_none()).then(|| generator.surface_radius(up, radius))
            };
            all += 1;
            dry += i32::from(matches!((at(0.0), at(30.0)), (Some(g), Some(h)) if (g - h).abs() < 6.0));
        }
    }
    (dry * 100 >= all * 72).then_some(Metropolis { hash, face, center: (a, b), radius: wide, wooded: hash >> 60 & 1 == 0 })
}

/// Every one with some of it within `reach_m` of `from`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<Metropolis> {
    if from == DVec3::ZERO || !hosts(generator.seed(), radius) {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let q = grid.locate(from);
    let (ca, cb) = (q.a as i64, q.b as i64);
    let reach = reach_m.ceil() as i64 + LARGEST;
    let mut out = Vec::new();
    let far = |m: &Metropolis| (((m.center.0 - ca).pow(2) + (m.center.1 - cb).pow(2)) as f64).sqrt() - m.radius as f64;
    for sx in (ca - reach).div_euclid(STEP)..=(ca + reach).div_euclid(STEP) {
        for sy in (cb - reach).div_euclid(STEP)..=(cb + reach).div_euclid(STEP) {
            out.extend(site(generator, radius, grid, q.face, sx, sy).filter(|m| far(m) <= reach_m));
        }
    }
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

/// The city one stands in.
pub fn inside(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Metropolis> {
    near(generator, radius, p, 1.0).into_iter().find(|m| m.holds(Grid::new(radius), p))
}

/// Nothing of the wild grows here: nowhere in a bare city, and not through
/// the towers of a wooded one.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    let Some(m) = inside(generator, radius, p) else { return false };
    if !m.wooded {
        return true;
    }
    let Some((x, y)) = m.flat(Grid::new(radius), p) else { return false };
    let (lx, ly) = (x.rem_euclid(PITCH), y.rem_euclid(PITCH));
    let (_, used, _) = m.plan(x.div_euclid(PITCH), y.div_euclid(PITCH));
    lx >= STREET - 2 && ly >= STREET - 2 && matches!(used, Use::Tower | Use::Heap)
}

fn lots_of(m: &Metropolis, chunk_a: i64, chunk_b: i64) -> impl Iterator<Item = (i64, i64)> {
    let size = CHUNK_SIZE as i64;
    let (ox, oy) = (chunk_a * size - m.center.0, chunk_b * size - m.center.1);
    // Crowns and vines reach a little over the edge of their lot.
    let span = move |o: i64| (o - 6).div_euclid(PITCH)..=(o + size + 6).div_euclid(PITCH);
    span(ox).flat_map(move |i| span(oy).map(move |j| (i, j)))
}

/// Does a tower reach into this chunk, over the land?
pub fn chunk_has_tower(generator: &PlanetGenerator, radius: f64, center: DVec3) -> bool {
    let Some(m) = near(generator, radius, center, 40.0).into_iter().next() else { return false };
    let grid = Grid::new(radius);
    let pos = grid.chunk(center);
    let (face, a) = split(pos.x);
    let low = pos.z * CHUNK_SIZE as i64;
    face == m.face && lots_of(&m, a, pos.y).any(|(i, j)| {
        let lot = m.lot(generator, radius, i, j);
        lot.used != Use::Nothing && lot.top() >= low && low + CHUNK_SIZE as i64 > lot.base
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v23(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    let Some(m) = near(generator, radius, grid.chunk_center(pos), 40.0).into_iter().find(|m| m.face == face) else { return };
    let (ox, oy, oz) = (chunk_a * size - m.center.0, pos.y * size - m.center.1, pos.z * size);
    for (i, j) in lots_of(&m, chunk_a, pos.y) {
        let lot = m.lot(generator, radius, i, j);
        if lot.used == Use::Nothing || oz > lot.top() + 1 || oz + size < lot.base - 20 {
            continue;
        }
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                let (cx, cy) = (ox + x as i64, oy + y as i64);
                let (lx, ly) = (cx - i * PITCH, cy - j * PITCH);
                if !(-6..PITCH + 6).contains(&lx) || !(-6..PITCH + 6).contains(&ly) {
                    continue;
                }
                let mine = (0..PITCH).contains(&lx) && (0..PITCH).contains(&ly);
                if let Some(id) = mine.then(|| m.paving(cx, cy)).flatten() {
                    // The land of the street: solid under open sky.
                    let open = |z: usize| {
                        if z + 1 < CHUNK_SIZE {
                            return !chunk.get(x, y, z + 1).is_solid();
                        }
                        let p = m.position(grid, cx, cy, oz + z as i64);
                        let up = p.normalize();
                        (generator.surface_radius(Vec3d::new(up.x, up.y, up.z), radius) - 0.5).floor() as i64 <= oz + z as i64
                    };
                    let near = |z: i64| (lot.land.0 - 6..=lot.land.1 + 6).contains(&z);
                    let top = (0..CHUNK_SIZE).rev().find(|z| near(oz + *z as i64) && chunk.get(x, y, *z).is_solid() && !matches!(chunk.get(x, y, *z).id, FOLIAGE | BARK | VINE) && open(*z));
                    if let Some(z) = top {
                        chunk.set(x, y, z, block(id));
                    }
                }
                for z in 0..CHUNK_SIZE {
                    match lot.part(lx, ly, oz + z as i64, m.wooded) {
                        Some(Part::Set(v)) => chunk.set(x, y, z, v),
                        Some(Part::Growth(v)) if chunk.get(x, y, z) == Voxel::AIR => chunk.set(x, y, z, v),
                        _ => {}
                    }
                }
            }
        }
    }
}

/// A tower seen from afar: middle of its foot, height, half its side, block.
pub struct Far {
    pub base: DVec3,
    /// Over one of its corners.
    pub corner: DVec3,
    pub height: f64,
    pub half: f64,
    pub block: u16,
}

/// The tallest towers of the skyline, at most `most` of them.
pub fn skyline(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64, most: usize) -> Vec<Far> {
    let grid = Grid::new(radius);
    let mut out = Vec::new();
    for m in near(generator, radius, from, reach_m).into_iter().take(2) {
        let Some((x, y)) = m.flat(grid, from) else { continue };
        let n = m.radius / PITCH + 1;
        for i in -n..=n {
            for j in -n..=n {
                let (_, used, height) = m.plan(i, j);
                let far = (((i * PITCH + 30 - x).pow(2) + (j * PITCH + 30 - y).pow(2)) as f64).sqrt();
                if used == Use::Tower && far < reach_m {
                    out.push((height as f64 / far.max(100.0), m, i, j));
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.total_cmp(&a.0));
    out.truncate(most);
    out.into_iter().filter_map(|(_, m, i, j)| {
        let lot = m.lot(generator, radius, i, j);
        let s = SIDE - 2 * lot.inset;
        let seen = [(s / 4, s / 4), (3 * s / 4, s / 4), (s / 4, 3 * s / 4), (3 * s / 4, 3 * s / 4)].iter().map(|(x, y)| lot.standing(*x, *y)).sum::<i64>() / 4;
        (lot.used == Use::Tower).then(|| Far {
            base: m.position(grid, i * PITCH + STREET + SIDE / 2, j * PITCH + STREET + SIDE / 2, lot.base - 2),
            corner: m.position(grid, i * PITCH + STREET + lot.inset, j * PITCH + STREET + lot.inset, lot.base - 2),
            height: seen as f64 + 2.0,
            half: s as f64 * 0.5,
            block: if m.wooded && lot.hash >> 3 & 1 == 0 { mossy() } else { GREY },
        })
    }).collect()
}

/// The closest one to `from`; `wooded` asks for a kind.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3, wooded: Option<bool>) -> Option<Metropolis> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = super::v10::frame(up);
    (0..120).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 16_000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * turn.cos() + north * turn.sin()) * r).normalize() * radius;
        near(generator, radius, p, 12_000.0).into_iter().find(|m| wooded.is_none_or(|w| w == m.wooded))
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};
    use std::collections::{HashSet, VecDeque};

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..400_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4d45), formation::V23, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    /// From the street up the stairs, as far as the tower still stands.
    #[test]
    fn towers_are_climbed_from_the_street() {
        let mut best = Vec::new();
        for k in 0..60_u64 {
            let hash = mix64(k ^ 99);
            let lot = Lot { hash, used: Use::Tower, base: 0, height: 60, inset: (hash >> 40) as i64 % 5, land: (0, 0), things: Vec::new() };
            let solid = |c: (i64, i64, i64)| match lot.part(c.0, c.1, c.2, k % 2 == 0) {
                Some(Part::Set(v) | Part::Growth(v)) => v.is_solid(),
                None => c.2 <= 0,
            };
            let stands = |c: (i64, i64, i64)| !solid(c) && !solid((c.0, c.1, c.2 + 1)) && solid((c.0, c.1, c.2 - 1));
            let start = (5, 20, 1);
            let (mut seen, mut queue) = (HashSet::from([start]), VecDeque::from([start]));
            while let Some(c) = queue.pop_front() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for dz in [1, 0, -1] {
                        let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                        let clear = if dz > 0 { !solid((c.0, c.1, c.2 + 2)) } else { (dz..=1).all(|k| !solid((n.0, n.1, c.2 + k))) };
                        if clear && stands(n) && (0..PITCH).contains(&n.0) && (0..PITCH).contains(&n.1) && seen.insert(n) {
                            queue.push_back(n);
                        }
                    }
                }
            }
            best.push(seen.iter().map(|c| c.2).max().unwrap());
        }
        best.sort_unstable();
        println!("TOWERS of 60: climbed to {} / {} / {}", best[0], best[30], best[59]);
        assert!(best[0] >= 7 && best[30] >= 30);
    }

    #[test]
    fn they_are_as_large_as_a_biome_and_only_on_v23() {
        let (mut seen, mut woods) = (0, HashSet::new());
        for p in worlds().take(8) {
            let g = PlanetGenerator::new(p.seed);
            let Some(m) = closest(&g, p.radius_m, DVec3::X, None) else { continue };
            seen += 1;
            woods.insert(m.wooded);
            assert!(m.radius * 2 >= 3600);
            let grid = Grid::new(p.radius_m);
            let n = m.radius / PITCH;
            let towers = (-n..=n).flat_map(|i| (-n..=n).map(move |j| (i, j))).filter(|(i, j)| m.plan(*i, *j).1 == Use::Tower).count();
            assert!(towers > 1500, "{towers}");
            let real = (-5..5).flat_map(|i| (-5..5).map(move |j| (i, j))).map(|(i, j)| m.lot(&g, p.radius_m, i, j)).filter(|l| l.used == Use::Tower).count();
            println!("METROPOLIS {} {} m wide, wooded {}, {towers} towers planned, {real} of 100 in the middle", m.name(), m.radius * 2, m.wooded);
            let at = m.position(grid, 0, 0, p.radius_m as i64);
            assert!(inside(&g, p.radius_m, at).is_some());
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA386 << 48);
            assert!(near(&old, p.radius_m, at, 50.0).is_empty(), "v22 keeps its land");
        }
        assert!(seen >= 5 && woods.len() == 2, "{seen} {woods:?}");
    }
}
