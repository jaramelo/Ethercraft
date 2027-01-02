//! Radial voxel trees, keyed by world-space sites rather than chunk order.
use crate::core::math::SameHypot;
use crate::{
    core::{math::Vec3d, seed::spatial_seed},
    universe::{
        planet::{Planet, PlanetGenerator},
        species::{self, FloraForm},
    },
    voxel::{
        block::Voxel,
        chunk::{ChunkData, ChunkPos, CHUNK_SIZE, VOXEL_SIZE_M},
    },
};
use glam::DVec3;

const SITE_M: f64 = 16.0;
pub const BARK: u16 = 130;
pub const FOLIAGE: u16 = 131;
pub const VINE: u16 = 132;

/// Lazily cached cube-sphere directions of a chunk's columns:
/// `chunk_point` is `direction(a, b) * r`, so this is bit-identical.
struct ColumnDirs {
    grid: crate::voxel::cubesphere::Grid,
    pos: ChunkPos,
    dirs: Vec<Option<DVec3>>,
}

impl ColumnDirs {
    fn new(grid: crate::voxel::cubesphere::Grid, pos: ChunkPos) -> Self {
        Self { grid, pos, dirs: vec![None; CHUNK_SIZE * CHUNK_SIZE] }
    }
    fn point(&mut self, x: usize, y: usize, z: usize) -> DVec3 {
        let size = CHUNK_SIZE as f64;
        let i = y * CHUNK_SIZE + x;
        let dir = match self.dirs[i] {
            Some(d) => d,
            None => {
                let (face, a) = crate::voxel::cubesphere::split(self.pos.x);
                let d = self.grid.direction(face, a as f64 * size + (x as f64 + 0.5), self.pos.y as f64 * size + (y as f64 + 0.5));
                self.dirs[i] = Some(d);
                d
            }
        };
        dir * (self.pos.z as f64 * size + (z as f64 + 0.5)) * crate::voxel::chunk::VOXEL_SIZE_M
    }
}

/// Per-thread memo of the pure terrain queries trees make. Every chunk
/// within two sites re-derives the same ~125 sites and their members, so
/// identical inputs recur; caching returns bit-identical results.
mod memo {
    use crate::{core::math::Vec3d, universe::planet::PlanetGenerator};
    use std::{cell::RefCell, collections::HashMap, hash::Hash};

    type Key = (u64, u64, [u64; 3]);
    fn key(g: &PlanetGenerator, radius: f64, p: Vec3d) -> Key {
        (g.seed(), radius.to_bits(), [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
    }
    fn cached<K: Hash + Eq, V: Copy>(map: &'static std::thread::LocalKey<RefCell<HashMap<K, V>>>, k: K, f: impl FnOnce() -> V) -> V {
        if let Some(v) = map.with(|m| m.borrow().get(&k).copied()) {
            return v;
        }
        let v = f();
        map.with(|m| {
            let mut m = m.borrow_mut();
            if m.len() > 150_000 {
                m.clear();
            }
            m.insert(k, v);
        });
        v
    }
    thread_local! {
        static SURFACE: RefCell<HashMap<Key, f64>> = RefCell::new(HashMap::new());
        static LIQUID: RefCell<HashMap<Key, Option<u16>>> = RefCell::new(HashMap::new());
        static BIOME: RefCell<HashMap<Key, crate::universe::biome::Biome>> = RefCell::new(HashMap::new());
        static COMMUNITY: RefCell<HashMap<Key, crate::universe::ecology::Community>> = RefCell::new(HashMap::new());
    }
    pub fn surface(g: &PlanetGenerator, radius: f64, p: Vec3d) -> f64 {
        cached(&SURFACE, key(g, radius, p), || g.surface_radius(p, radius))
    }
    pub fn liquid(g: &PlanetGenerator, radius: f64, p: Vec3d) -> Option<u16> {
        cached(&LIQUID, key(g, radius, p), || g.liquid_over(p, radius))
    }
    pub fn biome(g: &PlanetGenerator, p: Vec3d) -> crate::universe::biome::Biome {
        cached(&BIOME, key(g, 0.0, p), || g.biome_at(p))
    }
    pub fn community(g: &PlanetGenerator, radius: f64, p: glam::DVec3) -> crate::universe::ecology::Community {
        cached(&COMMUNITY, key(g, radius, Vec3d::new(p.x, p.y, p.z)), || crate::universe::ecology::community(g, radius, p))
    }
}

pub fn stamp(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64) {
    // v14 crowns reach farther than two sites can promise.
    stamp_from(chunk, pos, generator, radius, if super::formation::v14(generator.seed()) { 3 } else { 2 });
}

/// `sites`: how many tree sites around the chunk are asked. The 4 of the
/// border test skips the shortcut that 3 takes.
fn stamp_from(chunk: &mut ChunkData, pos: ChunkPos, generator: &PlanetGenerator, radius: f64, sites: i64) {
    if radius <= 400.0 || super::formation::is_flesh_world(generator.seed()) {
        return;
    }
    // New tree architectures are v10-only: frozen universes must keep
    // byte-identical chunks.
    let v10_world = super::formation::v10(generator.seed());
    let v12_world = super::formation::v12(generator.seed());
    let grid = crate::voxel::cubesphere::Grid::new(radius);
    let (chunk_face, chunk_a) = crate::voxel::cubesphere::split(pos.x);
    // Tree voxel scans revisit the same 1024 radial directions.
    let mut column_dirs = ColumnDirs::new(grid, pos);
    let center = grid.chunk_center(pos);
    let formations = super::formations::discover(generator, radius, center);
    let ground = generator.surface_radius(Vec3d::new(center.x, center.y, center.z), radius);
    if (center.length() - ground).abs() > 40.0 {
        return;
    }
    let biome = generator.biome_at(Vec3d::new(center.x, center.y, center.z));
    let atmosphere = Planet::air_at(generator.seed(), center);
    if species::life_biome(biome)
        && species::flora(generator.seed(), biome, 0).habitat.supports(
            atmosphere.surface_temperature_k,
            atmosphere.surface_pressure_pa,
        )
    {
        // Evaluate against the original terrain so moss cannot recursively
        // stack onto moss created earlier in the same traversal.
        let terrain = chunk.clone();
        // Local z is the radial direction on the cubesphere grid.
        let (axis, sign) = (2, 1);
        for z in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    if terrain.get(x, y, z).is_solid()
                        || super::formation::modern(generator.seed())
                            && terrain.get(x, y, z).is_liquid()
                    {
                        continue;
                    }
                    let mut below = [x as i32, y as i32, z as i32];
                    below[axis] -= sign;
                    if !below.iter().all(|v| (0..CHUNK_SIZE as i32).contains(v)) {
                        continue;
                    }
                    if !terrain
                        .get(below[0] as usize, below[1] as usize, below[2] as usize)
                        .is_solid()
                    {
                        continue;
                    }
                    let key = [
                        pos.x * CHUNK_SIZE as i64 + x as i64,
                        pos.y * CHUNK_SIZE as i64 + y as i64,
                        pos.z * CHUNK_SIZE as i64 + z as i64,
                    ];
                    let hash = spatial_seed(generator.seed(), 0x4d4f_5353, key[0], key[1], key[2]);
                    let modern = super::formation::modern(generator.seed());
                    // Cover never exceeds these caps: skip the costly ecology
                    // sample when the roll already fails (same result).
                    if modern {
                        let cap = if super::formation::geology(generator.seed()) { 0.45 * 0.70 } else { 0.2 + 0.65 };
                        if crate::core::seed::unit_float(hash) >= cap {
                            continue;
                        }
                    }
                    let cover = if modern {
                        let w = grid.chunk_point(pos, x as f64 + 0.5, y as f64 + 0.5, z as f64);
                        let mask =
                            super::ecology::sample(generator.seed(), Vec3d::new(w.x, w.y, w.z));
                        // Litter only under closed canopy; meadows keep their
                        // grass. A sprinkle, not a carpet: the moss is dark
                        // ground detail, so it must not tile the whole sward.
                        if super::formation::geology(generator.seed()) {
                            ((mask.forest - 0.55) * 0.70).max(0.0)
                        } else {
                            mask.moisture * 0.2 + mask.forest * 0.65
                        }
                    } else {
                        2.0 / 7.0
                    };
                    if if modern {
                        crate::core::seed::unit_float(hash) < cover
                    } else {
                        hash % 7 < 2
                    } {
                        let (bx, by, bz) =
                            (below[0] as usize, below[1] as usize, below[2] as usize);
                        let quarters = chunk.get(bx, by, bz).quarters();
                        chunk.set(
                            bx,
                            by,
                            bz,
                            Voxel {
                                id: 133,
                                orientation: 0,
                                state_data: 0,
                            }
                            .with_quarters(quarters),
                        );
                    }
                }
            }
        }
    }
    // Every chunk checks the same nearby global sites, including neighbors.
    let site = (center / SITE_M).floor();
    let v14_world = super::formation::v14(generator.seed());
    for z in -sites..=sites {
        for y in -sites..=sites {
            for x in -sites..=sites {
                let key = [site.x as i64 + x, site.y as i64 + y, site.z as i64 + z];
                let hash = spatial_seed(generator.seed(), 0x464f_5245_5354, key[0], key[1], key[2]);
                let modern = super::formation::modern(generator.seed());
                if !modern && hash & 3 != 0 {
                    continue;
                }
                let mut sample = (DVec3::new(key[0] as f64, key[1] as f64, key[2] as f64)
                    + DVec3::splat(0.5))
                    * SITE_M;
                if modern {
                    let jitter =
                        |shift: u32| (((hash >> shift) & 1023) as f64 / 1023.0 - 0.5) * 5.0;
                    sample += DVec3::new(jitter(0), jitter(10), jitter(20));
                }
                if sites == 3 {
                    // Too far to matter, told without asking the terrain: half
                    // a chunk + crown + clump aside, + height above, + root below.
                    let off = sample - center;
                    let rise = off.dot(center) / center.length();
                    if !(-56.0..34.0).contains(&rise) || off.length_squared() - rise * rise > 50.0 * 50.0 {
                        continue;
                    }
                }
                let core = Vec3d::new(sample.x, sample.y, sample.z);
                let surface = memo::surface(generator, radius, core);
                // Only the cell containing the surface owns an anchor (no duplicates).
                if (sample.length() - surface).abs() > SITE_M * 0.45 {
                    continue;
                }
                let genome_world = super::formation::geology(generator.seed());
                // One community per site: every tree of a clump shares it.
                let site_community = super::formation::subbiomes(generator.seed()).then(|| {
                    memo::community(generator, radius, sample.normalize() * surface)
                });
                let members = if genome_world {
                    clump_members(generator.seed(), sample, hash, site_community)
                } else {
                    vec![(sample, hash, 1.0)]
                };
                for (sample, hash, scale) in members {
                    let core = Vec3d::new(sample.x, sample.y, sample.z);
                    let surface = memo::surface(generator, radius, core);
                    if memo::liquid(generator, radius, core).is_some() {
                        continue;
                    }
                    let root = sample.normalize() * surface;
                    if formations
                        .iter()
                        .any(|f| f.center.distance(root) < f.radius * 1.4)
                        || super::resonance::claims(generator, radius, root) || super::terragarden::claims(generator, radius, root) || super::tell::claims(generator, radius, root) || super::lodestone::claims(generator, radius, root) || super::hulk::claims(generator, radius, root) || super::warren::claims(generator, radius, root) || super::metropolis::claims(generator, radius, root)
                    {
                        continue;
                    }
                    let local_core = Vec3d::new(root.x, root.y, root.z);
                    let community = site_community;
                    let trees = community.map_or_else(
                        || super::ecology::sample(generator.seed(), local_core).forest * 0.82,
                        |c| c.trees,
                    ) * super::ecology_v10::succession(generator.seed(), root).density();
                    if modern && !genome_world && crate::core::seed::unit_float(hash) > trees {
                        continue;
                    }
                    let biome = memo::biome(generator, Vec3d::new(root.x, root.y, root.z));
                    if !species::life_biome(biome) && !super::formation::subbiomes(generator.seed())
                    {
                        continue;
                    }
                    let niche = if modern {
                        ((super::planet::value_noise(
                            generator.seed(),
                            0x5350_4543,
                            local_core,
                            1.0 / 120.0,
                        ) + 1.0)
                            * 1.49) as u8
                    } else {
                        ((hash >> 24) % 3) as u8
                    };
                    let mut species = species::flora(generator.seed(), biome, niche.min(2));
                    let base_height = species.height_m;
                    if let Some(community) = community {
                        use super::ecology::SubBiome as S;
                        match community.kind {
                            S::Upland => {
                                species.form = FloraForm::Spire;
                                species.height_m *= 0.75;
                            }
                            S::DryMeadow => {
                                species.form = FloraForm::Umbrella;
                                species.height_m *= 0.65;
                            }
                            S::Riparian => {
                                species.form = FloraForm::Umbrella;
                                species.crown_m *= 1.15;
                            }
                            S::DenseForest => {
                                species.form = FloraForm::Canopy;
                                species.height_m *= 1.12;
                            }
                            S::Woodland | S::Meadow => {
                                species.form = FloraForm::Canopy;
                            }
                            // Regional mutations: the same species changes
                            // silhouette, not identity. Height and crown come
                            // from the profile when the genome is built.
                            S::CoastalGrove | S::Mangrove => {
                                species.form = FloraForm::Umbrella;
                            }
                            S::FernGrove | S::SilicifiedGrove => {
                                species.form = FloraForm::Canopy;
                            }
                            S::BorealWoodland => {
                                species.form = FloraForm::Spire;
                            }
                            S::BioluminescentPrairie => {
                                species.form = FloraForm::Umbrella;
                            }
                            _ => {}
                        }
                        species.skin = if community.kind == S::DryMeadow { 2 } else { 0 };
                    }
                    let atmosphere = Planet::air_at(generator.seed(), root);
                    if !species.habitat.supports(
                        atmosphere.surface_temperature_k,
                        atmosphere.surface_pressure_pa,
                    ) {
                        continue;
                    }
                    let up = root.normalize();
                    let tangent = if up.y.abs() < 0.9 { DVec3::Y } else { DVec3::X };
                    let east = tangent.cross(up).normalize();
                    let north = up.cross(east);
                    if modern
                        && [east, -east, north, -north].into_iter().any(|side| {
                            let p = root + side * 2.0;
                            (memo::surface(generator, radius, Vec3d::new(p.x, p.y, p.z)) - surface)
                                .abs()
                                > 2.0
                        })
                    {
                        continue;
                    }
                    if v14_world && scale > 0.5 && stamp_arbor(chunk, pos, generator, &grid, &mut column_dirs, root, hash, scale, biome, community, atmosphere.surface_temperature_k) {
                        continue;
                    }
                    let variation = if modern {
                        0.80 + crate::core::seed::unit_float(crate::core::seed::mix64(hash)) * 0.35
                    } else {
                        1.0
                    };
                    // Newest worlds: the shape comes from the taxonomic genome.
                    let genome = super::formation::geology(generator.seed()).then(|| {
                        let mut genome =
                            super::plant_genome::tree_in_version(biome, &species.taxon, species.id, v10_world);
                        genome.height_m *= variation * species.height_m / base_height;
                        // Derived Earth lineages inherit permissible growth
                        // plans. Planet + macro-biome selects a shared plan,
                        // avoiding a random mixture at every individual tree.
                        use super::plant_genome::Crown;
                        let identity = crate::core::seed::mix64(
                            generator.seed() ^ u64::from(biome.surface_id()),
                        );
                        match species.taxon.genus {
                            "Umbracula" if identity % 3 == 0 => {
                                genome.crown = Crown::Fungiform;
                                genome.crown_m *= 1.3;
                                genome.density = 0.95;
                            }
                            "Stromboplax" if identity % 3 == 1 => {
                                genome.crown = Crown::Coral;
                                genome.trunks = 1;
                                genome.crown_base = 0.30;
                                genome.density = 1.0;
                            }
                            _ => {}
                        }
                        genome
                    });
                    let variation = variation * scale;
                    let profile = community.map(|c| c.kind.profile());
                    let genome = genome.map(|mut genome| {
                        genome.height_m *= scale;
                        // Hierarchical variant: the same species keeps its
                        // lineage but shifts height and leaf palette, so two
                        // groves of one sub-biome never look identical.
                        // Applied before the sub-biome tint: a mangrove's
                        // blue-green is the identity of that clearing, so the
                        // regional step must not wash it out.
                        if let Some(variant) = community.map(|c| c.variant) {
                            genome.height_m *= variant.tree_height;
                            // The crown follows the trunk, or a tall variant
                            // grows a stretched pole with a crown too small to
                            // close over it. Allometry is sub-linear: taller
                            // trees are proportionally narrower.
                            genome.crown_m *= variant.tree_height.powf(0.75);
                            genome.leaf =
                                super::plant_genome::nearby_leaf(genome.leaf, variant.hue_shift);
                        }
                        if let Some(profile) = profile {
                            genome.height_m *= profile.height;
                            genome.crown_m *= profile.crown;
                            genome.lean = (genome.lean + profile.lean).clamp(-0.6, 0.6);
                            if let Some(leaf) = profile.leaf {
                                genome.leaf = leaf;
                            }
                            if let Some(bark) = profile.bark {
                                genome.bark = bark;
                            }
                        }
                        // Open-grown trees keep low branches; closed-canopy
                        // trees lift their crowns to compete for light. A lone
                        // meadow tree with a forest crown reads as a bare pole
                        // with a cap at the top of the frame.
                        if let Some(community) = community {
                            let openness = 1.0 - community.trees.clamp(0.0, 1.0);
                            genome.crown_base =
                                (genome.crown_base - 0.16 * openness).clamp(0.16, 0.72);
                            genome.crown_m *= 1.0 + 0.15 * openness;
                        }
                        // Moist forests are draped in vines.
                        let lush = community.is_some_and(|c| c.kind.is_damp());
                        let roll = crate::core::seed::unit_float(crate::core::seed::mix64(
                            hash ^ 0x56494e45,
                        ));
                        if lush
                            && scale > 0.7
                            && roll < 0.6
                            && genome.crown != super::plant_genome::Crown::Palm
                        {
                            genome.vines_m = genome.vines_m.max(2.0 + roll * 7.0);
                        }
                        if super::formation::scenic(generator.seed()) {
                            use super::plant_genome::Crown;
                            genome.height_m = genome.height_m.min(24.0);
                            genome.crown_m *= scale.powf(0.65);
                            genome.flowers = None;
                            // Airy crowns and clear sightlines under every tree.
                            genome.density = genome.density.clamp(0.58, 0.76);
                            genome.trunk_radius_m =
                                (genome.trunk_radius_m * 0.68).clamp(0.26, 0.72);
                            genome.crown_base = genome.crown_base.clamp(0.45, 0.65);
                            if let Some(c) = community {
                                use super::ecology::SubBiome as S;
                                let biolum_grove = matches!(biome.surface_id(), 166 | 229 | 241)
                                    || c.kind == S::BioluminescentPrairie;
                                let blossom_here = !biolum_grove
                                    && matches!(c.kind, S::Woodland | S::Meadow | S::CoastalGrove)
                                    && super::landscape::sample(generator.seed(), local_core)
                                        .blossom;
                                if biolum_grove {
                                    // Dark canopy silhouette with chosen glowing spore-pods.
                                    genome.crown = if c.kind == S::Riparian {
                                        Crown::Weeping
                                    } else {
                                        Crown::Sphere
                                    };
                                    genome.height_m = genome.height_m.clamp(7.5, 16.5);
                                    genome.crown_m = (genome.height_m * 0.46).clamp(3.8, 7.2);
                                    genome.crown_base = genome.crown_base.clamp(0.46, 0.60);
                                    genome.leaf = if matches!(biome.surface_id(), 166 | 241) {
                                        14
                                    } else {
                                        4
                                    };
                                    genome.bark = 5;
                                    let glow = if hash % 4 == 0 { 19 } else { 18 };
                                    genome.flowers = Some(glow);
                                    genome.vines_m = genome.vines_m.min(2.6);
                                } else if blossom_here {
                                    genome.crown = Crown::Sphere;
                                    genome.height_m = genome.height_m.clamp(6.5, 13.5);
                                    genome.crown_m = (genome.height_m * 0.46).clamp(3.6, 6.8);
                                    genome.crown_base = genome.crown_base.clamp(0.48, 0.62);
                                    genome.leaf = if hash % 5 == 0 { 17 } else { 16 };
                                    genome.bark = 5;
                                    genome.vines_m = 0.0;
                                } else {
                                    match c.kind {
                                        S::DryMeadow | S::SilicifiedGrove => {
                                            genome.crown = Crown::Umbrella;
                                            genome.height_m = genome.height_m.clamp(5.2, 9.2);
                                            genome.crown_m =
                                                (genome.height_m * 0.68).clamp(4.2, 7.8);
                                            genome.crown_base = genome.crown_base.clamp(0.66, 0.78);
                                            genome.leaf = if hash % 3 == 0 { 5 } else { 2 };
                                            genome.bark = 1;
                                            genome.vines_m = 0.0;
                                        }
                                        S::Riparian | S::Mangrove => {
                                            genome.crown = Crown::Weeping;
                                            genome.height_m = genome.height_m.clamp(7.0, 15.0);
                                            genome.crown_m =
                                                (genome.height_m * 0.48).clamp(4.0, 7.4);
                                            genome.crown_base = genome.crown_base.clamp(0.46, 0.60);
                                            genome.leaf = if hash % 3 == 0 { 4 } else { 0 };
                                            genome.bark = if c.kind == S::Mangrove { 3 } else { 0 };
                                            genome.vines_m = genome.vines_m.max(3.5);
                                        }
                                        S::BorealWoodland | S::Upland
                                            if !matches!(genome.leaf, 0 | 3 | 4) =>
                                        {
                                            genome.leaf = [4, 0, 3][(hash % 3) as usize];
                                        }
                                        S::Woodland
                                        | S::DenseForest
                                        | S::FernGrove
                                        | S::Meadow
                                        | S::CoastalGrove
                                            if !matches!(
                                                biome.surface_id(),
                                                141 | 142 | 166 | 241
                                            ) && !matches!(genome.leaf, 0 | 3 | 4 | 5) =>
                                        {
                                            genome.leaf = [0, 4, 5, 0][(hash % 4) as usize];
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            if matches!(
                                genome.crown,
                                Crown::Sphere | Crown::Umbrella | Crown::Weeping
                            ) {
                                genome.crown_m =
                                    genome.crown_m.max(genome.height_m * 0.30).min(8.2);
                            }
                        }
                        // The planet's physics, last so no per-kind clamp
                        // undoes it: gravity sets how tall wood can stand,
                        // the star sets the pigment.
                        if let Some(ctx) = super::planet_context::get(generator.seed()) {
                            let f = super::planet_context::tree_height_factor(ctx.gravity_g);
                            genome.height_m *= f;
                            genome.crown_m *= f.sqrt();
                            genome.leaf = super::plant_genome::star_leaf(
                                genome.leaf,
                                ctx.star,
                                crate::core::seed::mix64(generator.seed() ^ u64::from(genome.leaf)),
                            );
                        }
                        genome
                    });
                    let height = genome.map_or(species.height_m * variation, |g| g.height_m);
                    let crown = genome.map_or(species.crown_m * variation, |g| {
                        g.crown_m
                            + g.lean * g.height_m
                            + if g.trunks > 1 {
                                g.trunk_radius_m * 2.2
                            } else {
                                0.0
                            }
                    });
                    let detailed = super::formation::hydrology(generator.seed());
                    let fallen = detailed && hash % 37 == 0;
                    let dead = detailed && hash % 29 == 0;
                    let sculpted = super::formation::scenic(generator.seed());
                    let shape = genome
                        .as_ref()
                        .filter(|_| sculpted && !dead && !fallen)
                        .map(|g| super::landscape::TreeShape::new(g, hash));
                    // Branch endpoints in the radial tangent frame. Crowns grow
                    // around endpoints, not just around one vertical cylinder.
                    let branches: Vec<(DVec3, DVec3)> =
                        if modern && species.form != FloraForm::Rosette {
                            (0..4)
                                .map(|i| {
                                    let angle = i as f64 * 2.39996 + (hash & 255) as f64 * 0.0245;
                                    let h = height * (0.42 + i as f64 * 0.095);
                                    let length = crown * (0.85 + (i % 2) as f64 * 0.25);
                                    (
                                        DVec3::new(0.0, h, 0.0),
                                        DVec3::new(
                                            angle.cos() * length,
                                            h + height * 0.16,
                                            angle.sin() * length,
                                        ),
                                    )
                                })
                                .collect()
                        } else {
                            Vec::new()
                        };
                    if root.distance(center) > height + CHUNK_SIZE as f64 * VOXEL_SIZE_M * 0.87 {
                        continue;
                    }
                    let midpoint = root + up * (height * 0.5);
                    // Bounds in grid cells; a tree across a face seam scans the chunk.
                    let g = grid.locate(midpoint);
                    let size = CHUNK_SIZE as f64;
                    let (reach, tall) = (
                        (if fallen { height * 0.7 } else { crown + 2.0 }) / 0.7,
                        height * 0.5 + 3.0,
                    );
                    let z0 = g.r - pos.z as f64 * size;
                    let (low, high) = if g.face == chunk_face {
                        let (x0, y0) = (g.a - chunk_a as f64 * size, g.b - pos.y as f64 * size);
                        (
                            DVec3::new(x0 - reach, y0 - reach, z0 - tall),
                            DVec3::new(x0 + reach, y0 + reach, z0 + tall),
                        )
                    } else {
                        (
                            DVec3::new(0.0, 0.0, z0 - tall),
                            DVec3::new(size, size, z0 + tall),
                        )
                    };
                    let low = low.floor().max(DVec3::ZERO);
                    let high = high.ceil().min(DVec3::splat(size - 1.0));
                    for vz in low.z as usize..=high.z.max(0.0) as usize {
                        for vy in low.y as usize..=high.y.max(0.0) as usize {
                            for vx in low.x as usize..=high.x.max(0.0) as usize {
                                if vx >= CHUNK_SIZE || vy >= CHUNK_SIZE || vz >= CHUNK_SIZE {
                                    continue;
                                }
                                let existing = chunk.get(vx, vy, vz);
                                if existing.is_solid()
                                    && !(sculpted && matches!(existing.id, FOLIAGE | VINE))
                                {
                                    continue;
                                }
                                let world = column_dirs.point(vx, vy, vz);
                                let d = world - root;
                                let h = d.dot(up);
                                if h < -0.5 || h > height + 2.0 {
                                    continue;
                                }
                                let a = d.dot(east);
                                let b = d.dot(north);
                                if let (Some(genome), false) = (genome.as_ref(), fallen) {
                                    let cell = |a, h, b| scenic_cell(genome, shape.as_ref(), a, h, b, hash, dead, v10_world);
                                    if let Some((mut id, mut state)) = cell(a, h, b) {
                                        // v12: a trunk ending inside its crown is
                                        // capped by leaves, not by a bare log.
                                        if v12_world && id == BARK && cell(a, h + 1.0, b).is_none() {
                                            if let Some(leaf) = [(2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0)]
                                                .into_iter()
                                                .filter_map(|(x, y)| cell(a + x, h, b + y))
                                                .find(|c| c.0 == FOLIAGE)
                                            {
                                                (id, state) = leaf;
                                            }
                                        }
                                        if matches!(existing.id, FOLIAGE | VINE) && id != BARK {
                                            continue;
                                        }
                                        chunk.set(
                                            vx,
                                            vy,
                                            vz,
                                            Voxel {
                                                id,
                                                orientation: 0,
                                                state_data: state,
                                            },
                                        );
                                    }
                                    continue;
                                }
                                let r = a.same_hypot(b);
                                let trunk_height = if species.form == FloraForm::Rosette {
                                    height * 0.63
                                } else {
                                    height
                                };
                                let branch = branches.iter().any(|(start, end)| {
                                    let point = DVec3::new(a, h, b);
                                    let segment = *end - *start;
                                    let t = ((point - *start).dot(segment)
                                        / segment.length_squared())
                                    .clamp(0.0, 1.0);
                                    point.distance(*start + segment * t) < 0.60 - t * 0.15
                                });
                                let trunk = branch
                                    || r < (species.trunk_radius_m
                                        * (1.0 - h / height * 0.45).max(0.4))
                                    .max(VOXEL_SIZE_M * 0.90)
                                        && h <= trunk_height;
                                let roots = detailed
                                    && !fallen
                                    && h < 1.6
                                    && r < 2.0
                                    && (a.abs() < 0.4 || b.abs() < 0.4)
                                    && h < 1.5 - r * 0.45;
                                let canopy = branches.iter().any(|(_, end)| {
                                    ((a - end.x) / (crown * 0.65)).powi(2)
                                        + ((b - end.z) / (crown * 0.65)).powi(2)
                                        + ((h - end.y) / (height * 0.17)).powi(2)
                                        < 1.0
                                }) || match species.form {
                                    FloraForm::Canopy => {
                                        (r / crown).powi(2)
                                            + ((h - height * 0.83) / (height * 0.30)).powi(2)
                                            < 1.0
                                    }
                                    FloraForm::Spire => {
                                        h > height * 0.22
                                            && h < height + 1.0
                                            && r < crown * (1.0 - h / height).max(0.12)
                                    }
                                    FloraForm::Umbrella => {
                                        (r / crown).powi(2) + ((h - height) / 1.5).powi(2) < 1.0
                                    }
                                    FloraForm::Rosette => {
                                        r < crown
                                            && (h - (height * 0.55 + r / crown * height * 0.35))
                                                .abs()
                                                < 0.8
                                    }
                                    // Mushroom cap: wide dome on a short stalk.
                                    FloraForm::Fungus => {
                                        (r / crown).powi(2)
                                            + ((h - height * 0.72) / (height * 0.30)).powi(2)
                                            < 1.0
                                    }
                                    // Flower head: small ball at the stem tip.
                                    FloraForm::Flower => {
                                        (r / crown).powi(2)
                                            + ((h - height * 0.85) / (height * 0.22)).powi(2)
                                            < 1.0
                                    }
                                };
                                let strand = (((a * 1.5).round() as i64 * 31)
                                    ^ ((b * 1.5).round() as i64 * 17)
                                    ^ hash as i64)
                                    & 15
                                    == 0;
                                let vines = strand
                                    && r > crown * 0.65
                                    && r < crown * 0.9
                                    && h > height - 5.0
                                    && h < height;
                                let log =
                                    fallen && a.abs() < height * 0.6 && b.abs() < 0.65 && h < 1.1;
                                let id = if fallen {
                                    if log {
                                        BARK
                                    } else {
                                        continue;
                                    }
                                } else if trunk || roots {
                                    BARK
                                } else if canopy && !dead {
                                    FOLIAGE
                                } else if vines && !dead {
                                    VINE
                                } else {
                                    continue;
                                };
                                chunk.set(
                                    vx,
                                    vy,
                                    vz,
                                    Voxel {
                                        id,
                                        orientation: 0,
                                        state_data: species.skin,
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Plants one of the `arbor` lineages. False leaves the place to the ordinary
/// flora: blossom and glowing groves, dead and fallen trees, other stands.
#[allow(clippy::too_many_arguments)]
fn stamp_arbor(
    chunk: &mut ChunkData,
    pos: ChunkPos,
    generator: &PlanetGenerator,
    grid: &crate::voxel::cubesphere::Grid,
    dirs: &mut ColumnDirs,
    root: DVec3,
    hash: u64,
    scale: f64,
    biome: super::biome::Biome,
    community: Option<super::ecology::Community>,
    kelvin: f64,
) -> bool {
    use super::{arbor, ecology::SubBiome as S};
    let seed = generator.seed();
    let Some(c) = community else { return false };
    if hash % 37 == 0 || hash % 29 == 0 || matches!(biome.surface_id(), 166 | 229 | 241) || c.kind == S::BioluminescentPrairie
        || matches!(c.kind, S::Woodland | S::Meadow | S::CoastalGrove) && super::landscape::sample(seed, Vec3d::new(root.x, root.y, root.z)).blossom
    {
        return false;
    }
    let Some(id) = arbor::at(seed, kelvin, c.kind.is_damp(), root, hash) else { return false };
    let kind = &arbor::ARBORS[id];
    let context = super::planet_context::get(seed);
    let tree = arbor::Tree::new(kind, scale * made_tall(seed, id) * context.map_or(1.0, |c| super::planet_context::tree_height_factor(c.gravity_g)), hash);
    let center = grid.chunk_center(pos);
    // Below the root too: a leg or an arch foot may stand on lower ground.
    let (deep, high) = (-3.0, tree.height + 3.0);
    if root.distance(center) > high.same_hypot(tree.reach) + CHUNK_SIZE as f64 * 0.87 {
        return true;
    }
    let up = root.normalize();
    let side = if up.y.abs() < 0.9 { DVec3::Y } else { DVec3::X };
    let east = side.cross(up).normalize();
    let north = up.cross(east);
    let leaf = super::arbor_life::leaves(id, seed)[usize::from(!kind.glows && hash % 5 == 0)];
    let size = CHUNK_SIZE as f64;
    let at = grid.locate(root);
    let face = crate::voxel::cubesphere::split(pos.x);
    // Cells narrow towards the cube corners, like the bounds in `stamp`.
    let reach = (tree.reach + 1.0) / 0.7;
    let span = |middle: f64, low: f64, high: f64| (middle + low).floor().clamp(0.0, size) as usize..(middle + high).ceil().clamp(0.0, size) as usize;
    let (xs, ys) = if at.face == face.0 {
        (span(at.a - face.1 as f64 * size, -reach, reach), span(at.b - pos.y as f64 * size, -reach, reach))
    } else {
        (0..CHUNK_SIZE, 0..CHUNK_SIZE)
    };
    for z in span(at.r - pos.z as f64 * size, deep - 1.0, high + 1.0) {
        for y in ys.clone() {
            for x in xs.clone() {
                let old = chunk.get(x, y, z);
                if old.is_solid() && !matches!(old.id, FOLIAGE | VINE) {
                    continue;
                }
                let d = dirs.point(x, y, z) - root;
                let p = DVec3::new(d.dot(east), d.dot(up), d.dot(north));
                if p.y < deep {
                    continue;
                }
                let (id, state_data) = match tree.part(p) {
                    Some(arbor::Part::Wood) => (BARK, kind.bark),
                    Some(_) if old.is_solid() || p.y < 0.0 => continue,
                    Some(arbor::Part::Leaf) => (FOLIAGE, leaf),
                    Some(arbor::Part::Pod) => (FOLIAGE, kind.leaves[1]),
                    Some(arbor::Part::Vine) => (VINE, leaf),
                    None => continue,
                };
                chunk.set(x, y, z, Voxel { id, orientation: 0, state_data });
            }
        }
    }
    true
}

/// Trees of one site: a lone tree, or a clump with a main tree, adults,
/// young trees and understory shrubs. Clump size follows the community
/// density and a ~48 m noise, so forests have dense cores and clearings.
fn clump_members(
    seed: u64,
    sample: DVec3,
    hash: u64,
    community: Option<super::ecology::Community>,
) -> Vec<(DVec3, u64, f64)> {
    use crate::core::seed::{mix64, unit_float};
    let trees = community.map_or(0.0, |c| c.trees);
    let cluster = (super::planet::value_noise(
        seed,
        0x434c_554d,
        Vec3d::new(sample.x, sample.y, sample.z),
        1.0 / 48.0,
    ) + 1.0)
        * 0.5;
    let density = trees * (0.2 + cluster * 1.6);
    let mut count = (density * 6.0).round() as usize;
    if count == 0 && unit_float(hash) < trees * 2.0 {
        count = 1;
    }
    let up = sample.normalize();
    let side = if up.y.abs() < 0.9 { DVec3::Y } else { DVec3::X };
    let east = side.cross(up).normalize();
    let north = up.cross(east);
    let scenic = super::formation::scenic(seed);
    let savanna = scenic
        && community.is_some_and(|c| {
            matches!(
                c.kind,
                super::ecology::SubBiome::DryMeadow | super::ecology::SubBiome::SilicifiedGrove
            )
        });
    let cap = if savanna {
        2
    } else if scenic {
        4
    } else {
        8
    };
    (0..count.min(cap))
        .map(|i| {
            let h = mix64(hash ^ (i as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            if i == 0 {
                return (sample, hash, 1.0);
            }
            let angle = unit_float(h) * std::f64::consts::TAU;
            let distance = if savanna {
                7.5 + unit_float(h >> 21) * 5.0
            } else if scenic {
                5.0 + unit_float(h >> 21) * 5.5
            } else {
                2.5 + unit_float(h >> 21) * 5.0
            };
            let u = unit_float(mix64(h));
            let scale = if scenic {
                if u < 0.15 {
                    0.35 + u
                } else if u < 0.40 {
                    0.60 + u * 0.4
                } else {
                    0.85 + u * 0.20
                }
            } else if u < 0.30 {
                0.15 + u * 0.33
            } else if u < 0.60 {
                0.35 + (u - 0.30) * 0.8
            } else {
                0.80 + (u - 0.60) * 0.6
            };
            (
                sample + (east * angle.cos() + north * angle.sin()) * distance,
                h,
                scale,
            )
        })
        .collect()
}

/// Distância mínima entre um ponto e a célula unitária centrada em `(a, b)`.
///
/// A célula cobre meio metro para cada lado do centro. Testar só o centro
/// deixa um tronco de 0,55 m cair entre quatro centros e desaparecer; a copa
/// continua sendo estampada, e o resultado é folhagem flutuando no ar.
fn cell_distance(a: f64, b: f64, ca: f64, cb: f64) -> f64 {
    ((a - ca).abs() - 0.5)
        .max(0.0)
        .same_hypot(((b - cb).abs() - 0.5).max(0.0))
}

fn scenic_cell(
    g: &super::plant_genome::PlantGenome,
    shape: Option<&super::landscape::TreeShape>,
    a: f64,
    h: f64,
    b: f64,
    salt: u64,
    dead: bool,
    v10: bool,
) -> Option<(u16, u8)> {
    let p = DVec3::new(a, h, b);
    if shape.is_some_and(|s| s.wood(p)) {
        return Some((BARK, g.bark));
    }
    let base = genome_cell(g, a, h, b, salt, dead, v10);
    if base.is_some() {
        return base;
    }
    let cell = crate::core::seed::mix64(
        salt ^ ((a.round() as i64 as u64) << 40)
            ^ ((h.round() as i64 as u64) << 20)
            ^ (b.round() as i64 as u64),
    );
    if let Some(d2) = shape.and_then(|s| s.lobe_distance_sq(p)) {
        let keep = (0.56 + 0.34 * g.density) * (1.12 - d2 * 0.48);
        if d2 < 0.52 || crate::core::seed::unit_float(cell) < keep {
            return Some((FOLIAGE, g.leaf));
        }
    }
    if shape.is_some_and(|s| s.weeping_vine(p, g.vines_m)) {
        let strand = (((a.round() as i64) * 31) ^ ((b.round() as i64) * 17) ^ salt as i64) & 7 == 0;
        if strand {
            let vine_leaf = g
                .flowers
                .filter(|&f| f >= 18 && cell % 5 == 0)
                .unwrap_or(g.leaf);
            return Some((VINE, vine_leaf));
        }
    }
    None
}

/// Block for one cell of a genome tree, in the tangent frame of its root.
fn genome_cell(
    genome: &super::plant_genome::PlantGenome,
    a: f64,
    h: f64,
    b: f64,
    salt: u64,
    dead: bool,
    v10: bool,
) -> Option<(u16, u8)> {
    use super::plant_genome::Crown;
    for t in 0..genome.trunks {
        // A dead tree is a broken snag, not a full-height bare pole.
        let top = if dead {
            genome.trunk_height(t) * 0.5
        } else {
            genome.trunk_height(t)
        };
        if (-0.5..=top).contains(&h) {
            let (ca, cb) = genome.trunk_center(t, h, salt);
            let mut radius = (genome.trunk_radius_m * (1.0 - h / top * 0.45)).max(0.55);
            if dead {
                radius *= 0.6;
            }
            // A célula conta se o seu quadrado toca o cilindro, não só se o
            // centro dele está dentro.
            let mangrove = v10 && genome.crown == super::plant_genome::Crown::Mangrove;
            if cell_distance(a, b, ca, cb) < radius && (!mangrove || h > 1.05) {
                // Madeira morta perde a cor da casca viva: cinza.
                return Some((BARK, if dead { 1 } else { genome.bark }));
            }
            // Buttress roots: four low arms gripping the ground (salt-rotated);
            // tall trees grow taller fins. Mangroves instead stand on arching
            // prop roots that leave the trunk above the mud.
            if v10 && h >= -0.5 && h < 2.6 {
                let (dx, dz) = (a - ca, b - cb);
                let rr = dx.same_hypot(dz);
                let rot = (salt & 255) as f64 * 0.0245;
                if mangrove && rr > 0.01 && rr < radius + 2.3 {
                    let pa = (dz.atan2(dx) - rot).rem_euclid(std::f64::consts::FRAC_PI_3);
                    let off = pa.min(std::f64::consts::FRAC_PI_3 - pa);
                    let line_h = 1.25 - (rr - radius) * 0.55;
                    if off < 0.30 && (h - line_h).abs() < 0.45 {
                        return Some((BARK, if dead { 1 } else { genome.bark }));
                    }
                } else if rr > 0.01 && rr > radius * 0.8 {
                    let tall = top > 16.0;
                    let reach = if tall { 2.6 } else { 1.4 };
                    if rr < radius + reach {
                        let pa = (dz.atan2(dx) - rot).rem_euclid(std::f64::consts::FRAC_PI_2);
                        let off = pa.min(std::f64::consts::FRAC_PI_2 - pa);
                        let h_max = if tall {
                            2.4 - (rr - radius) * 0.75
                        } else {
                            1.35 - (rr - radius) * 0.65
                        };
                        if off < 0.38 && h < h_max {
                            return Some((BARK, if dead { 1 } else { genome.bark }));
                        }
                    }
                }
            }
        }
    }
    if dead {
        return None;
    }
    // Dichotomous (dragon tree): the trunk forks into three bare stems,
    // each ending in a dense umbrella cluster. Stems are bark, clusters
    // are foliage; the gaps between clusters let the sky through.
    if v10 && genome.crown == super::plant_genome::Crown::Dichotomous {
        let top = genome.trunk_height(0);
        let (ca, cb) = genome.trunk_center(0, top, salt);
        let start = DVec3::new(ca, top * 0.55, cb);
        let p = DVec3::new(a, h, b);
        let cell = crate::core::seed::mix64(
            salt ^ ((a.round() as i64 as u64) << 40)
                ^ ((h.round() as i64 as u64) << 20)
                ^ (b.round() as i64 as u64),
        );
        for k in 0..3 {
            let ang = k as f64 * 2.094 + (salt & 255) as f64 * 0.0245;
            let end = DVec3::new(
                ca + ang.cos() * genome.crown_m * 0.8,
                top + 0.6,
                cb + ang.sin() * genome.crown_m * 0.8,
            );
            let seg = end - start;
            let t = ((p - start).dot(seg) / seg.length_squared()).clamp(0.0, 1.0);
            if p.distance(start + seg * t) < 0.5 {
                return Some((BARK, genome.bark));
            }
            let rad = genome.crown_m * 0.45;
            let d2 = ((p.x - end.x) / rad).powi(2)
                + ((p.y - end.y) / 1.1).powi(2)
                + ((p.z - end.z) / rad).powi(2);
            if d2 < 1.0 {
                if d2 > 0.45 && crate::core::seed::unit_float(cell) > 0.55 + 0.45 * genome.density {
                    return None;
                }
                let leaf = match genome.flowers {
                    Some(f) if cell % 11 == 0 => f,
                    _ => genome.leaf,
                };
                return Some((FOLIAGE, leaf));
            }
        }
        return None;
    }
    // Stable per cell, whichever chunk computes it.
    let cell = crate::core::seed::mix64(
        salt ^ ((a.round() as i64 as u64) << 40)
            ^ ((h.round() as i64 as u64) << 20)
            ^ (b.round() as i64 as u64),
    );
    let leaf = |cell: u64| match genome.flowers {
        Some(flower) if cell % 11 == 0 => flower,
        _ => genome.leaf,
    };
    for t in 0..genome.trunks {
        let top = genome.trunk_height(t);
        let (ca, cb) = genome.trunk_center(t, top, salt);
        let (x, y, z) = (a - ca, h - top, b - cb);
        let r = x.same_hypot(z);
        let c = genome.crown_m * (1.0 - f64::from(t) * 0.1);
        // Lobed silhouette: the crown radius breathes with the angle, so no
        // crown reads as a perfect ellipsoid/disk from any side.
        let ang = z.atan2(x);
        let wobble = 1.0
            + 0.16 * (5.0 * ang + (salt & 255) as f64 * 0.0245).sin()
            + 0.09 * (9.0 * ang + ((salt >> 8) & 255) as f64 * 0.0245).sin();
        let cw = if v10 { c * wobble } else { c };
        let depth = (top * (1.0 - genome.crown_base)).max(1.5);
        let inside = match genome.crown {
            Crown::Sphere => {
                (r / cw).powi(2) + ((y + depth * 0.35) / (depth * 0.55).max(1.5)).powi(2) < 1.0
            }
            Crown::Cone => y > -depth && y < 1.0 && r < cw * ((1.0 - y) / (depth + 1.0)),
            Crown::Umbrella => y > -1.0 && (r / cw).powi(2) + ((y - 0.3) / 1.3).powi(2) < 1.0,
            Crown::Tiers => {
                // Andares são verticilos, não prateleiras: o espaçamento é
                // fixo (~3,2 m) e uma árvore alta ganha mais andares em vez de
                // vãos maiores. A espessura deixa uma fenda de um bloco para a
                // luz passar; quatro discos finos separados por metros de ar
                // liam como plataformas flutuando em volta do tronco.
                let tiers = (depth / 3.2).round().clamp(3.0, 8.0) as usize;
                let spacing = depth / (tiers - 1) as f64;
                let half = (spacing * 0.5 - 0.5).max(0.9);
                (0..tiers).any(|k| {
                    let level = -depth + k as f64 * spacing;
                    (y - level).abs() < half && r < cw * (1.0 - k as f64 * 0.14)
                })
            }
            Crown::Weeping => {
                (r / cw).powi(2) + ((y + depth * 0.3) / (depth * 0.5).max(1.5)).powi(2) < 1.0
                    || (r > cw * 0.6 && r < cw && y > -depth * 1.1 && y < 0.0 && cell % 3 == 0)
            }
            Crown::Palm => {
                let fronds = 7.0;
                let angle = z.atan2(x).rem_euclid(std::f64::consts::TAU / fronds)
                    - std::f64::consts::PI / fronds;
                (r < 0.9 && y.abs() < 0.9)
                    || (r < c
                        && (r * angle).abs() < 0.6
                        && (y - (0.3 - (r / c).powi(2) * 2.0)).abs() < 0.6)
            }
            Crown::Column => y > -depth && y < 1.0 && r < cw * 0.6,
            Crown::Fungiform => {
                // v10: scalloped underside and drooping rim instead of a
                // flat-bottomed disk. Older worlds keep the original dome.
                let scallop = if v10 {
                    0.55 * (5.0 * ang + (salt & 255) as f64 * 0.0245).sin()
                } else {
                    0.0
                };
                let droop = if v10 { (r / cw) * 0.55 } else { 0.0 };
                r < cw && y > -1.8 + scallop && y < 1.8 * (1.0 - (r / cw).powi(2)) - droop
            }
            Crown::Coral => {
                // Five thick radial arms grow out of the central axis and
                // split into terminal fingers; the base stays connected.
                let growth = ((y + depth) / depth).clamp(0.0, 1.0);
                let angle = z.atan2(x);
                let arms = (0..5).any(|arm| {
                    let a = f64::from(arm) * std::f64::consts::TAU / 5.0;
                    let along = x * a.cos() + z * a.sin();
                    let across = -x * a.sin() + z * a.cos();
                    along >= 0.0 && (along - c * growth * 0.85).abs() < 1.1 && across.abs() < 0.85
                });
                y > -depth
                    && y < 0.8
                    && (r < 0.9
                        || arms
                        || (growth > 0.72 && r < c && (r * (angle * 5.0).sin()).abs() < 0.75))
            }
            Crown::Domed => {
                // Flattened ellipsoid: wide dome with a clipped flat top.
                (r / cw).powi(2) + ((y + depth * 0.3) / (depth * 0.42).max(1.2)).powi(2) < 1.0
                    && y < depth * 0.10
            }
            Crown::Oval => {
                (r / (cw * 0.72)).powi(2)
                    + ((y + depth * 0.45) / (depth * 0.72).max(1.5)).powi(2)
                    < 1.0
            }
            Crown::Irregular => {
                // Main ellipsoid plus three satellite lobes at salt angles.
                let main = (r / cw).powi(2)
                    + ((y + depth * 0.35) / (depth * 0.55).max(1.5)).powi(2)
                    < 1.0;
                main || (0..3).any(|k| {
                    let a2 = k as f64 * 2.1 + (salt & 255) as f64 * 0.0245;
                    let (lx, ly, lz) = (
                        a2.cos() * cw * 0.55,
                        -depth * 0.25 + (k as f64 - 1.0) * depth * 0.14,
                        a2.sin() * cw * 0.55,
                    );
                    ((x - lx) / (cw * 0.55)).powi(2)
                        + ((y - ly) / (depth * 0.38).max(1.2)).powi(2)
                        + ((z - lz) / (cw * 0.55)).powi(2)
                        < 1.0
                })
            }
            Crown::Candela => {
                let t = ((y + depth) / (depth + 1.0)).clamp(0.0, 1.0);
                y < 1.0 && r < cw * (std::f64::consts::PI * t).sin().powf(0.7)
            }
            Crown::Mangrove => {
                (r / cw).powi(2) + ((y + depth * 0.3) / (depth * 0.42).max(1.2)).powi(2) < 1.0
                    && y < depth * 0.12
            }
            Crown::Dichotomous => false,
        };
        if inside {
            // Thin crowns let light through, but only near the surface:
            // removing cells from the solid core reads as rectangular holes.
            let thin = !v10 || match genome.crown {
                Crown::Sphere => {
                    (r / cw).powi(2) + ((y + depth * 0.35) / (depth * 0.55).max(1.5)).powi(2) > 0.45
                }
                Crown::Umbrella => (r / cw).powi(2) + ((y - 0.3) / 1.3).powi(2) > 0.45,
                Crown::Weeping => {
                    (r / cw).powi(2) + ((y + depth * 0.3) / (depth * 0.5).max(1.5)).powi(2) > 0.45
                }
                Crown::Fungiform => r > cw * 0.72,
                Crown::Domed => {
                    (r / cw).powi(2) + ((y + depth * 0.3) / (depth * 0.42).max(1.2)).powi(2) > 0.45
                }
                Crown::Oval => {
                    (r / (cw * 0.72)).powi(2)
                        + ((y + depth * 0.45) / (depth * 0.72).max(1.5)).powi(2)
                        > 0.45
                }
                Crown::Candela => r > cw * 0.7,
                Crown::Mangrove => r > cw * 0.7,
                _ => true,
            };
            if thin && crate::core::seed::unit_float(cell) > 0.55 + 0.45 * genome.density {
                return None;
            }
            return Some((FOLIAGE, leaf(cell)));
        }
        // O cipó é um anel fino; a célula conta se o quadrado dela cruza o
        // anel, senão o fio cai entre centros e some.
        let r_lo = cell_distance(a, b, ca, cb);
        let r_hi = ((a - ca).abs() + 0.5).same_hypot((b - cb).abs() + 0.5);
        if genome.vines_m > 0.0 && r_lo < c * 0.95 && r_hi > c * 0.55 {
            let strand =
                (((a.round() as i64) * 31) ^ ((b.round() as i64) * 17) ^ salt as i64) & 7 == 0;
            let bottom = -depth * 0.3;
            if strand && y < bottom && y > bottom - genome.vines_m {
                let vine_leaf = genome
                    .flowers
                    .filter(|&f| f >= 18 && cell % 5 == 0)
                    .unwrap_or(genome.leaf);
                return Some((VINE, vine_leaf));
            }
        }
    }
    None
}

/// World-space canopy footprint of a generated scenic tree, so ground cover
/// can place fallen petals, root litter, and shade fungi directly beneath real
/// branches instead of approximating with unrelated regional noise.
#[derive(Clone, Copy, Debug)]
pub struct CanopyFootprint {
    pub root: DVec3,
    pub radius_m: f64,
    pub blossom: bool,
    pub hash: u64,
    pub scale: f64,
    pub community: super::ecology::Community,
}

/// How much taller the demiurge made this lineage here.
fn made_tall(seed: u64, id: usize) -> f64 {
    super::demiurge::plant(seed, id).map_or(1.0, |p| f64::from(p.tall))
}

/// Silhouette of a tree, for drawing it from afar.
pub struct CanopyLook {
    pub height_m: f64,
    pub leaf: u8,
    pub bark: u8,
}

/// Height and colours of the tree `hash` standing at `root`. Exact for the v14
/// lineages; the older genomes are matched by kind of wood, not tree by tree.
pub fn canopy_look(
    generator: &PlanetGenerator,
    root: DVec3,
    hash: u64,
    scale: f64,
    blossom: bool,
    community: super::ecology::Community,
) -> CanopyLook {
    use super::{arbor, ecology::SubBiome as S, planet_context as context};
    let seed = generator.seed();
    let core = Vec3d::new(root.x, root.y, root.z);
    let biome = generator.biome_at(core);
    let world = context::get(seed);
    let tall = world.map_or(1.0, |c| context::tree_height_factor(c.gravity_g));
    let biolum = matches!(biome.surface_id(), 166 | 229 | 241) || community.kind == S::BioluminescentPrairie;
    if scale > 0.5 && !biolum && !blossom {
        let kelvin = Planet::atmosphere_from_seed(seed).surface_temperature_k;
        if let Some(id) = arbor::at(seed, kelvin, community.kind.is_damp(), root, hash) {
            let kind = &arbor::ARBORS[id];
            return CanopyLook {
                height_m: arbor::Tree::new(kind, scale * tall * made_tall(seed, id), hash).height,
                leaf: super::arbor_life::leaves(id, seed)[usize::from(!kind.glows && hash % 5 == 0)],
                bark: kind.bark,
            };
        }
    }
    let niche = ((super::planet::value_noise(seed, 0x5350_4543, core, 1.0 / 120.0) + 1.0) * 1.49) as u8;
    let species = species::flora(seed, biome, niche.min(2));
    let genome = super::plant_genome::tree_in_version(biome, &species.taxon, species.id, true);
    let profile = community.kind.profile();
    let height = genome.height_m * scale * community.variant.tree_height * profile.height;
    let (height_m, leaf, bark) = if biolum {
        (height.clamp(7.5, 16.5), if matches!(biome.surface_id(), 166 | 241) { 14 } else { 4 }, 5)
    } else if blossom {
        (height.clamp(6.5, 13.5), 16, 5)
    } else if matches!(community.kind, S::DryMeadow | S::SilicifiedGrove) {
        (height.clamp(5.2, 9.2), 2, 1)
    } else {
        let leaf = profile.leaf.unwrap_or_else(|| super::plant_genome::nearby_leaf(genome.leaf, community.variant.hue_shift));
        (height.min(24.0), leaf, profile.bark.unwrap_or(genome.bark))
    };
    CanopyLook {
        height_m: height_m * tall,
        leaf: world.map_or(leaf, |c| super::plant_genome::star_leaf(leaf, c.star, crate::core::seed::mix64(seed ^ u64::from(leaf)))),
        bark,
    }
}

pub fn footprints_near(
    generator: &PlanetGenerator,
    radius: f64,
    anchor: DVec3,
    span_m: f64,
) -> Vec<CanopyFootprint> {
    let mut out = Vec::new();
    if !super::formation::scenic(generator.seed()) || radius <= 400.0 {
        return out;
    }
    let formations = super::formations::discover(generator, radius, anchor);
    let cells = (span_m / SITE_M).ceil() as i64 + 1;
    let site = (anchor / SITE_M).floor();
    let max_d2 = (span_m + 14.0).powi(2);
    for dz in -cells..=cells {
        for dy in -cells..=cells {
            for dx in -cells..=cells {
                let key = [site.x as i64 + dx, site.y as i64 + dy, site.z as i64 + dz];
                let mut sample = (DVec3::new(key[0] as f64, key[1] as f64, key[2] as f64)
                    + DVec3::splat(0.5))
                    * SITE_M;
                if sample.distance_squared(anchor) > max_d2 {
                    continue;
                }
                let hash = spatial_seed(generator.seed(), 0x464f_5245_5354, key[0], key[1], key[2]);
                let jitter = |shift: u32| (((hash >> shift) & 1023) as f64 / 1023.0 - 0.5) * 5.0;
                sample += DVec3::new(jitter(0), jitter(10), jitter(20));
                let core = Vec3d::new(sample.x, sample.y, sample.z);
                let surface = generator.surface_radius(core, radius);
                if (sample.length() - surface).abs() > SITE_M * 0.45 {
                    continue;
                }
                let c_site =
                    super::ecology::community(generator, radius, sample.normalize() * surface);
                if c_site.trees <= 0.002 {
                    continue;
                }
                for (member, m_hash, scale) in
                    clump_members(generator.seed(), sample, hash, Some(c_site))
                {
                    if m_hash % 37 == 0 || m_hash % 29 == 0 {
                        continue;
                    }
                    let m_core = Vec3d::new(member.x, member.y, member.z);
                    let m_surface = generator.surface_radius(m_core, radius);
                    if generator.liquid_over(m_core, radius).is_some() {
                        continue;
                    }
                    let root = member.normalize() * m_surface;
                    if root.distance_squared(anchor) > max_d2 {
                        continue;
                    }
                    if formations
                        .iter()
                        .any(|f| f.center.distance(root) < f.radius * 1.4)
                        || super::resonance::claims(generator, radius, root) || super::terragarden::claims(generator, radius, root) || super::tell::claims(generator, radius, root) || super::lodestone::claims(generator, radius, root) || super::hulk::claims(generator, radius, root) || super::warren::claims(generator, radius, root) || super::metropolis::claims(generator, radius, root)
                    {
                        continue;
                    }
                    let up = root.normalize();
                    let tangent = if up.y.abs() < 0.9 { DVec3::Y } else { DVec3::X };
                    let east = tangent.cross(up).normalize();
                    let north = up.cross(east);
                    if [east, -east, north, -north].into_iter().any(|side| {
                        let p = root + side * 2.0;
                        (generator.surface_radius(Vec3d::new(p.x, p.y, p.z), radius) - m_surface)
                            .abs()
                            > 2.0
                    }) {
                        continue;
                    }
                    let local_core = Vec3d::new(root.x, root.y, root.z);
                    let biome = generator.biome_at(local_core);
                    let niche = ((super::planet::value_noise(
                        generator.seed(),
                        0x5350_4543,
                        local_core,
                        1.0 / 120.0,
                    ) + 1.0)
                        * 1.49) as u8;
                    let sp = species::flora(generator.seed(), biome, niche.min(2));
                    let atmosphere = Planet::air_at(generator.seed(), root);
                    if !sp.habitat.supports(
                        atmosphere.surface_temperature_k,
                        atmosphere.surface_pressure_pa,
                    ) {
                        continue;
                    }
                    use super::ecology::SubBiome as S;
                    let biolum = matches!(biome.surface_id(), 166 | 229 | 241)
                        || c_site.kind == S::BioluminescentPrairie;
                    let blossom = !biolum
                        && matches!(c_site.kind, S::Woodland | S::Meadow | S::CoastalGrove)
                        && super::landscape::sample(generator.seed(), local_core).blossom;
                    let crown_m = if blossom {
                        (9.5 * scale * 0.46).clamp(3.6, 6.8)
                    } else if matches!(c_site.kind, S::DryMeadow | S::SilicifiedGrove) {
                        (7.0 * scale * 0.68).clamp(4.2, 7.8)
                    } else {
                        (sp.crown_m * scale.powf(0.65)).clamp(3.2, 7.6)
                    };
                    out.push(CanopyFootprint {
                        root,
                        radius_m: crown_m,
                        blossom,
                        hash: m_hash,
                        scale,
                        community: c_site,
                    });
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No v14 tree is cut at a chunk border: asking farther sites adds nothing.
    #[test]
    fn new_lineages_grow_whole_across_chunk_borders() {
        use crate::{core::seed::mix64, voxel::cubesphere::Grid};
        let (mut wooded, mut spent, mut kinds) = (0, [0.0_f64; 2], std::collections::BTreeSet::new());
        for world in (0..6).flat_map(|s| crate::universe::star_system::StarSystem::generate_version(mix64(s ^ 0x7E44A), 14, true).planets.into_iter().take(2)) {
            let old = PlanetGenerator::new(world.seed & 0x0000_ffff_ffff_ffff | 0xA37D << 48);
            let (generator, grid) = (PlanetGenerator::new(world.seed), Grid::new(world.radius_m));
            let kelvin = Planet::atmosphere_from_seed(world.seed).surface_temperature_k;
            for k in 0..60_u64 {
                let part = |i| crate::core::seed::unit_float(mix64(k * 3 + i)) - 0.5;
                let d = DVec3::new(part(0), part(1), part(2)).normalize();
                let root = d * generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
                let c = crate::universe::ecology::community(&generator, world.radius_m, root);
                let kind = super::super::arbor::at(world.seed, kelvin, c.kind.is_damp(), root, 1);
                if c.trees < 0.1 || kind.is_none() { continue; }
                kinds.extend(kind);
                let top = grid.chunk(root);
                for up in 0..2 {
                    let pos = ChunkPos::new(top.x, top.y, top.z + up);
                    let mut near = ChunkData::empty();
                    let mut far = ChunkData::empty();
                    let clock = std::time::Instant::now();
                    stamp_from(&mut ChunkData::empty(), pos, &old, world.radius_m, 2);
                    spent[0] += clock.elapsed().as_secs_f64();
                    let clock = std::time::Instant::now();
                    stamp(&mut near, pos, &generator, world.radius_m);
                    spent[1] += clock.elapsed().as_secs_f64();
                    stamp_from(&mut far, pos, &generator, world.radius_m, 4);
                    let same = near.voxels().iter().zip(far.voxels()).all(|(a, b)| a == b);
                    assert!(same, "a tree is cut at {pos:?} of {:x}", world.seed);
                    wooded += i32::from(near.voxels().iter().any(|v| v.id == BARK));
                }
            }
        }
        println!("ARBOR wooded {wooded} kinds {kinds:?} v13 {:.2} s v14 {:.2} s", spent[0], spent[1]);
        assert!(wooded >= 10 && kinds.len() >= 6, "{wooded} chunks, {kinds:?}");
    }

    #[test]
    #[ignore]
    fn probe_genome_trees_near_forest_site() {
        use crate::voxel::{chunk::ChunkData, cubesphere::Grid};
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939216.832629182, -835254.9713854063, 813439.2828765515);
        let grid = Grid::new(planet.radius_m);
        let base = grid.chunk(site);
        let mut tally = std::collections::BTreeMap::new();
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -1..=1 {
                    let pos = grid.wrap(crate::voxel::chunk::ChunkPos::new(
                        base.x + dx,
                        base.y + dy,
                        base.z + dz,
                    ));
                    let chunk = ChunkData::generate(pos, &generator, planet.radius_m);
                    for v in chunk.voxels() {
                        if matches!(v.id, BARK | FOLIAGE | VINE) {
                            *tally.entry((v.id, v.state_data)).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        eprintln!("geology={}", super::super::formation::geology(planet.seed));
        // Top-most solid block of each column: what the player walks on.
        let mut ground = std::collections::BTreeMap::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                let pos = grid.wrap(crate::voxel::chunk::ChunkPos::new(
                    base.x + dx,
                    base.y + dy,
                    base.z,
                ));
                let chunk = ChunkData::generate(pos, &generator, planet.radius_m);
                for x in 0..32 {
                    for y in 0..32 {
                        if let Some(v) = (0..32)
                            .rev()
                            .map(|z| chunk.get(x, y, z))
                            .find(|v| v.is_solid())
                        {
                            *ground.entry(v.id).or_insert(0) += 1;
                        }
                    }
                }
            }
        }
        eprintln!("superficie: {ground:?}");
        let biome = generator.biome_at(Vec3d::new(site.x, site.y, site.z));
        let d = site.normalize();
        let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
        let community = super::super::ecology::community(&generator, planet.radius_m, d * surface);
        eprintln!(
            "bioma {} · comunidade {:?} · trees {:.2} · cover {:.2} · variante {:?}",
            biome.name(),
            community.kind,
            community.trees,
            community.cover,
            community.variant
        );
        for niche in 0..3 {
            let s = species::flora(planet.seed, biome, niche);
            let g = super::super::plant_genome::tree_in(biome, &s.taxon, s.id);
            eprintln!(
                "espécie {} ({}, forma {:?}): {}",
                s.name,
                s.taxon.genus,
                s.form,
                g.describe()
            );
        }
        for i in 0..8_u64 {
            let s = species::flora(crate::core::seed::mix64(i), biome, 0);
            let g = super::super::plant_genome::tree_in(biome, &s.taxon, s.id);
            eprintln!("espécie {}: {}", s.name, g.describe());
        }
        for ((id, state), n) in tally {
            eprintln!("bloco {id} cor {state}: {n}");
        }
    }
    /// v12: seen from above, a crown shows leaves and not the end of its trunk.
    #[test]
    fn crowns_cover_the_end_of_their_trunk() {
        use crate::voxel::{chunk::{ChunkData, ChunkPos}, cubesphere::Grid};
        let (mut bark, mut bare) = (0, 0);
        let planets = (0..40u64)
            .flat_map(|s| crate::universe::star_system::StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x4d45), super::super::formation::V12, false).planets)
            .filter(|p| p.landable() && p.radius_m > 300_000.0);
        for planet in planets {
            let (g, r) = (PlanetGenerator::new(planet.seed), planet.radius_m);
            let grid = Grid::new(r);
            for d in [DVec3::Y, DVec3::X, DVec3::new(0.3, -0.7, 0.5).normalize()] {
                let ground = g.surface_radius(Vec3d::new(d.x, d.y, d.z), r);
                if super::super::ecology::community(&g, r, d * ground).trees < 0.5 {
                    continue;
                }
                let base = grid.chunk(d * (ground + 12.0));
                for (dx, dy) in [(0, 0), (1, 0), (0, 1)] {
                    let chunk = ChunkData::generate(ChunkPos::new(base.x + dx, base.y + dy, base.z), &g, r);
                    for (x, y, z) in (2..30).flat_map(|x| (2..30).flat_map(move |y| (0..31).map(move |z| (x, y, z)))) {
                        if chunk.get(x, y, z).id != BARK {
                            continue;
                        }
                        bark += 1;
                        let crown = [(x + 2, y), (x - 2, y), (x, y + 2), (x, y - 2)].iter().all(|(x, y)| chunk.get(*x, *y, z).id == FOLIAGE);
                        bare += usize::from(crown && chunk.get(x, y, z + 1).id == 0);
                    }
                }
            }
            if bark > 3_000 {
                break;
            }
        }
        assert!(bark > 300 && bare * 200 < bark, "{bare} bare tops in {bark} logs");
    }
    /// Um tronco fino não pode cair entre os centros das células: se ele
    /// some e a copa continua, a árvore vira folhagem flutuante. A varredura
    /// usa centros em meia célula, o pior caso para um teste de centro.
    #[test]
    fn a_thin_trunk_survives_every_layer() {
        use super::super::plant_genome::{Crown, PlantGenome, Stature};
        let genome = PlantGenome {
            stature: Stature::Tall,
            height_m: 10.0,
            trunks: 1,
            lean: 0.15,
            trunk_radius_m: 0.35,
            crown: Crown::Sphere,
            crown_m: 3.0,
            crown_base: 0.60,
            density: 0.8,
            leaf: 0,
            bark: 1,
            needles: false,
            vines_m: 0.0,
            flowers: None,
        };
        let mut crowns = 0;
        for h in 0..10 {
            let hf = h as f64 + 0.5;
            let mut bark = false;
            for ai in -5..=5 {
                for bi in -5..=5 {
                    // Centros deslocados meio metro: nenhum coincide com o eixo.
                    let a = ai as f64 + 0.5;
                    let b = bi as f64 + 0.5;
                    match genome_cell(&genome, a, hf, b, 0x51ab, false, true) {
                        Some((BARK, _)) => bark = true,
                        Some((FOLIAGE, _)) => crowns += 1,
                        _ => {}
                    }
                }
            }
            assert!(bark, "camada {h} sem casca");
        }
        assert!(crowns > 0, "copa ausente");
    }

    /// Andares são verticilos: a copa pode ter fendas de luz, mas não pode
    /// abrir vãos de metros entre os discos. Era o que fazia a árvore em
    /// andares ler como plataformas flutuando em volta do tronco.
    #[test]
    fn tiered_crowns_are_connected_floors() {
        use super::super::plant_genome::{Crown, PlantGenome, Stature};
        let genome = PlantGenome {
            stature: Stature::Giant,
            height_m: 24.0,
            trunks: 1,
            lean: 0.0,
            trunk_radius_m: 0.5,
            crown: Crown::Tiers,
            crown_m: 5.0,
            crown_base: 0.40,
            density: 1.0,
            leaf: 0,
            bark: 1,
            needles: false,
            vines_m: 0.0,
            flowers: None,
        };
        // Uma coluna fora do tronco e dentro do raio de todos os andares.
        let (a, b) = (1.5, 0.5);
        let first = (24.0_f64 * 0.40).ceil() as i32;
        let mut gap = 0;
        let mut worst = 0;
        for h in first..24 {
            let leaf = matches!(
                genome_cell(&genome, a, h as f64 + 0.5, b, 0x71e2, false, true),
                Some((FOLIAGE, _))
            );
            if leaf {
                gap = 0;
            } else {
                gap += 1;
                worst = worst.max(gap);
            }
        }
        assert!(
            worst <= 1,
            "copa em andares com vão de {worst} blocos entre verticilos"
        );
    }

    #[test]
    fn flora_materials_have_distinct_embedded_layers() {
        let registry = crate::rendering::blocks_registry::DynamicBlockRegistry::load_default();
        let layers = crate::rendering::blocks_textures::build_layers(&registry);
        assert_eq!(registry.get(BARK).texture_index, 114);
        assert_eq!(registry.get(FOLIAGE).texture_index, 115);
        assert_eq!(registry.get(VINE).texture_index, 116);
        assert_ne!(layers[114], layers[115]);
        assert!(layers.len() >= 117);
    }
}
