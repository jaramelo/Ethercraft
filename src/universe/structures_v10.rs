//! Worldgen v10 · structures. Ruins and ancient cities are assembled from
//! jigsaw pieces (halls, corridors, houses, towers, stairs down to vaults) on
//! foundations, so no piece floats; giant crashed ships, ruins inside caves,
//! clade monuments and one unique great structure per system. Few, valuable
//! sites, found with the compass (`nearest`) and seen on the far horizon.
use super::v10::{frame, on, own_cell, unit, Feature};
use crate::core::{math::Vec3d, seed::mix64};
use crate::voxel::{
    block::{Voxel, CHEST, LAMP_ID, STAIRS},
    chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
    cubesphere::Grid,
};
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PieceKind {
    Plaza,
    Hall,
    Corridor,
    House,
    Tower,
    Stair,
    Vault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    pub x0: i32,
    pub z0: i32,
    pub w: i32,
    pub d: i32,
    pub y0: i32,
    pub h: i32,
    pub hash: u64,
}

impl Piece {
    fn overlaps(&self, o: &Piece) -> bool {
        self.x0 < o.x0 + o.w && o.x0 < self.x0 + self.w && self.z0 < o.z0 + o.d && o.z0 < self.z0 + self.d
            && self.y0 < o.y0 + o.h + 1 && o.y0 < self.y0 + self.h + 1
    }
    fn contains(&self, x: i32, y: i32, z: i32) -> bool {
        x >= self.x0 && x < self.x0 + self.w && z >= self.z0 && z < self.z0 + self.d && y >= self.y0 && y <= self.y0 + self.h
    }
    fn reach(&self) -> f64 {
        let far = |a: i32, b: i32| a.abs().max(b.abs()) as f64;
        (far(self.x0, self.x0 + self.w).powi(2) + far(self.z0, self.z0 + self.d).powi(2)).sqrt()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Ruin,
    City,
    Unique,
}

/// Deterministic jigsaw assembly. Every surface piece stands on y = 0 (the
/// foundation fills the ground below); vaults hang only under a stair.
pub fn assemble(hash: u64, scale: Scale) -> Vec<Piece> {
    let (target, max_r) = match scale {
        Scale::Ruin => (6 + (hash % 9) as usize, 60.0),
        Scale::City => (40 + (hash % 30) as usize, 250.0),
        Scale::Unique => (28, 160.0),
    };
    let mut out = vec![Piece { kind: PieceKind::Plaza, x0: -7, z0: -7, w: 14, d: 14, y0: 0, h: 1, hash }];
    if scale == Scale::Unique {
        out.push(Piece { kind: PieceKind::Tower, x0: -3, z0: -3, w: 6, d: 6, y0: 0, h: 72, hash: mix64(hash ^ 0x5455) });
        out[0] = Piece { x0: -12, z0: -12, w: 24, d: 24, ..out[0] };
    }
    let mut open: std::collections::VecDeque<(usize, u8)> = (0..4).map(|s| (0usize, s)).collect();
    let mut tries = 0;
    while out.len() < target && tries < target * 12 {
        tries += 1;
        let Some((from, side)) = open.pop_front() else { break };
        let h = mix64(hash ^ (tries as u64) << 8 ^ from as u64);
        let roll = h % 100;
        let kind = match scale {
            Scale::Ruin => match roll { 0..=39 => PieceKind::Hall, 40..=64 => PieceKind::Corridor, 65..=84 => PieceKind::House, 85..=91 => PieceKind::Tower, _ => PieceKind::Stair },
            _ => match roll { 0..=27 => PieceKind::Hall, 28..=50 => PieceKind::Corridor, 51..=75 => PieceKind::House, 76..=89 => PieceKind::Tower, _ => PieceKind::Stair },
        };
        let (w, d, ht) = match kind {
            PieceKind::Hall => (9 + (h >> 8) as i32 % 6, 9 + (h >> 12) as i32 % 6, 6 + (h >> 16) as i32 % 3),
            PieceKind::Corridor if side % 2 == 0 => (4, 10 + (h >> 8) as i32 % 8, 4),
            PieceKind::Corridor => (10 + (h >> 8) as i32 % 8, 4, 4),
            PieceKind::House => (6 + (h >> 8) as i32 % 3, 6 + (h >> 12) as i32 % 3, 5),
            PieceKind::Tower => (6, 6, 14 + (h >> 8) as i32 % 18),
            _ => (5, 5, 4),
        };
        let p = out[from];
        let (x0, z0) = match side {
            0 => (p.x0 + p.w / 2 - w / 2, p.z0 + p.d),
            1 => (p.x0 + p.w, p.z0 + p.d / 2 - d / 2),
            2 => (p.x0 + p.w / 2 - w / 2, p.z0 - d),
            _ => (p.x0 - w, p.z0 + p.d / 2 - d / 2),
        };
        let piece = Piece { kind, x0, z0, w, d, y0: 0, h: ht, hash: h };
        if piece.reach() > max_r || out.iter().any(|o| o.overlaps(&piece)) {
            continue;
        }
        let index = out.len();
        out.push(piece);
        if kind == PieceKind::Stair {
            let vault = Piece { kind: PieceKind::Vault, x0: x0 - 4, z0: z0 - 4, w: 13, d: 13, y0: -10, h: 7, hash: mix64(h) };
            if !out.iter().any(|o| o.kind == PieceKind::Vault && o.overlaps(&vault)) {
                out.push(vault);
            }
        }
        let back = (side + 2) % 4;
        open.extend((0..4).filter(|s| *s != back).map(|s| (index, s)));
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SiteKind {
    Ruin,
    City,
    Ship,
    CaveRuin,
    Monument,
    Unique,
}

impl SiteKind {
    pub const fn label(self) -> &'static str {
        match self {
            SiteKind::Ruin => "ruína",
            SiteKind::City => "cidade antiga",
            SiteKind::Ship => "nave caída",
            SiteKind::CaveRuin => "ruína subterrânea",
            SiteKind::Monument => "monumento de clado",
            SiteKind::Unique => "Grande Estrutura do sistema",
        }
    }
    const fn lattice(self) -> (f64, f64, u64, f64) {
        // (cell m, margin m, domain, occupancy)
        match self {
            SiteKind::Ruin => (3200.0, 420.0, 0x5255_494e_3130, 0.35),
            SiteKind::City => (19_000.0, 2600.0, 0x4349_5459_3130, 0.18),
            SiteKind::Ship => (9500.0, 900.0, 0x5348_4950_3130, 0.12),
            SiteKind::CaveRuin => (3600.0, 420.0, 0x4341_5645_3130, 0.2),
            SiteKind::Monument => (6400.0, 520.0, 0x4d4f_4e55_3130, 0.14),
            SiteKind::Unique => (0.0, 0.0, 0, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub kind: SiteKind,
    pub center: DVec3,
    /// Ground radius at the centre (floor level of the site).
    pub ground: f64,
    pub hash: u64,
}

// —— one unique structure per system ——

fn uniques() -> &'static Mutex<HashSet<u64>> {
    static U: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    U.get_or_init(|| Mutex::new(HashSet::new()))
}

/// Called by `StarSystem::generate_version` for v10 systems: exactly one
/// landable world per system receives the great structure.
pub fn register_unique(planets: &[super::planet::Planet], system_seed: u64) {
    let candidates: Vec<u64> = planets.iter().filter(|p| p.landable() && on(p.seed, Feature::Structures)).map(|p| p.seed).collect();
    if candidates.is_empty() {
        return;
    }
    let pick = candidates[(mix64(system_seed ^ 0x554e_4951) % candidates.len() as u64) as usize];
    if let Ok(mut set) = uniques().lock() {
        set.insert(pick);
    }
}

pub fn has_unique(seed: u64) -> bool {
    uniques().lock().is_ok_and(|s| s.contains(&seed))
}

fn unique_dir(seed: u64) -> DVec3 {
    let a = unit(seed, 0x5544_31) * std::f64::consts::TAU;
    let z = unit(seed, 0x5544_32) * 1.6 - 0.8;
    let r = (1.0 - z * z).sqrt();
    DVec3::new(r * a.cos(), r * a.sin(), z)
}

fn ground(generator: &super::planet::PlanetGenerator, radius: f64, d: DVec3) -> f64 {
    generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius)
}

fn resolve(generator: &super::planet::PlanetGenerator, radius: f64, kind: SiteKind, p: DVec3) -> Option<Site> {
    let seed = generator.seed();
    let (cell, margin, domain, occupancy) = kind.lattice();
    let c = own_cell(seed, domain, p, radius, cell, margin)?;
    let living = super::ecology::biosphere(seed);
    let chance = occupancy * if living || kind == SiteKind::Ship { 1.0 } else { 0.5 };
    if unit(c.hash, 7) > chance || !super::formation::structure_keep(seed, c.hash) {
        return None;
    }
    let up = c.center.normalize();
    let g = ground(generator, radius, up);
    if let Some((_, level)) = generator.sea() {
        if g < radius + level + 1.0 && kind != SiteKind::CaveRuin {
            return None;
        }
    }
    // Flat enough that foundations stay short.
    let (east, north) = frame(up);
    let span = match kind { SiteKind::City => 140.0, SiteKind::Ship => 50.0, _ => 30.0 };
    let tolerance = match kind { SiteKind::City => 24.0, _ => 14.0 };
    for v in [east, -east, north, -north] {
        if (ground(generator, radius, (up * radius + v * span).normalize()) - g).abs() > tolerance {
            return None;
        }
    }
    Some(Site { kind, center: up * g, ground: g, hash: c.hash })
}

fn site_at(generator: &super::planet::PlanetGenerator, radius: f64, kind: SiteKind, p: DVec3) -> Option<Site> {
    type Key = (u64, u64, u8, i64, i64, i64);
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<Site>>>> = OnceLock::new();
    let (cell, ..) = kind.lattice();
    let b = (p / cell).floor();
    let key = (generator.seed(), radius.to_bits(), kind as u8, b.x as i64, b.y as i64, b.z as i64);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).copied()) {
        return hit;
    }
    let found = resolve(generator, radius, kind, p);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 8192 {
            c.clear();
        }
        c.insert(key, found);
    }
    found
}

/// Every v10 site whose cell holds `p` (one per kind) plus the unique one.
pub fn sites_at(generator: &super::planet::PlanetGenerator, radius: f64, p: DVec3) -> Vec<Site> {
    let seed = generator.seed();
    if !on(seed, Feature::Structures) || radius <= 200_000.0 {
        return Vec::new();
    }
    let mut v: Vec<Site> = [SiteKind::Ruin, SiteKind::City, SiteKind::Ship, SiteKind::CaveRuin, SiteKind::Monument]
        .into_iter()
        .filter_map(|k| site_at(generator, radius, k, p.normalize() * radius))
        .collect();
    if has_unique(seed) {
        let up = unique_dir(seed);
        if (p.normalize() - up).length() * radius < 400.0 {
            let g = ground(generator, radius, up);
            v.push(Site { kind: SiteKind::Unique, center: up * g, ground: g, hash: mix64(seed ^ 0x554e) });
        }
    }
    v
}

/// Sites within `reach_m` of `p`, for the compass, dossier and far LOD.
pub fn nearby(generator: &super::planet::PlanetGenerator, radius: f64, p: DVec3, reach_m: f64) -> Vec<Site> {
    let seed = generator.seed();
    if !on(seed, Feature::Structures) {
        return Vec::new();
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for kind in [SiteKind::Ruin, SiteKind::City, SiteKind::Ship, SiteKind::CaveRuin, SiteKind::Monument] {
        let (cell, ..) = kind.lattice();
        let k = (reach_m / cell).ceil() as i32;
        for dx in -k..=k {
            for dy in -k..=k {
                for dz in -k..=k {
                    let q = (p + DVec3::new(dx as f64, dy as f64, dz as f64) * cell).normalize() * radius;
                    if let Some(s) = site_at(generator, radius, kind, q) {
                        if s.center.distance(p) <= reach_m && seen.insert(s.hash) {
                            out.push(s);
                        }
                    }
                }
            }
        }
    }
    if has_unique(seed) {
        let up = unique_dir(seed);
        if (up * radius).distance(p) <= reach_m {
            let g = ground(generator, radius, up);
            out.push(Site { kind: SiteKind::Unique, center: up * g, ground: g, hash: mix64(seed ^ 0x554e) });
        }
    }
    out
}

/// Sorted discovery list for the compass, the dossier and the teleport
/// command: every site within `reach_m`, nearest first, each labelled.
pub fn nearby_labels(generator: &super::planet::PlanetGenerator, radius: f64, p: DVec3, reach_m: f64) -> Vec<(Site, String)> {
    let mut out: Vec<(Site, String)> = nearby(generator, radius, p, reach_m)
        .into_iter()
        .map(|site| {
            let label = format!("{} · {:.0} m", site.kind.label(), (site.center - p).length());
            (site, label)
        })
        .collect();
    out.sort_by(|a, b| (a.0.center - p).length().total_cmp(&(b.0.center - p).length()));
    out
}

fn materials(seed: u64, hash: u64) -> (u16, u16) {
    use super::geology::*;
    let stones = [GRANITE, SANDSTONE, MARBLE, LIMESTONE, ANDESITE, 1];
    let stone = stones[((mix64(seed ^ 0x5354_4e) ^ hash) % stones.len() as u64) as usize];
    let accent = if hash % 3 == 0 { crate::voxel::block::SACRED_BRONZE } else { crate::voxel::block::STAINED_GLASS };
    (stone, accent)
}

const fn vox(id: u16) -> Voxel {
    Voxel { id, orientation: 0, state_data: 0 }
}

impl Site {
    fn reach(&self) -> f64 {
        match self.kind {
            SiteKind::City => 270.0,
            SiteKind::Unique => 175.0,
            SiteKind::Ship => 95.0,
            SiteKind::Monument => 14.0,
            _ => 75.0,
        }
    }
    fn top(&self) -> f64 {
        match self.kind {
            SiteKind::Unique => 80.0,
            SiteKind::Monument => 52.0,
            SiteKind::City => 40.0,
            _ => 36.0,
        }
    }
    fn pieces(&self) -> Vec<Piece> {
        type Key = (u64, u8);
        static CACHE: OnceLock<Mutex<HashMap<Key, Vec<Piece>>>> = OnceLock::new();
        let scale = match self.kind {
            SiteKind::City => Scale::City,
            SiteKind::Unique => Scale::Unique,
            _ => Scale::Ruin,
        };
        let key = (self.hash, self.kind as u8);
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(v) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return v;
        }
        let v = assemble(self.hash, scale);
        if let Ok(mut c) = cache.lock() {
            if c.len() > 512 {
                c.clear();
            }
            c.insert(key, v.clone());
        }
        v
    }

    /// Local frame: x east, y up, z north, origin on the floor.
    fn local(&self, p: DVec3) -> DVec3 {
        let up = self.center.normalize();
        let (east, north) = frame(up);
        let floor = up * (self.ground + if self.kind == SiteKind::CaveRuin { -42.0 } else { 0.0 });
        let d = p - floor;
        DVec3::new(d.dot(east), d.dot(up), d.dot(north))
    }

    /// The voxel this site puts at `p` (`None` leaves the terrain), given the
    /// terrain voxel already there.
    pub fn voxel(&self, seed: u64, p: DVec3, current: Voxel) -> Option<Voxel> {
        let l = self.local(p);
        match self.kind {
            SiteKind::Ship => self.ship_voxel(l),
            SiteKind::Monument => self.monument_voxel(seed, l),
            _ => self.jigsaw_voxel(seed, l, current),
        }
    }

    fn jigsaw_voxel(&self, seed: u64, l: DVec3, current: Voxel) -> Option<Voxel> {
        let (x, y, z) = (l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32);
        let (stone, accent) = materials(seed, self.hash);
        let decay = match self.kind { SiteKind::Unique => 5, SiteKind::City => 25, _ => 45 };
        let pieces = self.pieces();
        // A cave ruin opens to the surface through a stepped 45° tunnel.
        if self.kind == SiteKind::CaveRuin && (7..=52).contains(&x) && z.abs() <= 1 && y >= x - 8 && y <= x - 4 {
            return Some(vox(if y == x - 8 { STAIRS } else { 0 }));
        }
        // Stair shafts first: steps from a stair piece down into its vault.
        for piece in pieces.iter().filter(|p| p.kind == PieceKind::Stair) {
            let (lx, lz) = (x - piece.x0, z - piece.z0);
            if (1..piece.w - 1).contains(&lx) && (1..piece.d - 1).contains(&lz) && y < 0 && y >= -9 {
                let step = -(lx - 1 + (lz - 1) * 3) * 9 / 8;
                return Some(if y == step - 1 { vox(STAIRS) } else { vox(0) });
            }
        }
        // Vaults before foundations, so footings never fill a vault.
        // Plaza last: the unique spire stands inside it.
        let ordered = pieces.iter().filter(|p| p.kind == PieceKind::Vault)
            .chain(pieces.iter().filter(|p| !matches!(p.kind, PieceKind::Vault | PieceKind::Plaza)))
            .chain(pieces.iter().filter(|p| p.kind == PieceKind::Plaza));
        for &piece in ordered {
            // Foundations: fill air under the footprint so nothing floats.
            if piece.y0 == 0 && y < 0 && y >= -26 && x >= piece.x0 && x < piece.x0 + piece.w && z >= piece.z0 && z < piece.z0 + piece.d {
                return (current.id == 0 || crate::universe::liquid::get(current.id).is_some()).then_some(vox(stone));
            }
            if !piece.contains(x, y, z) {
                continue;
            }
            let (lx, ly, lz) = (x - piece.x0, y - piece.y0, z - piece.z0);
            let edge = lx == 0 || lz == 0 || lx == piece.w - 1 || lz == piece.d - 1;
            let roll = (mix64(self.hash ^ ((x as u64) << 40) ^ ((y as u64 & 0xffff) << 20) ^ (z as u64 & 0xfffff)) % 100) as i32;
            let crumbled = |height: i32| roll < decay * height / piece.h.max(1);
            let door = (lx - piece.w / 2).abs() <= 1 && (lz == 0 || lz == piece.d - 1) && ly >= 1 && ly <= 3
                || (lz - piece.d / 2).abs() <= 1 && (lx == 0 || lx == piece.w - 1) && ly >= 1 && ly <= 3;
            return Some(match piece.kind {
                PieceKind::Plaza => {
                    let centre = (lx - piece.w / 2).abs() <= 1 && (lz - piece.d / 2).abs() <= 1;
                    if ly == 0 { vox(if (lx + lz) % 4 == 0 { accent } else { stone }) } else if centre && ly <= 4 { vox(stone) } else { vox(0) }
                }
                PieceKind::Vault => {
                    let shell = edge || ly == 0 || ly == piece.h;
                    if shell { vox(stone) } else if lx == piece.w / 2 && lz == piece.d / 2 && ly == 1 {
                        let relic = self.kind == SiteKind::Unique || (self.kind == SiteKind::City && piece.hash % 3 == 0);
                        Voxel { id: CHEST, orientation: 0, state_data: if relic { super::ruins::RELIC_CHEST } else { super::ruins::LOOT_CHEST } }
                    } else if (lx == 1 || lx == piece.w - 2) && lz == 1 && ly == piece.h - 1 { vox(LAMP_ID) } else { vox(0) }
                }
                PieceKind::Stair => vox(if edge && ly <= 2 { stone } else { 0 }),
                _ => {
                    let roofed = matches!(piece.kind, PieceKind::Hall | PieceKind::House | PieceKind::Tower);
                    if ly == 0 {
                        vox(stone)
                    } else if ly == piece.h && roofed {
                        if crumbled(ly) { vox(0) } else { vox(stone) }
                    } else if edge {
                        if door || crumbled(ly) {
                            vox(0)
                        } else if piece.kind == PieceKind::Tower && ly % 5 == 3 && (lx == piece.w / 2 || lz == piece.d / 2) {
                            vox(accent)
                        } else {
                            vox(stone)
                        }
                    } else if piece.kind == PieceKind::House && lx == 1 && lz == 1 && ly == 1 && piece.hash % 4 == 0 {
                        Voxel { id: CHEST, orientation: 0, state_data: super::ruins::LOOT_CHEST }
                    } else {
                        vox(0)
                    }
                }
            });
        }
        None
    }

    fn ship_voxel(&self, l: DVec3) -> Option<Voxel> {
        let a = unit(self.hash, 3) * std::f64::consts::TAU;
        let axis = DVec3::new(a.cos(), -0.2, a.sin()).normalize();
        let centre = DVec3::new(0.0, 3.0, 0.0);
        let d = l - centre;
        let t = d.dot(axis);
        let half = 70.0 + unit(self.hash, 4) * 10.0;
        if t.abs() > half + 10.0 {
            return None;
        }
        let taper = if t > half { 1.0 - (t - half) / 10.0 } else { 1.0 };
        let r_out = 11.0 * taper.max(0.1);
        let r = (d - axis * t).length();
        if r > r_out {
            return None;
        }
        let breach = t.abs() < 9.0 && d.y > 4.0;
        let hull_id = if unit(self.hash, 5) < 0.5 { 2 } else { 3 };
        if r > r_out - 1.2 {
            return Some(vox(if breach { 0 } else { hull_id }));
        }
        // Inside: a deck, a few lights, loot at the bridge.
        let rel_y = d.y;
        if rel_y < -5.0 {
            return Some(vox(3));
        }
        if (t - (half - 6.0)).abs() < 0.6 && rel_y.abs() < 0.6 && (d - axis * t).length() < 1.0 {
            return Some(Voxel { id: CHEST, orientation: 0, state_data: super::ruins::RELIC_CHEST });
        }
        if (t.rem_euclid(14.0) - 7.0).abs() < 0.5 && rel_y > 6.0 {
            return Some(vox(LAMP_ID));
        }
        Some(vox(0))
    }

    fn monument_voxel(&self, seed: u64, l: DVec3) -> Option<Voxel> {
        let (stone, _) = materials(seed, self.hash);
        let block = clade_block(seed, self.hash);
        let (x, y, z) = (l.x.abs(), l.y, l.z.abs());
        if y < -8.0 || y > 52.0 {
            return None;
        }
        let half = if y < 0.0 { 6.5 } else if y < 3.0 { 6.5 } else if y < 6.0 { 4.5 } else if y < 9.0 { 2.5 } else { 1.5 * (1.0 - (y - 9.0) / 45.0).max(0.2) };
        if x.max(z) > half {
            return None;
        }
        Some(vox(if y >= 9.0 && y > 40.0 { crate::voxel::block::SACRED_BRONZE } else if y >= 9.0 { block } else { stone }))
    }
}

/// Clades (the planet's lineages in the taxonomy) each pick a monument stone.
fn clade_block(seed: u64, hash: u64) -> u16 {
    use super::geology::*;
    [MARBLE, RHYOLITE, BLUESCHIST, crate::voxel::block::OSSIFIED_BONE, crate::voxel::block::HEARTWOOD_AMBER][((seed ^ hash) % 5) as usize]
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &super::planet::PlanetGenerator, radius: f64) {
    let seed = generator.seed();
    if !on(seed, Feature::Structures) || radius <= 200_000.0 {
        return;
    }
    let grid = Grid::new(radius);
    let center = grid.chunk_center(pos);
    for site in sites_at(generator, radius, center) {
        let up = site.center.normalize();
        let delta = center - site.center;
        let h = delta.dot(up);
        let lateral = (delta - up * h).length();
        let below = if site.kind == SiteKind::CaveRuin { 70.0 } else { 45.0 };
        if lateral > site.reach() + CHUNK_SIZE as f64 || h < -below || h > site.top() + CHUNK_SIZE as f64 {
            continue;
        }
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    if let Some(v) = site.voxel(seed, p, chunk.get(x, y, z)) {
                        chunk.set(x, y, z, v);
                    }
                }
            }
        }
    }
    // Extreme-danger zones keep their relic cache at the centre.
    for zone in super::anomalies::zones_near(seed, radius, center, CHUNK_SIZE as f64 * 3.0) {
        let mut best: Option<(f64, usize, usize, usize)> = None;
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    let d = p.distance(zone.center);
                    if best.is_none_or(|(b, _, _, _)| d < b) {
                        best = Some((d, x, y, z));
                    }
                }
            }
        }
        if let Some((d, x, y, z)) = best {
            if d < 8.0 {
                chunk.set(x, y, z, Voxel { id: CHEST, orientation: 0, state_data: zone.loot_state() });
            }
        }
    }
}

/// Far-LOD columns: towers, the ship hull, monuments and the great structure.
pub fn silhouettes(generator: &super::planet::PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<super::landmarks_v9::Part> {
    use super::landmarks_v9::Part;
    let seed = generator.seed();
    let mut parts = Vec::new();
    for site in nearby(generator, radius, near, reach_m) {
        let up = site.center.normalize();
        let (east, north) = frame(up);
        let (stone, _) = materials(seed, site.hash);
        match site.kind {
            SiteKind::City | SiteKind::Unique | SiteKind::Ruin => {
                for p in site.pieces().iter().filter(|p| p.kind == PieceKind::Tower) {
                    let at = site.center + east * f64::from(p.x0 + p.w / 2) + north * f64::from(p.z0 + p.d / 2);
                    parts.push(Part { base: at, axis: up, length: f64::from(p.h), base_r: f64::from(p.w) * 0.5, top_r: f64::from(p.w) * 0.45, block: stone });
                }
            }
            SiteKind::Monument => parts.push(Part { base: site.center, axis: up, length: 52.0, base_r: 4.0, top_r: 0.5, block: clade_block(seed, site.hash) }),
            SiteKind::Ship => parts.push(Part { base: site.center + up * 3.0, axis: (east + up * 0.15).normalize(), length: 140.0, base_r: 11.0, top_r: 9.0, block: 3 }),
            SiteKind::CaveRuin => {}
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation, star_system::StarSystem};

    #[test]
    fn jigsaw_never_places_a_floating_piece() {
        for h in 0..300u64 {
            for scale in [Scale::Ruin, Scale::City, Scale::Unique] {
                let pieces = assemble(mix64(h), scale);
                assert!(pieces.len() >= 2);
                for (i, a) in pieces.iter().enumerate() {
                    if a.kind == PieceKind::Vault {
                        assert!(pieces.iter().any(|s| s.kind == PieceKind::Stair && a.x0 <= s.x0 && s.x0 + s.w <= a.x0 + a.w && a.z0 <= s.z0 && s.z0 + s.d <= a.z0 + a.d));
                        assert!(a.y0 + a.h < 0, "vault breaks the surface");
                    } else {
                        assert_eq!(a.y0, 0, "surface piece off the ground");
                    }
                    for b in &pieces[i + 1..] {
                        let spire = a.kind == PieceKind::Plaza && b.kind == PieceKind::Tower && scale == Scale::Unique
                            && a.x0 <= b.x0 && b.x0 + b.w <= a.x0 + a.w && a.z0 <= b.z0 && b.z0 + b.d <= a.z0 + a.d;
                        assert!(!a.overlaps(b) || spire || a.kind == PieceKind::Vault || b.kind == PieceKind::Vault, "{a:?} overlaps {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_unique_structure_appears_once_per_system() {
        for s in 0..60u64 {
            let system = StarSystem::generate_version(mix64(s ^ 0x0abc), formation::V10, false);
            let count = system.planets.iter().filter(|p| has_unique(p.seed)).count();
            let landable = system.planets.iter().any(|p| p.landable());
            assert_eq!(count, usize::from(landable), "system {s}");
        }
    }

    #[test]
    fn cities_have_vaults_and_towers() {
        let found = (0..200u64).map(|h| assemble(mix64(h ^ 77), Scale::City)).find(|p| {
            p.iter().any(|x| x.kind == PieceKind::Vault) && p.iter().any(|x| x.kind == PieceKind::Tower)
        });
        assert!(found.is_some());
    }
}
