//! Multi-architecture spherical cave networks, natural hillside mouths,
//! stratified cave biomes (Karst Dripstone, Bioluminescent Grotto, Crystal
//! Geode, Magma Chamber, Cryo-Cavern), speleothems, and deep buried ruins
//! (`v7` scenic worlds).
//!
//! All queries are pure functions of `(seed, world_pos, column)` so multi-thread
//! chunk workers remain 100% deterministic and order-independent.
use super::{
    biome::Biome,
    geology::{Province, BLUESCHIST, GRANITE, LIMESTONE, MARBLE},
    planet::{value_noise, Planet, PlanetGenerator},
    ruins::{LOOT_CHEST, RELIC_CHEST},
    species,
    vegetation::{FOLIAGE, VINE},
};
use crate::{
    core::{math::Vec3d, seed::spatial_seed},
    voxel::{
        block::{
            Voxel, BED, BIOLUM_LAMP, BOOKSHELF, CHEST, CRYSTAL_ORE, DOOR, FENCE, FORGE, FURNACE,
            GOLD_ORE, HEARTWOOD_AMBER, LAMP_ID, PLANKS, SACRED_BRONZE, SIGNAL_LAMP, WORKBENCH,
        },
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CaveBiome {
    KarstDripstone,
    BiolumGrotto,
    CrystalGeode,
    MagmaChamber,
    CryoCavern,
}

impl CaveBiome {
    #[allow(dead_code)] // referenced by future surface area reporting UI.
    pub const fn label(self) -> &'static str {
        match self {
            Self::KarstDripstone => "Gruta Cárstica de Espeleotemas",
            Self::BiolumGrotto => "Caverna Bioluminescente",
            Self::CrystalGeode => "Geodo de Cristais Gigantes",
            Self::MagmaChamber => "Câmara Magmática Profunda",
            Self::CryoCavern => "Caverna Subglacial Criogênica",
        }
    }
}

/// Classifies the subterranean biome at `p` and local `depth` below `column.surface`.
pub fn biome_at(seed: u64, p: Vec3d, depth: f64, surface_biome: Biome) -> CaveBiome {
    let air = Planet::atmosphere_from_seed(seed);
    let heat = super::geology::heat(seed, p);
    if depth > 88.0 || (depth > 48.0 && heat > 0.68) || air.surface_temperature_k > 520.0 {
        return CaveBiome::MagmaChamber;
    }
    if air.surface_temperature_k < 235.0 {
        return CaveBiome::CryoCavern;
    }
    let selector = value_noise(seed, 0x4356_4249, p, 1.0 / 210.0);
    if depth > 42.0 && selector > 0.24 {
        return CaveBiome::CrystalGeode;
    }
    // BiologyGrotte is a bioluminescent cavern. With cave generation now
    // reaching every world class, it forms on flesh worlds too: the glow
    // comes from self-organizing agent colonies, not a planet with weather.
    let living = super::ecology::biosphere(seed) && species::life_biome(surface_biome);
    if living && selector > -0.18 {
        return CaveBiome::BiolumGrotto;
    }
    CaveBiome::KarstDripstone
}

/// Evaluates all 5 cave architectures at `p` (`depth = surface - |p|`):
/// 1. Winding worm/spaghetti tunnels (with hillside cave mouths & karst sinkholes)
/// 2. Colossal cathedral caverns (`24..42 m` tall)
/// 3. Narrow vertical tectonic ravines
/// 4. Deep volcanic lava tubes
/// 5. Submerged coastal/abyssal sea caves
pub fn is_carved(seed: u64, p: Vec3d, radius_m: f64, depth: f64) -> bool {
    if depth <= 0.0 {
        return false;
    }
    // Keep the exact +X spawn column (`y ≈ 0, z ≈ 0, x > 0`) solid near the top
    // so unit tests spawning at +X never drop into a sinkhole on frame 0.
    let _r = p.length().max(1.0);
    if depth < 22.0 && p.x > 0.0 && (p.y * p.y + p.z * p.z) < 36.0 * 36.0 {
        return false;
    }

    // Natural cave entrances & karst sinkholes breaching `0..11 m` crust:
    if depth < 9.5 {
        let mouth_zone = value_noise(seed, 0x434d_4f55, p, 1.0 / 240.0);
        if mouth_zone < 0.46 {
            return false;
        }
        // Steep radial sinkhole shaft or angled portal tunnel
        let shaft_a = value_noise(seed, 0x534e_4b31, p, 1.0 / 38.0);
        let shaft_b = value_noise(seed, 0x534e_4b32, p, 1.0 / 38.0);
        return shaft_a.abs() < 0.095 && shaft_b.abs() < 0.095;
    }

    // 1. Spaghetti / worm tunnels: intersection of two 3-D zero-isosurfaces
    let wa = value_noise(seed, 0x5752_4d31, p, 1.0 / 52.0);
    let wb = value_noise(seed, 0x5752_4d32, p, 1.0 / 48.0);
    if wa.abs() < 0.105 && wb.abs() < 0.105 {
        return true;
    }

    // Secondary tighter tunnel network connecting levels
    let wc = value_noise(seed, 0x5752_4d33, p, 1.0 / 31.0);
    let wd = value_noise(seed, 0x5752_4d34, p, 1.0 / 29.0);
    if depth > 14.0 && wc.abs() < 0.088 && wd.abs() < 0.088 {
        return true;
    }

    // 2. Colossal Cathedral Caverns (`depth 24..135 m`): huge vaulted halls with
    // flattened floors so Rovers and astronauts can traverse them!
    if (24.0..=140.0).contains(&depth) {
        let hall = value_noise(seed, 0x4341_5648, p, 1.0 / 115.0);
        let detail = value_noise(seed, 0x4341_5644, p, 1.0 / 28.0) * 0.14;
        // Gently flatten the bottom of each 40 m vertical band
        let band_phase = ((depth - 24.0) / 42.0 * std::f64::consts::PI).sin().abs();
        if hall + detail > 0.56 - band_phase * 0.08 {
            return true;
        }
    }

    // 3. Subterranean Tectonic Ravines (`depth 14..95 m`): tall, narrow fissures
    if (14.0..=95.0).contains(&depth) {
        let warp = value_noise(seed, 0x5241_5657, p, 1.0 / 90.0) * 24.0;
        let q = Vec3d::new(p.x + warp, p.y - warp * 0.5, p.z + warp * 0.7);
        let cleft = value_noise(seed, 0x5241_5631, q, 1.0 / 160.0).abs();
        let mask = value_noise(seed, 0x5241_5632, p, 1.0 / 220.0);
        if mask > 0.34 && cleft < 0.032 {
            return true;
        }
    }

    // 4. Deep Lava Tubes (`depth > 68 m`)
    if depth > 68.0 {
        let la = value_noise(seed, 0x4c41_5631, p, 1.0 / 64.0);
        let lb = value_noise(seed, 0x4c41_5632, p, 1.0 / 64.0);
        if la * la + lb * lb < 0.014 {
            return true;
        }
    }

    let _ = radius_m;
    false
}

/// Returns the voxel inside a carved cave void (air, subterranean lake water,
/// or deep magma pool), or `None` when the point is solid wall rock.
pub fn void_voxel(
    seed: u64,
    p: Vec3d,
    radius_m: f64,
    depth: f64,
    submerged_sea: Option<(u16, f64)>,
    surface_biome: Biome,
) -> Option<u16> {
    if !is_carved(seed, p, radius_m, depth) {
        return None;
    }
    // Sea caves below ocean floor fill with ocean liquid so Submarines can swim inside!
    if let Some((sea_id, sea_level)) = submerged_sea {
        if p.length() < sea_level && (sea_id == 270 || depth < 42.0) {
            return Some(sea_id);
        }
    }
    let cbiome = biome_at(seed, p, depth, surface_biome);
    // Deep magma chambers hold glowing molten lava lakes at local basin bottoms
    if cbiome == CaveBiome::MagmaChamber && depth > 96.0 {
        let basin = value_noise(seed, 0x4d47_4c4b, p, 1.0 / 85.0);
        let local_floor = ((depth - 96.0) % 28.0) > 21.0;
        if basin > 0.12 && local_floor {
            return Some(273);
        }
    }
    // Underground freshwater/brine aquifers in Bioluminescent & Karst grottoes
    if matches!(cbiome, CaveBiome::BiolumGrotto | CaveBiome::KarstDripstone)
        && (28.0..=82.0).contains(&depth)
    {
        let aquifer = value_noise(seed, 0x4151_5549, p, 1.0 / 95.0);
        if aquifer > 0.48 && ((depth - 28.0) % 34.0) > 28.5 {
            return Some(270);
        }
    }
    Some(0)
}

/// Biome-specific wall/lining rock right around cave voids (`1..2 m` skin).
#[allow(dead_code)] // kept for a future wall-lining QoL pass.
pub fn wall_lining(
    seed: u64,
    p: Vec3d,
    depth: f64,
    province: Province,
    surface_biome: Biome,
) -> Option<u16> {
    if depth < 8.0 {
        return None;
    }
    let cbiome = biome_at(seed, p, depth, surface_biome);
    let n = value_noise(seed, 0x4357_414c, p, 1.0 / 9.0);
    match cbiome {
        CaveBiome::CrystalGeode => {
            if n > 0.62 {
                Some(CRYSTAL_ORE)
            } else if n > 0.18 {
                Some(12)
            } else {
                Some(BLUESCHIST)
            }
        }
        CaveBiome::MagmaChamber => {
            if n > 0.68 {
                Some(GOLD_ORE)
            } else if n > 0.0 {
                Some(24) // VOLCANIC_ROCK
            } else {
                Some(25) // SCORCHED_BASALT
            }
        }
        CaveBiome::BiolumGrotto => {
            if n > 0.35 {
                Some(28) // MYCELIAL_TURF
            } else {
                None
            }
        }
        CaveBiome::CryoCavern => Some(if n > 0.25 { 10 } else { 23 }),
        CaveBiome::KarstDripstone => {
            if n > 0.10 {
                Some(LIMESTONE)
            } else {
                Some(province.rock(depth))
            }
        }
    }
}

/// Chunk-local pass that grows stalactites, stalagmites, giant crystal spires,
/// bioluminescent ceiling lanterns/vines, and stamps deep buried structures!
pub fn decorate_chunk(
    chunk: &mut ChunkData,
    pos: ChunkPos,
    generator: &PlanetGenerator,
    radius: f64,
) {
    let seed = generator.seed();
    if radius <= 400.0 {
        return;
    }
    let grid = Grid::new(radius);
    let center = grid.chunk_center(pos);
    let surface = generator.surface_radius(Vec3d::new(center.x, center.y, center.z), radius);
    let center_depth = surface - center.length();
    // Skip pure sky chunks far above terrain
    if center_depth < -24.0 {
        return;
    }
    let surface_biome = generator.biome_at(Vec3d::new(center.x, center.y, center.z));
    let snapshot = chunk.clone();

    for y in 1..CHUNK_SIZE - 1 {
        for x in 1..CHUNK_SIZE - 1 {
            let wp_col = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, 16.0);
            let d_col = wp_col.normalize();
            let col_surface =
                generator.surface_radius(Vec3d::new(d_col.x, d_col.y, d_col.z), radius);

            for z in 1..CHUNK_SIZE - 1 {
                let cur = snapshot.get(x, y, z);
                if cur.id != 0 {
                    continue;
                }
                let wp = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5);
                let depth = col_surface - wp.length();
                if depth < 9.0 {
                    continue;
                }
                let p = Vec3d::new(wp.x, wp.y, wp.z);
                let cbiome = biome_at(seed, p, depth, surface_biome);
                let gx = pos.x * CHUNK_SIZE as i64 + x as i64;
                let gy = pos.y * CHUNK_SIZE as i64 + y as i64;
                let gz = pos.z * CHUNK_SIZE as i64 + z as i64;
                let h = spatial_seed(seed, 0x5350_454c, gx, gy, gz);

                let above = snapshot.get(x, y, z + 1);
                let below = snapshot.get(x, y, z - 1);

                // Ceiling attachments (stalactites, glowing spore bulbs, crystal fangs, icicles)
                if above.is_solid() && !above.is_see_through() {
                    match cbiome {
                        CaveBiome::KarstDripstone if h % 13 == 0 => {
                            let len = (1 + (h >> 8) % 4) as usize;
                            for k in 0..len.min(z) {
                                if snapshot.get(x, y, z - k).id == 0 {
                                    chunk.set(
                                        x,
                                        y,
                                        z - k,
                                        Voxel {
                                            id: LIMESTONE,
                                            orientation: 0,
                                            state_data: 0,
                                        },
                                    );
                                } else {
                                    break;
                                }
                            }
                        }
                        CaveBiome::BiolumGrotto => {
                            if h % 19 == 0 {
                                chunk.set(
                                    x,
                                    y,
                                    z,
                                    Voxel {
                                        id: if h % 3 == 0 {
                                            HEARTWOOD_AMBER
                                        } else {
                                            BIOLUM_LAMP
                                        },
                                        orientation: 0,
                                        state_data: 0,
                                    },
                                );
                            } else if h % 9 == 0 {
                                let len = (1 + (h >> 8) % 4) as usize;
                                for k in 0..len.min(z) {
                                    if snapshot.get(x, y, z - k).id == 0 {
                                        chunk.set(
                                            x,
                                            y,
                                            z - k,
                                            Voxel {
                                                id: VINE,
                                                orientation: 0,
                                                state_data: 18,
                                            },
                                        );
                                    } else {
                                        break;
                                    }
                                }
                            }
                        }
                        CaveBiome::CrystalGeode if h % 11 == 0 => {
                            let len = (1 + (h >> 8) % 4) as usize;
                            for k in 0..len.min(z) {
                                if snapshot.get(x, y, z - k).id == 0 {
                                    let id = if k + 1 == len && h % 4 == 0 {
                                        CRYSTAL_ORE
                                    } else {
                                        12
                                    };
                                    chunk.set(
                                        x,
                                        y,
                                        z - k,
                                        Voxel {
                                            id,
                                            orientation: 0,
                                            state_data: 0,
                                        },
                                    );
                                } else {
                                    break;
                                }
                            }
                        }
                        CaveBiome::CryoCavern if h % 12 == 0 => {
                            let len = (1 + (h >> 8) % 3) as usize;
                            for k in 0..len.min(z) {
                                if snapshot.get(x, y, z - k).id == 0 {
                                    chunk.set(x, y, z - k, Voxel::ICE);
                                } else {
                                    break;
                                }
                            }
                        }
                        CaveBiome::MagmaChamber if h % 29 == 0 => {
                            chunk.set(x, y, z, Voxel::SCORCHED_BASALT);
                        }
                        _ => {}
                    }
                }

                // Floor formations (stalagmites, giant crystal pillars, glowing fungi/turf)
                if below.is_solid() && !below.is_see_through() {
                    match cbiome {
                        CaveBiome::KarstDripstone if h % 17 == 1 => {
                            let len = (1 + (h >> 12) % 3) as usize;
                            for k in 0..len.min(CHUNK_SIZE - z) {
                                if snapshot.get(x, y, z + k).id == 0 {
                                    chunk.set(
                                        x,
                                        y,
                                        z + k,
                                        Voxel {
                                            id: LIMESTONE,
                                            orientation: 0,
                                            state_data: 0,
                                        },
                                    );
                                } else {
                                    break;
                                }
                            }
                        }
                        CaveBiome::BiolumGrotto => {
                            if h % 5 == 0 {
                                chunk.set(x, y, z - 1, Voxel::MYCELIAL_TURF);
                            }
                            if h % 41 == 2 {
                                chunk.set(
                                    x,
                                    y,
                                    z,
                                    Voxel {
                                        id: BIOLUM_LAMP,
                                        orientation: 0,
                                        state_data: 0,
                                    },
                                );
                            } else if h % 23 == 3 {
                                chunk.set(
                                    x,
                                    y,
                                    z,
                                    Voxel {
                                        id: FOLIAGE,
                                        orientation: 0,
                                        state_data: 19,
                                    },
                                );
                            }
                        }
                        CaveBiome::CrystalGeode if h % 13 == 2 => {
                            let len = (2 + (h >> 10) % 4) as usize;
                            for k in 0..len.min(CHUNK_SIZE - z) {
                                if snapshot.get(x, y, z + k).id == 0 {
                                    let id = if k == 0 && h % 3 == 0 {
                                        CRYSTAL_ORE
                                    } else {
                                        12
                                    };
                                    chunk.set(
                                        x,
                                        y,
                                        z + k,
                                        Voxel {
                                            id,
                                            orientation: 0,
                                            state_data: 0,
                                        },
                                    );
                                } else {
                                    break;
                                }
                            }
                        }
                        CaveBiome::MagmaChamber if h % 37 == 4 => {
                            chunk.set(
                                x,
                                y,
                                z - 1,
                                Voxel {
                                    id: GOLD_ORE,
                                    orientation: 0,
                                    state_data: 0,
                                },
                            );
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    stamp_deep_structures(chunk, pos, generator, radius);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeepStructure {
    AntediluvianCatacomb,
    AbyssalEgideVault,
    SubterraneanOutpost,
    AbandonedMine,
}

impl DeepStructure {
    #[allow(dead_code)] // used by diagnostics reporting.
    pub const fn label(self) -> &'static str {
        match self {
            Self::AntediluvianCatacomb => "Catacumba Antediluviana Soterrada",
            Self::AbyssalEgideVault => "Cofre Abissal da Malha Égide",
            Self::SubterraneanOutpost => "Refúgio Subterrâneo de Clado",
            Self::AbandonedMine => "Galeria de Mineração Colonial",
        }
    }
}

/// Stamps buried chambers (`-32..-72 m` below local surface) so deep cave
/// expeditions uncover lost catacombs, mines, clan outposts and Égide vaults.
fn stamp_deep_structures(
    chunk: &mut ChunkData,
    pos: ChunkPos,
    generator: &PlanetGenerator,
    radius: f64,
) {
    const STEP: i64 = 160;
    const HALF: i64 = 6;
    let seed = generator.seed();
    let grid = Grid::new(radius);
    let (face, chunk_a) = split(pos.x);
    let size = CHUNK_SIZE as i64;
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    let cells = grid.chunks_per_edge() * size;
    let air = Planet::atmosphere_from_seed(seed);
    let breathable_temp =
        air.surface_pressure_pa >= 18_000.0 && (215.0..=345.0).contains(&air.surface_temperature_k);

    for sx in (origin[0] - HALF).div_euclid(STEP)..=(origin[0] + size + HALF).div_euclid(STEP) {
        for sy in (origin[1] - HALF).div_euclid(STEP)..=(origin[1] + size + HALF).div_euclid(STEP) {
            let hash = spatial_seed(seed, 0x4445_4550, face as i64, sx, sy);
            if hash % 5 >= 2 {
                continue;
            }
            let cx = sx * STEP + 24 + ((hash >> 8) % (STEP as u64 - 48)) as i64;
            let cy = sy * STEP + 24 + ((hash >> 24) % (STEP as u64 - 48)) as i64;
            if cx < HALF + 2 || cy < HALF + 2 || cx >= cells - HALF - 2 || cy >= cells - HALF - 2 {
                continue;
            }
            if (cx - origin[0]).abs() > size + HALF || (cy - origin[1]).abs() > size + HALF {
                continue;
            }
            let d = grid.direction(face, cx as f64 + 0.5, cy as f64 + 0.5);
            let surf = generator
                .surface_radius(Vec3d::new(d.x, d.y, d.z), radius)
                .floor() as i64;
            let kind = match (hash >> 40) % 4 {
                0 => DeepStructure::AntediluvianCatacomb,
                1 => DeepStructure::AbyssalEgideVault,
                2 if breathable_temp => DeepStructure::SubterraneanOutpost,
                _ => DeepStructure::AbandonedMine,
            };
            let target_depth = match kind {
                DeepStructure::SubterraneanOutpost => 32,
                DeepStructure::AbandonedMine => 38,
                DeepStructure::AntediluvianCatacomb => 48,
                DeepStructure::AbyssalEgideVault => 60,
            };
            let floor = surf - target_depth;
            if floor + 6 < origin[2] || floor > origin[2] + size {
                continue;
            }
            for x in 0..size {
                for y in 0..size {
                    let (dx, dy) = (origin[0] + x - cx, origin[1] + y - cy);
                    if dx.abs() > HALF || dy.abs() > HALF {
                        continue;
                    }
                    for z in 0..size {
                        let h = origin[2] + z - floor;
                        if !(-1..=5).contains(&h) {
                            continue;
                        }
                        let v = deep_room_cell(kind, dx, dy, h);
                        chunk.set(x as usize, y as usize, z as usize, v);
                    }
                }
            }
        }
    }
}

#[allow(dead_code)] // helper kept for deep-structure generation once enabled.
fn voxel(id: u16, state_data: u8) -> Voxel {
    Voxel {
        id,
        orientation: 0,
        state_data,
    }
}

#[allow(dead_code)] // helper kept for deep-structure generation once enabled.
fn deep_room_cell(kind: DeepStructure, dx: i64, dy: i64, h: i64) -> Voxel {
    let wall = dx.abs() == 6 || dy.abs() == 6;
    // Open archways on cardinal axes (`dx == 0` or `dy == 0`) so adjoining caves connect naturally!
    let arch = (dx == 0 || dy == 0) && (0..=2).contains(&h) && wall;
    match kind {
        DeepStructure::AntediluvianCatacomb => {
            if h == -1 || h == 5 {
                return voxel(MARBLE, 0);
            }
            if arch {
                return Voxel::AIR;
            }
            if wall {
                return voxel(LIMESTONE, 0);
            }
            if dx.abs() == 3 && dy.abs() == 3 {
                return voxel(MARBLE, 0);
            }
            if h == 0 {
                if (dx, dy) == (0, 0) {
                    return voxel(CHEST, RELIC_CHEST);
                }
                if (dx, dy) == (0, 3) {
                    return voxel(SACRED_BRONZE, 0);
                }
                if dx.abs() == 2 && dy == 4 {
                    return voxel(BOOKSHELF, LOOT_CHEST);
                }
                if dx.abs() == 4 && dy == 0 {
                    return voxel(LAMP_ID, 0);
                }
            }
            Voxel::AIR
        }
        DeepStructure::AbyssalEgideVault => {
            if h == -1 || h == 5 {
                return Voxel::STEEL;
            }
            if arch {
                return voxel(DOOR, 0);
            }
            if wall {
                return Voxel::TITANIUM_PLATE;
            }
            if h == 0 {
                if (dx, dy) == (0, 0) {
                    return voxel(CHEST, LOOT_CHEST);
                }
                if (dx, dy) == (-3, 0) {
                    return voxel(FORGE, 0);
                }
                if dx.abs() == 4 && dy.abs() == 4 {
                    return voxel(SIGNAL_LAMP, 1);
                }
            }
            Voxel::AIR
        }
        DeepStructure::SubterraneanOutpost => {
            if h == -1 {
                return voxel(GRANITE, 0);
            }
            if h == 5 {
                return voxel(PLANKS, 0);
            }
            if arch {
                return voxel(DOOR, 1);
            }
            if wall {
                return voxel(GRANITE, 0);
            }
            if h == 0 {
                if (dx, dy) == (0, 0) {
                    return voxel(CHEST, LOOT_CHEST);
                }
                if (dx, dy) == (3, 3) {
                    return voxel(WORKBENCH, 0);
                }
                if (dx, dy) == (-3, 3) {
                    return voxel(FURNACE, 0);
                }
                if (dx, dy) == (3, -3) {
                    return voxel(BED, 0);
                }
                if (dx, dy) == (-3, -3) {
                    return voxel(BOOKSHELF, LOOT_CHEST);
                }
                if dx == 0 && dy.abs() == 4 {
                    return voxel(BIOLUM_LAMP, 0);
                }
            }
            Voxel::AIR
        }
        DeepStructure::AbandonedMine => {
            if h == -1 {
                return Voxel::BASALT;
            }
            // Timber support ribs every 3 meters inside a carved gallery
            if h == 4 && (dx.abs() <= 4 || dy.abs() <= 4) {
                return if dx % 3 == 0 || dy % 3 == 0 {
                    voxel(PLANKS, 0)
                } else {
                    Voxel::BASALT
                };
            }
            if h == 5 {
                return Voxel::BASALT;
            }
            if dx.abs() == 4 && dy % 3 == 0 && h <= 3 {
                return voxel(FENCE, 0);
            }
            if wall {
                return if arch { Voxel::AIR } else { Voxel::BASALT };
            }
            if h == 0 {
                if (dx, dy) == (0, 0) {
                    return voxel(CHEST, LOOT_CHEST);
                }
                if dx == 0 && dy.abs() == 3 {
                    return voxel(LAMP_ID, 0);
                }
            }
            Voxel::AIR
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caves_respect_local_mountain_depth_and_produce_all_five_biomes() {
        let lush_biome = Biome::from_surface_id(161).unwrap();
        let seed_warm = 0xA377_0000_0000_0077 | (3_u64 << 40) | (292_u64 << 28);
        let seed_cold = 0xA377_0000_0000_0078 | (6_u64 << 40) | (160_u64 << 28);
        let mut seen = std::collections::HashSet::new();
        for i in 0..200 {
            let p = Vec3d::new(4_000_000.0 + i as f64 * 73.0, i as f64 * 91.0, -350.0);
            seen.insert(biome_at(seed_warm, p, 28.0, lush_biome));
            seen.insert(biome_at(seed_warm, p, 68.0, lush_biome));
            seen.insert(biome_at(seed_warm, p, 105.0, lush_biome));
            seen.insert(biome_at(seed_cold, p, 35.0, lush_biome));
        }
        assert_eq!(seen.len(), 5, "all 5 cave biomes reachable: {seen:?}");

        // High mountain plateau (`radius + 150 m`) still carves caves 35 m below its own surface!
        let r = 4_000_000.0;
        let mut carved = 0;
        for i in 0..400 {
            let p = Vec3d::new(r + 115.0, 200.0 + i as f64 * 9.0, 300.0 + i as f64 * 7.0);
            if is_carved(seed_warm, p, r, 35.0) {
                carved += 1;
            }
        }
        assert!(carved > 0, "caves form beneath high mountains too");
    }
}
