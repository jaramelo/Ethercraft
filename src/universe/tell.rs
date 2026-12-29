//! Hills made of cities (worldgen v19). People came back to the same good
//! ground three to five times, and each time they built over what the last ones
//! had left: a floor, rooms, and the layer that ended them. What is on top is
//! the youngest. All of it is worked out from the hash of the site; the story
//! is told in `game::tell`.
use super::{
    builders, formation, landmarks_v9, megaslots,
    planet::{Planet, PlanetGenerator},
    resonance, ruins, ruins_v9, structures_v10, terragarden,
    v10::unit,
    wonders,
};
use crate::{
    core::{
        math::{SameHypot, Vec3d},
        seed::{mix64, spatial_seed},
    },
    rendering::building_blocks::{PLAQUE, SUSPICIOUS},
    simulation::turf::LOAM,
    voxel::{
        block::{Voxel, CHEST},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
        interaction::Cell,
    },
};
use glam::DVec3;
use std::{
    collections::HashMap,
    f64::consts::TAU,
    sync::{Mutex, OnceLock},
};

const STEP: i64 = 2600;
const MARGIN: i64 = 60;
/// Spots looked at in one grid cell: people wanted level, dry ground.
const TRIES: u64 = 8;
pub const MAX_LAYERS: usize = 5;
/// From one floor to the next.
pub const STOREY: i64 = 6;
/// Floor of the youngest city, over the old ground.
pub const RISE: i64 = 4;
const ROOM: i64 = 7;
/// Foot of the hill, and where its flat top ends.
pub const REACH: f64 = 30.0;
const FLAT: f64 = 22.0;
const TOP: i64 = 12;
const CLIMATE_K: (f64, f64) = (200.0, 340.0);
const RUBBLE: u16 = 1132;
const STEEL: u16 = 1124;
const WHITE: u16 = 1036;
const GLASS: u16 = crate::rendering::building_blocks::GLASS_FIRST;
const LAMP: u16 = crate::rendering::building_blocks::LAMP_FIRST;
/// Rooms that every layer has, whatever its size.
const CORE: [(i64, i64); 12] = [(-1, -1), (0, -1), (0, 0), (-1, 0), (1, 0), (1, -1), (-2, 0), (-2, -1), (0, 1), (-1, 1), (0, -2), (-1, -2)];

/// A people that lived here, oldest first in [`ERAS`].
#[derive(Debug)]
pub struct Era {
    pub name: &'static str,
    /// How they lived.
    pub craft: &'static str,
    wall: u16,
    floor: u16,
    window: Option<u16>,
}

pub static ERAS: [Era; 6] = [
    Era { name: "Os Fundadores", craft: "cortaram a própria nave para fazer as paredes", wall: 2, floor: 3, window: None },
    Era { name: "Os Oleiros", craft: "queimavam tijolos da argila daqui", wall: 1130, floor: 1118, window: None },
    Era { name: "A Cidade de Vidro", craft: "cultivavam luz e comida atrás de janelas altas", wall: WHITE, floor: 1026, window: Some(GLASS) },
    Era { name: "A Ordem da Pedra", craft: "talhavam granito e não confiavam em máquinas", wall: 1004, floor: 1005, window: None },
    Era { name: "O Abrigo", craft: "vieram fugidos da Guerra no Céu e moravam sem janelas", wall: 1038, floor: STEEL, window: None },
    Era { name: "Os Catadores", craft: "viviam do que as cidades de baixo tinham deixado", wall: 1126, floor: 1119, window: None },
];

/// What ended a city, and the layer it left over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum End {
    Fire,
    Flood,
    Quake,
    War,
    Hunger,
    Left,
}

impl End {
    pub const fn story(self) -> &'static str {
        match self {
            Self::Fire => "um incêndio tomou a cidade em uma noite. A camada por cima é de carvão",
            Self::Flood => "a água subiu e não baixou. A lama encheu os cômodos",
            Self::Quake => "a terra tremeu e os telhados caíram. É pedregulho até o teto",
            Self::War => "a cidade foi bombardeada do céu. Há rocha derretida e aço no entulho",
            Self::Hunger => "as plantações morreram e as pessoas foram saindo. O vento trouxe a terra",
            Self::Left => "foram embora por vontade própria e fecharam as portas. Quase tudo ficou no lugar",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Fire => "incêndio",
            Self::Flood => "enchente",
            Self::Quake => "terremoto",
            Self::War => "guerra",
            Self::Hunger => "fome",
            Self::Left => "partida",
        }
    }

    /// Of the rooms, how many it filled, in a hundred.
    const fn buries(self) -> u64 {
        match self {
            Self::Quake => 65,
            Self::Flood => 55,
            Self::Fire | Self::War => 45,
            Self::Hunger => 25,
            Self::Left => 10,
        }
    }

    fn debris(self, grain: u64) -> Voxel {
        let k = grain >> 9 & 15;
        block(match self {
            Self::Fire if k < 3 => crate::voxel::block::COAL_ORE,
            Self::Fire | Self::Quake => RUBBLE,
            Self::Flood => 26,
            Self::War if k == 0 => STEEL,
            Self::War if k < 7 => 24,
            Self::War => RUBBLE,
            Self::Hunger => LOAM,
            Self::Left if k < 4 => RUBBLE,
            Self::Left => LOAM,
        })
    }
}

/// One city of the hill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub era: u8,
    pub end: End,
    /// Years ago, counted from year 0 of the world: founded, ended.
    pub years: (u16, u16),
    /// Farthest room centre, cells.
    wide: f64,
    /// Rooms of [`CORE`]: with the plaque, and with the way down.
    plaque: u8,
    down: u8,
}

impl Layer {
    pub fn era(&self) -> &'static Era {
        &ERAS[usize::from(self.era)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tell {
    pub hash: u64,
    pub face: usize,
    pub center: (i64, i64),
    /// Cell height of the old ground.
    pub floor: i64,
    /// What covers the hill.
    earth: u16,
    count: u8,
    layers: [Layer; MAX_LAYERS],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Set(Voxel),
    /// Only where the land has a hole.
    Footing(Voxel),
}

const fn block(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

fn middle((gx, gy): (i64, i64)) -> f64 {
    ((gx * ROOM) as f64 + 3.5).same_hypot((gy * ROOM) as f64 + 3.5)
}

/// Cells of the opening between two floors, inside a room.
const fn opening(lx: i64, ly: i64) -> bool {
    lx >= 2 && lx <= 5 && ly >= 1 && ly <= 2
}

/// Next pick among the rooms of [`CORE`], different from these.
fn pick(hash: u64, not: &[u8]) -> u8 {
    let n = CORE.len() as u64;
    (0..n).map(|k| ((hash % n + k) % n) as u8).find(|k| !not.contains(k)).unwrap_or(0)
}

impl Tell {
    pub fn layers(&self) -> &[Layer] {
        &self.layers[..usize::from(self.count)]
    }

    /// Height of the floor of layer `i` over the old ground.
    pub const fn floor_of(i: usize) -> i64 {
        RISE - STOREY * i as i64
    }

    /// Cells from the centre and over the old ground.
    pub fn local(&self, grid: Grid, cell: Cell) -> Option<(i64, i64, i64)> {
        let (face, a) = split(cell.chunk.x);
        let size = CHUNK_SIZE as i64;
        let at = grid.locate(self.position(grid, (0, 0, 0)));
        (face == self.face && at.face == face).then(|| {
            (
                a * size + i64::from(cell.xyz[0]) - self.center.0,
                cell.chunk.y * size + i64::from(cell.xyz[1]) - self.center.1,
                cell.chunk.z * size + i64::from(cell.xyz[2]) - self.floor,
            )
        })
    }

    pub fn position(&self, grid: Grid, (dx, dy, h): (i64, i64, i64)) -> DVec3 {
        grid.world(self.face, (self.center.0 + dx) as f64 + 0.5, (self.center.1 + dy) as f64 + 0.5, (self.floor + h) as f64 + 0.5)
    }

    pub fn cell(&self, grid: Grid, at: (i64, i64, i64)) -> Cell {
        Cell::at(grid, self.position(grid, at))
    }

    /// Where the plaque of a layer stands.
    pub fn plaque(&self, i: usize) -> (i64, i64, i64) {
        let (gx, gy) = CORE[usize::from(self.layers[i].plaque)];
        (gx * ROOM + 3, gy * ROOM + 5, Self::floor_of(i) + 1)
    }

    /// Middle of the opening to the next layer; none under the last.
    pub fn way_down(&self, i: usize) -> Option<(i64, i64, i64)> {
        (i + 1 < self.layers().len()).then(|| {
            let (gx, gy) = CORE[usize::from(self.layers[i].down)];
            (gx * ROOM + 3, gy * ROOM + 1, Self::floor_of(i))
        })
    }

    /// The layer whose rooms or floor this height belongs to.
    pub fn layer_at(&self, h: i64) -> Option<usize> {
        let i = if h > RISE { 0 } else { ((RISE - h + STOREY - 1) / STOREY) as usize };
        (i < self.layers().len()).then_some(i)
    }

    fn has(&self, i: usize, room: (i64, i64)) -> bool {
        CORE.contains(&room) || middle(room) <= self.layers[i].wide
    }

    fn filled(&self, i: usize, room: (i64, i64)) -> bool {
        let l = &self.layers[i];
        let kept = room == CORE[usize::from(l.plaque)] || room == CORE[usize::from(l.down)] || i > 0 && room == CORE[usize::from(self.layers[i - 1].down)];
        i > 0 && !kept && spatial_seed(self.hash, 0x4655_4c4c, i as i64, room.0, room.1) % 100 < l.end.buries()
    }

    /// Top of the hill at a distance from its centre.
    fn height(r: f64) -> i64 {
        if r <= FLAT { RISE } else { (RISE as f64 * (REACH - r) / (REACH - FLAT)).ceil() as i64 }
    }

    /// The part of the hill in a cell, or `None` where the land stays.
    pub fn part(&self, dx: i64, dy: i64, h: i64) -> Option<Part> {
        let r = (dx as f64 + 0.5).same_hypot(dy as f64 + 0.5);
        if r > REACH || !(-40..=TOP).contains(&h) {
            return None;
        }
        let top = Self::height(r);
        if let Some(v) = self.layer_at(h).and_then(|i| self.city(i, dx, dy, h)) {
            return Some(Part::Set(v));
        }
        match h {
            _ if h > top + 7 => None,
            _ if h > top => Some(Part::Set(Voxel::AIR)),
            _ if h > 0 => Some(Part::Set(block(self.earth))),
            _ if h > -4 => Some(Part::Footing(block(self.earth))),
            _ => None,
        }
    }

    fn city(&self, i: usize, dx: i64, dy: i64, h: i64) -> Option<Voxel> {
        let l = &self.layers[i];
        let era = l.era();
        // 0 the floor, 1 to 4 the rooms, 5 what ended them.
        let z = h - Self::floor_of(i);
        if !(0..STOREY).contains(&z) {
            return None;
        }
        let (gx, gy) = (dx.div_euclid(ROOM), dy.div_euclid(ROOM));
        let (lx, ly) = (dx.rem_euclid(ROOM), dy.rem_euclid(ROOM));
        let grain = spatial_seed(self.hash, 0x4752_4149, dx, dy, h);
        let here = self.has(i, (gx, gy));
        let sides: &[(i64, i64)] = match (lx, ly) {
            (0, 0) => &[(0, 0), (-1, 0), (0, -1), (-1, -1)],
            (0, _) => &[(0, 0), (-1, 0)],
            (_, 0) => &[(0, 0), (0, -1)],
            _ => &[(0, 0)],
        };
        let near = |d: &(i64, i64)| self.has(i, (gx + d.0, gy + d.1));
        if !sides.iter().any(near) {
            return None;
        }
        let entry = (i > 0).then(|| CORE[usize::from(self.layers[i - 1].down)]);
        let down = self.way_down(i).is_some() && (gx, gy) == CORE[usize::from(l.down)];
        if z == 0 {
            return Some(if down && opening(lx, ly) {
                block(RUBBLE)
            } else if here && lx > 0 && ly > 0 && grain % 70 == 0 {
                block(SUSPICIOUS)
            } else {
                block(era.floor)
            });
        }
        if z == STOREY - 1 {
            // The youngest stands under the sky.
            return (i > 0).then(|| match entry {
                Some(e) if e == (gx, gy) && lx == 5 && ly == 1 => block(era.wall),
                Some(e) if e == (gx, gy) && opening(lx, ly) => block(RUBBLE),
                _ => l.end.debris(grain),
            });
        }
        if lx == 0 || ly == 0 {
            let door = sides.len() == 2 && sides.iter().all(near) && matches!(lx + ly, 3 | 4) && z <= 2
                // The stairs stand against this side.
                && !(ly == 0 && entry == Some((gx, gy)));
            if door {
                let shut = i > 0 && spatial_seed(self.hash, 0x444f_4f52 ^ i as u64, gx, gy, i64::from(lx == 0)) % 100 < 30;
                return Some(if shut { block(RUBBLE) } else { Voxel::AIR });
            }
            if i == 0 {
                // Worn stumps, higher where one wall holds another.
                let tall = 1 + (spatial_seed(self.hash, 0x5354_554d, dx.div_euclid(3), dy.div_euclid(3), 0) % 4) as i64;
                return Some(if z <= tall { block(era.wall) } else { Voxel::AIR });
            }
            let window = z == 3 && sides.len() == 2 && matches!(lx + ly, 2 | 5);
            return Some(block(era.window.filter(|_| window).unwrap_or(era.wall)));
        }
        if (dx, dy, h) == self.plaque(i) {
            return Some(block(PLAQUE));
        }
        if (dx - 2, dy, h) == self.plaque(i) {
            let state_data = if i + 1 == self.layers().len() { ruins::RELIC_CHEST } else { ruins::LOOT_CHEST };
            return Some(Voxel { state_data, ..block(CHEST) });
        }
        if entry == Some((gx, gy)) {
            return Some(if ly == 1 && z <= lx.min(5) && lx < 6 { block(era.wall) } else { Voxel::AIR });
        }
        // The cells of the first ship still give light.
        if l.era == 0 && i > 0 && z == 4 && lx == 3 && ly == 3 && (gx, gy) == CORE[usize::from(l.plaque)] {
            return Some(block(LAMP));
        }
        if self.filled(i, (gx, gy)) {
            return Some(l.end.debris(grain));
        }
        let heap = z == 1 && grain % 14 == 0 && !(down && opening(lx, ly)) && (gx, gy) != CORE[usize::from(l.plaque)];
        Some(if heap { l.end.debris(grain) } else { Voxel::AIR })
    }

    /// Rooms of the youngest city that a new expedition would mend.
    fn mended(&self) -> [(i64, i64); 3] {
        let l = &self.layers[0];
        let a = pick(mix64(self.hash ^ 0x4341_4d50), &[l.plaque, l.down]);
        let b = pick(mix64(self.hash ^ 0x4341_4d51), &[l.plaque, l.down, a]);
        let c = pick(mix64(self.hash ^ 0x4341_4d52), &[l.plaque, l.down, a, b]);
        [a, b, c].map(|k| CORE[usize::from(k)])
    }

    /// The post built over the ruins, at stage 1 or 2: cells and what stands
    /// in them. A stage holds what the one before it had.
    pub fn post(&self, stage: u8) -> HashMap<(i64, i64, i64), Voxel> {
        let mut out = HashMap::new();
        let rooms = self.mended();
        for (n, (gx, gy)) in rooms.into_iter().take(if stage > 1 { 3 } else { usize::from(stage) }).enumerate() {
            for lx in 0..=ROOM {
                for ly in 0..=ROOM {
                    for z in 1..STOREY {
                        let edge = lx % ROOM == 0 || ly % ROOM == 0;
                        let corner = lx % ROOM == 0 && ly % ROOM == 0;
                        let gap = matches!(lx + ly, 3 | 4 | 10 | 11) && !corner && edge;
                        let v = match z {
                            5 => block(STEEL),
                            _ if gap && z <= 2 => Voxel::AIR,
                            3 if edge && !corner => block(GLASS),
                            _ if edge => block(WHITE),
                            4 if (lx, ly) == (3, 3) => block(LAMP),
                            1 if (lx, ly) == (5, 5) => Voxel { state_data: ruins::LOOT_CHEST, ..block(CHEST) },
                            1 if n == 0 && (lx, ly) == (2, 5) => block(PLAQUE),
                            _ => Voxel::AIR,
                        };
                        let at = (gx * ROOM + lx, gy * ROOM + ly, RISE + z);
                        // Two rooms side by side share a wall; a wall wins.
                        let old = out.get(&at).copied().unwrap_or(Voxel::AIR);
                        if old == Voxel::AIR {
                            out.insert(at, v);
                        }
                    }
                }
            }
        }
        out
    }

    /// The plaque of the post.
    pub fn post_plaque(&self) -> (i64, i64, i64) {
        let (gx, gy) = self.mended()[0];
        (gx * ROOM + 2, gy * ROOM + 5, RISE + 1)
    }
}

fn hosts(seed: u64, radius: f64) -> bool {
    if !formation::v19(seed) || radius <= 200_000.0 || formation::is_flesh_world(seed) || matches!(super::planet_class::class_of(seed).id, 5..=8 | 21 | 41 | 42) {
        return false;
    }
    let k = Planet::atmosphere_from_seed(seed).surface_temperature_k;
    (CLIMATE_K.0..=CLIMATE_K.1).contains(&k) && unit(seed, 0x5445_4c4c) < 0.7
}

/// The hill in grid cell (face, sx, sy), if any (cached).
fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Tell> {
    type Key = (u64, u64, usize, i64, i64);
    static KNOWN: OnceLock<Mutex<HashMap<Key, Option<Tell>>>> = OnceLock::new();
    let hash = spatial_seed(generator.seed(), 0x5445_4c4c, face as i64, sx, sy);
    if hash % 100 >= 60 {
        return None;
    }
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let known = KNOWN.get_or_init(Default::default);
    if let Some(hit) = known.lock().ok().and_then(|k| k.get(&key).copied()) {
        return hit;
    }
    let found = (0..TRIES).find_map(|k| resolve(generator, radius, grid, face, (sx, sy), mix64(hash ^ k << 40)));
    if let Ok(mut k) = known.lock() {
        if k.len() >= 4096 {
            k.clear();
        }
        k.insert(key, found);
    }
    found
}

fn history(generator: &PlanetGenerator, hash: u64) -> (u8, [Layer; MAX_LAYERS]) {
    let count = 3 + (mix64(hash ^ 1) % 3) as usize;
    // The founders below, scavengers on top, and some of the four between.
    let mut eras: Vec<u8> = vec![1, 2, 3, 4];
    while eras.len() > count - 2 {
        let k = mix64(hash ^ 2 ^ (eras.len() as u64) << 8) as usize % eras.len();
        eras.remove(k);
    }
    eras.insert(0, 0);
    eras.push(5);
    eras.reverse();
    let wet = generator.sea().is_some_and(|s| s.0 == 270);
    let mut ago = 200 + (mix64(hash ^ 3) % 400) as u16;
    let blank = Layer { era: 0, end: End::Left, years: (0, 0), wide: 0.0, plaque: 0, down: 0 };
    let mut layers = [blank; MAX_LAYERS];
    let mut before = u8::MAX;
    for (i, l) in layers.iter_mut().take(count).enumerate() {
        let h = mix64(hash ^ 0x100 ^ i as u64);
        l.era = eras[i];
        l.end = match h % 5 {
            _ if l.era == 4 => End::War,
            0 => End::Fire,
            1 if wet => End::Flood,
            1 | 2 => End::Quake,
            3 => End::Hunger,
            _ => End::Left,
        };
        let ended = ago;
        ago += 60 + (h >> 8) as u16 % 260;
        l.years = (ago, ended);
        ago += 20 + (h >> 24) as u16 % 240;
        l.wide = 13.0 + unit(h, 1) * 6.0;
        l.down = pick(h >> 32, &[before]);
        l.plaque = pick(h >> 40, &[before, l.down]);
        before = l.down;
    }
    (count as u8, layers)
}

fn resolve(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, (sx, sy): (i64, i64), hash: u64) -> Option<Tell> {
    let edge = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let span = (STEP - 2 * MARGIN) as u64;
    let a = sx * STEP + MARGIN + ((hash >> 8) % span) as i64;
    let b = sy * STEP + MARGIN + ((hash >> 32) % span) as i64;
    if a < MARGIN || b < MARGIN || a >= edge - MARGIN || b >= edge - MARGIN {
        return None;
    }
    let up = grid.direction(face, a as f64 + 0.5, b as f64 + 0.5);
    // Whole inside one patch of the grid, and nobody lands on top of it.
    let far = grid.world(face, a as f64, b as f64, radius);
    if grid.owner(far) != face || far.distance(DVec3::X * radius) < 160.0 {
        return None;
    }
    let core = |d: DVec3| Vec3d::new(d.x, d.y, d.z);
    let ground = generator.surface_radius(core(up), radius);
    let floor = ground.floor() as i64 - 1;
    if generator.liquid_over(core(up), radius).is_some() || generator.sea().is_some_and(|(_, level)| ground - radius < level + 5.0) {
        return None;
    }
    let level = (0..16).all(|i| {
        let turn = f64::from(i) * TAU / 8.0;
        let r = if i < 8 { REACH } else { REACH * 0.5 };
        let p = grid.world(face, a as f64 + turn.cos() * r, b as f64 + turn.sin() * r, ground);
        let d = p.normalize();
        grid.owner(p) == face && (generator.surface_radius(core(d), radius) - ground).abs() < 4.0 && generator.liquid_over(core(d), radius).is_none()
    });
    if !level {
        return None;
    }
    let base = up * ground;
    let taken = megaslots::slot_at(generator, radius, up * radius).is_some_and(|s| match s.kind {
        megaslots::Use::Tree => s.center.distance(up * radius) < 520.0,
        megaslots::Use::Nest => s.center.distance(up * radius) < 350.0,
        _ => false,
    }) || !structures_v10::nearby(generator, radius, base, 140.0).is_empty()
        || !ruins_v9::sites_within(generator, radius, base, 75.0).is_empty()
        || !landmarks_v9::sites_within(generator, radius, base, 65.0).is_empty()
        || !builders::near(generator, radius, base, REACH + builders::REACH + 10.0).is_empty()
        || !resonance::near(generator, radius, base, REACH + resonance::REACH + 10.0).is_empty()
        || !terragarden::near(generator, radius, base, REACH + terragarden::REACH + 20.0).is_empty()
        || wonders::nearest_info(generator, radius, base, 1).is_some_and(|w| w.0.distance(base) < 160.0)
        || ruins::nearest(generator, radius, base, 1).is_some_and(|p| p.distance(base) < 110.0);
    if taken {
        return None;
    }
    let (count, layers) = history(generator, hash);
    let earth = generator.column(core(up), radius).surface_block();
    Some(Tell { hash, face, center: (a, b), floor, earth, count, layers })
}

/// Every hill within `reach_m` of `from`, nearest first.
pub fn near(generator: &PlanetGenerator, radius: f64, from: DVec3, reach_m: f64) -> Vec<Tell> {
    if !hosts(generator.seed(), radius) || from == DVec3::ZERO {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let q = grid.locate(from);
    let (ca, cb) = (q.a as i64, q.b as i64);
    let reach = reach_m.ceil() as i64;
    let mut out = Vec::new();
    for sx in (ca - reach).div_euclid(STEP)..=(ca + reach).div_euclid(STEP) {
        for sy in (cb - reach).div_euclid(STEP)..=(cb + reach).div_euclid(STEP) {
            out.extend(site(generator, radius, grid, q.face, sx, sy).filter(|t| t.position(grid, (0, 0, 0)).normalize().distance(from.normalize()) * radius <= reach_m));
        }
    }
    let far = |t: &Tell| t.position(grid, (0, 0, 0)).distance_squared(from);
    out.sort_by(|a, b| far(a).total_cmp(&far(b)));
    out
}

/// The hill whose ground this is.
pub fn at(generator: &PlanetGenerator, radius: f64, p: DVec3) -> Option<Tell> {
    near(generator, radius, p, REACH).into_iter().next()
}

/// Ground where nothing grows by itself: the flat top.
pub fn claims(generator: &PlanetGenerator, radius: f64, p: DVec3) -> bool {
    !near(generator, radius, p, REACH + 3.0).is_empty()
}

/// High chunks of a hill, which the surface shell would skip as sky.
pub fn chunk_has_hill(generator: &PlanetGenerator, radius: f64, chunk_center: DVec3) -> bool {
    near(generator, radius, chunk_center, REACH + 24.0).iter().any(|t| {
        let h = chunk_center.length() - t.floor as f64;
        (-16.0..=TOP as f64 + 16.0).contains(&h)
    })
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !formation::v19(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    let Some(t) = near(generator, radius, grid.chunk_center(pos), REACH + 24.0).into_iter().find(|t| t.face == face) else { return };
    let low = t.floor + Tell::floor_of(usize::from(t.count) - 1);
    if origin[2] > t.floor + TOP || origin[2] + size <= low {
        return;
    }
    for x in 0..CHUNK_SIZE {
        for y in 0..CHUNK_SIZE {
            let (dx, dy) = (origin[0] + x as i64 - t.center.0, origin[1] + y as i64 - t.center.1);
            if dx.abs() > REACH as i64 + 1 || dy.abs() > REACH as i64 + 1 {
                continue;
            }
            for z in 0..CHUNK_SIZE {
                match t.part(dx, dy, origin[2] + z as i64 - t.floor) {
                    Some(Part::Set(v)) => chunk.set(x, y, z, v),
                    Some(Part::Footing(v)) if !chunk.get(x, y, z).is_solid() => chunk.set(x, y, z, v),
                    _ => {}
                }
            }
        }
    }
}

/// The closest hill to `from`, looked for in ever wider rings.
pub fn closest(generator: &PlanetGenerator, radius: f64, from: DVec3) -> Option<Tell> {
    if !hosts(generator.seed(), radius) {
        return None;
    }
    let up = from.normalize();
    let (east, north) = super::v10::frame(up);
    (0..300).find_map(|i| {
        let (r, turn) = (f64::from(i).sqrt() * 7000.0, f64::from(i) * 2.399_963);
        let p = (up * radius + (east * turn.cos() + north * turn.sin()) * r).normalize() * radius;
        near(generator, radius, p, 5200.0).into_iter().next()
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::universe::star_system::StarSystem;

    pub fn worlds() -> impl Iterator<Item = Planet> {
        (0..60_u64).flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5445), formation::V19, true).planets).filter(|p| p.landable() && hosts(p.seed, p.radius_m))
    }

    pub fn hills() -> Vec<(PlanetGenerator, f64, Tell)> {
        worlds()
            .take(12)
            .flat_map(|p| {
                let g = PlanetGenerator::new(p.seed);
                near(&g, p.radius_m, DVec3::X * p.radius_m, 12_000.0).into_iter().map(move |t| (PlanetGenerator::new(p.seed), p.radius_m, t)).collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn hills_stand_on_v19_worlds_and_on_nothing_older() {
        let all = hills();
        let deep = |n: usize| all.iter().filter(|t| t.2.layers().len() == n).count();
        println!("HILLS {} with 3/4/5 cities: {} {} {}; worlds {}", all.len(), deep(3), deep(4), deep(5), worlds().count());
        assert!(deep(3) > 3 && deep(4) > 3 && deep(5) > 3);
        for (g, r, t) in &all {
            let grid = Grid::new(*r);
            let p = t.position(grid, (0, 0, 0));
            assert_eq!(at(g, *r, p), Some(*t));
            assert_eq!(t.local(grid, t.cell(grid, (5, -9, -11))), Some((5, -9, -11)));
            let old = PlanetGenerator::new(g.seed() & 0x0000_ffff_ffff_ffff | 0xA382 << 48);
            assert!(near(&old, *r, p, 500.0).is_empty(), "v18 keeps its land");
        }
    }

    #[test]
    fn the_story_goes_down_in_order() {
        let mut ends = std::collections::HashSet::new();
        for (_, _, t) in hills() {
            let l = t.layers();
            assert!((3..=5).contains(&l.len()) && l[0].era == 5 && l[l.len() - 1].era == 0);
            for (i, w) in l.windows(2).enumerate() {
                assert!(w[0].era > w[1].era, "older below");
                assert!(w[0].years.0 < w[1].years.1, "one left before the next came");
                assert_ne!(w[0].down, w[1].down);
                assert_ne!(t.layers()[i].plaque, t.layers()[i].down);
            }
            assert!(l.iter().all(|l| l.years.0 > l.years.1 && (l.era == 4) == (l.end == End::War)));
            ends.extend(l.iter().map(|l| l.end));
        }
        assert!(ends.len() >= 5, "{ends:?}");
    }

    /// Whoever digs only through loose rubble gets from the top to the founders.
    #[test]
    fn a_visitor_reaches_every_plaque_through_loose_earth() {
        for (_, _, t) in hills().into_iter().take(25) {
            let get = |p: (i64, i64, i64)| match t.part(p.0, p.1, p.2) {
                Some(Part::Set(v)) => v,
                _ => block(1),
            };
            // Debris can be dug; walls and floors are left alone.
            let hard: Vec<u16> = ERAS.iter().flat_map(|e| [e.wall, e.floor]).chain([1, GLASS]).collect();
            let open = |p: (i64, i64, i64)| {
                let v = get(p);
                // Loose earth in a floor still holds a foot; steel among the
                // debris of the war is not part of a floor.
                if (RISE - p.2).rem_euclid(STOREY) == 0 && v.id == SUSPICIOUS {
                    return false;
                }
                if (RISE - p.2).rem_euclid(STOREY) != 0 && v.id == STEEL {
                    return true;
                }
                !v.is_solid() || !hard.contains(&v.id) && !matches!(v.id, PLAQUE | CHEST)
            };
            let start = (0..12).map(|k| CORE[k]).map(|(x, y)| (x * ROOM + 3, y * ROOM + 3, RISE + 1)).find(|p| open(*p)).unwrap();
            let mut seen = std::collections::HashSet::from([start]);
            let mut next = vec![start];
            while let Some((x, y, z)) = next.pop() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for dz in [1, 0, -1, -2, -3] {
                        let to = (x + dx, y + dy, z + dz);
                        let fits = open(to) && open((to.0, to.1, to.2 + 1)) && (dz < 1 || open((x, y, z + 2)));
                        // Something to stand on, once the rubble is gone.
                        let stands = !open((to.0, to.1, to.2 - 1));
                        if fits && stands && to.0.abs() < 22 && to.1.abs() < 22 && seen.insert(to) {
                            next.push(to);
                        }
                    }
                }
            }
            for i in 0..t.layers().len() {
                let (x, y, z) = t.plaque(i);
                assert_eq!(get((x, y, z)).id, PLAQUE);
                assert!(seen.contains(&(x, y - 1, z)), "layer {i} of {:x}", t.hash);
            }
        }
    }

    #[test]
    fn the_land_holds_what_the_hill_says() {
        for (g, radius, t) in hills().into_iter().step_by(7).take(4) {
            let grid = Grid::new(radius);
            let mut land: HashMap<ChunkPos, ChunkData> = HashMap::new();
            let mut get = |at| {
                let c = t.cell(grid, at);
                land.entry(c.chunk).or_insert_with(|| ChunkData::generate(c.chunk, &g, radius)).get(c.xyz[0].into(), c.xyz[1].into(), c.xyz[2].into())
            };
            for dx in (-29..=29).step_by(2) {
                for dy in (-29..=29).step_by(3) {
                    for h in Tell::floor_of(t.layers().len() - 1)..=RISE + 5 {
                        if let Some(Part::Set(v)) = t.part(dx, dy, h) {
                            assert_eq!(get((dx, dy, h)), v, "{dx} {dy} {h}");
                        }
                    }
                }
            }
            let last = t.layers().len() - 1;
            let (x, y, h) = t.plaque(last);
            assert_eq!(get((x + 2, y, h)).state_data, ruins::RELIC_CHEST);
        }
    }

    #[test]
    fn the_post_stands_clear_of_the_plaque_and_of_the_way_down() {
        for (_, _, t) in hills() {
            let (one, two) = (t.post(1), t.post(2));
            assert!(one.keys().all(|k| two.contains_key(k)) && two.len() > one.len() * 2);
            assert_eq!(two[&t.post_plaque()].id, PLAQUE);
            let (px, py, _) = t.plaque(0);
            assert!(!two.contains_key(&(px, py, RISE + 1)));
            let (dx, dy, _) = t.way_down(0).unwrap();
            assert!((0..3).all(|k| !two.contains_key(&(dx + k, dy, RISE + 1))));
        }
    }
}
