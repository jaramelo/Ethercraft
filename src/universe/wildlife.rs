//! Earth genera added by worldgen v14, each with its own silhouette as data.
//! Older universes never draw from here. Append only: the pick depends on the
//! length of each pool.
use super::{
    animal_genome::Genome,
    animal_model::Part,
    species::{BodyPlan, FloraForm},
    taxonomy::Taxon,
};
use std::f32::consts::{PI, TAU};

/// What a body carries besides torso, legs, neck, head and tail. Lengths are
/// in the same units as the torso, about one body length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gear {
    Trunk(f32),
    Tusks(f32),
    /// Straight or back-swept horns: length, spread.
    Horns(f32, f32),
    /// Branching antlers.
    Antlers(f32),
    /// Horns in a row on the nose.
    NoseHorn(f32),
    Ears(f32, f32),
    Hump(f32),
    /// Armour in rings.
    Bands(u8),
    /// A rounded shell over the whole back.
    Dome(f32),
    Quills(f32),
    Mane(f32),
    Crest(f32),
    Sail(f32),
    /// Pairs of wings, span of one, chord.
    Wings(u8, f32, f32),
    /// Bill: length and droop.
    Bill(f32, f32),
    TailFan(f32),
    Antennae(f32),
    Pincers(f32),
    Raptors(f32),
    Stinger(f32),
    /// Leaping hind legs.
    Thighs(f32),
    Claws(f32),
    Dorsal(f32),
    /// Tail fin: height, and whether it lies flat like a whale's.
    Fluke(f32, bool),
    Pectorals(f32),
    /// Arms hanging in front of the head.
    Tentacles(u8, f32),
    /// Arms of a star.
    Star(u8),
    /// The trunk is a chain of this many joints that waves.
    Chain(u8, f32),
    /// Spines all around.
    Urchin,
    Whiskers,
    Pouch(f32),
}
use Gear::*;

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Width, height, length.
    pub torso: [f32; 3],
    pub legs: u8,
    pub leg: f32,
    /// How far up and forward the head sits from the front of the torso.
    pub neck: [f32; 2],
    pub head: [f32; 3],
    /// Muzzle width, height, length; zero length for none.
    pub muzzle: [f32; 3],
    /// Length and thickness.
    pub tail: [f32; 2],
    pub gear: &'static [Gear],
}

pub struct Beast {
    pub body: BodyPlan,
    pub taxon: Taxon,
    /// Multiplies the size of its niche.
    pub size: f64,
    pub shape: Shape,
}

macro_rules! beasts {
    ($($body:ident $phylum:literal $class:literal $order:literal $family:literal $genus:literal $from:literal $size:literal [$($t:literal)*] $legs:literal x $leg:literal n [$($n:literal)*] h [$($h:literal)*] m [$($m:literal)*] t [$($a:literal)*] $($gear:expr),*;)*) => {
        &[$(Beast {
            body: BodyPlan::$body,
            taxon: Taxon { phylum: $phylum, class: $class, order: $order, family: $family, genus: $genus, ancestor: $from, adaptation: "" },
            size: $size,
            shape: Shape { torso: [$($t),*], legs: $legs, leg: $leg, neck: [$($n),*], head: [$($h),*], muzzle: [$($m),*], tail: [$($a),*], gear: &[$($gear),*] },
        }),*]
    };
}

#[rustfmt::skip]
pub static BEASTS: &[Beast] = beasts! {
    // Pastadores
    Grazer "Chordata" "Mammalia" "Proboscidea" "Elephantidae" "Elephas" "elefantes" 2.6 [0.66 0.72 1.05] 4 x 0.55 n [0.16 0.10] h [0.42 0.46 0.36] m [0.0 0.0 0.0] t [0.40 0.05] Trunk(0.80), Tusks(0.34), Ears(0.34, 0.42);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Giraffidae" "Giraffa" "girafas" 2.4 [0.42 0.46 0.80] 4 x 0.90 n [1.05 0.34] h [0.20 0.22 0.26] m [0.14 0.13 0.20] t [0.45 0.05] Horns(0.12, 0.05), Mane(0.05);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Giraffidae" "Okapia" "ocapis" 1.5 [0.42 0.46 0.86] 4 x 0.66 n [0.46 0.26] h [0.20 0.22 0.28] m [0.14 0.13 0.18] t [0.36 0.05] Ears(0.14, 0.18);
    Grazer "Chordata" "Mammalia" "Perissodactyla" "Rhinocerotidae" "Diceros" "rinocerontes" 2.0 [0.68 0.64 1.15] 4 x 0.36 n [0.02 0.20] h [0.36 0.36 0.46] m [0.28 0.22 0.16] t [0.30 0.05] NoseHorn(0.36), Ears(0.08, 0.14);
    Grazer "Chordata" "Mammalia" "Perissodactyla" "Tapiridae" "Tapirus" "antas" 1.2 [0.50 0.50 1.00] 4 x 0.36 n [0.10 0.18] h [0.26 0.30 0.34] m [0.12 0.14 0.24] t [0.08 0.06] Trunk(0.16), Ears(0.08, 0.10);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Hippopotamidae" "Hippopotamus" "hipopótamos" 1.9 [0.78 0.66 1.25] 4 x 0.24 n [0.02 0.16] h [0.44 0.40 0.36] m [0.50 0.34 0.28] t [0.20 0.06] Tusks(0.10), Ears(0.07, 0.07);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Camelidae" "Camelus" "camelos" 1.8 [0.48 0.52 1.00] 4 x 0.74 n [0.42 0.36] h [0.22 0.22 0.30] m [0.16 0.15 0.16] t [0.36 0.05] Hump(0.30), Hump(0.24);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Bovidae" "Bison" "bisões" 1.7 [0.62 0.76 1.05] 4 x 0.42 n [-0.06 0.14] h [0.36 0.38 0.34] m [0.24 0.20 0.14] t [0.34 0.05] Hump(0.20), Mane(0.22), Horns(0.18, 0.20);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Bovidae" "Oryx" "órix" 1.3 [0.44 0.48 0.96] 4 x 0.58 n [0.30 0.18] h [0.20 0.24 0.30] m [0.14 0.14 0.16] t [0.40 0.05] Horns(0.72, 0.04);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Bovidae" "Gazella" "gazelas" 0.9 [0.34 0.36 0.78] 4 x 0.66 n [0.34 0.14] h [0.17 0.20 0.24] m [0.11 0.11 0.13] t [0.12 0.07] Horns(0.30, 0.10), Ears(0.08, 0.16);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Bovidae" "Saiga" "saigas" 0.9 [0.40 0.40 0.86] 4 x 0.52 n [0.18 0.18] h [0.20 0.24 0.24] m [0.20 0.24 0.20] t [0.10 0.06] Horns(0.22, 0.04), Trunk(0.10);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Cervidae" "Alces" "alces" 1.8 [0.50 0.58 1.00] 4 x 0.86 n [0.20 0.22] h [0.24 0.28 0.40] m [0.20 0.22 0.22] t [0.08 0.07] Antlers(0.62), Hump(0.12), Pouch(0.10);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Tayassuidae" "Pecari" "queixadas" 0.7 [0.42 0.44 0.74] 4 x 0.30 n [0.0 0.10] h [0.28 0.30 0.30] m [0.15 0.14 0.22] t [0.05 0.05] Mane(0.12), Tusks(0.06);
    Grazer "Chordata" "Mammalia" "Rodentia" "Caviidae" "Hydrochoerus" "capivaras" 0.9 [0.46 0.46 0.86] 4 x 0.22 n [0.10 0.10] h [0.26 0.30 0.36] m [0.22 0.24 0.14] t [0.02 0.05] Ears(0.06, 0.06), Whiskers;
    Grazer "Chordata" "Mammalia" "Diprotodontia" "Vombatidae" "Vombatus" "vombates" 0.7 [0.50 0.42 0.80] 4 x 0.14 n [0.02 0.06] h [0.34 0.30 0.28] m [0.18 0.16 0.10] t [0.03 0.05] Ears(0.08, 0.08), Claws(0.08);
    Grazer "Chordata" "Aves" "Struthioniformes" "Struthionidae" "Struthio" "avestruzes" 1.4 [0.46 0.44 0.64] 2 x 0.48 n [0.72 0.20] h [0.12 0.13 0.16] m [0.0 0.0 0.0] t [0.0 0.05] Bill(0.12, 0.0), TailFan(0.30), Wings(1, 0.30, 0.34);
    Grazer "Chordata" "Mammalia" "Artiodactyla" "Moschidae" "Moschus" "cervos-almiscarados" 0.7 [0.36 0.40 0.70] 4 x 0.48 n [0.20 0.12] h [0.18 0.22 0.24] m [0.12 0.12 0.12] t [0.04 0.05] Tusks(0.18), Ears(0.11, 0.18), Thighs(0.34);
    // Rastejantes
    Crawler "Arthropoda" "Arachnida" "Scorpiones" "Buthidae" "Tityus" "escorpiões" 0.8 [0.30 0.15 0.58] 8 x 0.16 n [0.0 0.04] h [0.24 0.13 0.14] m [0.0 0.0 0.0] t [0.0 0.05] Pincers(0.34), Stinger(0.62);
    Crawler "Arthropoda" "Chilopoda" "Scolopendromorpha" "Scolopendridae" "Scolopendra" "lacraias" 0.9 [0.16 0.11 1.40] 14 x 0.09 n [0.0 0.03] h [0.17 0.10 0.12] m [0.0 0.0 0.0] t [0.0 0.05] Chain(12, 0.10), Antennae(0.30), Raptors(0.10);
    Crawler "Arthropoda" "Diplopoda" "Spirobolida" "Rhinocricidae" "Rhinocricus" "piolhos-de-cobra" 0.8 [0.21 0.21 1.30] 14 x 0.06 n [0.0 0.02] h [0.20 0.18 0.10] m [0.0 0.0 0.0] t [0.0 0.05] Chain(13, 0.04), Antennae(0.10);
    Crawler "Arthropoda" "Insecta" "Mantodea" "Mantidae" "Mantis" "louva-a-deus" 0.8 [0.17 0.17 0.72] 6 x 0.30 n [0.26 0.16] h [0.24 0.15 0.10] m [0.0 0.0 0.0] t [0.0 0.05] Raptors(0.42), Antennae(0.20), Wings(1, 0.12, 0.46);
    Crawler "Arthropoda" "Insecta" "Phasmatodea" "Phasmatidae" "Phasma" "bichos-pau" 1.0 [0.09 0.09 1.35] 6 x 0.34 n [0.02 0.05] h [0.10 0.10 0.14] m [0.0 0.0 0.0] t [0.0 0.05] Antennae(0.42);
    Crawler "Arthropoda" "Insecta" "Hymenoptera" "Formicidae" "Atta" "saúvas" 0.6 [0.18 0.17 0.34] 6 x 0.22 n [0.02 0.06] h [0.36 0.28 0.26] m [0.0 0.0 0.0] t [0.0 0.05] Dome(0.0), Raptors(0.12), Antennae(0.26), Hump(0.05), Quills(0.10);
    Crawler "Arthropoda" "Insecta" "Coleoptera" "Scarabaeidae" "Dynastes" "besouros-hércules" 0.8 [0.50 0.34 0.74] 6 x 0.16 n [0.02 0.02] h [0.26 0.20 0.18] m [0.0 0.0 0.0] t [0.0 0.05] Dome(0.10), NoseHorn(0.42), Antennae(0.10);
    Crawler "Arthropoda" "Insecta" "Coleoptera" "Lucanidae" "Lucanus" "vacas-loiras" 0.8 [0.40 0.24 0.78] 6 x 0.16 n [0.0 0.03] h [0.36 0.18 0.18] m [0.0 0.0 0.0] t [0.0 0.05] Dome(0.05), Pincers(0.24), Antennae(0.16);
    Crawler "Arthropoda" "Arachnida" "Opiliones" "Gonyleptidae" "Gonyleptes" "opiliões" 0.8 [0.28 0.22 0.30] 8 x 0.52 n [0.0 0.0] h [0.10 0.10 0.08] m [0.0 0.0 0.0] t [0.0 0.05] Quills(0.08);
    Crawler "Arthropoda" "Arachnida" "Amblypygi" "Phrynidae" "Phrynus" "amblipígeos" 0.9 [0.44 0.10 0.42] 8 x 0.18 n [0.0 0.02] h [0.26 0.10 0.12] m [0.0 0.0 0.0] t [0.0 0.05] Raptors(0.30), Antennae(0.70);
    Crawler "Arthropoda" "Malacostraca" "Decapoda" "Ocypodidae" "Uca" "caranguejos-violinistas" 0.7 [0.60 0.24 0.38] 10 x 0.20 n [0.0 0.0] h [0.16 0.16 0.06] m [0.0 0.0 0.0] t [0.0 0.05] Pincers(0.40), Horns(0.12, 0.10);
    Crawler "Arthropoda" "Malacostraca" "Decapoda" "Coenobitidae" "Coenobita" "caranguejos-eremitas" 0.7 [0.30 0.22 0.36] 10 x 0.14 n [0.0 0.04] h [0.22 0.16 0.12] m [0.0 0.0 0.0] t [0.0 0.05] Dome(0.42), Pincers(0.20), Antennae(0.24);
    Crawler "Mollusca" "Gastropoda" "Stylommatophora" "Arionidae" "Arion" "lesmas" 0.8 [0.24 0.17 1.05] 0 x 0.0 n [0.02 0.02] h [0.18 0.14 0.14] m [0.0 0.0 0.0] t [0.20 0.10] Hump(0.07), Horns(0.20, 0.03);
    Crawler "Mollusca" "Gastropoda" "Stylommatophora" "Achatinidae" "Achatina" "caracóis-gigantes" 0.9 [0.28 0.16 1.00] 0 x 0.0 n [0.06 0.04] h [0.18 0.15 0.14] m [0.0 0.0 0.0] t [0.16 0.10] Sail(0.52), Dome(0.30), Horns(0.20, 0.04);
    Crawler "Onychophora" "Udeonychophora" "Euonychophora" "Peripatidae" "Peripatus" "vermes-aveludados" 0.7 [0.20 0.18 1.10] 14 x 0.09 n [0.02 0.04] h [0.19 0.16 0.14] m [0.0 0.0 0.0] t [0.10 0.10] Antennae(0.24), Chain(9, 0.05);
    // Voadores
    Glider "Chordata" "Aves" "Psittaciformes" "Psittacidae" "Ara" "araras" 0.9 [0.28 0.30 0.46] 2 x 0.16 n [0.16 0.06] h [0.22 0.24 0.20] m [0.0 0.0 0.0] t [0.62 0.10] Bill(0.12, 0.12), Wings(1, 0.62, 0.30);
    Glider "Chordata" "Aves" "Piciformes" "Ramphastidae" "Ramphastos" "tucanos" 0.8 [0.27 0.30 0.42] 2 x 0.16 n [0.16 0.06] h [0.20 0.22 0.18] m [0.0 0.0 0.0] t [0.26 0.12] Bill(0.46, 0.04), Wings(1, 0.50, 0.28);
    Glider "Chordata" "Aves" "Apodiformes" "Trochilidae" "Amazilia" "beija-flores" 0.45 [0.17 0.18 0.32] 2 x 0.08 n [0.10 0.05] h [0.15 0.15 0.14] m [0.0 0.0 0.0] t [0.16 0.10] Bill(0.40, 0.0), Wings(1, 0.46, 0.12);
    Glider "Chordata" "Aves" "Pelecaniformes" "Pelecanidae" "Pelecanus" "pelicanos" 1.3 [0.36 0.34 0.58] 2 x 0.16 n [0.34 0.10] h [0.17 0.18 0.18] m [0.0 0.0 0.0] t [0.14 0.12] Bill(0.52, 0.02), Pouch(0.18), Wings(1, 0.95, 0.30);
    Glider "Chordata" "Aves" "Phoenicopteriformes" "Phoenicopteridae" "Phoenicopterus" "flamingos" 1.2 [0.26 0.28 0.44] 2 x 0.50 n [0.68 0.10] h [0.13 0.14 0.15] m [0.0 0.0 0.0] t [0.10 0.10] Bill(0.14, 0.16), Wings(1, 0.60, 0.24);
    Glider "Chordata" "Aves" "Pelecaniformes" "Ardeidae" "Ardea" "garças" 1.1 [0.22 0.24 0.48] 2 x 0.42 n [0.46 0.18] h [0.12 0.12 0.18] m [0.0 0.0 0.0] t [0.12 0.09] Bill(0.34, 0.0), Crest(0.10), Wings(1, 0.74, 0.28);
    Glider "Chordata" "Aves" "Charadriiformes" "Laridae" "Larus" "gaivotas" 0.8 [0.22 0.22 0.46] 2 x 0.14 n [0.12 0.08] h [0.16 0.16 0.18] m [0.0 0.0 0.0] t [0.16 0.10] Bill(0.15, 0.03), Wings(1, 0.86, 0.18);
    Glider "Chordata" "Aves" "Galliformes" "Phasianidae" "Pavo" "pavões" 1.1 [0.30 0.32 0.50] 2 x 0.30 n [0.42 0.08] h [0.13 0.14 0.15] m [0.0 0.0 0.0] t [0.40 0.12] TailFan(0.86), Crest(0.12), Bill(0.10, 0.02), Wings(1, 0.42, 0.26);
    Glider "Chordata" "Aves" "Accipitriformes" "Cathartidae" "Sarcoramphus" "urubus-rei" 1.2 [0.34 0.32 0.54] 2 x 0.18 n [0.16 0.16] h [0.15 0.15 0.18] m [0.0 0.0 0.0] t [0.20 0.16] Mane(0.10), Bill(0.12, 0.08), Crest(0.05), Wings(1, 1.00, 0.36);
    Glider "Chordata" "Aves" "Falconiformes" "Falconidae" "Falco" "falcões" 0.8 [0.24 0.26 0.44] 2 x 0.14 n [0.12 0.05] h [0.18 0.18 0.17] m [0.0 0.0 0.0] t [0.34 0.11] Bill(0.07, 0.07), Claws(0.08), Wings(1, 0.72, 0.17);
    Glider "Chordata" "Aves" "Coraciiformes" "Alcedinidae" "Alcedo" "martins-pescadores" 0.55 [0.22 0.24 0.34] 2 x 0.08 n [0.12 0.04] h [0.24 0.22 0.20] m [0.0 0.0 0.0] t [0.08 0.10] Bill(0.34, 0.0), Crest(0.09), Wings(1, 0.38, 0.22);
    Glider "Chordata" "Mammalia" "Chiroptera" "Pteropodidae" "Pteropus" "raposas-voadoras" 1.1 [0.24 0.24 0.44] 2 x 0.12 n [0.08 0.06] h [0.18 0.18 0.18] m [0.12 0.12 0.16] t [0.0 0.05] Ears(0.07, 0.10), Wings(1, 0.94, 0.42);
    Glider "Arthropoda" "Insecta" "Lepidoptera" "Nymphalidae" "Morpho" "borboletas-morfo" 0.6 [0.10 0.11 0.50] 6 x 0.10 n [0.02 0.02] h [0.12 0.12 0.10] m [0.0 0.0 0.0] t [0.0 0.05] Antennae(0.28), Wings(2, 0.62, 0.40);
    Glider "Arthropoda" "Insecta" "Lepidoptera" "Saturniidae" "Attacus" "mariposas-atlas" 0.8 [0.18 0.18 0.44] 6 x 0.10 n [0.02 0.02] h [0.16 0.14 0.10] m [0.0 0.0 0.0] t [0.0 0.05] Antennae(0.14), Mane(0.06), Wings(2, 0.80, 0.34);
    Glider "Arthropoda" "Insecta" "Hymenoptera" "Apidae" "Bombus" "mamangavas" 0.45 [0.34 0.34 0.56] 6 x 0.12 n [0.0 0.02] h [0.24 0.22 0.14] m [0.0 0.0 0.0] t [0.0 0.05] Mane(0.06), Antennae(0.14), Stinger(0.12), Wings(2, 0.36, 0.16);
    Glider "Arthropoda" "Insecta" "Hemiptera" "Cicadidae" "Cicada" "cigarras" 0.5 [0.30 0.24 0.58] 6 x 0.12 n [0.0 0.0] h [0.38 0.18 0.12] m [0.0 0.0 0.0] t [0.0 0.05] Wings(2, 0.44, 0.22);
    Glider "Chordata" "Mammalia" "Diprotodontia" "Petauridae" "Petaurus" "petauros-do-açúcar" 0.55 [0.22 0.20 0.44] 4 x 0.14 n [0.06 0.06] h [0.20 0.19 0.18] m [0.10 0.10 0.09] t [0.62 0.12] Ears(0.08, 0.14), Wings(1, 0.24, 0.40);
    // Saltadores
    Hopper "Chordata" "Mammalia" "Diprotodontia" "Macropodidae" "Macropus" "cangurus" 1.9 [0.38 0.62 0.52] 4 x 0.40 n [0.36 0.10] h [0.18 0.20 0.24] m [0.12 0.12 0.14] t [0.86 0.17] Thighs(0.56), Ears(0.08, 0.24), Pouch(0.10);
    Hopper "Chordata" "Mammalia" "Rodentia" "Dipodidae" "Jaculus" "gerbos" 0.5 [0.24 0.26 0.32] 4 x 0.30 n [0.10 0.04] h [0.24 0.24 0.24] m [0.12 0.12 0.08] t [0.92 0.05] Thighs(0.42), Ears(0.10, 0.30), Whiskers;
    Hopper "Arthropoda" "Insecta" "Orthoptera" "Acrididae" "Schistocerca" "gafanhotos" 0.6 [0.19 0.20 0.84] 6 x 0.16 n [0.02 0.02] h [0.20 0.26 0.16] m [0.0 0.0 0.0] t [0.0 0.05] Thighs(0.44), Antennae(0.14), Wings(1, 0.10, 0.60);
    Hopper "Arthropoda" "Insecta" "Orthoptera" "Gryllidae" "Gryllus" "grilos" 0.5 [0.28 0.22 0.60] 6 x 0.14 n [0.0 0.02] h [0.26 0.24 0.18] m [0.0 0.0 0.0] t [0.24 0.04] Thighs(0.30), Antennae(0.62);
    Hopper "Chordata" "Amphibia" "Anura" "Bufonidae" "Rhinella" "sapos-cururu" 0.7 [0.54 0.36 0.56] 4 x 0.12 n [0.02 0.04] h [0.46 0.26 0.24] m [0.0 0.0 0.0] t [0.0 0.05] Thighs(0.20), Quills(0.05), Pouch(0.10);
    Hopper "Chordata" "Amphibia" "Anura" "Phyllomedusidae" "Phyllomedusa" "pererecas" 0.5 [0.28 0.24 0.46] 4 x 0.28 n [0.06 0.04] h [0.34 0.22 0.22] m [0.0 0.0 0.0] t [0.0 0.05] Thighs(0.34), Horns(0.07, 0.08);
    Hopper "Chordata" "Mammalia" "Primates" "Galagidae" "Galago" "galagos" 0.6 [0.22 0.28 0.32] 4 x 0.26 n [0.14 0.04] h [0.28 0.26 0.20] m [0.08 0.08 0.06] t [0.70 0.12] Thighs(0.36), Ears(0.14, 0.20);
    Hopper "Chordata" "Mammalia" "Primates" "Indriidae" "Propithecus" "sifakas" 0.9 [0.30 0.46 0.34] 4 x 0.32 n [0.20 0.02] h [0.24 0.24 0.20] m [0.12 0.10 0.08] t [0.76 0.10] Thighs(0.48), Mane(0.05), Ears(0.06, 0.06);
    Hopper "Chordata" "Mammalia" "Rodentia" "Chinchillidae" "Chinchilla" "chinchilas" 0.55 [0.38 0.38 0.46] 4 x 0.12 n [0.10 0.02] h [0.28 0.28 0.24] m [0.12 0.12 0.06] t [0.36 0.20] Thighs(0.22), Ears(0.14, 0.18), Whiskers;
    Hopper "Chordata" "Mammalia" "Macroscelidea" "Macroscelididae" "Rhynchocyon" "musaranhos-elefante" 0.6 [0.26 0.28 0.52] 4 x 0.26 n [0.06 0.06] h [0.18 0.18 0.20] m [0.06 0.06 0.24] t [0.54 0.05] Thighs(0.30), Ears(0.08, 0.12), Trunk(0.08);
    Hopper "Arthropoda" "Arachnida" "Araneae" "Salticidae" "Phidippus" "papa-moscas" 0.5 [0.30 0.24 0.38] 8 x 0.14 n [0.04 0.0] h [0.38 0.30 0.26] m [0.0 0.0 0.0] t [0.0 0.05] Hump(0.05), Mane(0.05), Raptors(0.08);
    // Predadores
    Predator "Chordata" "Mammalia" "Carnivora" "Felidae" "Panthera" "onças" 1.7 [0.42 0.44 1.05] 4 x 0.46 n [0.12 0.14] h [0.32 0.30 0.30] m [0.20 0.16 0.12] t [0.74 0.08] Ears(0.08, 0.08), Claws(0.06), Whiskers;
    Predator "Chordata" "Mammalia" "Carnivora" "Ursidae" "Ursus" "ursos" 2.0 [0.66 0.66 1.05] 4 x 0.40 n [0.06 0.16] h [0.36 0.36 0.32] m [0.18 0.17 0.20] t [0.05 0.08] Hump(0.12), Ears(0.09, 0.09), Claws(0.12);
    Predator "Chordata" "Mammalia" "Carnivora" "Hyaenidae" "Crocuta" "hienas" 1.2 [0.42 0.48 0.82] 4 x 0.52 n [0.26 0.20] h [0.28 0.28 0.28] m [0.18 0.18 0.18] t [0.24 0.08] Mane(0.10), Ears(0.10, 0.12), Hump(0.09);
    Predator "Chordata" "Mammalia" "Carnivora" "Canidae" "Chrysocyon" "lobos-guará" 1.2 [0.32 0.34 0.74] 4 x 0.80 n [0.26 0.16] h [0.20 0.22 0.24] m [0.10 0.10 0.20] t [0.34 0.14] Ears(0.12, 0.26), Mane(0.07);
    Predator "Chordata" "Mammalia" "Carnivora" "Mustelidae" "Lutra" "lontras" 0.9 [0.28 0.24 1.05] 4 x 0.14 n [0.06 0.10] h [0.24 0.18 0.24] m [0.18 0.12 0.10] t [0.62 0.15] Whiskers;
    Predator "Chordata" "Mammalia" "Carnivora" "Mephitidae" "Conepatus" "jaratatacas" 0.7 [0.32 0.30 0.66] 4 x 0.20 n [0.04 0.10] h [0.20 0.18 0.22] m [0.12 0.11 0.12] t [0.50 0.26] Claws(0.10), Mane(0.05);
    Predator "Chordata" "Reptilia" "Crocodylia" "Alligatoridae" "Caiman" "jacarés" 1.9 [0.44 0.26 1.05] 4 x 0.12 n [0.0 0.06] h [0.32 0.18 0.26] m [0.24 0.12 0.42] t [0.95 0.20] Quills(0.07);
    Predator "Chordata" "Reptilia" "Crocodylia" "Gavialidae" "Gavialis" "gaviais" 1.8 [0.36 0.24 1.05] 4 x 0.12 n [0.0 0.06] h [0.24 0.17 0.22] m [0.08 0.08 0.66] t [1.00 0.17] Quills(0.05), Crest(0.03);
    Predator "Chordata" "Reptilia" "Squamata" "Boidae" "Boa" "jiboias" 1.5 [0.17 0.16 1.70] 0 x 0.0 n [0.06 0.04] h [0.18 0.12 0.24] m [0.0 0.0 0.0] t [0.0 0.05] Chain(14, 0.17);
    Predator "Chordata" "Mammalia" "Dasyuromorphia" "Dasyuridae" "Sarcophilus" "diabos-da-tasmânia" 0.8 [0.40 0.38 0.66] 4 x 0.20 n [0.02 0.08] h [0.38 0.32 0.26] m [0.22 0.18 0.12] t [0.32 0.11] Ears(0.10, 0.10), Tusks(0.05);
    Predator "Chordata" "Aves" "Cariamiformes" "Cariamidae" "Cariama" "seriemas" 1.2 [0.28 0.30 0.52] 2 x 0.48 n [0.42 0.10] h [0.14 0.15 0.18] m [0.0 0.0 0.0] t [0.44 0.10] Crest(0.14), Bill(0.12, 0.05), Claws(0.08), Wings(1, 0.30, 0.24);
    Predator "Chordata" "Mammalia" "Eulipotyphla" "Erinaceidae" "Erinaceus" "ouriços" 0.6 [0.46 0.38 0.60] 4 x 0.12 n [-0.04 0.06] h [0.20 0.19 0.20] m [0.09 0.09 0.14] t [0.03 0.05] Quills(0.14), Dome(0.06), Ears(0.06, 0.07);
    // Herptiles
    Herptile "Chordata" "Reptilia" "Squamata" "Chamaeleonidae" "Chamaeleo" "camaleões" 0.8 [0.15 0.38 0.62] 4 x 0.24 n [0.04 0.04] h [0.17 0.24 0.24] m [0.12 0.10 0.10] t [0.66 0.07] Crest(0.17), Sail(0.07);
    Herptile "Chordata" "Reptilia" "Squamata" "Gekkonidae" "Gekko" "lagartixas" 0.6 [0.24 0.15 0.62] 4 x 0.10 n [0.0 0.04] h [0.27 0.15 0.24] m [0.0 0.0 0.0] t [0.52 0.13] Pouch(0.02), Claws(0.05);
    Herptile "Chordata" "Reptilia" "Squamata" "Agamidae" "Chlamydosaurus" "clamidossauros" 0.9 [0.22 0.22 0.62] 4 x 0.22 n [0.14 0.06] h [0.19 0.17 0.24] m [0.0 0.0 0.0] t [0.98 0.08] Ears(0.34, 0.44), Thighs(0.24);
    Herptile "Chordata" "Reptilia" "Squamata" "Agamidae" "Moloch" "diabos-espinhosos" 0.6 [0.40 0.22 0.56] 4 x 0.14 n [0.0 0.05] h [0.18 0.15 0.16] m [0.0 0.0 0.0] t [0.40 0.12] Quills(0.17), Horns(0.12, 0.08), Hump(0.12);
    Herptile "Chordata" "Reptilia" "Squamata" "Viperidae" "Crotalus" "cascavéis" 1.1 [0.20 0.16 1.25] 0 x 0.0 n [0.14 0.02] h [0.24 0.13 0.22] m [0.0 0.0 0.0] t [0.12 0.07] Chain(11, 0.24), Raptors(0.05), Stinger(0.18);
    Herptile "Chordata" "Reptilia" "Squamata" "Elapidae" "Naja" "najas" 1.2 [0.14 0.13 1.35] 0 x 0.0 n [0.44 0.02] h [0.14 0.10 0.18] m [0.0 0.0 0.0] t [0.0 0.05] Chain(12, 0.16), Ears(0.20, 0.32);
    Herptile "Chordata" "Reptilia" "Testudines" "Chelydridae" "Chelydra" "tartarugas-mordedoras" 1.0 [0.60 0.24 0.72] 4 x 0.14 n [0.02 0.12] h [0.28 0.22 0.28] m [0.0 0.0 0.0] t [0.52 0.13] Dome(0.13), Bill(0.07, 0.06), Quills(0.07);
    Herptile "Chordata" "Reptilia" "Testudines" "Trionychidae" "Apalone" "tartarugas-de-casco-mole" 0.9 [0.72 0.12 0.78] 4 x 0.10 n [0.02 0.24] h [0.15 0.12 0.20] m [0.05 0.05 0.12] t [0.08 0.07] Dome(0.03);
    Herptile "Chordata" "Reptilia" "Rhynchocephalia" "Sphenodontidae" "Sphenodon" "tuataras" 0.9 [0.30 0.26 0.68] 4 x 0.17 n [0.04 0.06] h [0.26 0.23 0.28] m [0.0 0.0 0.0] t [0.58 0.14] Sail(0.11);
    Herptile "Chordata" "Amphibia" "Urodela" "Ambystomatidae" "Ambystoma" "axolotes" 0.6 [0.26 0.22 0.68] 4 x 0.10 n [0.0 0.04] h [0.34 0.18 0.24] m [0.0 0.0 0.0] t [0.52 0.08] Sail(0.05), Tentacles(6, 0.17);
    Herptile "Chordata" "Amphibia" "Gymnophiona" "Caeciliidae" "Caecilia" "cobras-cegas" 0.8 [0.15 0.15 1.40] 0 x 0.0 n [0.0 0.02] h [0.14 0.12 0.16] m [0.0 0.0 0.0] t [0.0 0.05] Chain(16, 0.09), Antennae(0.06);
    Herptile "Chordata" "Mammalia" "Cingulata" "Dasypodidae" "Dasypus" "tatus" 0.8 [0.40 0.32 0.66] 4 x 0.12 n [-0.02 0.08] h [0.17 0.16 0.20] m [0.09 0.09 0.17] t [0.60 0.08] Bands(7), Ears(0.06, 0.16), Claws(0.10);
    Herptile "Chordata" "Mammalia" "Pholidota" "Manidae" "Manis" "pangolins" 0.9 [0.34 0.32 0.72] 4 x 0.16 n [-0.04 0.10] h [0.16 0.15 0.18] m [0.08 0.08 0.14] t [0.80 0.24] Bands(9), Claws(0.14), Quills(0.04);
    Herptile "Chordata" "Mammalia" "Pilosa" "Myrmecophagidae" "Myrmecophaga" "tamanduás-bandeira" 1.6 [0.32 0.40 0.80] 4 x 0.32 n [0.02 0.18] h [0.15 0.15 0.18] m [0.08 0.08 0.50] t [0.76 0.36] Mane(0.10), Claws(0.13);
    // Mar
    Swimmer "Chordata" "Actinopterygii" "Anguilliformes" "Muraenidae" "Muraena" "moreias" 1.3 [0.15 0.21 1.45] 0 x 0.3 n [0.0 0.0] h [0.17 0.22 0.22] m [0.0 0.0 0.0] t [0.0 0.05] Chain(12, 0.12), Sail(0.07);
    Swimmer "Chordata" "Actinopterygii" "Syngnathiformes" "Syngnathidae" "Hippocampus" "cavalos-marinhos" 0.5 [0.18 0.52 0.20] 0 x 0.3 n [0.22 0.02] h [0.15 0.18 0.18] m [0.06 0.06 0.17] t [0.34 0.07] Crest(0.09), Bands(5), Dorsal(0.10), Pouch(0.14);
    Swimmer "Chordata" "Actinopterygii" "Pleuronectiformes" "Pleuronectidae" "Pleuronectes" "solhas" 0.8 [0.78 0.09 0.86] 0 x 0.1 n [0.0 0.0] h [0.32 0.09 0.18] m [0.0 0.0 0.0] t [0.12 0.08] Fluke(0.26, true), Pectorals(0.16);
    Swimmer "Chordata" "Actinopterygii" "Scombriformes" "Scombridae" "Thunnus" "atuns" 1.6 [0.32 0.38 0.96] 0 x 0.3 n [0.0 0.0] h [0.25 0.28 0.24] m [0.0 0.0 0.0] t [0.24 0.08] Fluke(0.56, false), Dorsal(0.22), Pectorals(0.30);
    Swimmer "Chordata" "Actinopterygii" "Istiophoriformes" "Xiphiidae" "Xiphias" "peixes-espada" 1.8 [0.25 0.31 1.00] 0 x 0.3 n [0.0 0.0] h [0.21 0.22 0.22] m [0.0 0.0 0.0] t [0.24 0.07] Bill(0.66, 0.0), Fluke(0.52, false), Dorsal(0.34), Pectorals(0.24);
    Swimmer "Chordata" "Actinopterygii" "Tetraodontiformes" "Molidae" "Mola" "peixes-lua" 1.7 [0.20 0.84 0.72] 0 x 0.4 n [0.0 0.0] h [0.17 0.42 0.12] m [0.0 0.0 0.0] t [0.0 0.05] Dorsal(0.52), Pouch(0.30), Pectorals(0.10), Fluke(0.72, false);
    Swimmer "Chordata" "Actinopterygii" "Scorpaeniformes" "Scorpaenidae" "Pterois" "peixes-leão" 0.7 [0.24 0.31 0.60] 0 x 0.3 n [0.0 0.0] h [0.23 0.26 0.20] m [0.0 0.0 0.0] t [0.12 0.08] Quills(0.34), Pectorals(0.52), Fluke(0.24, false);
    Swimmer "Chordata" "Actinopterygii" "Siluriformes" "Pimelodidae" "Pimelodus" "bagres" 0.9 [0.31 0.25 0.82] 0 x 0.14 n [0.0 0.0] h [0.38 0.22 0.24] m [0.0 0.0 0.0] t [0.20 0.10] Antennae(0.42), Dorsal(0.17), Pectorals(0.20), Fluke(0.28, false);
    Swimmer "Chordata" "Actinopterygii" "Characiformes" "Serrasalmidae" "Pygocentrus" "piranhas" 0.6 [0.17 0.54 0.60] 0 x 0.3 n [-0.04 0.0] h [0.17 0.36 0.17] m [0.17 0.12 0.08] t [0.10 0.09] Fluke(0.32, false), Dorsal(0.12);
    Swimmer "Chordata" "Actinopterygii" "Beloniformes" "Exocoetidae" "Exocoetus" "peixes-voadores" 0.7 [0.17 0.19 0.84] 0 x 0.3 n [0.0 0.0] h [0.16 0.17 0.18] m [0.0 0.0 0.0] t [0.14 0.07] Wings(2, 0.52, 0.22), Fluke(0.32, false);
    Swimmer "Chordata" "Chondrichthyes" "Carcharhiniformes" "Sphyrnidae" "Sphyrna" "tubarões-martelo" 1.8 [0.30 0.30 1.12] 0 x 0.3 n [0.0 0.02] h [0.92 0.10 0.17] m [0.0 0.0 0.0] t [0.24 0.09] Dorsal(0.36), Pectorals(0.34), Fluke(0.56, false);
    Swimmer "Chordata" "Chondrichthyes" "Pristiformes" "Pristidae" "Pristis" "peixes-serra" 1.6 [0.40 0.18 1.06] 0 x 0.14 n [0.0 0.0] h [0.32 0.14 0.22] m [0.15 0.05 0.62] t [0.24 0.10] Quills(0.05), Dorsal(0.24), Pectorals(0.38), Fluke(0.36, false);
    Swimmer "Arthropoda" "Malacostraca" "Decapoda" "Nephropidae" "Homarus" "lagostas" 0.8 [0.28 0.24 0.90] 10 x 0.14 n [0.0 0.02] h [0.24 0.19 0.16] m [0.0 0.0 0.0] t [0.0 0.05] Bands(5), Pincers(0.44), Antennae(0.66), Fluke(0.42, true);
    Swimmer "Arthropoda" "Merostomata" "Xiphosurida" "Limulidae" "Limulus" "límulos" 0.8 [0.68 0.14 0.68] 10 x 0.08 n [0.0 -0.06] h [0.32 0.10 0.12] m [0.0 0.0 0.0] t [0.62 0.05] Dome(0.17), Quills(0.03);
    Swimmer "Mollusca" "Cephalopoda" "Nautilida" "Nautilidae" "Nautilus" "náutilos" 0.7 [0.25 0.54 0.58] 0 x 0.3 n [-0.12 0.06] h [0.22 0.22 0.17] m [0.0 0.0 0.0] t [0.0 0.05] Bands(6), Tentacles(9, 0.32), Dome(0.03);
    Swimmer "Mollusca" "Cephalopoda" "Myopsida" "Loliginidae" "Loligo" "lulas" 0.8 [0.20 0.20 0.84] 0 x 0.3 n [0.0 0.02] h [0.19 0.17 0.15] m [0.0 0.0 0.0] t [0.0 0.05] Tentacles(8, 0.54), Fluke(0.44, true);
    Swimmer "Mollusca" "Gastropoda" "Nudibranchia" "Chromodorididae" "Chromodoris" "nudibrânquios" 0.5 [0.31 0.13 0.84] 0 x 0.0 n [0.04 0.0] h [0.20 0.13 0.12] m [0.0 0.0 0.0] t [0.12 0.12] Horns(0.17, 0.05), Quills(0.13), Pectorals(0.10);
    Swimmer "Echinodermata" "Asteroidea" "Forcipulatida" "Asteriidae" "Asterias" "estrelas-do-mar" 0.6 [0.27 0.13 0.27] 0 x 0.02 n [0.0 -0.05] h [0.09 0.09 0.09] m [0.0 0.0 0.0] t [0.0 0.05] Star(5);
    Swimmer "Echinodermata" "Echinoidea" "Diadematoida" "Diadematidae" "Diadema" "ouriços-do-mar" 0.6 [0.36 0.31 0.36] 0 x 0.05 n [0.0 -0.05] h [0.09 0.09 0.09] m [0.0 0.0 0.0] t [0.0 0.05] Urchin;
    Swimmer "Echinodermata" "Ophiuroidea" "Amphilepidida" "Ophiotrichidae" "Ophiothrix" "ofiúros" 0.7 [0.19 0.09 0.19] 0 x 0.02 n [0.0 -0.03] h [0.07 0.07 0.07] m [0.0 0.0 0.0] t [0.0 0.05] Star(7), Quills(0.06);
    Swimmer "Chordata" "Aves" "Sphenisciformes" "Spheniscidae" "Spheniscus" "pinguins" 0.9 [0.35 0.60 0.32] 2 x 0.08 n [0.34 0.0] h [0.20 0.21 0.20] m [0.0 0.0 0.0] t [0.12 0.12] Bill(0.14, 0.03), Pectorals(0.23);
    Swimmer "Chordata" "Mammalia" "Carnivora" "Otariidae" "Otaria" "leões-marinhos" 1.6 [0.40 0.38 1.05] 0 x 0.12 n [0.30 0.06] h [0.24 0.23 0.24] m [0.17 0.14 0.10] t [0.12 0.10] Pectorals(0.38), Fluke(0.34, true), Mane(0.06), Whiskers;
    Swimmer "Chordata" "Reptilia" "Squamata" "Iguanidae" "Amblyrhynchus" "iguanas-marinhas" 1.0 [0.27 0.25 0.70] 4 x 0.12 n [0.06 0.04] h [0.23 0.21 0.18] m [0.0 0.0 0.0] t [0.88 0.13] Sail(0.13), Claws(0.08);
};

#[rustfmt::skip]
pub static GIANTS: &[Beast] = beasts! {
    Swimmer "Chordata" "Mammalia" "Cetacea" "Balaenopteridae" "Megaptera" "baleias-jubarte" 1.0 [0.40 0.40 1.10] 0 x 0.3 n [0.0 0.0] h [0.32 0.28 0.36] m [0.0 0.0 0.0] t [0.32 0.14] Pectorals(0.62), Fluke(0.66, true), Dorsal(0.07), Pouch(0.14);
    Swimmer "Chordata" "Mammalia" "Cetacea" "Balaenidae" "Eubalaena" "baleias-francas" 1.0 [0.54 0.50 1.05] 0 x 0.3 n [0.06 0.0] h [0.46 0.42 0.40] m [0.0 0.0 0.0] t [0.30 0.16] Pectorals(0.28), Fluke(0.70, true), Pouch(0.24), Quills(0.03);
    Swimmer "Chordata" "Mammalia" "Cetacea" "Delphinidae" "Orcinus" "orcas" 0.9 [0.40 0.42 1.05] 0 x 0.3 n [0.0 0.0] h [0.30 0.30 0.28] m [0.0 0.0 0.0] t [0.30 0.13] Dorsal(0.54), Pectorals(0.30), Fluke(0.50, true);
    Swimmer "Chordata" "Mammalia" "Cetacea" "Monodontidae" "Monodon" "narvais" 0.8 [0.36 0.36 1.00] 0 x 0.3 n [0.0 0.0] h [0.28 0.28 0.22] m [0.0 0.0 0.0] t [0.28 0.13] Bill(0.92, 0.0), Pectorals(0.18), Fluke(0.44, true);
    Swimmer "Chordata" "Mammalia" "Cetacea" "Hyperoodontidae" "Ziphius" "baleias-bicudas" 0.9 [0.34 0.38 1.12] 0 x 0.3 n [0.0 0.0] h [0.25 0.28 0.22] m [0.12 0.10 0.22] t [0.30 0.12] Dorsal(0.15), Pectorals(0.16), Fluke(0.50, true), Tusks(0.05);
    Swimmer "Chordata" "Mammalia" "Sirenia" "Trichechidae" "Trichechus" "peixes-boi" 0.7 [0.56 0.48 0.96] 0 x 0.2 n [-0.04 0.0] h [0.29 0.28 0.26] m [0.24 0.20 0.12] t [0.18 0.24] Fluke(0.40, true), Pectorals(0.18), Whiskers;
    Swimmer "Chordata" "Chondrichthyes" "Lamniformes" "Lamnidae" "Carcharodon" "tubarões-brancos" 0.8 [0.36 0.40 1.10] 0 x 0.3 n [0.0 0.0] h [0.28 0.28 0.32] m [0.0 0.0 0.0] t [0.24 0.10] Dorsal(0.34), Pectorals(0.38), Fluke(0.66, false);
    Swimmer "Chordata" "Chondrichthyes" "Lamniformes" "Cetorhinidae" "Cetorhinus" "tubarões-peregrinos" 1.0 [0.35 0.40 1.16] 0 x 0.3 n [0.0 0.0] h [0.35 0.40 0.24] m [0.12 0.10 0.17] t [0.24 0.10] Pouch(0.30), Dorsal(0.38), Pectorals(0.30), Fluke(0.64, false), Bands(4);
    Swimmer "Chordata" "Chondrichthyes" "Myliobatiformes" "Mobulidae" "Mobula" "raias-manta" 0.9 [0.46 0.17 0.72] 0 x 0.3 n [0.0 0.0] h [0.34 0.14 0.10] m [0.0 0.0 0.0] t [0.62 0.04] Wings(1, 0.86, 0.60), Raptors(0.17);
    Swimmer "Chordata" "Chondrichthyes" "Hexanchiformes" "Chlamydoselachidae" "Chlamydoselachus" "tubarões-cobra" 0.8 [0.20 0.25 1.65] 0 x 0.3 n [0.0 0.0] h [0.24 0.23 0.26] m [0.0 0.0 0.0] t [0.0 0.05] Chain(12, 0.10), Mane(0.05), Dorsal(0.08);
    Swimmer "Chordata" "Actinopterygii" "Lampriformes" "Regalecidae" "Regalecus" "regalecos" 0.9 [0.10 0.32 1.85] 0 x 0.3 n [0.0 0.0] h [0.11 0.27 0.17] m [0.0 0.0 0.0] t [0.0 0.05] Chain(16, 0.11), Sail(0.09), Crest(0.40);
    Swimmer "Mollusca" "Cephalopoda" "Oegopsida" "Cranchiidae" "Mesonychoteuthis" "lulas-colossais" 1.0 [0.42 0.42 0.88] 0 x 0.3 n [0.0 0.02] h [0.30 0.28 0.18] m [0.0 0.0 0.0] t [0.0 0.05] Tentacles(10, 0.72), Fluke(0.78, true);
    Swimmer "Cnidaria" "Scyphozoa" "Semaeostomeae" "Cyaneidae" "Cyanea" "águas-vivas-juba-de-leão" 0.8 [0.96 0.27 0.96] 0 x 0.75 n [0.0 -0.10] h [0.17 0.10 0.10] m [0.0 0.0 0.0] t [0.0 0.05] Dome(0.17), Tentacles(14, 0.90);
};

macro_rules! plants {
    ($($form:ident $class:literal $order:literal $family:literal $genus:literal $from:literal;)*) => {
        &[$((FloraForm::$form, Taxon { phylum: phylum_of(FloraForm::$form, $class), class: $class, order: $order, family: $family, genus: $genus, ancestor: $from, adaptation: "" })),*]
    };
}
const fn phylum_of(form: FloraForm, class: &str) -> &'static str {
    match (form, class.as_bytes()[0]) {
        (FloraForm::Fungus, b'P' | b'L' | b'S' | b'E') => "Ascomycota",
        (FloraForm::Fungus, _) => "Basidiomycota",
        _ => "Tracheophyta",
    }
}

#[rustfmt::skip]
pub static HERBS: &[(FloraForm, Taxon)] = plants! {
    Canopy "Magnoliopsida" "Sapindales" "Sapindaceae" "Acer" "bordos"; Canopy "Magnoliopsida" "Malvales" "Malvaceae" "Ceiba" "sumaúmas"; Canopy "Magnoliopsida" "Fabales" "Fabaceae" "Paubrasilia" "paus-brasil";
    Canopy "Magnoliopsida" "Lamiales" "Bignoniaceae" "Handroanthus" "ipês"; Canopy "Magnoliopsida" "Ericales" "Lecythidaceae" "Bertholletia" "castanheiras"; Canopy "Magnoliopsida" "Laurales" "Lauraceae" "Cinnamomum" "caneleiras";
    Canopy "Magnoliopsida" "Myrtales" "Myrtaceae" "Eucalyptus" "eucaliptos"; Canopy "Magnoliopsida" "Fagales" "Betulaceae" "Betula" "bétulas"; Canopy "Magnoliopsida" "Malpighiales" "Salicaceae" "Salix" "salgueiros"; Canopy "Magnoliopsida" "Lamiales" "Oleaceae" "Olea" "oliveiras";
    Spire "Pinopsida" "Pinales" "Pinaceae" "Larix" "lariços"; Spire "Pinopsida" "Pinales" "Pinaceae" "Cedrus" "cedros"; Spire "Pinopsida" "Cupressales" "Cupressaceae" "Sequoia" "sequoias"; Spire "Pinopsida" "Cupressales" "Cupressaceae" "Juniperus" "zimbros";
    Spire "Pinopsida" "Cupressales" "Taxaceae" "Taxus" "teixos"; Spire "Pinopsida" "Araucariales" "Podocarpaceae" "Podocarpus" "podocarpos"; Spire "Pinopsida" "Araucariales" "Araucariaceae" "Agathis" "kauris"; Spire "Magnoliopsida" "Fagales" "Casuarinaceae" "Casuarina" "casuarinas";
    Umbrella "Magnoliopsida" "Fabales" "Fabaceae" "Delonix" "flamboaiãs"; Umbrella "Magnoliopsida" "Fabales" "Fabaceae" "Albizia" "albízias"; Umbrella "Magnoliopsida" "Rosales" "Urticaceae" "Cecropia" "embaúbas"; Umbrella "Polypodiopsida" "Cyatheales" "Dicksoniaceae" "Dicksonia" "xaxins";
    Umbrella "Cycadopsida" "Cycadales" "Zamiaceae" "Encephalartos" "encefalartos"; Umbrella "Magnoliopsida" "Malvales" "Malvaceae" "Adansonia" "baobás";
    Rosette "Liliopsida" "Arecales" "Arecaceae" "Euterpe" "palmiteiros"; Rosette "Liliopsida" "Arecales" "Arecaceae" "Mauritia" "buritis"; Rosette "Liliopsida" "Asparagales" "Asparagaceae" "Agave" "agaves"; Rosette "Liliopsida" "Asparagales" "Asphodelaceae" "Aloe" "aloés";
    Rosette "Liliopsida" "Poales" "Bromeliaceae" "Puya" "puias"; Rosette "Liliopsida" "Zingiberales" "Strelitziaceae" "Ravenala" "árvores-do-viajante"; Rosette "Liliopsida" "Zingiberales" "Musaceae" "Musa" "bananeiras"; Rosette "Liliopsida" "Pandanales" "Pandanaceae" "Pandanus" "pândanos";
    Fungus "Agaricomycetes" "Agaricales" "Agaricaceae" "Macrolepiota" "guarda-sóis"; Fungus "Agaricomycetes" "Agaricales" "Psathyrellaceae" "Coprinopsis" "coprinos"; Fungus "Agaricomycetes" "Agaricales" "Omphalotaceae" "Omphalotus" "fungos-de-lanterna";
    Fungus "Agaricomycetes" "Cantharellales" "Hydnaceae" "Cantharellus" "cantarelos"; Fungus "Agaricomycetes" "Phallales" "Phallaceae" "Phallus" "véus-de-noiva"; Fungus "Agaricomycetes" "Geastrales" "Geastraceae" "Geastrum" "estrelas-da-terra";
    Fungus "Agaricomycetes" "Agaricales" "Lycoperdaceae" "Calvatia" "bufas-de-lobo"; Fungus "Agaricomycetes" "Polyporales" "Polyporaceae" "Ganoderma" "orelhas-de-pau"; Fungus "Agaricomycetes" "Russulales" "Russulaceae" "Lactarius" "lactários";
    Fungus "Agaricomycetes" "Gomphales" "Gomphaceae" "Ramaria" "fungos-coral"; Fungus "Tremellomycetes" "Tremellales" "Tremellaceae" "Tremella" "fungos-gelatina"; Fungus "Pezizomycetes" "Pezizales" "Sarcoscyphaceae" "Cookeina" "taças-de-fungo";
    Fungus "Pezizomycetes" "Pezizales" "Helvellaceae" "Helvella" "selas-de-elfo"; Fungus "Sordariomycetes" "Xylariales" "Xylariaceae" "Xylaria" "dedos-de-morto"; Fungus "Lecanoromycetes" "Lecanorales" "Parmeliaceae" "Usnea" "barbas-de-velho"; Fungus "Lecanoromycetes" "Peltigerales" "Lobariaceae" "Lobaria" "liquens-pulmão";
    Flower "Magnoliopsida" "Asterales" "Asteraceae" "Dahlia" "dálias"; Flower "Magnoliopsida" "Ranunculales" "Papaveraceae" "Papaver" "papoulas"; Flower "Magnoliopsida" "Ranunculales" "Ranunculaceae" "Aquilegia" "aquilégias"; Flower "Liliopsida" "Liliales" "Liliaceae" "Lilium" "lírios";
    Flower "Liliopsida" "Liliales" "Liliaceae" "Tulipa" "tulipas"; Flower "Liliopsida" "Asparagales" "Iridaceae" "Iris" "íris"; Flower "Magnoliopsida" "Caryophyllales" "Droseraceae" "Drosera" "orvalhinhas"; Flower "Magnoliopsida" "Caryophyllales" "Cactaceae" "Epiphyllum" "damas-da-noite";
    Flower "Magnoliopsida" "Malpighiales" "Passifloraceae" "Passiflora" "maracujás"; Flower "Magnoliopsida" "Malpighiales" "Rafflesiaceae" "Rafflesia" "raflésias"; Flower "Magnoliopsida" "Lamiales" "Lamiaceae" "Salvia" "sálvias"; Flower "Magnoliopsida" "Gentianales" "Gentianaceae" "Gentiana" "gencianas";
    Flower "Magnoliopsida" "Proteales" "Nelumbonaceae" "Nelumbo" "lótus"; Flower "Liliopsida" "Zingiberales" "Heliconiaceae" "Heliconia" "helicônias"; Flower "Liliopsida" "Alismatales" "Araceae" "Anthurium" "antúrios"; Flower "Magnoliopsida" "Malvales" "Malvaceae" "Hibiscus" "hibiscos";
};

fn beasts() -> impl Iterator<Item = &'static Beast> {
    BEASTS.iter().chain(GIANTS)
}
pub fn find(genus: &str) -> Option<&'static Beast> {
    beasts().find(|b| b.taxon.genus == genus)
}

/// One lineage in three keeps to the pools older universes use.
fn draw(id: u64, pool: &[Taxon]) -> Option<Taxon> {
    ((id >> 24) % 3 != 0).then(|| pool[((id >> 40) % pool.len() as u64) as usize])
}
pub fn fauna(body: BodyPlan, id: u64) -> Option<Taxon> {
    draw(id, &BEASTS.iter().filter(|b| b.body == body).map(|b| b.taxon).collect::<Vec<_>>())
}
pub fn giant(id: u64) -> Option<Taxon> {
    draw(id, &GIANTS.iter().map(|b| b.taxon).collect::<Vec<_>>())
}
pub fn flora(form: FloraForm, id: u64) -> Option<Taxon> {
    draw(id, &HERBS.iter().filter(|h| h.0 == form).map(|h| h.1).collect::<Vec<_>>())
}

/// Kinds of land and sea animal each biome of a planet holds.
pub fn land_niches(planet: u64) -> u8 {
    if super::formation::v14(planet) { 15 } else if super::formation::scenic(planet) { 5 } else { 3 }
}
pub fn sea_niches(planet: u64) -> u8 {
    if super::formation::v14(planet) { 14 } else { 4 }
}

/// Five builds of one animal: stout, tall, long, small-headed, slight.
const BUILDS: [[f32; 4]; 5] = [[1.10, 1.04, 0.96, 1.0], [0.96, 1.0, 1.0, 1.16], [0.92, 0.94, 1.14, 1.0], [1.04, 1.02, 1.04, 0.92], [0.86, 0.92, 1.0, 1.08]];

/// The animal in parts, nose towards +z, feet at zero.
pub fn build(s: &Shape, genome: &Genome, variant: u8, phase: f32) -> Vec<Part> {
    let [wide, tall, long, stilt] = BUILDS[usize::from(variant % 5)];
    let mut parts = Vec::new();
    let mut add = |center: [f32; 3], size: [f32; 3], material: u8, limb: bool| {
        parts.push(Part { center, size: size.map(|x| x.max(0.012)), material, limb });
    };
    let [w, h, l] = [s.torso[0] * wide, s.torso[1] * tall, s.torso[2] * long];
    let leg = s.leg * stilt;
    let y = leg + h * 0.5;
    let has = |f: &dyn Fn(&Gear) -> bool| s.gear.iter().any(f);
    let chain = s.gear.iter().find_map(|g| if let Chain(n, wave) = g { Some((*n, *wave)) } else { None });
    let jointed = matches!(genome.surface, super::animal_genome::SurfaceTex::Chitin);
    let upright = h > l;
    if let Some((n, wave)) = chain {
        for i in 0..n {
            let u = f32::from(i) / f32::from(n - 1);
            let bend = (phase - u * 7.0).sin() - (phase).sin() * (1.0 - u);
            let thin = if s.legs == 0 { 1.0 - (u - 0.35).abs() * 0.75 } else { 1.0 };
            add([bend * wave, y, l * (0.5 - u)], [w * thin, h * thin, l / f32::from(n) * 1.25], i % 2, i > 0);
        }
    } else {
        add([0.0, y, 0.0], [w, h, l], 0, false);
        if !jointed && s.legs > 0 && !upright {
            add([0.0, y + h * 0.03, l * 0.27], [w * 1.06, h * 0.94, l * 0.34], 0, false);
            add([0.0, y - h * 0.02, -l * 0.30], [w * 1.04, h * 0.92, l * 0.32], 0, false);
        } else if jointed {
            add([0.0, y - h * 0.05, -l * 0.62], [w * 0.92, h * 0.9, l * 0.42], 1, false);
        } else if s.legs == 0 && !upright {
            add([0.0, y, -l * 0.52], [w * 0.62, h * 0.62, l * 0.30], 0, false);
        }
    }
    // Neck and head.
    let [up, ahead] = s.neck;
    let [hw, hh, hl] = s.head;
    let root = [0.0, y + h * 0.20, l * 0.5 - 0.04];
    let head = [0.0, root[1] + up * tall, l * 0.5 + ahead + hl * 0.35];
    let steps = ((up.abs() + ahead.max(0.0)) / 0.16).ceil().clamp(1.0, 7.0) as u8;
    for i in 0..steps {
        let u = (f32::from(i) + 0.5) / f32::from(steps);
        let thick = hw * (1.0 - 0.25 * u);
        add([0.0, root[1] + (head[1] - root[1]) * u, root[2] + (head[2] - hl * 0.3 - root[2]) * u], [thick * 0.8, (up.abs() / f32::from(steps) + hh * 0.42).max(0.05), thick * 0.9], 0, false);
    }
    add(head, [hw, hh, hl], 0, false);
    if s.muzzle[2] > 0.0 {
        let [mw, mh, ml] = s.muzzle;
        add([0.0, head[1] - hh * 0.16, head[2] + (hl + ml) * 0.48], [mw, mh, ml], 1, false);
        add([0.0, head[1] - hh * 0.10, head[2] + hl * 0.48 + ml], [mw * 0.6, mh * 0.4, 0.03], 2, false);
    }
    let eye = (hw * 0.24).clamp(0.028, 0.07);
    for side in [-1.0, 1.0] {
        add([side * hw * 0.46, head[1] + hh * 0.16, head[2] + hl * 0.26], [eye; 3], 3, false);
    }
    // Legs: jointed ones fan out, the others stand under the body.
    let thigh = s.gear.iter().find_map(|g| if let Thighs(t) = g { Some(*t) } else { None });
    let pairs = (s.legs / 2).max(1);
    for i in 0..s.legs {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        let row = f32::from(i / 2);
        let hind = i / 2 == pairs - 1;
        let u = if pairs == 1 { 0.5 } else { row / f32::from(pairs - 1) };
        let step = (phase + if jointed || pairs > 2 { f32::from(i) * 1.3 } else if (i % 2 == 0) == (i / 2 == 0) { 0.0 } else { PI }).sin() * 0.06;
        if jointed || pairs > 2 {
            let z = l * (0.40 - 0.80 * u);
            let out = w * 0.5 + 0.06 + leg * 0.55;
            let rise = leg + h * 0.35;
            add([side * (w * 0.5 + (out - w * 0.5) * 0.5), rise * 0.9, z + step * 0.5], [out - w * 0.35, 0.05, 0.05], 1, true);
            add([side * out, rise * 0.45, z + step + (0.5 - u) * leg * 0.5], [0.045, rise * 0.9, 0.05], 2, true);
        } else {
            let z = if pairs == 1 { 0.0 } else if row == 0.0 { l * 0.33 } else { -l * 0.33 };
            let x = side * w * if s.legs == 2 { 0.24 } else { 0.34 };
            let sprawl = leg < 0.20 && s.torso[1] < s.torso[0];
            let x = if sprawl { side * (w * 0.5 + 0.05) } else { x };
            let fat = if s.legs == 2 { 0.055 + w * 0.08 } else { 0.06 + w * 0.20 };
            if let (true, Some(t)) = (hind, thigh) {
                add([side * (w * 0.5 + 0.02), leg + h * 0.20, z + 0.02], [w * 0.30, h * 0.55, t * 0.70], 0, true);
                add([side * (w * 0.5 + 0.03), leg * 0.55, z - t * 0.18 + step], [fat * 0.8, leg.max(0.10), fat], 0, true);
                add([side * (w * 0.5 + 0.03), 0.035, z + t * 0.12 + step], [fat, 0.07, t * 0.62], 1, true);
                continue;
            }
            add([x, leg * 0.75, z], [fat * 1.15, leg * 0.52, fat * 1.25], 0, true);
            add([x, leg * 0.30, z + step], [fat * 0.8, leg * 0.52, fat * 0.85], if s.legs == 2 { 2 } else { 0 }, true);
            add([x, 0.03, z + step + fat * 0.25], [fat, 0.06, fat * 1.5], 2, true);
        }
    }
    // Tail, in joints that hang or trail.
    let [tail, thick] = s.tail;
    let back = -l * 0.5 - if s.legs == 0 && chain.is_none() && !upright { l * 0.12 } else { 0.0 };
    if tail > 0.0 {
        let n = (tail / 0.18).ceil().clamp(1.0, 6.0);
        for i in 0..n as u8 {
            let u = (f32::from(i) + 0.5) / n;
            let sway = (phase - u * 3.0).sin() * 0.05 * u;
            // A curled tail for the upright ones, a drooping one for walkers.
            let drop = if upright && s.legs == 0 { h * 0.55 + u * 0.12 } else { (u * tail * 0.45).min(y - 0.05).max(0.0) * if leg > 0.20 { 1.0 } else { 0.25 } };
            add([sway, y - drop, back - u * tail], [thick * (1.0 - u * 0.4), thick * (1.1 - u * 0.4), tail / n * 1.2], u8::from(i % 2 == 1), false);
        }
    }
    let end = back - tail;
    let top = y + h * 0.5;
    let mut humps = 0.0;
    for gear in s.gear {
        match *gear {
            Trunk(len) => {
                let n = (len / 0.12).ceil();
                for i in 0..n as u8 {
                    let u = (f32::from(i) + 0.5) / n;
                    let sway = (phase * 0.7 + u * 2.0).sin() * 0.03 * u;
                    add([sway, head[1] - hh * 0.2 - u * len * 0.85, head[2] + hl * 0.5 + s.muzzle[2] + 0.05 + (u * PI).sin() * len * 0.14], [hw * (0.42 - u * 0.18), len / n * 1.15, hw * (0.42 - u * 0.18)], u8::from(i % 2 == 1), false);
                }
            }
            Tusks(len) => for side in [-1.0, 1.0] {
                add([side * hw * 0.34, head[1] - hh * 0.42, head[2] + hl * 0.45 + s.muzzle[2] * 0.6 + len * 0.4], [0.04 + len * 0.08, 0.05 + len * 0.10, len], 5, false);
            },
            Horns(len, spread) => for side in [-1.0, 1.0] {
                for (i, u) in [0.2, 0.55, 0.88].into_iter().enumerate() {
                    add([side * (hw * 0.30 + spread * u), head[1] + hh * 0.45 + len * u, head[2] - len * 0.35 * u * u], [0.055 - 0.012 * i as f32, len * 0.38, 0.055 - 0.012 * i as f32], 2, false);
                }
            },
            Antlers(len) => for side in [-1.0, 1.0] {
                add([side * (hw * 0.4 + len * 0.28), head[1] + hh * 0.5 + len * 0.12, head[2] - 0.05], [len * 0.62, 0.06, 0.07], 2, false);
                for (x, up) in [(0.24, 0.30), (0.44, 0.40), (0.62, 0.34)] {
                    add([side * (hw * 0.4 + len * x), head[1] + hh * 0.5 + len * (0.12 + up * 0.5), head[2] - 0.05], [0.07, len * up, 0.05], 2, false);
                }
            },
            NoseHorn(len) => {
                let z = head[2] + hl * 0.45 + s.muzzle[2];
                add([0.0, head[1] + hh * 0.12 + len * 0.30, z], [0.10, len * 0.62, 0.11], 2, false);
                add([0.0, head[1] + hh * 0.12 + len * 0.76, z + len * 0.10], [0.06, len * 0.48, 0.07], 2, false);
                add([0.0, head[1] + hh * 0.5 + len * 0.10, z - 0.20], [0.07, len * 0.34, 0.08], 2, false);
            }
            Ears(ew, eh) => for side in [-1.0, 1.0] {
                add([side * (hw * 0.42 + ew * 0.42), head[1] + hh * 0.30 + if eh > 0.3 { 0.0 } else { eh * 0.4 }, head[2] - hl * 0.30], [ew, eh, 0.05], 1, false);
            },
            Hump(rise) => {
                let z = if humps == 0.0 { l * 0.20 } else { -l * 0.18 };
                humps += 1.0;
                add([0.0, top + rise * 0.30, z], [w * 0.62, rise * 1.0, l * 0.30], 0, false);
                add([0.0, top + rise * 0.72, z], [w * 0.36, rise * 0.7, l * 0.17], 1, false);
            }
            Bands(n) => for i in 0..n {
                let u = (f32::from(i) + 0.5) / f32::from(n);
                if upright {
                    add([0.0, y + h * (u - 0.5), 0.0], [w * 1.16, h / f32::from(n) * 0.55, l * 1.16], 1, false);
                } else {
                    add([0.0, y + h * 0.08, l * (0.5 - u)], [w * 1.12, h * 1.02, l / f32::from(n) * 0.62], 1, false);
                }
            },
            Dome(rise) => if rise > 0.0 {
                add([0.0, top + rise * 0.15, -l * 0.04], [w * 1.10, h * 0.30 + rise * 0.5, l * 0.98], 1, false);
                add([0.0, top + rise * 0.65, -l * 0.06], [w * 0.80, rise * 0.8 + 0.02, l * 0.70], 1, false);
            } else {
                // The gaster of an ant, behind a waist.
                add([0.0, y + 0.03, -l * 1.05], [w * 1.7, h * 1.6, l * 1.1], 0, false);
            },
            Quills(len) => for i in 0..5_u8 {
                for side in [-1.0, 0.0, 1.0] {
                    let z = l * (0.38 - 0.19 * f32::from(i));
                    add([side * w * 0.36, top + len * if side == 0.0 { 0.45 } else { 0.25 }, z], [0.035, len.max(0.03), 0.04], 2, false);
                }
            },
            Mane(grow) => add([0.0, root[1] + up * tall * 0.4, root[2] + ahead * 0.3 - 0.02], [w * 0.62 + grow * 2.0, h * 0.62 + up.max(0.0) * 0.7 + grow * 2.0, l * 0.20 + grow], 1, false),
            Crest(rise) => for i in 0..3_u8 {
                let u = f32::from(i);
                add([0.0, head[1] + hh * 0.5 + rise * (0.5 - u * 0.10), head[2] - hl * (0.05 + u * 0.24)], [0.035, rise * (1.0 - u * 0.2), hl * 0.24], 1, false);
            },
            Sail(rise) => for i in 0..6_u8 {
                let u = (f32::from(i) + 0.5) / 6.0;
                let bend = chain.map_or(0.0, |(_, wave)| ((phase - u * 7.0).sin() - phase.sin() * (1.0 - u)) * wave);
                add([bend, top + rise * 0.4 * (u * PI).sin(), l * (0.46 - 0.92 * u)], [0.035, rise * (0.35 + (u * PI).sin()), l * 0.15], 1, i > 0 && chain.is_some());
            },
            Wings(sets, span, chord) => for set in 0..sets {
                let z = if sets == 1 { 0.02 } else { l * (0.16 - 0.26 * f32::from(set)) };
                let reach = span * if set == 0 { 1.0 } else { 0.78 };
                for side in [-1.0, 1.0] {
                    for i in 0..3_u8 {
                        let u = (f32::from(i) + 0.5) / 3.0;
                        let beat = (phase - u * 0.5 - f32::from(set) * 0.4).sin() * reach * 0.42 * u;
                        add([side * (w * 0.46 + reach * u), y + h * 0.26 + beat, z - u * 0.05], [reach * 0.36, 0.035, chord * (1.05 - u * 0.45)], if i == 1 { 0 } else { 1 }, true);
                    }
                }
            },
            Bill(len, droop) => {
                let z = head[2] + hl * 0.5;
                let wide = (hw * 0.42).max(0.03);
                add([0.0, head[1] - hh * 0.06, z + len * 0.30], [wide, hh * 0.34, len * 0.62], 2, false);
                add([0.0, head[1] - hh * 0.06 - droop * 0.5, z + len * 0.76], [wide * 0.7, hh * 0.24 + droop, len * 0.48], 2, false);
            }
            TailFan(len) => for i in 0..5_u8 {
                let a = (f32::from(i) - 2.0) * 0.38;
                add([a.sin() * len * 0.55, y + a.cos() * len * 0.42, end - len * 0.10], [len * 0.20, len * 0.80, 0.035], 1, false);
            },
            Antennae(len) => for side in [-1.0, 1.0] {
                let wave = (phase * 0.8 + side).sin() * 0.03;
                add([side * (hw * 0.28 + len * 0.16), head[1] + hh * 0.35 + len * 0.16, head[2] + hl * 0.40 + len * 0.18], [0.03, len * 0.36, 0.035], 1, false);
                add([side * (hw * 0.28 + len * 0.32) + wave, head[1] + hh * 0.35 + len * 0.34, head[2] + hl * 0.40 + len * 0.55], [0.025, 0.03, len * 0.56], 1, false);
            },
            Pincers(len) => for side in [-1.0, 1.0] {
                let z = head[2] + hl * 0.3;
                add([side * (w * 0.5 + len * 0.10), y, z + len * 0.10], [0.06, 0.06, len * 0.6], 1, true);
                for jaw in [-1.0, 1.0] {
                    add([side * (w * 0.5 + len * 0.10) + jaw * len * 0.13, y, z + len * 0.72], [len * 0.13, len * 0.26, len * 0.64], 0, true);
                }
            },
            Raptors(len) => for side in [-1.0, 1.0] {
                add([side * (hw * 0.5), head[1] - hh * 0.5 + len * 0.10, head[2] + hl * 0.3 + len * 0.20], [0.045, len * 0.62, 0.06], 0, true);
                add([side * (hw * 0.5), head[1] - hh * 0.5 + len * 0.10, head[2] + hl * 0.3 + len * 0.40], [0.035, len * 0.80, 0.045], 2, true);
            },
            Stinger(len) => {
                for (u, z, up) in [(0.0, 0.10, 0.08), (0.3, 0.26, 0.34), (0.6, 0.20, 0.66), (0.85, 0.0, 0.88)] {
                    add([0.0, y + len * up, -l * 0.55 - len * z], [0.08 - u * 0.03, len * 0.30, 0.09 - u * 0.03], u8::from(u > 0.5), false);
                }
                add([0.0, y + len * 0.86, -l * 0.55 + len * 0.18], [0.04, 0.05, len * 0.24], 2, false);
            }
            Thighs(_) | Chain(..) => {}
            Claws(len) => for side in [-1.0, 1.0] {
                add([side * w * 0.36, 0.035, l * 0.33 + len * 0.6 + 0.05], [0.09, 0.05, len], 5, true);
            },
            Dorsal(rise) => for i in 0..3_u8 {
                let u = f32::from(i);
                add([0.0, top + rise * (0.16 + u * 0.28), -l * (0.02 + u * 0.06)], [0.045, rise * 0.34, l * (0.26 - u * 0.07)], 1, false);
            },
            Fluke(size, flat) => {
                let sway = phase.sin() * 0.07;
                for side in [-1.0, 1.0] {
                    let far = side * size * 0.28;
                    let (center, dims) = if flat {
                        ([far, y + sway, end - 0.05 - size * 0.10], [size * 0.52, 0.04, size * 0.30])
                    } else {
                        ([sway, y + far, end - 0.04 - size * 0.12], [0.04, size * 0.52, size * 0.24])
                    };
                    add(center, dims, 1, true);
                }
            }
            Pectorals(span) => for side in [-1.0, 1.0] {
                let beat = (phase * 0.8).sin() * span * 0.16;
                add([side * (w * 0.5 + span * 0.30), y - h * 0.18 + beat * 0.5, l * 0.18], [span * 0.62, 0.045, span * 0.46], 1, true);
                add([side * (w * 0.5 + span * 0.75), y - h * 0.22 + beat, l * 0.12], [span * 0.42, 0.035, span * 0.30], 1, true);
            },
            Tentacles(n, len) => for i in 0..n {
                let a = f32::from(i) / f32::from(n) * TAU + 0.3;
                // A medusa hangs them below, the others hold them ahead.
                let hangs = s.torso[0] == s.torso[2];
                for k in 0..4_u8 {
                    let u = (f32::from(k) + 0.5) / 4.0;
                    let wave = (phase - u * 3.0 + f32::from(i)).sin() * 0.05 * u;
                    let center = if hangs {
                        [a.cos() * w * 0.36 + wave, y - h * 0.4 - u * len * 0.78, a.sin() * l * 0.36 + wave]
                    } else {
                        [a.cos() * (hw * 0.4 + u * len * 0.18) + wave, head[1] + a.sin() * (hh * 0.4 + u * len * 0.18), head[2] + hl * 0.4 + u * len * 0.9]
                    };
                    let size = if hangs { [0.05, len * 0.24, 0.05] } else { [0.05, 0.05, len * 0.26] };
                    add(center, size, u8::from(k % 2 == 1), true);
                }
            },
            Star(n) => for i in 0..n {
                let a = f32::from(i) / f32::from(n) * TAU + PI * 0.5;
                for k in 0..4_u8 {
                    let u = (f32::from(k) + 1.0) / 4.0;
                    let wave = (phase + f32::from(i) * 2.0 - u * 2.0).sin() * 0.03 * u;
                    let r = w * 0.4 + 0.44 * u;
                    add([a.cos() * r, y + wave, a.sin() * r], [w * (0.72 - u * 0.44), h * (0.95 - u * 0.35), w * (0.72 - u * 0.44)], u8::from(k % 2 == 0), true);
                }
            },
            Urchin => for i in 0..26_u8 {
                let k = f32::from(i);
                let (up, a) = (1.0 - k / 26.0 * 1.25, k * 2.4);
                let flat = (1.0 - up * up).max(0.0).sqrt();
                let d = [a.cos() * flat, up, a.sin() * flat];
                for u in [0.55, 0.85, 1.15] {
                    add([d[0] * w * u, y + d[1] * h * u, d[2] * w * u], [0.035, 0.07, 0.035], 2, false);
                }
            },
            Whiskers => for side in [-1.0, 1.0] {
                add([side * (hw * 0.5 + 0.05), head[1] - hh * 0.14, head[2] + hl * 0.5 + s.muzzle[2] * 0.6], [0.14, 0.014, 0.014], 5, false);
            },
            Pouch(deep) => add([0.0, head[1] - hh * 0.45 - deep * 0.3, head[2] - hl * 0.05], [hw * 0.72, deep, hl * 0.9], 5, false),
        }
    }
    debug_assert!(!has(&|g| matches!(g, Bands(0) | Chain(0 | 1, _))));
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{core::seed::mix64, universe::{animal_genome::compose, biome::Biome, species, taxonomy}};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn every_beast_is_unique_and_has_five_builds_of_its_own() {
        let mut genera = HashSet::new();
        let mut shapes: Vec<(&str, Vec<[i32; 6]>)> = Vec::new();
        for b in beasts() {
            assert!(genera.insert(b.taxon.genus), "{} twice", b.taxon.genus);
            let g = compose(&b.taxon, 7);
            assert_eq!(g.legs, b.shape.legs);
            let builds: Vec<_> = (0..5).map(|v| build(&b.shape, &g, v, 0.0)).collect();
            for v in 0..5 {
                assert!(builds[..v].iter().all(|o| *o != builds[v]), "{}", b.taxon.genus);
                let moved = build(&b.shape, &g, v as u8, 1.3);
                assert_eq!(moved.len(), builds[v].len());
                assert!(moved.iter().all(|p| p.center.iter().chain(&p.size).all(|x| x.is_finite() && x.abs() < 3.5)), "{}", b.taxon.genus);
                let low = builds[v].iter().map(|p| p.center[1] - p.size[1] * 0.5).fold(9.0, f32::min);
                assert!(low > -0.12, "{} sinks {low}", b.taxon.genus);
            }
            let sig: Vec<_> = builds[0].iter().map(|p| std::array::from_fn(|i| ((if i < 3 { p.center[i] } else { p.size[i - 3] }) * 20.0) as i32)).collect();
            assert!(shapes.iter().all(|(_, o)| *o != sig), "{} has a twin", b.taxon.genus);
            shapes.push((b.taxon.genus, sig));
        }
        let plants: HashSet<_> = HERBS.iter().map(|h| h.1.genus).collect();
        assert_eq!(plants.len(), HERBS.len());
    }

    /// The tripling asked for, counted on the same biomes with the same draw.
    #[test]
    fn v14_worlds_hold_three_times_the_life_of_v13() {
        let count = |mark: u64| {
            let (mut per_biome, mut all, mut n) = (0, HashSet::new(), 0);
            for k in 0..60_u64 {
                let planet = mark << 48 | mix64(k) >> 16;
                for id in [140, 142, 149, 158, 160] {
                    let Some(biome) = Biome::from_surface_id(id) else { continue };
                    let mut here = HashSet::new();
                    here.extend((0..land_niches(planet)).map(|i| species::fauna(planet, biome, i).taxon.genus));
                    here.extend((0..sea_niches(planet)).map(|i| species::aquatic(planet, biome, i).taxon.genus));
                    per_biome += here.len();
                    n += 1;
                    all.extend(here);
                }
            }
            (per_biome as f64 / f64::from(n), all.len())
        };
        let (old, new) = (count(0xA37D), count(0xA37E));
        eprintln!("genera por bioma {:.1} -> {:.1}; no universo {} -> {}", old.0, new.0, old.1, new.1);
        assert!(new.0 >= old.0 * 3.0 && new.1 >= old.1 * 2, "{old:?} {new:?}");
    }

    #[test]
    fn older_planets_keep_their_species() {
        let mut met = HashMap::new();
        for k in 0..200_u64 {
            let planet = 0xA37D << 48 | mix64(k) >> 16;
            let biome = Biome::from_surface_id(140).unwrap();
            for n in 0..5 {
                let f = species::fauna(planet, biome, n);
                assert!(find(f.taxon.genus).is_none());
                *met.entry(f.taxon.genus).or_insert(0) += 1;
            }
        }
        assert!(met.len() > 20 && land_niches(0xA37D << 48) == 5 && sea_niches(0xA37D << 48) == 4);
        assert!(taxonomy::fauna(BodyPlan::Grazer, 3).genus != "Elephas");
    }
}
