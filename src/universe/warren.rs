//! Buried towns (worldgen v22): two storeys of halls, corridors and rooms cut
//! in the rock, reached by a spiral stair under a small kiosk. First comes the
//! plan: a way from the door to a stair, and from it to the vault. `wfc` fills
//! in the rest around that way, and what nobody can walk to stays rock.
use super::{
    formation, hulk,
    planet::PlanetGenerator,
    ruins,
    v10::unit,
    wfc::{self, turned, Module, Wave},
};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed},
    },
    rendering::building_blocks::{LAMP_FIRST, MOSSY_PLATE},
    voxel::{
        block::{Voxel, BOOKSHELF, CHEST},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
        interaction::Cell,
    },
};
use glam::DVec3;
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, OnceLock},
};

const DOMAIN: u64 = 0x5741_5252;
const STEP: i64 = 3400;
const MARGIN: i64 = 70;
const TRIES: u64 = 10;
/// Tiles on a side, and cells on the side of a tile.
const N: i64 = 9;
const TILE: i64 = 7;
/// From one floor to the next.
const PITCH: i64 = 7;
/// Half the town, in cells.
const HALF: i64 = N * TILE / 2;
/// Everything of it is this close to its middle.
pub const REACH: f64 = 52.0;
/// Rock kept over the upper storey, and height of the kiosk.
const COVER: i64 = 7;
const KIOSK: i64 = 5;
/// Steepest land over it.
const RELIEF: f64 = 14.0;
const WALL: u16 = 1038;
const STEEL: u16 = 1124;
const RUBBLE: u16 = 1132;

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Rock,
    Way,
    Room,
    Hall,
    /// Lower and upper half of an inner stair.
    Rise,
    Fall,
    /// Where the spiral from the surface arrives.
    Gate,
    Vault,
}

/// Sockets: 0 wall, 1 door, 2 open hall.
fn modules() -> &'static [Module<Kind>] {
    static ALL: OnceLock<Vec<Module<Kind>>> = OnceLock::new();
    ALL.get_or_init(|| {
        use Kind::*;
        let flat = |k, s, w| turned(k, s, false, false, w);
        [
            flat(Rock, [0; 4], 3.0),
            flat(Way, [1, 0, 1, 0], 2.4),
            flat(Way, [1, 1, 0, 0], 2.0),
            flat(Way, [1, 1, 1, 0], 1.2),
            flat(Way, [1; 4], 0.4),
            flat(Room, [0, 1, 0, 0], 1.6),
            flat(Hall, [2, 2, 0, 0], 1.0),
            flat(Hall, [2, 2, 0, 2], 0.9),
            flat(Hall, [2; 4], 0.5),
            flat(Hall, [2, 2, 1, 2], 0.8),
            flat(Hall, [2, 2, 1, 0], 0.5),
            turned(Rise, [0, 1, 0, 0], true, false, 0.2),
            turned(Fall, [0, 1, 0, 0], false, true, 0.2),
            flat(Gate, [0, 1, 0, 0], 1.0),
            flat(Vault, [0, 1, 0, 0], 1.0),
        ]
        .concat()
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Warren {
    pub hash: u64,
    pub face: usize,
    pub center: (i64, i64),
    /// Cell height of the lower floor.
    pub floor: i64,
    /// Floor of the kiosk over `floor`.
    top: i64,
    /// Module of each tile, and its quarter turns.
    tiles: Vec<(Kind, u8, [u8; 6])>,
    gate: [i64; 3],
    vault: [i64; 3],
}

const NAMES: [&str; 8] = ["Nova Ur", "Çatal Fundo", "Derinkuyu Austral", "Abrigo Mandacaru", "Cidade-Raiz", "Petra Cega", "Lapa do Norte", "Matmata Velha"];

/// Cells around the inner 5x5 of a tile, from one corner.
fn ring(x: i64, y: i64) -> Option<i64> {
    match (x, y) {
        (1..=5, 1) => Some(x - 1),
        (5, 2..=5) => Some(y + 3),
        (1..=4, 5) => Some(13 - x),
        (1, 2..=4) => Some(17 - y),
        _ => None,
    }
}

/// A quarter turn back, around the middle of a tile.
fn back(x: i64, y: i64, turn: u8) -> (i64, i64) {
    (0..turn).fold((x, y), |(x, y), _| (y, TILE - 1 - x))
}

impl Warren {
    pub fn name(&self) -> &'static str {
        NAMES[(self.hash >> 9) as usize % NAMES.len()]
    }

    fn index(at: [i64; 3]) -> usize {
        (at[0] + N * (at[1] + N * at[2])) as usize
    }

    /// Middle of a tile, cells from the middle of the town.
    fn middle(at: [i64; 3]) -> (i64, i64, i64) {
        (at[0] * TILE + 3 - HALF, at[1] * TILE + 3 - HALF, at[2] * PITCH + 1)
    }

    /// Beside the kiosk, on the ground.
    pub fn door(&self) -> (i64, i64, i64) {
        let (x, y, _) = Self::middle(self.gate);
        (x, y + 5, self.top + 1)
    }

    /// In front of the vault's chest.
    pub fn heart(&self) -> (i64, i64, i64) {
        Self::middle(self.vault)
    }

    /// Middles of the rooms, for who keeps watch in them.
    pub fn rooms(&self) -> impl Iterator<Item = (i64, i64, i64)> + '_ {
        (0..self.tiles.len()).filter(|i| matches!(self.tiles[*i].0, Kind::Hall | Kind::Vault)).map(|i| {
            let i = i as i64;
            Self::middle([i % N, i / N % N, i / (N * N)])
        })
    }

    pub fn position(&self, grid: Grid, (x, y, h): (i64, i64, i64)) -> DVec3 {
        grid.world(self.face, (self.center.0 + x) as f64 + 0.5, (self.center.1 + y) as f64 + 0.5, (self.floor + h) as f64 + 0.5)
    }

    /// What the town puts in a cell; `None` leaves the land alone.
    pub fn part(&self, x: i64, y: i64, h: i64) -> Option<Voxel> {
        let (ax, ay) = (x + HALF, y + HALF);
        if !(0..N * TILE).contains(&ax) || !(0..N * TILE).contains(&ay) || h < 0 {
            return None;
        }
        let (tx, ty) = (ax / TILE, ay / TILE);
        let (lx, ly) = (ax % TILE, ay % TILE);
        let speck = unit(spatial_seed(self.hash, 0x5350_4543, x, y, h), 1);
        if (tx, ty) == (self.gate[0], self.gate[1]) && h >= PITCH {
            let turn = self.tiles[Self::index(self.gate)].1;
            return self.shaft(back(lx, ly, turn), h - PITCH, speck);
        }
        if h >= 2 * PITCH {
            return None;
        }
        let (kind, turn, sockets) = self.tiles[Self::index([tx, ty, h / PITCH])];
        if kind == Kind::Rock {
            return None;
        }
        let h = h % PITCH;
        let (px, py) = back(lx, ly, turn);
        let old = |v: u16| block(if speck < 0.05 { RUBBLE } else if speck < 0.17 { MOSSY_PLATE } else { v });
        // Stairs go through both slabs.
        if let Some(k) = ring(px, py).filter(|k| *k < 6) {
            match kind {
                Kind::Rise if h == k + 1 => return Some(block(STEEL)),
                Kind::Rise if h == PITCH - 1 => return Some(Voxel::AIR),
                Kind::Fall if h == 0 => return Some(Voxel::AIR),
                _ => {}
            }
        }
        if h == 0 {
            return Some(old(WALL));
        }
        if h == PITCH - 1 {
            let lit = (lx, ly) == (3, 3) && (kind != Kind::Way || sockets[..4].iter().filter(|s| **s > 0).count() > 2);
            return Some(if lit { block(LAMP_FIRST) } else { old(WALL) });
        }
        // Each side wall, open where its socket says so.
        for (d, far, along) in [(0, lx == TILE - 1, ly), (1, ly == TILE - 1, lx), (2, lx == 0, ly), (3, ly == 0, lx)] {
            if far {
                let open = match sockets[d] {
                    1 => (2..=4).contains(&along) && h <= 3,
                    2 => (1..=5).contains(&along),
                    _ => false,
                };
                return Some(if open { Voxel::AIR } else { old(WALL) });
            }
        }
        if kind == Kind::Way {
            // A corridor is as wide as its doors.
            let inside = (2..=4).contains(&lx) && (2..=4).contains(&ly)
                || sockets[0] > 0 && lx > 4 && (2..=4).contains(&ly)
                || sockets[2] > 0 && lx < 2 && (2..=4).contains(&ly)
                || sockets[1] > 0 && ly > 4 && (2..=4).contains(&lx)
                || sockets[3] > 0 && ly < 2 && (2..=4).contains(&lx);
            return Some(if inside && h <= 4 { Voxel::AIR } else { old(WALL) });
        }
        let chest = |state_data| Voxel { state_data, ..block(CHEST) };
        let tile = mix64(self.hash ^ (tx << 16 | ty << 8) as u64 ^ 0xF17);
        Some(match (kind, px, py, h) {
            (Kind::Vault, 3, 1, 1) => chest(ruins::RELIC_CHEST),
            (Kind::Vault, 1 | 5, 1 | 5, _) => block(STEEL),
            (Kind::Vault, 2 | 4, 1, 1) => Voxel { state_data: ruins::LOOT_CHEST, ..block(BOOKSHELF) },
            (Kind::Room, 3, 1, 1) if tile % 100 < 55 => chest(ruins::LOOT_CHEST),
            (Kind::Room, 1, 1 | 2, 1 | 2) if tile >> 9 & 1 == 0 => block(BOOKSHELF),
            (Kind::Hall, 3, 3, _) if sockets[..4].iter().all(|s| *s == 2) => block(STEEL),
            (Kind::Hall | Kind::Room, 1 | 5, 1 | 5, 1) if speck < 0.3 => block(RUBBLE),
            _ => Voxel::AIR,
        })
    }

    /// The spiral from the upper storey to the kiosk; `h` from its floor.
    fn shaft(&self, (x, y): (i64, i64), h: i64, speck: f64) -> Option<Voxel> {
        let top = self.top - PITCH;
        let wall = x == 0 || y == 0 || x == TILE - 1 || y == TILE - 1;
        if h > top {
            // Four posts and a roof: one walks in from every side.
            let corner = (x == 0 || x == TILE - 1) && (y == 0 || y == TILE - 1);
            return match h - top {
                n if n < KIOSK => Some(if corner || (x, y) == (3, 3) && n == 1 { block(STEEL) } else { Voxel::AIR }),
                KIOSK => Some(if (x, y) == (3, 3) { block(LAMP_FIRST) } else { block(if speck < 0.25 { MOSSY_PLATE } else { WALL }) }),
                _ => None,
            };
        }
        if wall {
            let open = y == TILE - 1 && (2..=4).contains(&x) && (1..=3).contains(&h);
            return Some(if open { Voxel::AIR } else { block(if speck < 0.17 { MOSSY_PLATE } else { WALL }) });
        }
        let Some(k) = ring(x, y) else {
            return Some(block(if (h + 2) % 8 == 0 && (x, y) != (3, 3) { LAMP_FIRST } else { STEEL }));
        };
        if h == 0 || h % 16 == (k + 1) % 16 {
            return Some(block(STEEL));
        }
        // Last step of this column under the top: near it there is no lid.
        let last = top - (top - (k + 1)).rem_euclid(16);
        Some(if h == top && last < top - 4 { block(WALL) } else { Voxel::AIR })
    }

    fn silhouette(&self, grid: Grid) -> super::landmarks_v9::Part {
        let (x, y, _) = Self::middle(self.gate);
        let base = self.position(grid, (x, y, self.top));
        super::landmarks_v9::Part { base, axis: base.normalize(), length: KIOSK as f64, base_r: 3.5, top_r: 3.5, block: WALL }
    }
}

/// Rock, then the plan, then what the collapse makes of the rest.
fn plan(hash: u64) -> (Vec<(Kind, u8, [u8; 6])>, [i64; 3], [i64; 3]) {
    let all = modules();
    let pick = |salt: u64, n: u64| (mix64(hash ^ salt) % n) as i64;
    for salt in 0.. {
        let p = |k: u64, n: u64| pick(salt << 8 | k, n);
        let gate = [1 + p(1, 2), 1 + p(2, 7), 1];
        let stair = [4 + p(3, 2), 1 + p(4, 7), 1];
        let vault = [1 + p(5, 7), 1 + p(6, 7), 0];
        let turns = [p(7, 4), p(8, 4), p(9, 4)];
        if (vault[0] - stair[0]).abs() + (vault[1] - stair[1]).abs() < 3 {
            continue;
        }
        let low = [stair[0], stair[1], 0];
        // The tile before a door that faces +y turned `t` times.
        let before = |at: [i64; 3], t: i64| {
            let d = ((1 + t) % 4) as usize;
            ([at[0] + wfc::SIDES[d][0], at[1] + wfc::SIDES[d][1], at[2]], d)
        };
        let Some(upper) = walk(before(gate, turns[0]).0, before(stair, turns[1]).0, &[gate, stair], hash ^ salt) else { continue };
        let Some(lower) = walk(before(low, turns[1]).0, before(vault, turns[2]).0, &[low, vault], !hash ^ salt) else { continue };
        let mut wave = Wave::new([N, N, 2], all);
        let fixed = [(gate, Kind::Gate, turns[0]), (stair, Kind::Fall, turns[1]), (low, Kind::Rise, turns[1]), (vault, Kind::Vault, turns[2])];
        for i in 0..wave.cells.len() {
            let at = wave.at(i);
            let own = fixed.iter().find(|f| f.0 == at);
            wave.only(at, all, |m| match own {
                Some((_, k, t)) => m.kind == *k && i64::from(m.turn) == *t,
                None => !matches!(m.kind, Kind::Gate | Kind::Vault),
            });
        }
        let ends = [(&upper, before(gate, turns[0]).1, before(stair, turns[1]).1), (&lower, before(low, turns[1]).1, before(vault, turns[2]).1)];
        for (way, first, last) in ends {
            for (i, at) in way.iter().enumerate() {
                let side = |to: [i64; 3]| (0..4).find(|d| at[0] + wfc::SIDES[*d][0] == to[0] && at[1] + wfc::SIDES[*d][1] == to[1]).expect("steps are one tile long");
                let from = if i == 0 { wfc::facing(first) } else { side(way[i - 1]) };
                let to = if i + 1 == way.len() { wfc::facing(last) } else { side(way[i + 1]) };
                wave.only(*at, all, |m| m.sockets[from] > 0 && m.sockets[to] > 0);
            }
        }
        // Another seed, then another plan: some plan always works out.
        let Some(got) = (0..4).find_map(|k| wave.clone().solve(all, mix64(hash ^ salt << 16 ^ k))) else { continue };
        let mut tiles: Vec<_> = got.iter().map(|m| (all[*m].kind, all[*m].turn, all[*m].sockets)).collect();
        // What the way does not reach goes back to rock.
        let mut seen = vec![false; tiles.len()];
        let mut queue = VecDeque::from([wave.index(gate).expect("inside")]);
        while let Some(i) = queue.pop_front() {
            if std::mem::replace(&mut seen[i], true) {
                continue;
            }
            let at = wave.at(i);
            queue.extend((0..6).filter(|d| tiles[i].2[*d] > 0).filter_map(|d| wave.index([0, 1, 2].map(|k| at[k] + wfc::SIDES[d][k]))));
        }
        for (t, _) in tiles.iter_mut().zip(&seen).filter(|(_, s)| !**s) {
            *t = (Kind::Rock, 0, [0; 6]);
        }
        return (tiles, gate, vault);
    }
    unreachable!("the plans never run out")
}

/// A winding way between two tiles of a storey, around the blocked ones.
fn walk(from: [i64; 3], to: [i64; 3], blocked: &[[i64; 3]], hash: u64) -> Option<Vec<[i64; 3]>> {
    let free = |t: [i64; 3]| (0..N).contains(&t[0]) && (0..N).contains(&t[1]) && !blocked.contains(&t);
    if !free(from) || !free(to) {
        return None;
    }
    // Cheapest way over tiles of random cost, by plain relaxation: 81 tiles.
    let cost = |t: [i64; 3]| 1 + (spatial_seed(hash, 0x5741_4c4b, t[0], t[1], t[2]) % 5) as i64;
    let mut best: HashMap<[i64; 3], (i64, [i64; 3])> = HashMap::from([(from, (0, from))]);
    let mut queue = VecDeque::from([from]);
    while let Some(t) = queue.pop_front() {
        let so_far = best[&t].0;
        for d in 0..4 {
            let n = [t[0] + wfc::SIDES[d][0], t[1] + wfc::SIDES[d][1], t[2]];
            let c = so_far + cost(n);
            if free(n) && best.get(&n).is_none_or(|b| c < b.0) {
                best.insert(n, (c, t));
                queue.push_back(n);
            }
        }
    }
    let mut way = vec![to];
    while *way.last()? != from {
        way.push(best.get(way.last()?)?.1);
    }
    way.reverse();
    Some(way)
}

pub fn hosts(planet: u64, radius: f64) -> bool {
    formation::v22(planet) && radius > 200_000.0 && !formation::is_flesh_world(planet)
}

/// The town in grid cell (face, sx, sy), if any (cached).
fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Arc<Warren>> {
    type Key = (u64, u64, usize, i64, i64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Arc<Warren>>>>> = OnceLock::new();
    let hash = spatial_seed(generator.seed(), DOMAIN, face as i64, sx, sy);
    if hash % 100 >= 60 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).cloned()) {
        return hit;
    }
    let found = (0..TRIES).find_map(|k| resolve(generator, radius, grid, face, (sx, sy), mix64(hash ^ k << 40))).map(Arc::new);
    if let Ok(mut k) = known.lock() {
        if k.len() >= 1024 {
            k.clear();
        }
        k.insert(key, found.clone());
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, (sx, sy): (i64, i64), hash: u64) -> Option<Warren> {
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let span = (STEP - 2 * MARGIN) as u64;
    let a = sx * STEP + MARGIN + ((hash >> 8) % span) as i64;
    let b = sy * STEP + MARGIN + ((hash >> 32) % span) as i64;
    if a < MARGIN || b < MARGIN || a >= edge - MARGIN || b >= edge - MARGIN {
        return None;
    }
    let far = grid.world(face, a as f64, b as f64, radius);
    if grid.owner(far) != face || far.distance(DVec3::X * radius) < 260.0 {
        return None;
    }
    let ground = |x: i64, y: i64| {
        let p = grid.world(face, (a + x) as f64 + 0.5, (b + y) as f64 + 0.5, radius);
        let up = p.normalize();
        let up = Vec3d::new(up.x, up.y, up.z);
        (grid.owner(p) == face && generator.liquid_over(up, radius).is_none()).then(|| generator.surface_radius(up, radius))
    };
    let (mut low, mut high) = (f64::MAX, f64::MIN);
    for x in (-HALF..=HALF).step_by(7) {
        for y in (-HALF..=HALF).step_by(7) {
            let g = ground(x, y)?;
            (low, high) = (low.min(g), high.max(g));
        }
    }
    if high - low > RELIEF || generator.sea().is_some_and(|(_, level)| low - radius < level + 4.0) {
        return None;
    }
    let base = grid.world(face, a as f64, b as f64, low);
    if hulk::taken(generator, radius, base) || !hulk::near(generator, radius, base, REACH + hulk::REACH + 10.0).is_empty() {
        return None;
    }
    let floor = low.floor() as i64 - 2 * PITCH - COVER;
    let (tiles, gate, vault) = plan(hash);
    let (x, y, _) = Warren::middle(gate);
    let top = ground(x, y)?.floor() as i64 - 1 - floor;
    Some(Warren { hash, face, center: (a, b), floor, top, tiles, gate, vault })
}

/// Every town whose middle is within `reach_m` of `from`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<Arc<Warren>> {
    if from == DVec3::ZERO || !hosts(generator.seed(), radius) {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let q = grid.locate(from);
    let (ca, cb) = (q.a as i64, q.b as i64);
    let reach = reach_m.ceil() as i64;
    let mut out = Vec::new();
    let far = |t: &Warren| t.position(grid, (0, 0, 0)).normalize().distance(from.normalize()) * radius;
    for sx in (ca - reach).div_euclid(STEP)..=(ca + reach).div_euclid(STEP) {
        for sy in (cb - reach).div_euclid(STEP)..=(cb + reach).div_euclid(STEP) {
            out.extend(site(generator, radius, grid, q.face, sx, sy).filter(|t| far(t) <= reach_m));
        }
    }
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

/// Nothing grows on the kiosk.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    near(generator, radius, p, REACH).first().is_some_and(|t| {
        let grid = Grid::new(radius);
        let (x, y, _) = Warren::middle(t.gate);
        let flat = t.position(grid, (x, y, t.top)).normalize() * p.length();
        flat.distance(p) < 7.0
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v22(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    let Some(t) = near(generator, radius, grid.chunk_center(pos), REACH + 24.0).into_iter().find(|t| t.face == face) else { return };
    let (ox, oy, oz) = (chunk_a * size - t.center.0, pos.y * size - t.center.1, pos.z * size - t.floor);
    if oz > t.top + KIOSK || oz + size <= 0 {
        return;
    }
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            for z in 0..CHUNK_SIZE {
                if let Some(v) = t.part(ox + x as i64, oy + y as i64, oz + z as i64) {
                    chunk.set(x, y, z, v);
                }
            }
        }
    }
}

pub fn silhouettes(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<super::landmarks_v9::Part> {
    near(generator, radius, from, reach_m).iter().map(|t| t.silhouette(Grid::new(radius))).collect()
}

/// The closest town to `from`, looked for in ever wider rings.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Arc<Warren>> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = super::v10::frame(up);
    (0..300).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 9_000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * turn.cos() + north * turn.sin()) * r).normalize() * radius;
        near(generator, radius, p, 6000.0).into_iter().next()
    })
}

/// The town one stands in, if any.
pub fn inside(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Arc<Warren>> {
    near(generator, radius, p, REACH).into_iter().find(|t| {
        let c = Cell::at(Grid::new(radius), p);
        let (face, a) = split(c.chunk.x);
        let size = CHUNK_SIZE as i64;
        let at = (a * size + i64::from(c.xyz[0]) - t.center.0, c.chunk.y * size + i64::from(c.xyz[1]) - t.center.1, c.chunk.z * size + i64::from(c.xyz[2]) - t.floor);
        face == t.face && at.2 < 2 * PITCH && t.part(at.0, at.1, at.2).is_some()
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};
    use std::collections::HashSet;

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..400_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5741), formation::V22, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    fn town(hash: u64, top: i64) -> Warren {
        let (tiles, gate, vault) = plan(hash);
        Warren { hash, face: 0, center: (0, 0), floor: 0, top, tiles, gate, vault }
    }

    /// From the grass beside the kiosk to the vault and every chest.
    #[test]
    fn every_town_can_be_walked_through() {
        let mut sizes = Vec::new();
        for k in 0..120_u64 {
            let t = town(mix64(k), 21 + (k % 20) as i64);
            assert_eq!(plan(t.hash), plan(t.hash));
            let solid = |c: (i64, i64, i64)| t.part(c.0, c.1, c.2).map_or(c.2 <= t.top, |v| v.is_solid());
            let stands = |c: (i64, i64, i64)| !solid(c) && !solid((c.0, c.1, c.2 + 1)) && solid((c.0, c.1, c.2 - 1));
            let start = t.door();
            assert!(stands(start));
            let (mut seen, mut queue) = (HashSet::from([start]), VecDeque::from([start]));
            while let Some(c) = queue.pop_front() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    // One step up or down only: nobody has to fall to get in.
                    for dz in [1, 0, -1] {
                        let n = (c.0 + dx, c.1 + dy, c.2 + dz);
                        let clear = if dz > 0 { !solid((c.0, c.1, c.2 + 2)) } else { (dz..=1).all(|k| !solid((n.0, n.1, c.2 + k))) };
                        if clear && stands(n) && n.0.abs() <= HALF + 1 && n.1.abs() <= HALF + 1 && seen.insert(n) {
                            queue.push_back(n);
                        }
                    }
                }
            }
            assert!(seen.contains(&t.heart()), "town {k}: no way to the vault");
            let mut chests = 0;
            for x in -HALF..=HALF {
                for y in -HALF..=HALF {
                    for h in 0..2 * PITCH {
                        if t.part(x, y, h).is_some_and(|v| v.id == CHEST) {
                            chests += 1;
                            assert!([(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|d| seen.contains(&(x + d.0, y + d.1, h))), "town {k}: chest out of reach");
                        }
                    }
                }
            }
            sizes.push((t.tiles.iter().filter(|m| m.0 != Kind::Rock).count(), chests));
        }
        sizes.sort_unstable();
        println!("TOWNS tiles, chests: least {:?} middle {:?} most {:?}", sizes[0], sizes[60], sizes[119]);
        assert!(sizes[60].0 > 25 && sizes[60].1 >= 3);
    }

    #[test]
    fn towns_lie_under_v22_worlds_and_under_nothing_older() {
        let mut found = 0;
        for p in worlds().take(8) {
            let g = PlanetGenerator::new(p.seed);
            let Some(t) = closest(&g, p.radius_m, DVec3::X) else { continue };
            found += 1;
            let grid = Grid::new(p.radius_m);
            let base = t.position(grid, (0, 0, 0));
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA385 << 48);
            assert!(near(&old, p.radius_m, base, 50.0).is_empty(), "v21 keeps its land");
            let (x, y, h) = t.heart();
            assert!(inside(&g, p.radius_m, t.position(grid, (x, y, h))).is_some() && inside(&g, p.radius_m, t.position(grid, t.door())).is_none());
            let door = t.position(grid, t.door());
            assert!(claims(&g, p.radius_m, door));
            // The kiosk stands on the land, not in the air nor under it.
            let land = g.surface_radius({ let u = door.normalize(); Vec3d::new(u.x, u.y, u.z) }, p.radius_m);
            assert!((land - door.length()).abs() < 5.0, "{}", land - door.length());
            let c = Cell::at(grid, t.position(grid, (x, y, h)));
            let chunk = ChunkData::generate(c.chunk, &g, p.radius_m);
            assert_eq!(chunk.get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into()), Voxel::AIR);
        }
        println!("TOWNS on {found} of 8 worlds");
        assert!(found >= 5);
    }
}
