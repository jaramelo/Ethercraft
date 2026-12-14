//! The 40 legacy classes plus gas/sub-Neptune and bare hot-rock descriptors.
//! V2 seeds carry a formation-derived class; legacy seeds retain their mapping.
//! `biomes` holds the specification's biomes; ids 160..=268 were added for
//! them, and older ids are reused only where the meaning is the same.
use super::biome::Biome;
use crate::core::seed::mix64;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanetClass {
    pub id: u8,
    pub name: &'static str,
    pub min_c: f64,
    pub max_c: f64,
    pub min_atm: f64,
    pub max_atm: f64,
    pub biomes: &'static [u16],
}

const fn c(
    id: u8,
    name: &'static str,
    t: (f64, f64),
    p: (f64, f64),
    biomes: &'static [u16],
) -> PlanetClass {
    PlanetClass {
        id,
        name,
        min_c: t.0,
        max_c: t.1,
        min_atm: p.0,
        max_atm: p.1,
        biomes,
    }
}

pub static CLASSES: [PlanetClass; 60] = [
    c(
        1,
        "Terrestre",
        (-15.0, 35.0),
        (0.8, 1.2),
        &[160, 161, 162, 163],
    ),
    c(
        2,
        "Aquaplaneta",
        (5.0, 28.0),
        (1.0, 2.5),
        &[164, 124, 165, 51],
    ),
    c(
        3,
        "Floresta Super-Habitável",
        (18.0, 32.0),
        (1.1, 1.5),
        &[166, 161, 167, 168],
    ),
    c(
        4,
        "Savana Árida",
        (25.0, 55.0),
        (0.6, 0.9),
        &[169, 170, 171, 172],
    ),
    c(
        5,
        "Núcleo Criogênico",
        (-210.0, -150.0),
        (5.0, 12.0),
        &[173, 174, 175, 176],
    ),
    c(
        6,
        "Lua de Tundra de Amônia",
        (-120.0, -70.0),
        (0.3, 0.7),
        &[143, 177, 178, 179],
    ),
    c(
        7,
        "Ermo de Nitrogênio",
        (-230.0, -180.0),
        (0.01, 0.05),
        &[70, 31, 180],
    ),
    c(
        8,
        "Lua Oceânica Subglacial",
        (-90.0, -30.0),
        (0.0, 0.0),
        &[181, 182, 52],
    ),
    c(
        9,
        "Mundo de Magma",
        (600.0, 1300.0),
        (0.1, 0.4),
        &[60, 183, 184, 185],
    ),
    c(
        10,
        "Mundo de Fumarolas",
        (120.0, 350.0),
        (1.5, 3.0),
        &[186, 187, 188, 189],
    ),
    c(
        11,
        "Bacia Ácida",
        (30.0, 90.0),
        (2.0, 4.5),
        &[190, 191, 192],
    ),
    c(
        12,
        "Mundo Venusiano Corrosivo",
        (400.0, 480.0),
        (80.0, 95.0),
        &[100, 193, 194],
    ),
    c(
        13,
        "Lua Anortosítica",
        (-160.0, 120.0),
        (0.0, 0.0),
        &[195, 196, 197],
    ),
    c(
        14,
        "Asteroide Ferro-Níquel",
        (-180.0, 40.0),
        (0.0, 0.0),
        &[198, 199, 200],
    ),
    c(
        15,
        "Planetoide de Poeira",
        (-80.0, 60.0),
        (0.02, 0.08),
        &[201, 92, 202],
    ),
    c(
        16,
        "Mundo de Crateras Radioativas",
        (-40.0, 80.0),
        (0.1, 0.5),
        &[203, 204, 205],
    ),
    c(
        17,
        "Planeta de Quartzo Prismático",
        (10.0, 45.0),
        (1.0, 1.4),
        &[206, 207, 208],
    ),
    c(
        18,
        "Mundo de Silício Púrpura",
        (0.0, 30.0),
        (0.9, 1.2),
        &[209, 210, 111],
    ),
    c(
        19,
        "Titã de Grafite",
        (50.0, 150.0),
        (3.0, 6.0),
        &[211, 212, 213],
    ),
    c(
        20,
        "Asteroide de Bismuto",
        (-100.0, 20.0),
        (0.0, 0.0),
        &[214, 215, 216],
    ),
    c(
        21,
        "Análogo de Titã",
        (-180.0, -140.0),
        (1.4, 1.6),
        &[217, 30, 218],
    ),
    c(
        22,
        "Mundo de Crepúsculo Eterno",
        (-50.0, 80.0),
        (0.9, 1.3),
        &[219, 220, 221],
    ),
    c(
        23,
        "Pântano de Cloro",
        (20.0, 40.0),
        (2.2, 3.1),
        &[222, 223, 224],
    ),
    c(
        24,
        "Abissal de Manganês",
        (2.0, 15.0),
        (200.0, 260.0),
        &[225, 51, 226],
    ),
    c(
        25,
        "Planeta de Fluorita",
        (15.0, 35.0),
        (1.1, 1.8),
        &[227, 228, 229],
    ),
    c(
        26,
        "Crosta de Metais Pesados",
        (100.0, 300.0),
        (0.5, 1.0),
        &[230, 231, 232],
    ),
    c(
        27,
        "Mundo de Zeólita",
        (18.0, 25.0),
        (1.0, 1.0),
        &[233, 234, 235],
    ),
    c(
        28,
        "Ermos de Obsidiana",
        (40.0, 110.0),
        (0.4, 0.8),
        &[236, 237, 238],
    ),
    c(
        29,
        "Carste de Fósforo",
        (10.0, 28.0),
        (1.2, 1.5),
        &[239, 240, 241],
    ),
    c(
        30,
        "Oceano de Pedra-Pomes",
        (20.0, 35.0),
        (1.0, 1.3),
        &[242, 165, 243],
    ),
    c(
        31,
        "Planetoide de Tório",
        (-30.0, 70.0),
        (0.05, 0.05),
        &[244, 245, 246],
    ),
    c(
        32,
        "Salinas de Bórax",
        (35.0, 65.0),
        (0.3, 0.7),
        &[247, 248, 249],
    ),
    c(
        33,
        "Mundo de Serpentina",
        (15.0, 40.0),
        (1.1, 1.4),
        &[250, 251, 252],
    ),
    c(
        34,
        "Mundo de Yardangs",
        (10.0, 50.0),
        (0.1, 0.3),
        &[253, 95, 254],
    ),
    c(
        35,
        "Deserto de Kieserita",
        (40.0, 75.0),
        (0.8, 1.1),
        &[97, 96, 255],
    ),
    c(
        36,
        "Mundo de Xisto Azul",
        (5.0, 20.0),
        (1.5, 2.0),
        &[256, 257, 258],
    ),
    c(
        37,
        "Mundo de Fulereno",
        (30.0, 60.0),
        (1.0, 1.5),
        &[259, 260, 36],
    ),
    c(
        38,
        "Anã de Formaldeído",
        (-170.0, -130.0),
        (0.01, 0.01),
        &[261, 262, 263],
    ),
    c(
        39,
        "Mundo de Electrum",
        (20.0, 40.0),
        (1.0, 1.0),
        &[264, 265, 245],
    ),
    c(
        40,
        "Soerguimento do Manto",
        (50.0, 120.0),
        (2.5, 4.0),
        &[266, 267, 268],
    ),
    c(
        41,
        "Gigante Gasoso · órbita apenas",
        (-230.0, 1800.0),
        (100.0, 1000.0),
        &[173, 174, 175],
    ),
    c(
        42,
        "Sub-Netuno · sem superfície acessível",
        (-220.0, 1200.0),
        (100.0, 500.0),
        &[173, 174, 175],
    ),
    c(
        43,
        "Rochoso Abrasado",
        (-100.0, 1000.0),
        (0.0, 0.0),
        &[195, 196, 197],
    ),
    // Archetypes 44..=60 complete the specification's table. They reuse
    // catalog biomes as anchors: `curated_palette` widens each of them to the
    // 40 macro-biomes the archetype actually supports.
    c(
        44,
        "Selva Primitiva",
        (20.0, 36.0),
        (1.1, 1.5),
        &[161, 167, 241, 254],
    ),
    c(
        45,
        "Deserto Hiperárido",
        (40.0, 72.0),
        (0.4, 1.0),
        &[162, 172, 213, 253],
    ),
    c(
        46,
        "Floresta Temperada",
        (0.0, 22.0),
        (0.9, 1.3),
        &[160, 168, 208, 252],
    ),
    c(
        47,
        "Tundra e Permafrost",
        (-45.0, 6.0),
        (0.7, 1.1),
        &[179, 220, 177, 256],
    ),
    c(
        48,
        "Savana Tropical",
        (24.0, 46.0),
        (0.7, 1.1),
        &[169, 170, 249, 238],
    ),
    c(
        49,
        "Pantanal e Manguezais",
        (16.0, 34.0),
        (1.0, 1.4),
        &[192, 233, 222, 240],
    ),
    c(
        50,
        "Alpino de Orogênese",
        (-28.0, 12.0),
        (0.5, 0.9),
        &[245, 251, 257, 220],
    ),
    c(
        51,
        "Onírico Bioluminescente",
        (12.0, 28.0),
        (1.0, 1.3),
        &[229, 241, 206, 210],
    ),
    c(
        52,
        "Colônia Arrasada",
        (-8.0, 48.0),
        (0.7, 1.3),
        &[216, 197, 205, 244],
    ),
    c(
        53,
        "Ecumenópole em Ruínas",
        (8.0, 52.0),
        (0.8, 1.4),
        &[207, 231, 232, 216],
    ),
    c(
        54,
        "Recifes Emersos",
        (18.0, 34.0),
        (1.0, 1.8),
        &[163, 242, 228, 239],
    ),
    c(
        55,
        "Agulhas Cristalinas",
        (2.0, 42.0),
        (0.3, 1.0),
        &[206, 227, 223, 199],
    ),
    c(
        56,
        "Colmeia Fungoide",
        (12.0, 32.0),
        (0.9, 1.4),
        &[166, 205, 229, 235],
    ),
    c(
        57,
        "Tempestade Permanente",
        (-4.0, 44.0),
        (1.2, 2.4),
        &[201, 237, 253, 171],
    ),
    c(
        58,
        "Necrópole Mineral",
        (8.0, 44.0),
        (0.4, 1.0),
        &[168, 265, 187, 199],
    ),
    c(
        59,
        "Vazio Abissal",
        (-125.0, -35.0),
        (0.0, 0.4),
        &[226, 225, 262, 182],
    ),
    c(
        60,
        "Monólitos de Basalto",
        (0.0, 62.0),
        (0.5, 1.2),
        &[243, 250, 251, 268],
    ),
];

/// Classes the formation model may never pick by temperature alone: they are
/// reserved for the hard physical gates (gas envelopes, runaway greenhouse,
/// molten surfaces) that `formation` decides before the archetype draw.
const RESERVED: [u8; 5] = [9, 12, 41, 42, 43];

/// Draws the archetype of a planet from every class whose own thermal
/// envelope contains its equilibrium temperature. This is the restriction
/// matrix of the specification: a class can never be selected outside the
/// conditions it declares it supports.
pub fn archetype_for(hash: u64, equilibrium_k: f64) -> u8 {
    let celsius = equilibrium_k - 273.15;
    let mut fits = [0_u8; CLASSES.len()];
    let mut n = 0;
    for class in &CLASSES {
        if RESERVED.contains(&class.id) {
            continue;
        }
        if (class.min_c..=class.max_c).contains(&celsius) {
            fits[n] = class.id;
            n += 1;
        }
    }
    if n == 0 {
        // Colder or hotter than every archetype: take the nearest envelope so
        // the planet still has a coherent surface instead of a fallback.
        return CLASSES
            .iter()
            .filter(|class| !RESERVED.contains(&class.id))
            .min_by(|a, b| {
                let gap = |c: &PlanetClass| (c.min_c - celsius).max(celsius - c.max_c).max(0.0);
                gap(a).total_cmp(&gap(b))
            })
            .map_or(1, |class| class.id);
    }
    fits[(mix64(hash ^ 0x4152_4348_4554_5950) % n as u64) as usize]
}

/// Liquid id and its level in meters from the reference radius.
pub fn sea_of(class_id: u8) -> Option<(u16, f64)> {
    Some(match class_id {
        1 => (270, -30.0),
        2 => (270, 140.0),
        3 => (270, -70.0),
        5 => (271, -50.0),
        6 => (277, -55.0),
        7 => (272, -80.0),
        9 => (273, -25.0),
        10 => (276, -60.0),
        11 | 23 => (274, -25.0),
        21 => (271, -15.0),
        22 | 33 => (270, -85.0),
        24 => (275, 420.0),
        27 | 29 => (270, -55.0),
        30 => (270, 90.0),
        _ => return None,
    })
}

/// How rugged the class is, multiplying regional relief.
pub fn relief_scale(class_id: u8) -> f64 {
    match class_id {
        2 | 24 | 27 | 30 => 0.55,
        13 | 14 | 15 | 20 | 31 | 32 | 35 => 0.65,
        9 | 26 | 28 | 36 | 40 => 1.45,
        _ => 1.0,
    }
}

/// Airless bodies keep their impact scars.
pub const fn cratered(class_id: u8) -> bool {
    matches!(class_id, 8 | 13 | 14 | 15 | 16 | 20 | 31)
}

fn index_of(seed: u64) -> usize {
    super::formation::class_id(seed)
        .filter(|id| (1..=60).contains(id))
        .map_or_else(
            || (mix64(seed ^ 0x504c_4e54_434c_5353) % 40) as usize,
            |id| usize::from(id - 1),
        )
}

pub fn class_of(seed: u64) -> &'static PlanetClass {
    &CLASSES[index_of(seed)]
}

/// Allowed biomes of the seed's class, coldest first (poles to equator).
///
/// V6 worlds (marker `0xA376`) curate the full 40-macro-biome palette of their
/// drawn archetype through `curated_palette`; every earlier protocol version
/// keeps the legacy per-class allowlist so old saves are untouched.
pub fn palette_of(seed: u64) -> &'static [Biome] {
    if super::formation::curated(seed) {
        return curated_palette(seed);
    }
    static PALETTES: OnceLock<Vec<Vec<Biome>>> = OnceLock::new();
    &PALETTES.get_or_init(|| {
        CLASSES
            .iter()
            .map(|class| {
                let mut list: Vec<Biome> = class
                    .biomes
                    .iter()
                    .map(|id| Biome::from_surface_id(*id).expect("class biome in catalog"))
                    .collect();
                list.sort_by(|a, b| {
                    a.def()
                        .temperature
                        .total_cmp(&b.def().temperature)
                        .then(a.surface_id().cmp(&b.surface_id()))
                });
                list
            })
            .collect()
    })[index_of(seed)]
}

/// How many macro-biomes a V6 archetype curates.
pub const CURATED: usize = 40;

/// The 40 macro-biomes an archetype supports, coldest first.
///
/// The hand-authored anchors define the thermal window of the archetype; the
/// remaining slots are filled from the catalog with the entries closest to
/// the anchors in climate space, widening the window only as far as it takes
/// to reach 40 candidates. Nothing outside that window can enter, so a
/// nitrogen glacier world can never curate an equatorial jungle.
pub fn curated_palette(seed: u64) -> &'static [Biome] {
    static PALETTES: OnceLock<Vec<Vec<Biome>>> = OnceLock::new();
    &PALETTES.get_or_init(|| CLASSES.iter().map(curate).collect())[index_of(seed)]
}

fn curate(class: &PlanetClass) -> Vec<Biome> {
    let anchors: Vec<Biome> = class
        .biomes
        .iter()
        .map(|id| Biome::from_surface_id(*id).expect("class biome in catalog"))
        .collect();
    let (lo, hi) = anchors.iter().fold((1.0_f64, 0.0_f64), |(lo, hi), b| {
        (lo.min(b.def().temperature), hi.max(b.def().temperature))
    });
    let humidity = anchors.iter().map(|b| b.def().humidity).sum::<f64>() / anchors.len() as f64;
    let families: Vec<_> = anchors.iter().map(|b| b.class()).collect();
    // Widen the thermal window in small steps until 40 entries fit inside it.
    let mut margin = 0.04;
    let mut chosen = anchors.clone();
    while chosen.len() < CURATED && margin < 1.5 {
        chosen = anchors.clone();
        let mut pool: Vec<Biome> = super::biome::CATALOG
            .iter()
            .enumerate()
            .filter(|(_, def)| {
                (lo - margin..=hi + margin).contains(&def.temperature)
                    && !class.biomes.contains(&def.id)
            })
            .filter_map(|(_, def)| Biome::from_surface_id(def.id))
            .collect();
        // Closest climate first, with a bonus for sharing a chemical family
        // with one of the anchors: the archetype keeps its own chemistry.
        pool.sort_by(|a, b| {
            let score = |x: &Biome| {
                let d = x.def();
                let dt = (d.temperature - (lo + hi) * 0.5).abs();
                let dh = (d.humidity - humidity).abs() * 0.6;
                let kin = if families.contains(&x.class()) {
                    0.0
                } else {
                    0.22
                };
                dt + dh + kin
            };
            score(a)
                .total_cmp(&score(b))
                .then(a.surface_id().cmp(&b.surface_id()))
        });
        chosen.extend(pool.into_iter().take(CURATED - anchors.len()));
        margin += 0.04;
    }
    chosen.sort_by(|a, b| {
        a.def()
            .temperature
            .total_cmp(&b.def().temperature)
            .then(a.surface_id().cmp(&b.surface_id()))
    });
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::math::Vec3d;
    use crate::universe::{biome::BiomeGenerator, planet::Planet};

    fn seeds_of(class: u8, count: usize) -> Vec<u64> {
        (0..u64::MAX)
            .filter(|s| class_of(*s).id == class)
            .take(count)
            .collect()
    }

    /// V6 marker `0xA376` + archetype id + equilibrium temperature, the same
    /// encoding `formation::encode` produces for protocol-v6 worlds. The
    /// temperature is the equilibrium in Kelvin, as stored by the encoder.
    fn v6_seed(class: u8, kelvin: f64) -> u64 {
        const MARKER: u64 = 0xA376_0000_0000_0000;
        MARKER | (u64::from(class) << 40) | ((kelvin.clamp(35.0, 3000.0) as u64) << 28)
    }

    #[test]
    fn v6_worlds_curate_the_full_mega_biome_table() {
        for class in [44_u8, 45, 46, 51, 60] {
            let archetype = CLASSES[usize::from(class) - 1];
            let seed = v6_seed(class, (archetype.min_c + archetype.max_c) * 0.5 + 273.15);
            assert!(crate::universe::formation::curated(seed));
            let palette = curated_palette(seed);
            assert_eq!(
                palette.len(),
                CURATED,
                "{}: archetype curates {} biomes",
                class,
                palette.len()
            );
            let mut seen = std::collections::HashSet::new();
            for biome in palette {
                assert!(
                    seen.insert(biome.surface_id()),
                    "{} {:?} duplicada",
                    class,
                    biome
                );
            }
            assert_eq!(seen.len(), CURATED);
        }
    }

    #[test]
    fn v6_archetype_never_escapes_its_thermal_envelope() {
        for class in 44_u8..=60 {
            let archetype = CLASSES[usize::from(class) - 1];
            let seed = v6_seed(class, (archetype.min_c + archetype.max_c) * 0.5 + 273.15);
            assert_eq!(class_of(seed).id, class);
            let celsius = Planet::atmosphere_from_seed(seed).surface_temperature_k - 273.15;
            assert!(
                archetype.min_c - 1e-6 <= celsius && celsius <= archetype.max_c + 1e-6,
                "archetype {class} picked at {celsius} C"
            );
        }
    }

    #[test]
    fn v6_globe_spans_the_curated_palettes_and_stays_continental() {
        for class in [44_u8, 46, 48, 60] {
            let archetype = CLASSES[usize::from(class) - 1];
            let seed = v6_seed(class, (archetype.min_c + archetype.max_c) * 0.5 + 273.15);
            let palette = curated_palette(seed);
            let generator = BiomeGenerator::new(seed);
            let at = |d: glam::DVec3| {
                let p = d * 4_000_000.0;
                generator.sample(Vec3d::new(p.x, p.y, p.z)).surface_id()
            };
            let index_of = |id: u16| palette.iter().position(|b| b.surface_id() == id);
            let samples = 96_usize;
            let mut frontier = 0_usize;
            for i in 0..samples {
                let y = 1.0 - 2.0 * (i as f64 + 0.5) / samples as f64;
                let r = (1.0 - y * y).sqrt();
                let a = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt()) * i as f64;
                let d = glam::DVec3::new(r * a.cos(), y, r * a.sin());
                let id = at(d);
                let idx = index_of(id).expect("sampled biome inside curated palette");
                let neighbor = (d + glam::DVec3::new(0.01, 0.004, -0.007)).normalize();
                let nidx = index_of(at(neighbor)).expect("sampled biome inside curated palette");
                if nidx != idx {
                    frontier += 1;
                }
            }
            assert!(
                frontier > 0,
                "class {class}: paleta curada sem variação regional"
            );
        }
    }

    #[test]
    fn table_is_complete_valid_and_never_uses_flora_ids() {
        for (i, class) in CLASSES.iter().enumerate() {
            assert_eq!(usize::from(class.id), i + 1);
            assert!(class.min_c <= class.max_c && class.min_atm <= class.max_atm);
            assert!((3..=4).contains(&class.biomes.len()));
            for id in class.biomes {
                assert!(Biome::from_surface_id(*id).is_some(), "{}", class.name);
                assert!(!(130..=133).contains(id));
            }
        }
        let seen: std::collections::HashSet<_> = (0..4000).map(|s: u64| class_of(s).id).collect();
        assert_eq!(seen.len(), 40);
    }

    #[test]
    fn atmosphere_stays_inside_each_class_range() {
        for class in &CLASSES[..40] {
            for seed in seeds_of(class.id, 5) {
                let air = Planet::atmosphere_from_seed(seed);
                let celsius = air.surface_temperature_k - 273.15;
                assert!(celsius >= class.min_c - 1e-6 && celsius <= class.max_c + 1e-6);
                let atm = air.surface_pressure_pa / 101_325.0;
                assert!(atm <= class.max_atm + 1e-3 && atm >= class.min_atm - 1e-3);
                assert!(air.surface_pressure_pa > 0.0);
            }
        }
    }

    #[test]
    fn only_allowed_biomes_appear_all_are_reachable_and_regions_are_continental() {
        const N: usize = 1500;
        let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        for class in &CLASSES[..40] {
            let mut totals = std::collections::HashMap::<u16, usize>::new();
            let seeds = seeds_of(class.id, 6);
            for &seed in &seeds {
                let generator = BiomeGenerator::new(seed);
                let at = |d: glam::DVec3| {
                    let p = d * 4_000_000.0;
                    generator.sample(Vec3d::new(p.x, p.y, p.z)).surface_id()
                };
                let mut changed = 0;
                for i in 0..N {
                    let y = 1.0 - 2.0 * (i as f64 + 0.5) / N as f64;
                    let r = (1.0 - y * y).sqrt();
                    let a = golden * i as f64;
                    let d = glam::DVec3::new(r * a.cos(), y, r * a.sin());
                    let id = at(d);
                    assert!(class.biomes.contains(&id), "{}: {id}", class.name);
                    *totals.entry(id).or_default() += 1;
                    let neighbor = (d + glam::DVec3::new(0.01, 0.004, -0.007)).normalize();
                    changed += usize::from(at(neighbor) != id);
                }
                // About 45 km apart, nearly every pair shares a region; the
                // old field changed biome almost everywhere at this distance.
                assert!(changed < N / 5, "{} seed {seed}: {changed}", class.name);
            }
            for id in class.biomes {
                let share = totals.get(id).copied().unwrap_or(0) as f64 / (N * seeds.len()) as f64;
                assert!(share > 0.08, "{} biome {id}: {share}", class.name);
            }
        }
    }
}
