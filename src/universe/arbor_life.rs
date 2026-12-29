//! What each v14 tree lineage stands and gives: air pressure, radiation, when
//! it flowers and fruits, its petals, sap and wood. Same order as `ARBORS`.
use super::{arbor::{Place, ARBORS}, climate_v10, star_system::StarKind};
use crate::core::seed::{mix64, unit_float};
use glam::DVec3;

/// Quarter of the local year in which it flowers; it fruits in the next one.
/// `Dry` flowers in the dry half where there are only two seasons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bloom {
    Spring,
    Summer,
    Autumn,
    Winter,
    Dry,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Petal {
    White,
    Gold,
    Violet,
    Blue,
    Green,
    Rose,
    Red,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sap {
    Water,
    Syrup,
    Latex,
    Resin,
    /// Glows in the dark.
    Light,
}
use {Bloom::*, Petal::*, Sap::*};

pub struct Life {
    /// Surface pressure it stands, atm.
    pub atm: (f64, f64),
    /// Strongest radiation it stands, mSv/h.
    pub dose: f64,
    pub bloom: Bloom,
    pub petal: Petal,
    pub sap: Sap,
}
const fn l(low: f64, high: f64, dose: f64, bloom: Bloom, petal: Petal, sap: Sap) -> Life {
    Life { atm: (low, high), dose, bloom, petal, sap }
}

#[rustfmt::skip]
pub static LIVES: [Life; 72] = [
    l(0.4, 3.0, 0.5, Spring, White, Syrup), // Escada-do-céu
    l(0.1, 6.0, 1.5, Summer, Gold, Water), // Parafuso-anão
    l(0.2, 2.0, 1.0, Dry, Gold, Resin), // Caracol-dourado
    l(0.5, 5.0, 0.8, Autumn, Violet, Light), // Farol-em-caracol
    l(0.05, 1.5, 2.0, Spring, Blue, Resin), // Broca-de-gelo
    l(0.5, 9.0, 0.5, Spring, Green, Syrup), // Moinho-de-folhas
    l(0.4, 3.0, 0.4, Spring, Rose, Syrup), // Arco-portal
    l(0.6, 5.0, 0.4, Summer, White, Latex), // Ponte-chorona
    l(0.1, 3.0, 1.8, Dry, Red, Latex), // Cobra-de-pau
    l(0.5, 6.0, 0.9, Autumn, Violet, Light), // Arco-de-lanternas
    l(0.03, 1.2, 2.5, Spring, Blue, Water), // Costela-de-neve
    l(0.3, 8.0, 1.6, Summer, Red, Resin), // Arco-de-brasa
    l(0.5, 4.0, 0.4, Summer, White, Water), // Cálice-da-chuva
    l(0.4, 2.5, 0.5, Autumn, Rose, Syrup), // Taça-real
    l(0.1, 7.0, 1.2, Spring, Gold, Water), // Tigela-do-campo
    l(0.2, 3.0, 2.0, Summer, Gold, Latex), // Prato-solar
    l(0.05, 1.4, 1.8, Spring, White, Water), // Copo-de-geada
    l(0.6, 6.0, 0.9, Winter, Violet, Light), // Lamparina-viva
    l(0.5, 4.0, 0.4, Spring, White, Latex), // Cesto-oco
    l(0.3, 6.0, 0.7, Summer, Rose, Syrup), // Balaio
    l(0.2, 12.0, 3.0, Dry, Red, Resin), // Grade-de-ferro
    l(0.05, 1.3, 2.0, Winter, White, Water), // Renda-branca
    l(0.6, 3.0, 0.4, Spring, Green, Resin), // Torre-de-vime
    l(0.7, 7.0, 1.0, Autumn, Blue, Light), // Gaiola-fantasma
    l(0.3, 4.0, 1.0, Dry, White, Water), // Barriga-d'água
    l(0.1, 5.0, 2.2, Dry, Red, Water), // Pote-de-barro
    l(0.05, 1.5, 1.8, Summer, Blue, Water), // Garrafa-de-neve
    l(0.4, 3.0, 0.6, Spring, Rose, Syrup), // Odre-gigante
    l(0.5, 6.0, 0.5, Summer, Green, Latex), // Moringa-verde
    l(0.4, 8.0, 1.1, Autumn, Gold, Light), // Bojo-luminoso
    l(0.5, 14.0, 0.6, Spring, White, Syrup), // Leque-do-vento
    l(0.4, 3.0, 0.5, Summer, Violet, Latex), // Pavão-verde
    l(0.15, 3.0, 2.0, Dry, Gold, Water), // Leque-da-areia
    l(0.04, 1.2, 2.4, Winter, Blue, Resin), // Leque-de-cristal
    l(0.4, 3.0, 0.5, Spring, Rose, Syrup), // Mão-aberta
    l(0.4, 9.0, 1.0, Autumn, Violet, Light), // Cauda-de-vésper
    l(0.1, 3.0, 2.4, Dry, Rose, Latex), // Castiçal-seco
    l(0.3, 5.0, 0.7, Summer, White, Syrup), // Sete-braços
    l(0.2, 9.0, 1.8, Dry, Red, Resin), // Tridente
    l(0.04, 1.4, 2.0, Winter, White, Resin), // Garfo-de-gelo
    l(0.4, 7.0, 1.2, Autumn, Blue, Light), // Lustre-vivo
    l(0.6, 16.0, 0.6, Spring, Gold, Water), // Órgão-de-tubos
    l(0.4, 3.0, 0.5, Spring, Rose, Syrup), // Coroa-anelar
    l(0.5, 2.5, 0.4, Summer, White, Syrup), // Anel-duplo
    l(0.2, 6.0, 1.2, Spring, Gold, Water), // Rosca-do-campo
    l(0.3, 5.0, 1.4, Winter, Blue, Light), // Halo-lunar
    l(0.04, 1.3, 2.0, Winter, White, Water), // Anel-de-geada
    l(0.2, 8.0, 2.2, Dry, Red, Resin), // Roda-de-fogo
    l(0.3, 4.0, 0.7, Spring, White, Latex), // Bifurcada
    l(0.15, 5.0, 2.0, Dry, Rose, Resin), // Coral-do-seco
    l(0.3, 10.0, 2.8, Autumn, Violet, Resin), // Raio-petrificado
    l(0.6, 7.0, 1.0, Summer, Blue, Light), // Neurônio
    l(0.04, 1.5, 2.2, Winter, White, Water), // Galhada
    l(0.2, 5.0, 1.2, Spring, Gold, Syrup), // Chifre-do-prado
    l(0.6, 5.0, 0.4, Summer, White, Latex), // Cortina-verde
    l(0.3, 4.0, 0.7, Summer, Gold, Water), // Tenda
    l(0.15, 4.0, 2.0, Dry, Red, Latex), // Sombreiro
    l(0.05, 1.5, 1.8, Winter, Blue, Water), // Beiral-de-gelo
    l(0.8, 12.0, 0.9, Autumn, Violet, Light), // Água-viva-de-pau
    l(0.4, 4.0, 0.8, Autumn, Rose, Syrup), // Manto-roxo
    l(0.3, 3.0, 0.8, Spring, Green, Resin), // Estrela-pinheiro
    l(0.3, 9.0, 1.4, Summer, White, Syrup), // Quina-larga
    l(0.5, 4.0, 0.5, Summer, Gold, Syrup), // Caramboleira-brava
    l(0.2, 9.0, 2.4, Dry, Red, Resin), // Nadadeira-de-fogo
    l(0.03, 1.4, 2.6, Winter, Blue, Resin), // Flecha-de-gelo
    l(0.3, 6.0, 1.3, Autumn, Gold, Light), // Estrela-guia
    l(0.6, 5.0, 0.4, Summer, White, Water), // Pernalta-do-brejo
    l(0.4, 3.0, 0.5, Spring, Rose, Latex), // Tripé
    l(0.15, 6.0, 2.2, Dry, Gold, Resin), // Aranha-tostada
    l(0.05, 1.4, 2.0, Winter, White, Water), // Aranha-do-inverno
    l(0.4, 5.0, 0.8, Autumn, Red, Syrup), // Caminhante
    l(0.6, 8.0, 1.0, Autumn, Violet, Light), // Lampião-de-pernas
];

impl Petal {
    pub const fn color(self) -> [f32; 3] {
        match self {
            White => [0.96, 0.95, 0.90],
            Gold => [0.98, 0.80, 0.22],
            Violet => [0.66, 0.42, 0.92],
            Blue => [0.44, 0.68, 0.98],
            Green => [0.66, 0.90, 0.40],
            Rose => [0.97, 0.58, 0.74],
            Red => [0.92, 0.24, 0.20],
        }
    }
}

/// What planet `seed` offers a tree.
pub fn place(seed: u64, kelvin: f64, damp: bool) -> Place {
    let context = super::planet_context::get(seed);
    let atm = super::planet::Planet::atmosphere_from_seed(seed).surface_pressure_pa / 101_325.0;
    // The star's rays, thinned by the air above.
    let star = match context.map(|c| c.star) {
        Some(StarKind::BlueWhite) => 0.9,
        Some(StarKind::RedDwarf) => 0.5,
        _ => 0.2,
    };
    let hot = super::planet_class::class_of(seed).biomes.iter().any(|b| {
        super::biome::Biome::from_surface_id(*b).is_some_and(|b| b.class() == super::biome::BiomeClass::RadiationWorld)
    });
    Place { kelvin, gravity: context.map_or(1.0, |c| c.gravity_g), damp, atm, dose: star / (1.0 + atm * 2.0) + if hot { 2.0 } else { 0.0 } }
}

/// Would a sapling of lineage `id` grow here? Whoever plants it also waters it.
pub fn thrives(id: usize, seed: u64) -> bool {
    if super::demiurge::plant(seed, id).is_some() {
        return true;
    }
    let kelvin = super::planet::Planet::atmosphere_from_seed(seed).surface_temperature_k;
    [false, true].into_iter().any(|damp| super::arbor::lives(id, place(seed, kelvin, damp)))
}

/// Its two leaf colours under the star of planet `seed`.
pub fn leaves(id: usize, seed: u64) -> [u8; 2] {
    if let Some(made) = super::demiurge::plant(seed, id) {
        return [made.leaf, ARBORS[id].leaves[1]];
    }
    let star = super::planet_context::get(seed).map(|c| c.star);
    ARBORS[id].leaves.map(|leaf| star.map_or(leaf, |s| super::plant_genome::star_leaf(leaf, s, mix64(seed ^ u64::from(leaf)))))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Leaf,
    Flower,
    Fruit,
}

/// What lineage `id` is doing here on game day `day`. Worlds without seasons
/// still have a year: each lineage keeps its own calendar there.
pub fn stage(id: usize, seed: u64, dir: DVec3, day: f64) -> Stage {
    let year = (day / climate_v10::year_days(seed)).rem_euclid(1.0);
    let life = &LIVES[id];
    let start = match (climate_v10::seasons(seed), life.bloom) {
        (0, _) => unit_float(mix64(seed ^ id as u64 ^ 0x424c_4f4f)),
        (2, Dry) => 0.5,
        (2, b) => b as u8 as f64 * 0.125,
        (_, b) => {
            let quarter = if b == Dry { 1 } else { b as u8 };
            // The south has its spring when the north has its autumn.
            f64::from(quarter) * 0.25 + if climate_v10::latitude(seed, dir) >= 0.0 { 0.0 } else { 0.5 }
        }
    };
    match (year - start).rem_euclid(1.0) {
        t if t < 0.25 => Stage::Flower,
        t if t < 0.5 => Stage::Fruit,
        _ => Stage::Leaf,
    }
}

/// The lineage whose stand covers `p`, for the ground guide and for saplings.
pub fn standing(generator: &super::planet::PlanetGenerator, radius: f64, p: DVec3) -> Option<usize> {
    let seed = generator.seed();
    if !super::formation::v14(seed) {
        return None;
    }
    let kelvin = super::planet::Planet::air_at(seed, p).surface_temperature_k;
    // 1: a tree that keeps to its stand.
    super::arbor::at(seed, kelvin, super::ecology::community(generator, radius, p).kind.is_damp(), p, 1)
}

/// The lineage a wild log or leaf at `p` came from.
/// shortcut: a stray from another stand counts as an ordinary tree, store the lineage in the voxel if that matters.
pub fn owner(generator: &super::planet::PlanetGenerator, radius: f64, p: DVec3, voxel: crate::voxel::block::Voxel) -> Option<usize> {
    let id = standing(generator, radius, p)?;
    let kind = &ARBORS[id];
    let same = if voxel.id == super::vegetation::BARK {
        voxel.state_data == kind.bark
    } else {
        kind.leaves.contains(&voxel.state_data) || leaves(id, generator.seed()).contains(&voxel.state_data)
    };
    same.then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lineage_has_sane_ranges_and_a_full_calendar() {
        for (id, life) in LIVES.iter().enumerate() {
            assert!(life.atm.0 > 0.0 && life.atm.0 * 5.0 <= life.atm.1 && life.dose > 0.0, "{}", ARBORS[id].name);
            assert_eq!(ARBORS[id].glows, life.sap == Light, "{}", ARBORS[id].name);
            for seed in [3_u64, 44, 0xA37E << 48 | 9, 0xA37E << 48 | 77] {
                let year = climate_v10::year_days(seed);
                let days = |s| (0..400).filter(|k| stage(id, seed, DVec3::Y, f64::from(*k) / 400.0 * year) == s).count();
                assert!((95..=105).contains(&days(Stage::Flower)) && (95..=105).contains(&days(Stage::Fruit)));
            }
        }
        // Opposite hemispheres flower half a year apart.
        let seed = (0..999).map(|k| 0xA37E << 48 | k).find(|s| climate_v10::seasons(*s) == 4).unwrap();
        let north = climate_v10::pole(seed);
        let day = climate_v10::year_days(seed) * 0.05;
        assert_eq!((stage(0, seed, north, day), stage(0, seed, -north, day)), (Stage::Flower, Stage::Leaf));
    }
}
