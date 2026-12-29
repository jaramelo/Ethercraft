//! Seeded terrestrial-descended body plans. This is a generation foundation,
//! not an evolution or food-web simulation. Species identity depends on the
//! planet, biome and niche, never on chunk arrival order or frame RNG.
use super::biome::{Biome, BiomeClass};
use crate::core::seed::{mix64, unit_float};
pub const BARK_PALETTES: [[f32; 3]; 4] = [
    [0.32, 0.23, 0.16],
    [0.36, 0.32, 0.30],
    [0.28, 0.16, 0.19],
    [0.20, 0.29, 0.27],
];
pub const LEAF_PALETTES: [[f32; 3]; 4] = [
    [0.19, 0.42, 0.24],
    [0.34, 0.16, 0.39],
    [0.48, 0.37, 0.12],
    [0.13, 0.40, 0.38],
];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FloraForm {
    Canopy,
    Spire,
    Umbrella,
    Rosette,
    /// Cap-and-stalk fungi, generated like trees from their own lineages.
    Fungus,
    /// Flowering herbs with petals, generated like (tiny) trees.
    Flower,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyPlan {
    Grazer,
    Crawler,
    Glider,
    Hopper,
    /// Native terrestrial carnivore (foxes, lynxes, badgers, monitors).
    Predator,
    /// Scaled or amphibious ectotherm (tortoises, iguanas, salamanders).
    Herptile,
    /// Lives in water: never spawned on land, swims between bed and surface.
    Swimmer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Diet {
    Herbivore,
    Detritivore,
    Insectivore,
    Carnivore,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Habitat {
    pub min_temperature_k: f64,
    pub max_temperature_k: f64,
    pub min_pressure_pa: f64,
    pub max_pressure_pa: f64,
}
impl Habitat {
    pub fn supports(self, temperature: f64, pressure: f64) -> bool {
        (self.min_temperature_k..=self.max_temperature_k).contains(&temperature)
            && (self.min_pressure_pa..=self.max_pressure_pa).contains(&pressure)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct FloraSpecies {
    pub taxon: super::taxonomy::Taxon,
    pub id: u64,
    pub name: String,
    pub biome_id: u16,
    pub form: FloraForm,
    pub height_m: f64,
    pub crown_m: f64,
    pub trunk_radius_m: f64,
    pub skin: u8,
    pub habitat: Habitat,
}
#[derive(Clone, Debug, PartialEq)]
pub struct FaunaSpecies {
    pub taxon: super::taxonomy::Taxon,
    pub id: u64,
    pub name: String,
    pub biome_id: u16,
    pub body: BodyPlan,
    pub diet: Diet,
    pub size_m: f64,
    pub speed_m_s: f64,
    pub legs: u8,
    pub color: [f32; 3],
    pub accent: [f32; 3],
    pub bioluminescent: bool,
    pub nocturnal: bool,
    pub habitat: Habitat,
}
pub fn life_biome(biome: Biome) -> bool {
    matches!(
        biome.class(),
        BiomeClass::ExoticBiosphere | BiomeClass::DenseAtmosphereWorld
    ) || matches!(biome.surface_id(), 5 | 140 | 141 | 142 | 149 | 154 | 158)
}
/// Can land animals and plants of planet `seed` live in this biome? The rule
/// that places them: worlds with sub-biomes are inhabited everywhere.
pub fn inhabited(seed: u64, biome: Biome) -> bool {
    super::ecology::biosphere(seed) && (life_biome(biome) || super::formation::subbiomes(seed))
}
fn gene(seed: u64, index: u64) -> f64 {
    unit_float(mix64(seed ^ index.wrapping_mul(0x9e37_79b9_7f4a_7c15)))
}
fn identity(planet: u64, biome: Biome, niche: u8, domain: u64) -> u64 {
    mix64(planet ^ domain ^ (u64::from(biome.surface_id()) << 16) ^ u64::from(niche))
}
pub(crate) fn habitat(biome: Biome) -> Habitat {
    if biome.class() == BiomeClass::DenseAtmosphereWorld {
        Habitat {
            min_temperature_k: 235.0,
            max_temperature_k: 360.0,
            min_pressure_pa: 20000.0,
            max_pressure_pa: 300000.0,
        }
    } else {
        Habitat {
            min_temperature_k: 225.0,
            max_temperature_k: 335.0,
            min_pressure_pa: 12000.0,
            max_pressure_pa: 180000.0,
        }
    }
}
pub fn flora(planet: u64, biome: Biome, niche: u8) -> FloraSpecies {
    let id = identity(planet, biome, niche, 0x464c_4f52_4153);
    // v10 adds fungi and flowers as full flora; older universes keep the
    // exact four-form draw so their worlds stay identical.
    let forms = if super::formation::v10(planet) { 6 } else { 4 };
    let form = match id % forms {
        0 => FloraForm::Canopy,
        1 => FloraForm::Spire,
        2 => FloraForm::Umbrella,
        3 => FloraForm::Rosette,
        4 => FloraForm::Fungus,
        _ => FloraForm::Flower,
    };
    let height = match form {
        FloraForm::Rosette => 3.0 + gene(id, 1) * 4.0,
        FloraForm::Fungus => 1.2 + gene(id, 1) * 3.5,
        FloraForm::Flower => 0.8 + gene(id, 1) * 2.2,
        _ => 8.0 + gene(id, 1) * 12.0,
    };
    let taxon = super::formation::v14(planet).then(|| super::wildlife::flora(form, id)).flatten().unwrap_or_else(|| super::taxonomy::flora(form, id));
    FloraSpecies {
        name: super::taxonomy::binomial(&taxon, id),
        taxon,
        id,
        biome_id: biome.surface_id(),
        form,
        height_m: height,
        crown_m: match form {
            FloraForm::Fungus => 1.2 + gene(id, 2) * 2.0,
            FloraForm::Flower => 0.6 + gene(id, 2) * 1.2,
            _ => 2.0 + gene(id, 2) * 3.5,
        },
        trunk_radius_m: match form {
            FloraForm::Fungus => 0.25 + gene(id, 3) * 0.2,
            FloraForm::Flower => 0.08 + gene(id, 3) * 0.08,
            _ => 0.48 + gene(id, 3) * 0.6,
        },
        skin: ((id >> 16) & 3) as u8,
        habitat: habitat(biome),
    }
}
pub fn fauna(planet: u64, biome: Biome, niche: u8) -> FaunaSpecies {
    if let Some(made) = super::demiurge::fauna(planet, biome, niche) {
        return made;
    }
    let id = identity(planet, biome, niche, 0x4641_554e_4153);
    // Niches 0..3 preserve exact historical species identity for existing saves;
    // niches 3 and 4 introduce native predators and shelled/reptilian lineages.
    // v14 has fifteen niches: the same five bodies three times over.
    let wild = super::formation::v14(planet);
    let body = match if wild { niche % 5 } else { niche } {
        3 => BodyPlan::Predator,
        4.. => BodyPlan::Herptile,
        _ => match id % 4 {
            0 => BodyPlan::Grazer,
            1 => BodyPlan::Crawler,
            2 => BodyPlan::Glider,
            _ => BodyPlan::Hopper,
        },
    };
    // v9 seed worlds: the founder lineage fills every niche but the
    // invertebrate crawlers that came with it.
    let founder = super::seed_world::founder(planet).filter(|_| niche < 5).and_then(|f| f.taxon(body));
    let taxon = founder.or_else(|| wild.then(|| super::wildlife::fauna(body, id)).flatten());
    build_fauna_with(id, biome, body, taxon)
}

/// Sea animals of this planet and coastal biome: fish, cephalopods, crabs,
/// jellyfish and rays. A separate identity domain keeps them from colliding
/// with the land species of the same biome and niche.
pub fn aquatic(planet: u64, biome: Biome, niche: u8) -> FaunaSpecies {
    let id = identity(planet, biome, niche, 0x4d41_5249_4e45);
    // On seed worlds half the sea niches belong to the founder's swimmers;
    // the rest are the fish stocked with it.
    let founder = super::seed_world::founder(planet)
        .filter(|_| niche % 2 == 0)
        .and_then(|f| f.taxon(BodyPlan::Swimmer))
        .or_else(|| super::formation::v14(planet).then(|| super::wildlife::fauna(BodyPlan::Swimmer, id)).flatten());
    let mut species = build_fauna_with(id, biome, BodyPlan::Swimmer, founder);
    // Water buffers temperature: marine life tolerates the cold surface air
    // of a world as long as its sea stays liquid.
    species.habitat.min_temperature_k = 255.0;
    species.habitat.max_temperature_k = 330.0;
    species.nocturnal = false;
    species
}

/// Abyssal and open-ocean Earth-descended megafauna ("Leviatãs Marinhos"):
/// whales, sperm whales, giant squids and whale sharks (`4.8..7.8 m`).
pub fn leviathan(planet: u64, biome: Biome, slot: u8) -> FaunaSpecies {
    let id = identity(planet, biome, slot, 0x4c45_5649_4154);
    let taxon = super::formation::v14(planet).then(|| super::wildlife::giant(id)).flatten().unwrap_or_else(|| super::taxonomy::leviathan(id));
    let genome = super::animal_genome::compose(&taxon, id);
    let (color, accent, mut bioluminescent) =
        coat_palette(id, biome, BodyPlan::Swimmer, &taxon, genome.pigment);
    if matches!(taxon.genus, "Abyssocetus" | "Architeuthis") {
        bioluminescent = true;
    }
    FaunaSpecies {
        name: super::taxonomy::binomial(&taxon, id),
        taxon,
        id,
        biome_id: biome.surface_id(),
        body: BodyPlan::Swimmer,
        diet: if matches!(taxon.genus, "Balaenoptera" | "Rhincodon" | "Megaptera" | "Eubalaena" | "Trichechus" | "Cetorhinus" | "Mobula") {
            Diet::Herbivore
        } else {
            Diet::Carnivore
        },
        size_m: 4.8 + gene(id, 4) * 3.0,
        speed_m_s: 2.4 + gene(id, 5) * 1.4,
        legs: 0,
        color,
        accent,
        bioluminescent,
        nocturnal: false,
        habitat: Habitat {
            min_temperature_k: 245.0,
            max_temperature_k: 335.0,
            min_pressure_pa: 10_000.0,
            max_pressure_pa: 320_000.0,
        },
    }
}

fn coat_palette(
    id: u64,
    biome: Biome,
    body: BodyPlan,
    taxon: &super::taxonomy::Taxon,
    pigment: [f32; 3],
) -> ([f32; 3], [f32; 3], bool) {
    let slot = ((id >> 16) % 6) as usize;
    let biolum_biome = matches!(biome.surface_id(), 58 | 166 | 229 | 241);
    let biolum_taxon = matches!(taxon.order, "Lophiiformes" | "Luminourodela")
        || (taxon.class == "Scyphozoa" && (id >> 11) & 1 == 1);
    if biolum_biome || biolum_taxon {
        const DARK: [[f32; 3]; 4] = [
            [0.12, 0.16, 0.24],
            [0.14, 0.20, 0.20],
            [0.18, 0.14, 0.24],
            [0.11, 0.18, 0.26],
        ];
        const GLOW: [[f32; 3]; 4] = [
            [0.24, 0.92, 0.84],
            [0.36, 0.86, 0.56],
            [0.94, 0.74, 0.28],
            [0.44, 0.72, 0.98],
        ];
        return (DARK[slot % 4], GLOW[(slot + 1) % 4], true);
    }
    let (base, accent) = if body == BodyPlan::Swimmer {
        const SEA_BASE: [[f32; 3]; 6] = [
            [0.18, 0.44, 0.68],
            [0.82, 0.42, 0.18],
            [0.46, 0.54, 0.60],
            [0.22, 0.52, 0.46],
            [0.54, 0.34, 0.28],
            [0.28, 0.36, 0.52],
        ];
        const SEA_ACCENT: [[f32; 3]; 6] = [
            [0.86, 0.88, 0.90],
            [0.95, 0.92, 0.86],
            [0.88, 0.74, 0.32],
            [0.72, 0.88, 0.82],
            [0.84, 0.66, 0.54],
            [0.82, 0.85, 0.90],
        ];
        (SEA_BASE[slot], SEA_ACCENT[slot])
    } else if matches!(biome.surface_id(), 149 | 160)
        || matches!(
            biome.class(),
            BiomeClass::CryoVolatileWorld | BiomeClass::OceanIceWorld
        )
    {
        // Boreal & cold-adapted coats: cream, silver-wolf, snow-hare, charcoal.
        const COLD_BASE: [[f32; 3]; 6] = [
            [0.82, 0.80, 0.76],
            [0.58, 0.60, 0.64],
            [0.42, 0.38, 0.35],
            [0.74, 0.70, 0.64],
            [0.48, 0.50, 0.54],
            [0.66, 0.58, 0.50],
        ];
        const COLD_ACCENT: [[f32; 3]; 6] = [
            [0.93, 0.92, 0.90],
            [0.86, 0.88, 0.90],
            [0.78, 0.75, 0.70],
            [0.30, 0.28, 0.27],
            [0.88, 0.88, 0.90],
            [0.90, 0.87, 0.82],
        ];
        (COLD_BASE[slot], COLD_ACCENT[slot])
    } else if matches!(biome.surface_id(), 142 | 158 | 235) {
        // Savanna & dry steppe: tawny, golden fawn, sand-ochre, dark stripes.
        const DRY_BASE: [[f32; 3]; 6] = [
            [0.74, 0.56, 0.32],
            [0.66, 0.46, 0.26],
            [0.78, 0.66, 0.44],
            [0.56, 0.42, 0.28],
            [0.70, 0.50, 0.30],
            [0.62, 0.54, 0.38],
        ];
        const DRY_ACCENT: [[f32; 3]; 6] = [
            [0.90, 0.84, 0.70],
            [0.24, 0.18, 0.13],
            [0.34, 0.25, 0.16],
            [0.86, 0.78, 0.62],
            [0.92, 0.86, 0.74],
            [0.28, 0.22, 0.16],
        ];
        (DRY_BASE[slot], DRY_ACCENT[slot])
    } else if matches!(taxon.class, "Reptilia" | "Amphibia") {
        const HERP_BASE: [[f32; 3]; 6] = [
            [0.28, 0.48, 0.26],
            [0.44, 0.40, 0.26],
            [0.22, 0.24, 0.22],
            [0.36, 0.52, 0.34],
            [0.52, 0.38, 0.24],
            [0.26, 0.38, 0.32],
        ];
        const HERP_ACCENT: [[f32; 3]; 6] = [
            [0.68, 0.74, 0.42],
            [0.76, 0.66, 0.40],
            [0.90, 0.68, 0.16],
            [0.74, 0.80, 0.58],
            [0.80, 0.70, 0.48],
            [0.78, 0.52, 0.22],
        ];
        (HERP_BASE[slot], HERP_ACCENT[slot])
    } else if taxon.phylum == "Arthropoda" {
        const CHITIN_BASE: [[f32; 3]; 6] = [
            [0.24, 0.18, 0.14],
            [0.18, 0.32, 0.26],
            [0.42, 0.26, 0.16],
            [0.28, 0.28, 0.32],
            [0.48, 0.34, 0.18],
            [0.20, 0.24, 0.18],
        ];
        const CHITIN_ACCENT: [[f32; 3]; 6] = [
            [0.64, 0.44, 0.24],
            [0.42, 0.68, 0.52],
            [0.76, 0.56, 0.28],
            [0.58, 0.56, 0.52],
            [0.80, 0.64, 0.34],
            [0.52, 0.58, 0.32],
        ];
        (CHITIN_BASE[slot], CHITIN_ACCENT[slot])
    } else {
        // Woodland & meadow mammals/birds: russet fox, chestnut deer, badger-slate, ivory belly.
        const WOOD_BASE: [[f32; 3]; 6] = [
            [0.56, 0.36, 0.22],
            [0.68, 0.40, 0.20],
            [0.36, 0.34, 0.32],
            [0.62, 0.48, 0.34],
            [0.44, 0.30, 0.20],
            [0.76, 0.72, 0.64],
        ];
        const WOOD_ACCENT: [[f32; 3]; 6] = [
            [0.88, 0.84, 0.76],
            [0.92, 0.88, 0.82],
            [0.86, 0.86, 0.84],
            [0.26, 0.20, 0.16],
            [0.84, 0.76, 0.64],
            [0.32, 0.26, 0.22],
        ];
        (WOOD_BASE[slot], WOOD_ACCENT[slot])
    };
    let tinted = std::array::from_fn(|c| (base[c] * (0.82 + pigment[c] * 0.28)).clamp(0.05, 0.96));
    (tinted, accent, false)
}

fn build_fauna_with(id: u64, biome: Biome, body: BodyPlan, taxon: Option<super::taxonomy::Taxon>) -> FaunaSpecies {
    let taxon = taxon.unwrap_or_else(|| super::taxonomy::fauna(body, id));
    let genome = super::animal_genome::compose(&taxon, id);
    let mut animal_habitat = habitat(biome);
    // Endotherms tolerate cold; ectothermic arthropods/reptiles need warmer ground.
    if taxon.phylum == "Arthropoda" || taxon.class == "Reptilia" {
        animal_habitat.min_temperature_k = animal_habitat.min_temperature_k.max(268.0);
        animal_habitat.max_temperature_k = animal_habitat.max_temperature_k.min(328.0);
    } else {
        animal_habitat.min_temperature_k = animal_habitat.min_temperature_k.max(245.0);
        animal_habitat.max_temperature_k = animal_habitat.max_temperature_k.min(320.0);
    }
    let diet = match body {
        BodyPlan::Grazer => Diet::Herbivore,
        BodyPlan::Crawler => Diet::Detritivore,
        BodyPlan::Predator => Diet::Carnivore,
        BodyPlan::Herptile
            if matches!(taxon.order, "Testudines" | "Lithotestudines")
                || taxon.genus == "Iguana" =>
        {
            Diet::Herbivore
        }
        _ => Diet::Insectivore,
    };
    let size = match body {
        BodyPlan::Grazer => 0.85 + gene(id, 1) * 1.0,
        BodyPlan::Predator => 0.58 + gene(id, 1) * 0.62,
        BodyPlan::Herptile => 0.45 + gene(id, 1) * 0.65,
        BodyPlan::Glider => 0.45 + gene(id, 1) * 0.55,
        BodyPlan::Swimmer => 0.32 + gene(id, 1) * 0.95,
        _ => 0.35 + gene(id, 1) * 0.60,
    };
    let speed = match body {
        BodyPlan::Predator => 1.4 + gene(id, 2) * 1.6,
        BodyPlan::Glider => 1.5 + gene(id, 2) * 1.8,
        BodyPlan::Herptile if matches!(taxon.order, "Testudines" | "Lithotestudines") => {
            0.28 + gene(id, 2) * 0.42
        }
        _ => 0.45 + gene(id, 2) * 1.55,
    };
    let build = super::wildlife::find(taxon.genus).map_or(1.0, |b| b.size);
    let (color, accent, bioluminescent) = coat_palette(id, biome, body, &taxon, genome.pigment);
    let nocturnal = matches!(
        taxon.genus,
        "Strix" | "Myotis" | "Nyctovulpes" | "Luminosalamandra"
    ) || id & 32 != 0;
    FaunaSpecies {
        name: super::taxonomy::binomial(&taxon, id),
        taxon,
        id,
        biome_id: biome.surface_id(),
        body,
        diet,
        size_m: size * genome.size * build,
        speed_m_s: speed,
        legs: genome.legs,
        color,
        accent,
        bioluminescent,
        nocturnal,
        habitat: animal_habitat,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn species_are_stable_distinct_and_bounded() {
        let biome = Biome::from_surface_id(140).unwrap();
        let mut ids = std::collections::HashSet::new();
        let mut forms = std::collections::HashSet::new();
        for seed in 0..40 {
            let f = flora(seed, biome, 0);
            let a = fauna(seed, biome, 0);
            assert_eq!(f, flora(seed, biome, 0));
            assert_eq!(a, fauna(seed, biome, 0));
            assert_ne!(f.id, a.id);
            assert!(ids.insert(f.id));
            assert!((3.0..=20.0).contains(&f.height_m));
            assert!(matches!(a.legs, 0 | 2 | 3 | 4 | 6 | 8 | 10 | 14));
            forms.insert(format!("{:?}", f.form));
            assert!(!a.habitat.supports(100.0, 0.0));
            let pred = fauna(seed, biome, 3);
            let herp = fauna(seed, biome, 4);
            assert_eq!(pred.body, BodyPlan::Predator);
            assert_eq!(pred.diet, Diet::Carnivore);
            assert_eq!(herp.body, BodyPlan::Herptile);
            let lev = leviathan(seed, biome, (seed % 4) as u8);
            assert_eq!(lev.body, BodyPlan::Swimmer);
            assert!((4.8..=7.8).contains(&lev.size_m));
        }
        assert_eq!(forms.len(), 4);
    }
}
