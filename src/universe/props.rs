//! Non-voxel procedural objects (40-parameter genome of the specification):
//! plants, fungi, crystals, rocks and vents placed deterministically on the
//! surface, drawn as light meshes and harvestable without touching the voxels.
use super::{
    biome::{Biome, BiomeClass},
    planet::PlanetGenerator,
    plant_genome::{biome_leaf, LEAF_COLORS},
};
use crate::core::{
    math::Vec3d,
    seed::{mix64, spatial_seed, unit_float},
};
use glam::DVec3;

/// Matiz e saturação de uma cor RGB, para alimentar os objetos procedurais.
fn hue_saturation(rgb: [f32; 3]) -> (f32, f32) {
    let max = rgb.iter().copied().fold(f32::MIN, f32::max);
    let min = rgb.iter().copied().fold(f32::MAX, f32::min);
    let delta = max - min;
    let hue = if delta <= 1.0e-6 {
        0.0
    } else if max == rgb[0] {
        60.0 * (((rgb[1] - rgb[2]) / delta) % 6.0)
    } else if max == rgb[1] {
        60.0 * ((rgb[2] - rgb[0]) / delta + 2.0)
    } else {
        60.0 * ((rgb[0] - rgb[1]) / delta + 4.0)
    };
    let lightness = (max + min) * 0.5;
    let saturation = if delta <= 1.0e-6 {
        0.0
    } else {
        delta / (1.0 - (2.0 * lightness - 1.0).abs()).max(1.0e-6)
    };
    (hue.rem_euclid(360.0), saturation.clamp(0.0, 1.0))
}

/// Exhaustive genome contract: the renderer and harvest read part of it, the
/// remaining genes are stable data for tooling and future systems.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProceduralObjectParams {
    // A: morphology
    pub height: f32,
    pub width: f32,
    pub fractal_complexity: f32,
    pub symmetry_axis: u32,
    pub flexibility: f32,
    pub surface_roughness: f32,
    pub density_mass: f32,
    pub segment_count: u32,
    pub taper_factor: f32,
    pub anchor_depth: f32,
    // B: chemistry and thermodynamics
    pub base_hue: f32,
    pub saturation: f32,
    pub luminosity: f32,
    pub thermal_resistance: f32,
    pub chemical_reactivity: f32,
    pub radiation_absorption: f32,
    pub fluid_content: f32,
    pub volatility: f32,
    pub hardness_index: f32,
    pub corrosive_resistance: f32,
    // C: mechanics
    pub mining_power: f32,
    pub durability_max: f32,
    pub energy_consumption: f32,
    pub collision_type: u32,
    pub harvest_drop_rate: f32,
    pub sound_frequency: f32,
    pub buoyancy: f32,
    pub magnetic_susceptibility: f32,
    pub wind_resistance: f32,
    pub decomposition_rate: f32,
    // D: economy
    pub rarity_tier: u32,
    pub base_value: f32,
    pub crafting_slot_req: u32,
    pub deconstruct_yield: f32,
    pub tech_tree_id: u32,
    pub stack_limit: u32,
    pub consumable_nutrition: f32,
    pub toxicity_level: f32,
    pub tool_category: u32,
    pub name_seed: u32,
}

/// Cutout index of the bioluminescent fungus cluster (lights its own pixels).
pub const FUNGUS_CUTOUT: u8 = 6;
/// Cutout index of loose pebbles and litter that break flat ground lines.
pub const LITTER_CUTOUT: u8 = 7;
/// Cutout index of fallen blossom petals under flowering canopies.
pub const PETAL_CUTOUT: u8 = 21;
/// Cutout index of warm golden/ivory wildflower clusters in open meadows.
pub const WILDFLOWER_CUTOUT: u8 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Shrub,
    Reeds,
    Fungus,
    Crystal,
    Spire,
    Boulder,
    IceShard,
    Vent,
    Grass,
    Fern,
    Flower,
    /// Calcareous reef colony: branching, table or brain form.
    Coral,
    /// Tall brown-olive kelp frond on cold shelves.
    Kelp,
    /// Low seagrass meadow on shallow sand.
    Seagrass,
}

impl PropKind {
    pub const fn yield_item(self, radioactive: bool) -> u16 {
        match self {
            Self::Grass
            | Self::Fern
            | Self::Flower
            | Self::Shrub
            | Self::Reeds
            | Self::Kelp
            | Self::Seagrass => 400,
            // Coral rubble is calcareous stone.
            Self::Coral => 406,
            Self::Vent => 401,
            Self::Fungus => 402,
            Self::Crystal if radioactive => 407,
            Self::Crystal => 403,
            Self::Spire => 404,
            Self::IceShard => 405,
            Self::Boulder => 406,
        }
    }
}

fn kinds(class: BiomeClass) -> &'static [PropKind] {
    use PropKind::*;
    match class {
        // Every world has loose boulders: they give the first rock (Escória
        // mineral) for the stone pickaxe, the way wood starts Minecraft.
        BiomeClass::ExoticBiosphere => &[Shrub, Fungus, Reeds, Boulder],
        BiomeClass::HydrocarbonWorld => &[Reeds, Vent, Boulder],
        BiomeClass::MetallicWorld => &[Spire, Boulder],
        BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld => &[IceShard, Crystal, Boulder],
        BiomeClass::VolcanicWorld => &[Vent, Boulder, Spire],
        BiomeClass::TidalLockedWorld => &[Boulder, Crystal],
        BiomeClass::HyperAridWorld => &[Boulder, Spire],
        BiomeClass::DenseAtmosphereWorld => &[Vent, Boulder],
        BiomeClass::RadiationWorld => &[Crystal, Fungus, Boulder],
    }
}

fn gene(seed: u64, index: u64) -> f32 {
    unit_float(mix64(seed ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15))) as f32
}

/// One genome per planet, biome and kind: a species of object, with small
/// per-instance variation applied on top by [`Prop::scale`].
pub fn genome(planet: u64, biome: Biome, kind: PropKind) -> ProceduralObjectParams {
    let s = mix64(planet ^ (u64::from(biome.surface_id()) << 20) ^ (kind as u64 + 0x5052_4f50));
    let g = |i: u64| gene(s, i);
    let (min_h, max_h, min_w, max_w) = match kind {
        PropKind::Grass => (0.3, 0.6, 1.2, 2.0),
        PropKind::Fern => (0.4, 0.8, 0.5, 0.9),
        PropKind::Flower => (0.3, 0.65, 0.35, 0.6),
        PropKind::Shrub => (0.6, 2.2, 0.8, 2.0),
        PropKind::Reeds => (1.0, 2.8, 0.5, 1.2),
        PropKind::Fungus => (0.7, 4.5, 0.7, 2.6),
        PropKind::Crystal => (0.6, 3.5, 0.4, 1.4),
        PropKind::Spire => (2.0, 9.0, 0.4, 1.4),
        PropKind::Boulder if super::formation::scenic(planet) => (0.32, 0.82, 0.65, 1.45),
        PropKind::Boulder => (0.4, 1.8, 0.8, 2.6),
        PropKind::IceShard => (1.0, 5.0, 0.4, 1.2),
        PropKind::Vent => (0.3, 1.0, 1.2, 2.6),
        PropKind::Coral => (0.5, 2.0, 0.7, 2.2),
        PropKind::Kelp => (2.5, 7.0, 0.3, 0.8),
        PropKind::Seagrass => (0.3, 0.7, 0.9, 1.7),
    };
    // A cor da planta vem do pigmento local. A fórmula antiga somava canais
    // com pesos arbitrários e transformava um bioma verde em ciano; pedra,
    // cristal e vento continuam com a mistura mineral do chão.
    let living = matches!(
        kind,
        PropKind::Grass
            | PropKind::Fern
            | PropKind::Flower
            | PropKind::Shrub
            | PropKind::Reeds
            | PropKind::Fungus
    );
    let (base_hue, saturation) = if kind == PropKind::Coral {
        // Reef pigments: rose, coral orange, ochre, violet, sea green.
        const HUES: [f32; 5] = [340.0, 14.0, 42.0, 280.0, 160.0];
        (
            HUES[(g(11) * 5.0) as usize % 5] + (g(12) - 0.5) * 16.0,
            0.45 + g(13) * 0.3,
        )
    } else if kind == PropKind::Kelp {
        // Brown algae: olive-brown, not land green.
        (45.0 + (g(11) - 0.5) * 20.0, 0.45 + g(12) * 0.2)
    } else if living || kind == PropKind::Seagrass {
        // Same starlight pigment as the tree crowns above them.
        let leaf = biome_leaf(biome);
        let leaf = super::planet_context::get(planet).map_or(leaf, |ctx| {
            super::plant_genome::star_leaf(leaf, ctx.star, crate::core::seed::mix64(planet ^ u64::from(leaf)))
        });
        let pigment = LEAF_COLORS[usize::from(leaf)].1;
        let (hue, saturation) = hue_saturation(pigment);
        (
            (hue + (g(11) - 0.5) * 18.0).rem_euclid(360.0),
            (saturation * (0.75 + g(12) * 0.5)).clamp(0.14, 0.85),
        )
    } else if super::formation::scenic(planet) {
        let rgb_hue = biome.color_rgb();
        let (hue, sat) = hue_saturation(rgb_hue);
        (
            (hue + (g(11) - 0.5) * 14.0).rem_euclid(360.0),
            (sat * 0.45).clamp(0.04, 0.24),
        )
    } else {
        let rgb_hue = biome.color_rgb();
        (
            (rgb_hue[0] * 120.0 + rgb_hue[1] * 240.0 + g(11) * 90.0) % 360.0,
            0.25 + g(12) * 0.6,
        )
    };
    ProceduralObjectParams {
        height: min_h + g(1) * (max_h - min_h),
        width: min_w + g(2) * (max_w - min_w),
        fractal_complexity: 1.0 + g(3) * 3.0,
        symmetry_axis: (g(4) * 3.0) as u32,
        flexibility: g(5),
        surface_roughness: g(6),
        density_mass: 0.5 + g(7) * 40.0,
        segment_count: 2 + (g(8) * 5.0) as u32,
        taper_factor: 0.35 + g(9) * 0.6,
        anchor_depth: 0.4 + g(10) * 0.8,
        base_hue,
        saturation,
        luminosity: if matches!(kind, PropKind::Fungus | PropKind::Crystal) {
            g(13)
        } else {
            0.0
        },
        thermal_resistance: 50.0 + g(14) * 900.0,
        chemical_reactivity: g(15),
        radiation_absorption: g(16),
        fluid_content: g(17),
        volatility: g(18),
        hardness_index: g(19) * 10.0,
        corrosive_resistance: g(20),
        mining_power: 0.0,
        durability_max: 20.0 + g(22) * 180.0,
        energy_consumption: 0.0,
        collision_type: 0,
        harvest_drop_rate: 1.0 + g(25) * 2.0,
        sound_frequency: 80.0 + g(26) * 800.0,
        buoyancy: g(27) * 2.0,
        magnetic_susceptibility: g(28),
        wind_resistance: g(29),
        decomposition_rate: g(30),
        rarity_tier: (g(31).powi(3) * 4.0) as u32,
        base_value: 1.0 + g(32) * 99.0,
        crafting_slot_req: 1 + (g(33) * 3.0) as u32,
        deconstruct_yield: 0.3 + g(34) * 0.7,
        tech_tree_id: 100 + (g(35) * 40.0) as u32,
        stack_limit: 64,
        consumable_nutrition: g(37),
        toxicity_level: g(38),
        tool_category: 0,
        name_seed: (s & 0xffff_ffff) as u32,
    }
}

/// `cutout` value meaning "solid block geometry", not a ground-cover decal.
pub const SOLID_PROP: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    /// `SOLID_PROP` = solid geometry; otherwise a ground-cover decal index
    /// (the generated v10 decoration catalog reaches far past 255).
    pub cutout: u16,
    pub id: u64,
    /// Generated species of a grass, fern, reed or wildflower.
    pub species: Option<super::cover_species::Species>,
    pub position: DVec3,
    pub yaw: f32,
    pub scale: f32,
    pub kind: PropKind,
    pub params: ProceduralObjectParams,
    pub yields: u16,
    /// Self-emission of the plant, 0 for ordinary flora. Bioluminescent
    /// variants of a sub-biome raise it so the same grass glows at night.
    pub emissive: f32,
}

const SITE: f64 = 10.0;
const REACH: i64 = 9;
pub const MAX_PROPS: usize = 320;

pub fn site_key(position: DVec3) -> (i64, i64, i64) {
    let p = (position / SITE).floor();
    (p.x as i64, p.y as i64, p.z as i64)
}

/// Every object near `center`; a global 3-D cell owns each radial anchor, so
/// the result does not depend on the order in which the player arrives.
pub fn discover(planet: u64, radius: f64, center: (i64, i64, i64)) -> Vec<Prop> {
    let generator = PlanetGenerator::new(planet);
    let anchor =
        (DVec3::new(center.0 as f64, center.1 as f64, center.2 as f64) + DVec3::splat(0.5)) * SITE;
    let mut found = Vec::new();
    let formations = super::formations::discover(&generator, radius, anchor);
    for dx in -REACH..=REACH {
        for dy in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let key = (center.0 + dx, center.1 + dy, center.2 + dz);
                let hash = spatial_seed(planet, 0x5052_4f50, key.0, key.1, key.2);
                if hash % 100 >= 34 {
                    continue;
                }
                let site = (DVec3::new(key.0 as f64, key.1 as f64, key.2 as f64)
                    + DVec3::splat(0.5))
                    * SITE;
                if site.distance_squared(anchor) > 95.0 * 95.0 {
                    continue;
                }
                let d = site.normalize();
                let core = Vec3d::new(d.x, d.y, d.z);
                let surface = generator.surface_radius(core, radius);
                let home = d * surface;
                if formations
                    .iter()
                    .any(|f| f.center.distance(home) < f.radius * 1.4)
                    || super::resonance::claims(&generator, radius, home) || super::terragarden::claims(&generator, radius, home) || super::tell::claims(&generator, radius, home) || super::lodestone::claims(&generator, radius, home) || super::hulk::claims(&generator, radius, home) || super::warren::claims(&generator, radius, home) || super::metropolis::claims(&generator, radius, home)
                {
                    continue;
                }
                if site_key(home) != key || generator.liquid_over(core, radius).is_some() {
                    continue;
                }
                let biome = generator.biome_at(Vec3d::new(home.x, home.y, home.z));
                let options = kinds(biome.class());
                let mut kind = options[((hash >> 16) % options.len() as u64) as usize];
                if super::formation::modern(planet) {
                    let mask = super::ecology::sample(planet, Vec3d::new(home.x, home.y, home.z));
                    if mask.shrubs > 0.25 && mask.grass > 0.0 && hash % 3 != 0 {
                        kind = PropKind::Shrub;
                    } else if mask.grass > 0.12 && hash % 5 < 3 {
                        kind = PropKind::Grass;
                    } else if mask.shrubs > 0.25 && hash % 3 == 0 {
                        kind = PropKind::Shrub;
                    } else if mask.forest > 0.4 && mask.moisture > 0.4 && hash % 4 == 0 {
                        kind = PropKind::Fungus;
                    } else if matches!(kind, PropKind::Shrub | PropKind::Reeds | PropKind::Fungus)
                        && mask.grass == 0.0
                    {
                        kind = PropKind::Boulder;
                    }
                    if kind == PropKind::Vent
                        && super::geology::heat(planet, Vec3d::new(home.x, home.y, home.z)) < 0.55
                    {
                        kind = PropKind::Boulder;
                    }
                }
                if super::formation::subbiomes(planet) {
                    use super::ecology::SubBiome as S;
                    let c = super::ecology::community(&generator, radius, home);
                    if (c.kind.is_treeless() || c.kind == S::Rocky)
                        && matches!(
                            kind,
                            PropKind::Grass | PropKind::Reeds | PropKind::Shrub | PropKind::Fungus
                        )
                    {
                        kind = PropKind::Boulder;
                    }
                    if c.kind.is_wetland() {
                        kind = PropKind::Reeds;
                    }
                    if c.kind.is_damp() && !c.kind.is_wetland() {
                        kind = if hash % 3 == 0 {
                            PropKind::Fungus
                        } else {
                            PropKind::Shrub
                        };
                    }
                    // The denser face-grid scatter owns V4+ grass placement;
                    // in scenic (V7) worlds it also owns shrubs, ferns, and
                    // forest mushrooms so untextured block-props do not
                    // clutter vegetated ground.
                    if kind == PropKind::Grass {
                        continue;
                    }
                    if super::formation::scenic(planet) {
                        if matches!(kind, PropKind::Shrub | PropKind::Fungus | PropKind::Reeds) {
                            continue;
                        }
                        if matches!(kind, PropKind::Spire | PropKind::Crystal)
                            && !matches!(
                                biome.class(),
                                BiomeClass::CryoVolatileWorld
                                    | BiomeClass::OceanIceWorld
                                    | BiomeClass::RadiationWorld
                                    | BiomeClass::MetallicWorld
                            )
                        {
                            kind = PropKind::Boulder;
                        }
                        if kind == PropKind::Boulder && hash % 4 != 0 {
                            continue;
                        }
                    }
                }
                found.push(Prop {
                    species: None,
                    emissive: if kind == PropKind::Fungus { 1.6 } else { 0.0 },
                    cutout: if super::formation::subbiomes(planet) && kind == PropKind::Reeds {
                        4
                    } else {
                        SOLID_PROP
                    },
                    id: mix64(hash ^ planet),
                    position: home,
                    yaw: (unit_float(hash) * std::f64::consts::TAU) as f32,
                    scale: 0.75 + unit_float(mix64(hash)) as f32 * 0.6,
                    kind,
                    params: genome(planet, biome, kind),
                    yields: kind.yield_item(biome.class() == BiomeClass::RadiationWorld),
                });
            }
        }
    }
    found.sort_by(|a, b| {
        a.position
            .distance_squared(anchor)
            .total_cmp(&b.position.distance_squared(anchor))
            .then(a.id.cmp(&b.id))
    });
    found.truncate(MAX_PROPS);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn around(seed: u64) -> (u64, f64, (i64, i64, i64)) {
        let planet = crate::universe::planet::Planet::generate(seed, 0);
        let g = PlanetGenerator::new(planet.seed);
        let d = DVec3::new(0.5, 0.6, 0.62).normalize();
        let r = g.surface_radius(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
        (planet.seed, planet.radius_m, site_key(d * r))
    }

    #[test]
    fn genome_is_deterministic_and_within_physical_ranges() {
        for id in [5, 60, 181, 266] {
            let biome = Biome::from_surface_id(id).unwrap();
            for kind in [PropKind::Shrub, PropKind::Spire, PropKind::Vent] {
                let p = genome(77, biome, kind);
                assert_eq!(p, genome(77, biome, kind));
                assert!((0.3..=9.0).contains(&p.height) && p.width > 0.0);
                assert!((0.0..360.0).contains(&p.base_hue));
                assert!((2..=6).contains(&p.segment_count));
            }
        }
    }

    /// A vegetação rasteira segue o pigmento local: uma selva verde não pode
    /// criar juncos ciano por causa de uma fórmula ad hoc de canais.
    #[test]
    fn living_props_take_the_biome_pigment() {
        let selva = Biome::from_surface_id(161).unwrap();
        for kind in [
            PropKind::Grass,
            PropKind::Reeds,
            PropKind::Flower,
            PropKind::Fern,
        ] {
            let p = genome(4242, selva, kind);
            assert!(
                (70.0..=170.0).contains(&p.base_hue),
                "{kind:?} com matiz {}",
                p.base_hue
            );
            assert!(p.saturation > 0.1, "{kind:?} sem cor");
        }
        let violeta = Biome::from_surface_id(141).unwrap();
        let reeds = genome(4242, violeta, PropKind::Reeds);
        assert!(
            (250.0..=330.0).contains(&reeds.base_hue),
            "junco violeta com matiz {}",
            reeds.base_hue
        );
    }

    #[test]
    fn objects_are_stable_bounded_unique_and_on_dry_ground() {
        let mut any = false;
        for seed in 0..12 {
            let (planet, radius, center) = around(seed);
            let a = discover(planet, radius, center);
            assert_eq!(a, discover(planet, radius, center));
            assert!(a.len() <= MAX_PROPS);
            let ids: std::collections::HashSet<_> = a.iter().map(|p| p.id).collect();
            assert_eq!(ids.len(), a.len());
            let g = PlanetGenerator::new(planet);
            for prop in &a {
                let d = prop.position.normalize();
                let core = Vec3d::new(d.x, d.y, d.z);
                assert!((prop.position.length() - g.surface_radius(core, radius)).abs() < 1e-6);
                assert!(g.liquid_over(core, radius).is_none());
                assert!(crate::items::definition(prop.yields).is_some());
            }
            any |= !a.is_empty();
        }
        assert!(any);
    }
}
