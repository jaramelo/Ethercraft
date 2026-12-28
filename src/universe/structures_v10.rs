//! Worldgen v10 · structures. Ruins and ancient cities are assembled from
//! jigsaw pieces (halls, corridors, houses, towers, stairs down to vaults) on
//! foundations, so no piece floats; giant crashed ships, ruins inside caves,
//! clade monuments and one unique great structure per system. Few, valuable
//! sites, found with the compass (`nearest`) and seen on the far horizon.
use crate::core::math::SameHypot;
use super::architecture::{style, Style, ROOF_MAX};
use super::formation::v11;
use super::v10::{frame, on, own_cell, smooth, unit, Feature};
use crate::core::{math::Vec3d, seed::mix64};
use crate::voxel::{
    block::{Voxel, CHEST, LAMP_ID, STAIRS},
    chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
    cubesphere::Grid,
};
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock};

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

/// v11: every surface piece rises or sinks with the land, at most one step
/// from the piece it opens onto, so doors always connect. Vaults hang under
/// their stair.
fn settle(pieces: &mut [Piece], land: impl Fn(f64, f64) -> f64) {
    for i in 1..pieces.len() {
        let p = pieces[i];
        if p.kind == PieceKind::Vault {
            pieces[i].y0 += pieces[i - 1].y0;
            continue;
        }
        let opens_onto = |o: &&Piece| {
            let (cx, cz) = (p.x0 == o.x0 + o.w / 2 - p.w / 2, p.z0 == o.z0 + o.d / 2 - p.d / 2);
            o.kind != PieceKind::Vault
                && (cx && (p.z0 == o.z0 + o.d || p.z0 == o.z0 - p.d) || cz && (p.x0 == o.x0 + o.w || p.x0 == o.x0 - p.w))
        };
        if let Some(from) = pieces[..i].iter().find(opens_onto).map(|o| o.y0) {
            let want = land(f64::from(p.x0) + f64::from(p.w) * 0.5, f64::from(p.z0) + f64::from(p.d) * 0.5).round() as i32;
            pieces[i].y0 = want.clamp(from - 1, from + 1);
        }
    }
}

/// What a site is made of, resolved once.
struct Layout {
    pieces: Vec<Piece>,
    style: Option<Style>,
}

/// Ground reshaped around the pieces: cut or filled in a slope, and paved.
struct Apron {
    /// Heights in the site's frame.
    target: f64,
    ground: f64,
    top: u16,
    fill: u16,
    paving: Option<u16>,
}

impl Apron {
    fn voxel(&self, y: f64, current: Voxel) -> Option<Voxel> {
        let plant = matches!(current.id, 130..=132);
        let open = current == Voxel::AIR || plant;
        let cut = self.target < self.ground - 0.4;
        if y >= self.target {
            // Trees leave with the ground they stood on.
            let gone = cut && y < self.ground + 1.0 || plant && (self.target - self.ground).abs() > 0.5;
            return (gone && current != Voxel::AIR).then_some(Voxel::AIR);
        }
        if y >= self.target - 1.0 {
            return (open || cut || self.paving.is_some()).then(|| vox(self.paving.unwrap_or(self.top)));
        }
        (open && y > self.ground - 1.0).then(|| vox(self.fill))
    }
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
    // Rivers are planned lazily on some threads; the bare land is the same on all.
    if v11(generator.seed()) {
        return generator.macro_surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
    }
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
    // v11: nobody built in a riverbed or at the bottom of a lake.
    if v11(seed) && kind != SiteKind::CaveRuin {
        let water = |v: DVec3| {
            let d = (up * radius + v).normalize();
            super::hydrology::column(generator, radius, Vec3d::new(d.x, d.y, d.z), ground(generator, radius, d)).level.is_some()
        };
        if [DVec3::ZERO, east, -east, north, -north].into_iter().any(|v| water(v * 25.0)) {
            return None;
        }
    }
    Some(Site { kind, center: up * g, ground: g, hash: c.hash })
}

fn site_at(generator: &super::planet::PlanetGenerator, radius: f64, kind: SiteKind, p: DVec3) -> Option<Site> {
    type Key = (u64, u64, u8, i64, i64, i64, bool);
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<Site>>>> = OnceLock::new();
    let (cell, ..) = kind.lattice();
    let b = (p / cell).floor();
    // The render thread cannot see unplanned rivers: its answer is provisional
    // and must never reach the workers that build the chunks.
    let sure = !v11(generator.seed()) || super::hydrology::builds_on_this_thread();
    let key = |sure| (generator.seed(), radius.to_bits(), kind as u8, b.x as i64, b.y as i64, b.z as i64, sure);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key(true)).or_else(|| if sure { None } else { c.get(&key(false)) }).copied()) {
        return hit;
    }
    let found = resolve(generator, radius, kind, p);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 8192 {
            c.clear();
        }
        c.insert(key(sure), found);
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
            let order = if v11(generator.seed()) && site.kind != SiteKind::Ship { format!(" · {}", style(generator.seed(), site.hash).name()) } else { String::new() };
            let label = format!("{}{order} · {:.0} m", site.kind.label(), (site.center - p).length());
            (site, label)
        })
        .collect();
    out.sort_by(|a, b| (a.0.center - p).length().total_cmp(&(b.0.center - p).length()));
    out
}

fn materials(seed: u64, hash: u64) -> (u16, u16) {
    use super::geology::*;
    if v11(seed) {
        let s = style(seed, hash);
        return (s.stone, s.accent);
    }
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
    /// Whether the land around is reshaped to meet the pieces.
    fn shapes_land(&self, seed: u64) -> bool {
        v11(seed) && matches!(self.kind, SiteKind::Ruin | SiteKind::City | SiteKind::Unique)
    }

    fn layout(&self, generator: &super::planet::PlanetGenerator, radius: f64) -> Arc<Layout> {
        type Key = (u64, u64, u8);
        static CACHE: OnceLock<Mutex<HashMap<Key, Arc<Layout>>>> = OnceLock::new();
        let scale = match self.kind {
            SiteKind::City => Scale::City,
            SiteKind::Unique => Scale::Unique,
            _ => Scale::Ruin,
        };
        let seed = generator.seed();
        let key = (seed, self.hash, self.kind as u8);
        let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
        if let Some(v) = cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
            return v;
        }
        let mut pieces = assemble(self.hash, scale);
        if self.shapes_land(seed) {
            let (east, north) = frame(self.center.normalize());
            settle(&mut pieces, |x, z| ground(generator, radius, (self.center + east * x + north * z).normalize()) - self.ground);
        }
        let v = Arc::new(Layout { pieces, style: v11(seed).then(|| style(seed, self.hash)) });
        if let Ok(mut c) = cache.lock() {
            if c.len() > 512 {
                c.clear();
            }
            c.insert(key, v.clone());
        }
        v
    }

    /// Slope and paving of the column at `p`, when it lies near the pieces.
    fn apron(&self, generator: &super::planet::PlanetGenerator, radius: f64, layout: &Layout, p: DVec3) -> Option<Apron> {
        const PAVED: f64 = 2.0;
        const SLOPE_MAX: f64 = 14.0;
        const AVENUE_M: f64 = 95.0;
        let l = self.local(p);
        let (x, z) = (l.x.floor() as i32, l.z.floor() as i32);
        let (d, lift) = layout.pieces.iter().filter(|p| p.kind != PieceKind::Vault).map(|p| {
            let dx = (p.x0 - x).max(x - (p.x0 + p.w - 1)).max(0);
            let dz = (p.z0 - z).max(z - (p.z0 + p.d - 1)).max(0);
            (f64::from(dx * dx + dz * dz).sqrt(), p.y0)
        }).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let avenue = self.kind == SiteKind::City && (x.abs() <= 2 || z.abs() <= 2) && l.x.same_hypot(l.z) < AVENUE_M;
        // Chunks well under or over the site skip the costly column.
        let far = (l.y - f64::from(lift)).abs() > 56.0;
        if d == 0.0 || far || d > SLOPE_MAX && !avenue {
            return None;
        }
        let up = p.normalize();
        let column = generator.column(Vec3d::new(up.x, up.y, up.z), radius);
        if column.water_level().is_some_and(|w| w > column.ground()) {
            return None;
        }
        let ground = column.ground() - self.ground;
        let floor = f64::from(lift + 1);
        let width = (3.0 + (ground - floor).abs() * 1.5).min(SLOPE_MAX);
        let top = column.surface_block();
        let worn = mix64(self.hash ^ (x as u64) << 32 ^ (z as u32 as u64)) % 100 < 22;
        Some(Apron {
            target: floor + (ground - floor) * smooth(0.0, width, d),
            ground,
            top,
            fill: if crate::simulation::turf::is_grass(top) { crate::simulation::turf::soil_of(top) } else { top },
            paving: layout.style.filter(|_| (avenue || d <= PAVED && self.kind != SiteKind::Ruin) && !worn).map(|s| s.trim),
        })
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
    fn voxel(&self, seed: u64, layout: &Layout, p: DVec3, current: Voxel) -> Option<Voxel> {
        let l = self.local(p);
        match self.kind {
            SiteKind::Ship => self.ship_voxel(l),
            SiteKind::Monument => self.monument_voxel(seed, l),
            _ => self.jigsaw_voxel(seed, layout, l, current, false),
        }
    }

    fn jigsaw_voxel(&self, seed: u64, layout: &Layout, l: DVec3, current: Voxel, sound: bool) -> Option<Voxel> {
        let (x, y, z) = (l.x.floor() as i32, l.y.floor() as i32, l.z.floor() as i32);
        let (stone, accent) = materials(seed, self.hash);
        let style = layout.style;
        let decay = if sound { 0 } else { (match self.kind { SiteKind::Unique => 5, SiteKind::City => 25, _ => 45 }) + style.map_or(0, |s| s.decay.max(-20)) };
        let pieces = &layout.pieces;
        // A cave ruin opens to the surface through a stepped 45° tunnel.
        if self.kind == SiteKind::CaveRuin && (7..=52).contains(&x) && z.abs() <= 1 && y >= x - 8 && y <= x - 4 {
            return Some(vox(if y == x - 8 { STAIRS } else { 0 }));
        }
        // Stair shafts first: steps from a stair piece down into its vault.
        for piece in pieces.iter().filter(|p| p.kind == PieceKind::Stair) {
            let (lx, y, lz) = (x - piece.x0, y - piece.y0, z - piece.z0);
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
            if piece.kind != PieceKind::Vault && y < piece.y0 && y >= piece.y0 - 26 && x >= piece.x0 && x < piece.x0 + piece.w && z >= piece.z0 && z < piece.z0 + piece.d {
                return (current.id == 0 || crate::universe::liquid::get(current.id).is_some()).then_some(vox(stone));
            }
            let (lx, ly, lz) = (x - piece.x0, y - piece.y0, z - piece.z0);
            if !piece.contains(x, y, z) {
                let up = ly - piece.h;
                let tiled = matches!(piece.kind, PieceKind::Hall | PieceKind::House | PieceKind::Tower)
                    && (1..=ROOF_MAX).contains(&up) && (0..piece.w).contains(&lx) && (0..piece.d).contains(&lz)
                    && style.is_some_and(|s| s.roof_at(lx, lz, piece.w, piece.d, up));
                // The whole roof stands or has fallen: no loose tiles in the air.
                if let Some(s) = style.filter(|_| tiled && (piece.hash >> 50) as i32 % 100 >= decay) {
                    return Some(vox(s.trim));
                }
                continue;
            }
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
                        } else if let Some(s) = style {
                            let (along, len) = if lx == 0 || lx == piece.w - 1 { (lz, piece.d) } else { (lx, piece.w) };
                            // Towers repeat their windows on every storey.
                            let storey = if piece.kind == PieceKind::Tower { ly % 6 } else { ly };
                            if s.window_at(along, len, storey, piece.h) && ly < piece.h - 1 {
                                vox(if s.glazed { crate::voxel::block::STAINED_GLASS } else { 0 })
                            } else if s.band && ly == piece.h - 1 || s.pillars > 0 && along % s.pillars == 0 {
                                vox(s.trim)
                            } else {
                                vox(stone)
                            }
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

    /// Walls and roofs that fell, as (cell, height over the floor, block).
    pub fn scars(&self, generator: &super::planet::PlanetGenerator, radius: f64) -> Vec<((ChunkPos, [u8; 3]), f64, Voxel)> {
        let (grid, seed) = (Grid::new(radius), generator.seed());
        let layout = self.layout(generator, radius);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for piece in layout.pieces.iter().filter(|p| matches!(p.kind, PieceKind::Hall | PieceKind::House | PieceKind::Tower | PieceKind::Corridor)) {
            let (lo, hi) = (piece.y0, piece.y0 + piece.h + ROOF_MAX + 1);
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| {
                grid.locate(self.world(f64::from(piece.x0 + a * piece.w), f64::from(lo), f64::from(piece.z0 + b * piece.d)))
            });
            let face = corners[0].face;
            if corners.iter().any(|c| c.face != face) {
                continue; // astride two patches of the sphere
            }
            let span = |f: fn(&crate::voxel::cubesphere::GridPoint) -> f64| {
                let v = corners.each_ref().map(f);
                (v.iter().copied().fold(f64::MAX, f64::min).floor() as i64, v.iter().copied().fold(f64::MIN, f64::max).ceil() as i64)
            };
            let ((a0, a1), (b0, b1)) = (span(|c| c.a), span(|c| c.b));
            let k0 = (corners[0].r).floor() as i64 - 1;
            for a in a0..a1 {
                for b in b0..b1 {
                    for k in k0..=k0 + i64::from(hi - lo) + 1 {
                        let p = grid.world(face, a as f64 + 0.5, b as f64 + 0.5, k as f64 + 0.5);
                        let l = self.local(p);
                        if self.jigsaw_voxel(seed, &layout, l, Voxel::AIR, false).is_some_and(|v| v != Voxel::AIR) {
                            continue;
                        }
                        let Some(v) = self.jigsaw_voxel(seed, &layout, l, Voxel::AIR, true).filter(|v| *v != Voxel::AIR) else { continue };
                        let cell = grid.cell(p);
                        if crate::voxel::cubesphere::split(cell.0.x).0 == face && seen.insert(cell) {
                            out.push((cell, l.y, v));
                        }
                    }
                }
            }
        }
        out
    }

    /// World position of a point of the site's frame.
    pub fn world(&self, x: f64, y: f64, z: f64) -> DVec3 {
        let up = self.center.normalize();
        let (east, north) = frame(up);
        self.center + east * x + up * y + north * z
    }

    /// A flight over the roofs, from the plaza to every hall and house and
    /// back: (x, height, z, whether it stops there).
    pub fn flight(&self, generator: &super::planet::PlanetGenerator, radius: f64) -> Vec<(f64, f64, f64, bool)> {
        const STEP_M: f64 = 6.0;
        const CLEAR_M: f64 = 4.0;
        let layout = self.layout(generator, radius);
        let mut stops: Vec<(f64, f64)> = layout.pieces.iter()
            .filter(|p| matches!(p.kind, PieceKind::Hall | PieceKind::House))
            .map(|p| (f64::from(p.x0) + f64::from(p.w) * 0.5, f64::from(p.z0) + f64::from(p.d) * 0.5))
            .collect();
        stops.sort_by(|a, b| a.1.atan2(a.0).total_cmp(&b.1.atan2(b.0)));
        let home = (self.plaza_corner() + 1.5, self.plaza_corner());
        stops.push(home);
        let mut path = vec![(home.0, home.1, true)];
        for to in stops {
            let from = path[path.len() - 1];
            let n = ((to.0 - from.0).same_hypot(to.1 - from.1) / STEP_M).ceil().max(1.0) as usize;
            path.extend((1..=n).map(|i| {
                let t = i as f64 / n as f64;
                (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t, i == n)
            }));
        }
        let clear: Vec<f64> = path.iter().map(|&(x, z, _)| {
            let land = ground(generator, radius, self.world(x, 0.0, z).normalize()) - self.ground;
            layout.pieces.iter().filter(|p| p.kind != PieceKind::Vault).filter(|p| {
                let (x0, z0) = (f64::from(p.x0) - STEP_M, f64::from(p.z0) - STEP_M);
                (x0..=x0 + f64::from(p.w) + 2.0 * STEP_M).contains(&x) && (z0..=z0 + f64::from(p.d) + 2.0 * STEP_M).contains(&z)
            }).map(|p| f64::from(p.y0 + p.h + ROOF_MAX)).fold(land, f64::max) + CLEAR_M
        }).collect();
        let mut out = vec![(home.0, 1.6, home.1, true)];
        out.extend(path.iter().zip(&clear).map(|(&(x, z, stop), &y)| (x, y, z, stop)));
        out.push((home.0, 1.6, home.1, true));
        out
    }

    /// Distance east and north from the centre to the free corner of the plaza.
    pub fn plaza_corner(&self) -> f64 {
        if self.kind == SiteKind::Unique { 8.0 } else { 4.5 }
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
        let shaped = site.shapes_land(seed);
        // Room for pieces that follow the land up or down, and for roofs.
        let slack = if shaped { 34.0 } else { 0.0 };
        let below = if site.kind == SiteKind::CaveRuin { 70.0 } else { 45.0 } + slack;
        if lateral > site.reach() + CHUNK_SIZE as f64 || h < -below || h > site.top() + slack + CHUNK_SIZE as f64 {
            continue;
        }
        let layout = site.layout(generator, radius);
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let middle = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, CHUNK_SIZE as f64 * 0.5);
                let apron = if shaped { site.apron(generator, radius, &layout, middle) } else { None };
                for z in 0..CHUNK_SIZE {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    let current = chunk.get(x, y, z);
                    let v = site.voxel(seed, &layout, p, current).or_else(|| apron.as_ref()?.voxel(site.local(p).y, current));
                    if let Some(v) = v {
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
                for p in site.layout(generator, radius).pieces.iter().filter(|p| p.kind == PieceKind::Tower) {
                    let at = site.center + east * f64::from(p.x0 + p.w / 2) + north * f64::from(p.z0 + p.d / 2) + up * f64::from(p.y0);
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
    fn settled_pieces_follow_the_land_one_step_at_a_time() {
        let (mut up, mut down) = (0, 0);
        for h in 0..200u64 {
            let flat = assemble(mix64(h), Scale::City);
            let mut pieces = flat.clone();
            settle(&mut pieces, |_, _| 0.0);
            assert_eq!(pieces, flat, "flat land changes nothing");
            settle(&mut pieces, |x, _| x * 0.1);
            for (i, (p, old)) in pieces.iter().zip(&flat).enumerate() {
                if p.kind == PieceKind::Vault {
                    assert_eq!(p.y0 - pieces[i - 1].y0, old.y0);
                } else if i > 0 {
                    let land = f64::from(p.x0) * 0.1;
                    assert!((f64::from(p.y0) - land).abs() < 6.0, "piece {} blocks off the land", f64::from(p.y0) - land);
                }
            }
            up += pieces.iter().filter(|p| p.y0 > 2).count();
            down += pieces.iter().filter(|p| p.y0 < -2 && p.kind != PieceKind::Vault).count();
        }
        assert!(up > 100 && down > 100, "{up} {down}");
    }

    #[test]
    fn v11_sites_stand_on_dry_land() {
        let planets = (0..60u64).flat_map(|i| StarSystem::generate_version(mix64(i ^ 0x7e), formation::V11, false).planets);
        let mut dry = 0;
        for p in planets.filter(|p| p.landable()) {
            let g = crate::universe::planet::PlanetGenerator::new(p.seed);
            let Some((_, level)) = g.sea() else { continue };
            for k in 0..40 {
                let y = 1.0 - 2.0 * (f64::from(k) + 0.5) / 40.0;
                let (sin, cos) = (f64::from(k) * 2.399_963).sin_cos();
                let r = (1.0 - y * y).sqrt();
                for kind in [SiteKind::Ruin, SiteKind::City] {
                    let Some(s) = site_at(&g, p.radius_m, kind, DVec3::new(r * cos, y, r * sin) * p.radius_m) else { continue };
                    let up = s.center.normalize();
                    let c = g.column(Vec3d::new(up.x, up.y, up.z), p.radius_m);
                    assert!(c.water_level().is_none_or(|w| w <= s.ground + 0.5), "{kind:?} under {:?} m, sea {level}", c.water_level().map(|w| w - s.ground));
                    dry += 1;
                }
            }
            if dry > 40 {
                return;
            }
        }
        panic!("only {dry} sites");
    }

    #[test]
    fn an_apron_fills_hollows_and_cuts_banks() {
        let soil = vox(26);
        let apron = |target, ground, paving| Apron { target, ground, top: 28, fill: 26, paving };
        let fill = apron(3.0, 0.0, None);
        assert_eq!(fill.voxel(3.5, Voxel::AIR), None);
        assert_eq!(fill.voxel(2.5, Voxel::AIR), Some(vox(28)));
        assert_eq!(fill.voxel(1.5, Voxel::AIR), Some(soil));
        assert_eq!(fill.voxel(-5.5, Voxel::AIR), None, "caves stay open");
        let cut = apron(0.0, 4.0, None);
        assert_eq!(cut.voxel(2.5, soil), Some(Voxel::AIR));
        assert_eq!(cut.voxel(-0.5, soil), Some(vox(28)));
        assert_eq!(cut.voxel(-1.5, soil), None);
        assert_eq!(apron(1.0, 1.0, Some(278)).voxel(0.5, soil), Some(vox(278)));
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
