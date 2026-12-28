//! Continuous environmental masks, sampled in 3D on the reference sphere.
//! Forest, undergrowth and ground cover deliberately use different scales.
use super::{
    biome::Biome,
    planet::{value_noise, Planet},
    species,
};
use crate::core::{math::Vec3d, seed::spatial_seed};
use glam::DVec3;

const DESERT_BIOME: u16 = 162;

/// Side of a spawn cell in metres. Cells are stable patches of the world:
/// animals live in fauna cells, hostiles may appear only in hostile cells, and
/// the remaining cells stay quiet. The size is independent of render chunks so
/// crossing a mesh boundary never changes a cell's role.
pub const SPAWN_CELL_M: f64 = 48.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpawnRole {
    Quiet,
    Fauna,
    Hostile,
}

pub fn spawn_cell(position: DVec3) -> (i64, i64, i64) {
    let cell = position / SPAWN_CELL_M;
    (
        cell.x.floor() as i64,
        cell.y.floor() as i64,
        cell.z.floor() as i64,
    )
}

/// Deterministic role of one world cell. One in eight cells can harbour
/// hostiles, five in eight carry wildlife and the rest are deliberately empty
/// breathing room. The same seed always gives the same layout.
pub fn spawn_role(seed: u64, cell: (i64, i64, i64)) -> SpawnRole {
    let hash = spatial_seed(seed, 0x5350_4147, cell.0, cell.1, cell.2);
    match hash % 8 {
        0 => SpawnRole::Hostile,
        1..=5 => SpawnRole::Fauna,
        _ => SpawnRole::Quiet,
    }
}

#[cfg(test)]
mod spawn_role_tests {
    use super::*;

    #[test]
    fn cells_have_stable_roles_and_all_three_roles_occur() {
        let mut seen = [false; 3];
        for seed in [7, 4242] {
            for x in -8..8 {
                for y in -8..8 {
                    let cell = (x, y, 130_000);
                    let role = spawn_role(seed, cell);
                    assert_eq!(role, spawn_role(seed, cell));
                    seen[match role {
                        SpawnRole::Quiet => 0,
                        SpawnRole::Fauna => 1,
                        SpawnRole::Hostile => 2,
                    }] = true;
                }
            }
        }
        assert!(seen.iter().all(|v| *v));
    }
}
/// Surface block of living, damp ground: the catalog's equatorial turf.
pub const TURF_BIOME: u16 = 161;

#[derive(Clone, Copy, Debug)]
pub struct HabitatMask {
    pub forest: f64,
    pub shrubs: f64,
    pub grass: f64,
    pub moisture: f64,
}
pub fn sample(seed: u64, p: Vec3d) -> HabitatMask {
    // Newest worlds pack the communities much tighter: a walk of a minute
    // crosses several sub-biomes instead of one endless stretch.
    let tight = super::formation::geology(seed);
    let noise = |salt, scale: f64| {
        let scale = if tight { scale * 0.8 } else { scale };
        (value_noise(seed, salt, p, 1.0 / scale) + 1.0) * 0.5
    };
    let air = Planet::air_at(seed, glam::DVec3::new(p.x, p.y, p.z));
    let biome = super::planet::PlanetGenerator::new(seed).biome_at(p);
    let life = (species::life_biome(biome) || super::formation::subbiomes(seed) && biosphere(seed))
        && species::habitat(biome).supports(air.surface_temperature_k, air.surface_pressure_pa);
    let mut moisture = noise(0x4d4f_4953, 180.0);
    // Sandy deserts stay open: sparse dry cover, never a closed forest.
    let desert = super::formation::subbiomes(seed) && biome.surface_id() == DESERT_BIOME;
    if desert {
        moisture *= 0.4;
    }
    if !life {
        return HabitatMask {
            forest: 0.0,
            shrubs: 0.0,
            grass: 0.0,
            moisture,
        };
    }
    let woods = noise(0x574f_4f44, 260.0) * 0.75 + noise(0x434c_4541, 55.0) * 0.25;
    let forest = if desert {
        0.0
    } else {
        ((woods - 0.32) * 2.8).clamp(0.0, 0.95) * (0.4 + moisture * 0.6)
    };
    // Shrubs prefer edges, grass is reduced (not eliminated) in dense woods.
    let edge = (1.0 - (forest - 0.35).abs() * 1.8).max(0.15);
    HabitatMask {
        forest,
        shrubs: noise(0x4255_5348, 28.0) * edge,
        grass: noise(0x4752_4153, 19.0) * (1.0 - forest * 0.75),
        moisture,
    }
}

/// Whether this ground grows a continuous sward rather than bare soil.
pub fn turf(seed: u64, p: Vec3d) -> bool {
    let air = Planet::air_at(seed, glam::DVec3::new(p.x, p.y, p.z));
    super::formation::subbiomes(seed)
        && biosphere(seed)
        && (250.0..=325.0).contains(&air.surface_temperature_k)
        && (20_000.0..=180_000.0).contains(&air.surface_pressure_pa)
        && sample(seed, p).moisture >= 0.32
}

/// Directed v7 (`scenic`) surface block: matches ground turf and riverbanks to
/// local temperature, moisture, and community so savannas are golden, boreal
/// margins stay cool pine-green, and lush riverbanks are sand/loam instead of
/// lunar regolith.
pub fn scenic_surface(
    seed: u64,
    radius: f64,
    at_ground: Vec3d,
    biome: Biome,
    region: Region,
    bank: bool,
    geology_surface: Option<u16>,
) -> u16 {
    let air = Planet::air_at(seed, glam::DVec3::new(at_ground.x, at_ground.y, at_ground.z));
    let len = at_ground.length().max(1.0);
    let lat = (at_ground.y / len).abs();
    let local_t =
        air.surface_temperature_k - (len - radius).max(0.0) * 0.0045 - Planet::polar_chill(seed, lat);
    let viable = biosphere(seed)
        && (250.0..=325.0).contains(&local_t)
        && (20_000.0..=180_000.0).contains(&air.surface_pressure_pa);
    let mask = sample(seed, at_ground);
    if bank {
        if !viable {
            return if local_t < 268.0 { 10 } else { 5 };
        }
        let n = (value_noise(seed, 0x4241_4e4b, at_ground, 1.0 / 15.0) + 1.0) * 0.5;
        return if mask.moisture < 0.36 {
            if n < 0.60 {
                162
            } else {
                26
            }
        } else if n < 0.52 {
            149
        } else if n < 0.82 {
            26
        } else {
            28
        };
    }
    if let Some(block) = geology_surface {
        return block;
    }
    if !viable || region.kind.is_treeless() {
        return biome.surface_id();
    }
    let belt = (value_noise(seed, 0x5357_4152, at_ground, 1.0 / 85.0) + 1.0) * 0.5;
    let blossom = super::landscape::sample(seed, at_ground).blossom;
    match region.kind {
        SubBiome::DryMeadow | SubBiome::SilicifiedGrove => {
            if belt < 0.68 {
                158
            } else {
                235
            }
        }
        SubBiome::BorealWoodland | SubBiome::Upland => {
            if belt < 0.65 {
                160
            } else {
                149
            }
        }
        _ if local_t < 278.5 => {
            if belt < 0.58 {
                160
            } else {
                149
            }
        }
        SubBiome::Meadow | SubBiome::CoastalGrove if blossom || mask.moisture < 0.52 => {
            if belt < 0.62 {
                149
            } else {
                TURF_BIOME
            }
        }
        SubBiome::Woodland if blossom => 149,
        _ => {
            // Preserve genuinely exotic emerald/moss biospheres while replacing
            // bare salt/ice/regolith parents on fertile temperate ground.
            if matches!(biome.surface_id(), 140 | 149 | 158 | 160 | 161 | 252) {
                biome.surface_id()
            } else if mask.moisture < 0.30 {
                158
            } else {
                TURF_BIOME
            }
        }
    }
}

/// High-frequency patchwork of the top surface block. The regional mutation
/// owns most of its patch (its category floor); the macro-biome turf shows at
/// the feathered edges, then bare soil scars and shallow rock outcrops. Only
/// the newest worlds mix, so old saves are untouched.
/// Returns `None` to keep the turf block the caller already chose.
pub fn surface_patch(seed: u64, p: Vec3d, biome: Biome, region: Region) -> Option<u16> {
    if !super::formation::geology(seed) {
        return None;
    }
    let parent = biome.surface_id();
    let profile = region.kind.profile();
    // ~9 m features: patches read as ground detail, not as a biome. Kept as a
    // single octave on purpose: adding a second one sprinkles isolated blocks
    // across the sward, and warping the sample only traded exposed sward for
    // exposed sediment without softening the outline.
    let n = (value_noise(seed, 0x5041_5443, p, 1.0 / 9.0) + 1.0) * 0.5;
    // The sub-biome floor takes over most of the patch and feathers out at
    // the border, so a clearing never becomes a checkerboard.
    // `surface_mix` is the variant's share of exposed mineral ground: a low
    // slot keeps an almost unbroken sward, a high one breaks the carpet into
    // gravel, dirt and rock patches.
    let mix = region.variant.surface_mix;
    if profile.floor != Floor::Turf {
        // A closed canopy shades out the mineral floor: litter and sward bury
        // it. Without this the densest forests showed as much bare ground as
        // a dune field, which read as a two-tone mosaic rather than a floor.
        let canopy = 1.0 - 0.55 * profile.trees.clamp(0.0, 1.0);
        let share = (0.20 + 0.44 * mix) * canopy * (0.62 + 0.38 * region.strength);
        if n < share {
            return Some(floor_surface(profile.floor, seed, p, parent));
        }
    }
    // Rock outcrops: rocky and upland mutations are mostly stone.
    // On living worlds, rocky and upland mutations are grassland dotted with
    // outcrops rather than bare stone hills.
    let living = living_slope_factor(seed) < 1.0;
    let rock_from = match region.kind {
        SubBiome::Rocky if living => 0.80,
        SubBiome::Upland if living => 0.86,
        SubBiome::Rocky => 0.42,
        SubBiome::Upland => 0.66,
        _ => 0.96 + (1.0 - region.strength) * 0.02,
    };
    if n > rock_from {
        return Some(floor_surface(Floor::Rock, seed, p, parent));
    }
    let scenic = super::formation::scenic(seed);
    // Bare soil scars: thick sward hides them; open ground shows more.
    let base_soil = if profile.trees > 0.40 {
        0.94
    } else if scenic
        && matches!(
            region.kind,
            SubBiome::Meadow | SubBiome::Woodland | SubBiome::DryMeadow
        )
    {
        0.92
    } else if profile.cover > 0.60 {
        0.88
    } else {
        0.80
    };
    // A high-mix variant pulls the threshold down, so the same sub-biome has
    // clean meadows in one cell and scarred ground in the next. A dense sward
    // hides the scars: without the cover term, a 0,80-mix meadow turned into a
    // bare-soil mosaic because the variant owned the ground more than the grass.
    let exposure = 0.35 + 0.65 * (1.0 - profile.cover.clamp(0.0, 1.0));
    let soil_from = (base_soil - (mix - 0.5) * 0.22 * exposure).clamp(0.55, 0.98);
    if n > soil_from {
        return Some(if scenic && region.kind == SubBiome::DryMeadow {
            162
        } else {
            26
        });
    }
    None
}

/// Slope multiplier for surface and ecology rules. On worlds with a
/// biosphere, turf, shrubs and trees hold on to slopes up to about 45°
/// before bare rock shows (v8 relief is terraced, so the raw 4–8 m slope of
/// an ordinary hill already reads ~0.7). Lifeless worlds keep their cliffs.
pub fn living_slope_factor(seed: u64) -> f64 {
    // v8+ only: older universes must keep generating identical terrain.
    if super::formation::v8(seed) && biosphere(seed) {
        0.65
    } else {
        1.0
    }
}

pub fn biosphere(seed: u64) -> bool {
    let id = super::planet_class::class_of(seed).id;
    if super::formation::v8(seed) {
        // v10: a living class in a frozen or scorched orbit (a twilight moon
        // at 180 K) is sterile; land lineages tolerate 225–335 K (235 K under dense air).
        if super::formation::v10(seed) && !super::formation::temperature(seed).is_some_and(|k| (240.0..=330.0).contains(&k)) {
            return false;
        }
        // v8 biosphere levels: every "plena" class hosts fauna and flora.
        return super::formation_v8::living(id);
    }
    matches!(id, 1..=4 | 22 | 29 | 33)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubBiome {
    Barren,
    Meadow,
    DryMeadow,
    Woodland,
    DenseForest,
    Riparian,
    Reedbed,
    Rocky,
    Upland,
    // Lush macro-biomes: coastal, understory and flooded mutations.
    CoastalGrove,
    FernGrove,
    Mangrove,
    BorealWoodland,
    // Cold macro-biomes: ice sheets, cracked ground and crystal fields.
    IcePlateau,
    Permafrost,
    SnowCrystals,
    // Volcanic macro-biomes: sulfur basins, slag plains and ash seas.
    SulfurCaldera,
    ScoriaFields,
    AshDunes,
    // Dry/energetic macro-biomes: prairie, fossil groves, salt and dunes.
    BioluminescentPrairie,
    SilicifiedGrove,
    SaltFlat,
    DuneSea,
}
impl SubBiome {
    pub fn label(self) -> &'static str {
        match self {
            Self::Barren => "Solo estéril",
            Self::Meadow => "Prado",
            Self::DryMeadow => "Campo seco",
            Self::Woodland => "Bosque aberto",
            Self::DenseForest => "Floresta úmida",
            Self::Riparian => "Mata de margem",
            Self::Reedbed => "Juncal de margem",
            Self::Rocky => "Afloramento/encosta",
            Self::Upland => "Campo frio de altitude",
            Self::CoastalGrove => "Mata costeira de areia grossa",
            Self::FernGrove => "Bosque de samambaias gigantes",
            Self::Mangrove => "Manguezal de raízes aéreas",
            Self::BorealWoodland => "Floresta boreal de silício",
            Self::IcePlateau => "Planalto de gelo azul",
            Self::Permafrost => "Vales de permafrost rachado",
            Self::SnowCrystals => "Campos de cristais de neve",
            Self::SulfurCaldera => "Caldeira de enxofre",
            Self::ScoriaFields => "Campos de escória negra",
            Self::AshDunes => "Dunas de cinza eletrostática",
            Self::BioluminescentPrairie => "Pradaria bioluminescente",
            Self::SilicifiedGrove => "Bosque de acácias silicificadas",
            Self::SaltFlat => "Planície de sal",
            Self::DuneSea => "Mar de dunas",
        }
    }

    /// Damp shade that grows fungus and hanging vines.
    pub const fn is_damp(self) -> bool {
        matches!(
            self,
            Self::DenseForest
                | Self::Riparian
                | Self::Woodland
                | Self::FernGrove
                | Self::Mangrove
                | Self::BorealWoodland
        )
    }

    pub const fn is_wetland(self) -> bool {
        matches!(self, Self::Reedbed | Self::Riparian | Self::Mangrove)
    }

    pub const fn is_fern(self) -> bool {
        matches!(
            self,
            Self::DenseForest | Self::Woodland | Self::FernGrove | Self::Mangrove
        )
    }

    /// Grounds that never carry trees: their cover is mineral or cryogenic.
    pub const fn is_treeless(self) -> bool {
        matches!(
            self,
            Self::Barren
                | Self::IcePlateau
                | Self::Permafrost
                | Self::SnowCrystals
                | Self::SulfurCaldera
                | Self::ScoriaFields
                | Self::AshDunes
                | Self::SaltFlat
                | Self::DuneSea
        )
    }

    /// Parameters applied over the shared material categories. Nothing here
    /// names a brand-new block: floors choose from a category palette and
    /// flora mutates the same genome that the macro-biome already uses.
    pub const fn profile(self) -> Profile {
        match self {
            Self::Barren => Profile::new(0.0, 0.0, 0.0, Floor::Rock),
            Self::Meadow => Profile::new(0.03, 0.72, 0.06, Floor::Turf),
            Self::DryMeadow => Profile::new(0.012, 0.25, 0.05, Floor::Turf),
            Self::Woodland => Profile::new(0.22, 0.44, 0.30, Floor::Turf),
            Self::DenseForest => Profile::new(0.55, 0.23, 0.45, Floor::Turf),
            Self::Riparian => Profile::new(0.40, 0.63, 0.25, Floor::Mud),
            Self::Reedbed => Profile::new(0.02, 0.72, 0.10, Floor::Mud),
            Self::Rocky => Profile::new(0.0, 0.045, 0.0, Floor::Rock),
            Self::Upland => Profile::new(0.08, 0.30, 0.15, Floor::Rock),
            Self::CoastalGrove => Profile::new(0.30, 0.38, 0.22, Floor::Sand)
                .shape(1.25, 0.92, 0.10)
                .tint(5, 4),
            Self::FernGrove => Profile::new(0.55, 0.30, 0.40, Floor::Organic)
                .shape(1.10, 1.05, 0.0)
                .tint(4, 3),
            Self::Mangrove => Profile::new(0.50, 0.55, 0.30, Floor::Mud)
                .shape(0.88, 1.28, 0.06)
                .tint(3, 1),
            Self::BorealWoodland => Profile::new(0.55, 0.35, 0.40, Floor::Turf)
                .shape(1.05, 0.92, 0.0)
                .tint(3, 7),
            Self::IcePlateau => Profile::new(0.0, 0.02, 0.0, Floor::Ice).relief(-0.10),
            Self::Permafrost => Profile::new(0.02, 0.12, 0.0, Floor::Mud).relief(0.18),
            Self::SnowCrystals => Profile::new(0.0, 0.06, 0.0, Floor::Ice).relief(0.28),
            Self::SulfurCaldera => Profile::new(0.0, 0.04, 0.0, Floor::Sulfur).relief(-0.45),
            Self::ScoriaFields => Profile::new(0.0, 0.02, 0.0, Floor::Rock).relief(0.10),
            Self::AshDunes => Profile::new(0.0, 0.0, 0.0, Floor::Ash).relief(0.65),
            Self::BioluminescentPrairie => Profile::new(0.02, 0.85, 0.04, Floor::Turf)
                .shape(0.85, 1.10, 0.0)
                .tint(7, 6)
                .relief(0.08),
            Self::SilicifiedGrove => Profile::new(0.30, 0.30, 0.30, Floor::Turf)
                .shape(1.0, 1.0, 0.0)
                .tint(15, 0)
                .relief(0.25),
            Self::SaltFlat => Profile::new(0.0, 0.03, 0.0, Floor::Salt).relief(-0.08),
            Self::DuneSea => Profile::new(0.0, 0.0, 0.0, Floor::Sand).relief(0.80),
        }
    }
}

/// Shared material categories for the top block. Each category owns several
/// catalog representatives picked by regional noise, so the same category
/// looks different from region to region without a new block id per biome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Floor {
    Turf,
    Sand,
    Rock,
    Organic,
    Mud,
    Ice,
    Ash,
    Salt,
    Sulfur,
}

#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub trees: f64,
    pub cover: f64,
    pub tree_gain: f64,
    pub height: f64,
    pub crown: f64,
    pub lean: f64,
    pub leaf: Option<u8>,
    pub bark: Option<u8>,
    pub relief_m: f64,
    floor: Floor,
}

impl Profile {
    const fn new(trees: f64, cover: f64, tree_gain: f64, floor: Floor) -> Self {
        Self {
            trees,
            cover,
            tree_gain,
            height: 1.0,
            crown: 1.0,
            lean: 0.0,
            leaf: None,
            bark: None,
            relief_m: 0.0,
            floor,
        }
    }
    const fn shape(mut self, height: f64, crown: f64, lean: f64) -> Self {
        self.height = height;
        self.crown = crown;
        self.lean = lean;
        self
    }
    const fn tint(mut self, leaf: u8, bark: u8) -> Self {
        self.leaf = Some(leaf);
        self.bark = Some(bark);
        self
    }
    const fn relief(mut self, metres: f64) -> Self {
        self.relief_m = metres;
        self
    }
}

/// A regional mutation inside one macro-biome. `strength` falls to zero at
/// the edge of the patch, so densities blend instead of switching abruptly.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub kind: SubBiome,
    pub strength: f64,
    /// Which of the 40 hierarchical variants of this sub-biome is here.
    pub variant: Variant,
    /// Distance to the nearest variant border, 0 at the seam and 1 at the
    /// core of the cell. Callers feather their mutation with it.
    pub edge: f64,
}

/// One of the 40 hierarchical variants a sub-biome can take inside its
/// macro-biome. It never changes the chemistry or the structural kind: it is
/// a parameter vector applied over the same categories, so a single `Turf`
/// floor and a single plant genome cover thousands of distinct regions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    /// 0..40, stable for the macro-biome + kind + cell.
    pub slot: u8,
    /// Cell radius in metres: clearings at 32 m, belts up to 1024 m.
    pub radius_m: f64,
    /// Regional step in the leaf palette, within one colour neighbourhood.
    pub hue_shift: i8,
    /// Multiplies the bark/leaf colour saturation in the genome.
    pub saturation: f64,
    /// Multiplies the micro-relief amplitude of the profile.
    pub roughness: f64,
    /// Multiplies ground cover and tree density.
    pub flora_density: f64,
    /// Multiplies the tree height of the profile.
    pub tree_height: f64,
    /// Self-lit flora: bioluminescent tufts, fungus and crystals.
    pub emissive: f64,
    /// 0 keeps the macro-biome turf, 1 exposes the mineral floor fully.
    pub surface_mix: f64,
}

impl Variant {
    /// Neutral variant: used by pre-hierarchy worlds and by callers that only
    /// need the structural kind.
    pub const NEUTRAL: Self = Self {
        slot: 0,
        radius_m: 256.0,
        hue_shift: 0,
        saturation: 1.0,
        roughness: 1.0,
        flora_density: 1.0,
        tree_height: 1.0,
        emissive: 0.0,
        surface_mix: 0.5,
    };
}

/// The 40 variant slots of one (macro-biome, sub-biome) pair. The vector is
/// derived from the slot index, so the table costs no memory and stays
/// identical on every machine and every streaming worker.
fn mutation(biome: Biome, kind: SubBiome, slot: u8, radius_m: f64) -> Variant {
    use crate::core::seed::{mix64, unit_float};
    let base = mix64(
        u64::from(biome.surface_id()) << 32
            ^ (kind as u64) << 16
            ^ u64::from(slot)
            ^ 0x5355_4256_4152_0000,
    );
    let roll = |salt: u64| unit_float(mix64(base ^ salt));
    let around = |salt: u64, spread: f64| 1.0 + (roll(salt) - 0.5) * 2.0 * spread;
    // Treeless grounds get no foliage mutation, but they do get relief and
    // surface-mix variety, which is what reads on sand, ash, ice and salt.
    let foliage = !kind.is_treeless();
    Variant {
        slot,
        radius_m,
        hue_shift: if foliage {
            // Um passo é vizinhança cromática; três passos atravessam a
            // paleta categórica e levam um verde-azulado ao ciano. O desvio
            // regional fica em um passo para não trocar de família de cor.
            ((roll(0x4855_4531) * 3.0) as i8) - 1
        } else {
            0
        },
        saturation: if foliage {
            around(0x5341_5432, 0.22)
        } else {
            1.0
        },
        roughness: 0.45 + roll(0x524f_5547) * 1.35,
        flora_density: if foliage {
            0.35 + roll(0x4445_4e53) * 1.40
        } else {
            0.35 + roll(0x4445_4e53) * 0.50
        },
        tree_height: if foliage {
            around(0x4845_4947, 0.30)
        } else {
            1.0
        },
        // One slot in six is bioluminescent, and only where life grows.
        emissive: if foliage && roll(0x454d_4953) > 0.83 {
            0.45 + roll(0x454d_4954) * 0.55
        } else {
            0.0
        },
        surface_mix: (0.18 + roll(0x4d49_5831) * 0.74).clamp(0.0, 1.0),
    }
}

/// Fixed lattice sizes of the variant cells, in metres. Each level is its own
/// lattice, so switching levels never drags the sample through a deforming
/// grid: that was the aliasing that made the old selector flicker.
const VARIANT_SCALES: [f64; 5] = [96.0, 288.0, 768.0, 1536.0, 3072.0];

/// Perturbed cellular (Voronoi) partition of the macro-biome into variant
/// cells. Returns the cell hash and the normalised distance to the border
/// between the nearest and the second nearest site.
fn voronoi(seed: u64, p: Vec3d, cell_m: f64) -> (u64, f64) {
    use crate::core::seed::{spatial_seed, unit_float};
    // Sites never leave this box inside their own cell, which both keeps the
    // 3x3x3 search exact and gives the pruning bound below.
    const LO: f64 = 0.12;
    const HI: f64 = 0.88;
    let scaled = [p.x / cell_m, p.y / cell_m, p.z / cell_m];
    let base = scaled.map(|v| v.floor() as i64);
    let frac = [0, 1, 2].map(|i| scaled[i] - base[i] as f64);
    let (mut best, mut second) = (f64::MAX, f64::MAX);
    let mut winner = 0;
    // Nearest cells first, so the bound tightens before the far ones are
    // reached and most of the 27 hashes are never computed at all.
    for &offset in &CELL_ORDER {
        let mut bound = 0.0;
        for axis in 0..3 {
            let d = f64::from(offset[axis]);
            let (lo, hi) = (d + LO - frac[axis], d + HI - frac[axis]);
            let gap = if lo > 0.0 {
                lo
            } else if hi < 0.0 {
                -hi
            } else {
                0.0
            };
            bound += gap * gap;
        }
        // No site in this cell can beat the runner-up: skip the hash.
        if bound >= second {
            continue;
        }
        let cell = [
            base[0] + i64::from(offset[0]),
            base[1] + i64::from(offset[1]),
            base[2] + i64::from(offset[2]),
        ];
        let hash = spatial_seed(seed, 0x5643_454c, cell[0], cell[1], cell[2]);
        let mut d2 = 0.0;
        for axis in 0..3 {
            let j = unit_float(hash.rotate_left(axis as u32 * 21)) * (HI - LO) + LO;
            let delta = scaled[axis] - (cell[axis] as f64 + j);
            d2 += delta * delta;
        }
        if d2 < best {
            second = best;
            best = d2;
            winner = hash;
        } else if d2 < second {
            second = d2;
        }
    }
    let (best, second) = (best.sqrt(), second.sqrt());
    let edge = if second.is_finite() {
        ((second - best) / (second + best).max(1e-6) * 3.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    (winner, edge)
}

/// The 27 lattice offsets, sorted so the containing cell and its face
/// neighbours come before the diagonals.
const CELL_ORDER: [[i32; 3]; 27] = {
    let mut out = [[0_i32; 3]; 27];
    let mut n = 0;
    let mut rank = 0;
    while rank <= 3 {
        let mut dz = -1;
        while dz <= 1 {
            let mut dy = -1;
            while dy <= 1 {
                let mut dx = -1;
                while dx <= 1 {
                    if dx * dx + dy * dy + dz * dz == rank {
                        out[n] = [dx, dy, dz];
                        n += 1;
                    }
                    dx += 1;
                }
                dy += 1;
            }
            dz += 1;
        }
        rank += 1;
    }
    out
};

/// Picks the variant of this point: a slow field chooses the cell size, then
/// the Voronoi partition at that fixed size chooses the slot.
fn variant_at(seed: u64, biome: Biome, kind: SubBiome, p: Vec3d) -> (Variant, f64) {
    let level = (value_noise(seed, 0x5343_414c, p, 1.0 / 3_100.0) + 1.0) * 0.5;
    let index = ((level * VARIANT_SCALES.len() as f64) as usize).min(VARIANT_SCALES.len() - 1);
    let cell_m = VARIANT_SCALES[index];
    let (hash, edge) = voronoi(seed, p, cell_m);
    let slot = (hash % 40) as u8;
    (mutation(biome, kind, slot, cell_m * 0.5), edge)
}

/// Parent-child table: a sub-biome can only be sampled from its macro-biome's
/// own palette. Chemistry (class) picks the palette family; climate narrows it.
const LUSH: &[(SubBiome, f64)] = &[
    (SubBiome::DenseForest, 2.6),
    (SubBiome::FernGrove, 1.8),
    (SubBiome::Woodland, 1.5),
    (SubBiome::Meadow, 1.1),
    (SubBiome::CoastalGrove, 1.2),
    (SubBiome::Riparian, 0.9),
    (SubBiome::Mangrove, 0.7),
    (SubBiome::Reedbed, 0.4),
    (SubBiome::Rocky, 0.5),
];
const COLD_FOREST: &[(SubBiome, f64)] = &[
    (SubBiome::BorealWoodland, 2.4),
    (SubBiome::Upland, 1.2),
    (SubBiome::SnowCrystals, 0.5),
    (SubBiome::Meadow, 0.5),
    (SubBiome::Rocky, 0.7),
];
const WETLAND: &[(SubBiome, f64)] = &[
    (SubBiome::Mangrove, 2.0),
    (SubBiome::Reedbed, 1.4),
    (SubBiome::FernGrove, 1.4),
    (SubBiome::Riparian, 1.0),
    (SubBiome::Woodland, 1.0),
    (SubBiome::Meadow, 0.6),
    (SubBiome::Rocky, 0.3),
];
const SAVANNA: &[(SubBiome, f64)] = &[
    (SubBiome::BioluminescentPrairie, 2.6),
    (SubBiome::SilicifiedGrove, 1.6),
    (SubBiome::DryMeadow, 1.2),
    (SubBiome::Woodland, 0.9),
    (SubBiome::Rocky, 0.5),
];
const ICE: &[(SubBiome, f64)] = &[
    (SubBiome::IcePlateau, 2.2),
    (SubBiome::Permafrost, 1.8),
    (SubBiome::SnowCrystals, 1.1),
    (SubBiome::Upland, 0.9),
    (SubBiome::Rocky, 0.6),
];
const VOLCANIC: &[(SubBiome, f64)] = &[
    (SubBiome::ScoriaFields, 2.2),
    (SubBiome::AshDunes, 1.8),
    (SubBiome::SulfurCaldera, 1.3),
    (SubBiome::Rocky, 0.9),
    (SubBiome::Barren, 0.5),
];
const ARID: &[(SubBiome, f64)] = &[
    (SubBiome::DuneSea, 2.4),
    (SubBiome::SaltFlat, 1.4),
    (SubBiome::DryMeadow, 1.2),
    (SubBiome::Rocky, 0.9),
];
const TIDAL: &[(SubBiome, f64)] = &[
    (SubBiome::AshDunes, 1.8),
    (SubBiome::SaltFlat, 1.4),
    (SubBiome::DryMeadow, 1.0),
    (SubBiome::Upland, 0.7),
    (SubBiome::Rocky, 0.8),
];
const METAL: &[(SubBiome, f64)] = &[
    (SubBiome::SilicifiedGrove, 1.4),
    (SubBiome::DryMeadow, 1.2),
    (SubBiome::SaltFlat, 1.0),
    (SubBiome::Rocky, 1.2),
    (SubBiome::Barren, 0.6),
];
const RADIATED: &[(SubBiome, f64)] = &[
    (SubBiome::DryMeadow, 1.5),
    (SubBiome::Rocky, 1.4),
    (SubBiome::Barren, 0.9),
    (SubBiome::AshDunes, 0.6),
];
const HYDRO: &[(SubBiome, f64)] = &[
    (SubBiome::Mangrove, 1.6),
    (SubBiome::Reedbed, 1.4),
    (SubBiome::DryMeadow, 0.8),
    (SubBiome::Rocky, 0.9),
    (SubBiome::Barren, 0.5),
];

/// Palette and regional grain of the macro-biome. Climate selects variants
/// inside the same chemical family; it never crosses to another family.
fn parent_palette(biome: Biome) -> (&'static [(SubBiome, f64)], f64) {
    use super::biome::BiomeClass as C;
    let t = biome.def().temperature;
    let h = biome.def().humidity;
    match biome.class() {
        C::ExoticBiosphere if t < 0.38 => (COLD_FOREST, 260.0),
        C::ExoticBiosphere => (LUSH, 150.0),
        C::DenseAtmosphereWorld if h > 0.55 => (WETLAND, 190.0),
        C::DenseAtmosphereWorld => (SAVANNA, 330.0),
        C::OceanIceWorld | C::CryoVolatileWorld => (ICE, 430.0),
        C::VolcanicWorld => (VOLCANIC, 210.0),
        C::HyperAridWorld => (ARID, 390.0),
        C::TidalLockedWorld => (TIDAL, 310.0),
        C::MetallicWorld => (METAL, 290.0),
        C::RadiationWorld => (RADIATED, 320.0),
        C::HydrocarbonWorld => (HYDRO, 250.0),
    }
}

/// The palette on planet `seed`: the belt of a locked world is woodland even
/// where the family of its biome is barren elsewhere.
fn palette(seed: u64, biome: Biome) -> (&'static [(SubBiome, f64)], f64) {
    if super::twilight::fertile(seed, biome) {
        return if biome.def().temperature < 0.45 { (COLD_FOREST, 260.0) } else { (LUSH, 150.0) };
    }
    parent_palette(biome)
}

fn palette_has(seed: u64, biome: Biome, kind: SubBiome) -> bool {
    palette(seed, biome).0.iter().any(|entry| entry.0 == kind)
}

/// Regional selector. Two octaves give organic patches; a very low-frequency
/// size field makes some regions small clearings (tens of metres) and others
/// long belts (hundreds of metres). Clearings are carved inside the patch.
pub fn region(seed: u64, biome: Biome, p: Vec3d) -> Region {
    let (pool, _) = palette(seed, biome);
    let (field, _grain, clearing) = selector(seed, biome, p);
    // Small clearings: a ~42 m field opens the canopy inside any lush pool.
    if clearing > 0.86 {
        let open = if palette_has(seed, biome, SubBiome::Meadow) {
            Some(SubBiome::Meadow)
        } else if palette_has(seed, biome, SubBiome::DryMeadow) {
            Some(SubBiome::DryMeadow)
        } else {
            None
        };
        if let Some(kind) = open {
            let strength = ((clearing - 0.86) / 0.07).clamp(0.0, 1.0);
            let (variant, edge) = variant_at(seed, biome, kind, p);
            return Region {
                kind,
                strength,
                variant,
                edge,
            };
        }
    }
    let (kind, strength) = weighted_pick(pool, field);
    let (variant, edge) = variant_at(seed, biome, kind, p);
    Region {
        kind,
        strength,
        variant,
        edge,
    }
}

/// Raw selector fields: `field` chooses the category, `grain` is the current
/// patch scale in metres and `clearing` opens small gaps inside lush pools.
///
/// The two octaves have fixed metric scales and are mixed by a slow size
/// field. Never scale the noise by a position-dependent grain: `p / grain`
/// would move through the lattice as the grain drifts, turning a 10 m walk
/// into hundreds of cells of sampling noise.
fn selector(seed: u64, biome: Biome, p: Vec3d) -> (f64, f64, f64) {
    let (_, base_grain) = palette(seed, biome);
    let base_grain = base_grain * 3.0;
    let size = (value_noise(seed, 0x5355_425a, p, 1.0 / 2_200.0) + 1.0) * 0.5;
    // Domain warp at a fixed metric scale: patch borders meander without
    // flickering, and the warp itself cannot alias with the grain.
    let warp = |domain: u64, axis: Vec3d| {
        let s = value_noise(seed, domain, p, 0.8 / base_grain) * base_grain * 0.22;
        Vec3d::new(axis.x * s, axis.y * s, axis.z * s)
    };
    let q = p
        + warp(0x5752_5031, Vec3d::new(0.83, -0.41, 0.37))
        + warp(0x5752_5032, Vec3d::new(-0.29, 0.76, 0.58));
    // Small communities are ~60% of the base grain, long belts ~180%.
    let fine = value_noise(seed, 0x5355_4252, q, 0.60 / base_grain);
    let broad = value_noise(seed, 0x5355_4253, q, 1.80 / base_grain);
    let w = size;
    let norm = (w * w + (1.0 - w) * (1.0 - w)).sqrt();
    let field = ((fine * w + broad * (1.0 - w)) / norm).mul_add(0.5, 0.5);
    // A touch of contrast so rare extremes (snow crystals, bare rock) still
    // claim whole patches instead of only the tails of a Gaussian field.
    let field = (0.5 + (field - 0.5) * 1.7).clamp(0.0, 0.999);
    let clearing = (value_noise(seed, 0x434c_4541, p, 1.0 / 126.0) + 1.0) * 0.5;
    let grain = base_grain * (0.60 + 1.20 * size);
    (field, grain, clearing)
}

fn weighted_pick(pool: &[(SubBiome, f64)], field: f64) -> (SubBiome, f64) {
    let total: f64 = pool.iter().map(|entry| entry.1).sum();
    let target = field * total;
    let feather = (total * 0.10).max(1e-3);
    let mut acc = 0.0;
    for &(kind, weight) in pool {
        let next = acc + weight;
        if target < next {
            let margin = (target - acc).min(next - target);
            return (kind, (margin / feather).clamp(0.0, 1.0));
        }
        acc = next;
    }
    (pool[pool.len() - 1].0, 0.0)
}

/// Sub-block relief of a regional mutation, in metres. It is added to the
/// ground before the voxel quantizer runs, so dunes, ice flats and cracked
/// permafrost read in the silhouette, not just in the texture.
///
/// The field is built as fBm (broad / mid / detail octaves) instead of a single
/// broad+detail mix: the averaged field carries no single-octave sparkle, so the
/// 1 m voxel lattice never resolves a relief facet into a stair-step terrace.
pub fn micro_relief(seed: u64, p: Vec3d, region: Region) -> f64 {
    // The variant roughness scales the profile amplitude, and the cell edge
    // feathers it, so two neighbouring variants meet on a ramp and never on
    // a cliff.
    let profile = region.kind.profile();
    let feather = 0.55 + 0.45 * region.edge;
    let mut amplitude = profile.relief_m * region.variant.roughness * feather;
    // Nenhum chão vivo é um plano analítico. Sem micro-ondulação a grade de
    // 1 m resolve a encosta inteira em terraços de contorno contínuos, que
    // correm dezenas de blocos e leem como um bug de geração. Hummocks de
    // solo, montes de raiz e tocas dão o mínimo que quebra essas curvas de
    // nível. Chãos achatados de propósito (relevo negativo: platô de gelo,
    // salina, caldeira) continuam lisos.
    if profile.relief_m >= 0.0 {
        amplitude = amplitude.max(1.3 * (0.6 + 0.4 * region.variant.roughness) * feather);
    }
    if amplitude == 0.0 {
        return 0.0;
    }
    // Longer horizontal coherence leaves broad continuous metre-block
    // landings rather than a carpet of tiny changes of elevation.
    let broad = value_noise(seed, 0x5245_4c42, p, 1.0 / 160.0);
    let mid = value_noise(seed, 0x5245_4c43, p, 1.0 / 64.0);
    let detail = value_noise(seed, 0x5245_4c44, p, 1.0 / 28.0);
    let field = broad * 0.55 + mid * 0.30 + detail * 0.15;
    let mut relief = field * amplitude * region.strength;
    if super::formation::scenic(seed) {
        let extra = match region.kind {
            SubBiome::Rocky | SubBiome::Upland => 16.0,
            SubBiome::Woodland | SubBiome::DenseForest | SubBiome::BorealWoodland => 3.0,
            SubBiome::Meadow | SubBiome::DryMeadow => 1.5,
            _ => 0.0,
        };
        // Rounded shoulders and exposed crags, feathered at biome edges.
        let ridge = (1.0 - mid.abs()).powi(4);
        relief += (ridge - 0.5) * extra * region.strength * feather;
    }
    relief
}

/// Representative of a category at this point. Several catalog entries share
/// each category, picked by a ~90 m field so the material changes in belts
/// inside the same sub-biome. `Rock` follows the geological province instead.
fn floor_surface(floor: Floor, seed: u64, p: Vec3d, parent: u16) -> u16 {
    let pick = |ids: &[u16], salt: u64| {
        let n = (value_noise(seed, salt, p, 1.0 / 90.0) + 1.0) * 0.5;
        ids[(n * ids.len() as f64) as usize % ids.len()]
    };
    match floor {
        Floor::Turf => {
            // Keep the macro-biome's own turf: the chemistry stays its own.
            parent
        }
        Floor::Sand => pick(&[162, 12, 171, 5], 0x464c_5341),
        Floor::Rock => super::geology::province(seed, p).surface().unwrap_or(1),
        Floor::Organic => pick(&[28, 133, 149, 158], 0x464c_4f52),
        Floor::Mud => pick(&[18, 152], 0x464c_4d55),
        Floor::Ice => pick(&[10, 143, 151, 156], 0x464c_4943),
        Floor::Ash => pick(&[24, 25, 146, 157, 147], 0x464c_4153),
        Floor::Salt => pick(&[148, 172], 0x464c_534c),
        Floor::Sulfur => pick(&[147, 148], 0x464c_5355),
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Community {
    pub kind: SubBiome,
    pub trees: f64,
    pub cover: f64,
    pub moisture: f64,
    /// Hierarchical variant of this community, 1 of 40 per macro-biome.
    pub variant: Variant,
}

fn classify(viable: bool, temperature: f64, slope: f64, wet: bool, mask: HabitatMask) -> Community {
    let kind = if !viable {
        SubBiome::Barren
    } else if slope > 0.70 {
        SubBiome::Rocky
    } else if temperature < 275.0 {
        SubBiome::Upland
    } else if wet && mask.forest < 0.4 {
        SubBiome::Reedbed
    } else if wet {
        SubBiome::Riparian
    } else if mask.moisture < 0.32 {
        SubBiome::DryMeadow
    } else if mask.forest > 0.62 {
        SubBiome::DenseForest
    } else if mask.forest > 0.27 {
        SubBiome::Woodland
    } else {
        SubBiome::Meadow
    };
    let (trees, cover) = match kind {
        SubBiome::Barren => (0.0, 0.0),
        SubBiome::Rocky => (0.0, 0.045),
        SubBiome::Meadow => (0.025, 0.72),
        SubBiome::DryMeadow => (0.012, 0.25),
        SubBiome::Woodland => (0.25 + mask.forest * 0.35, 0.44),
        SubBiome::DenseForest => (0.68 + mask.forest * 0.20, 0.23),
        SubBiome::Riparian => (0.45, 0.63),
        SubBiome::Reedbed => (0.02, 0.72),
        SubBiome::Upland => (0.10, 0.30),
        // Hierarchy-only variants never reach the legacy classifier, but keep
        // the table total so a future caller cannot forget them.
        _ => {
            let profile = kind.profile();
            (profile.trees, profile.cover)
        }
    };
    Community {
        kind,
        trees,
        cover,
        moisture: mask.moisture,
        variant: Variant::NEUTRAL,
    }
}

/// Regional mutation applied over the macro-biome. Local water and slope only
/// sharpen variants that already belong to this parent palette; they can never
/// introduce a sub-biome from another family.
fn classify_region(
    seed: u64,
    biome: Biome,
    region: Region,
    viable: bool,
    slope: f64,
    wet: bool,
    mask: HabitatMask,
) -> Community {
    if !viable {
        return Community {
            kind: SubBiome::Barren,
            trees: 0.0,
            cover: 0.0,
            moisture: mask.moisture,
            variant: Variant::NEUTRAL,
        };
    }
    let scenic = super::formation::scenic(seed);
    let mut kind = region.kind;
    if wet
        && palette_has(seed, biome, SubBiome::Mangrove)
        && (!scenic || mask.moisture > 0.72)
        && matches!(
            kind,
            SubBiome::DenseForest | SubBiome::FernGrove | SubBiome::Woodland | SubBiome::Meadow
        )
    {
        kind = SubBiome::Mangrove;
    } else if wet
        && palette_has(seed, biome, SubBiome::Riparian)
        && !kind.is_treeless()
        && (!scenic || mask.moisture > 0.34)
    {
        kind = SubBiome::Riparian;
    } else if wet && palette_has(seed, biome, SubBiome::Reedbed) && mask.forest < 0.40 {
        kind = SubBiome::Reedbed;
    }
    let profile = kind.profile();
    let strength = if kind == region.kind {
        region.strength
    } else {
        1.0
    };
    // Steep ground thins the sward and the trees without renaming the
    // sub-biome: identity stays regional, slope only modulates density.
    let steep = ((slope - 0.40) / 0.50).clamp(0.0, 1.0);
    // Variant density: the same sub-biome goes from an open grove to a closed
    // canopy between neighbouring cells, feathered by the cell edge.
    let density = 1.0 + (region.variant.flora_density - 1.0) * (0.40 + 0.60 * region.edge);
    let trees = ((profile.trees + mask.forest * profile.tree_gain)
        * (0.55 + 0.45 * strength)
        * (1.0 - steep * 0.55)
        * density)
        .min(0.98);
    let cover = (profile.cover
        * (0.75 + mask.moisture * 0.35)
        * (0.60 + 0.40 * strength)
        * (1.0 - steep * 0.40)
        * density)
        .min(1.0);
    Community {
        kind,
        trees,
        cover,
        moisture: mask.moisture,
        variant: region.variant,
    }
}

/// The same local community drives tree placement, props, and grass. Wetland
/// vegetation stays on dry banks, not on the bottom of lakes or alien oceans.
pub fn community(
    generator: &super::planet::PlanetGenerator,
    radius: f64,
    p: glam::DVec3,
) -> Community {
    use glam::DVec3;
    let core = |p: DVec3| Vec3d::new(p.x, p.y, p.z);
    let up = p.normalize();
    let column = generator.column(core(up), radius);
    let air = Planet::air_at(generator.seed(), up);
    let t = air.surface_temperature_k
        - (column.ground() - radius).max(0.0) * 0.0045
        - Planet::polar_chill(generator.seed(), up.y);
    let viable = biosphere(generator.seed())
        && (250.0..=325.0).contains(&t)
        && (20_000.0..=180_000.0).contains(&air.surface_pressure_pa)
        && !column.on_ice()
        && !column
            .water_level()
            .is_some_and(|level| level > column.ground());
    let mask = sample(generator.seed(), core(up * column.ground()));
    if !viable {
        return classify(false, t, 0.0, false, mask);
    }
    let east = up
        .cross(if up.z.abs() > 0.95 {
            DVec3::X
        } else {
            DVec3::Z
        })
        .normalize();
    let north = up.cross(east);
    let home = up * column.ground();
    let slope = [east, -east, north, -north]
        .into_iter()
        .map(|side| {
            (generator.surface_radius(core(home + side * 4.0), radius) - column.ground()).abs()
                / 4.0
        })
        .fold(0.0, f64::max)
        * living_slope_factor(generator.seed());
    let scenic = super::formation::scenic(generator.seed());
    let wet_margin = if scenic { 1.35 } else { 2.8 };
    let wet = (!scenic || slope < 0.48)
        && (column.bank()
            || column.water_level().is_some_and(|level| {
                (column.ground() - level).abs() < wet_margin && mask.moisture > 0.4
            }));
    if super::formation::geology(generator.seed()) {
        let living = living_slope_factor(generator.seed()) < 1.0;
        let mut c = classify_region(
            generator.seed(),
            column.biome(),
            column.region(),
            true,
            slope,
            wet,
            mask,
        );
        if scenic {
            let layout = super::landscape::sample(generator.seed(), core(home));
            if c.kind == SubBiome::DryMeadow {
                let steep = ((slope - 0.35) / 0.45).clamp(0.0, 1.0);
                c.trees = (0.14 + layout.grove * 0.18)
                    * (1.0 - layout.clearing * 0.85)
                    * (1.0 - steep * 0.70);
                c.cover = (0.58 + layout.grove * 0.18 + layout.clearing * 0.10).min(0.86);
            } else if c.kind == SubBiome::Riparian {
                let steep = ((slope - 0.40) / 0.45).clamp(0.0, 1.0);
                c.trees = (0.34 + layout.grove * 0.42)
                    * (1.0 - layout.clearing * 0.65)
                    * (1.0 - steep * 0.65);
                c.cover = (c.cover * 0.92 + layout.clearing * 0.20).min(0.95);
            } else {
                c.trees *= (0.30 + layout.grove * 0.95) * (1.0 - layout.clearing * 0.92);
                c.cover = (c.cover * 0.90 + layout.clearing * 0.28).min(0.95);
            }
        }
        if living && matches!(c.kind, SubBiome::Rocky | SubBiome::Upland) {
            // Grass and shrubs between the stones.
            c.cover = c.cover.max(0.40);
            c.trees = c.trees.max(0.04);
        }
        return c;
    }
    classify(true, t, slope, wet, mask)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often the ground changes along a 5 km walk: main biomes, sub-biome
    /// communities and the surface block the player actually sees.
    #[test]
    #[ignore]
    fn probe_subbiome_turnover_on_a_long_walk() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = super::super::planet::PlanetGenerator::new(planet.seed);
        let up =
            glam::DVec3::new(1312704.194988012, 4950921.386306105, 3224529.722557389).normalize();
        let east = up.cross(glam::DVec3::Z).normalize();
        let (mut biomes, mut communities, mut skins) = (
            std::collections::BTreeSet::new(),
            std::collections::BTreeMap::new(),
            std::collections::BTreeMap::new(),
        );
        let (mut biome_changes, mut community_changes) = (0, 0);
        let (mut last_biome, mut last_kind) = (None, None);
        let mut transitions = std::collections::BTreeMap::new();
        // 5 km in 10 m steps, along the surface.
        for step in 0..500 {
            let d = (up + east * (f64::from(step) * 10.0 / planet.radius_m)).normalize();
            let ground = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
            let p = Vec3d::new(d.x * ground, d.y * ground, d.z * ground);
            let biome = generator.biome_at(p).surface_id();
            let c = community(&generator, planet.radius_m, d * ground);
            let column = generator.column(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
            biomes.insert(biome);
            *communities.entry(format!("{:?}", c.kind)).or_insert(0) += 1;
            *skins.entry(column.surface_block()).or_insert(0) += 1;
            if last_biome.is_some_and(|b| b != biome) {
                biome_changes += 1;
            }
            if let Some(k) = last_kind {
                if k != c.kind {
                    community_changes += 1;
                    *transitions
                        .entry(format!("{:?}>{:?}", k, c.kind))
                        .or_insert(0) += 1;
                }
            }
            (last_biome, last_kind) = (Some(biome), Some(c.kind));
        }
        eprintln!(
            "paleta={:?} geologia={}",
            super::super::planet_class::palette_of(planet.seed)
                .iter()
                .map(|b| b.surface_id())
                .collect::<Vec<_>>(),
            super::super::formation::geology(planet.seed)
        );
        // Planet-wide share of each main biome, on the reference sphere.
        let mut global = std::collections::BTreeMap::new();
        for i in 0..4000_u64 {
            let t = i as f64;
            let d = glam::DVec3::new((t * 0.71).cos(), (t * 0.37).sin(), (t * 1.13).sin() - 0.2)
                .normalize();
            let p = Vec3d::new(
                d.x * planet.radius_m,
                d.y * planet.radius_m,
                d.z * planet.radius_m,
            );
            *global
                .entry(generator.biome_at(p).surface_id())
                .or_insert(0) += 1;
        }
        eprintln!("planeta={global:?}");
        // Long transect: how far the player walks before the main biome changes.
        let mut far_changes = 0;
        let mut previous = None;
        for step in 0..600 {
            let d = (up + east * (f64::from(step) * 100.0 / planet.radius_m)).normalize();
            let p = Vec3d::new(
                d.x * planet.radius_m,
                d.y * planet.radius_m,
                d.z * planet.radius_m,
            );
            let id = generator.biome_at(p).surface_id();
            if previous.is_some_and(|b| b != id) {
                far_changes += 1;
            }
            previous = Some(id);
        }
        eprintln!(
            "60 km: trocas_bioma={far_changes} (1 a cada {:.1} km)",
            60.0 / far_changes.max(1) as f64
        );
        eprintln!("5 km: biomas={biomes:?} trocas_bioma={biome_changes} trocas_comunidade={community_changes}");
        eprintln!("comunidades={communities:?}");
        // Hierarchical variants seen along the same 5 km walk.
        let mut variants = std::collections::BTreeSet::new();
        let mut variant_changes = 0;
        let mut last_slot = None;
        for step in 0..500 {
            let d = (up + east * (f64::from(step) * 10.0 / planet.radius_m)).normalize();
            let ground = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
            let p = Vec3d::new(d.x * ground, d.y * ground, d.z * ground);
            let r = generator
                .column(Vec3d::new(d.x, d.y, d.z), planet.radius_m)
                .region();
            variants.insert((format!("{:?}", r.kind), r.variant.slot));
            if last_slot.is_some_and(|s| s != r.variant.slot) {
                variant_changes += 1;
            }
            last_slot = Some(r.variant.slot);
            let _ = p;
        }
        eprintln!(
            "5 km: variantes_distintas={} trocas_variante={variant_changes} (1 a cada {:.0} m)",
            variants.len(),
            5000.0 / f64::from(variant_changes.max(1))
        );
        eprintln!("transicoes={transitions:?}");
        eprintln!("blocos_de_chao={skins:?}");
    }

    #[test]
    fn communities_follow_water_slope_climate_and_cover() {
        let mut mask = HabitatMask {
            forest: 0.8,
            shrubs: 0.4,
            grass: 0.5,
            moisture: 0.7,
        };
        assert_eq!(
            classify(true, 288.0, 0.1, false, mask).kind,
            SubBiome::DenseForest
        );
        assert_eq!(
            classify(true, 288.0, 0.1, true, mask).kind,
            SubBiome::Riparian
        );
        assert_eq!(
            classify(true, 288.0, 0.9, false, mask).kind,
            SubBiome::Rocky
        );
        assert_eq!(
            classify(true, 267.0, 0.1, false, mask).kind,
            SubBiome::Upland
        );
        assert_eq!(classify(false, 288.0, 0.1, true, mask).cover, 0.0);
        mask.forest = 0.1;
        assert_eq!(
            classify(true, 288.0, 0.1, true, mask).kind,
            SubBiome::Reedbed
        );
        assert_eq!(
            classify(true, 288.0, 0.1, false, mask).kind,
            SubBiome::Meadow
        );
        mask.moisture = 0.2;
        assert_eq!(
            classify(true, 288.0, 0.1, false, mask).kind,
            SubBiome::DryMeadow
        );
    }
    fn sample_sphere(count: usize) -> impl Iterator<Item = Vec3d> {
        let radius = 6.052e6;
        (0..count).map(move |i| {
            let t = i as f64;
            let y = -1.0 + 2.0 * t / (count - 1) as f64;
            let ring = (1.0 - y * y).max(0.0).sqrt();
            let a = t * 2.399_963;
            Vec3d::new(ring * a.cos() * radius, y * radius, ring * a.sin() * radius)
        })
    }

    #[test]
    fn every_sub_biome_belongs_to_its_macro_biome_palette() {
        // Warm and cold forests, wetland, volcanic, cryogenic, arid, metallic
        // and tidal parents: every sampled child must come from that parent's
        // own palette, never from another chemical family.
        let parents = [161, 160, 18, 146, 10, 12, 151, 150, 157, 147];
        for id in parents {
            let biome = Biome::from_surface_id(id).expect("catalog biome");
            let (pool, _) = parent_palette(biome);
            for p in sample_sphere(96) {
                let child = region(4242, biome, p);
                assert!(
                    pool.iter().any(|entry| entry.0 == child.kind),
                    "bioma {} recebeu {:?} fora da paleta {:?}",
                    biome.name(),
                    child.kind,
                    pool.iter().map(|e| e.0).collect::<Vec<_>>()
                );
                assert!((0.0..=1.0).contains(&child.strength));
            }
        }
        // Chemistry is inherited, not invented: no mangroves in a cold silicon
        // forest, no ice sheets in a jungle, no meadow inside a lava field.
        let cold = Biome::from_surface_id(160).expect("cold forest");
        assert!(palette_has(0, cold, SubBiome::BorealWoodland));
        assert!(!palette_has(0, cold, SubBiome::Mangrove));
        assert!(!palette_has(0, cold, SubBiome::Riparian));
        let jungle = Biome::from_surface_id(161).expect("equatorial jungle");
        assert!(palette_has(0, jungle, SubBiome::Mangrove));
        assert!(!palette_has(0, jungle, SubBiome::IcePlateau));
        let volcanic = Biome::from_surface_id(146).expect("volcanic world");
        assert!(palette_has(0, volcanic, SubBiome::SulfurCaldera));
        assert!(!palette_has(0, volcanic, SubBiome::Meadow));
    }

    #[test]
    fn regional_selector_is_deterministic_and_turns_over_slowly() {
        let seed = 4242;
        let biome = Biome::from_surface_id(160).expect("cold forest");
        let up =
            glam::DVec3::new(1312704.194988012, 4950921.386306105, 3224529.722557389).normalize();
        let east = up.cross(glam::DVec3::Z).normalize();
        let radius = 6.052e6;
        let at = |metres: f64| {
            let d = (up + east * (metres / radius)).normalize();
            Vec3d::new(d.x * radius, d.y * radius, d.z * radius)
        };
        // Same point, same answer: no frame RNG, no global registry.
        assert_eq!(
            region(seed, biome, at(0.0)).kind,
            region(seed, biome, at(0.0)).kind
        );
        assert_eq!(
            region(seed, biome, at(1234.5)).strength,
            region(seed, biome, at(1234.5)).strength
        );
        // A 5 km walk: the child kind must last tens of metres. The old
        // position-dependent grain aliased and changed almost every sample.
        let mut changes = 0;
        let mut last = region(seed, biome, at(0.0)).kind;
        for step in 1..=500 {
            let kind = region(seed, biome, at(f64::from(step) * 10.0)).kind;
            if kind != last {
                changes += 1;
            }
            last = kind;
        }
        assert!(
            changes < 150,
            "sub-bioma trocou {changes} vezes em 5 km; esperado regiões de dezenas de metros"
        );
    }

    /// A macro-biome subdivides into exactly 40 hierarchical variants, all
    /// of them reachable, all of them inside the documented parameter bounds.
    #[test]
    fn every_macro_biome_offers_forty_bounded_variants() {
        for id in [161, 160, 12, 146, 10] {
            let biome = Biome::from_surface_id(id).expect("catalog biome");
            let kind = parent_palette(biome).0[0].0;
            let mut seen = std::collections::BTreeSet::new();
            for slot in 0..40_u8 {
                let v = mutation(biome, kind, slot, 128.0);
                assert_eq!(v.slot, slot);
                assert!((0.45..=1.80).contains(&v.roughness));
                assert!((0.30..=1.80).contains(&v.flora_density));
                assert!((0.60..=1.45).contains(&v.tree_height));
                assert!((0.0..=1.0).contains(&v.surface_mix));
                assert!((0.0..=1.0).contains(&v.emissive));
                assert!((-1..=1).contains(&v.hue_shift));
                // Two slots must not collapse into the same parameter vector.
                assert!(
                    seen.insert(format!("{v:?}").split_once("slot").map(|p| p.1.to_owned())),
                    "bioma {id}: slots duplicados em {slot}"
                );
            }
            assert_eq!(seen.len(), 40);
        }
    }

    /// The Voronoi partition must be deterministic, cover all 40 slots over a
    /// long transect, and hold each cell for tens to hundreds of metres.
    #[test]
    fn variant_cells_are_deterministic_and_cover_the_whole_table() {
        let seed = 4242;
        let biome = Biome::from_surface_id(161).expect("jungle");
        let kind = SubBiome::DenseForest;
        let radius = 6.052e6;
        let up = glam::DVec3::new(0.3, 0.8, 0.5).normalize();
        let east = up.cross(glam::DVec3::Z).normalize();
        let at = |metres: f64| {
            let d = (up + east * (metres / radius)).normalize();
            Vec3d::new(d.x * radius, d.y * radius, d.z * radius)
        };
        assert_eq!(
            variant_at(seed, biome, kind, at(0.0)).0,
            variant_at(seed, biome, kind, at(0.0)).0
        );
        let mut slots = std::collections::BTreeSet::new();
        let mut changes = 0;
        let mut last = variant_at(seed, biome, kind, at(0.0)).0.slot;
        for step in 1..=4_000 {
            let v = variant_at(seed, biome, kind, at(f64::from(step) * 10.0)).0;
            slots.insert(v.slot);
            if v.slot != last {
                changes += 1;
            }
            last = v.slot;
        }
        assert!(
            slots.len() >= 30,
            "só {} dos 40 slots apareceram em 40 km",
            slots.len()
        );
        // 40 km of walking: cells must average well over 50 m across.
        assert!(
            changes < 800,
            "variante trocou {changes} vezes em 40 km; células curtas demais"
        );
    }

    /// Every flora-bearing macro-biome must offer at least one slot whose
    /// variant is bioluminescent, so night scenes keep self-lit flora without
    /// hardcoding a planet. Treeless grounds stay dark on purpose.
    #[test]
    fn flora_macro_biomes_keep_a_bioluminescent_slot() {
        for id in [161, 160, 18, 146, 10] {
            let biome = Biome::from_surface_id(id).expect("catalog biome");
            let (pool, _) = parent_palette(biome);
            for (kind, _) in pool {
                if kind.is_treeless() {
                    continue;
                }
                assert!(
                    (0..40_u8).any(|slot| mutation(biome, *kind, slot, 128.0).emissive > 0.0),
                    "bioma {id} / {kind:?}: nenhuma variante bioluminescente"
                );
            }
        }
    }

    #[test]
    fn floors_stay_inside_their_shared_material_category() {
        let seed = 4242;
        let parent = 160;
        let sand = [162, 12, 171, 5];
        let organic = [28, 133, 149, 158];
        let mud = [18, 152];
        let ice = [10, 143, 151, 156];
        let ash = [24, 25, 146, 157, 147];
        let salt = [148, 172];
        let sulfur = [147, 148];
        for p in sample_sphere(128) {
            assert_eq!(floor_surface(Floor::Turf, seed, p, parent), parent);
            assert!(sand.contains(&floor_surface(Floor::Sand, seed, p, parent)));
            assert!(organic.contains(&floor_surface(Floor::Organic, seed, p, parent)));
            assert!(mud.contains(&floor_surface(Floor::Mud, seed, p, parent)));
            assert!(ice.contains(&floor_surface(Floor::Ice, seed, p, parent)));
            assert!(ash.contains(&floor_surface(Floor::Ash, seed, p, parent)));
            assert!(salt.contains(&floor_surface(Floor::Salt, seed, p, parent)));
            assert!(sulfur.contains(&floor_surface(Floor::Sulfur, seed, p, parent)));
            assert_eq!(
                floor_surface(Floor::Rock, seed, p, parent),
                super::super::geology::province(seed, p)
                    .surface()
                    .unwrap_or(1)
            );
        }
    }

    /// A closed canopy must keep its sward: even on the most exposed variant
    /// slot, a dense forest shows far less mineral floor than a treeless
    /// ground does. Without this the jungle floor read as a two-tone mosaic.
    #[test]
    fn a_closed_canopy_is_not_a_two_tone_mosaic() {
        // `surface_patch` only mixes on protocol-V5+ worlds, so the probe needs
        // a real generated planet seed, not the bare universe seed.
        let system = super::super::galaxy::Galaxy::new(4242)
            .system_at(super::super::galaxy::GalaxyCell::ORIGIN)
            .expect("origin system");
        let seed = system.planets[0].seed;
        assert!(super::super::formation::geology(seed));
        let jungle = Biome::from_surface_id(161).expect("equatorial jungle");
        // Worst case: the variant that exposes the most mineral ground.
        let exposed = Variant {
            surface_mix: 1.0,
            ..Variant::NEUTRAL
        };
        let share_of = |kind: SubBiome| {
            let region = Region {
                kind,
                strength: 1.0,
                variant: exposed,
                edge: 1.0,
            };
            let parent = jungle.surface_id();
            let patched = sample_sphere(400)
                .filter(|p| surface_patch(seed, *p, jungle, region).is_some_and(|id| id != parent))
                .count();
            patched as f64 / 400.0
        };
        let forest = share_of(SubBiome::DenseForest);
        let dunes = share_of(SubBiome::DuneSea);
        assert!(
            forest < 0.45,
            "dossel fechado expõe {:.0}% de piso mineral; vira mosaico",
            forest * 100.0
        );
        assert!(
            dunes > forest,
            "solo sem árvores ({:.0}%) deveria expor mais piso que a selva ({:.0}%)",
            dunes * 100.0,
            forest * 100.0
        );
    }

    #[test]
    fn forests_have_clearings_and_independent_understory() {
        let star = super::super::formation::StarPhysics::new(
            12,
            super::super::star_system::StarKind::YellowDwarf,
        );
        let seed = super::super::formation::planets(12, star, true)[0].seed;
        let mut low = 1.0_f64;
        let mut high = 0.0_f64;
        for x in 0..200 {
            // Spread over the globe: one straight line may lie inside a desert.
            let y = 1.0 - 2.0 * (x as f64 + 0.5) / 200.0;
            let (r, a) = ((1.0 - y * y).sqrt(), x as f64 * 2.399963);
            let mask = sample(
                seed,
                Vec3d::new(
                    r * a.cos() * 6_000_000.0,
                    y * 6_000_000.0,
                    r * a.sin() * 6_000_000.0,
                ),
            );
            low = low.min(mask.forest);
            high = high.max(mask.forest);
            assert!((0.0..=1.0).contains(&mask.grass));
        }
        assert!(high - low > 0.1);
    }

    /// The 1 m voxel lattice cannot express sub-block facets: if the relief
    /// field still carries steppy content, adjacent columns surface as
    /// stair-step terraces instead of a smooth silhouette.
    #[test]
    fn micro_relief_field_has_no_block_scale_terraces() {
        let seed = 4242u64;
        let biome = Biome::from_surface_id(162).expect("desert");
        let region = region(seed, biome, Vec3d::new(0.0, 0.0, 0.0));
        let amplitude =
            region.kind.profile().relief_m * region.variant.roughness * (0.55 + 0.45 * region.edge);
        if amplitude == 0.0 {
            return;
        }
        let step = 0.25_f64;
        let mut prev = micro_relief(seed, Vec3d::new(0.0, 0.0, 0.0), region);
        let mut prev2 = prev;
        let mut max_curvature = 0.0_f64;
        for i in 1..=400 {
            let p = Vec3d::new(i as f64 * step, 0.0, 0.0);
            let value = micro_relief(seed, p, region);
            // Second difference over a 0.25 m grid: a quantized/steppy field
            // jumps by whole block heights here, a smooth field does not.
            max_curvature = max_curvature.max((value - 2.0 * prev + prev2).abs());
            prev2 = prev;
            prev = value;
        }
        assert!(
            max_curvature < 1.0,
            "micro-relevo com facetas de grade (curvatura {max_curvature}) no passo de {step} m"
        );
    }

    /// Broad landings retain variation without forcing frequent small steps.
    #[test]
    fn flat_subbiomes_keep_broad_gently_undulating_landings() {
        let seed = 4242u64;
        for kind in [SubBiome::Woodland, SubBiome::Meadow, SubBiome::DenseForest] {
            assert_eq!(kind.profile().relief_m, 0.0);
            let region = Region {
                kind,
                strength: 1.0,
                variant: Variant::NEUTRAL,
                edge: 0.5,
            };
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            let mut previous: Option<f64> = None;
            for i in 0..120 {
                let h = micro_relief(seed, Vec3d::new(f64::from(i) * 0.75, 0.0, 0.0), region);
                if let Some(previous) = previous {
                    assert!((h - previous).abs() < 0.1, "micro-relief changes too fast");
                }
                previous = Some(h);
                low = low.min(h);
                high = high.max(h);
            }
            assert!(
                high - low > 0.2 && high - low < 0.7,
                "{kind:?}: expected gentle broad relief, got {:.2} m over 90 m",
                high - low
            );
        }
    }

    /// Diagnostic: a nearby point whose regional variant is bioluminescent,
    /// including the landing offset the forest scene applies (14 m sideways,
    /// looking away from the forced centre). Feeds `AETHER_FORCE_SITE` for a
    /// night capture.
    #[test]
    #[ignore]
    fn probe_emissive_site() {
        use crate::universe::planet::PlanetGenerator;
        use glam::DVec3;
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939216.832629182, -835254.9713854063, 813439.2828765515);
        let up = site.normalize();
        let east = up.cross(DVec3::Z).normalize();
        let north = up.cross(east);
        let radius = planet.radius_m;
        let surface_at = |d: DVec3| generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius);
        let center = up * surface_at(up);
        let biome_at = |p: DVec3| generator.biome_at(Vec3d::new(p.x, p.y, p.z));
        let at = |p: DVec3| {
            let biome = biome_at(p);
            region(planet.seed, biome, Vec3d::new(p.x, p.y, p.z))
        };
        let mut found = 0;
        for ix in -50..=50 {
            for iy in -50..=50 {
                let offset = east * (f64::from(ix) * 8.0) + north * (f64::from(iy) * 8.0);
                let d = (center + offset).normalize();
                let p = d * surface_at(d);
                let here = at(p);
                if here.variant.emissive <= 0.0 || here.edge < 0.6 {
                    continue;
                }
                let side = d.cross(DVec3::Z).normalize();
                let land = (p + side * 14.0).normalize();
                let lp = land * surface_at(land);
                let landing = at(lp);
                if landing.variant.emissive <= 0.0 || landing.edge < 0.4 {
                    continue;
                }
                let ahead = (lp + side * 20.0).normalize();
                let ap = ahead * surface_at(ahead);
                let front = at(ap);
                if front.variant.emissive <= 0.0 {
                    continue;
                }
                eprintln!(
                    "candidato +{:.0} m · {:?} slot {} emissivo {:.2} raio {:.0} edge {:.2} · pouso {:?} slot {} · frente {:?} slot {}",
                    offset.length(),
                    here.kind,
                    here.variant.slot,
                    here.variant.emissive,
                    here.variant.radius_m,
                    here.edge,
                    landing.kind,
                    landing.variant.slot,
                    front.kind,
                    front.variant.slot
                );
                eprintln!("AETHER_FORCE_SITE={:.6},{:.6},{:.6}", p.x, p.y, p.z);
                found += 1;
                if found >= 6 {
                    return;
                }
            }
        }
        eprintln!("nenhum candidato emissivo em 400 m");
    }
}
