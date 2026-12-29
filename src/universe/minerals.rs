//! Mineral ecology (worldgen v8, docs/WORLDGEN_V8.md §4): the lifeless-world
//! counterpart of vegetation. Seeded features on a world-space site grid are
//! stamped into chunks after the base terrain, like formations and trees.
//! Every chunk re-derives the same neighbouring sites and writes only its
//! own voxels, so generation stays order-independent and deterministic.
//!
//! Only v8 worlds without a full biosphere receive features; v0–v7 terrain
//! is untouched (guarded by `star_system::tests::universes_before_v8_are_frozen`).
use super::{formation, planet::PlanetGenerator};
use crate::{
    core::{
        math::Vec3d,
        seed::{mix64, spatial_seed, unit_float},
    },
    voxel::{
        block::{Voxel, BIOLUM_LAMP, CRYSTAL_ORE, GLASS, GOLD_ORE, STAINED_GLASS},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::Grid,
    },
};
use glam::DVec3;

/// Site cell side. One feature at most per cell, owned by the cell that
/// contains the surface point (as in vegetation).
const SITE_M: f64 = 24.0;
/// Largest horizontal reach of any feature (dunes, yardangs, cinder cones).
const MAX_EXTENT_M: f64 = 26.0;

const BASALT: u16 = 1;
const ICE: u16 = 10;
const SILICA: u16 = 12;
const CRYO_ICE: u16 = 23;
const VOLCANIC_ROCK: u16 = 24;
const SCORCHED_BASALT: u16 = 25;
const SEDIMENT: u16 = 26;
const RADIATED_GRIT: u16 = 27;
const VITREOUS_BASALT: u16 = 170;
const SINTER: u16 = 172;
const YARDANG_SANDSTONE: u16 = 171;
const LAVA: u16 = 273;
const METHANE: u16 = 271;
const AMMONIA: u16 = 277;
const BRINE: u16 = 275;
const SANDSTONE: u16 = 282;
const HALITE: u16 = 286;
const PERIDOTITE: u16 = 291;
const SULFUR: u16 = 292;
const THOLIN: u16 = 293;
const TITANIUM: u16 = 2;
const STEEL: u16 = 3;
const IRON_ORE: u16 = 20;
const TAR: u16 = 21;
const ACID: u16 = 274;
const LAMP: u16 = crate::voxel::block::LAMP_ID;
use crate::rendering::rock_blocks as rb;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    // Volcanic
    FumaroleChimney,
    BasaltColumns,
    LavaPool,
    CinderCone,
    Bomb,
    // Cryovolatile
    Geyser,
    Penitentes,
    IceSpire,
    FrozenPool,
    // Hyper-arid
    Dune,
    Yardang,
    Butte,
    MushroomRock,
    // Crystalline
    CrystalCluster,
    CrystalSpire,
    // Metallic / radiation / hydrocarbon / abyssal
    MetalVein,
    ImpactCrater,
    TarPit,
    NoduleField,
    // Points of interest (sparse grid, always rewarding)
    Meteorite,
    Wreck,
    Probe,
}

impl Kind {
    pub const fn is_poi(self) -> bool {
        matches!(self, Kind::Meteorite | Kind::Wreck | Kind::Probe)
    }
}

/// Materials of one feature: main body, accent (tops, tips, rims) and an
/// optional liquid for pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub body: u16,
    pub accent: u16,
    pub liquid: Option<u16>,
}

#[derive(Clone, Copy, Debug)]
pub struct Feature {
    pub kind: Kind,
    /// Surface point under the feature centre.
    pub root: DVec3,
    up: DVec3,
    east: DVec3,
    north: DVec3,
    /// Horizontal reach (m) and top height above root (m).
    pub extent: f64,
    pub height: f64,
    /// Below-root depth this feature may carve or fill.
    depth: f64,
    palette: Palette,
    hash: u64,
    /// Elongated features (dunes, yardangs) point along this tangent angle.
    yaw: f64,
}

/// Feature mix and density per v8 planet class. Empty for living worlds and
/// classes whose identity comes from elsewhere (gas, ruins, oceans).
fn mix(class: u8) -> (&'static [(Kind, u32)], f64) {
    use Kind::*;
    match class {
        9 => (&[(LavaPool, 5), (CinderCone, 3), (Bomb, 2), (FumaroleChimney, 1)], 0.55),
        10 => (&[(FumaroleChimney, 6), (LavaPool, 1), (Geyser, 2), (Bomb, 1)], 0.60),
        12 => (&[(CinderCone, 3), (LavaPool, 1), (Bomb, 2)], 0.30),
        26 => (&[(FumaroleChimney, 3), (MetalVein, 3), (Butte, 1), (Bomb, 1)], 0.40),
        28 => (&[(BasaltColumns, 3), (Bomb, 4), (CinderCone, 1)], 0.45),
        40 => (&[(FumaroleChimney, 3), (BasaltColumns, 2), (LavaPool, 1)], 0.45),
        43 => (&[(LavaPool, 2), (Bomb, 3), (BasaltColumns, 1), (ImpactCrater, 1)], 0.35),
        60 => (&[(BasaltColumns, 6), (Bomb, 1)], 0.55),
        19 => (&[(CrystalCluster, 2), (Bomb, 2), (TarPit, 1), (Butte, 1)], 0.30),
        5 => (&[(Penitentes, 4), (IceSpire, 2), (FrozenPool, 1)], 0.45),
        6 => (&[(FrozenPool, 3), (Geyser, 2), (Penitentes, 2)], 0.40),
        7 => (&[(Geyser, 5), (Penitentes, 3), (FrozenPool, 1)], 0.50),
        8 => (&[(Geyser, 4), (IceSpire, 2), (Penitentes, 2)], 0.45),
        21 => (&[(FrozenPool, 4), (Dune, 4), (TarPit, 2), (Geyser, 1)], 0.50),
        38 => (&[(Penitentes, 3), (FrozenPool, 2), (IceSpire, 1)], 0.40),
        59 => (&[(IceSpire, 3), (Penitentes, 3)], 0.40),
        11 => (&[(Butte, 3), (Yardang, 2), (FrozenPool, 2)], 0.40),
        15 => (&[(Dune, 5), (Bomb, 1), (ImpactCrater, 1)], 0.45),
        32 => (&[(Butte, 2), (Dune, 2), (MushroomRock, 2)], 0.40),
        34 => (&[(Yardang, 7), (MushroomRock, 1)], 0.65),
        35 => (&[(Dune, 3), (Butte, 3), (MushroomRock, 1)], 0.45),
        36 => (&[(Butte, 3), (MetalVein, 2)], 0.40),
        37 => (&[(Dune, 4), (TarPit, 2), (CrystalCluster, 1)], 0.40),
        45 => (&[(Dune, 6), (MushroomRock, 2), (Butte, 1)], 0.55),
        16 => (&[(ImpactCrater, 4), (CrystalCluster, 2), (Bomb, 1)], 0.40),
        17 => (&[(CrystalCluster, 5), (CrystalSpire, 2)], 0.60),
        18 => (&[(CrystalSpire, 4), (CrystalCluster, 2)], 0.55),
        20 => (&[(CrystalCluster, 4), (MetalVein, 1), (Butte, 1)], 0.45),
        24 => (&[(NoduleField, 5), (FumaroleChimney, 2)], 0.50),
        25 => (&[(CrystalCluster, 4), (CrystalSpire, 1)], 0.50),
        27 => (&[(CrystalCluster, 3), (MushroomRock, 2)], 0.40),
        30 => (&[(Bomb, 3), (Dune, 2)], 0.35),
        39 => (&[(MetalVein, 3), (CrystalCluster, 3), (Bomb, 1)], 0.45),
        55 => (&[(CrystalSpire, 6), (CrystalCluster, 1)], 0.65),
        57 => (&[(CrystalSpire, 2), (Bomb, 1)], 0.30),
        58 => (&[(Butte, 2), (MushroomRock, 2), (Bomb, 1)], 0.35),
        13 => (&[(ImpactCrater, 3), (Bomb, 2)], 0.30),
        14 => (&[(MetalVein, 3), (ImpactCrater, 2), (Bomb, 1)], 0.35),
        31 => (&[(MetalVein, 2), (ImpactCrater, 2), (Bomb, 1)], 0.35),
        _ => (&[], 0.0),
    }
}

fn palette(kind: Kind, class: u8, surface: u16) -> Palette {
    use Kind::*;
    let solid = |body, accent| Palette { body, accent, liquid: None };
    match kind {
        FumaroleChimney => match class {
            40 => solid(PERIDOTITE, SULFUR),
            26 => solid(TITANIUM, SULFUR),
            _ => solid(VOLCANIC_ROCK, SULFUR),
        },
        BasaltColumns => match class {
            28 => solid(VITREOUS_BASALT, VITREOUS_BASALT),
            40 => solid(PERIDOTITE, BASALT),
            _ => solid(BASALT, SCORCHED_BASALT),
        },
        LavaPool => Palette {
            body: SCORCHED_BASALT,
            accent: VITREOUS_BASALT,
            liquid: Some(LAVA),
        },
        CinderCone => solid(VOLCANIC_ROCK, SCORCHED_BASALT),
        Bomb => match class {
            28 => solid(VITREOUS_BASALT, VITREOUS_BASALT),
            13 | 14 | 31 => solid(TITANIUM, IRON_ORE),
            16 => solid(RADIATED_GRIT, RADIATED_GRIT),
            _ => solid(SCORCHED_BASALT, VOLCANIC_ROCK),
        },
        Geyser => match class {
            10 => Palette { body: SINTER, accent: SULFUR, liquid: Some(BRINE) },
            _ => solid(ICE, CRYO_ICE),
        },
        Penitentes | IceSpire => match class {
            38 => solid(CRYO_ICE, ICE),
            _ => solid(ICE, CRYO_ICE),
        },
        FrozenPool => Palette {
            body: CRYO_ICE,
            accent: ICE,
            liquid: match class {
                21 => Some(METHANE),
                6 => Some(AMMONIA),
                11 => Some(ACID),
                _ => None,
            },
        },
        Dune => match class {
            21 => solid(THOLIN, THOLIN),
            _ => solid(surface, surface),
        },
        Yardang | Butte | MushroomRock => match class {
            32 => solid(HALITE, SEDIMENT),
            58 => solid(SEDIMENT, SANDSTONE),
            11 => solid(YARDANG_SANDSTONE, SULFUR),
            _ => solid(SANDSTONE, YARDANG_SANDSTONE),
        },
        // Signature worlds carry their exclusive resource (ids 294–299).
        CrystalCluster | CrystalSpire => match class {
            17 => solid(rb::QUARTZ, GLASS),
            18 => solid(rb::PURPLE_SILICON, STAINED_GLASS),
            25 => solid(rb::FLUORITE, BIOLUM_LAMP),
            20 => solid(rb::BISMUTH, STAINED_GLASS),
            16 => solid(rb::IMPACT_GLASS, BIOLUM_LAMP),
            39 => solid(GOLD_ORE, rb::QUARTZ),
            57 => solid(GLASS, GLASS),
            37 => solid(BASALT, GLASS),
            19 => solid(CRYSTAL_ORE, GLASS),
            27 => solid(SILICA, HALITE),
            _ => solid(SILICA, GLASS),
        },
        MetalVein => match class {
            39 => solid(SEDIMENT, GOLD_ORE),
            20 => solid(BASALT, rb::BISMUTH),
            36 => solid(super::geology::BLUESCHIST, IRON_ORE),
            26 => solid(SCORCHED_BASALT, TITANIUM),
            31 => solid(BASALT, CRYSTAL_ORE),
            _ => solid(BASALT, IRON_ORE),
        },
        ImpactCrater => match class {
            16 => Palette { body: RADIATED_GRIT, accent: rb::IMPACT_GLASS, liquid: None },
            43 => solid(SCORCHED_BASALT, VITREOUS_BASALT),
            _ => solid(surface, VITREOUS_BASALT),
        },
        TarPit => Palette { body: THOLIN, accent: TAR, liquid: None },
        NoduleField => solid(rb::MANGANESE, rb::MANGANESE),
        // POI materials are fixed per kind; the meteorite core is chosen per site.
        Meteorite => solid(SCORCHED_BASALT, IRON_ORE),
        Wreck => solid(STEEL, TITANIUM),
        Probe => solid(TITANIUM, LAMP),
    }
}

/// (extent, height, depth) ranges per kind, scaled by a 0..1 size roll.
fn dimensions(kind: Kind, roll: f64) -> (f64, f64, f64) {
    use Kind::*;
    let lerp = |a: f64, b: f64| a + (b - a) * roll;
    match kind {
        FumaroleChimney => (lerp(3.0, 5.5), lerp(3.5, 9.0), 1.0),
        BasaltColumns => (lerp(4.0, 10.0), lerp(3.0, 11.0), 1.0),
        LavaPool => (lerp(3.5, 8.0), 2.5, 3.0),
        CinderCone => (lerp(8.0, 16.0), lerp(4.5, 9.0), 1.0),
        Bomb => (lerp(1.2, 3.0), lerp(1.2, 3.0), 1.0),
        Geyser => (lerp(3.5, 6.0), lerp(1.0, 2.0), 3.5),
        Penitentes => (lerp(6.0, 12.0), lerp(2.5, 6.0), 0.5),
        IceSpire => (lerp(2.0, 3.0), lerp(9.0, 18.0), 1.0),
        FrozenPool => (lerp(4.0, 9.0), 2.0, 2.5),
        Dune => (lerp(14.0, 24.0), lerp(2.0, 4.5), 1.5),
        Yardang => (lerp(14.0, 26.0), lerp(3.0, 7.0), 1.0),
        Butte => (lerp(4.0, 8.0), lerp(6.0, 14.0), 1.0),
        MushroomRock => (lerp(2.2, 3.5), lerp(3.5, 5.5), 0.5),
        CrystalCluster => (lerp(3.0, 7.0), lerp(3.5, 10.0), 1.0),
        CrystalSpire => (lerp(3.0, 5.0), lerp(10.0, 22.0), 1.0),
        MetalVein => (lerp(6.0, 12.0), lerp(2.5, 5.5), 1.0),
        ImpactCrater => (lerp(6.0, 14.0), 2.0, lerp(1.6, 3.2)),
        TarPit => (lerp(3.5, 7.0), 2.0, 2.0),
        NoduleField => (lerp(5.0, 10.0), 1.0, 0.3),
        Meteorite => (lerp(6.0, 10.0), 2.5, lerp(2.0, 3.5)),
        Wreck => (lerp(9.0, 13.0), lerp(3.5, 5.0), 1.5),
        Probe => (3.0, 6.5, 0.5),
    }
}

fn core(p: DVec3) -> Vec3d {
    Vec3d::new(p.x, p.y, p.z)
}

/// Is this world eligible for mineral ecology at all?
pub fn active(seed: u64) -> bool {
    formation::v8(seed)
        && !super::ecology::biosphere(seed)
        && !formation::is_flesh_world(seed)
        && !mix(super::planet_class::class_of(seed).id).0.is_empty()
}

/// Features whose sites could reach within `reach` metres of `near`.
pub fn discover(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: f64) -> Vec<Feature> {
    let seed = generator.seed();
    if !active(seed) || near.length() < 1.0 {
        return Vec::new();
    }
    let class = super::planet_class::class_of(seed).id;
    let (kinds, density) = mix(class);
    let mut out = Vec::new();
    // Landforms: dense 24 m grid, clustered into fields.
    scan(generator, radius, near, reach, SITE_M, MAX_EXTENT_M, 0x4d49_4e45_5241_4c38, &mut |cell, hash| {
        let field = super::planet::value_noise(seed, 0x4d46, core(cell), 1.0 / 260.0) * 0.5 + 0.5;
        let keep = density * (0.25 + 1.5 * field * field);
        (unit_float(hash) < keep).then(|| weighted(kinds, mix64(hash)))
    }, &mut out, class);
    // Points of interest: sparse 320 m grid, about one site per 0.25 km².
    out.extend(discover_pois(generator, radius, near, reach));
    out
}

/// Tall landforms (≥ `min_height` m) within `reach`, for distant silhouettes.
/// The height test runs before any terrain sample, so a 500 m search stays
/// cheap enough for the far-ring worker thread.
pub fn discover_tall(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: f64, min_height: f64) -> Vec<Feature> {
    let seed = generator.seed();
    if !active(seed) || near.length() < 1.0 {
        return Vec::new();
    }
    let class = super::planet_class::class_of(seed).id;
    let (kinds, density) = mix(class);
    let mut out = Vec::new();
    scan(generator, radius, near, reach, SITE_M, MAX_EXTENT_M, 0x4d49_4e45_5241_4c38, &mut |cell, hash| {
        let field = super::planet::value_noise(seed, 0x4d46, core(cell), 1.0 / 260.0) * 0.5 + 0.5;
        let keep = density * (0.25 + 1.5 * field * field);
        if unit_float(hash) >= keep {
            return None;
        }
        let kind = weighted(kinds, mix64(hash));
        let (_, height, _) = dimensions(kind, unit_float(mix64(hash ^ 0x51ce)));
        (height >= min_height).then_some(kind)
    }, &mut out, class);
    out
}

/// `discover_tall` around a 128 m-quantised anchor, cached between far-ring
/// rebuilds (which happen every 16 m of movement): features are static, so
/// most rebuilds reuse the previous search. Single entry, thread-safe.
pub fn discover_tall_cached(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: f64, min_height: f64) -> Vec<Feature> {
    use std::sync::Mutex;
    type Entry = (u64, [i64; 3], u64, Vec<Feature>);
    static CACHE: Mutex<Option<Entry>> = Mutex::new(None);
    const QUANTUM: f64 = 128.0;
    let key_cell = (near / QUANTUM).floor();
    let key = [key_cell.x as i64, key_cell.y as i64, key_cell.z as i64];
    let params = mix64(reach.to_bits() ^ min_height.to_bits().rotate_left(17));
    if let Ok(guard) = CACHE.lock() {
        if let Some((seed, k, p, found)) = guard.as_ref() {
            if *seed == generator.seed() && *k == key && *p == params {
                return found.clone();
            }
        }
    }
    // Search from the quantum centre with the quantum's half-diagonal added,
    // so every point of the cell is covered by the cached result.
    // Keep the search on the surface shell: project the cell centre to the
    // caller's radius (the radial window of `scan` is only ~60 m).
    let center = ((key_cell + DVec3::splat(0.5)) * QUANTUM).normalize() * near.length();
    let found = discover_tall(generator, radius, center, reach + QUANTUM * 0.87, min_height);
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((generator.seed(), key, params, found.clone()));
    }
    found
}

impl Feature {
    /// Main body block, for distant silhouettes.
    pub fn body_block(&self) -> u16 {
        self.palette.body
    }
    /// Silhouette radius at the base and at the top (m) for a far-ring prism.
    pub fn silhouette(&self) -> (f64, f64) {
        use Kind::*;
        let e = self.extent;
        match self.kind {
            CrystalSpire | IceSpire => (e * 0.8, e * 0.08),
            Butte => (e, e * 0.88),
            CinderCone => (e * 0.9, e * 0.3),
            BasaltColumns => (e * 0.85, e * 0.6),
            FumaroleChimney => (e * 0.45, e * 0.18),
            CrystalCluster => (e * 0.6, e * 0.12),
            Yardang | Dune | MetalVein => (e * 0.45, e * 0.15),
            _ => (e * 0.6, e * 0.3),
        }
    }
}

/// Only the sparse point-of-interest grid (meteorites, wrecks, probes).
pub fn discover_pois(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: f64) -> Vec<Feature> {
    if !active(generator.seed()) || near.length() < 1.0 {
        return Vec::new();
    }
    let class = super::planet_class::class_of(generator.seed()).id;
    let mut out = Vec::new();
    scan(generator, radius, near, reach, POI_SITE_M, POI_EXTENT_M, 0x504f_4938, &mut |_, hash| {
        (unit_float(hash) < POI_CHANCE).then(|| weighted(POIS, mix64(hash)))
    }, &mut out, class);
    out
}

const POIS: &[(Kind, u32)] = &[(Kind::Meteorite, 4), (Kind::Wreck, 2), (Kind::Probe, 2)];
const POI_CHANCE: f64 = 0.42;

/// Sparse point-of-interest grid: cell side and largest POI reach.
const POI_SITE_M: f64 = 320.0;
const POI_EXTENT_M: f64 = 14.0;

fn weighted(kinds: &[(Kind, u32)], roll: u64) -> Kind {
    let total: u32 = kinds.iter().map(|(_, w)| w).sum();
    let mut pick = (roll % u64::from(total.max(1))) as u32;
    for (kind, w) in kinds {
        if pick < *w {
            return *kind;
        }
        pick -= w;
    }
    kinds[0].0
}

/// Walks one site grid around `near`; `choose(cell, hash)` decides whether a
/// cell hosts a feature and of which kind. Ownership: a site belongs to the
/// cell containing its surface point, so every chunk derives the same set.
#[allow(clippy::too_many_arguments)]
fn scan(
    generator: &PlanetGenerator,
    radius: f64,
    near: DVec3,
    reach: f64,
    site: f64,
    max_extent: f64,
    salt: u64,
    choose: &mut dyn FnMut(DVec3, u64) -> Option<Kind>,
    out: &mut Vec<Feature>,
    class: u8,
) {
    let seed = generator.seed();
    let base = (near / site).floor();
    let span = ((reach + max_extent) / site).ceil() as i64;
    let near_len = near.length();
    let near_dir = near / near_len;
    for x in -span..=span {
        for y in -span..=span {
            for z in -span..=span {
                let key = [base.x as i64 + x, base.y as i64 + y, base.z as i64 + z];
                let cell = DVec3::new(key[0] as f64 + 0.5, key[1] as f64 + 0.5, key[2] as f64 + 0.5) * site;
                // Cheap rejects before any terrain sample: the owning cell
                // contains its surface point (≤ half a diagonal away) and
                // stamped chunks lie within 40 m of the surface.
                if (cell.length() - near_len).abs() > 40.0 + site * 0.87 {
                    continue;
                }
                let tangential = (cell.normalize() - near_dir).length() * near_len;
                if tangential > reach + max_extent + site * 0.87 {
                    continue;
                }
                let hash = spatial_seed(seed, salt, key[0], key[1], key[2]);
                let Some(kind) = choose(cell, hash) else {
                    continue;
                };
                // POIs sit at a jittered spot inside their big cell.
                let up = if kind.is_poi() {
                    let jitter = DVec3::new(
                        unit_float(mix64(hash ^ 1)) - 0.5,
                        unit_float(mix64(hash ^ 2)) - 0.5,
                        unit_float(mix64(hash ^ 3)) - 0.5,
                    ) * (site * 0.6);
                    (cell + jitter).normalize()
                } else {
                    cell.normalize()
                };
                let r = generator.surface_radius(core(up), radius);
                let root = up * r;
                let owner = (root / site).floor();
                if [owner.x as i64, owner.y as i64, owner.z as i64] != key {
                    continue;
                }
                if root.distance(near) > reach + max_extent {
                    continue;
                }
                // Abyssal worlds keep their nodule fields and black smokers on
                // the seabed; everything else needs dry ground.
                let seabed = class == 24 && matches!(kind, Kind::NoduleField | Kind::FumaroleChimney);
                if !seabed && generator.liquid_over(core(up), radius).is_some() {
                    continue;
                }
                let roll = unit_float(mix64(hash ^ 0x51ce));
                let (extent, height, depth) = dimensions(kind, roll);
                let surface_id = generator.biome_at(core(root)).surface_id();
                let east = up
                    .cross(if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z })
                    .normalize();
                let north = up.cross(east);
                // Dunes and yardangs share the prevailing wind of their region.
                let wind = super::planet::value_noise(seed, 0x5749, core(root), 1.0 / 2000.0);
                let mut palette = palette(kind, class, surface_id);
                if kind == Kind::Meteorite {
                    // A meteorite brings another world's resource: never this
                    // planet's own exclusive, sometimes plain iron or gold.
                    let own = palette_core_of(class);
                    let pool: Vec<u16> = rb::EXCLUSIVE
                        .iter()
                        .copied()
                        .chain([IRON_ORE, GOLD_ORE])
                        .filter(|id| Some(*id) != own)
                        .collect();
                    palette.accent = pool[(mix64(hash ^ 0xC0BE) % pool.len() as u64) as usize];
                }
                out.push(Feature {
                    kind,
                    root,
                    up,
                    east,
                    north,
                    extent,
                    height,
                    depth,
                    palette,
                    hash,
                    yaw: wind * std::f64::consts::PI + (unit_float(hash >> 7) - 0.5) * 0.5,
                });
            }
        }
    }
}

/// What a stone from the sky is made of: never this world's own exclusive.
pub fn fallen_ore(planet: u64, hash: u64) -> u16 {
    let own = palette_core_of(super::planet_class::class_of(planet).id);
    let pool: Vec<u16> = rb::EXCLUSIVE.iter().copied().chain([IRON_ORE, IRON_ORE, GOLD_ORE]).filter(|id| Some(*id) != own).collect();
    pool[(mix64(hash ^ 0xC0BE) % pool.len() as u64) as usize]
}

/// Exclusive resource native to a class (crystal body), if any.
fn palette_core_of(class: u8) -> Option<u16> {
    let body = palette(Kind::CrystalCluster, class, 0).body;
    rb::EXCLUSIVE.contains(&body).then_some(body)
}

/// Emitter positions (vent tops) for steam/gas particles near `near`.
pub fn vents(generator: &PlanetGenerator, radius: f64, near: DVec3) -> Vec<DVec3> {
    discover(generator, radius, near, 60.0)
        .into_iter()
        .filter(|f| matches!(f.kind, Kind::FumaroleChimney | Kind::Geyser))
        .map(|f| f.root + f.up * (f.height + 0.4))
        .collect()
}

/// Does `direction` (unit) land inside a feature footprint? Used to move SSTO
/// touchdowns off buttes, spires and lava.
pub fn blocked(generator: &PlanetGenerator, radius: f64, direction: DVec3) -> bool {
    let at = direction * generator.surface_radius(core(direction), radius);
    discover(generator, radius, at, 8.0)
        .iter()
        .any(|f| f.root.distance(at) < f.extent + 4.0)
}

/// Nearest landing direction clear of every feature (spiral search), or the
/// input itself when no feature is near.
pub fn clear_landing(generator: &PlanetGenerator, radius: f64, direction: DVec3) -> DVec3 {
    if !active(generator.seed()) || !blocked(generator, radius, direction) {
        return direction;
    }
    let side = direction.cross(DVec3::Z).try_normalize().unwrap_or(DVec3::X);
    let other = direction.cross(side);
    for ring in 1..=8 {
        let distance = ring as f64 * 12.0;
        for step in 0..8 {
            let angle = step as f64 * std::f64::consts::TAU / 8.0 + ring as f64 * 0.4;
            let candidate = (direction
                + (side * angle.cos() + other * angle.sin()) * (distance / radius))
                .normalize();
            if !blocked(generator, radius, candidate) {
                return candidate;
            }
        }
    }
    direction
}

impl Feature {
    fn local(&self, p: DVec3) -> (f64, f64, f64) {
        let d = p - self.root;
        (d.dot(self.east), d.dot(self.up), d.dot(self.north))
    }

    fn voxel_id(&self, id: u16) -> Voxel {
        Voxel { id, orientation: 0, state_data: 0 }
    }

    /// The feature's voxel at `p`; `None` keeps whatever terrain is there,
    /// `Some(AIR)` carves.
    pub fn voxel(&self, p: DVec3) -> Option<Voxel> {
        let (a, h, b) = self.local(p);
        if h < -self.depth - 0.5 || h > self.height + 1.0 {
            return None;
        }
        let d = (a * a + b * b).sqrt();
        if d > self.extent * 1.35 + 1.0 {
            return None;
        }
        let pal = self.palette;
        let r = |salt: u64, x: i64, y: i64| unit_float(mix64(self.hash ^ salt ^ (x as u64).wrapping_mul(0x9E37) ^ (y as u64).wrapping_mul(0x85EB)));
        let id = match self.kind {
            Kind::FumaroleChimney => {
                let t = (h / self.height).clamp(0.0, 1.0);
                let outer = self.extent * 0.45 * (1.0 - 0.62 * t) + 0.35;
                // Mineral apron around the base.
                if h < 0.6 && h > -0.6 && d < self.extent {
                    return Some(self.voxel_id(if d < outer { pal.body } else { SINTER }));
                }
                if h < 0.0 || d > outer {
                    return None;
                }
                if d < 0.45 && h > 0.8 {
                    return Some(Voxel::AIR);
                }
                if h > self.height - 1.3 { pal.accent } else { pal.body }
            }
            Kind::BasaltColumns => {
                const CELL: f64 = 1.15;
                let (ca, cb) = ((a / CELL).floor() as i64, (b / CELL).floor() as i64);
                let (fa, fb) = ((a / CELL).rem_euclid(1.0), (b / CELL).rem_euclid(1.0));
                if d > self.extent || h < -self.depth {
                    return None;
                }
                let falloff = 1.0 - (d / self.extent).powi(2);
                let column = self.height * falloff * (0.55 + 0.45 * r(0xC0, ca, cb));
                if h > column {
                    return None;
                }
                // Joints between prisms only above ground: readable columns.
                if h > 0.3 && (fa < 0.1 || fb < 0.1) {
                    return None;
                }
                if h > column - 0.6 { pal.accent } else { pal.body }
            }
            Kind::LavaPool | Kind::FrozenPool => {
                let rim = self.extent + 1.6;
                if d > rim {
                    return None;
                }
                let bowl = (1.0 - (d / self.extent).powi(2)).max(0.0) * (self.depth - 0.6) + 0.3;
                if d < self.extent {
                    if h > -0.15 {
                        return if h < self.height { Some(Voxel::AIR) } else { None };
                    }
                    if h > -bowl {
                        return Some(match pal.liquid {
                            Some(liquid) => self.voxel_id(liquid),
                            None => self.voxel_id(pal.accent),
                        });
                    }
                    if h > -bowl - 0.8 { pal.body } else { return None }
                } else {
                    // Crust ring, flush with the ground.
                    if !(-0.8..=0.35).contains(&h) {
                        return None;
                    }
                    if h > 0.0 && h > 0.35 * (1.0 - (d - self.extent) / 1.6) {
                        return Some(Voxel::AIR);
                    }
                    pal.body
                }
            }
            Kind::CinderCone => {
                let s = self.height * (1.0 - d / self.extent);
                let crater = self.extent * 0.32;
                let crater_floor = self.height * 0.55;
                if d > self.extent || h > s.max(0.0) || h < -0.4 {
                    return None;
                }
                if d < crater && h > crater_floor + (d / crater) * (self.height - crater_floor) * 0.6 {
                    return Some(Voxel::AIR);
                }
                if d < crater * 0.55 && h > crater_floor - 0.6 && h <= crater_floor && pal.liquid.is_none() && self.hash % 3 == 0 {
                    return Some(self.voxel_id(LAVA));
                }
                if h > s - 0.9 { pal.accent } else { pal.body }
            }
            Kind::Bomb => {
                let rx = self.extent;
                let rh = self.height * 0.55;
                let e = (d / rx).powi(2) + ((h - rh * 0.6) / rh).powi(2);
                if e > 1.0 {
                    return None;
                }
                if e > 0.7 { pal.accent } else { pal.body }
            }
            Kind::Geyser => {
                let s = self.height * (1.0 - (d / self.extent).powi(2));
                if d > self.extent || h > s || h < -self.depth {
                    return None;
                }
                if d < 0.55 {
                    // Open vent shaft with a liquid plug deep inside.
                    return Some(if h < -self.depth + 0.8 {
                        pal.liquid.map_or(Voxel::AIR, |l| self.voxel_id(l))
                    } else {
                        Voxel::AIR
                    });
                }
                if h < -0.2 {
                    return None;
                }
                // Terraced rings of mineral or ice.
                let terrace = ((d * 1.4).floor() as i64) % 2 == 0;
                if terrace || h > s - 0.35 { pal.accent } else { pal.body }
            }
            Kind::Penitentes => {
                const CELL: f64 = 1.7;
                let (ca, cb) = ((a / CELL).floor() as i64, (b / CELL).floor() as i64);
                let ja = (ca as f64 + 0.25 + 0.5 * r(0x91, ca, cb)) * CELL;
                let jb = (cb as f64 + 0.25 + 0.5 * r(0x92, ca, cb)) * CELL;
                let local = ((a - ja).powi(2) + (b - jb).powi(2)).sqrt();
                let c = (ja * ja + jb * jb).sqrt();
                if c > self.extent || h < -0.4 {
                    return None;
                }
                let spike = self.height * (1.0 - (c / self.extent).powf(1.5)) * (0.45 + 0.55 * r(0x93, ca, cb));
                if h > spike {
                    return None;
                }
                let width = 0.7 * (1.0 - h / spike.max(0.1));
                if local > width {
                    return None;
                }
                if h > spike * 0.75 { pal.accent } else { pal.body }
            }
            Kind::IceSpire => {
                let t = (h / self.height).clamp(0.0, 1.0);
                let width = self.extent * (1.0 - t).powf(1.4) + 0.3;
                if h < -0.5 || d > width {
                    return None;
                }
                if t > 0.7 { pal.accent } else { pal.body }
            }
            Kind::Dune | Kind::Yardang => {
                let (ys, yc) = self.yaw.sin_cos();
                let along = a * yc + b * ys;
                let across = -a * ys + b * yc;
                let length = self.extent;
                let width = if self.kind == Kind::Dune { self.extent * 0.42 } else { self.extent * 0.2 };
                let ta = along / length;
                if ta.abs() > 1.0 {
                    return None;
                }
                let profile = if self.kind == Kind::Dune {
                    // Gentle windward slope, steep lee (slip face).
                    let tb = if across > 0.0 { across / (width * 0.55) } else { across / width };
                    (1.0 - tb * tb).max(0.0) * (1.0 - ta * ta)
                } else {
                    // Streamlined ridge: blunt upwind head, tapering tail.
                    let head = (1.0 - ((ta + 0.35) / 1.35).powi(2)).max(0.0);
                    (1.0 - (across / width).powi(2)).max(0.0).sqrt() * head
                };
                let s = self.height * profile;
                if s <= 0.05 || h > s || h < -self.depth {
                    return None;
                }
                if self.kind == Kind::Yardang && ((h * 1.6).floor() as i64) % 2 == 0 {
                    pal.accent
                } else {
                    pal.body
                }
            }
            Kind::Butte => {
                let t = (h / self.height).clamp(0.0, 1.0);
                let wall = self.extent * (1.0 - 0.12 * t);
                let talus = self.extent * 1.35;
                if h < -self.depth {
                    return None;
                }
                if d <= wall && h <= self.height {
                    // Horizontal strata, capped by a resistant layer.
                    return Some(self.voxel_id(if h > self.height - 1.0 {
                        SEDIMENT
                    } else if ((h * 0.9).floor() as i64) % 3 == 0 {
                        pal.accent
                    } else {
                        pal.body
                    }));
                }
                let scree = (talus - d) / (talus - self.extent) * self.height * 0.28;
                if d < talus && h < scree && h > -0.5 {
                    SEDIMENT
                } else {
                    return None;
                }
            }
            Kind::MushroomRock => {
                let stem = self.extent * 0.38;
                let cap_h = self.height * 0.72;
                let cap = ((d / self.extent).powi(2) + ((h - cap_h) / (self.height * 0.28)).powi(2)) <= 1.0;
                if h < -0.4 || !(cap || (d < stem && h < cap_h)) {
                    return None;
                }
                if cap { pal.accent } else { pal.body }
            }
            Kind::CrystalCluster | Kind::CrystalSpire => {
                let count = if self.kind == Kind::CrystalSpire { 3 } else { 5 + (self.hash % 5) as usize };
                for i in 0..count {
                    let hi = mix64(self.hash ^ (i as u64 + 1).wrapping_mul(0xC7A5));
                    let main = i == 0;
                    let tilt = if main { unit_float(hi) * 0.2 } else { 0.25 + unit_float(hi) * 0.75 };
                    let azimuth = unit_float(hi >> 9) * std::f64::consts::TAU;
                    let dir = (self.up * tilt.cos()
                        + (self.east * azimuth.cos() + self.north * azimuth.sin()) * tilt.sin())
                    .normalize();
                    let length = self.height * if main { 1.0 } else { 0.35 + 0.45 * unit_float(hi >> 17) };
                    let width = if self.kind == Kind::CrystalSpire {
                        (if main { 1.3 } else { 0.6 }) * (self.extent / 4.0)
                    } else {
                        (if main { 1.2 } else { 0.55 + 0.4 * unit_float(hi >> 23) }) * (self.extent / 5.0)
                    };
                    let offset = if main {
                        DVec3::ZERO
                    } else {
                        (self.east * azimuth.cos() + self.north * azimuth.sin()) * (0.6 + unit_float(hi >> 29))
                    };
                    let rel = p - (self.root + offset - self.up * 0.8);
                    let t = rel.dot(dir);
                    if t < 0.0 || t > length {
                        continue;
                    }
                    let perp = (rel - dir * t).length();
                    let tip = length * 0.78;
                    let reach = if t < tip { width } else { width * (1.0 - (t - tip) / (length - tip)) };
                    if perp <= reach.max(0.2) {
                        return Some(self.voxel_id(if t > tip { pal.accent } else { pal.body }));
                    }
                }
                return None;
            }
            Kind::MetalVein => {
                // A weathered blade of host rock along the strike, banded with ore.
                let (ys, yc) = self.yaw.sin_cos();
                let along = (a * yc + b * ys) / self.extent;
                let across = -a * ys + b * yc;
                if along.abs() > 1.0 || h < -self.depth {
                    return None;
                }
                let top = self.height * (1.0 - along * along) * (0.75 + 0.25 * (along * 7.0 + self.yaw).sin());
                let half = 0.9 + 0.5 * (1.0 - along.abs());
                if h > top || across.abs() > half * (1.0 - (h / top.max(0.1)).max(0.0) * 0.5) {
                    return None;
                }
                // Ore seams: thin, slightly dipping layers.
                if ((h + along * 1.5) * 1.3).rem_euclid(2.0) < 0.55 { pal.accent } else { pal.body }
            }
            Kind::ImpactCrater | Kind::Meteorite => {
                let rim_w = self.extent * 0.35;
                if d > self.extent + rim_w || h < -self.depth - 1.5 {
                    return None;
                }
                let floor = -self.depth * (1.0 - (d / self.extent).powi(2)).max(0.0);
                if d < self.extent {
                    if self.kind == Kind::Meteorite {
                        // Buried impactor: a shell of ejecta around an exotic core.
                        let c = (a * a + b * b + (h + self.depth * 0.55).powi(2)).sqrt();
                        if c < 1.3 {
                            return Some(self.voxel_id(pal.accent));
                        }
                        if c < 2.0 {
                            return Some(self.voxel_id(IRON_ORE));
                        }
                    }
                    if h > floor {
                        return if h < self.height + 1.0 { Some(Voxel::AIR) } else { None };
                    }
                    if h > floor - 0.7 {
                        // Melt sheet on the floor; glass patches on radiation worlds.
                        let patch = r(0xA7, (a * 0.5).floor() as i64, (b * 0.5).floor() as i64) < 0.3;
                        if patch || self.kind == Kind::Meteorite { pal.accent } else { pal.body }
                    } else {
                        return None;
                    }
                } else {
                    // Raised rim fading outwards.
                    let lip = self.height * 0.6 * (1.0 - (d - self.extent) / rim_w);
                    if h > lip || h < -0.6 {
                        return None;
                    }
                    pal.body
                }
            }
            Kind::TarPit => {
                let rim = self.extent + 1.2;
                if d > rim || h < -self.depth - 0.8 {
                    return None;
                }
                if d < self.extent {
                    if h > -0.1 {
                        return if h < self.height { Some(Voxel::AIR) } else { None };
                    }
                    // Tar surface with blistered bubbles of tholin crust.
                    let blister = r(0xB1, (a * 0.7).floor() as i64, (b * 0.7).floor() as i64) < 0.12;
                    if h > -0.9 {
                        return Some(self.voxel_id(if blister { pal.body } else { pal.accent }));
                    }
                    pal.body
                } else {
                    if !(-0.8..=0.2).contains(&h) {
                        return None;
                    }
                    pal.body
                }
            }
            Kind::NoduleField => {
                const CELL: f64 = 1.9;
                let (ca, cb) = ((a / CELL).floor() as i64, (b / CELL).floor() as i64);
                if r(0xD0, ca, cb) > 0.55 {
                    return None;
                }
                let ja = (ca as f64 + 0.3 + 0.4 * r(0xD1, ca, cb)) * CELL;
                let jb = (cb as f64 + 0.3 + 0.4 * r(0xD2, ca, cb)) * CELL;
                if (ja * ja + jb * jb).sqrt() > self.extent {
                    return None;
                }
                let size = 0.45 + 0.4 * r(0xD3, ca, cb);
                let q = ((a - ja).powi(2) + (b - jb).powi(2) + (h - size * 0.4).powi(2)).sqrt();
                if q > size {
                    return None;
                }
                pal.body
            }
            Kind::Wreck => {
                // A half-buried hull section of the Comboio Alvorada, broken
                // open on one side, with a supply chest inside.
                let (ys, yc) = self.yaw.sin_cos();
                let along = a * yc + b * ys;
                let across = -a * ys + b * yc;
                let tilt = along * 0.12;
                let hull_r = self.height * 0.55;
                let (cx, ch) = (across, h - hull_r * 0.55 - tilt);
                let radial = (cx * cx + ch * ch).sqrt();
                if along.abs() > self.extent || radial > hull_r + 0.6 {
                    return None;
                }
                let crate_spot = along.abs() < 0.5 && cx.abs() < 0.5 && (ch + hull_r * 0.55 - 0.5).abs() < 0.5;
                if crate_spot {
                    return Some(chest());
                }
                if radial > hull_r - 0.7 {
                    // Torn opening along the upper side and the broken stern.
                    let torn = cx > 0.0 && ch > -0.2 && (along * 1.3).sin() > -0.2;
                    let stern = along > self.extent - 2.0 && r(0xE1, along.floor() as i64, ch.floor() as i64) < 0.5;
                    if torn || stern {
                        return Some(Voxel::AIR);
                    }
                    // Hull plating with titanium ribs every 2.5 m.
                    return Some(self.voxel_id(if along.rem_euclid(2.5) < 0.5 { pal.accent } else { pal.body }));
                }
                if ch < -hull_r * 0.55 {
                    // Deck plating.
                    return Some(self.voxel_id(pal.body));
                }
                return Some(Voxel::AIR);
            }
            Kind::Probe => {
                // Old survey lander: three legs, a body, a mast with a beacon
                // and a sample chest underneath.
                if d > self.extent || h < -0.5 || h > self.height + 0.6 {
                    return None;
                }
                let body = d < 1.2 && (1.3..2.6).contains(&h);
                let mast = d < 0.35 && (2.6..self.height).contains(&h);
                let beacon = d < 0.6 && h >= self.height && h < self.height + 0.6;
                let legs = (0..3).any(|i| {
                    let angle = self.yaw + i as f64 * std::f64::consts::TAU / 3.0;
                    let t = (h / 1.4).clamp(0.0, 1.0);
                    let reach = 2.4 * (1.0 - t) + 0.8 * t;
                    let (la, lb) = (angle.cos() * reach, angle.sin() * reach);
                    ((a - la).powi(2) + (b - lb).powi(2)).sqrt() < 0.4 && h < 1.5
                });
                if d < 0.5 && (0.2..0.8).contains(&h) {
                    return Some(chest());
                }
                if beacon {
                    pal.accent
                } else if body || mast || legs {
                    pal.body
                } else {
                    return None;
                }
            }
        };
        Some(self.voxel_id(id))
    }
}

fn chest() -> Voxel {
    Voxel {
        id: crate::voxel::block::CHEST,
        orientation: 0,
        state_data: super::ruins::LOOT_CHEST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{planet::Planet, star_system::StarSystem};

    /// First v8 body of `class` in a deterministic scan of systems (flesh
    /// worlds excluded: they never carry mineral ecology).
    fn world(class: u8) -> Planet {
        (0..6000u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x4D49), 8, false).planets)
            .find(|p| p.class().id == class && !formation::is_flesh_world(p.seed))
            .unwrap_or_else(|| panic!("no v8 world of class {class}"))
    }

    /// Features found while sampling points around the planet.
    fn features_on(planet: &Planet, want: usize) -> (PlanetGenerator, Vec<Feature>) {
        let generator = PlanetGenerator::new(planet.seed);
        let mut found = Vec::new();
        for i in 0..400u64 {
            let d = DVec3::new(
                unit_float(mix64(i)) - 0.5,
                unit_float(mix64(i ^ 7)) - 0.5,
                unit_float(mix64(i ^ 13)) - 0.5,
            )
            .normalize();
            let at = d * generator.surface_radius(core(d), planet.radius_m);
            found.extend(discover(&generator, planet.radius_m, at, 30.0));
            if found.len() >= want {
                break;
            }
        }
        (generator, found)
    }

    #[test]
    fn each_family_appears_on_its_worlds_and_is_written_into_chunks() {
        for (class, expect) in [
            (9, [Kind::LavaPool, Kind::CinderCone]),
            (7, [Kind::Geyser, Kind::Penitentes]),
            (45, [Kind::Dune, Kind::MushroomRock]),
            (17, [Kind::CrystalCluster, Kind::CrystalSpire]),
            (34, [Kind::Yardang, Kind::Yardang]),
            (60, [Kind::BasaltColumns, Kind::BasaltColumns]),
        ] {
            let planet = world(class);
            assert!(active(planet.seed), "class {class} must be active");
            let (generator, found) = features_on(&planet, 40);
            assert!(found.len() >= 10, "class {class}: only {} features", found.len());
            assert!(
                expect.iter().any(|k| found.iter().any(|f| f.kind == *k)),
                "class {class}: none of {expect:?} in {:?}",
                found.iter().map(|f| f.kind).collect::<Vec<_>>()
            );
            // A real chunk at a feature contains its body material.
            let f = found.iter().find(|f| expect.contains(&f.kind)).unwrap();
            let grid = Grid::new(planet.radius_m);
            let probe = f.root + f.up * (f.height * 0.3).min(2.0);
            let pos = grid.chunk(probe);
            let chunk = ChunkData::generate(pos, &generator, planet.radius_m);
            let want = [f.palette.body, f.palette.accent, f.palette.liquid.unwrap_or(f.palette.body)];
            assert!(
                chunk.voxels().iter().any(|v| want.contains(&v.id)),
                "class {class}: {:?} not written ({want:?})",
                f.kind
            );
        }
    }

    #[test]
    fn part_two_families_appear_on_their_worlds() {
        for (class, expect) in [
            (16, Kind::ImpactCrater),
            (14, Kind::MetalVein),
            (24, Kind::NoduleField),
            (21, Kind::TarPit),
        ] {
            let planet = world(class);
            let (generator, found) = features_on(&planet, 60);
            let f = found
                .iter()
                .find(|f| f.kind == expect)
                .unwrap_or_else(|| panic!("class {class}: no {expect:?}"));
            let grid = Grid::new(planet.radius_m);
            let chunk = ChunkData::generate(grid.chunk(f.root + f.up * 0.5), &generator, planet.radius_m);
            let want = [f.palette.body, f.palette.accent];
            assert!(
                chunk.voxels().iter().any(|v| want.contains(&v.id)),
                "class {class}: {expect:?} not written"
            );
        }
    }

    #[test]
    fn exclusive_resources_live_on_their_signature_worlds() {
        for (class, id) in [
            (17, rb::QUARTZ),
            (18, rb::PURPLE_SILICON),
            (25, rb::FLUORITE),
            (20, rb::BISMUTH),
            (16, rb::IMPACT_GLASS),
            (24, rb::MANGANESE),
        ] {
            let planet = world(class);
            let (_, found) = features_on(&planet, 60);
            assert!(
                found.iter().any(|f| f.palette.body == id || f.palette.accent == id),
                "class {class} never shows resource {id}"
            );
        }
        // Luminous resources emit real block light.
        assert!(Voxel { id: rb::FLUORITE, orientation: 0, state_data: 0 }.emission() > 0);
    }

    #[test]
    fn points_of_interest_hold_loot_and_foreign_meteorite_cores() {
        let mut kinds = std::collections::HashSet::new();
        let mut chest_found = false;
        for class in [14, 45, 7, 17, 60] {
            let planet = world(class);
            let generator = PlanetGenerator::new(planet.seed);
            for i in 0..300u64 {
                let d = DVec3::new(
                    unit_float(mix64(i ^ 0x90)) - 0.5,
                    unit_float(mix64(i ^ 0x91)) - 0.5,
                    unit_float(mix64(i ^ 0x92)) - 0.5,
                )
                .normalize();
                let at = d * generator.surface_radius(core(d), planet.radius_m);
                for f in discover_pois(&generator, planet.radius_m, at, 200.0) {
                    kinds.insert(f.kind);
                    if f.kind == Kind::Meteorite {
                        assert_ne!(Some(f.palette.accent), palette_core_of(class), "foreign core");
                    }
                    if !chest_found && matches!(f.kind, Kind::Wreck | Kind::Probe) {
                        let grid = Grid::new(planet.radius_m);
                        let chunk = ChunkData::generate(grid.chunk(f.root + f.up * 0.5), &generator, planet.radius_m);
                        chest_found = chunk.voxels().iter().any(|v| {
                            v.id == crate::voxel::block::CHEST && v.state_data == super::super::ruins::LOOT_CHEST
                        });
                    }
                }
            }
        }
        assert_eq!(kinds.len(), 3, "all POI kinds appear: {kinds:?}");
        assert!(chest_found, "a wreck or probe holds a loot chest");
    }

    #[test]
    fn living_v7_and_flesh_worlds_get_no_minerals() {
        let living = world(1);
        assert!(!active(living.seed));
        let v7 = (0..400u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s), 7, false).planets)
            .find(|p| p.class().id == 17)
            .unwrap();
        assert!(!active(v7.seed), "v7 worlds are frozen");
    }

    #[test]
    fn landings_are_moved_off_features() {
        let planet = world(60);
        let (generator, found) = features_on(&planet, 5);
        let f = found.first().expect("basalt fields exist");
        let onto = f.root.normalize();
        assert!(blocked(&generator, planet.radius_m, onto));
        let moved = clear_landing(&generator, planet.radius_m, onto);
        assert!(!blocked(&generator, planet.radius_m, moved));
        assert!(moved.angle_between(onto) * planet.radius_m < 110.0, "stays near the marker");
    }

    #[test]
    fn features_are_deterministic() {
        let planet = world(17);
        let (_, a) = features_on(&planet, 20);
        let (_, b) = features_on(&planet, 20);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert_eq!((x.kind, x.hash), (y.kind, y.hash));
            assert_eq!(x.root, y.root);
        }
    }

    #[test]
    #[ignore = "timing probe: chunk generation cost with mineral ecology"]
    fn probe_chunk_cost() {
        for class in [9, 17, 45, 7] {
            let planet = world(class);
            let (generator, found) = features_on(&planet, 30);
            let grid = Grid::new(planet.radius_m);
            let positions: Vec<ChunkPos> = found.iter().take(30).map(|f| grid.chunk(f.root)).collect();
            // Warm every cache (hydrology plans, biome tables) first.
            let mut chunks: Vec<ChunkData> = positions
                .iter()
                .map(|&pos| ChunkData::generate(pos, &generator, planet.radius_m))
                .collect();
            let rounds = 3;
            let t = std::time::Instant::now();
            for _ in 0..rounds {
                for &pos in &positions {
                    let _ = ChunkData::generate(pos, &generator, planet.radius_m);
                }
            }
            let full = t.elapsed().as_secs_f64() * 1000.0 / (rounds * positions.len()) as f64;
            let t = std::time::Instant::now();
            for _ in 0..rounds {
                for (c, &pos) in chunks.iter_mut().zip(&positions) {
                    stamp(c, pos, &generator, planet.radius_m);
                }
            }
            let minerals = t.elapsed().as_secs_f64() * 1000.0 / (rounds * positions.len()) as f64;
            println!(
                "COST class {class}: full chunk {full:.2} ms, minerals {minerals:.2} ms ({:.0}%)",
                minerals * 100.0 / (full - minerals).max(0.01)
            );
        }
    }
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if !active(generator.seed()) {
        return;
    }
    let grid = Grid::new(radius);
    let center = grid.chunk_center(pos);
    let surface = generator.surface_radius(core(center), radius);
    if (center.length() - surface).abs() > 40.0 {
        return;
    }
    for feature in discover(generator, radius, center, 28.0) {
        let reach = feature.extent * 1.35 + 1.5;
        if feature.root.distance(center) > 28.0 + reach + feature.height {
            continue;
        }
        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let probe = grid
                    .chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 0.0)
                    .normalize()
                    * feature.root.length();
                if probe.distance(feature.root) > reach + 1.0 {
                    continue;
                }
                // Height above the root is monotone along the radial cell
                // column: only visit the z cells inside the feature's band.
                let h_at = |z: f64| {
                    (grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z) - feature.root)
                        .dot(feature.up)
                };
                let (h0, h1) = (h_at(0.0), h_at(CHUNK_SIZE as f64));
                let per_cell = (h1 - h0) / CHUNK_SIZE as f64;
                let (lo, hi) = (-feature.depth - 1.0, feature.height + 1.5);
                let (z0, z1) = if per_cell.abs() < 1e-9 {
                    (0, CHUNK_SIZE)
                } else {
                    let a = (lo - h0) / per_cell;
                    let b = (hi - h0) / per_cell;
                    let (a, b) = if a < b { (a, b) } else { (b, a) };
                    (
                        (a.floor() as i64 - 1).clamp(0, CHUNK_SIZE as i64) as usize,
                        (b.ceil() as i64 + 1).clamp(0, CHUNK_SIZE as i64) as usize,
                    )
                };
                for z in z0..z1 {
                    let p = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                    if let Some(voxel) = feature.voxel(p) {
                        // Hollows never open air pockets under a sea.
                        if voxel == Voxel::AIR && chunk.get(x, y, z).is_liquid() {
                            continue;
                        }
                        chunk.set(x, y, z, voxel);
                    }
                }
            }
        }
    }
}
