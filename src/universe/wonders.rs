//! Extraordinary world discoveries ("Maravilhas & Vestígios da Diáspora") on v7
//! scenic worlds, strictly grounded in Hard Sci-Fi & Earth-descended history:
//! - Bio-engineered Colossal Trees (`Sequoia yggdrasilis`, 44 m tall)
//! - Ruined Orthodox, Catholic and Protestant Cathedrals with subterranean crypts
//! - Ancient Neo-Canaanite Temples to Baal-Hadad (pre-War technocratic Égide cult)
//! - Inhabited villages of the 5 genetically adapted post-human clades:
//!   Kobolds (`H. draconis`), Goblins (`H. troglodytes`), Gnomos (`H. nanus`),
//!   Fadas (`H. volatilis`) and Teriantropos (`H. therian`).
use super::{
    biome::Biome,
    geology::{GRANITE, LIMESTONE, MARBLE, SANDSTONE},
    planet::PlanetGenerator,
    ruins::{LOOT_CHEST, RELIC_CHEST},
    species,
    vegetation::{BARK, FOLIAGE, VINE},
};
use crate::{
    core::{math::Vec3d, seed::spatial_seed},
    voxel::{
        block::{
            Voxel, BED, BIOLUM_LAMP, BOOKSHELF, CHEST, DOOR, FENCE, FORGE, FURNACE, GLASS,
            HEARTWOOD_AMBER, LAMP_ID, PLANKS, SACRED_BRONZE, STAINED_GLASS, STAIRS, WORKBENCH,
        },
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};
use glam::DVec3;

const WONDER_STEP: i64 = 256;
const MAX_HALF: i64 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WonderKind {
    ColossalTree,
    OrthodoxCathedral,
    CatholicCathedral,
    ProtestantCathedral,
    BaalTemple,
    VillageKobold,
    VillageGoblin,
    VillageGnome,
    VillageFairy,
    VillageTherian,
}

impl WonderKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::ColossalTree => "Árvore Colossal Bioengenheirada",
            Self::OrthodoxCathedral => "Catedral Ortodoxa em Ruínas",
            Self::CatholicCathedral => "Catedral Católica Gótica em Ruínas",
            Self::ProtestantCathedral => "Catedral Protestante em Ruínas",
            Self::BaalTemple => "Templo Antigo a Baal-Hadad",
            Self::VillageKobold => "Vila de Kobolds (H. draconis)",
            Self::VillageGoblin => "Vila de Goblins (H. troglodytes)",
            Self::VillageGnome => "Vila de Gnomos (H. nanus)",
            Self::VillageFairy => "Vila de Fadas (H. volatilis)",
            Self::VillageTherian => "Vila Teriantropa (H. therian)",
        }
    }

    pub const fn is_village(self) -> bool {
        matches!(
            self,
            Self::VillageKobold
                | Self::VillageGoblin
                | Self::VillageGnome
                | Self::VillageFairy
                | Self::VillageTherian
        )
    }

    pub const fn half_extent(self) -> i64 {
        match self {
            Self::ColossalTree => 15,
            Self::VillageKobold
            | Self::VillageGoblin
            | Self::VillageGnome
            | Self::VillageFairy
            | Self::VillageTherian => 14,
            Self::CatholicCathedral | Self::OrthodoxCathedral | Self::BaalTemple => 12,
            Self::ProtestantCathedral => 11,
        }
    }

    pub const fn vertical_bounds(self) -> (i64, i64) {
        match self {
            Self::ColossalTree => (-4, 44),
            Self::ProtestantCathedral => (-6, 25),
            Self::CatholicCathedral => (-6, 24),
            Self::OrthodoxCathedral => (-6, 22),
            Self::BaalTemple => (-8, 15),
            Self::VillageFairy => (-2, 11),
            Self::VillageKobold
            | Self::VillageGoblin
            | Self::VillageGnome
            | Self::VillageTherian => (-4, 8),
        }
    }
}

fn voxel(id: u16, state_data: u8) -> Voxel {
    Voxel {
        id,
        orientation: 0,
        state_data,
    }
}

pub fn kind_for(planet_seed: u64, site_seed: u64, biome: Biome) -> WonderKind {
    let lush = species::life_biome(biome) && !super::formation::is_flesh_world(planet_seed);
    if lush && site_seed % 5 == 0 {
        return WonderKind::ColossalTree;
    }
    match (site_seed >> 4) % 9 {
        0 => WonderKind::OrthodoxCathedral,
        1 => WonderKind::CatholicCathedral,
        2 => WonderKind::ProtestantCathedral,
        3 => WonderKind::BaalTemple,
        4 => WonderKind::VillageKobold,
        5 => WonderKind::VillageGoblin,
        6 => WonderKind::VillageGnome,
        7 => {
            if lush {
                WonderKind::VillageFairy
            } else {
                WonderKind::VillageGnome
            }
        }
        _ => WonderKind::VillageTherian,
    }
}

fn center(seed: u64, face: usize, sx: i64, sy: i64) -> Option<(i64, i64)> {
    if !super::formation::scenic(seed) {
        return None;
    }
    let hash = spatial_seed(seed, 0x574f_4e44, face as i64, sx, sy);
    if hash % 5 >= 3 || !super::formation::structure_keep(seed, hash) {
        return None;
    }
    let margin = 36_i64;
    let span = (WONDER_STEP - margin * 2) as u64;
    let c = (
        sx * WONDER_STEP + margin + ((hash >> 8) % span) as i64,
        sy * WONDER_STEP + margin + ((hash >> 32) % span) as i64,
    );
    (!super::ruins::overlaps_ruin(seed, face, c.0, c.1, 36)).then_some(c)
}

fn ground_and_biome(
    grid: Grid,
    generator: &PlanetGenerator,
    radius: f64,
    face: usize,
    c: (i64, i64),
) -> Option<(i64, Biome)> {
    let d = grid.direction(face, c.0 as f64 + 0.5, c.1 as f64 + 0.5);
    let core = Vec3d::new(d.x, d.y, d.z);
    if generator.liquid_over(core, radius).is_some() {
        return None;
    }
    let surface = generator.surface_radius(core, radius);
    let biome = generator.biome_at(Vec3d::new(d.x * surface, d.y * surface, d.z * surface));
    Some((surface.floor() as i64, biome))
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    let planet_seed = generator.seed();
    if radius <= 400.0 || !super::formation::scenic(planet_seed) {
        return;
    }
    let grid = Grid::new(radius);
    let (face, chunk_a) = split(pos.x);
    let size = CHUNK_SIZE as i64;
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    let cells = grid.chunks_per_edge() * size;
    let sx_lo = (origin[0] - MAX_HALF).div_euclid(WONDER_STEP);
    let sx_hi = (origin[0] + size + MAX_HALF).div_euclid(WONDER_STEP);
    let sy_lo = (origin[1] - MAX_HALF).div_euclid(WONDER_STEP);
    let sy_hi = (origin[1] + size + MAX_HALF).div_euclid(WONDER_STEP);
    for sx in sx_lo..=sx_hi {
        for sy in sy_lo..=sy_hi {
            let Some(c) = center(planet_seed, face, sx, sy) else {
                continue;
            };
            if c.0 < MAX_HALF + 2
                || c.1 < MAX_HALF + 2
                || c.0 >= cells - MAX_HALF - 2
                || c.1 >= cells - MAX_HALF - 2
            {
                continue;
            }
            let Some((floor, biome)) = ground_and_biome(grid, generator, radius, face, c) else {
                continue;
            };
            let site_seed = spatial_seed(planet_seed, 0x5744_5345, face as i64, c.0, c.1);
            let kind = kind_for(planet_seed, site_seed, biome);
            let half = kind.half_extent();
            if (c.0 - origin[0]).abs() > size + half || (c.1 - origin[1]).abs() > size + half {
                continue;
            }
            let (min_h, max_h) = kind.vertical_bounds();
            if floor + max_h < origin[2] || floor + min_h >= origin[2] + size {
                continue;
            }
            build_wonder(chunk, origin, c, floor, site_seed, kind);
        }
    }
}

fn build_wonder(
    chunk: &mut ChunkData,
    origin: [i64; 3],
    c: (i64, i64),
    floor: i64,
    seed: u64,
    kind: WonderKind,
) {
    let size = CHUNK_SIZE as i64;
    let half = kind.half_extent();
    let (min_h, max_h) = kind.vertical_bounds();
    for x in 0..size {
        for y in 0..size {
            let (dx, dy) = (origin[0] + x - c.0, origin[1] + y - c.1);
            if dx.abs() > half || dy.abs() > half {
                continue;
            }
            for z in 0..size {
                let h = origin[2] + z - floor;
                if h < min_h || h > max_h {
                    continue;
                }
                let cell_hash = spatial_seed(seed, 0x5743_454c, dx, dy, h);
                let out = match kind {
                    WonderKind::ColossalTree => colossal_tree_cell(dx, dy, h, seed, cell_hash),
                    WonderKind::OrthodoxCathedral => orthodox_cell(dx, dy, h, cell_hash),
                    WonderKind::CatholicCathedral => catholic_cell(dx, dy, h, cell_hash),
                    WonderKind::ProtestantCathedral => protestant_cell(dx, dy, h, cell_hash),
                    WonderKind::BaalTemple => baal_temple_cell(dx, dy, h, cell_hash),
                    WonderKind::VillageKobold
                    | WonderKind::VillageGoblin
                    | WonderKind::VillageGnome
                    | WonderKind::VillageFairy
                    | WonderKind::VillageTherian => village_cell(kind, dx, dy, h, cell_hash),
                };
                if let Some(v) = out {
                    chunk.set(x as usize, y as usize, z as usize, v);
                }
            }
        }
    }
}

/// 44 m tall bio-engineered *Sequoia yggdrasilis* with buttress roots, hollow
/// spiral staircase, glowing amber sap heartwood, canopy observatory and crown.
fn colossal_tree_cell(dx: i64, dy: i64, h: i64, seed: u64, hash: u64) -> Option<Voxel> {
    let bark = voxel(BARK, ((seed >> 8) & 7) as u8);
    let leaf = voxel(FOLIAGE, ((seed >> 12) % 16) as u8);
    let r2 = dx * dx + dy * dy;
    let r = (r2 as f64).sqrt();

    // Deep anchor roots & buttresses (-4..=7 m)
    if h < 0 {
        if r <= 5.2 {
            return Some(bark);
        }
        return None;
    }
    if h <= 7 {
        let angle = (dy as f64).atan2(dx as f64);
        let root_lobe = ((angle * 5.0).cos()).max(0.0) * (7 - h) as f64 * 0.85;
        let outer = 4.2 - h as f64 * 0.08 + root_lobe;
        // Arched south doorway into the hollow heartwood
        if (0..=2).contains(&h) && dx.abs() <= 1 && dy < -1 && r <= outer + 0.5 {
            return Some(Voxel::AIR);
        }
        if r <= outer {
            if r < 2.6 {
                return Some(colossal_interior(dx, dy, h));
            }
            return Some(bark);
        }
        return None;
    }
    // Main trunk (8..=28 m)
    if h <= 28 {
        let outer = 3.6 - (h - 8) as f64 * 0.035;
        if r <= outer {
            if h < 26 && r < 2.3 {
                return Some(colossal_interior(dx, dy, h));
            }
            if h == 26 {
                // High observatory floor
                if (dx, dy) == (0, 0) {
                    return Some(voxel(HEARTWOOD_AMBER, 0));
                }
                return Some(voxel(PLANKS, 0));
            }
            if h == 27 && (dx, dy) == (0, 1) {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if h == 27 && (dx, dy) == (1, 0) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            if h >= 27 && r < 2.3 {
                return Some(Voxel::AIR);
            }
            // Bark windows along the climb
            if h % 6 == 3 && (dx == 0 || dy == 0) && r > 1.8 {
                return Some(Voxel::AIR);
            }
            return Some(bark);
        }
    }
    // Four massive primary boughs & upper spire + multi-tiered canopy domes (22..=44 m)
    if h >= 22 {
        // Central upper trunk up to 38 m
        if h <= 38 && r <= 1.8 {
            return Some(if h % 5 == 0 && r < 0.9 {
                voxel(HEARTWOOD_AMBER, 0)
            } else {
                bark
            });
        }
        // 4 diagonal & cardinal boughs reaching out to 11 m
        for (bx, by, bh) in [
            (1_i64, 0_i64, 24_i64),
            (-1, 0, 25),
            (0, 1, 26),
            (0, -1, 23),
            (1, 1, 30),
            (-1, -1, 31),
        ] {
            for step in 2..=10_i64 {
                let px = bx * step;
                let py = by * step;
                let ph = bh + step / 2;
                if (dx - px).abs() <= 1 && (dy - py).abs() <= 1 && (h - ph).abs() <= 1 && step <= 8
                {
                    return Some(bark);
                }
            }
        }
        // Canopy foliage clouds: wide lower pads + monumental crown dome
        let pads: &[(f64, f64, f64, f64, f64)] = &[
            (0.0, 0.0, 39.0, 11.5, 5.2),
            (8.5, 0.0, 28.0, 6.8, 3.4),
            (-8.5, 0.0, 29.0, 6.8, 3.4),
            (0.0, 8.5, 30.0, 6.8, 3.4),
            (0.0, -8.5, 27.0, 6.8, 3.4),
            (6.5, 6.5, 34.0, 6.2, 3.2),
            (-6.5, -6.5, 35.0, 6.2, 3.2),
        ];
        for &(cx, cy, ch, rad, vh) in pads {
            let d_xy = ((dx as f64 - cx).powi(2) + (dy as f64 - cy).powi(2)).sqrt() / rad;
            let d_z = (h as f64 - ch) / vh;
            if d_xy * d_xy + d_z * d_z <= 1.0 {
                // Airy interior pockets prevent solid green cubes
                if d_xy < 0.55 && d_z < -0.15 && hash % 3 == 0 {
                    return None;
                }
                return Some(leaf);
            }
            // Hanging vines beneath outer bough rims
            if (d_xy - 0.85).abs() < 0.14 && (-1.6..-0.8).contains(&d_z) && hash % 5 == 0 {
                return Some(voxel(VINE, ((seed >> 12) % 16) as u8));
            }
        }
    }
    None
}

fn colossal_interior(dx: i64, dy: i64, h: i64) -> Voxel {
    if dx == 0 && dy == 0 {
        return if h % 4 == 0 {
            voxel(HEARTWOOD_AMBER, 0)
        } else {
            voxel(BARK, 0)
        };
    }
    // Spiral staircase around the central heartwood column (8 steps per turn)
    let ring: [(i64, i64); 8] = [
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
    ];
    let step = (h as usize) % 8;
    if (dx, dy) == ring[step] || (dx, dy) == ring[(step + 7) % 8] {
        return voxel(PLANKS, 0).with_quarters(2);
    }
    if h == 0 && (dx, dy) == (1, 1) {
        return voxel(CHEST, LOOT_CHEST);
    }
    Voxel::AIR
}

/// Byzantine cross-in-square Orthodox Cathedral with 5 onion domes, bronze
/// three-bar crosses, gilded iconostasis, stained glass and relic crypt.
fn orthodox_cell(dx: i64, dy: i64, h: i64, hash: u64) -> Option<Voxel> {
    let stone = voxel(LIMESTONE, 0);
    let marble = voxel(MARBLE, 0);
    // Subterranean Relic Crypt (-6..=-1 m)
    if h < 0 {
        if dx.abs() > 7 || dy.abs() > 7 {
            return None;
        }
        if h == -6 || dx.abs() == 7 || dy.abs() == 7 {
            return Some(stone);
        }
        let crypt_stair = dx == -4 && (-3..=1).contains(&dy);
        if h == -1 {
            return Some(if crypt_stair { Voxel::AIR } else { marble });
        }
        if crypt_stair {
            let target = -1 - (dy + 3);
            return Some(if h == target {
                voxel(STAIRS, 0).with_facing(1)
            } else if h < target {
                stone
            } else {
                Voxel::AIR
            });
        }
        if h == -5 {
            if (dx, dy) == (0, 4) {
                return Some(voxel(CHEST, RELIC_CHEST));
            }
            if (dx, dy) == (3, 4) {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if dx.abs() == 4 && dy.abs() == 4 {
                return Some(voxel(LAMP_ID, 0));
            }
        }
        return Some(Voxel::AIR);
    }

    // Greek-cross footprint: central square (`|dx|<=9, |dy|<=9`) with apse (`dy in 10..=11, |dx|<=4`)
    let in_body = (dx.abs() <= 9 && dy.abs() <= 9) || ((10..=11).contains(&dy) && dx.abs() <= 4);
    if !in_body && h <= 11 {
        return None;
    }
    let wall = (dx.abs() == 9 && dy.abs() <= 9)
        || (dy == -9 && dx.abs() <= 9)
        || (dy == 9 && dx.abs() > 4 && dx.abs() <= 9)
        || (dy >= 10 && dx.abs() == 4)
        || (dy == 11 && dx.abs() <= 4);

    if h <= 10 {
        // Western arched portal (`dy == -9, |dx| <= 1, h in 0..=3`)
        if dy == -9 && dx.abs() <= 1 && h <= 3 {
            return Some(Voxel::AIR);
        }
        if wall {
            // Ruined upper wall notches
            if h >= 8 && hash % 7 == 0 {
                return Some(Voxel::AIR);
            }
            // Tall stained-glass lancets
            if (3..=7).contains(&h)
                && ((dx.abs() == 9 && dy.abs() % 4 == 0) || (dy == 11 && dx == 0))
            {
                return Some(voxel(STAINED_GLASS, 0));
            }
            return Some(if h == 0 || h == 10 { marble } else { stone });
        }
        // Four central nave columns
        if dx.abs() == 4 && dy.abs() == 4 {
            return Some(marble);
        }
        // Gilded Iconostasis screen at `dy == 5` with Royal Doors at `dx == 0`
        if dy == 5 && dx.abs() <= 6 && h <= 4 {
            if dx.abs() <= 1 && h <= 2 {
                return Some(Voxel::AIR);
            }
            return Some(voxel(SACRED_BRONZE, 0));
        }
        // Sanctuary altar & codex lecterns
        if h == 0 {
            if (dx, dy) == (0, 8) {
                return Some(voxel(SACRED_BRONZE, 0));
            }
            if (dx, dy) == (0, 0) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            if dx.abs() == 2 && dy == 4 {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if dx.abs() == 4 && dy == 0 {
                return Some(voxel(LAMP_ID, 0));
            }
        }
        return Some(Voxel::AIR);
    }

    // Roof slab at h == 11 (with openings under the 5 domes & battle-damage gap)
    if h == 11 && in_body {
        let under_central = dx * dx + dy * dy < 14;
        if under_central || (hash % 11 == 0 && dx.abs() < 6 && dy.abs() < 6) {
            return Some(Voxel::AIR);
        }
        return Some(stone);
    }

    // Central Byzantine drum & onion dome (12..=19 m) + 3-bar Orthodox cross (20..=22 m)
    let domes: &[(i64, i64, i64, f64)] = &[
        (0, 0, 12, 4.2),
        (6, 6, 12, 2.4),
        (-6, 6, 12, 2.4),
        (6, -6, 12, 2.4),
        (-6, -6, 12, 2.4),
    ];
    for &(cx, cy, base_h, rad) in domes {
        let d = (((dx - cx).pow(2) + (dy - cy).pow(2)) as f64).sqrt();
        let rel = h - base_h;
        let top_rel = if rad > 3.0 { 7 } else { 4 };
        if (0..=top_rel).contains(&rel) {
            // Onion bulb swells slightly in the middle then tapers to a point
            let t = rel as f64 / top_rel as f64;
            let bulb = rad * (1.0 + 0.18 * (t * std::f64::consts::PI).sin()) * (1.0 - t * 0.72);
            if rel <= 2 && (d - rad * 0.88).abs() <= 0.75 {
                return Some(if rel == 1 && (dx == cx || dy == cy) {
                    voxel(STAINED_GLASS, 0)
                } else {
                    stone
                });
            }
            if rel > 2 && d <= bulb + 0.45 && d >= (bulb - 0.95).max(0.0) {
                return Some(voxel(SACRED_BRONZE, 0));
            }
        }
        // Three-bar cross above central & corner domes
        if dx == cx && dy == cy && (top_rel + 1..=top_rel + 3).contains(&rel) {
            return Some(voxel(SACRED_BRONZE, 0));
        }
        if dy == cy && (dx - cx).abs() == 1 && rel == top_rel + 2 {
            return Some(voxel(SACRED_BRONZE, 0));
        }
    }
    None
}

/// Gothic Catholic Cathedral with twin western bell towers (+24 m), circular
/// stained-glass rose window, flying buttresses, stone pews and reliquary crypt.
fn catholic_cell(dx: i64, dy: i64, h: i64, hash: u64) -> Option<Voxel> {
    let stone = voxel(GRANITE, 0);
    let trim = voxel(LIMESTONE, 0);
    if h < 0 {
        if dx.abs() > 7 || dy.abs() > 9 {
            return None;
        }
        if h == -6 || dx.abs() == 7 || dy.abs() == 9 {
            return Some(stone);
        }
        let stair = dx == 5 && (-2..=2).contains(&dy);
        if h == -1 {
            return Some(if stair { Voxel::AIR } else { trim });
        }
        if stair {
            let target = -1 - (dy + 2);
            return Some(if h == target {
                voxel(STAIRS, 0).with_facing(1)
            } else if h < target {
                stone
            } else {
                Voxel::AIR
            });
        }
        if h == -5 {
            if (dx, dy) == (0, 6) {
                return Some(voxel(CHEST, RELIC_CHEST));
            }
            if dx.abs() == 3 && dy == 6 {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if dx.abs() == 4 && dy.abs() == 5 {
                return Some(voxel(LAMP_ID, 0));
            }
        }
        return Some(Voxel::AIR);
    }

    // Twin western bell towers at `dy in -11..=-7, |dx| in 4..=8`, up to 24 m!
    let in_tower = (-11..=-7).contains(&dy) && (4..=8).contains(&dx.abs());
    if in_tower && h <= 24 {
        if h <= 16 {
            let twall = dx.abs() == 4 || dx.abs() == 8 || dy == -11 || dy == -7;
            if twall {
                if (12..=14).contains(&h) && (dx.abs() == 6 || dy == -9) {
                    return Some(Voxel::AIR);
                }
                return Some(
                    if (dx.abs() == 4 || dx.abs() == 8) && (dy == -11 || dy == -7) {
                        trim
                    } else {
                        stone
                    },
                );
            }
            if h == 13 && dx.abs() == 6 && dy == -9 {
                return Some(voxel(SACRED_BRONZE, 0));
            }
            return Some(Voxel::AIR);
        }
        // Tapered Gothic spires (17..=24 m, one slightly battle-scarred)
        let cx = dx.signum() * 6;
        let cy = -9;
        let dist = (dx - cx).abs().max((dy - cy).abs());
        let allow = (22 - h).div_euclid(3).max(0);
        if h >= 22 && dx.signum() < 0 && hash % 2 == 0 {
            return None;
        }
        if dist <= allow {
            return Some(if h >= 23 {
                voxel(SACRED_BRONZE, 0)
            } else {
                trim
            });
        }
        return None;
    }

    // Flying buttresses along `|dx| in 8..=10, dy % 4 == 0`
    if (8..=10).contains(&dx.abs()) && dy.abs() <= 9 && dy % 4 == 0 {
        if dx.abs() == 10 && h <= 6 {
            return Some(stone);
        }
        if h == 6 + (10 - dx.abs()) * 2 {
            return Some(trim);
        }
        return None;
    }

    // Nave & transept (`|dx| <= 7, |dy| <= 11`, plus transept `|dx| <= 10, |dy| <= 3`)
    let transept = dx.abs() <= 10 && dy.abs() <= 3;
    let nave = dx.abs() <= 7 && dy.abs() <= 11;
    if !(nave || transept) {
        return None;
    }
    let wall = (nave && !transept && dx.abs() == 7)
        || (transept && dx.abs() == 10)
        || (transept && dy.abs() == 3 && dx.abs() > 7)
        || (dy == -11 && dx.abs() <= 7)
        || (dy == 11 && dx.abs() <= 7);

    if h <= 11 {
        // Grand central portal (`dy == -11, |dx| <= 1, h <= 3`)
        if dy == -11 && dx.abs() <= 1 && h <= 3 {
            return Some(Voxel::AIR);
        }
        // Western circular Rose Window (`dy == -11, h in 6..=10, |dx| <= 2`)
        if dy == -11 && (dx * dx + (h - 8) * (h - 8)) <= 5 {
            return Some(voxel(STAINED_GLASS, 0));
        }
        if wall {
            if (3..=8).contains(&h) && (dy % 4 == 2 || (dy == 11 && dx.abs() <= 2)) {
                return Some(voxel(STAINED_GLASS, 0));
            }
            if h >= 9 && hash % 6 == 0 {
                return Some(Voxel::AIR);
            }
            return Some(stone);
        }
        // Interior colonnade
        if dx.abs() == 4 && dy.abs() <= 8 && dy % 4 == 0 {
            return Some(trim);
        }
        if h == 0 {
            if (dx, dy) == (0, 0) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            // High altar & bronze tabernacle at `dy == 9`
            if dy == 9 && dx.abs() <= 2 {
                return Some(if dx == 0 {
                    voxel(SACRED_BRONZE, 0)
                } else {
                    voxel(MARBLE, 0)
                });
            }
            // Scriptorium bookshelves in the east transept
            if (7..=9).contains(&dx) && dy.abs() == 2 {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            // Wooden pews along the nave
            if (2..=3).contains(&dx.abs()) && (-8..=4).contains(&dy) && dy % 2 == 0 {
                return Some(voxel(STAIRS, 0).with_facing(1));
            }
        }
        return Some(Voxel::AIR);
    }

    // Pointed Gothic gable roof (12..=16 m, partially collapsed in the middle)
    let ridge_h = 12 + (7 - dx.abs()).max(0) / 2;
    if h == ridge_h && dy.abs() <= 11 {
        if dy.abs() <= 2 && hash % 3 == 0 {
            return Some(Voxel::AIR);
        }
        return Some(trim);
    }
    None
}

/// Austere Reformed / Protestant Cathedral with a tall single steeple (+25 m),
/// clear & stained lancet windows, timber pews, central pulpit and library cellar.
fn protestant_cell(dx: i64, dy: i64, h: i64, hash: u64) -> Option<Voxel> {
    let stone = voxel(SANDSTONE, 0);
    let wood = voxel(PLANKS, 0);
    if h < 0 {
        if dx.abs() > 6 || dy.abs() > 7 {
            return None;
        }
        if h == -6 || dx.abs() == 6 || dy.abs() == 7 {
            return Some(stone);
        }
        let stair = dx == -4 && (-2..=2).contains(&dy);
        if h == -1 {
            return Some(if stair { Voxel::AIR } else { wood });
        }
        if stair {
            let target = -1 - (dy + 2);
            return Some(if h == target {
                voxel(STAIRS, 0).with_facing(1)
            } else if h < target {
                stone
            } else {
                Voxel::AIR
            });
        }
        if h == -5 {
            if (dx, dy) == (0, 5) {
                return Some(voxel(CHEST, RELIC_CHEST));
            }
            if dx.abs() <= 2 && dy == -5 {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if dx == 0 && dy == 0 {
                return Some(voxel(LAMP_ID, 0));
            }
        }
        return Some(Voxel::AIR);
    }

    // Single soaring front steeple tower (`dy in -10..=-6, |dx| <= 2`, 0..=25 m)
    if (-10..=-6).contains(&dy) && dx.abs() <= 2 {
        let cy = -8;
        let dist = dx.abs().max((dy - cy).abs());
        if h <= 14 {
            if dy == -10 && dx == 0 && h <= 2 {
                return Some(Voxel::AIR);
            }
            if dist == 2 {
                if (10..=12).contains(&h) && (dx == 0 || dy == cy) {
                    return Some(Voxel::AIR);
                }
                return Some(stone);
            }
            return Some(Voxel::AIR);
        }
        if h <= 22 {
            let taper = if h < 19 { 1 } else { 0 };
            if dist <= taper {
                return Some(wood);
            }
            return None;
        }
        // Simple tall cross at the tip (23..=25 m)
        if (dx == 0 && dy == cy) || (h == 24 && dy == cy && dx.abs() == 1) {
            return Some(voxel(SACRED_BRONZE, 0));
        }
        return None;
    }

    if dx.abs() > 7 || !(-6..=9).contains(&dy) {
        return None;
    }
    let wall = dx.abs() == 7 || dy == -6 || dy == 9;
    if h <= 8 {
        if dy == -6 && dx == 0 && h <= 2 {
            return Some(Voxel::AIR);
        }
        if wall {
            if (2..=6).contains(&h) && dx.abs() == 7 && dy % 3 == 0 {
                return Some(voxel(
                    if dy.abs() % 2 == 0 {
                        GLASS
                    } else {
                        STAINED_GLASS
                    },
                    0,
                ));
            }
            if h >= 7 && hash % 7 == 0 {
                return Some(Voxel::AIR);
            }
            return Some(stone);
        }
        if h == 0 {
            if (dx, dy) == (0, 0) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            // Elevated central Scripture Pulpit & communion table
            if (dx, dy) == (0, 7) {
                return Some(wood);
            }
            if dx.abs() <= 3 && dy == 8 && dx.abs() >= 2 {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if (2..=5).contains(&dx.abs()) && (-4..=4).contains(&dy) && dy % 2 == 0 {
                return Some(voxel(STAIRS, 0).with_facing(1));
            }
        }
        if h == 1 && (dx, dy) == (0, 7) {
            return Some(voxel(BOOKSHELF, LOOT_CHEST));
        }
        return Some(Voxel::AIR);
    }

    // Steep timber A-frame roof (9..=14 m)
    let roof_h = 9 + (7 - dx.abs());
    if h == roof_h {
        return Some(if hash % 9 == 0 { Voxel::AIR } else { wood });
    }
    None
}

/// Stepped Neo-Canaanite Ziggurat & Temple to Baal-Hadad (pre-War technocratic
/// cult that worshipped the orbital Égide network as Lord of the Sky Storm).
fn baal_temple_cell(dx: i64, dy: i64, h: i64, hash: u64) -> Option<Voxel> {
    let dist = dx.abs().max(dy.abs());
    // Subterranean Égide-Idol Sanctum (-8..=-1 m)
    if h < 0 {
        if dist > 8 {
            return None;
        }
        if h == -8 || dist == 8 {
            return Some(Voxel::SCORCHED_BASALT);
        }
        let stair = dx == 0 && (-6..=-2).contains(&dy);
        if h == -1 {
            if stair {
                return Some(Voxel::AIR);
            }
            if dx.abs() <= 1 && (1..=3).contains(&dy) {
                // Sunken molten fire pit under the horned altar!
                return Some(voxel(273, 0));
            }
            return Some(Voxel::BASALT);
        }
        if stair {
            let target = -1 - (-2 - dy);
            return Some(if h == target {
                voxel(STAIRS, 0).with_facing(3)
            } else if h < target {
                Voxel::BASALT
            } else {
                Voxel::AIR
            });
        }
        if h == -7 {
            if (dx, dy) == (0, 5) {
                return Some(voxel(CHEST, RELIC_CHEST));
            }
            if (dx, dy) == (-3, 5) {
                return Some(voxel(BOOKSHELF, LOOT_CHEST));
            }
            if dx.abs() == 5 && dy.abs() == 5 {
                return Some(voxel(273, 0));
            }
            // Horned subterranean Baal idol base
            if dx.abs() <= 1 && dy == 3 {
                return Some(voxel(SACRED_BRONZE, 0));
            }
        }
        if h == -6 && dx.abs() == 1 && dy == 3 {
            return Some(voxel(SACRED_BRONZE, 0));
        }
        return Some(Voxel::AIR);
    }

    // Three stepped basalt ziggurat terraces (h = 0..=5)
    let terrace_limit = 12 - (h * 2);
    if h <= 4 && dist <= terrace_limit && dist >= terrace_limit - 1 && !(dx.abs() <= 1 && dy < 0) {
        return Some(Voxel::SCORCHED_BASALT);
    }
    if h <= 3 && dist < terrace_limit - 1 && h > 0 && dy > -2 && dist <= 6 && h <= 2 {
        // Raised inner sanctum platform (`h == 1..=2, dist <= 6`)
        if h <= 2 && !(dx.abs() <= 1 && (1..=3).contains(&dy)) {
            return Some(Voxel::BASALT);
        }
    }
    // Twin monumental Canaanite bronze-and-basalt pillars flanking the south stair
    if dy == -9 && dx.abs() == 3 && h <= 11 {
        return Some(if h % 3 == 0 || h >= 10 {
            voxel(SACRED_BRONZE, 0)
        } else {
            Voxel::SCORCHED_BASALT
        });
    }
    // Peristyle obelisks around the upper court (`dist == 6, h in 3..=9`)
    if dist == 6 && (dx.abs() == 6 && dy.abs() == 6) && (3..=9).contains(&h) {
        return Some(if h == 9 {
            voxel(273, 0)
        } else if hash % 5 == 0 {
            Voxel::AIR
        } else {
            Voxel::SCORCHED_BASALT
        });
    }
    // Horned Bronze Altar at `(dx in -1..=1, dy == 4, h in 3..=5)`
    if dy == 4 && dx.abs() <= 1 && (3..=4).contains(&h) {
        return Some(voxel(SACRED_BRONZE, 0));
    }
    if dy == 4 && dx.abs() == 1 && h == 5 {
        return Some(voxel(SACRED_BRONZE, 0));
    }
    if h == 0 && (dx, dy) == (0, 0) {
        return Some(voxel(CHEST, LOOT_CHEST));
    }
    if h >= 0 && dist <= 12 {
        return Some(Voxel::AIR);
    }
    None
}

/// Inhabited village of one of the 5 genetically adapted post-human clades:
/// central plaza hearth/well + 4 surrounding clade-styled cottages!
fn village_cell(kind: WonderKind, dx: i64, dy: i64, h: i64, hash: u64) -> Option<Voxel> {
    let (wall_mat, roof_mat, trim_mat, light_id) = match kind {
        WonderKind::VillageKobold => (
            Voxel::VOLCANIC_ROCK.id,
            Voxel::SCORCHED_BASALT.id,
            SACRED_BRONZE,
            LAMP_ID,
        ),
        WonderKind::VillageGoblin => (
            Voxel::STEEL.id,
            Voxel::TITANIUM_PLATE.id,
            PLANKS,
            BIOLUM_LAMP,
        ),
        WonderKind::VillageGnome => (LIMESTONE, COPPER_ROOF, SACRED_BRONZE, LAMP_ID),
        WonderKind::VillageFairy => (PLANKS, FOLIAGE, STAINED_GLASS, BIOLUM_LAMP),
        _ => (PLANKS, BARK, LIMESTONE, LAMP_ID),
    };
    const COPPER_ROOF: u16 = 282; // warm sandstone/terracotta roof tile

    if h < 0 {
        if h == -1 && dx.abs() <= 12 && dy.abs() <= 12 {
            // Paved village crossroads + cottage foundations
            if dx.abs() <= 2 || dy.abs() <= 2 || (dx.abs() >= 4 && dy.abs() >= 4) {
                return Some(voxel(trim_mat, 0));
            }
        }
        // Goblin sunken salvage cellar under NE hut
        if kind == WonderKind::VillageGoblin && (5..=10).contains(&dx) && (5..=10).contains(&dy) {
            if h == -4 || dx == 5 || dx == 10 || dy == 5 || dy == 10 {
                return Some(Voxel::STEEL);
            }
            if h == -3 && (dx, dy) == (8, 8) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            return Some(Voxel::AIR);
        }
        return None;
    }

    // Central Village Plaza (`|dx| <= 3 && |dy| <= 3`)
    if dx.abs() <= 3 && dy.abs() <= 3 {
        if h == 0 {
            if (dx, dy) == (0, 0) {
                return Some(voxel(CHEST, LOOT_CHEST));
            }
            if (dx, dy) == (2, 0) {
                return Some(voxel(
                    if kind == WonderKind::VillageKobold || kind == WonderKind::VillageGnome {
                        FORGE
                    } else {
                        WORKBENCH
                    },
                    0,
                ));
            }
            if (dx, dy) == (-2, 0) {
                return Some(voxel(FURNACE, 0));
            }
            if dx.abs() == 3 && dy.abs() == 3 {
                return Some(voxel(FENCE, 0));
            }
        }
        if h == 1 && dx.abs() == 3 && dy.abs() == 3 {
            return Some(voxel(light_id, 0));
        }
        if kind == WonderKind::VillageFairy && h == 6 && dx.abs() <= 2 && dy.abs() <= 2 {
            return Some(voxel(HEARTWOOD_AMBER, 0));
        }
        return Some(Voxel::AIR);
    }

    // Four cottages centred at `(±8, ±8)`, each `7×7` (`|dx - cx| <= 3 && |dy - cy| <= 3`)
    let (cx, cy) = (dx.signum() * 8, dy.signum() * 8);
    let (lx, ly) = (dx - cx, dy - cy);
    if lx.abs() > 3 || ly.abs() > 3 {
        // Fenced garden plots along the cardinal paths
        if h == 0
            && dx.abs() <= 11
            && dy.abs() <= 11
            && (dx.abs() == 11 || dy.abs() == 11)
            && hash % 3 == 0
        {
            return Some(voxel(FENCE, 0));
        }
        return None;
    }

    let h_off = if kind == WonderKind::VillageFairy {
        2
    } else {
        0
    };
    if kind == WonderKind::VillageFairy && h < h_off {
        // Stilts & ladder-steps up to Fairy canopy pavilions
        if lx.abs() == 3 && ly.abs() == 3 {
            return Some(voxel(BARK, 0));
        }
        if lx == -dx.signum() * 3 && ly == 0 && h == 0 {
            return Some(voxel(STAIRS, 0));
        }
        if h == h_off - 1 {
            return Some(voxel(PLANKS, 0));
        }
        return Some(Voxel::AIR);
    }

    let rh = h - h_off;
    if rh <= 3 {
        let is_wall = lx.abs() == 3 || ly.abs() == 3;
        // Doorway facing toward the central plaza
        let door_spot = lx == -dx.signum() * 3 && ly == 0;
        if door_spot && rh <= 1 {
            return Some(if rh == 0 { voxel(DOOR, 1) } else { Voxel::AIR });
        }
        if is_wall {
            if rh == 2 && (lx == 0 || ly == 0) {
                return Some(voxel(
                    if kind == WonderKind::VillageFairy {
                        STAINED_GLASS
                    } else {
                        GLASS
                    },
                    0,
                ));
            }
            return Some(voxel(wall_mat, 0));
        }
        if rh == 0 {
            if (lx, ly) == (dx.signum() * 2, dy.signum() * 2) {
                return Some(voxel(BED, 0));
            }
            if (lx, ly) == (dx.signum() * 2, -dy.signum() * 2) {
                return Some(if cx > 0 && cy > 0 {
                    voxel(BOOKSHELF, LOOT_CHEST)
                } else if cx < 0 && cy < 0 {
                    voxel(CHEST, LOOT_CHEST)
                } else {
                    voxel(light_id, 0)
                });
            }
        }
        return Some(Voxel::AIR);
    }
    // Pitched cottage roof (`rh == 4..=6`)
    let roof_span = 4 - (rh - 3);
    if (4..=6).contains(&rh) && lx.abs().max(ly.abs()) <= roof_span {
        return Some(voxel(roof_mat, 0));
    }
    None
}

/// Closest Wonder (`(world_pos, kind, site_seed)`) within `reach` cells.
pub fn nearest_info(
    generator: &PlanetGenerator,
    radius: f64,
    near: DVec3,
    reach: i64,
) -> Option<(DVec3, WonderKind, u64)> {
    let planet_seed = generator.seed();
    if !super::formation::scenic(planet_seed) {
        return None;
    }
    let grid = Grid::new(radius);
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let g = grid.locate(near);
    let (sa, sb) = (
        (g.a as i64).div_euclid(WONDER_STEP),
        (g.b as i64).div_euclid(WONDER_STEP),
    );
    let mut best: Option<(DVec3, WonderKind, u64)> = None;
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            let Some(c) = center(planet_seed, g.face, sx, sy) else {
                continue;
            };
            if c.0 < MAX_HALF + 2
                || c.1 < MAX_HALF + 2
                || c.0 >= cells - MAX_HALF - 2
                || c.1 >= cells - MAX_HALF - 2
            {
                continue;
            }
            let Some((floor, biome)) = ground_and_biome(grid, generator, radius, g.face, c) else {
                continue;
            };
            let site_seed = spatial_seed(planet_seed, 0x5744_5345, g.face as i64, c.0, c.1);
            let kind = kind_for(planet_seed, site_seed, biome);
            let p = grid.world(g.face, c.0 as f64 + 0.5, c.1 as f64 + 0.5, floor as f64);
            if best.map_or(true, |(b, _, _)| p.distance(near) < b.distance(near)) {
                best = Some((p, kind, site_seed));
            }
        }
    }
    best
}

/// Discovers all Wonders around `near` for the Orbital Scanner & Enoch Astrolabe.
pub fn discover(
    generator: &PlanetGenerator,
    radius: f64,
    near: DVec3,
    reach: i64,
) -> Vec<(DVec3, WonderKind)> {
    let planet_seed = generator.seed();
    if !super::formation::scenic(planet_seed) {
        return Vec::new();
    }
    let grid = Grid::new(radius);
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let g = grid.locate(near);
    let (sa, sb) = (
        (g.a as i64).div_euclid(WONDER_STEP),
        (g.b as i64).div_euclid(WONDER_STEP),
    );
    let mut out = Vec::new();
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            let Some(c) = center(planet_seed, g.face, sx, sy) else {
                continue;
            };
            if c.0 < MAX_HALF + 2
                || c.1 < MAX_HALF + 2
                || c.0 >= cells - MAX_HALF - 2
                || c.1 >= cells - MAX_HALF - 2
            {
                continue;
            }
            let Some((floor, biome)) = ground_and_biome(grid, generator, radius, g.face, c) else {
                continue;
            };
            let site_seed = spatial_seed(planet_seed, 0x5744_5345, g.face as i64, c.0, c.1);
            let kind = kind_for(planet_seed, site_seed, biome);
            let p = grid.world(g.face, c.0 as f64 + 0.5, c.1 as f64 + 0.5, floor as f64);
            out.push((p, kind));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_extraordinary_wonders_occur_and_stamp_deterministically() {
        let lush_biome = Biome::from_surface_id(161).unwrap();
        let planet_seed = 0xA377_0112_0000_0042_u64;
        let mut seen = std::collections::HashSet::new();
        for i in 0..300_u64 {
            let s = spatial_seed(planet_seed, 0x5744_5345, 0, i as i64 * 17, 9);
            seen.insert(kind_for(planet_seed, s, lush_biome));
        }
        assert_eq!(seen.len(), 10, "all 10 wonders reachable: {seen:?}");

        let g = PlanetGenerator::new(planet_seed);
        let radius = 5_000_000.0;
        let near = DVec3::new(1.0, 0.2, 0.3).normalize() * radius;
        let (site, _kind, _) = nearest_info(&g, radius, near, 8).expect("wonder nearby");
        let grid = Grid::new(radius);
        let (pos, xyz) = grid.cell(site.normalize() * (site.length() + 0.5));
        let a = ChunkData::generate(pos, &g, radius);
        assert_eq!(a, ChunkData::generate(pos, &g, radius));
        let center_voxel = a.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize);
        assert!(matches!(center_voxel.id, CHEST | BARK | HEARTWOOD_AMBER));
    }
}
