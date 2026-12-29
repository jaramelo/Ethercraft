//! Worldgen v9 ruins: modular buildings assembled from a room catalog
//! (`assets/ruins/salas.ron`), in three sizes:
//! - **Posto** (outpost): one or two rooms on the surface;
//! - **Complexo**: three to nine rooms plus a basement with a stairwell and,
//!   often, the black-box vault;
//! - **Cidadela**: a walled compound with corner towers, a gate, a basement
//!   vault and a tall keep that shows on the far horizon.
//!
//! Inspired by modular dungeon mods (rooms + corridors + decay), built from
//! the game's own blocks and lore. Walls, roofs and floors take the planet's
//! materials; decay collapses roofs and walls and lets ice, moss, rust or
//! sand creep over them. Everything is behind `formation::v9`: the v7/v8
//! ruins in `ruins.rs` stay exactly as they were.
use super::{
    planet::PlanetGenerator,
    ruins::{Kind, LOOT_CHEST, RELIC_CHEST},
};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed, unit_float},
    },
    voxel::{
        block::{Voxel, CHEST, LAMP_ID},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};
use glam::DVec3;
use serde::Deserialize;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

/// Candidate site spacing on a face, in cells (metres).
const STEP: i64 = 480;
/// Share of candidate cells that hold a v9 ruin.
const OCCUPANCY: u64 = 45;
/// Room cell size: walls on multiples of `CELL`, interior `1..CELL`.
const CELL: i64 = 11;
/// Interior height of a storey (floor at -1, roof at `STOREY`).
const STOREY: i64 = 5;
/// Basement floor and ceiling.
const BASE_FLOOR: i64 = -9;
const BASE_CEIL: i64 = -3;
/// Floor cell of the ground floor and of the basement, over the site's floor.
pub const FLOORS: [i64; 2] = [-1, BASE_FLOOR];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Place {
    Wall,
    Corner,
    Center,
    Scatter,
    Pillars,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Furniture {
    pub block: u16,
    pub place: Place,
    pub count: u8,
}

#[derive(Clone, Debug, Deserialize)]
pub struct RoomDef {
    pub id: String,
    pub name: String,
    pub themes: Vec<String>,
    pub weight: f64,
    pub furniture: Vec<Furniture>,
    pub loot: bool,
    pub relic: bool,
    pub lamps: u8,
}

pub fn rooms() -> &'static [RoomDef] {
    static ROOMS: OnceLock<Vec<RoomDef>> = OnceLock::new();
    ROOMS.get_or_init(|| ron::from_str(include_str!("../../assets/ruins/salas.ron")).expect("assets/ruins/salas.ron parses"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Outpost,
    Complex,
    Citadel,
}

impl Scale {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Outpost => "Posto",
            Self::Complex => "Complexo",
            Self::Citadel => "Cidadela",
        }
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Shelter => "Shelter",
        Kind::Laboratory => "Laboratory",
        Kind::Wreck => "Wreck",
        Kind::Bunker => "Bunker",
        Kind::RuinedCity => "RuinedCity",
        Kind::CommandVault => "CommandVault",
        Kind::RelayTower => "RelayTower",
    }
}

/// Building materials of one planet family.
#[derive(Clone, Copy, Debug)]
struct Palette {
    wall: u16,
    trim: u16,
    floor: u16,
    roof: u16,
    /// What creeps over the ruin: ice, moss, rust, sand, crust.
    growth: Option<u16>,
}

fn palette(generator: &PlanetGenerator, dir: DVec3) -> Palette {
    let seed = generator.seed();
    if super::formation::is_flesh_world(seed) {
        return Palette { wall: 804, trim: 3, floor: 804, roof: 2, growth: Some(803) };
    }
    let class = generator.biome_at(Vec3d::new(dir.x, dir.y, dir.z)).class();
    let living = super::ecology::biosphere(seed);
    match super::landmarks_v9::class_name(class) {
        "VolcanicWorld" => Palette { wall: 1, trim: 3, floor: 288, roof: 1, growth: Some(826) },
        "CryoVolatileWorld" | "OceanIceWorld" => Palette { wall: 279, trim: 2, floor: 279, roof: 2, growth: Some(824) },
        "MetallicWorld" => Palette { wall: 3, trim: 839, floor: 3, roof: 2, growth: Some(822) },
        "HyperAridWorld" | "TidalLockedWorld" => Palette { wall: 282, trim: 2, floor: 287, roof: 282, growth: Some(847) },
        "HydrocarbonWorld" => Palette { wall: 283, trim: 3, floor: 283, roof: 2, growth: Some(262) },
        "DenseAtmosphereWorld" => Palette { wall: 2, trim: 3, floor: 289, roof: 2, growth: Some(823) },
        "RadiationWorld" => Palette { wall: 3, trim: 2, floor: 298, roof: 2, growth: Some(828) },
        _ => Palette { wall: 2, trim: 3, floor: 284, roof: 2, growth: living.then_some(133) },
    }
}

/// A room placed on the grid: level 0 = ground floor, 1 = basement.
#[derive(Clone, Debug)]
struct Room {
    def: usize,
    /// Furniture by interior cell (1..CELL): (block, full height).
    items: HashMap<(i64, i64), (u16, bool)>,
    lamps: Vec<(i64, i64)>,
}

#[derive(Debug)]
struct Layout {
    cols: i64,
    rows: i64,
    ground: Vec<Option<Room>>,
    basement: Vec<Option<Room>>,
    stair: Option<(i64, i64)>,
    keep: Option<(i64, i64)>,
    keep_top: i64,
    /// Curtain wall half-size (citadels).
    curtain: Option<i64>,
    decay: f64,
}

impl Layout {
    fn origin(&self) -> (i64, i64) {
        (-(self.cols * CELL) / 2, -(self.rows * CELL) / 2)
    }
    fn at(&self, level: usize, gx: i64, gy: i64) -> Option<&Room> {
        if gx < 0 || gy < 0 || gx >= self.cols || gy >= self.rows {
            return None;
        }
        let grid = if level == 0 { &self.ground } else { &self.basement };
        grid[(gy * self.cols + gx) as usize].as_ref()
    }
}

/// A placed v9 ruin.
#[derive(Clone, Debug)]
pub struct Site {
    pub face: usize,
    pub center: (i64, i64),
    pub floor: i64,
    pub key: u64,
    pub kind: Kind,
    pub scale: Scale,
    hash: u64,
    palette: Palette,
    layout: Arc<Layout>,
    /// The building as it stood, before anything fell.
    sound: bool,
}

impl Site {
    pub fn label(&self) -> String {
        let n = self.room_names().len();
        format!("{} · {} ({n} {})", self.scale.label(), self.kind.label(), if n == 1 { "sala" } else { "salas" })
    }

    /// Names of the rooms, ground floor first, then the basement.
    pub fn room_names(&self) -> Vec<&'static str> {
        let l = &self.layout;
        l.ground.iter().chain(l.basement.iter()).flatten().map(|r| rooms()[r.def].name.as_str()).collect()
    }

    /// Walls and roofs that fell, as (cell, height over the floor, block).
    pub fn scars(&self) -> Vec<((i64, i64), i64, Voxel)> {
        let whole = Site { sound: true, ..self.clone() };
        let half = self.half_extent();
        let mut out = Vec::new();
        for h in -4..=self.top() + 1 {
            for dx in -half..=half {
                for dy in -half..=half {
                    if self.voxel(dx, dy, h) == Some(Voxel::AIR) {
                        if let Some(v) = whole.voxel(dx, dy, h).filter(|v| *v != Voxel::AIR) {
                            out.push(((dx, dy), h, v));
                        }
                    }
                }
            }
        }
        out
    }

    /// A round through every ground room and back, one door at a time, from
    /// the heart of the building. Points are (east, north) of the centre.
    pub fn round(&self) -> Vec<(f64, f64)> {
        let l = &self.layout;
        let start = l.keep.unwrap_or_else(|| {
            let last = (0..l.cols * l.rows).rev().find(|i| l.ground[*i as usize].is_some()).unwrap_or(0);
            (last % l.cols, last / l.cols)
        });
        let (ox, oy) = l.origin();
        let middle = |(x, y): (i64, i64)| ((ox + x * CELL + CELL / 2) as f64, (oy + y * CELL + CELL / 2) as f64);
        let mut seen = vec![start];
        let mut trail = vec![start];
        let mut out = vec![middle(start)];
        while let Some(&(x, y)) = trail.last() {
            let next = [(1, 0), (0, 1), (-1, 0), (0, -1)].map(|(a, b)| (x + a, y + b)).into_iter().find(|n| l.at(0, n.0, n.1).is_some() && !seen.contains(n));
            match next {
                Some(n) => {
                    seen.push(n);
                    trail.push(n);
                }
                None => {
                    trail.pop();
                }
            }
            if let Some(&at) = trail.last() {
                out.push(middle(at));
            }
        }
        out
    }

    /// Name of the room where the round starts.
    pub fn heart(&self) -> &'static str {
        let l = &self.layout;
        let (ox, oy) = l.origin();
        let (x, y) = self.round()[0];
        l.at(0, (x as i64 - ox) / CELL, (y as i64 - oy) / CELL).map_or("", |r| rooms()[r.def].name.as_str())
    }

    /// Horizontal half-size including walls and towers.
    pub fn half_extent(&self) -> i64 {
        let l = &self.layout;
        l.curtain.map_or((l.cols.max(l.rows) * CELL) / 2 + 2, |c| c + 3)
    }

    /// Highest cell over the floor that the building reaches.
    pub fn crown(&self) -> i64 {
        self.top()
    }

    pub fn has_basement(&self) -> bool {
        self.layout.basement.iter().any(Option::is_some)
    }

    /// Name of the room over cell (dx, dy) on a level of `FLOORS`.
    pub fn room_at(&self, level: usize, dx: i64, dy: i64) -> Option<&'static str> {
        let (ox, oy) = self.layout.origin();
        self.layout.at(level, (dx - ox).div_euclid(CELL), (dy - oy).div_euclid(CELL)).map(|r| rooms()[r.def].name.as_str())
    }

    /// The floor of column (dx, dy) and what stands right on it, level by
    /// level: where finds and chests are.
    pub fn buried(&self, dx: i64, dy: i64, deep: bool) -> Vec<(i64, Voxel)> {
        let floors = if deep { &FLOORS[..] } else { &FLOORS[..1] };
        floors.iter().flat_map(|f| [*f, f + 1]).filter_map(|h| Some((h, self.voxel(dx, dy, h)?))).collect()
    }

    fn top(&self) -> i64 {
        let l = &self.layout;
        l.keep_top.max(if l.curtain.is_some() { 15 } else { STOREY + 3 })
    }
}

fn pick_room(hash: u64, kind: Kind, basement: bool) -> usize {
    let name = kind_name(kind);
    let fits = |d: &RoomDef| {
        d.weight > 0.0
            && (d.themes.iter().any(|t| t == name) || (basement && matches!(d.id.as_str(), "deposito" | "arsenal" | "reator" | "comando")))
    };
    let total: f64 = rooms().iter().filter(|d| fits(d)).map(|d| d.weight).sum();
    let mut pick = unit_float(hash) * total.max(1e-9);
    for (i, d) in rooms().iter().enumerate() {
        if !fits(d) {
            continue;
        }
        if pick < d.weight {
            return i;
        }
        pick -= d.weight;
    }
    rooms().iter().position(fits).unwrap_or(0)
}

fn furnish(def: usize, hash: u64) -> Room {
    let d = &rooms()[def];
    let mut items = HashMap::new();
    let mid = CELL / 2;
    // Door gaps sit at `mid-1..=mid` on every wall: keep them clear.
    let free = |x: i64, y: i64, items: &HashMap<(i64, i64), (u16, bool)>| {
        (1..CELL).contains(&x) && (1..CELL).contains(&y) && !items.contains_key(&(x, y))
            && !((x == 1 || x == CELL - 1) && (mid - 1..=mid).contains(&y))
            && !((y == 1 || y == CELL - 1) && (mid - 1..=mid).contains(&x))
            && !((2..=4).contains(&y) && (1..=9).contains(&x)) // stairwell strip
    };
    let ring: Vec<(i64, i64)> = (1..CELL)
        .flat_map(|t| [(t, 1), (t, CELL - 1), (1, t), (CELL - 1, t)])
        .collect();
    let mut n = 0_u64;
    let mut roll = || {
        n += 1;
        mix64(hash ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    };
    for f in &d.furniture {
        let block = f.block;
        let mut placed = 0;
        let mut tries = 0;
        while placed < f.count && tries < 64 {
            tries += 1;
            let (x, y, full) = match f.place {
                Place::Wall => {
                    let p = ring[(roll() % ring.len() as u64) as usize];
                    (p.0, p.1, false)
                }
                Place::Corner => {
                    let c = [(1, 1), (CELL - 1, 1), (1, CELL - 1), (CELL - 1, CELL - 1)];
                    let p = c[(roll() % 4) as usize];
                    (p.0, p.1, false)
                }
                Place::Center => (mid - i64::from(f.count) / 2 + i64::from(placed), mid + 1, false),
                Place::Scatter => (1 + (roll() % (CELL as u64 - 1)) as i64, 1 + (roll() % (CELL as u64 - 1)) as i64, false),
                Place::Pillars => {
                    let c = [(3, 3), (CELL - 3, 3), (3, CELL - 3), (CELL - 3, CELL - 3)];
                    let p = c[placed as usize % 4];
                    (p.0, p.1, true)
                }
            };
            if free(x, y, &items) {
                items.insert((x, y), (block, full));
                placed += 1;
            }
        }
    }
    if d.relic {
        items.insert((mid, mid + 1), (CHEST, false));
    }
    let lamps = [(mid, mid), (2, 2), (CELL - 2, CELL - 2)].into_iter().take(d.lamps as usize).collect();
    Room { def, items, lamps }
}

fn build_layout(hash: u64, kind: Kind, scale: Scale) -> Layout {
    let u = |k: u64| unit_float(mix64(hash ^ k));
    let (cols, rows) = match scale {
        Scale::Outpost => (1 + (u(1) < 0.5) as i64, 1),
        Scale::Complex => (2 + (u(1) < 0.5) as i64, 2 + (u(2) < 0.5) as i64),
        Scale::Citadel => (3 + (u(1) < 0.4) as i64, 3),
    };
    let n = (cols * rows) as usize;
    // Variety: re-roll a room type already used twice in this ruin.
    let mut used: HashMap<usize, u8> = HashMap::new();
    let mut varied = |salt: u64, basement: bool| -> usize {
        let mut def = pick_room(mix64(hash ^ salt), kind, basement);
        for retry in 1..8_u64 {
            if used.get(&def).copied().unwrap_or(0) < 2 {
                break;
            }
            def = pick_room(mix64(hash ^ salt ^ retry.wrapping_mul(0xA5A5)), kind, basement);
        }
        *used.entry(def).or_insert(0) += 1;
        def
    };
    let mut ground: Vec<Option<Room>> = (0..n).map(|i| Some(furnish(varied(i as u64 ^ 0x47, false), mix64(hash ^ i as u64)))).collect();
    // Ruined corners (never the entrance cell 0,0); a 2x2 loses at most one,
    // so the plan always stays connected.
    let corners = [(cols - 1, 0), (0, rows - 1), (cols - 1, rows - 1)];
    let max_lost = if cols * rows >= 6 { 2 } else if cols * rows >= 4 { 1 } else { 0 };
    let mut lost = 0;
    for (i, (gx, gy)) in corners.iter().enumerate() {
        if lost < max_lost && scale != Scale::Citadel && u(10 + i as u64) < 0.35 && (*gx, *gy) != (0, 0) {
            ground[(gy * cols + gx) as usize] = None;
            lost += 1;
        }
    }
    let mut basement: Vec<Option<Room>> = (0..n).map(|_| None).collect();
    let mut stair = None;
    if scale != Scale::Outpost {
        stair = Some((0, 0));
        let vault = scale == Scale::Citadel || u(20) < 0.5;
        let vault_def = rooms().iter().position(|d| d.relic).unwrap_or(0);
        for (k, (gx, gy)) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            if gx >= cols || gy >= rows || ground[(gy * cols + gx) as usize].is_none() {
                continue;
            }
            let def = if vault && k == 3 { vault_def } else { varied(0x4241 ^ k as u64, true) };
            basement[(gy * cols + gx) as usize] = Some(furnish(def, mix64(hash ^ 0x4253 ^ k as u64)));
        }
    }
    let keep = (scale == Scale::Citadel).then_some((cols / 2, rows / 2));
    let keep_top = if keep.is_some() { 30 + (u(30) * 10.0) as i64 } else { 0 };
    let curtain = (scale == Scale::Citadel).then(|| (cols.max(rows) * CELL) / 2 + 7);
    let decay = match scale {
        Scale::Outpost => 0.30,
        Scale::Complex => 0.18,
        Scale::Citadel => 0.10,
    };
    Layout { cols, rows, ground, basement, stair, keep, keep_top, curtain, decay }
}

impl Site {
    fn noise(&self, dx: i64, dy: i64, h: i64, salt: u64) -> f64 {
        unit_float(spatial_seed(self.hash, salt, dx, dy, h))
    }

    fn block(&self, id: u16) -> Option<Voxel> {
        Some(Voxel { id, orientation: 0, state_data: 0 })
    }

    /// Wall or roof block after decay: collapsed (air) or overgrown.
    fn weathered(&self, id: u16, dx: i64, dy: i64, h: i64, top: i64) -> Option<Voxel> {
        let l = &self.layout;
        let n = self.noise(dx, dy, h, 0x4445);
        let height = (h.max(0) as f64 / top.max(1) as f64).clamp(0.0, 1.0);
        if !self.sound && n < l.decay * (0.35 + 0.65 * height) {
            return Some(Voxel::AIR);
        }
        if let Some(g) = self.palette.growth {
            if h <= 2 && self.noise(dx / 2, dy / 2, h / 2, 0x4752) > 0.72 {
                return self.block(g);
            }
        }
        self.block(id)
    }

    /// The voxel this ruin puts at local (dx, dy, h), or `None` to keep the
    /// terrain. `h` counts cells above the floor at the site centre.
    pub fn voxel(&self, dx: i64, dy: i64, h: i64) -> Option<Voxel> {
        let l = &*self.layout;
        let p = self.palette;
        if dx.abs() > self.half_extent() || dy.abs() > self.half_extent() || h < BASE_FLOOR - 4 || h > self.top() + 1 {
            return None;
        }
        // Citadel curtain wall, corner towers and gate.
        if let Some(r) = l.curtain {
            let ring = dx.abs().max(dy.abs());
            let tower = dx.abs() >= r - 3 && dy.abs() >= r - 3 && ring <= r + 1;
            if tower && (-3..=14).contains(&h) {
                if h == 14 && (dx + dy).rem_euclid(2) == 0 {
                    return Some(Voxel::AIR);
                }
                let inner = dx.abs() >= r - 2 && dy.abs() >= r - 2 && ring <= r;
                if inner && (0..14).contains(&h) {
                    return Some(Voxel::AIR);
                }
                return self.weathered(p.trim, dx, dy, h, 14);
            }
            if (r - 1..=r).contains(&ring) && (-3..=8).contains(&h) {
                if dy < 0 && dx.abs() <= 2 && (0..5).contains(&h) {
                    return Some(Voxel::AIR); // gate
                }
                if h == 8 && (dx + dy).rem_euclid(2) == 0 {
                    return Some(Voxel::AIR); // crenels
                }
                return self.weathered(p.wall, dx, dy, h, 8);
            }
        }
        let (ox, oy) = l.origin();
        let (x, y) = (dx - ox, dy - oy);
        if x < 0 || y < 0 || x > l.cols * CELL || y > l.rows * CELL {
            return None;
        }
        let span = |v: i64, n: i64| -> (i64, i64, bool) {
            let on = v % CELL == 0;
            let hi = (v / CELL).min(n - 1);
            let lo = if on { v / CELL - 1 } else { hi };
            (lo, hi, on)
        };
        let (gx0, gx1, on_x) = span(x, l.cols);
        let (gy0, gy1, on_y) = span(y, l.rows);
        let (lx, ly) = (x - gx1 * CELL, y - gy1 * CELL);
        // Keep tower above the central cell.
        if let Some((kx, ky)) = l.keep {
            if h > STOREY && (kx * CELL..=(kx + 1) * CELL).contains(&x) && (ky * CELL..=(ky + 1) * CELL).contains(&y) {
                if h > l.keep_top {
                    return None;
                }
                let shell = x == kx * CELL || x == (kx + 1) * CELL || y == ky * CELL || y == (ky + 1) * CELL;
                if h == l.keep_top {
                    return if shell && (x + y).rem_euclid(2) == 0 { Some(Voxel::AIR) } else if (lx, ly) == (CELL / 2, CELL / 2) { self.block(LAMP_ID) } else { self.block(p.roof) };
                }
                if shell {
                    let window = h % 6 == 3 && ((x % CELL) == CELL / 2 || (y % CELL) == CELL / 2);
                    return if window { self.block(134) } else { self.weathered(p.trim, dx, dy, h, l.keep_top) };
                }
                return if h % 6 == 0 { self.block(p.floor) } else { Some(Voxel::AIR) };
            }
        }
        // Stairwell: a strip of the stair cell steps from -1 down to the
        // basement floor, cutting through the slab between the two levels.
        if let Some((sx, sy)) = l.stair {
            if !on_x && !on_y && (gx1, gy1) == (sx, sy) && (2..=4).contains(&ly) && (1..=9).contains(&lx) && (BASE_FLOOR..STOREY).contains(&h) {
                let step = -lx;
                if h == step || (h < step && h >= BASE_FLOOR) {
                    return self.block(p.floor);
                }
                if h <= step + 3 {
                    return Some(Voxel::AIR);
                }
            }
        }
        for level in [0_usize, 1] {
            let (floor, ceil) = if level == 0 { (-1, STOREY) } else { (BASE_FLOOR, BASE_CEIL) };
            if !(floor..=ceil).contains(&h) {
                continue;
            }
            let occ = |gx: i64, gy: i64| l.at(level, gx, gy).is_some();
            let any = occ(gx0, gy0) || occ(gx1, gy0) || occ(gx0, gy1) || occ(gx1, gy1);
            if !any {
                continue;
            }
            let wall = on_x || on_y;
            let top = ceil - floor;
            if wall {
                if h == floor || h == ceil {
                    return if level == 0 && h == ceil { self.weathered(p.roof, dx, dy, h, top) } else { self.block(p.floor) };
                }
                // Doors between two occupied rooms and the main entrance.
                let mid = CELL / 2;
                let inner = h <= floor + 3;
                let door_x = on_x && !on_y && occ(gx0, gy1) && occ(gx1, gy1) && (mid - 1..=mid).contains(&ly);
                let door_y = on_y && !on_x && occ(gx1, gy0) && occ(gx1, gy1) && (mid - 1..=mid).contains(&lx);
                let entrance = level == 0 && y == 0 && gx1 == 0 && (mid - 1..=mid).contains(&lx);
                if inner && (door_x || door_y || entrance) {
                    return Some(Voxel::AIR);
                }
                let exterior = if on_x && !on_y {
                    occ(gx0, gy1) != occ(gx1, gy1)
                } else if on_y && !on_x {
                    occ(gx1, gy0) != occ(gx1, gy1)
                } else {
                    true
                };
                if level == 0 && exterior && h == floor + 3 && (x + y) % 3 == 1 {
                    return if self.noise(dx, dy, h, 0x574e) < 0.4 { Some(Voxel::AIR) } else { self.block(134) };
                }
                let id = if on_x && on_y { p.trim } else { p.wall };
                return if level == 0 { self.weathered(id, dx, dy, h, top) } else { self.block(id) };
            }
            let Some(room) = l.at(level, gx1, gy1) else { continue };
            if h == floor {
                // Now and then the floor hides a find under loose earth.
                if self.noise(dx, dy, h, 0x5355) < 0.035 {
                    return Some(Voxel { id: crate::rendering::building_blocks::SUSPICIOUS, orientation: 0, state_data: 0 });
                }
                return self.block(p.floor);
            }
            if h == ceil {
                if level == 0 && !self.sound && self.noise(dx / 3, dy / 3, 0, 0x524f) < l.decay * 1.6 {
                    return Some(Voxel::AIR); // collapsed roof patch
                }
                return if level == 0 { self.weathered(p.roof, dx, dy, h, top) } else { self.block(p.floor) };
            }
            let rel = h - floor;
            if let Some((id, full)) = room.items.get(&(lx, ly)) {
                if rel == 1 || *full {
                    if *id == CHEST {
                        let relic = rooms()[room.def].relic;
                        let state = if relic { RELIC_CHEST } else if rooms()[room.def].loot { LOOT_CHEST } else { 0 };
                        return Some(Voxel { id: CHEST, orientation: 0, state_data: state });
                    }
                    return self.block(*id);
                }
            }
            if rel == top - 1 && room.lamps.contains(&(lx, ly)) {
                return self.block(LAMP_ID);
            }
            return Some(Voxel::AIR);
        }
        // Foundation under the ground floor, and a clear band over the roof.
        let (gx, gy) = (gx1, gy1);
        if l.at(0, gx, gy).is_some() || (on_x || on_y) && (l.at(0, gx0, gy0).is_some() || l.at(0, gx0, gy1).is_some() || l.at(0, gx1, gy0).is_some()) {
            if (-4..-1).contains(&h) && l.at(1, gx, gy).is_none() {
                return self.block(p.floor);
            }
            if (STOREY + 1..=STOREY + 3).contains(&h) {
                return Some(Voxel::AIR);
            }
        }
        None
    }
}

/// The v9 ruin in grid cell (face, sx, sy), if any (cached).
fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Site> {
    type Key = (u64, u64, usize, i64, i64);
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<Site>>>> = OnceLock::new();
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return hit;
    }
    let found = resolve(generator, radius, grid, face, sx, sy);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 2048 {
            c.clear();
        }
        c.insert(key, found.clone());
    }
    found
}

fn resolve(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Site> {
    let seed = generator.seed();
    let hash = spatial_seed(seed, 0x5255_3956, face as i64, sx, sy);
    if hash % 100 >= OCCUPANCY || !super::formation::structure_keep(seed, hash) {
        return None;
    }
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let margin = 80;
    let span = (STEP - 2 * margin) as u64;
    let a = sx * STEP + margin + ((hash >> 8) % span) as i64;
    let b = sy * STEP + margin + ((hash >> 32) % span) as i64;
    if a < margin || b < margin || a >= cells - margin || b >= cells - margin {
        return None;
    }
    let u = unit_float(mix64(hash ^ 0x5343));
    let scale = if u < 0.12 {
        Scale::Citadel
    } else if u < 0.55 {
        Scale::Complex
    } else {
        Scale::Outpost
    };
    let kind = super::ruins::kind_for(seed, mix64(hash ^ 0x4b49));
    let layout = build_layout(hash, kind, scale);
    let half = layout.curtain.map_or((layout.cols.max(layout.rows) * CELL) / 2 + 2, |c| c + 3);
    // Keep clear of the old ruins and of the wonders.
    if super::ruins::overlaps_ruin(seed, face, a, b, half + 14) {
        return None;
    }
    let dir = grid.direction(face, a as f64 + 0.5, b as f64 + 0.5);
    let core = Vec3d::new(dir.x, dir.y, dir.z);
    if generator.liquid_over(core, radius).is_some() {
        return None;
    }
    let floor = generator.surface_radius(core, radius).floor() as i64;
    let at = dir * floor as f64;
    if super::landmarks_v9::sites_within(generator, radius, at, half as f64 + 140.0)
        .iter()
        .any(|w| w.center.distance(at) < w.radius() + half as f64 + 20.0)
    {
        return None;
    }
    Some(Site {
        face,
        center: (a, b),
        floor,
        key: spatial_seed(seed, 0x4b39, face as i64, a, b),
        kind,
        scale,
        hash,
        palette: palette(generator, dir),
        layout: Arc::new(layout),
        sound: false,
    })
}

fn sites_around(generator: &PlanetGenerator, radius: f64, face: usize, a: i64, b: i64, reach: i64) -> Vec<Site> {
    if !super::formation::v9(generator.seed()) || radius <= 400.0 {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let (sa, sb) = (a.div_euclid(STEP), b.div_euclid(STEP));
    let mut out = Vec::new();
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            if let Some(s) = site(generator, radius, grid, face, sx, sy) {
                out.push(s);
            }
        }
    }
    out
}

/// World position of a site's centre at floor level.
pub fn position(site: &Site, radius: f64) -> DVec3 {
    Grid::new(radius).world(site.face, site.center.0 as f64 + 0.5, site.center.1 as f64 + 0.5, site.floor as f64)
}

/// v9 ruins within `reach_m` of a point (scanner, garrisons, far LOD).
pub fn sites_within(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Site> {
    let g = Grid::new(radius).locate(near);
    let cells = (reach_m / STEP as f64).ceil() as i64 + 1;
    sites_around(generator, radius, g.face, g.a as i64, g.b as i64, cells)
        .into_iter()
        // Patches overlap at their edges: only the owner builds the site.
        .filter(|s| {
            let at = position(s, radius);
            at.distance(near) <= reach_m + s.half_extent() as f64 && Grid::new(radius).owner(at) == s.face
        })
        .collect()
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !super::formation::v9(generator.seed()) || radius <= 400.0 {
        return;
    }
    let size = CHUNK_SIZE as i64;
    let (face, chunk_a) = split(pos.x);
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    for site in sites_around(generator, radius, face, origin[0] + size / 2, origin[1] + size / 2, 1) {
        let half = site.half_extent();
        let (c, floor) = (site.center, site.floor);
        if (c.0 - origin[0] - size / 2).abs() > size / 2 + half || (c.1 - origin[1] - size / 2).abs() > size / 2 + half {
            continue;
        }
        if floor + site.top() + 1 < origin[2] || floor + BASE_FLOOR - 4 >= origin[2] + size {
            continue;
        }
        for x in 0..size {
            for y in 0..size {
                let (dx, dy) = (origin[0] + x - c.0, origin[1] + y - c.1);
                if dx.abs() > half || dy.abs() > half {
                    continue;
                }
                for z in 0..size {
                    if let Some(v) = site.voxel(dx, dy, origin[2] + z - floor) {
                        chunk.set(x as usize, y as usize, z as usize, v);
                    }
                }
            }
        }
    }
}

/// Far-horizon silhouette of citadels: keep, corner towers and walls.
pub fn silhouettes(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<super::landmarks_v9::Part> {
    use super::landmarks_v9::Part;
    let grid = Grid::new(radius);
    let mut out = Vec::new();
    for site in sites_within(generator, radius, near, reach_m) {
        let Some(r) = site.layout.curtain else { continue };
        let (c, floor, face) = (site.center, site.floor, site.face);
        let at = |dx: f64, dy: f64, h: f64| grid.world(face, c.0 as f64 + dx + 0.5, c.1 as f64 + dy + 0.5, floor as f64 + h);
        let up = at(0.0, 0.0, 0.0).normalize();
        let column = |base: DVec3, length: f64, rad: f64, block: u16| Part { base, axis: up, length, base_r: rad, top_r: rad, block };
        let (ox, oy) = site.layout.origin();
        if let Some((kx, ky)) = site.layout.keep {
            let kc = (ox + kx * CELL + CELL / 2, oy + ky * CELL + CELL / 2);
            out.push(column(at(kc.0 as f64, kc.1 as f64, -2.0), site.layout.keep_top as f64 + 2.0, CELL as f64 * 0.55, site.palette.trim));
        }
        let rf = r as f64 - 1.0;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            out.push(column(at(sx * rf, sy * rf, -2.0), 16.0, 3.0, site.palette.trim));
            // Two wall stubs per side, between the towers.
            out.push(column(at(sx * rf * 0.33, sy * rf, -2.0), 10.0, 2.5, site.palette.wall));
            out.push(column(at(sx * rf, sy * rf * 0.33, -2.0), 10.0, 2.5, site.palette.wall));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_site(scale: Scale, kind: Kind, hash: u64) -> Site {
        Site {
            face: 0,
            center: (0, 0),
            floor: 0,
            key: 1,
            kind,
            scale,
            hash,
            palette: Palette { wall: 2, trim: 3, floor: 284, roof: 2, growth: Some(133) },
            layout: Arc::new(build_layout(hash, kind, scale)),
            sound: false,
        }
    }

    #[test]
    fn room_catalog_parses_and_every_theme_has_rooms() {
        assert!(rooms().len() >= 10);
        assert!(rooms().iter().any(|d| d.relic), "a vault room exists");
        for d in rooms() {
            for f in &d.furniture {
                assert!(crate::items::definition(f.block).is_some(), "{}: block {}", d.id, f.block);
            }
        }
        for kind in [Kind::Shelter, Kind::Laboratory, Kind::Wreck, Kind::Bunker, Kind::RuinedCity, Kind::CommandVault, Kind::RelayTower] {
            let name = kind_name(kind);
            assert!(rooms().iter().any(|d| d.themes.iter().any(|t| t == name)), "{name} has rooms");
        }
    }

    #[test]
    fn larger_ruins_hide_suspicious_earth_in_their_floors() {
        for (scale, hash) in [(Scale::Complex, 22_u64), (Scale::Citadel, 33)] {
            let s = test_site(scale, Kind::RuinedCity, hash);
            let half = s.half_extent();
            let mut found = 0;
            for dx in -half..=half {
                for dy in -half..=half {
                    for h in BASE_FLOOR - 4..=s.top() + 1 {
                        if s.voxel(dx, dy, h).is_some_and(|v| v.id == crate::rendering::building_blocks::SUSPICIOUS) {
                            found += 1;
                        }
                    }
                }
            }
            assert!(found >= 2, "{scale:?}: {found} suspicious blocks");
        }
    }

    #[test]
    fn every_scale_builds_walls_rooms_and_chests() {
        for (scale, hash) in [(Scale::Outpost, 11_u64), (Scale::Complex, 22), (Scale::Citadel, 33)] {
            for kind in [Kind::Bunker, Kind::Laboratory, Kind::RuinedCity] {
                let s = test_site(scale, kind, hash);
                let half = s.half_extent();
                let (mut solid, mut air, mut chests, mut relics) = (0, 0, 0, 0);
                for dx in -half..=half {
                    for dy in -half..=half {
                        for h in BASE_FLOOR - 4..=s.top() + 1 {
                            match s.voxel(dx, dy, h) {
                                Some(v) if v.id == CHEST && v.state_data == RELIC_CHEST => relics += 1,
                                Some(v) if v.id == CHEST && v.state_data == LOOT_CHEST => chests += 1,
                                Some(v) if v == Voxel::AIR => air += 1,
                                Some(_) => solid += 1,
                                None => {}
                            }
                        }
                    }
                }
                assert!(solid > 60 && air > 100, "{scale:?} {kind:?}: solid {solid} air {air}");
                assert!(chests + relics >= 1 || scale == Scale::Outpost, "{scale:?} {kind:?} has loot");
                assert!(!s.room_names().is_empty() && s.label().contains("sala"));
                if scale == Scale::Citadel {
                    assert!(relics >= 1, "citadels always hold the black-box vault");
                    assert!(s.voxel(0, -half + 3, 1) == Some(Voxel::AIR), "the gate is open");
                }
            }
        }
    }

    #[test]
    fn the_entrance_and_the_stairwell_are_open() {
        let s = test_site(Scale::Complex, Kind::Bunker, 7);
        let (ox, oy) = s.layout.origin();
        // Main door on the -y wall of cell (0, 0).
        assert_eq!(s.voxel(ox + CELL / 2, oy, 0), Some(Voxel::AIR));
        // Stair steps descend to the basement floor.
        for lx in 1..=9 {
            let step = -lx;
            assert_eq!(s.voxel(ox + lx, oy + 3, step + 1), Some(Voxel::AIR), "air above step {lx}");
        }
    }

    #[test]
    fn v8_worlds_get_no_v9_ruins() {
        let generator = PlanetGenerator::new(0xA378_0000_0000_5eed);
        assert!(sites_within(&generator, 2_000_000.0, DVec3::new(0.0, 0.0, 2_000_000.0), 3000.0).is_empty());
    }

    /// Contact sheet: each size from above, from the side, and cut through
    /// the middle (rooms, basement, stairs). AETHER_RUIN_SHEET=path.png.
    #[test]
    #[ignore = "dev tool: writes a PNG contact sheet of v9 ruins"]
    fn write_ruin_contact_sheet() {
        let out = std::env::var("AETHER_RUIN_SHEET").unwrap_or_else(|_| "ruins_sheet.png".into());
        const PX: usize = 4;
        let sites = [
            test_site(Scale::Outpost, Kind::Shelter, 5),
            test_site(Scale::Complex, Kind::Laboratory, 22),
            test_site(Scale::Citadel, Kind::CommandVault, 33),
        ];
        let span = 40_i64;
        let cell = (span * 2 + 1) as usize * PX;
        let (w, h) = (cell * 3, cell * sites.len());
        let mut img = vec![[18_u8, 24, 32]; w * h];
        let mut put = |row: usize, col: usize, u: i64, v: i64, c: [f32; 3], shade: f32| {
            for py in 0..PX {
                for px in 0..PX {
                    let x = col * cell + (u + span) as usize * PX + px;
                    let y = row * cell + (v + span) as usize * PX + py;
                    if x < w && y < h {
                        img[y * w + x] = [(c[0] * 255.0 * shade) as u8, (c[1] * 255.0 * shade) as u8, (c[2] * 255.0 * shade) as u8];
                    }
                }
            }
        };
        for (row, s) in sites.iter().enumerate() {
            for u in -span..=span {
                for v in -span..=span {
                    // Top view: first solid from above.
                    for hh in (BASE_FLOOR - 4..=s.top() + 1).rev() {
                        if let Some(vx) = s.voxel(u, v, hh) {
                            if vx.id != 0 {
                                let t = (hh - BASE_FLOOR) as f32 / (s.top() - BASE_FLOOR) as f32;
                                put(row, 0, u, v, crate::rendering::scene::voxel_color(vx.id), 0.45 + 0.55 * t.clamp(0.0, 1.0));
                                break;
                            }
                        }
                    }
                    // Side view (v = height, up is up): first solid along +y.
                    let hh = span / 2 - v;
                    for d in -span..=span {
                        if let Some(vx) = s.voxel(u, d, hh) {
                            if vx.id != 0 {
                                put(row, 1, u, v, crate::rendering::scene::voxel_color(vx.id), 1.0 - 0.5 * ((d + span) as f32 / (2 * span) as f32));
                                break;
                            }
                        }
                    }
                    // Cut at the stair strip (y = origin + 3): what is there.
                    let (_, oy) = s.layout.origin();
                    match s.voxel(u, oy + 3, hh) {
                        Some(vx) if vx.id != 0 => put(row, 2, u, v, crate::rendering::scene::voxel_color(vx.id), 0.9),
                        Some(_) => put(row, 2, u, v, [0.30, 0.32, 0.36], 1.0),
                        None => {}
                    }
                }
            }
            eprintln!("row {row}: {} — {:?}", s.label(), s.room_names());
        }
        let file = std::fs::File::create(&out).expect("sheet file");
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header().expect("png header");
        let flat: Vec<u8> = img.iter().flat_map(|p| p.iter().copied()).collect();
        writer.write_image_data(&flat).expect("png data");
    }

    #[test]
    #[ignore = "timing probe: cold cost of v9 ruin and wonder lookups"]
    fn probe_lookup_cost() {
        for k in 0..3_u64 {
            let generator = PlanetGenerator::new(0xA379_0000_0000_0000 | (0x1234 + k * 977));
            let radius = 6_000_000.0;
            let at = DVec3::new(0.3, 0.2 + k as f64 * 0.1, 1.0).normalize() * radius;
            let t = std::time::Instant::now();
            let n = sites_within(&generator, radius, at, 400.0).len();
            let a = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let _ = super::super::ruins::nearest_info(&generator, radius, at, 1);
            let b = t.elapsed().as_secs_f64();
            let t = std::time::Instant::now();
            let w = super::super::landmarks_v9::sites_within(&generator, radius, at, 2560.0).len();
            let c = t.elapsed().as_secs_f64();
            eprintln!("world {k}: ruins_v9 within 400 m: {n} in {a:.2} s; nearest_info {b:.2} s; wonders within 2.5 km: {w} in {c:.2} s");
        }
    }
}
