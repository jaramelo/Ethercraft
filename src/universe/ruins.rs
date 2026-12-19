//! Procedural ruins, underground dungeons, bio-labs, fortified bunkers,
//! command silos, relay towers and shattered city blocks left behind by the
//! War in the Sky (Year 5700).
use super::planet::PlanetGenerator;
use crate::{
    core::{math::Vec3d, seed::spatial_seed},
    voxel::{
        block::{Voxel, BED, BIOLUM_LAMP, CHEST, DOOR, FORGE, GLASS, LAMP_ID, STAIRS, WORKBENCH},
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE},
        cubesphere::{split, Grid},
    },
};
use glam::DVec3;

const LEGACY_SITE: i64 = 256;
const SCENIC_SITE: i64 = 192;
const MAX_HALF: i64 = 12;
/// `state_data` of a generated chest whose loot has not been rolled yet.
pub const LOOT_CHEST: u8 = 1;
/// `state_data` of an ancient crypt / sanctum chest holding a Pre-Diluvian relic & codex.
pub const RELIC_CHEST: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Shelter,
    Laboratory,
    Wreck,
    Bunker,
    RuinedCity,
    CommandVault,
    RelayTower,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Shelter => "Abrigo Colonial",
            Self::Laboratory => "Laboratório de Biosfera",
            Self::Wreck => "Destroço Orbital",
            Self::Bunker => "Bunker Subterrâneo",
            Self::RuinedCity => "Cidade Destruída",
            Self::CommandVault => "Silo de Comando Égide",
            Self::RelayTower => "Torre de Transmissão",
        }
    }

    const fn half_extent(self, scenic: bool) -> i64 {
        if !scenic {
            return 5;
        }
        match self {
            Self::RuinedCity => 12,
            Self::Bunker | Self::Laboratory => 9,
            Self::CommandVault => 8,
            Self::Wreck => 7,
            Self::RelayTower | Self::Shelter => 6,
        }
    }

    const fn vertical_bounds(self, scenic: bool) -> (i64, i64) {
        if !scenic {
            return (-3, 4);
        }
        match self {
            Self::RuinedCity => (-6, 13),
            Self::CommandVault => (-11, 6),
            Self::Bunker => (-9, 3),
            Self::Laboratory => (-7, 5),
            Self::RelayTower => (-4, 15),
            Self::Wreck => (-3, 5),
            Self::Shelter => (-3, 4),
        }
    }
}

fn site_step(seed: u64) -> i64 {
    if super::formation::scenic(seed) {
        SCENIC_SITE
    } else {
        LEGACY_SITE
    }
}

pub fn kind_for(planet_seed: u64, site_seed: u64) -> Kind {
    if !super::formation::scenic(planet_seed) {
        return match site_seed % 3 {
            0 => Kind::Shelter,
            1 => Kind::Laboratory,
            _ => Kind::Wreck,
        };
    }
    match site_seed % 7 {
        0 => Kind::Bunker,
        1 => Kind::Laboratory,
        2 => Kind::RuinedCity,
        3 => Kind::CommandVault,
        4 => Kind::RelayTower,
        5 => Kind::Wreck,
        _ => Kind::Shelter,
    }
}

fn center(seed: u64, face: usize, sx: i64, sy: i64) -> Option<(i64, i64)> {
    let step = site_step(seed);
    let hash = spatial_seed(seed, 0x5255_494e, face as i64, sx, sy);
    let present = if super::formation::scenic(seed) {
        hash % 3 != 0
    } else {
        hash % 2 == 0
    } && super::formation::structure_keep(seed, hash);
    present.then(|| {
        let margin = if super::formation::scenic(seed) {
            28
        } else {
            16
        };
        let span = (step - margin * 2) as u64;
        (
            sx * step + margin + ((hash >> 8) % span) as i64,
            sy * step + margin + ((hash >> 32) % span) as i64,
        )
    })
}

/// Fast integer-grid clearance check so `wonders` never overlap a ruin site.
pub(crate) fn overlaps_ruin(seed: u64, face: usize, a: i64, b: i64, clearance: i64) -> bool {
    let step = site_step(seed);
    let (sa, sb) = (a.div_euclid(step), b.div_euclid(step));
    for sx in sa - 1..=sa + 1 {
        for sy in sb - 1..=sb + 1 {
            if let Some(c) = center(seed, face, sx, sy) {
                if (c.0 - a).abs() < clearance && (c.1 - b).abs() < clearance {
                    return true;
                }
            }
        }
    }
    false
}

/// Ground shell of a site, or None under a sea.
fn ground(
    grid: Grid,
    generator: &PlanetGenerator,
    radius: f64,
    face: usize,
    c: (i64, i64),
) -> Option<i64> {
    let d = grid.direction(face, c.0 as f64 + 0.5, c.1 as f64 + 0.5);
    let core = Vec3d::new(d.x, d.y, d.z);
    generator
        .liquid_over(core, radius)
        .is_none()
        .then(|| generator.surface_radius(core, radius).floor() as i64)
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    if radius <= 400.0 {
        return;
    }
    let planet_seed = generator.seed();
    let scenic = super::formation::scenic(planet_seed);
    let step = site_step(planet_seed);
    let max_half = if scenic { MAX_HALF } else { 5 };
    let grid = Grid::new(radius);
    let (face, chunk_a) = split(pos.x);
    let size = CHUNK_SIZE as i64;
    let origin = [chunk_a * size, pos.y * size, pos.z * size];
    let cells = grid.chunks_per_edge() * size;
    for sx in
        (origin[0] - max_half).div_euclid(step)..=(origin[0] + size + max_half).div_euclid(step)
    {
        for sy in
            (origin[1] - max_half).div_euclid(step)..=(origin[1] + size + max_half).div_euclid(step)
        {
            let Some(c) = center(planet_seed, face, sx, sy) else {
                continue;
            };
            if c.0 < max_half + 1
                || c.1 < max_half + 1
                || c.0 >= cells - max_half - 1
                || c.1 >= cells - max_half - 1
            {
                continue;
            }
            let site_seed = spatial_seed(planet_seed, 0x504f_4953, face as i64, c.0, c.1);
            let form = kind_for(planet_seed, site_seed);
            let half = form.half_extent(scenic);
            if (c.0 - origin[0]).abs() > size + half || (c.1 - origin[1]).abs() > size + half {
                continue;
            }
            let Some(floor) = ground(grid, generator, radius, face, c) else {
                continue;
            };
            let (min_h, max_h) = form.vertical_bounds(scenic);
            if floor + max_h < origin[2] || floor + min_h >= origin[2] + size {
                continue;
            }
            if scenic {
                build_scenic(chunk, origin, c, floor, site_seed, form);
            } else {
                build_legacy(chunk, origin, c, floor, site_seed, form);
            }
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

/// Preserves exact historical outpost blocks on pre-v7 seeds.
fn build_legacy(
    chunk: &mut ChunkData,
    origin: [i64; 3],
    c: (i64, i64),
    floor: i64,
    seed: u64,
    form: Kind,
) {
    let size = CHUNK_SIZE as i64;
    let half = 5_i64;
    let height = 4_i64;
    for x in 0..size {
        for y in 0..size {
            let (dx, dy) = (origin[0] + x - c.0, origin[1] + y - c.1);
            if dx.abs() > half || dy.abs() > half {
                continue;
            }
            for z in 0..size {
                let h = origin[2] + z - floor;
                if !(-3..=height).contains(&h) {
                    continue;
                }
                let wall = dx.abs() == half || dy.abs() == half;
                let hash = spatial_seed(seed, 0x5255_494f, dx, dy, h);
                let block = match h {
                    -3..=-1 => Some(if h == -1 { Voxel::STEEL } else { Voxel::BASALT }),
                    0 if (dx, dy) == (0, 0) => Some(voxel(CHEST, LOOT_CHEST)),
                    0 if (dx, dy) == (3, 3) => Some(voxel(LAMP_ID, 0)),
                    0 | 1 if wall && dx == 0 && dy < 0 => Some(Voxel::AIR),
                    1 | 2 if form == Kind::Laboratory && wall && dx.abs() <= 3 && dy > 0 => {
                        Some(Voxel::AIR)
                    }
                    0 if form == Kind::Laboratory && dx == -3 && dy.abs() <= 2 => {
                        Some(Voxel::STEEL)
                    }
                    _ if form == Kind::Wreck && h >= 0 => {
                        let rib = dy.abs() == half && dx % 3 == 0 && h <= 2;
                        let rail = dx.abs() == half && h == 0;
                        if (rib || rail || (h == 0 && hash % 9 == 0)) && hash % 4 != 0 {
                            Some(Voxel::TITANIUM_PLATE)
                        } else {
                            Some(Voxel::AIR)
                        }
                    }
                    _ if wall && hash % 5 != 0 => Some(Voxel::TITANIUM_PLATE),
                    h if h == height && hash % 3 != 0 => Some(Voxel::TITANIUM_PLATE),
                    _ => Some(Voxel::AIR),
                };
                if let Some(block) = block {
                    chunk.set(x as usize, y as usize, z as usize, block);
                }
            }
        }
    }
}

/// Multi-room dungeons, underground bunkers, bio-labs, command vaults, relay
/// towers and shattered city blocks for `scenic` worlds.
fn build_scenic(
    chunk: &mut ChunkData,
    origin: [i64; 3],
    c: (i64, i64),
    floor: i64,
    seed: u64,
    form: Kind,
) {
    let size = CHUNK_SIZE as i64;
    let half = form.half_extent(true);
    let (min_h, max_h) = form.vertical_bounds(true);
    for x in 0..size {
        for y in 0..size {
            let (dx, dy) = (origin[0] + x - c.0, origin[1] + y - c.1);
            if dx.abs() > half || dy.abs() > half {
                continue;
            }
            for z in 0..size {
                let h = origin[2] + z - floor;
                if !(min_h..=max_h).contains(&h) {
                    continue;
                }
                let hash = spatial_seed(seed, 0x5255_494f, dx, dy, h);
                let block = if (dx, dy, h) == (0, 0, 0) {
                    // Primary black-box supply chest at every site's origin.
                    Voxel {
                        id: CHEST,
                        orientation: 0,
                        state_data: LOOT_CHEST,
                    }
                } else {
                    match form {
                        Kind::Bunker => bunker_cell(dx, dy, h, half, hash),
                        Kind::Laboratory => biolab_cell(dx, dy, h, half, hash),
                        Kind::RuinedCity => city_cell(dx, dy, h, half, hash),
                        Kind::CommandVault => vault_cell(dx, dy, h, half, hash),
                        Kind::RelayTower => tower_cell(dx, dy, h, half, hash),
                        Kind::Wreck => wreck_cell(dx, dy, h, half, hash),
                        Kind::Shelter => shelter_cell(dx, dy, h, half, hash),
                    }
                };
                chunk.set(x as usize, y as usize, z as usize, block);
            }
        }
    }
}

fn bunker_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    let outer = dx.abs() == half || dy.abs() == half;
    // Stairwell shaft on +X side: `dx == 4..=6, dy == -6..=1` descending `h = 0..-8`
    let stair_shaft = (4..=5).contains(&dx) && (-7..=0).contains(&dy);
    if h >= 0 {
        // Compact surface pillbox entrance over `dx.abs() <= 6, dy.abs() <= 6`
        if dx.abs() > 6 || dy.abs() > 6 {
            return Voxel::AIR;
        }
        let pwall = dx.abs() == 6 || dy.abs() == 6;
        if h == 0 && stair_shaft && dy == 0 {
            return voxel(STAIRS, 0).with_facing(3);
        }
        if (0..=1).contains(&h) && pwall && dx == 0 && dy == -6 {
            return voxel(DOOR, if h == 0 { 0 } else { 1 });
        }
        if h == 0 && (dx, dy) == (-3, 3) {
            return voxel(LAMP_ID, 0);
        }
        if pwall && hash % 7 != 0 {
            return Voxel::STEEL;
        }
        if h == 3 && hash % 5 != 0 {
            return Voxel::TITANIUM_PLATE;
        }
        return Voxel::AIR;
    }
    // Underground bunker (-9..=-1)
    if h == -9 || outer {
        return Voxel::STEEL;
    }
    if h == -1 && !stair_shaft {
        return Voxel::TITANIUM_PLATE;
    }
    if stair_shaft {
        let step_h = dy; // dy in -7..=0 maps cleanly to h in -7..=0
        if h == step_h && h >= -7 {
            return voxel(STAIRS, 0).with_facing(3);
        }
        if h < step_h {
            return Voxel::STEEL;
        }
        return Voxel::AIR;
    }
    // Deep bunker rooms (-8..=-2): central corridor + side rooms + hazard sump + vault chest
    if h == -8 {
        if (dx, dy) == (0, -5) || (dx, dy) == (-5, 5) {
            return voxel(CHEST, LOOT_CHEST);
        }
        if (dx.abs() == 3 && dy.abs() == 3) || (dx, dy) == (0, 0) {
            return voxel(LAMP_ID, 0);
        }
        if dx == -7 && dy.abs() <= 4 {
            // Breached coolant / toxic sump along western wall
            return Voxel::TOXIC_MUD;
        }
        if (dx, dy) == (2, 5) {
            return voxel(WORKBENCH, 0);
        }
    }
    // Interior partition wall at `dy == 2` with a doorway at `dx == 0`
    if dy == 2 && dx < 4 {
        if dx == 0 && (-8..=-7).contains(&h) {
            return if h == -8 { voxel(DOOR, 0) } else { Voxel::AIR };
        }
        return Voxel::TITANIUM_PLATE;
    }
    Voxel::AIR
}

fn biolab_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    let outer = dx.abs() == half || dy.abs() == half;
    let shaft = (-5..=-4).contains(&dx) && (-5..=0).contains(&dy);
    if h >= 0 {
        let wall = outer;
        if (0..=1).contains(&h) && wall && dx == 0 && dy == -half {
            return Voxel::AIR;
        }
        if h == 0 && (dx, dy) == (3, -2) {
            return voxel(WORKBENCH, 0);
        }
        if h == 0 && (dx, dy) == (-3, 3) {
            return voxel(BIOLUM_LAMP, 0);
        }
        // Collapsed glass biodome walls & roof
        if wall && (1..=3).contains(&h) && hash % 4 != 0 {
            return voxel(GLASS, 0);
        }
        if wall && hash % 5 != 0 {
            return Voxel::TITANIUM_PLATE;
        }
        if h == 5 && dx.abs() < half && dy.abs() < half && hash % 3 != 0 {
            return voxel(GLASS, 0);
        }
        return Voxel::AIR;
    }
    // Underground Cryo & Biosphere Archive (-7..=-1)
    if h == -7 || outer {
        return Voxel::STEEL;
    }
    if h == -1 && !shaft {
        return Voxel::STEEL;
    }
    if shaft {
        if h == dy && h >= -5 {
            return voxel(STAIRS, 0).with_facing(3);
        }
        if h < dy {
            return Voxel::STEEL;
        }
        return Voxel::AIR;
    }
    // Bio-containment pods on eastern side (`dx in 4..=6, dy in -4..=4`)
    if (4..=6).contains(&dx) && (dy.abs() == 4 || dx == 4) && (-6..=-3).contains(&h) {
        if dx == 4 && dy == 0 && (-6..=-5).contains(&h) {
            return voxel(GLASS, 0);
        }
        return voxel(GLASS, 0);
    }
    if h == -6 {
        if (dx, dy) == (5, 0) || (dx, dy) == (5, 2) {
            return voxel(BIOLUM_LAMP, 0);
        }
        if (dx, dy) == (0, 5) {
            return voxel(CHEST, LOOT_CHEST);
        }
        if (dx, dy) == (-2, 5) {
            return voxel(BED, 0);
        }
    }
    Voxel::AIR
}

fn city_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    // Cross-shaped avenue (`|dx| <= 2 || |dy| <= 2`) + 4 ruined tower quadrants + subway underpass
    let avenue = dx.abs() <= 2 || dy.abs() <= 2;
    let subway_stair = dx == 0 && (-8..=-4).contains(&dy);
    if h < 0 {
        if h == -6 {
            return Voxel::BASALT;
        }
        // Civil defense subway tunnel along `dx.abs() <= 3` under the main avenue
        if dx.abs() <= 3 && dy.abs() < half {
            if dx.abs() == 3 || dy.abs() == half - 1 {
                return Voxel::STEEL;
            }
            if h == -1 {
                return if subway_stair {
                    Voxel::AIR
                } else if (dx * dx + dy * dy) < 9 {
                    Voxel::BASALT
                } else {
                    Voxel::STEEL
                };
            }
            if subway_stair {
                let step = -4 - dy; // dy=-4 -> 0, dy=-8 -> 4 -> h = -1..-5
                let target_h = -1 - step;
                if h == target_h {
                    return voxel(STAIRS, 0).with_facing(3);
                }
                if h < target_h {
                    return Voxel::BASALT;
                }
                return Voxel::AIR;
            }
            if h == -5 {
                if (dx, dy) == (0, 7) || (dx, dy) == (-2, -9) {
                    return voxel(CHEST, LOOT_CHEST);
                }
                if dx == 0 && dy.abs() == 5 {
                    return voxel(LAMP_ID, 0);
                }
            }
            return Voxel::AIR;
        }
        return if h == -1 {
            if hash % 7 == 0 {
                Voxel::SCORCHED_BASALT
            } else {
                Voxel::BASALT
            }
        } else {
            Voxel::BASALT
        };
    }
    if avenue {
        if h == 0 && dx.abs() == 2 && dy.abs() == 6 && hash % 2 == 0 {
            return voxel(LAMP_ID, 0);
        }
        return Voxel::AIR;
    }
    // Four ruined skyscraper shells in quadrants (`|dx| in 3..=11, |dy| in 3..=11`)
    let q_seed = spatial_seed(seed_from(hash), 0x424c_4447, dx.signum(), dy.signum(), 0);
    let top = 7 + (q_seed % 7) as i64; // 7..=13 m tall ruined buildings
    if h > top || dx.abs() == half || dy.abs() == half {
        return Voxel::AIR;
    }
    let bx = dx.abs();
    let by = dy.abs();
    let bwall = bx == 3 || bx == half - 1 || by == 3 || by == half - 1;
    let corner = (bx == 3 || bx == half - 1) && (by == 3 || by == half - 1);
    // Jagged collapsed upper floors from orbital kinetic strikes
    let jagged_top = top - ((bx + by) % 3);
    if h > jagged_top && !corner {
        return Voxel::AIR;
    }
    // Ground-floor doorways facing the central avenue
    if (0..=1).contains(&h) && ((bx == 3 && by == 6) || (by == 3 && bx == 6)) {
        return Voxel::AIR;
    }
    // Floor slabs every 4 meters with stairwell cutouts
    if h > 0 && h % 4 == 0 && !(bx == 5 && (5..=8).contains(&by)) {
        return if hash % 6 == 0 {
            Voxel::AIR
        } else {
            Voxel::STEEL
        };
    }
    // Chest in one of the upper ruined apartments
    if h == 5 && (dx, dy) == (7, 7) {
        return voxel(CHEST, LOOT_CHEST);
    }
    if corner {
        return Voxel::STEEL;
    }
    if bwall {
        let window = h % 4 == 2 && (bx % 2 == 1 || by % 2 == 1);
        if window {
            return if hash % 3 == 0 {
                voxel(GLASS, 0)
            } else {
                Voxel::AIR
            };
        }
        return if hash % 6 == 0 {
            Voxel::AIR
        } else {
            Voxel::TITANIUM_PLATE
        };
    }
    Voxel::AIR
}

fn seed_from(h: u64) -> u64 {
    h ^ 0x9e37_79b9_7f4a_7c15
}

fn vault_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    // Deep Command Silo (-11..=6): circular-ish octagonal armored shaft + deep vault room
    let dist = dx.abs().max(dy.abs());
    if h >= 0 {
        if dist > 5 {
            return Voxel::AIR;
        }
        let wall = dist == 5;
        if (0..=1).contains(&h) && wall && dx == 0 && dy == -5 {
            return Voxel::AIR;
        }
        if wall && h <= 4 && hash % 5 != 0 {
            return Voxel::STEEL;
        }
        if h == 5 && (2..=4).contains(&dist) && hash % 3 != 0 {
            return Voxel::TITANIUM_PLATE;
        }
        return Voxel::AIR;
    }
    if h == -11 || dist == half {
        return Voxel::STEEL;
    }
    if h == -1 && dist > 3 {
        return Voxel::TITANIUM_PLATE;
    }
    // Stepped spiral landings around the shaft (`dist == 3..=4`)
    if h == -10 {
        if (dx, dy) == (0, 0) || (dx, dy) == (0, 4) {
            return voxel(CHEST, LOOT_CHEST);
        }
        if (dx, dy) == (-3, 0) {
            return voxel(FORGE, 0);
        }
        if dx.abs() == 4 && dy.abs() == 4 {
            return voxel(BIOLUM_LAMP, 0);
        }
    }
    if matches!(h, -3 | -6 | -8) && dist == 3 && !(dx == 0 && dy < 0) {
        return Voxel::STEEL;
    }
    Voxel::AIR
}

fn tower_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    let outer = dx.abs() == half || dy.abs() == half;
    if h < 0 {
        if h == -4 || outer {
            return Voxel::STEEL;
        }
        if h == -1 && !(dx == 2 && (-2..=0).contains(&dy)) {
            return Voxel::TITANIUM_PLATE;
        }
        if h == -3 && (dx, dy) == (-2, 2) {
            return voxel(CHEST, LOOT_CHEST);
        }
        if h == -3 && (dx, dy) == (0, 0) {
            return voxel(LAMP_ID, 0);
        }
        return Voxel::AIR;
    }
    // Tall lattice relay mast (0..=15 m)
    let span = if h < 5 {
        3
    } else if h < 11 {
        2
    } else {
        1
    };
    if h == 15 && dx == 0 && dy == 0 {
        return voxel(BIOLUM_LAMP, 0);
    }
    if h == 14 && dx.abs() <= 1 && dy.abs() <= 1 {
        return Voxel::TITANIUM_PLATE;
    }
    if dx.abs() == span && dy.abs() == span {
        return Voxel::STEEL;
    }
    if h % 4 == 0 && dx.abs() <= span && dy.abs() <= span && (dx.abs() == span || dy.abs() == span)
    {
        return Voxel::TITANIUM_PLATE;
    }
    if h == 0 && outer && hash % 3 != 0 {
        return Voxel::STEEL;
    }
    Voxel::AIR
}

fn wreck_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    if h < 0 {
        return if h == -1 && (dx.abs() <= 4 && dy.abs() <= 4) {
            Voxel::STEEL
        } else {
            Voxel::SCORCHED_BASALT
        };
    }
    let rib = dy.abs() == half - 1 && dx % 3 == 0 && h <= 3;
    let keel = dx.abs() == half - 1 && h <= 1;
    if h == 0 && (dx, dy) == (-3, 0) {
        return voxel(LAMP_ID, 0);
    }
    if h == 0 && (dx, dy) == (3, 0) {
        return Voxel::RADIATED_GRIT;
    }
    if (rib || keel || (h == 0 && hash % 7 == 0)) && hash % 4 != 0 {
        Voxel::TITANIUM_PLATE
    } else {
        Voxel::AIR
    }
}

fn shelter_cell(dx: i64, dy: i64, h: i64, half: i64, hash: u64) -> Voxel {
    let wall = dx.abs() == half || dy.abs() == half;
    match h {
        -3..=-1 => {
            if h == -1 {
                Voxel::STEEL
            } else {
                Voxel::BASALT
            }
        }
        0 if (dx, dy) == (3, 3) => voxel(LAMP_ID, 0),
        0 if (dx, dy) == (-3, 3) => voxel(BED, 0),
        0 | 1 if wall && dx == 0 && dy < 0 => {
            if h == 0 {
                voxel(DOOR, 0)
            } else {
                Voxel::AIR
            }
        }
        _ if wall && hash % 6 != 0 => Voxel::TITANIUM_PLATE,
        4 if hash % 4 != 0 => Voxel::TITANIUM_PLATE,
        _ => Voxel::AIR,
    }
}

/// Closest ruin/dungeon with its architectural `Kind` and unique site key.
pub fn nearest_info(
    generator: &PlanetGenerator,
    radius: f64,
    near: DVec3,
    reach: i64,
) -> Option<(DVec3, Kind, u64)> {
    let planet_seed = generator.seed();
    let step = site_step(planet_seed);
    let max_half = if super::formation::scenic(planet_seed) {
        MAX_HALF
    } else {
        5
    };
    let grid = Grid::new(radius);
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let g = grid.locate(near);
    let (sa, sb) = ((g.a as i64).div_euclid(step), (g.b as i64).div_euclid(step));
    let mut best: Option<(DVec3, Kind, u64)> = None;
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            let Some(c) = center(planet_seed, g.face, sx, sy) else {
                continue;
            };
            if c.0 < max_half + 1
                || c.1 < max_half + 1
                || c.0 >= cells - max_half - 1
                || c.1 >= cells - max_half - 1
            {
                continue;
            }
            let Some(floor) = ground(grid, generator, radius, g.face, c) else {
                continue;
            };
            let site_seed = spatial_seed(planet_seed, 0x504f_4953, g.face as i64, c.0, c.1);
            let form = kind_for(planet_seed, site_seed);
            let p = grid.world(g.face, c.0 as f64 + 0.5, c.1 as f64 + 0.5, floor as f64);
            if best.map_or(true, |(b, _, _)| p.distance(near) < b.distance(near)) {
                best = Some((p, form, site_seed));
            }
        }
    }
    // Worldgen v9: the modular ruins count as ruins too (garrisons, scanner).
    let reach_m = (reach * step) as f64 + 120.0;
    for site in super::ruins_v9::sites_within(generator, radius, near, reach_m) {
        let p = super::ruins_v9::position(&site, radius);
        if best.map_or(true, |(b, _, _)| p.distance(near) < b.distance(near)) {
            best = Some((p, site.kind, site.key));
        }
    }
    best
}

/// Closest outpost center near a point, for the scanner.
pub fn nearest(generator: &PlanetGenerator, radius: f64, near: DVec3, reach: i64) -> Option<DVec3> {
    nearest_info(generator, radius, near, reach).map(|(p, _, _)| p)
}

/// Discovers ruins and dungeons around `near` for the orbital/surface scanner.
pub fn discover(
    generator: &PlanetGenerator,
    radius: f64,
    near: DVec3,
    reach: i64,
) -> Vec<(DVec3, Kind)> {
    let planet_seed = generator.seed();
    let step = site_step(planet_seed);
    let max_half = if super::formation::scenic(planet_seed) {
        MAX_HALF
    } else {
        5
    };
    let grid = Grid::new(radius);
    let cells = grid.chunks_per_edge() * CHUNK_SIZE as i64;
    let g = grid.locate(near);
    let (sa, sb) = ((g.a as i64).div_euclid(step), (g.b as i64).div_euclid(step));
    let mut out = Vec::new();
    for sx in sa - reach..=sa + reach {
        for sy in sb - reach..=sb + reach {
            let Some(c) = center(planet_seed, g.face, sx, sy) else {
                continue;
            };
            if c.0 < max_half + 1
                || c.1 < max_half + 1
                || c.0 >= cells - max_half - 1
                || c.1 >= cells - max_half - 1
            {
                continue;
            }
            let Some(floor) = ground(grid, generator, radius, g.face, c) else {
                continue;
            };
            let site_seed = spatial_seed(planet_seed, 0x504f_4953, g.face as i64, c.0, c.1);
            let form = kind_for(planet_seed, site_seed);
            let p = grid.world(g.face, c.0 as f64 + 0.5, c.1 as f64 + 0.5, floor as f64);
            out.push((p, form));
        }
    }
    let reach_m = (reach * step) as f64 + 120.0;
    for site in super::ruins_v9::sites_within(generator, radius, near, reach_m) {
        out.push((super::ruins_v9::position(&site, radius), site.kind));
    }
    out
}

/// Deterministic chest contents as (item, count).
pub fn loot(hash: u64) -> Vec<(u16, u16)> {
    use crate::tools as t;
    const TABLE: [(u16, u16); 14] = [
        (t::COAL_LUMP, 8),
        (t::IRON_INGOT, 4),
        (t::COPPER_INGOT, 5),
        (t::BRONZE_INGOT, 3),
        (t::GOLD_INGOT, 2),
        (t::CRYSTAL, 1),
        (t::RATION, 4),
        (t::ENERGY_CELL, 6),
        (t::MEDKIT, 2),
        (t::RTG_CELL, 1),
        (crate::voxel::block::CROP, 6),
        (LAMP_ID, 6),
        (crate::progression::FIRST_POTION, 1),
        (crate::progression::FIRST_POTION + 1, 1),
    ];
    let picks = 3 + (hash % 4) as usize;
    (0..picks)
        .map(|i| TABLE[((hash >> (i * 7 + 2)) % TABLE.len() as u64) as usize])
        .collect()
}

#[cfg(test)]
mod variety_tests {
    use super::*;
    #[test]
    fn site_identities_are_repeatable_and_cover_all_seven_scenic_dungeons() {
        let mut legacy = [false; 3];
        let mut scenic = std::collections::HashSet::new();
        let scenic_planet = 0xA377_0000_0000_0001_u64;
        for site in 0..120 {
            let seed = spatial_seed(4242, 0x504f_4953, 0, site * LEGACY_SITE, 5);
            let form = kind_for(4242, seed);
            assert_eq!(form, kind_for(4242, seed));
            legacy[match form {
                Kind::Shelter => 0,
                Kind::Laboratory => 1,
                _ => 2,
            }] = true;
            let s_seed = spatial_seed(scenic_planet, 0x504f_4953, 0, site * SCENIC_SITE, 5);
            scenic.insert(kind_for(scenic_planet, s_seed));
        }
        assert_eq!(legacy, [true; 3]);
        assert_eq!(scenic.len(), 7);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RADIUS: f64 = 5_000_000.0;

    #[test]
    fn outposts_and_scenic_dungeons_stamp_chests_and_are_deterministic() {
        for seed in [34_u64, 0xA377_0000_0000_0022] {
            let g = PlanetGenerator::new(seed);
            let near = DVec3::new(1.0, 0.4, 0.3).normalize() * RADIUS;
            let (site, _kind, _) = nearest_info(&g, RADIUS, near, 6).expect("a dry site nearby");
            let grid = Grid::new(RADIUS);
            let up = site.normalize() * (site.length() + 0.5);
            let (pos, xyz) = grid.cell(up);
            let a = ChunkData::generate(pos, &g, RADIUS);
            assert_eq!(a, ChunkData::generate(pos, &g, RADIUS));
            let chest = a.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize);
            assert_eq!((chest.id, chest.state_data), (CHEST, LOOT_CHEST));
        }
    }

    #[test]
    fn loot_is_stable_nonempty_and_made_of_real_items() {
        for hash in 0..200 {
            let items = loot(hash * 7919);
            assert_eq!(items, loot(hash * 7919));
            assert!((3..=6).contains(&items.len()));
            assert!(items
                .iter()
                .all(|(id, n)| *n > 0 && crate::items::definition(*id).is_some()));
        }
    }
}
