//! Natural wonders (worldgen v9): large landmarks from the data catalog in
//! `assets/wonders/maravilhas.ron`, one per 1 km grid cell at most, chosen
//! by the planet's family, life, chemistry and gravity. Each catalog entry
//! is a shape archetype plus a block palette, so new wonders are data, not
//! code. See docs/MARAVILHAS_PLANO.md.
use crate::core::math::SameHypot;
use super::planet::{Planet, PlanetGenerator};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed, unit_float},
    },
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
    },
};
use glam::DVec3;
use serde::Deserialize;
use std::sync::OnceLock;

/// Grid spacing of candidate sites, in metres (1 voxel = 1 m).
const STEP: i64 = 1024;
/// Keep sites this far from a patch edge so no wonder straddles a seam.
const MARGIN: i64 = 220;
/// Share of grid cells that hold a wonder.
const OCCUPANCY: u64 = 42;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Shape {
    Arch,
    Spire,
    Crater,
    Dome,
    DomeCrater,
    Columns,
    Geode,
    PillarField,
    Mesa,
    Rings,
    Terraces,
    Fissure,
    CrystalBeams,
    Spheres,
    Dune,
    // —— fase 3: vida e restos ——
    ColossalTree,
    FungusField,
    Bones,
    Reef,
    PetrifiedFall,
    // —— fase 4: água, fogo e gelo ——
    VentField,
    SpecialLake,
    Penitentes,
    LavaTube,
    Meteorite,
    // —— fase 6: maravilhas titânicas (v10) ——
    TitanTree,
    AbyssWell,
    SkyIslands,
    LeviathanBones,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WonderDef {
    /// Number in the wonders list (1..=700) plus the titanic entries (701+).
    pub id: u16,
    pub name: String,
    pub shape: Shape,
    pub size: f64,
    pub main: u16,
    pub accent: u16,
    #[allow(dead_code)]
    pub lining: u16,
    pub liquid: u16,
    pub families: Vec<String>,
    pub requires: Vec<String>,
    /// Surface biome ids this wonder belongs to; empty = any in its families.
    #[serde(default)]
    pub biomes: Vec<u16>,
    /// Sub-biome variant names (`ecology::SubBiome` identifiers); empty = any.
    #[serde(default)]
    pub subbiomes: Vec<String>,
    /// Fase 5 (ids gerados para fechar 700): só aparece em mundos V10, para
    /// a V9 continuar gerando exatamente as mesmas maravilhas.
    #[serde(default)]
    pub v10_only: bool,
    pub rarity: f64,
    pub text: String,
}

pub fn catalog() -> &'static [WonderDef] {
    static CATALOG: OnceLock<Vec<WonderDef>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        ron::from_str(include_str!("../../assets/wonders/maravilhas.ron"))
            .expect("assets/wonders/maravilhas.ron parses")
    })
}

/// A placed wonder.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub center: DVec3,
    pub def: usize,
    pub key: u64,
    hash: u64,
    dry: bool,
    /// v10 planet: shapes may use their newer, more legible forms; v9 sites
    /// keep the frozen geometry.
    v10: bool,
}

impl Site {
    pub fn def(&self) -> &'static WonderDef {
        &catalog()[self.def]
    }

    /// Horizontal reach of the shape from its centre, metres.
    pub fn radius(&self) -> f64 {
        let d = self.def();
        match d.shape {
            Shape::TitanTree => 20.0 + self.titan_height() * 0.02,
            Shape::AbyssWell => 20.0,
            Shape::SkyIslands => d.size * 0.7,
            Shape::LeviathanBones => d.size * 0.5,
            Shape::Arch => d.size * 0.62,
            Shape::Spire => d.size * 0.30,
            // v10 ejecta rays run out to 2.2 bowl radii.
            Shape::Crater => d.size * if self.v10 { 1.12 } else { 0.66 },
            Shape::Geode => d.size * 0.9,
            Shape::ColossalTree => d.size * 0.45,
            Shape::Bones => d.size * 0.55,
            Shape::PetrifiedFall => d.size * 0.62,
            Shape::SpecialLake => d.size * 0.58,
            Shape::LavaTube => d.size * 0.5 + 14.0,
            Shape::Meteorite => d.size * 0.9,
            Shape::Fissure | Shape::Terraces | Shape::CrystalBeams => d.size * 0.65,
            _ => d.size * 0.56,
        }
    }

    /// Height of a TitanTree at this size: 150 m when small (fully visible
    /// in game), scaling to 4000 m at the largest size (spans many chunks
    /// vertically and loads as the player climbs).
    fn titan_height(&self) -> f64 {
        let d = self.def();
        150.0 + (d.size - 20.0) / 160.0 * 3850.0
    }

    /// Depth of an AbyssWell: 300 m when small, the whole planet radius
    /// (to the core) at the largest size.
    fn abyss_depth(&self) -> f64 {
        let d = self.def();
        let planet = self.center.length().max(1.0);
        let t = ((d.size - 20.0) / 160.0).clamp(0.0, 1.0);
        // Geometric: 300 m when small, the whole radius at the largest size.
        300.0 * (planet / 300.0).powf(t)
    }

    /// Length of the Leviathan bones: 260 m when small, 7000 m at max size.
    fn leviathan_length(&self) -> f64 {
        let d = self.def();
        260.0 + (d.size - 20.0) / 160.0 * 6740.0
    }

    fn top(&self) -> f64 {
        let d = self.def();
        match d.shape {
            Shape::TitanTree => self.titan_height(),
            Shape::AbyssWell => 14.0,
            Shape::SkyIslands => 40.0 + (d.size - 20.0) / 160.0 * 160.0 + 30.0,
            Shape::LeviathanBones => 30.0,
            Shape::Arch => d.size * 0.56,
            Shape::Spire => d.size * 1.08,
            Shape::Crater => d.size * 0.22,
            Shape::Dome | Shape::DomeCrater => d.size * 0.38,
            Shape::Columns => d.size * 0.32,
            Shape::Geode => d.size * 0.45,
            Shape::PillarField => d.size * 0.45,
            Shape::Mesa => d.size * 0.30,
            Shape::Rings | Shape::Terraces => 8.0,
            Shape::Fissure => 32.0,
            Shape::CrystalBeams => d.size * 0.7,
            Shape::Spheres => 14.0,
            Shape::Dune => d.size * 0.24,
            Shape::ColossalTree => d.size * 1.0,
            Shape::FungusField => 8.0 + d.size * 0.32,
            Shape::Bones => d.size * 0.26,
            Shape::Reef => 9.0,
            Shape::PetrifiedFall => d.size * 0.46,
            Shape::VentField => 9.0,
            Shape::SpecialLake => 4.0,
            Shape::Penitentes => 6.0 + d.size * 0.2,
            Shape::LavaTube => 4.0,
            Shape::Meteorite => d.size * 0.2,
        }
    }
}

struct World {
    class: super::biome::BiomeClass,
    biome_id: u16,
    subbiome: &'static str,
    living: bool,
    flesh: bool,
    gravity_g: f64,
    temperature_k: f64,
    airless: bool,
}

fn fits_family(def: &WonderDef, w: &World) -> bool {
    let family = def.families.iter().any(|f| f == "Any" || f == class_name(w.class));
    family
        && def.requires.iter().all(|r| match r.as_str() {
            "Living" => w.living,
            "Flesh" => w.flesh,
            "LowG" => w.gravity_g < 0.4,
            "Air" => !w.airless,
            "Cold" => w.temperature_k < 250.0,
            "Hot" => w.temperature_k > 350.0,
            _ => false,
        })
        // Flesh-world horror only grows on flesh worlds; nothing else does.
        && (w.flesh == def.requires.iter().any(|r| r == "Flesh") || !w.flesh)
}

fn fits(def: &WonderDef, w: &World) -> bool {
    fits_family(def, w)
        && (def.biomes.is_empty() || def.biomes.contains(&w.biome_id))
        && (def.subbiomes.is_empty() || def.subbiomes.iter().any(|s| s == w.subbiome))
}

#[cfg(test)]
const SUBBIOME_NAMES: [&str; 23] = [
    "Barren", "Meadow", "DryMeadow", "Woodland", "DenseForest", "Riparian", "Reedbed",
    "Rocky", "Upland", "CoastalGrove", "FernGrove", "Mangrove", "BorealWoodland",
    "IcePlateau", "Permafrost", "SnowCrystals", "SulfurCaldera", "ScoriaFields",
    "AshDunes", "BioluminescentPrairie", "SilicifiedGrove", "SaltFlat", "DuneSea",
];

fn subbiome_name(kind: super::ecology::SubBiome) -> &'static str {
    use super::ecology::SubBiome as S;
    match kind {
        S::Barren => "Barren",
        S::Meadow => "Meadow",
        S::DryMeadow => "DryMeadow",
        S::Woodland => "Woodland",
        S::DenseForest => "DenseForest",
        S::Riparian => "Riparian",
        S::Reedbed => "Reedbed",
        S::Rocky => "Rocky",
        S::Upland => "Upland",
        S::CoastalGrove => "CoastalGrove",
        S::FernGrove => "FernGrove",
        S::Mangrove => "Mangrove",
        S::BorealWoodland => "BorealWoodland",
        S::IcePlateau => "IcePlateau",
        S::Permafrost => "Permafrost",
        S::SnowCrystals => "SnowCrystals",
        S::SulfurCaldera => "SulfurCaldera",
        S::ScoriaFields => "ScoriaFields",
        S::AshDunes => "AshDunes",
        S::BioluminescentPrairie => "BioluminescentPrairie",
        S::SilicifiedGrove => "SilicifiedGrove",
        S::SaltFlat => "SaltFlat",
        S::DuneSea => "DuneSea",
    }
}

pub fn class_name(class: super::biome::BiomeClass) -> &'static str {
    use super::biome::BiomeClass as C;
    match class {
        C::HydrocarbonWorld => "HydrocarbonWorld",
        C::MetallicWorld => "MetallicWorld",
        C::OceanIceWorld => "OceanIceWorld",
        C::VolcanicWorld => "VolcanicWorld",
        C::CryoVolatileWorld => "CryoVolatileWorld",
        C::TidalLockedWorld => "TidalLockedWorld",
        C::HyperAridWorld => "HyperAridWorld",
        C::DenseAtmosphereWorld => "DenseAtmosphereWorld",
        C::RadiationWorld => "RadiationWorld",
        C::ExoticBiosphere => "ExoticBiosphere",
    }
}

/// The wonder in grid cell `(face, sx, sy)`, if any. Cached: every chunk
/// near a cell asks for it, and resolving it samples terrain and biome.
fn site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Site> {
    use std::{collections::HashMap, sync::Mutex};
    type Key = (u64, u64, usize, i64, i64);
    static CACHE: OnceLock<Mutex<HashMap<Key, Option<Site>>>> = OnceLock::new();
    let key = (generator.seed(), radius.to_bits(), face, sx, sy);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(hit) = cache.lock().ok().and_then(|c| c.get(&key).copied()) {
        return hit;
    }
    let found = resolve_site(generator, radius, grid, face, sx, sy);
    if let Ok(mut c) = cache.lock() {
        if c.len() > 4096 {
            c.clear();
        }
        c.insert(key, found);
    }
    found
}

fn resolve_site(generator: &PlanetGenerator, radius: f64, grid: Grid, face: usize, sx: i64, sy: i64) -> Option<Site> {
    let seed = generator.seed();
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let hash = spatial_seed(seed, 0x574f_4e44_4552, face as i64, sx, sy);
    if hash % 100 >= OCCUPANCY || !super::formation::structure_keep(seed, hash) {
        return None;
    }
    let span = (STEP - 2 * MARGIN).max(1) as f64;
    let a = sx * STEP + MARGIN + (unit_float(mix64(hash ^ 1)) * span) as i64;
    let b = sy * STEP + MARGIN + (unit_float(mix64(hash ^ 2)) * span) as i64;
    if a < MARGIN || b < MARGIN || a >= cells - MARGIN || b >= cells - MARGIN {
        return None;
    }
    let dir = grid.direction(face, a as f64 + 0.5, b as f64 + 0.5);
    let core = Vec3d::new(dir.x, dir.y, dir.z);
    if generator.liquid_over(core, radius).is_some() {
        return None;
    }
    let ground = generator.surface_radius(core, radius);
    let center = dir * ground;
    let (world, candidates) = kinds_at(generator, dir);
    let total: f64 = candidates.iter().map(|i| catalog()[*i].rarity).sum();
    if total <= 0.0 {
        return None;
    }
    let mut pick = unit_float(mix64(hash ^ 3)) * total;
    let mut chosen = *candidates.last()?;
    for i in &candidates {
        let w = catalog()[*i].rarity;
        if pick < w {
            chosen = *i;
            break;
        }
        pick -= w;
    }
    Some(Site {
        center,
        def: chosen,
        key: spatial_seed(seed, 0x4b45_59, face as i64, sx, sy),
        hash,
        dry: world.airless,
        v10: super::formation::v10(seed),
    })
}

/// The wonders (catalogue indices) that may stand on dry land at `dir`, and
/// the surroundings they were chosen for.
fn kinds_at(generator: &PlanetGenerator, dir: DVec3) -> (World, Vec<usize>) {
    let seed = generator.seed();
    let core = Vec3d::new(dir.x, dir.y, dir.z);
    let air = Planet::air_at(seed, dir);
    let biome = generator.biome_at(core);
    let region = super::ecology::region(seed, biome, core);
    let world = World {
        class: biome.class(),
        biome_id: biome.surface_id(),
        subbiome: subbiome_name(region.kind),
        living: super::ecology::biosphere(seed),
        flesh: super::formation::is_flesh_world(seed),
        gravity_g: super::planet_context::get(seed).map_or(1.0, |c| c.gravity_g),
        temperature_k: air.surface_temperature_k,
        airless: air.surface_pressure_pa < 600.0,
    };
    let mut candidates: Vec<usize> = catalog()
        .iter()
        .enumerate()
        .filter(|(_, d)| fits(d, &world) && (!d.v10_only || super::formation::v10(seed)))
        .map(|(i, _)| i)
        .collect();
    if candidates.is_empty() {
        // Biome/sub-biome pins must never empty a cell: fall back to family.
        candidates = catalog()
            .iter()
            .enumerate()
            .filter(|(_, d)| fits_family(d, &world) && (!d.v10_only || super::formation::v10(seed)))
            .map(|(i, _)| i)
            .collect();
    }
    (world, candidates)
}

/// Wonders still to be seen that may stand in surroundings like those at
/// `dir`, commonest first, and how many kinds live there in all.
pub fn missing_at(generator: &PlanetGenerator, dir: DVec3, seen: &[u16]) -> (Vec<&'static WonderDef>, usize) {
    if !super::formation::v9(generator.seed()) {
        return (Vec::new(), 0);
    }
    let (_, kinds) = kinds_at(generator, dir);
    let mut missing: Vec<_> = kinds.iter().map(|i| &catalog()[*i]).filter(|d| !seen.contains(&d.id)).collect();
    missing.sort_by(|a, b| b.rarity.total_cmp(&a.rarity).then(a.id.cmp(&b.id)));
    (missing, kinds.len())
}

fn sites_near(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: i64) -> Vec<Site> {
    if !super::formation::v9(generator.seed()) || radius <= 400.0 {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let g = grid.locate(near);
    let (sa, sb) = ((g.a as i64).div_euclid(STEP), (g.b as i64).div_euclid(STEP));
    let mut out = Vec::new();
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            if let Some(s) = site(generator, radius, grid, g.face, sx, sy) {
                out.push(s);
            }
        }
    }
    out
}

/// The nearest wonder within `max_m` metres of `near` (v9 worlds only).
pub fn nearest(generator: &PlanetGenerator, radius: f64, near: DVec3, max_m: f64) -> Option<Site> {
    sites_near(generator, radius, near, 1)
        .into_iter()
        .filter(|s| s.center.distance(near) <= max_m)
        .min_by(|a, b| a.center.distance(near).total_cmp(&b.center.distance(near)))
}

struct Frame {
    up: DVec3,
    axis: DVec3,
    cross: DVec3,
}

fn frame(site: &Site) -> Frame {
    let up = site.center.normalize();
    let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
    let east = reference.cross(up).normalize();
    let north = up.cross(east);
    let angle = unit_float(mix64(site.hash ^ 0x4158)) * std::f64::consts::TAU;
    let axis = east * angle.cos() + north * angle.sin();
    Frame { up, axis, cross: up.cross(axis) }
}

fn block(id: u16) -> Option<Voxel> {
    Some(Voxel { id, orientation: 0, state_data: 0 })
}

/// Bounding extent of a wonder in its local frame: a box (or capsule for
/// elongated shapes) instead of a sphere, so kilometre-long structures do
/// not force every chunk of a huge disk to evaluate them.
struct Extent {
    axis: f64,
    cross: f64,
    below: f64,
    above: f64,
}

impl Site {
    fn extent(&self) -> Extent {
        let d = self.def();
        let reach = self.radius();
        let circle = Extent { axis: reach, cross: reach, below: 60.0, above: self.top() + 30.0 };
        match d.shape {
            Shape::TitanTree => Extent {
                axis: reach,
                cross: reach,
                below: 80.0,
                above: self.titan_height() + 40.0,
            },
            Shape::AbyssWell => Extent {
                axis: 40.0,
                cross: 40.0,
                below: self.abyss_depth() + 160.0,
                above: 24.0,
            },
            Shape::SkyIslands => Extent {
                axis: d.size * 0.8,
                cross: d.size * 0.8,
                below: 60.0,
                above: self.top() + 30.0,
            },
            Shape::LeviathanBones => Extent {
                axis: self.leviathan_length() * 0.5 + 30.0,
                cross: d.size * 0.9,
                below: 80.0,
                above: d.size * 0.9,
            },
            _ => circle,
        }
    }
}

/// Surface cover blocks that belong on top, not in strata.
fn is_cover(id: u16) -> bool {
    matches!(id, 133 | 131 | 825 | 28)
}

impl Site {
    /// The voxel this wonder puts at `p`, or `None` to keep the terrain.
    pub fn voxel(&self, p: DVec3) -> Option<Voxel> {
        let d = self.def();
        let f = frame(self);
        let delta = p - self.center;
        let h = delta.dot(f.up);
        let x = delta.dot(f.axis);
        let z = delta.dot(f.cross);
        let dist = (x * x + z * z).sqrt();
        let r = d.size * 0.5;
        let band = |h: f64| (h / 4.0).floor() as i64 % 3 == 0;
        match d.shape {
            Shape::Arch => {
                let thick = (r * 0.17).max(3.0);
                let (inner, outer) = (r * 0.66, r);
                let ring = (x * x + h * h).sqrt();
                if z.abs() > thick * 1.4 || h < -8.0 || h > outer + 2.0 {
                    return None;
                }
                if h > 0.0 && ring < inner && z.abs() < thick * 1.4 {
                    return Some(Voxel::AIR);
                }
                let leg = h <= 0.0 && x.abs() >= inner && x.abs() <= outer;
                if z.abs() < thick && ((h > 0.0 && ring >= inner && ring <= outer) || leg) {
                    let id = if is_cover(d.accent) && h > 0.0 && ring > outer - 1.3 {
                        d.accent
                    } else if !is_cover(d.accent) && band(h) {
                        d.accent
                    } else {
                        d.main
                    };
                    return block(id);
                }
                None
            }
            Shape::Spire => {
                let height = d.size;
                if h < -6.0 || h > height * 1.08 || dist > r * 0.8 {
                    return None;
                }
                let angle = z.atan2(x);
                let wobble = 1.0 + 0.12 * (angle * 5.0 + h * 0.21).sin();
                let cap = h > height * 0.88;
                let width = if cap {
                    r * 0.55
                } else {
                    r * 0.38 * (1.0 - 0.45 * (h / height).clamp(0.0, 1.0))
                } * wobble;
                if dist < width.max(1.5) {
                    return block(if cap || (!is_cover(d.accent) && band(h * 0.7)) { d.accent } else { d.main });
                }
                None
            }
            Shape::Crater => {
                let q = dist / r;
                // v10: bright ejecta rays streak outwards, so the crater reads
                // from above and from the rim instead of as a flat brown disc.
                if self.v10 && (1.3..2.2).contains(&q) && (-1.0..=0.3).contains(&h) {
                    let a = z.atan2(x) / std::f64::consts::TAU * 11.0 + unit_float(self.hash) * 11.0;
                    let ray = (a - a.round()).abs() < 0.12 * (2.2 - q);
                    if ray {
                        return block(d.accent);
                    }
                }
                // Ejecta apron: a ring of the accent block thrown out of the bowl.
                if (1.25..1.5).contains(&q) && (-2.0..=0.3).contains(&h) {
                    let spray = unit_float(mix64(self.hash ^ ((x * 0.4).floor() as i64 as u64) << 20 ^ ((z * 0.4).floor() as i64 as u64)));
                    return if spray < 1.5 - q { block(d.accent) } else { None };
                }
                if q > 1.32 || h > r * 0.45 || h < -r * 0.5 {
                    return None;
                }
                let depth = r * 0.22;
                let bowl = if q < 1.0 { -depth * (1.0 - q * q) } else { 0.0 };
                let rim = if self.v10 { 0.21 } else { 0.13 } * r * (1.0 - ((q - 1.02) / 0.26).abs()).max(0.0);
                let peaked = d.size >= 120.0 || matches!(d.id, 52 | 87);
                let peak = if peaked { (r * 0.26 * (1.0 - q / 0.2)).max(0.0) } else { 0.0 };
                let ground = bowl + rim + peak;
                let level = -depth * 0.28;
                if h <= ground {
                    if h < ground - 4.0 {
                        return None;
                    }
                    let id = if peak > 0.0 && d.id == 87 { d.accent } else if q > 0.8 || h > ground - 1.0 { d.accent } else { d.main };
                    return block(id);
                }
                let liquid = d.liquid != 0 && !(self.dry && d.liquid != 273);
                if liquid && h <= level && q < 0.92 {
                    return Some(Voxel { id: d.liquid, orientation: 0, state_data: 0 });
                }
                if q < 1.0 {
                    return Some(Voxel::AIR);
                }
                None
            }
            Shape::PillarField => {
                if dist > r * 1.02 || h < -5.0 || h > d.size * 0.45 {
                    return None;
                }
                let mut best: Option<u16> = None;
                self.cells(x, z, 9.0, |cx, cz, u| {
                    let pr = 1.6 + u[1] * 2.4;
                    let falloff = 1.0 - ((cx * cx + cz * cz).sqrt() / r).powi(2) * 0.5;
                    let ph = r * 0.8 * (0.45 + 0.55 * u[2]) * falloff;
                    let lateral = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
                    if u[0] < 0.55 && h <= ph && lateral < pr * (1.0 - 0.35 * (h / ph).max(0.0)) {
                        best = Some(if h > ph * 0.85 || (!is_cover(d.accent) && band(h)) { d.accent } else { d.main });
                    }
                });
                best.and_then(block)
            }
            Shape::Mesa => {
                let height = r * 0.55;
                if h < -6.0 || h > height + 1.0 {
                    return None;
                }
                let level = (h.max(0.0) / 4.0).floor();
                let dd = ((x.abs().powi(4) + (z * 1.3).abs().powi(4)).powf(0.25)) / r;
                if dd >= 1.0 - 0.05 * level || h > height {
                    return None;
                }
                let id = if is_cover(d.accent) {
                    if h > height - 1.0 { d.accent } else { d.main }
                } else if level as i64 % 2 == 0 {
                    d.main
                } else {
                    d.accent
                };
                block(id)
            }
            Shape::Rings => {
                let q = dist / r;
                if q > 1.05 || h < -3.0 || h > 4.0 {
                    return None;
                }
                let idx = (q * 9.0).floor() as i64;
                let bump = if idx % 2 == 0 { 1.0 } else { 0.0 };
                if h <= bump {
                    return block(if idx % 2 == 0 { d.accent } else { d.main });
                }
                if q < 1.0 { Some(Voxel::AIR) } else { None }
            }
            Shape::Terraces => {
                let step = r * 0.4;
                let u = x + r;
                if u < 0.0 || u > 2.0 * r || h < -16.0 || h > 6.0 {
                    return None;
                }
                let k = (u / step).floor();
                let local = u - k * step;
                let floor = -k * 2.2;
                let width = r * 0.6 * (1.0 - 0.12 * k);
                if z.abs() > width + 1.5 {
                    return None;
                }
                let rim = local > step - 1.4 || z.abs() > width;
                let top = floor + if rim { 0.9 } else { 0.0 };
                if h <= top {
                    return if h > top - 4.0 { block(if rim { d.accent } else { d.main }) } else { None };
                }
                if !rim && d.liquid != 0 && !self.dry && h <= floor + 0.9 {
                    return Some(Voxel { id: d.liquid, orientation: 0, state_data: 0 });
                }
                if h < top + 5.0 { Some(Voxel::AIR) } else { None }
            }
            Shape::Fissure => {
                let half = d.size * 0.5;
                if x.abs() > half || h > 30.0 {
                    return None;
                }
                let t = 1.0 - (x / half).powi(2);
                let w = (2.5 + r * 0.06) * t.max(0.0).sqrt() + 1.0;
                let depth = d.size * 0.32 * t.max(0.15);
                if h < -depth - 2.0 {
                    return None;
                }
                if z.abs() < w {
                    if h <= -depth + 1.5 {
                        return if d.liquid != 0 && !(self.dry && d.liquid != 273) {
                            Some(Voxel { id: d.liquid, orientation: 0, state_data: 0 })
                        } else {
                            block(d.accent)
                        };
                    }
                    return Some(Voxel::AIR);
                }
                if z.abs() < w + 1.5 && h < if self.v10 { 2.5 } else { 1.0 } {
                    return block(d.accent);
                }
                // v10: a cairn at each mouth marks the crack from the plain.
                if self.v10 && h < 7.0 {
                    let mouth = half - 2.0;
                    if ((x.abs() - mouth).powi(2) + z * z).sqrt() < 1.6 - h * 0.12 {
                        return block(d.accent);
                    }
                }
                None
            }
            Shape::CrystalBeams => {
                if dist > d.size * 0.65 || h < -6.0 || h > d.size * 0.7 {
                    return None;
                }
                let n = 5 + (self.hash % 5) as usize;
                for i in 0..n {
                    let g = |k: u64| unit_float(mix64(self.hash ^ (i as u64) << 8 ^ k));
                    let az = g(1) * std::f64::consts::TAU;
                    let tilt = 0.30 + g(2) * 0.75;
                    let len = d.size * (0.35 + g(3) * 0.25);
                    let rb = (d.size * (0.035 + g(4) * 0.035)).max(1.2);
                    let horizontal = f.axis * az.cos() + f.cross * az.sin();
                    let dir = f.up * tilt.cos() + horizontal * tilt.sin();
                    let base = self.center + horizontal * (g(5) * r * 0.15) - f.up * 3.0;
                    let v = p - base;
                    let along = v.dot(dir);
                    if !(0.0..=len).contains(&along) {
                        continue;
                    }
                    let tip = ((along - len * 0.82) / (len * 0.18)).max(0.0);
                    let perp = (v - dir * along).length();
                    if perp < rb * (1.0 - tip) {
                        return block(if tip > 0.0 { d.accent } else { d.main });
                    }
                }
                None
            }
            Shape::Spheres => {
                if dist > r * 1.05 || h < -3.0 || h > 14.0 {
                    return None;
                }
                let mut best: Option<u16> = None;
                // Grade proporcional ao tamanho: com 11 m fixos uma nação
                // pequena tinha uma única esfera candidata (e metade delas
                // era descartada por u[0]), deixando o wonder vazio.
                let grid = (d.size * 0.22).clamp(4.0, 11.0);
                self.cells(x, z, grid, |cx, cz, u| {
                    let sr = (2.0 + u[1] * d.size * 0.04).min(6.5);
                    let v = (x - cx).powi(2) + (z - cz).powi(2) + (h - sr * 0.55).powi(2);
                    // The cell over the centre always grows one sphere: the
                    // random gate alone could leave the whole field empty.
                    let central = cx.abs() < 11.0 && cz.abs() < 11.0;
                    if (u[0] < 0.5 || central) && (cx * cx + cz * cz).sqrt() < r && v < sr * sr {
                        let belt = (h - sr * 0.55).abs() < 0.7;
                        best = Some(if belt { d.accent } else { d.main });
                    }
                });
                best.and_then(block)
            }
            Shape::Dune => {
                let height = d.size * 0.22;
                let cross = z / (r * 0.7);
                if h < -4.0 || h > height + 1.0 || (x / r).powi(2) + cross.powi(2) > 1.0 {
                    return None;
                }
                let crest = r * 0.25;
                let along = if x < crest {
                    1.0 - ((crest - x) / (r + crest)).powf(1.5)
                } else {
                    1.0 - ((x - crest) / (r * 0.4)).powi(2)
                };
                let top = height * along.max(0.0) * (1.0 - cross * cross);
                if h > top {
                    return None;
                }
                let ripple = h > top - 1.0 && (x / 3.0).floor() as i64 % 2 == 0;
                block(if ripple { d.accent } else { d.main })
            }
            Shape::Dome | Shape::DomeCrater => {
                let height = r * 0.72;
                let q = dist / r;
                if q > 1.05 || h < -6.0 || h > height + 1.0 {
                    return None;
                }
                let inside = q * q + (h.max(0.0) / height).powi(2) < 1.0;
                if d.shape == Shape::DomeCrater && q < 0.3 && h > height * 0.78 {
                    let liquid = d.liquid != 0 && !self.dry && h < height * 0.84;
                    return if liquid {
                        Some(Voxel { id: d.liquid, orientation: 0, state_data: 0 })
                    } else {
                        Some(Voxel::AIR)
                    };
                }
                if !inside {
                    return None;
                }
                let skin = q * q + (h.max(0.0) / height).powi(2) > 0.86;
                let id = if skin && (is_cover(d.accent) || band(h * 0.8)) { d.accent } else { d.main };
                block(id)
            }
            Shape::Columns => {
                let q = dist / r;
                if q > 1.0 || h < -6.0 || h > d.size * 0.4 {
                    return None;
                }
                // Hexagonal cells of ~2.6 m (axial coordinates, nearest centre).
                let size = 1.5;
                let qa = (x * (3.0_f64).sqrt() / 3.0 - z / 3.0) / size;
                let ra = (2.0 / 3.0 * z) / size;
                let (cq, cr) = hex_round(qa, ra);
                let cell = mix64(self.hash ^ ((cq as u64) << 20) ^ (cr as u64));
                let col_h = r * 0.62 * (1.0 - q.powf(1.4)).max(0.0) * (0.55 + 0.45 * unit_float(cell));
                if h > col_h {
                    return if h < col_h + 3.0 && q < 0.9 { Some(Voxel::AIR) } else { None };
                }
                let edge = (qa - cq as f64).abs().max((ra - cr as f64).abs()).max(((qa + ra) - (cq + cr) as f64).abs());
                let id = if is_cover(d.accent) && h > col_h - 1.0 {
                    d.accent
                } else if !is_cover(d.accent) && edge > 0.42 {
                    d.accent
                } else {
                    d.main
                };
                block(id)
            }
            Shape::ColossalTree => self.tree_voxel(&f, x, z, h, dist),
            Shape::FungusField => self.fungus_voxel(x, z, h),
            Shape::Bones => self.bones_voxel(x, z, h),
            Shape::Reef => self.reef_voxel(x, z, h, dist),
            Shape::PetrifiedFall => self.fall_voxel(x, z, h),
            Shape::VentField => self.vent_voxel(x, z, h, dist),
            Shape::SpecialLake => self.lake_voxel(x, z, h),
            Shape::Penitentes => self.penitent_voxel(x, z, h, dist),
            Shape::LavaTube => self.tube_voxel(x, z, h),
            Shape::Meteorite => self.meteor_voxel(x, z, h, dist),
            Shape::TitanTree => self.titan_tree_voxel(x, z, h),
            Shape::AbyssWell => self.abyss_well_voxel(x, z, h, dist),
            Shape::SkyIslands => self.sky_islands_voxel(x, z, h),
            Shape::LeviathanBones => self.leviathan_voxel(x, z, h),
            Shape::Geode => {
                // Half buried: the dome of the shell shows above ground and
                // a sloped corridor leads from the surface to the doorway.
                let c0 = self.center - f.up * (r * 0.30);
                let v = p - c0;
                let s = v.length();
                let along = v.dot(f.axis);
                let vertical = v.dot(f.up);
                let lateral = (v - f.axis * along - f.up * vertical).length();
                if along > r * 0.55 && along < r * 1.7 && lateral < 3.5 {
                    let floor = (r * 0.30) * ((along - r * 0.55) / (r * 1.15)).clamp(0.0, 1.0) - 1.0;
                    if vertical > floor && vertical < floor + 6.0 {
                        return Some(Voxel::AIR);
                    }
                }
                if s > r {
                    return None;
                }
                let dir = v / s.max(1e-6);
                // A doorway on one side so the cave can be entered.
                if dir.dot(f.axis) > 0.80 && dir.dot(f.up).abs() < 0.45 && s > r * 0.4 {
                    return Some(Voxel::AIR);
                }
                // Crystals point inward from random spots of the lining.
                let spot = mix64(self.hash ^ ((dir.x * 9.0).floor() as i64 as u64) << 20 ^ ((dir.y * 9.0).floor() as i64 as u64) << 10 ^ ((dir.z * 9.0).floor() as i64 as u64));
                let spike = if unit_float(spot) > 0.7 { r * 0.22 } else { 0.0 };
                if s < r - 3.0 - spike {
                    // Flat floor of crystal at the bottom third.
                    return if dir.dot(f.up) < -0.62 { block(d.accent) } else { Some(Voxel::AIR) };
                }
                if s < r - 1.8 {
                    return block(d.accent);
                }
                block(d.main)
            }
        }
    }
}

impl Site {
    /// Calls `visit(cx, cz, u)` for the jittered feature point of each grid
    /// cell around `(x, z)`; `u` are three per-cell random numbers.
    fn cells(&self, x: f64, z: f64, size: f64, mut visit: impl FnMut(f64, f64, [f64; 3])) {
        let (gx, gz) = ((x / size).floor() as i64, (z / size).floor() as i64);
        for i in gx - 1..=gx + 1 {
            for j in gz - 1..=gz + 1 {
                let h = mix64(self.hash ^ (i as u64) << 24 ^ (j as u64).wrapping_mul(0x9E37_79B9));
                let u = |k: u64| unit_float(mix64(h ^ k));
                let cx = (i as f64 + 0.2 + u(4) * 0.6) * size;
                let cz = (j as f64 + 0.2 + u(5) * 0.6) * size;
                visit(cx, cz, [u(1), u(2), u(3)]);
            }
        }
    }
}

/// One low-poly frustum of a distant wonder silhouette: a tapered column
/// from `base` along `axis` (unit), drawn in the far ring before the
/// wonder's chunks are resident.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub base: DVec3,
    pub axis: DVec3,
    pub length: f64,
    pub base_r: f64,
    pub top_r: f64,
    pub block: u16,
}

impl Site {
    /// Coarse silhouette of the shape for the far LOD. Flat shapes (rings,
    /// terraces, fissures, sphere fields) are left to the terrain shell.
    pub fn silhouette(&self) -> Vec<Part> {
        let d = self.def();
        let f = frame(self);
        let r = d.size * 0.5;
        let at = |x: f64, z: f64, h: f64| self.center + f.axis * x + f.cross * z + f.up * h;
        let column = |base: DVec3, length: f64, base_r: f64, top_r: f64, block: u16| Part {
            base,
            axis: f.up,
            length,
            base_r,
            top_r,
            block,
        };
        let solid_accent = if is_cover(d.accent) { d.main } else { d.accent };
        let mut out = Vec::new();
        // An ellipsoid cap of radius `rr` and height `hh` starting at `h0`.
        let dome = |out: &mut Vec<Part>, h0: f64, rr: f64, hh: f64, block: u16| {
            let cuts = [0.0, 0.4, 0.68, 0.87, 1.0];
            for w in cuts.windows(2) {
                let width = |t: f64| rr * (1.0 - t * t).max(0.0).sqrt();
                out.push(column(at(0.0, 0.0, h0 + w[0] * hh), (w[1] - w[0]) * hh, width(w[0]), width(w[1]).max(rr * 0.12), block));
            }
        };
        match d.shape {
            Shape::Arch => {
                let mid = r * 0.83;
                let thick = (r * 0.17).max(3.0);
                let segments = 9;
                let point = |k: usize| {
                    let t = std::f64::consts::PI * k as f64 / segments as f64;
                    at(mid * t.cos(), 0.0, mid * t.sin())
                };
                for k in 0..segments {
                    let (a, b) = (point(k), point(k + 1));
                    let span = b - a;
                    let len = span.length();
                    // Overlap the joints a little so the curve reads solid.
                    let axis = span / len;
                    out.push(Part { base: a - axis * thick * 0.4, axis, length: len + thick * 0.8, base_r: thick, top_r: thick, block: d.main });
                }
                for side in [-1.0, 1.0] {
                    out.push(column(at(side * mid, 0.0, -6.0), 6.0, thick * 1.1, thick, d.main));
                }
            }
            Shape::Spire => {
                let height = d.size;
                out.push(column(at(0.0, 0.0, -4.0), height * 0.88 + 4.0, r * 0.38, r * 0.38 * 0.6, d.main));
                out.push(column(at(0.0, 0.0, height * 0.88), height * 0.2, r * 0.55, r * 0.4, solid_accent));
            }
            Shape::Crater => {
                let segments = 12;
                for k in 0..segments {
                    let t = std::f64::consts::TAU * k as f64 / segments as f64;
                    let p = at(r * 1.02 * t.cos(), r * 1.02 * t.sin(), -2.0);
                    out.push(column(p, r * 0.13 + 2.0, r * 0.2, r * 0.05, solid_accent));
                }
                if d.size >= 120.0 || matches!(d.id, 52 | 87) {
                    out.push(column(at(0.0, 0.0, -r * 0.22), r * 0.48, r * 0.2, r * 0.03, if d.id == 87 { d.accent } else { d.main }));
                }
            }
            Shape::Dome | Shape::DomeCrater => dome(&mut out, -2.0, r, r * 0.72 + 2.0, d.main),
            Shape::Geode => {
                // Only the part of the shell above ground shows.
                let rr = r * (1.0 - 0.09_f64).sqrt();
                dome(&mut out, -1.0, rr, r * 0.70 + 1.0, d.main);
            }
            Shape::Columns => {
                out.push(column(at(0.0, 0.0, -3.0), r * 0.5 + 3.0, r * 0.95, r * 0.55, d.main));
            }
            Shape::Mesa => {
                let height = r * 0.55;
                let top = (1.0 - 0.05 * (height / 4.0).floor()).max(0.3);
                out.push(column(at(0.0, 0.0, -4.0), height + 4.0, r * 1.05, r * top, d.main));
            }
            Shape::PillarField => {
                let size = 9.0;
                let n = (r / size).ceil() as i64 + 1;
                for i in -n..=n {
                    for j in -n..=n {
                        let h = mix64(self.hash ^ (i as u64) << 24 ^ (j as u64).wrapping_mul(0x9E37_79B9));
                        let u = |k: u64| unit_float(mix64(h ^ k));
                        let (cx, cz) = ((i as f64 + 0.2 + u(4) * 0.6) * size, (j as f64 + 0.2 + u(5) * 0.6) * size);
                        let rad = (cx * cx + cz * cz).sqrt();
                        if u(1) >= 0.55 || rad > r {
                            continue;
                        }
                        let pr = 1.6 + u(2) * 2.4;
                        let falloff = 1.0 - (rad / r).powi(2) * 0.5;
                        let ph = r * 0.8 * (0.45 + 0.55 * u(3)) * falloff;
                        out.push(column(at(cx, cz, -3.0), ph + 3.0, pr, pr * 0.65, d.main));
                    }
                }
            }
            Shape::CrystalBeams => {
                let n = 5 + (self.hash % 5) as usize;
                for i in 0..n {
                    let g = |k: u64| unit_float(mix64(self.hash ^ (i as u64) << 8 ^ k));
                    let az = g(1) * std::f64::consts::TAU;
                    let tilt = 0.30 + g(2) * 0.75;
                    let len = d.size * (0.35 + g(3) * 0.25);
                    let rb = (d.size * (0.035 + g(4) * 0.035)).max(1.2);
                    let horizontal = f.axis * az.cos() + f.cross * az.sin();
                    let axis = f.up * tilt.cos() + horizontal * tilt.sin();
                    let base = self.center + horizontal * (g(5) * r * 0.15) - f.up * 3.0;
                    out.push(Part { base, axis, length: len * 0.82, base_r: rb, top_r: rb, block: d.main });
                    out.push(Part { base: base + axis * len * 0.82, axis, length: len * 0.18, base_r: rb, top_r: 0.2, block: d.accent });
                }
            }
            Shape::Dune => {
                let height = d.size * 0.22;
                out.push(column(at(r * 0.1, 0.0, -2.0), height + 2.0, r * 0.62, r * 0.12, d.main));
                for (x, s) in [(-r * 0.5, 0.42), (r * 0.5, 0.3)] {
                    out.push(column(at(x, 0.0, -2.0), height * s * 1.6 + 2.0, r * 0.45, r * 0.1, d.main));
                }
            }
            Shape::ColossalTree => {
                let height = d.size * 0.8;
                let trunk = (d.size * 0.06).max(2.5);
                out.push(column(at(0.0, 0.0, -4.0), height + 4.0, trunk * 1.8, trunk * 0.65, d.main));
                for (cx, cz, ch, cr) in self.crown() {
                    // `dome` builds on the axis; slide each crown into place.
                    let first = out.len();
                    dome(&mut out, ch - cr * 0.6, cr, cr * 1.3, d.accent);
                    for part in &mut out[first..] {
                        part.base += f.axis * cx + f.cross * cz;
                    }
                }
            }
            Shape::FungusField => {
                for (cx, cz, sh, sr, cr) in self.mushrooms() {
                    out.push(column(at(cx, cz, -2.0), sh + 2.0, sr, sr * 0.85, d.main));
                    out.push(column(at(cx, cz, sh - 1.0), cr * 0.5, cr, cr * 0.3, d.accent));
                }
            }
            Shape::Bones => {
                let (half, rr) = (d.size * 0.5, d.size * 0.21);
                for k in -3..=2 {
                    let xk = k as f64 * half * 0.2;
                    let r = rr * (1.0 - (xk / half).powi(2)).max(0.1).sqrt();
                    for side in [-1.0, 1.0] {
                        let (a, b) = (at(xk, side * r, 0.0), at(xk, side * r * 0.55, r * 0.85));
                        let axis = (b - a).normalize();
                        out.push(Part { base: a - f.up * 1.0, axis, length: (b - a).length() + 1.0, base_r: 1.0, top_r: 0.8, block: d.main });
                    }
                }
                out.push(Part { base: at(-half * 0.6, 0.0, rr * 0.8), axis: f.axis, length: half * 1.2, base_r: 1.1, top_r: 1.1, block: d.main });
                out.push(column(at(half * 0.82, 0.0, -1.0), rr * 0.9, rr * 0.55, rr * 0.35, d.main));
            }
            Shape::PetrifiedFall => {
                let (w, height) = (d.size * 0.3, d.size * 0.45);
                for k in -3..=3 {
                    let xk = k as f64 * w / 3.5;
                    let hk = height * (1.0 - (xk / w).powi(4)).max(0.1);
                    out.push(column(at(xk, -d.size * 0.08, -3.0), hk + 3.0, w * 0.32, w * 0.2, if k % 2 == 0 { d.accent } else { d.main }));
                }
            }
            Shape::Meteorite => {
                let br = d.size * 0.16;
                out.push(column(at(0.0, 0.0, -d.size * 0.09), br * 1.7, br, br * 0.55, d.main));
            }
            Shape::TitanTree => {
                // Hint only: the full 4 km trunk would dwarf the far ring.
                let height = self.titan_height().min(600.0);
                let trunk = (d.size * 0.085).max(4.0);
                out.push(column(at(0.0, 0.0, -4.0), height, trunk, trunk * 0.35, d.main));
                out.push(column(at(0.0, 0.0, height * 0.72), height * 0.30, d.size * 0.42, 1.5, d.accent));
            }
            Shape::SkyIslands => {
                for k in 0..5 {
                    let g = |s: u64| unit_float(mix64(self.hash ^ ((k as u64) << 9) ^ s));
                    let ix = (g(1) - 0.5) * d.size;
                    let iz = (g(2) - 0.5) * d.size;
                    let ih = 50.0 + g(3) * (40.0 + (d.size - 20.0) / 160.0 * 160.0);
                    let r = d.size * (0.12 + g(4) * 0.08);
                    out.push(column(at(ix, iz, ih - r * 0.2), r * 0.4, r, r * 0.25, d.main));
                }
            }
            Shape::LeviathanBones => {
                let half = self.leviathan_length() * 0.5;
                out.push(Part { base: at(-half, 0.0, 2.0), axis: f.axis, length: self.leviathan_length(), base_r: d.size * 0.10, top_r: d.size * 0.03, block: d.main });
                for k in -3_i32..=3 {
                    let xk = f64::from(k) * half / 3.2;
                    let rr = d.size * (0.30 - f64::from(k.abs()) * 0.03).max(0.06);
                    out.push(Part { base: at(xk, 0.0, 2.0), axis: f.up, length: rr, base_r: 1.6, top_r: 0.8, block: d.accent });
                }
            }
            Shape::Rings
            | Shape::Terraces
            | Shape::Fissure
            | Shape::Spheres
            | Shape::Reef
            | Shape::VentField
            | Shape::SpecialLake
            | Shape::Penitentes
            | Shape::LavaTube
            | Shape::AbyssWell => {}
        }
        out
    }

    /// Titanic tree: a 150 m to 4 km trunk with a spiral sway, buttress
    /// roots and sixteen overlapping canopy tiers. Only the chunks around
    /// the player stream, so the giant version is climbed piece by piece.
    fn titan_tree_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let height = self.titan_height();
        if h < -4.0 || h > height * 1.02 {
            return None;
        }
        let t = (h / height).clamp(0.0, 1.0);
        let sway = t * t * d.size * 0.35;
        let ang = t * std::f64::consts::TAU * 1.6 + (self.hash & 255) as f64 * 0.0245;
        let (cx, cz) = (ang.cos() * sway, ang.sin() * sway);
        let (dx, dz) = (x - cx, z - cz);
        let rr = dx.same_hypot(dz);
        let trunk = (d.size * 0.085) * (1.0 - 0.86 * t).max(0.08) + 0.9;
        if rr < trunk {
            return block(if t > 0.92 { d.accent } else { d.main });
        }
        // Buttress roots: six fins up to 30 m tall.
        if h < 30.0 {
            let rot = (self.hash & 255) as f64 * 0.0245;
            let pa = (dz.atan2(dx) - rot).rem_euclid(std::f64::consts::FRAC_PI_3);
            let off = pa.min(std::f64::consts::FRAC_PI_3 - pa);
            if off < 0.30 && rr < trunk + (30.0 - h) * 0.9 {
                return block(d.main);
            }
        }
        // Canopy: overlapping flattened ellipsoids, thinner at the rim.
        let tiers = 16;
        for k in 0..tiers {
            let f = k as f64 / (tiers - 1) as f64;
            let th = height * (0.30 + 0.68 * f);
            let jitter = unit_float(mix64(self.hash ^ ((k as u64) << 8))) * 0.2 + 0.9;
            let tr = d.size * 0.55 * (1.0 - 0.6 * f) * jitter;
            let vr = height * 0.05;
            let q = (x / tr).powi(2) + (z / tr).powi(2) + ((h - th) / vr).powi(2);
            if q < 1.0 {
                if q > 0.5 && self.noise(x, z, h, 3.0, 0x7469_7461) < 0.42 {
                    return None;
                }
                let id = if self.noise(x, z, h, 7.0, 0x6c65_6166) > 0.86 {
                    d.main
                } else {
                    d.accent
                };
                return block(id);
            }
        }
        None
    }

    /// Abyss well: a shaft from the surface down to the planet core (at the
    /// largest size), lined in stone, with a helical stair, side galleries
    /// every 500 m and a glowing chamber at the bottom.
    fn abyss_well_voxel(&self, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let depth = self.abyss_depth();
        if h > 12.0 || h < -depth - 140.0 {
            return None;
        }
        // Rim and balustrade at the surface.
        if h > -2.0 {
            if dist < 6.0 {
                return Some(Voxel::AIR);
            }
            if dist < 7.5 {
                return block(d.main);
            }
            if h > 5.0 && (11.0..13.0).contains(&dist) {
                return block(d.accent);
            }
            return None;
        }
        // Core chamber: a lit dome at the planet centre.
        let to_core = h + depth;
        if to_core > -140.0 {
            let q = (dist / 100.0).powi(2) + (to_core / 100.0).powi(2);
            if q < 1.0 {
                if to_core < 8.0 {
                    return block(if d.liquid != 0 { d.liquid } else { 273 });
                }
                return Some(Voxel::AIR);
            }
            if q < 1.35 {
                return block(d.accent);
            }
        }
        let shaft = 5.5;
        let ang = z.atan2(x);
        // Helical stair: one turn every 40 m, walkable slope.
        if (shaft..=shaft + 4.0).contains(&dist) {
            let turn = (ang - h * 0.157).rem_euclid(std::f64::consts::TAU);
            if turn < 1.0 {
                return block(d.main);
            }
        }
        if dist < shaft {
            return Some(Voxel::AIR);
        }
        // Lined wall.
        if dist < shaft + 2.5 {
            return block(if (h / 4.0).floor() as i64 % 4 == 0 { d.accent } else { d.main });
        }
        // Side galleries every 500 m, with a doorway from the shaft.
        let level = 500.0;
        let local = h - (h / level).floor() * level;
        if local > -5.0 && local < 5.0 && dist > 8.0 && dist < 46.0 {
            if local > -3.5 && local < 3.5 {
                return Some(Voxel::AIR);
            }
            if local <= -3.5 && local > -5.0 {
                return block(d.main);
            }
            if local >= 3.5 && local < 5.0 {
                return block(d.accent);
            }
        }
        None
    }

    /// Floating islands: bowls of rock with a turf cap, hanging roots and a
    /// waterfall, kept within reach of the surface so they stream normally.
    fn sky_islands_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let span = 40.0 + (d.size - 20.0) / 160.0 * 160.0;
        if h < -30.0 || h > span + 45.0 {
            return None;
        }
        for k in 0..5 {
            let g = |s: u64| unit_float(mix64(self.hash ^ ((k as u64) << 9) ^ s));
            let ix = (g(1) - 0.5) * d.size * 1.1;
            let iz = (g(2) - 0.5) * d.size * 1.1;
            let ih = 50.0 + g(3) * span;
            let r = d.size * (0.12 + g(4) * 0.08);
            let (dx, dz, dh) = (x - ix, z - iz, h - ih);
            let q = (dx * dx + dz * dz) / (r * r) + (dh / (r * 0.5)).powi(2);
            if q < 1.0 {
                if dh > -r * 0.10 {
                    return block(d.accent);
                }
                if dh > -r * 0.45 {
                    return block(d.main);
                }
                if self.noise(x, z, h, 6.0, 0x6973_6c65) > 0.75 {
                    return block(d.main);
                }
            }
            if k == 0 && d.liquid != 0 {
                let rim = (dx * dx + dz * dz).sqrt();
                if (rim - r * 0.85).abs() < 1.5 && dh < 0.0 && h > 0.0 {
                    return block(d.liquid);
                }
            }
        }
        None
    }

    /// Leviathan skeleton: skull, spine of vertebrae and rib hoops along a
    /// 260 m to 7 km body, with some ribs broken.
    fn leviathan_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let half = self.leviathan_length() * 0.5;
        if x.abs() > half + 30.0 || h < -60.0 || h > d.size * 1.1 {
            return None;
        }
        let t = (x / half).clamp(-1.0, 1.0);
        let spine = 8.0 + (1.0 - t * t) * d.size * 0.35;
        // Skull at the head end.
        if t < -0.90 {
            let sx = x + half;
            let q = (sx / (d.size * 0.55)).powi(2)
                + (z / (d.size * 0.35)).powi(2)
                + ((h - spine) / (d.size * 0.35)).powi(2);
            if q < 1.0 {
                if q > 0.45 && self.noise(x, z, h, 4.0, 0x534b_554c) > 0.68 {
                    return Some(Voxel::AIR);
                }
                if h < spine - d.size * 0.15 {
                    return Some(Voxel::AIR);
                }
                return block(d.main);
            }
        }
        // Vertebrae every ~15 m.
        let spacing = 15.0;
        let k = (x / spacing).round();
        let along = (x - k * spacing).abs();
        if along < 5.0 && (h - spine).abs() < 5.0 && z.abs() < 5.0 {
            return block(d.main);
        }
        // Ribs: hoops from the spine, longest near the chest.
        if along < 3.0 {
            let g = unit_float(mix64(self.hash ^ ((k as u64) << 7)));
            if g > 0.08 {
                let reach = d.size * 0.45 * (0.45 + 0.55 * (1.0 - t.abs())) * (0.8 + g * 0.3);
                let q = (z / reach).powi(2) + ((h - spine) / reach).powi(2);
                if q > 0.72 && q < 1.0 && h > spine - 2.0 {
                    return block(d.accent);
                }
            }
        }
        None
    }
}

/// Headless smoke report for `--wonder-report [id]`: samples every wonder
/// (or one id) in its own frame and counts solid/liquid voxels, so a shape
/// that builds nothing is visible without the test harness.
pub fn report(which: Option<u16>) -> Vec<String> {
    let mut out = Vec::new();
    let (mut total, mut vazias) = (0usize, 0usize);
    for (i, d) in catalog().iter().enumerate() {
        if which.is_some_and(|w| w != d.id) {
            continue;
        }
        let site = Site {
            center: DVec3::Z * 6_000_000.0,
            def: i,
            key: 1,
            hash: mix64(u64::from(d.id) ^ 0x5245_504f),
            dry: false,
            v10: true,
        };
        let f = frame(&site);
        let e = site.extent();
        let (mut solid, mut liquid, mut samples) = (0usize, 0usize, 0usize);
        let mut probe = |x: f64, z: f64, h: f64| {
            let p = site.center + f.axis * x + f.cross * z + f.up * h;
            match site.voxel(p) {
                Some(v) if v.is_solid() => solid += 1,
                Some(v) if v.is_liquid() => liquid += 1,
                _ => {}
            }
            samples += 1;
        };
        let offsets = [
            (0.0, 0.0),
            (6.0, 0.0),
            (-6.0, 0.0),
            (0.0, 6.0),
            (0.0, -6.0),
            (6.0, 6.0),
            (-6.0, 6.0),
            (6.0, -6.0),
            (-6.0, -6.0),
            (12.0, 0.0),
            (-12.0, 0.0),
            (0.0, 12.0),
            (0.0, -12.0),
            (e.axis * 0.5, 0.0),
            (-e.axis * 0.5, 0.0),
            (e.axis * 0.9, 0.0),
            (-e.axis * 0.9, 0.0),
            (0.0, e.cross * 0.5),
            (0.0, -e.cross * 0.5),
        ];
        for s in 0..=48 {
            let h = -e.below + (e.below + e.above) * s as f64 / 48.0;
            for (x, z) in offsets {
                probe(x, z, h);
            }
        }
        // Dense grid for compact shapes (islands, geodes, fields).
        if e.axis.max(e.cross).max(e.above) < 400.0 {
            let n = 14;
            for a in 0..=n {
                for b in 0..=n {
                    for c in 0..=n {
                        let x = e.axis * (a as f64 / n as f64 * 2.0 - 1.0);
                        let z = e.cross * (b as f64 / n as f64 * 2.0 - 1.0);
                        let h = e.above * (c as f64 / n as f64)
                            - e.below * (1.0 - c as f64 / n as f64);
                        probe(x, z, h);
                    }
                }
            }
        }
        total += 1;
        if solid == 0 && liquid == 0 {
            vazias += 1;
        }
        out.push(format!(
            "{:<4} {:<42} {:?}: solid {solid}, liquid {liquid}, {samples} samples",
            d.id, d.name, d.shape
        ));
    }
    let maravilhas = if total == 1 { "1 maravilha amostrada".to_string() } else { format!("{total} maravilhas amostradas") };
    let vazias_txt = if vazias == 1 { "1 vazia".to_string() } else { format!("{vazias} vazias") };
    out.push(format!("resumo: {maravilhas}, {vazias_txt} (solid 0 e liquid 0)"));
    out
}

/// Every wonder within `reach_m` of `near`, for the far LOD (v9 only).
pub fn sites_within(generator: &PlanetGenerator, radius: f64, near: DVec3, reach_m: f64) -> Vec<Site> {
    let cells = (reach_m / STEP as f64).ceil() as i64 + 1;
    sites_near(generator, radius, near, cells)
        .into_iter()
        .filter(|s| s.center.distance(near) <= reach_m + s.radius())
        .collect()
}

/// Phase 3 shapes: life and remains (trees, fungi, bones, reefs, petrified
/// flows). Local frame: `x` along the site axis, `z` across, `h` up.
impl Site {
    fn noise(&self, x: f64, z: f64, h: f64, cell: f64, salt: u64) -> f64 {
        let (i, j, k) = ((x / cell).floor() as i64, (z / cell).floor() as i64, (h / cell).floor() as i64);
        unit_float(mix64(self.hash ^ salt ^ (i as u64).wrapping_mul(0x9E37_79B9) ^ (j as u64) << 21 ^ (k as u64) << 42))
    }

    /// Leaf crowns of a colossal tree: (x, z, centre height, radius).
    fn crown(&self) -> Vec<(f64, f64, f64, f64)> {
        let d = self.def();
        let height = d.size * 0.8;
        let n = 4 + (self.hash % 3) as usize;
        let mut out = vec![(0.0, 0.0, height, d.size * 0.17)];
        for i in 0..n {
            let g = |k: u64| unit_float(mix64(self.hash ^ (i as u64) << 12 ^ k ^ 0x7445));
            let a = (i as f64 + g(1) * 0.6) / n as f64 * std::f64::consts::TAU;
            let reach = d.size * (0.22 + g(2) * 0.12);
            let ch = height * (0.62 + g(3) * 0.25);
            out.push((reach * a.cos(), reach * a.sin(), ch, d.size * (0.10 + g(4) * 0.05)));
        }
        out
    }

    fn tree_voxel(&self, _f: &Frame, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let height = d.size * 0.8;
        let trunk = (d.size * 0.06).max(2.5);
        if h < -6.0 || h > height + d.size * 0.3 || dist > d.size * 0.5 {
            return None;
        }
        // Buttress roots: a flared base with five fins.
        let low = height * 0.16;
        let angle = z.atan2(x);
        let fin = (5.0 * angle + (self.hash % 7) as f64).cos();
        let flare = if h < low {
            let t = 1.0 - h.max(-2.0) / low;
            1.0 + 1.4 * t * t + if fin > 0.85 { 1.6 * t } else { 0.0 }
        } else {
            1.0
        };
        let r = trunk * (1.0 - 0.38 * (h / height).clamp(0.0, 1.0)) * flare;
        let hollow = matches!(d.id, 201 | 210 | 301) || (self.hash >> 9) % 4 == 0;
        if h <= height && dist < r {
            if hollow && h > 0.0 && h < height * 0.7 && dist < r - 1.6 {
                return Some(Voxel::AIR);
            }
            // A doorway into hollow trunks, on the site axis.
            if hollow && x > 0.0 && z.abs() < 1.4 && (0.0..4.5).contains(&h) {
                return Some(Voxel::AIR);
            }
            // Ring-like bands of the accent on amber / crystal trees.
            let band = !is_cover(d.accent) && ((h / 3.0).floor() as i64) % 5 == 0 && dist > r - 1.0;
            return block(if band { d.accent } else { d.main });
        }
        // Branches from the trunk to every crown.
        let thick = (trunk * 0.32).max(1.0);
        for (cx, cz, ch, _) in self.crown().into_iter().skip(1) {
            let from = glam::DVec3::new(0.0, ch - d.size * 0.12, 0.0);
            let to = glam::DVec3::new(cx, ch, cz);
            let p = glam::DVec3::new(x, h, z);
            let seg = to - from;
            let t = ((p - from).dot(seg) / seg.length_squared()).clamp(0.0, 1.0);
            if (p - (from + seg * t)).length() < thick * (1.0 - 0.5 * t) {
                return block(d.main);
            }
        }
        // Leafy crowns, broken up by noise so they read as foliage.
        for (cx, cz, ch, cr) in self.crown() {
            let q = ((x - cx).powi(2) + (z - cz).powi(2) + ((h - ch) * 1.5).powi(2)).sqrt() / cr;
            if q < 1.0 && self.noise(x, z, h, 2.0, 0x4C45) > 0.22 + 0.5 * q * q {
                return block(d.accent);
            }
        }
        None
    }

    /// Giant mushrooms: (x, z, stalk height, stalk radius, cap radius).
    fn mushrooms(&self) -> Vec<(f64, f64, f64, f64, f64)> {
        let d = self.def();
        let r = d.size * 0.5;
        let ring = matches!(d.id, 4 | 128);
        let size = 13.0;
        let n = (r / size).ceil() as i64 + 1;
        let mut out = Vec::new();
        for i in -n..=n {
            for j in -n..=n {
                let hh = mix64(self.hash ^ (i as u64) << 24 ^ (j as u64).wrapping_mul(0x9E37_79B9) ^ 0x4655);
                let u = |k: u64| unit_float(mix64(hh ^ k));
                let (cx, cz) = ((i as f64 + 0.2 + u(4) * 0.6) * size, (j as f64 + 0.2 + u(5) * 0.6) * size);
                let q = (cx * cx + cz * cz).sqrt() / r;
                let keep = if ring { (0.7..1.0).contains(&q) } else { q < 1.0 && u(1) < 0.6 };
                if !keep {
                    continue;
                }
                let sh = 6.0 + d.size * 0.18 * (0.4 + 0.6 * u(2)) * (1.0 - 0.4 * q);
                let sr = 1.2 + u(3) * 1.4;
                out.push((cx, cz, sh, sr, sr * 2.4 + 2.5));
            }
        }
        out
    }

    fn fungus_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        if h < -3.0 || h > self.top() + 2.0 || (x * x + z * z).sqrt() > d.size * 0.6 {
            return None;
        }
        for (cx, cz, sh, sr, cr) in self.mushrooms() {
            let lateral = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            if lateral > cr + 0.5 {
                continue;
            }
            if h <= sh && lateral < sr * (1.0 + 0.3 * (1.0 - h.max(0.0) / sh)) {
                return block(d.main);
            }
            // Cap: a flattened dome shell over the stalk top.
            let rise = (h - (sh - 1.0)) / (cr * 0.5);
            if (0.0..1.0).contains(&rise) && lateral < cr * (1.0 - rise * rise).sqrt() {
                let spots = !is_cover(d.accent) && self.noise(x, z, h, 1.6, 0x5350) > 0.86;
                return block(if spots { d.main } else { d.accent });
            }
        }
        None
    }

    fn bones_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let (half, rr) = (d.size * 0.5, d.size * 0.21);
        if x.abs() > half * 1.05 || z.abs() > rr * 1.6 || h < -3.0 || h > rr * 1.25 {
            return None;
        }
        // Spine: an arch along the axis.
        let spine = rr * 0.85 * (1.0 - (x / half).powi(2)).max(0.0) + 0.8;
        if x.abs() < half * 0.8 && z.abs() < 1.1 && (h - spine).abs() < 1.1 {
            return block(d.main);
        }
        // Ribs every 4.5 m; a few broken off.
        let k = (x / 4.5).round();
        let xk = k * 4.5;
        if (x - xk).abs() < 0.8 && xk > -half * 0.75 && xk < half * 0.55 {
            let intact = mix64(self.hash ^ (k as i64 as u64) ^ 0x5249) % 5 != 0;
            let r = rr * (1.0 - (xk / half).powi(2)).max(0.0).sqrt();
            let ring = (z * z + (h * 1.05).powi(2)).sqrt();
            if intact && h > -1.0 && (ring - r).abs() < 0.85 && !(h > spine - 0.5 && z.abs() < 1.0) {
                return block(d.main);
            }
        }
        // Skull at the front: a thick ellipsoid shell with eye sockets.
        let sk = glam::DVec3::new((x - half * 0.82) / (half * 0.16), (h - rr * 0.45) / (rr * 0.55), z / (rr * 0.5));
        let q = sk.length();
        if q < 1.0 && q > 0.62 {
            let socket = sk.x > 0.2 && sk.y > 0.1 && sk.z.abs() > 0.25 && sk.z.abs() < 0.75;
            return if socket { None } else { block(d.main) };
        }
        // A pool of the accent (tar, amber, glass shards) under the bones.
        if d.accent != d.main && (-1.0..=0.0).contains(&h) && (x / half).powi(2) + (z / (rr * 1.5)).powi(2) < 0.9 {
            return block(d.accent);
        }
        None
    }

    fn reef_voxel(&self, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let r = d.size * 0.5;
        let atoll = matches!(d.id, 25 | 140 | 207 | 244);
        if dist > r * 1.05 || h < -3.0 || h > 9.0 {
            return None;
        }
        if atoll && dist < r * 0.6 {
            return None;
        }
        let mut best = None;
        self.cells(x, z, 6.0, |cx, cz, u| {
            if best.is_some() || u[0] > 0.7 || (cx * cx + cz * cz).sqrt() > r {
                return;
            }
            let lateral = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            if u[1] < 0.72 {
                // Stromatolite: banded column with a rounded (or conical) top.
                let cr = 1.2 + u[2] * 1.8;
                let ch = 2.0 + u[2] * 4.5;
                let cone = matches!(d.id, 245);
                let width = if cone {
                    cr * (1.0 - (h / ch).clamp(0.0, 1.0))
                } else if h > ch - cr * 0.6 {
                    cr * (1.0 - ((h - (ch - cr * 0.6)) / (cr * 0.6)).powi(2)).max(0.0).sqrt()
                } else {
                    cr
                };
                if h <= ch && lateral < width.max(0.4) {
                    let band = ((h / 0.8).floor() as i64) % 2 == 0;
                    best = Some(if band || is_cover(d.accent) { d.main } else { d.accent });
                }
            } else {
                // Giant shell: a ribbed half-dome lying on the ground.
                let sr = 2.5 + u[2] * 2.5;
                let q = (lateral.powi(2) + (h * 1.6).powi(2)).sqrt();
                if q < sr && h > -0.5 {
                    let rib = ((z - cz).atan2(x - cx) * 6.0).sin() > 0.55;
                    best = Some(if rib && !is_cover(d.accent) { d.accent } else { d.main });
                }
            }
        });
        best.and_then(block)
    }

    fn fall_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let (w, height) = (d.size * 0.3, d.size * 0.45);
        if x.abs() > w * 1.05 || h < -4.0 || h > height + 1.0 || z < -d.size * 0.4 || z > d.size * 0.4 {
            return None;
        }
        let crest = height * (1.0 - (x / w).powi(4)).max(0.0);
        if h > crest {
            return None;
        }
        // The cliff behind the flow.
        if z < 0.0 {
            return block(d.main);
        }
        // The petrified curtain: lobes that bulge out toward the bottom.
        // Lobes swell toward the foot like frozen cascades over a ledge.
        let lobe = 0.7 + 0.3 * (x * 0.45 + (self.hash % 11) as f64).sin();
        let bulge = ((crest - h).max(0.0) / height).sqrt() * height * 0.42 * lobe
            + 0.9 * (x * 1.7 + h * 0.3).sin();
        if z <= bulge.max(0.6) {
            return block(d.accent);
        }
        // A low fan of rims at the foot.
        let foot = height * 0.42;
        if z < foot + d.size * 0.12 && h <= 1.0 - (z - foot).max(0.0) * 0.08 && h > -3.0 {
            return block(if ((z / 2.5).floor() as i64) % 2 == 0 { d.accent } else { d.main });
        }
        None
    }
}

/// Phase 4 shapes: water, fire and ice.
impl Site {
    /// The site's liquid, unless the air is too thin to hold it (lava stays).
    fn liquid_here(&self) -> Option<Voxel> {
        let d = self.def();
        (d.liquid != 0 && !(self.dry && d.liquid != 273)).then_some(Voxel { id: d.liquid, orientation: 0, state_data: 0 })
    }

    /// Geysers, fumaroles and mud pots: low crusted cones with a vent.
    fn vent_voxel(&self, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let r = d.size * 0.5;
        if dist > r * 1.15 || h < -6.0 || h > 9.0 {
            return None;
        }
        let liquid = self.liquid_here();
        let mut best: Option<Voxel> = None;
        self.cells(x, z, 9.0, |cx, cz, u| {
            if best.is_some() || u[0] > 0.65 || (cx * cx + cz * cz).sqrt() > r {
                return;
            }
            let lateral = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
            let (cr, ch) = (2.5 + u[1] * 3.5, 1.5 + u[2] * 4.0);
            if lateral < 0.9 + u[2] * 0.5 && h > -5.0 && h <= ch + 0.5 {
                // The vent: liquid below the lip, open above.
                best = Some(match liquid {
                    Some(v) if h <= ch - 1.2 => v,
                    _ => Voxel::AIR,
                });
                return;
            }
            if (-2.0..=ch).contains(&h) && lateral < cr * (1.0 - h.max(0.0) / ch) {
                let crust = h > ch - 1.0 || lateral > cr * (1.0 - h.max(0.0) / ch) - 0.8;
                best = Some(Voxel { id: if crust { d.accent } else { d.main }, orientation: 0, state_data: 0 });
            } else if (-1.0..=0.2).contains(&h) && lateral < cr * 1.7 {
                // Mineral stain spreading from each vent.
                best = Some(Voxel { id: d.accent, orientation: 0, state_data: 0 });
            }
        });
        best
    }

    /// Special lakes: a lobed basin of the site's liquid with floating crust
    /// (lava rafts, ice pancakes, salt plates); dry ones are polygon flats.
    fn lake_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let r = d.size * 0.5;
        let a = z.atan2(x);
        let lobe = 0.86 + 0.14 * (3.0 * a + (self.hash % 13) as f64).sin();
        let q = ((x / r).powi(2) + (z / (r * 0.78)).powi(2)).sqrt() / lobe;
        if q > 1.14 || h < -10.0 || h > 4.0 {
            return None;
        }
        let depth = (d.size * 0.05).clamp(2.0, 6.0);
        if q >= 1.0 {
            // Shore ring of the accent (salt crust, sinter, frozen rim).
            return ((-2.0..=0.6).contains(&h)).then(|| Voxel { id: d.accent, orientation: 0, state_data: 0 });
        }
        let floor = -depth * (1.0 - q * q);
        if h <= floor {
            return (h > floor - 3.0).then(|| Voxel { id: d.main, orientation: 0, state_data: 0 });
        }
        match self.liquid_here() {
            Some(liquid) => {
                if h <= -0.5 {
                    // Rafts on the surface: crusts, ice pancakes, salt plates.
                    if h > -1.5 && d.accent != d.main && self.noise(x, z, 0.0, 5.0, 0x5241) > 0.8 {
                        return Some(Voxel { id: d.accent, orientation: 0, state_data: 0 });
                    }
                    return Some(liquid);
                }
                Some(Voxel::AIR)
            }
            None => {
                // Dry or frozen: a flat sheet with raised polygon cracks.
                let size = 6.0;
                let (qa, ra) = ((x * (3.0_f64).sqrt() / 3.0 - z / 3.0) / size, (2.0 / 3.0 * z) / size);
                let (cq, cr) = hex_round(qa, ra);
                let edge = (qa - cq as f64).abs().max((ra - cr as f64).abs()).max(((qa + ra) - (cq + cr) as f64).abs());
                if h <= 0.0 {
                    return Some(Voxel { id: if edge > 0.44 { d.accent } else { d.main }, orientation: 0, state_data: 0 });
                }
                if h <= 0.7 && edge > 0.44 {
                    return Some(Voxel { id: d.accent, orientation: 0, state_data: 0 });
                }
                Some(Voxel::AIR)
            }
        }
    }

    /// Penitentes: a dense field of leaning ice blades; id 186 builds the
    /// hollow fumarole ice towers instead.
    fn penitent_voxel(&self, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let r = d.size * 0.5;
        if dist > r * 1.05 || h < -2.0 || h > self.top() + 1.0 {
            return None;
        }
        let towers = d.id == 186;
        let cell = if towers { 9.0 } else { 2.4 };
        let mut best = None;
        self.cells(x, z, cell, |cx, cz, u| {
            if best.is_some() || u[0] > if towers { 0.55 } else { 0.85 } {
                return;
            }
            let q = (cx * cx + cz * cz).sqrt() / r;
            if q > 1.0 {
                return;
            }
            if towers {
                let (tr, th) = (2.0 + u[1] * 1.6, (6.0 + u[2] * 12.0) * (1.0 - 0.4 * q));
                let lateral = ((x - cx).powi(2) + (z - cz).powi(2)).sqrt();
                let w = tr * (1.0 - 0.35 * (h / th).clamp(0.0, 1.0));
                if h <= th && lateral < w {
                    best = Some(if lateral < w - 1.2 && h > 0.5 {
                        Voxel::AIR
                    } else if h > th - 1.0 {
                        Voxel { id: d.accent, orientation: 0, state_data: 0 }
                    } else {
                        Voxel { id: d.main, orientation: 0, state_data: 0 }
                    });
                }
                return;
            }
            let bh = (2.0 + u[2] * 6.0) * (0.45 + 0.55 * (1.0 - q)) * (d.size / 60.0).clamp(0.6, 1.6);
            if h > bh {
                return;
            }
            // Blades lean along the site axis and are thin across it.
            let (lx, lz) = (x - cx - h * 0.25, z - cz);
            let t = 1.0 - h.max(0.0) / bh;
            if (lx / (0.55 * t + 0.1)).powi(2) + (lz / (1.3 * t + 0.15)).powi(2) < 1.0 {
                best = Some(Voxel { id: if h > bh - 0.8 { d.accent } else { d.main }, orientation: 0, state_data: 0 });
            }
        });
        best
    }

    /// A lava tube (or ice / crystal cave) under the surface along the
    /// site axis, with skylights and an entrance ramp at one end.
    fn tube_voxel(&self, x: f64, z: f64, h: f64) -> Option<Voxel> {
        let d = self.def();
        let half = d.size * 0.5;
        let rad = (d.size * 0.07).clamp(4.0, 12.0);
        let depth = -(rad + 3.0);
        if x < -half - rad * 2.5 || x > half || h < depth - rad - 2.0 || h > 4.0 {
            return None;
        }
        let meander = (x * 0.05 + (self.hash % 7) as f64).sin() * rad * 0.6;
        let zc = z - meander;
        let floor_level = depth - rad * 0.6;
        // Entrance ramp from the surface down to the floor.
        let ramp_len = rad * 2.5;
        if x < -half {
            let t = ((x - (-half - ramp_len)) / ramp_len).clamp(0.0, 1.0);
            let floor = floor_level * t;
            if zc.abs() < 3.0 && h > floor && h < floor + 4.5 {
                return Some(Voxel::AIR);
            }
            return None;
        }
        // Skylights: shafts from the roof up through the ground.
        let k = (x / 28.0).round();
        if (x - k * 28.0).abs() < 3.0 && zc.abs() < 2.6 && h > depth && k as i64 % 2 == 0 {
            return Some(Voxel::AIR);
        }
        let wobble = rad * (1.0 + 0.12 * (x * 0.08).sin());
        let rr = (zc * zc + (h - depth).powi(2)).sqrt();
        if rr >= wobble {
            return None;
        }
        if rr >= wobble - 1.5 {
            return Some(Voxel { id: d.main, orientation: 0, state_data: 0 });
        }
        if h <= floor_level {
            return Some(Voxel { id: d.accent, orientation: 0, state_data: 0 });
        }
        // Hanging icicles / stalactites from the roof.
        let ceiling = depth + (wobble - 1.5) * (1.0 - (zc / wobble).powi(2)).max(0.0).sqrt();
        let mut hang = None;
        self.cells(x, zc, 3.0, |cx, cz, u| {
            if hang.is_some() || u[0] > 0.45 {
                return;
            }
            let len = 1.0 + u[1] * wobble * 0.45;
            let from_top = ceiling - h;
            if (0.0..len).contains(&from_top) {
                let lateral = ((x - cx).powi(2) + (zc - cz).powi(2)).sqrt();
                if lateral < 0.7 * (1.0 - from_top / len) + 0.1 {
                    hang = Some(Voxel { id: d.accent, orientation: 0, state_data: 0 });
                }
            }
        });
        Some(hang.unwrap_or(Voxel::AIR))
    }

    /// A metallic meteorite: glassy impact bowl, a half-buried irregular
    /// boulder with Widmanstätten bands, and ejecta fragments.
    fn meteor_voxel(&self, x: f64, z: f64, h: f64, dist: f64) -> Option<Voxel> {
        let d = self.def();
        let rc = d.size * 0.5;
        let q = dist / rc;
        if q > 1.9 || h < -rc * 0.4 || h > d.size * 0.25 {
            return None;
        }
        let br = d.size * 0.16;
        let depth = rc * 0.16;
        // Boulder: lumpy ellipsoid sunk into the bowl.
        let a = z.atan2(x);
        let lump = 1.0 + 0.16 * (3.0 * a + 1.3).sin() * (2.0 * (h / br) + 0.7).cos();
        let bq = (x * x + z * z + ((h + depth * 0.55) * 1.35).powi(2)).sqrt() / (br * lump);
        if bq < 1.0 {
            let band = ((x + z * 0.6) * 0.7).sin() > 0.82 || ((x * 0.6 - z) * 0.7).sin() > 0.86;
            return block(if band { d.accent } else { d.main });
        }
        // Ejecta fragments around the rim.
        if (1.05..1.9).contains(&q) && (-1.0..=2.5).contains(&h) {
            let mut frag = None;
            self.cells(x, z, 7.0, |cx, cz, u| {
                if frag.is_some() || u[0] > 0.35 {
                    return;
                }
                let fr = 0.8 + u[1] * 1.0;
                if ((x - cx).powi(2) + (z - cz).powi(2) + (h - fr * 0.4).powi(2)).sqrt() < fr {
                    frag = Some(d.main);
                }
            });
            return frag.and_then(block);
        }
        if q > 1.05 {
            return None;
        }
        let bowl = -depth * (1.0 - q * q);
        let rim = rc * 0.06 * (1.0 - ((q - 0.98) / 0.12).abs()).max(0.0);
        let ground = bowl + rim;
        if h <= ground {
            // A skin of impact glass over the bowl, terrain below.
            return if h > ground - 1.0 { block(298) } else { None };
        }
        (q < 1.0).then_some(Voxel::AIR)
    }
}

fn hex_round(q: f64, r: f64) -> (i64, i64) {
    let s = -q - r;
    let (mut rq, mut rr, rs) = (q.round(), r.round(), s.round());
    let (dq, dr, ds) = ((rq - q).abs(), (rr - r).abs(), (rs - s).abs());
    if dq > dr && dq > ds {
        rq = -rr - rs;
    } else if dr > ds {
        rr = -rq - rs;
    }
    (rq as i64, rr as i64)
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !super::formation::v9(generator.seed()) || radius <= 400.0 {
        return;
    }
    let grid = Grid::new(radius);
    let center = grid.chunk_center(pos);
    for site in sites_near(generator, radius, center, 1) {
        let delta = center - site.center;
        let up = site.center.normalize();
        let h = delta.dot(up);
        // Shape-aware bounds: a capsule/box in the wonder's own frame, so a
        // 7 km skeleton or 4 km tree only touches the chunks it crosses.
        let f = frame(&site);
        let e = site.extent();
        let x = delta.dot(f.axis);
        let z = delta.dot(f.cross);
        if x.abs() > e.axis + 24.0
            || z.abs() > e.cross + 24.0
            || h < -e.below
            || h > e.above
        {
            continue;
        }
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    if let Some(v) = site.voxel(p) {
                        chunk.set(x, y, z, v);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn tall_wonders_have_finite_far_silhouettes() {
        let center = DVec3::new(0.0, 0.0, 6_000_000.0);
        for (i, d) in catalog().iter().enumerate() {
            let site = Site { center, def: i, key: 1, hash: 7, dry: false, v10: false };
            let parts = site.silhouette();
            let flat = matches!(
                d.shape,
                Shape::Rings | Shape::Terraces | Shape::Fissure | Shape::Spheres | Shape::Reef
                    | Shape::VentField | Shape::SpecialLake | Shape::Penitentes | Shape::LavaTube
                    | Shape::AbyssWell
            );
            assert_eq!(parts.is_empty(), flat, "{}", d.name);
            let extent = site.extent();
            for p in &parts {
                assert!(p.length > 0.0 && p.base_r > 0.0 && p.top_r >= 0.0, "{}", d.name);
                assert!(
                    p.base.distance(center) < extent.axis.max(extent.above) + 30.0,
                    "{} part too far",
                    d.name
                );
                assert!((p.axis.length() - 1.0).abs() < 1e-6);
                assert!(crate::items::definition(p.block).is_some());
            }
        }
    }

    /// Contact sheet of wonders as voxel projections (side and top), for
    /// checking shapes without flying to them. AETHER_WONDER_SHEET=path.png,
    /// AETHER_WONDER_IDS=1,21,... (default: one per phase-3 shape).
    #[test]
    #[ignore = "dev tool: writes a PNG contact sheet of wonder shapes"]
    fn write_wonder_contact_sheet() {
        let out = std::env::var("AETHER_WONDER_SHEET").unwrap_or_else(|_| "wonders_sheet.png".into());
        let ids: Vec<u16> = std::env::var("AETHER_WONDER_IDS")
            .ok()
            .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
            .unwrap_or_else(|| vec![1, 4, 21, 125, 68]);
        const CELL: usize = 200;
        let (w, h) = (CELL * 2, CELL * ids.len());
        let mut img = vec![[18_u8, 24, 32]; w * h];
        let center = DVec3::new(0.0, 0.0, 6_000_000.0);
        for (row, id) in ids.iter().enumerate() {
            let Some(def) = catalog().iter().position(|d| d.id == *id) else { continue };
            let site = Site { center, def, key: 1, hash: 0x1234_5678_9abc, dry: false, v10: true };
            let f = frame(&site);
            let d = site.def();
            let span = (site.radius() * 1.15).max(site.top() * 0.6) + 6.0;
            let scale = span * 2.0 / CELL as f64;
            for py in 0..CELL {
                for px in 0..CELL {
                    let u = -span + (px as f64 + 0.5) * scale;
                    let v = -span + (py as f64 + 0.5) * scale;
                    // Side view: look along `cross`; top view: look down.
                    for (view, ray) in [(0, 0), (1, 1)] {
                        let _ = ray;
                        let steps = (span * 2.0 / scale.max(0.5)) as i64;
                        let mut hit = None;
                        for k in 0..steps {
                            let depth = -span + k as f64 * scale.max(0.5);
                            let p = if view == 0 {
                                center + f.axis * u + f.up * (span * 0.9 - v - span * 0.2) + f.cross * depth
                            } else {
                                center + f.axis * u + f.cross * v + f.up * (span - (depth + span))
                            };
                            if let Some(vx) = site.voxel(p) {
                                if vx.id != 0 {
                                    hit = Some((vx.id, k as f64 / steps as f64));
                                    break;
                                }
                            }
                        }
                        if let Some((id, t)) = hit {
                            let c = crate::rendering::scene::voxel_color(id);
                            let shade = 1.0 - 0.55 * t;
                            let i = (row * CELL + py) * w + view * CELL + px;
                            img[i] = [(c[0] * 255.0 * shade as f32) as u8, (c[1] * 255.0 * shade as f32) as u8, (c[2] * 255.0 * shade as f32) as u8];
                        }
                    }
                }
            }
            eprintln!("row {row}: nº {} {} ({:?})", d.id, d.name, d.shape);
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
    fn catalog_entries_are_valid_and_numbered_from_the_list() {
        let cat = catalog();
        assert!(cat.len() >= 100, "{} wonders", cat.len());
        let mut ids = std::collections::HashSet::new();
        let known = [
            "Any", "HydrocarbonWorld", "MetallicWorld", "OceanIceWorld", "VolcanicWorld", "CryoVolatileWorld",
            "TidalLockedWorld", "HyperAridWorld", "DenseAtmosphereWorld", "RadiationWorld", "ExoticBiosphere",
        ];
        for d in cat {
            assert!((1..=710).contains(&d.id), "{} has id {}", d.name, d.id);
            assert!(ids.insert(d.id), "duplicate list number {}", d.id);
            assert!(crate::items::definition(d.main).is_some(), "{}: block {}", d.name, d.main);
            assert!(crate::items::definition(d.accent).is_some(), "{}: block {}", d.name, d.accent);
            if d.liquid != 0 {
                assert!(super::super::liquid::get(d.liquid).is_some(), "{}: liquid", d.name);
            }
            assert!(d.families.iter().all(|f| known.contains(&f.as_str())), "{}: family", d.name);
            assert!(d.requires.iter().all(|r| ["Living", "Flesh", "LowG", "Air", "Cold", "Hot"].contains(&r.as_str())));
            assert!(d.biomes.iter().all(|b| super::super::biome::Biome::from_surface_id(*b).is_some()), "{}: biome", d.name);
            assert!(d.subbiomes.iter().all(|s| SUBBIOME_NAMES.contains(&s.as_str())), "{}: subbiome", d.name);
            assert!(d.size >= 20.0 && d.size <= 180.0, "{}: size", d.name);
            assert!(!d.text.is_empty());
        }
    }

    #[test]
    fn every_planet_family_has_wonders() {
        use super::super::biome::BiomeClass as C;
        for class in [
            C::HydrocarbonWorld, C::MetallicWorld, C::OceanIceWorld, C::VolcanicWorld, C::CryoVolatileWorld,
            C::TidalLockedWorld, C::HyperAridWorld, C::DenseAtmosphereWorld, C::RadiationWorld, C::ExoticBiosphere,
        ] {
            let world = World { class, biome_id: 5, subbiome: "", living: false, flesh: false, gravity_g: 1.0, temperature_k: 300.0, airless: false };
            let n = catalog().iter().filter(|d| fits(d, &world)).count();
            assert!(n >= 3, "{class:?} has only {n} wonders");
        }
        // Flesh worlds get their own horror set and nothing else.
        let flesh = World { class: C::ExoticBiosphere, biome_id: 5, subbiome: "Barren", living: true, flesh: true, gravity_g: 1.0, temperature_k: 300.0, airless: false };
        assert!(catalog().iter().filter(|d| fits(d, &flesh)).all(|d| d.requires.iter().any(|r| r == "Flesh")));
    }

    #[test]
    fn shapes_build_solid_and_open_space() {
        let center = DVec3::new(0.0, 0.0, 6_000_000.0);
        for (i, d) in catalog().iter().enumerate() {
            let site = Site { center, def: i, key: 1, hash: 7, dry: false, v10: false };
            let up = center.normalize();
            let mut solid = 0;
            for k in 0..60 {
                let probe = center + up * (k as f64 * d.size / 60.0 - 2.0);
                if site.voxel(probe).is_some_and(|v| v.is_solid()) {
                    solid += 1;
                }
            }
            // Arches are open in the middle and geodes hollow; the rest must
            // build something along their axis or rim.
            if !matches!(d.shape, Shape::Arch | Shape::Geode | Shape::Crater | Shape::Fissure | Shape::Terraces | Shape::Spheres | Shape::PillarField | Shape::CrystalBeams | Shape::FungusField | Shape::Reef | Shape::Bones | Shape::VentField | Shape::SpecialLake | Shape::Penitentes | Shape::LavaTube | Shape::AbyssWell | Shape::SkyIslands) {
                assert!(solid > 0, "{} ({:?}, def {i}) builds nothing", d.name, d.shape);
            }
        }
        // Every shape builds something somewhere inside its footprint.
        let center_v = center;
        for (i, d) in catalog().iter().enumerate() {
            let site = Site { center: center_v, def: i, key: 1, hash: 11, dry: false, v10: false };
            let f = frame(&site);
            let reach = site.radius();
            let e = site.extent();
            // Keep the historical ground band and add the whole vertical
            // extent, so a floating archipelago or a kilometre tree is
            // actually probed without losing the shapes that live near h=0.
            let low = e.below.min(60.0);
            let mut heights: Vec<f64> = (-4..=8).map(|k| f64::from(k) * 2.0).collect();
            heights.extend((0..=48).map(|k| -low + (e.above + low) * f64::from(k) / 48.0));
            let mut solid = 0;
            for a in -12..=12 {
                for b in -12..=12 {
                    for h in &heights {
                        let p = center_v + f.axis * (a as f64 * reach / 12.0) + f.cross * (b as f64 * reach / 12.0) + f.up * *h;
                        if site.voxel(p).is_some_and(|v| v.is_solid() || v.is_liquid()) {
                            solid += 1;
                        }
                    }
                }
            }
            assert!(solid > 0, "{} ({:?}) builds nothing", d.name, d.shape);
        }
        // v8 worlds never place wonders.
        let v8 = PlanetGenerator::new(0xA378_0300_1270_0042);
        assert!(nearest(&v8, 6_000_000.0, DVec3::new(0.0, 6_000_000.0, 0.0), 1e9).is_none());
    }
}

#[cfg(test)]
mod missing_tests {
    use super::*;

    /// What stands nearby is always on the list of its own spot, until seen.
    #[test]
    fn a_wonder_is_missing_where_it_stands_until_it_is_seen() {
        let mut checked = 0;
        for planet in crate::universe::star_system::StarSystem::generate_version(777, 21, true).planets.iter().take(4) {
            let generator = PlanetGenerator::new(planet.seed);
            for s in sites_near(&generator, planet.radius_m, DVec3::new(0.4, 0.3, 0.8).normalize() * planet.radius_m, 3) {
                let dir = s.center.normalize();
                let id = s.def().id;
                let (left, kinds) = missing_at(&generator, dir, &[]);
                assert!(left.len() == kinds && left.iter().any(|d| d.id == id));
                let (after, same) = missing_at(&generator, dir, &[id]);
                assert!(same == kinds && after.len() + 1 == kinds && after.iter().all(|d| d.id != id));
                checked += 1;
            }
        }
        println!("{checked} maravilhas conferidas");
        assert!(checked > 0);
    }
}
