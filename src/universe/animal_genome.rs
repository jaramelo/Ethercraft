//! Original modular animal catalogue. Five authored proportion variants at
//! each rank are composed along the lineage; no downloaded creature meshes.
use super::taxonomy::Taxon;
use crate::core::seed::mix64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anatomy {
    Hoofed,
    Arthropod,
    Snail,
    Worm,
    Tentacled,
    Winged,
    Quadruped,
    /// Digitigrade mammalian carnivore: sleek torso, pointed muzzle, bushy tail.
    Carnivore,
    /// Sprawling scaled tetrapod: lizards, monitors, iguanas and salamanders.
    Reptile,
    /// Carapaced testudine: land tortoises and sea turtles.
    Shelled,
    /// Bony or cartilaginous fish: fusiform body, fins, tail.
    Fish,
    /// Medusa: bell and trailing tentacles.
    Jelly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoatPattern {
    Countershaded = 0,
    Spotted = 1,
    Striped = 2,
    Saddled = 3,
    Banded = 4,
    Piebald = 5,
    Bioluminescent = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SurfaceTex {
    Fur = 1,
    Scales = 2,
    Chitin = 3,
    Plumage = 4,
    SmoothSkin = 5,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genome {
    /// Filo → classe → ordem → família → gênero; each selects one of five.
    pub models: [u8; 5],
    pub proportions: [f32; 3],
    pub size: f64,
    pub pigment: [f32; 3],
    pub anatomy: Anatomy,
    pub surface: SurfaceTex,
    pub pattern: CoatPattern,
    pub legs: u8,
    pub horns: bool,
    pub temperament: u8,
}

// Stocky, tall, elongated, compact, broad. Each rank uses a different table
// strength: higher ranks define the plan; lower ranks refine that plan.
const MODELS: [[f32; 3]; 5] = [
    [1.12, 0.94, 1.04],
    [0.94, 1.14, 0.96],
    [0.96, 0.96, 1.16],
    [0.93, 0.94, 0.94],
    [1.15, 1.02, 0.94],
];

fn hash_name(mut seed: u64, name: &str) -> u64 {
    for byte in name.bytes() {
        seed = mix64(seed ^ u64::from(byte));
    }
    seed
}

pub fn compose(t: &Taxon, species: u64) -> Genome {
    let ranks = [t.phylum, t.class, t.order, t.family, t.genus];
    let mut path = 0x414e_494d_414c;
    let mut models = [0; 5];
    let mut proportions = [1.0_f32; 3];
    for (rank, name) in ranks.iter().enumerate() {
        // Parent identity is part of the key: the same genus string under a
        // different family cannot accidentally share its catalogue.
        path = hash_name(path, name);
        let choice = (mix64(path ^ species.rotate_left(rank as u32 * 9)) % 5) as usize;
        models[rank] = choice as u8;
        for (axis, p) in proportions.iter_mut().enumerate() {
            *p *= MODELS[choice][axis];
        }
    }
    let anatomy = if let Some(hint) = super::seed_world::anatomy_hint(t.order) {
        hint
    } else {
        match (t.phylum, t.class, t.order) {
        ("Mollusca", "Cephalopoda", _) => Anatomy::Tentacled,
        ("Cnidaria", _, _) => Anatomy::Jelly,
        (_, _, "Testudines" | "Lithotestudines") => Anatomy::Shelled,
        (_, "Reptilia", _) | (_, "Amphibia", "Urodela" | "Luminourodela") => Anatomy::Reptile,
        (_, _, "Carnivora" | "Nyctocarnivora") => Anatomy::Carnivore,
        (_, _, "Cetacea") | (_, "Actinopterygii" | "Chondrichthyes", _) => Anatomy::Fish,
        ("Mollusca", _, _) => Anatomy::Snail,
        ("Annelida", _, _) => Anatomy::Worm,
        ("Arthropoda", _, _) => Anatomy::Arthropod,
        (_, "Aves" | "Aerostridia" | "Batrachoptera", _) | (_, _, "Chiroptera") => Anatomy::Winged,
        (_, _, "Artiodactyla" | "Perissodactyla") => Anatomy::Hoofed,
        _ => Anatomy::Quadruped,
        }
    };
    let surface = match (t.phylum, t.class) {
        ("Arthropoda", _) => SurfaceTex::Chitin,
        (_, "Aves" | "Aerostridia") => SurfaceTex::Plumage,
        (_, "Reptilia" | "Actinopterygii" | "Chondrichthyes") => SurfaceTex::Scales,
        (_, "Amphibia") | ("Mollusca" | "Cnidaria" | "Annelida", _) => SurfaceTex::SmoothSkin,
        _ if t.order == "Cetacea" => SurfaceTex::SmoothSkin,
        _ => SurfaceTex::Fur,
    };
    let legs = if let Some(beast) = super::wildlife::find(t.genus) { beast.shape.legs } else { match anatomy {
        Anatomy::Snail | Anatomy::Worm | Anatomy::Tentacled | Anatomy::Fish | Anatomy::Jelly => 0,
        Anatomy::Arthropod => match (t.class, t.order) {
            ("Arachnida", _) => 8,
            ("Malacostraca", "Decapoda") => 10,
            ("Malacostraca", _) => 14,
            _ => 6,
        },
        Anatomy::Winged if matches!(t.class, "Aves" | "Aerostridia") => 2,
        _ if t.class == "Tripoda" => 3,
        _ => 4,
    } };
    let h = mix64(path ^ species);
    let unit = |shift: u32| ((h >> shift) & 255_u64) as f32 / 255.0;
    let pattern = if t.order == "Lophiiformes"
        || t.order == "Luminourodela"
        || t.class == "Scyphozoa" && (h >> 11) & 1 == 1
    {
        CoatPattern::Bioluminescent
    } else {
        match ((h >> 36) % 6) as u8 {
            0 => CoatPattern::Countershaded,
            1 => CoatPattern::Spotted,
            2 => CoatPattern::Striped,
            3 => CoatPattern::Saddled,
            4 => CoatPattern::Banded,
            _ => CoatPattern::Piebald,
        }
    };
    Genome {
        models,
        proportions,
        size: 0.80 + f64::from(unit(0)) * 0.40,
        // Natural melanin/ochre variation rather than unrelated neon colours.
        pigment: [
            0.70 + unit(8) * 0.35,
            0.68 + unit(16) * 0.30,
            0.62 + unit(24) * 0.32,
        ],
        anatomy,
        surface,
        pattern,
        legs,
        horns: matches!(t.family, "Bovidae" | "Cervidae"),
        temperament: (h % 5) as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogue_composes_five_choices_per_rank_and_preserves_anatomy() {
        let cow = Taxon {
            phylum: "Chordata",
            class: "Mammalia",
            order: "Artiodactyla",
            family: "Bovidae",
            genus: "Bos",
            ancestor: "bovinos",
            adaptation: "",
        };
        let mut seen = [0_u8; 5];
        for seed in 0..500 {
            let g = compose(&cow, seed);
            assert_eq!(g, compose(&cow, seed));
            assert_eq!(g.anatomy, Anatomy::Hoofed);
            assert_eq!(g.legs, 4);
            for (rank, slot) in g.models.iter().enumerate() {
                seen[rank] |= 1 << slot;
            }
        }
        assert_eq!(seen, [31; 5]);
        let octopus = Taxon {
            phylum: "Mollusca",
            class: "Cephalopoda",
            order: "Octopoda",
            family: "Octopodidae",
            genus: "Octopus",
            ancestor: "polvos",
            adaptation: "",
        };
        assert_eq!(compose(&octopus, 4).anatomy, Anatomy::Tentacled);
        assert_eq!(compose(&octopus, 4).legs, 0);
    }
}
