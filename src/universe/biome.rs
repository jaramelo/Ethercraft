//! Climate-derived surface classification in planet-centered coordinates.
//!
//! The catalog holds 100 speculative biomes grouped into 10 structural classes
//! (hydrocarbon worlds, metallic worlds, ocean/ice worlds, volcanic worlds,
//! cryo-volatile worlds, tidally-locked worlds, hyper-arid worlds, dense
//! atmospheres, radiation worlds and exotic biospheres). Each entry is anchored
//! at a climate center (temperature × humidity); a surface point is classified
//! to the nearest center, which spreads the whole catalog over the climate
//! space deterministically. The four original biomes (ids 5, 10, 12, 18) are
//! kept at their historical climate coordinates so existing world saves and
//! seeded chunks render and mine exactly as before.
use super::planet::value_noise;
use crate::core::math::Vec3d;

/// Structural family of a biome, per celestial-body thermo-chemistry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BiomeClass {
    HydrocarbonWorld,
    MetallicWorld,
    OceanIceWorld,
    VolcanicWorld,
    CryoVolatileWorld,
    TidalLockedWorld,
    HyperAridWorld,
    DenseAtmosphereWorld,
    RadiationWorld,
    ExoticBiosphere,
}

impl BiomeClass {
    /// Convenience list for tooling/debugging (classification menus).
    #[allow(dead_code)]
    pub const ALL: [Self; 10] = [
        Self::HydrocarbonWorld,
        Self::MetallicWorld,
        Self::OceanIceWorld,
        Self::VolcanicWorld,
        Self::CryoVolatileWorld,
        Self::TidalLockedWorld,
        Self::HyperAridWorld,
        Self::DenseAtmosphereWorld,
        Self::RadiationWorld,
        Self::ExoticBiosphere,
    ];

    /// Portuguese display label of the structural family.
    pub const fn label(self) -> &'static str {
        match self {
            Self::HydrocarbonWorld => "mundos de hidrocarbonetos",
            Self::MetallicWorld => "mundos metálicos",
            Self::OceanIceWorld => "mundos oceânicos e subglaciais",
            Self::VolcanicWorld => "mundos de lava",
            Self::CryoVolatileWorld => "mundos de gelo criogênico",
            Self::TidalLockedWorld => "mundos com acoplamento de maré",
            Self::HyperAridWorld => "mundos hiper-áridos",
            Self::DenseAtmosphereWorld => "atmosferas densas/supercríticas",
            Self::RadiationWorld => "mundos de radiação extrema",
            Self::ExoticBiosphere => "biosferas exóticas",
        }
    }

    /// Sub-crust voxel material id: the layer between the 2 m biome-tinted
    /// shell and the deep basalt. Classes that share a chemistry reuse ids
    /// (ice worlds share `CRYO_ICE`, arid worlds reuse `REGOLITH`).
    pub const fn substrate_id(self) -> u16 {
        match self {
            Self::HydrocarbonWorld => 21,     // TAR_SLUDGE
            Self::MetallicWorld => 22,        // FERRIC_REGOLITH
            Self::OceanIceWorld => 23,        // CRYO_ICE
            Self::VolcanicWorld => 24,        // VOLCANIC_ROCK
            Self::CryoVolatileWorld => 23,    // CRYO_ICE
            Self::TidalLockedWorld => 25,     // SCORCHED_BASALT
            Self::HyperAridWorld => 5,        // REGOLITH
            Self::DenseAtmosphereWorld => 26, // COMPACTED_SEDIMENT
            Self::RadiationWorld => 27,       // RADIATED_GRIT
            Self::ExoticBiosphere => 28,      // MYCELIAL_TURF
        }
    }

    /// Base surface color; each catalog id gets a small deterministic offset.
    pub const fn base_color(self) -> [f32; 3] {
        match self {
            Self::HydrocarbonWorld => [0.45, 0.38, 0.30],
            Self::MetallicWorld => [0.66, 0.62, 0.60],
            Self::OceanIceWorld => [0.62, 0.74, 0.80],
            Self::VolcanicWorld => [0.72, 0.34, 0.18],
            Self::CryoVolatileWorld => [0.68, 0.76, 0.86],
            Self::TidalLockedWorld => [0.55, 0.48, 0.44],
            Self::HyperAridWorld => [0.68, 0.60, 0.46],
            Self::DenseAtmosphereWorld => [0.72, 0.66, 0.34],
            Self::RadiationWorld => [0.42, 0.48, 0.40],
            Self::ExoticBiosphere => [0.42, 0.50, 0.30],
        }
    }

    /// Bulk material density in kg/m³.
    pub const fn density_kg_m3(self) -> f32 {
        match self {
            Self::HydrocarbonWorld => 900.0,
            Self::MetallicWorld => 5_800.0,
            Self::OceanIceWorld => 1_000.0,
            Self::VolcanicWorld => 2_600.0,
            Self::CryoVolatileWorld => 1_000.0,
            Self::TidalLockedWorld => 2_200.0,
            Self::HyperAridWorld => 2_400.0,
            Self::DenseAtmosphereWorld => 1_900.0,
            Self::RadiationWorld => 3_400.0,
            Self::ExoticBiosphere => 1_200.0,
        }
    }

    /// Approximate melting point in kelvin; cryogenic classes stay vitreous.
    pub const fn melting_point_k(self) -> f32 {
        match self {
            Self::HydrocarbonWorld => 180.0,
            Self::MetallicWorld => 1_400.0,
            Self::OceanIceWorld => 273.0,
            Self::VolcanicWorld => 1_300.0,
            Self::CryoVolatileWorld => 90.0,
            Self::TidalLockedWorld => 1_200.0,
            Self::HyperAridWorld => 1_400.0,
            Self::DenseAtmosphereWorld => 800.0,
            Self::RadiationWorld => 1_600.0,
            Self::ExoticBiosphere => 650.0,
        }
    }

    /// Chemical durability against climate corrosion (0 = rust to nothing).
    pub const fn corrosive_resistance(self) -> f32 {
        match self {
            Self::HydrocarbonWorld => 0.55,
            Self::MetallicWorld => 0.80,
            Self::OceanIceWorld => 0.85,
            Self::VolcanicWorld => 0.60,
            Self::CryoVolatileWorld => 0.75,
            Self::TidalLockedWorld => 0.55,
            Self::HyperAridWorld => 0.92,
            Self::DenseAtmosphereWorld => 0.30,
            Self::RadiationWorld => 0.50,
            Self::ExoticBiosphere => 0.45,
        }
    }

    /// Mining time in seconds per voxel, used by the raycast miner.
    pub const fn mining_seconds(self) -> f64 {
        match self {
            Self::HydrocarbonWorld => 0.7,
            Self::MetallicWorld => 2.3,
            Self::OceanIceWorld => 0.55,
            Self::VolcanicWorld => 1.7,
            Self::CryoVolatileWorld => 0.45,
            Self::TidalLockedWorld => 1.2,
            Self::HyperAridWorld => 1.1,
            Self::DenseAtmosphereWorld => 0.85,
            Self::RadiationWorld => 1.45,
            Self::ExoticBiosphere => 0.9,
        }
    }

    /// Typical scratch hardness (Mohs) of the surface material.
    pub const fn hardness_mohs(self) -> f32 {
        match self {
            Self::HydrocarbonWorld => 2.4,
            Self::MetallicWorld => 6.0,
            Self::OceanIceWorld => 1.4,
            Self::VolcanicWorld => 5.5,
            Self::CryoVolatileWorld => 1.0,
            Self::TidalLockedWorld => 4.5,
            Self::HyperAridWorld => 5.0,
            Self::DenseAtmosphereWorld => 3.5,
            Self::RadiationWorld => 4.0,
            Self::ExoticBiosphere => 1.6,
        }
    }

    /// Maximum self-supported overburden before structural collapse.
    pub const fn structural_load(self) -> u8 {
        match self {
            Self::HydrocarbonWorld => 120,
            Self::MetallicWorld => 240,
            Self::OceanIceWorld => 100,
            Self::VolcanicWorld => 210,
            Self::CryoVolatileWorld => 70,
            Self::TidalLockedWorld => 190,
            Self::HyperAridWorld => 170,
            Self::DenseAtmosphereWorld => 140,
            Self::RadiationWorld => 200,
            Self::ExoticBiosphere => 120,
        }
    }
}

/// Static catalog entry: surface voxel id, display name, structural class and
/// the climate center (temperature, humidity in 0..1) it is anchored at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiomeDef {
    pub id: u16,
    pub name: &'static str,
    pub class: BiomeClass,
    pub temperature: f64,
    pub humidity: f64,
    /// Authored surface color; `None` derives it from the class.
    pub rgb: Option<[f32; 3]>,
}

const fn def(id: u16, name: &'static str, class: BiomeClass, t: f64, h: f64) -> BiomeDef {
    BiomeDef {
        id,
        name,
        class,
        temperature: t,
        humidity: h,
        rgb: None,
    }
}

const fn fr(id: u16, name: &'static str, class: BiomeClass, t: f64, rgb: [f32; 3]) -> BiomeDef {
    BiomeDef {
        id,
        name,
        class,
        temperature: t,
        humidity: 0.5,
        rgb: Some(rgb),
    }
}

/// Entries before this index are the climate-anchored legacy catalog.
#[cfg(test)]
const CLIMATE_ANCHORED: usize = 124;

/// A classified surface region: an index into [`CATALOG`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Biome {
    index: usize,
}

impl Biome {
    pub const fn def(self) -> &'static BiomeDef {
        &CATALOG[self.index]
    }

    pub fn name(self) -> &'static str {
        self.def().name
    }

    pub const fn surface_id(self) -> u16 {
        self.def().id
    }

    pub const fn class(self) -> BiomeClass {
        self.def().class
    }

    /// Nearest climate center wins; exact anchors always resolve to their def.
    #[cfg(test)]
    pub fn from_climate(temperature: f64, humidity: f64) -> Self {
        let mut best = 0;
        let mut best_score = f64::MAX;
        for (index, candidate) in CATALOG[..CLIMATE_ANCHORED].iter().enumerate() {
            let dt = temperature - candidate.temperature;
            let dh = (humidity - candidate.humidity) * 0.9;
            let score = dt * dt + dh * dh;
            if score < best_score {
                best_score = score;
                best = index;
            }
        }
        Self { index: best }
    }

    /// The biome registered with this surface voxel id, if any.
    pub fn from_surface_id(id: u16) -> Option<Self> {
        // Called per meshed quad: constant time, not a catalog scan.
        static BY_ID: std::sync::OnceLock<Vec<Option<u16>>> = std::sync::OnceLock::new();
        let table = BY_ID.get_or_init(|| {
            let mut table = vec![None; 269];
            for (index, def) in CATALOG.iter().enumerate() {
                table[usize::from(def.id)] = Some(index as u16);
            }
            table
        });
        table
            .get(usize::from(id))
            .copied()
            .flatten()
            .map(|index| Self {
                index: usize::from(index),
            })
    }

    /// Surface color. The four legacy ids keep their historical colors so old
    /// world saves render unchanged; other entries use class base colors with
    /// a small deterministic per-id offset for variety.
    pub fn color_rgb(self) -> [f32; 3] {
        if let Some(rgb) = self.def().rgb {
            return rgb;
        }
        let id = self.def().id;
        match id {
            140 => return [0.24, 0.43, 0.30],
            141 => return [0.48, 0.22, 0.39],
            142 => return [0.21, 0.49, 0.55],
            143 => return [0.63, 0.71, 0.83],
            144 => return [0.78, 0.60, 0.36],
            145 => return [0.45, 0.20, 0.14],
            146 => return [0.30, 0.33, 0.40],
            147 => return [0.68, 0.51, 0.25],
            148 => return [0.76, 0.81, 0.77],
            149 => return [0.28, 0.53, 0.45],
            150 => return [0.56, 0.31, 0.19],
            151 => return [0.38, 0.50, 0.64],
            152 => return [0.39, 0.37, 0.23],
            153 => return [0.56, 0.44, 0.62],
            154 => return [0.19, 0.32, 0.27],
            155 => return [0.77, 0.62, 0.53],
            156 => return [0.42, 0.62, 0.63],
            157 => return [0.36, 0.29, 0.19],
            158 => return [0.49, 0.56, 0.26],
            159 => return [0.25, 0.29, 0.44],
            5 => return [0.50, 0.40, 0.29],
            10 => return [0.74, 0.80, 0.84],
            12 => return [0.62, 0.56, 0.42],
            18 => return [0.31, 0.36, 0.21],
            _ => {}
        }
        let base = self.def().class.base_color();
        let offset = ((id % 9) as i32 - 4) as f32 * 0.02;
        [
            (base[0] + offset).clamp(0.0, 1.0),
            (base[1] + offset * 1.5).clamp(0.0, 1.0),
            (base[2] - offset).clamp(0.0, 1.0),
        ]
    }
}

pub static CATALOG: [BiomeDef; 233] = [
    // ── Categoria 1: mundos de carbono e hidrocarbonetos ────────────────────
    def(
        30,
        "Lagos de Metano-Etano",
        BiomeClass::HydrocarbonWorld,
        0.40,
        0.92,
    ),
    def(
        31,
        "Dunas de Tolinas",
        BiomeClass::HydrocarbonWorld,
        0.46,
        0.86,
    ),
    def(
        32,
        "Florestas de Polímeros Orgânicos",
        BiomeClass::HydrocarbonWorld,
        0.45,
        0.78,
    ),
    def(
        33,
        "Planícies de Asfalto e Betume",
        BiomeClass::HydrocarbonWorld,
        0.52,
        0.72,
    ),
    def(
        34,
        "Cânions Vitrificados",
        BiomeClass::HydrocarbonWorld,
        0.36,
        0.84,
    ),
    def(
        35,
        "Pântanos de Acetileno",
        BiomeClass::HydrocarbonWorld,
        0.50,
        0.88,
    ),
    def(
        36,
        "Planaltos de Grafite",
        BiomeClass::HydrocarbonWorld,
        0.48,
        0.66,
    ),
    def(
        37,
        "Vales de Nafta Líquida",
        BiomeClass::HydrocarbonWorld,
        0.42,
        0.80,
    ),
    def(
        38,
        "Geysers de Amônia",
        BiomeClass::HydrocarbonWorld,
        0.34,
        0.76,
    ),
    def(
        39,
        "Neblinas Fotoquímicas",
        BiomeClass::HydrocarbonWorld,
        0.40,
        0.94,
    ),
    // ── Categoria 2: mundos de ferro e alta densidade ──────────────────────
    def(
        40,
        "Desertos de Poeira Magnética",
        BiomeClass::MetallicWorld,
        0.74,
        0.14,
    ),
    def(
        41,
        "Planícies de Escória Fundida",
        BiomeClass::MetallicWorld,
        0.68,
        0.22,
    ),
    def(
        42,
        "Montanhas de Magnetita",
        BiomeClass::MetallicWorld,
        0.64,
        0.10,
    ),
    def(
        43,
        "Vales de Aço Meteorítico",
        BiomeClass::MetallicWorld,
        0.70,
        0.18,
    ),
    def(
        44,
        "Lagos de Ligas Fundidas",
        BiomeClass::MetallicWorld,
        0.82,
        0.20,
    ),
    def(
        45,
        "Planaltos de Pirita",
        BiomeClass::MetallicWorld,
        0.62,
        0.15,
    ),
    def(
        46,
        "Desfiladeiros de Níquel",
        BiomeClass::MetallicWorld,
        0.75,
        0.25,
    ),
    def(
        47,
        "Escórias de Cobalto e Platina",
        BiomeClass::MetallicWorld,
        0.78,
        0.30,
    ),
    def(
        48,
        "Tubos de Lava Metálica",
        BiomeClass::MetallicWorld,
        0.66,
        0.28,
    ),
    def(
        49,
        "Zonas de Sinterização Térmica",
        BiomeClass::MetallicWorld,
        0.68,
        0.12,
    ),
    // ── Categoria 3: mundos oceânicos e subglaciais ────────────────────────
    def(
        50,
        "Plataformas Geladas Fissuradas",
        BiomeClass::OceanIceWorld,
        0.14,
        0.78,
    ),
    def(
        51,
        "Fontes Hidrotermais Abissais",
        BiomeClass::OceanIceWorld,
        0.20,
        0.66,
    ),
    def(
        52,
        "Salmouras Hiperínas",
        BiomeClass::OceanIceWorld,
        0.18,
        0.84,
    ),
    def(
        53,
        "Cúpulas de Clatratos",
        BiomeClass::OceanIceWorld,
        0.12,
        0.74,
    ),
    def(
        54,
        "Gelo Antigo Azul",
        BiomeClass::OceanIceWorld,
        0.10,
        0.70,
    ),
    def(
        55,
        "Margens de Criovulcões",
        BiomeClass::OceanIceWorld,
        0.22,
        0.80,
    ),
    def(
        56,
        "Vales de Enxofre Submarino",
        BiomeClass::OceanIceWorld,
        0.26,
        0.60,
    ),
    def(
        57,
        "Zonas de Maré Extrema",
        BiomeClass::OceanIceWorld,
        0.16,
        0.68,
    ),
    def(
        58,
        "Lagos Subglaciais Luminescentes",
        BiomeClass::OceanIceWorld,
        0.20,
        0.88,
    ),
    def(59, "Gelo Seco Polar", BiomeClass::OceanIceWorld, 0.06, 0.62),
    // ── Categoria 4: mundos de lava e vulcanismo extremo ───────────────────
    def(
        60,
        "Mares de Lava Ativa",
        BiomeClass::VolcanicWorld,
        0.96,
        0.50,
    ),
    def(
        61,
        "Planaltos de Tufa Volcânica",
        BiomeClass::VolcanicWorld,
        0.92,
        0.45,
    ),
    def(
        62,
        "Picos de Enxofre Cristalino",
        BiomeClass::VolcanicWorld,
        0.88,
        0.60,
    ),
    def(
        63,
        "Desertos de Obsidiana",
        BiomeClass::VolcanicWorld,
        0.94,
        0.40,
    ),
    def(
        64,
        "Cárstico Ígneo Poroso",
        BiomeClass::VolcanicWorld,
        0.84,
        0.52,
    ),
    def(65, "Basalto Colunar", BiomeClass::VolcanicWorld, 0.90, 0.58),
    def(
        66,
        "Tempestades Piroclásticas",
        BiomeClass::VolcanicWorld,
        0.86,
        0.68,
    ),
    def(
        67,
        "Sublimação de Metais",
        BiomeClass::VolcanicWorld,
        0.98,
        0.36,
    ),
    def(
        68,
        "Caldeiras Supervulcânicas",
        BiomeClass::VolcanicWorld,
        0.82,
        0.64,
    ),
    def(
        69,
        "Escória Freatomagmática",
        BiomeClass::VolcanicWorld,
        0.78,
        0.70,
    ),
    // ── Categoria 5: gelo exótico e voláteis criogênicos ───────────────────
    def(
        70,
        "Glaciares de Nitrogênio",
        BiomeClass::CryoVolatileWorld,
        0.08,
        0.26,
    ),
    def(
        71,
        "Planícies de Monóxido de Carbono",
        BiomeClass::CryoVolatileWorld,
        0.12,
        0.34,
    ),
    def(
        72,
        "Dunas de Metano Cristalino",
        BiomeClass::CryoVolatileWorld,
        0.16,
        0.22,
    ),
    def(
        73,
        "Cânions de Gelo de Amônia",
        BiomeClass::CryoVolatileWorld,
        0.06,
        0.38,
    ),
    def(
        74,
        "Campos de Neve de CO₂",
        BiomeClass::CryoVolatileWorld,
        0.10,
        0.18,
    ),
    def(
        75,
        "Clatratos Instáveis",
        BiomeClass::CryoVolatileWorld,
        0.18,
        0.30,
    ),
    def(
        76,
        "Gelo Dopado de Orgânicos",
        BiomeClass::CryoVolatileWorld,
        0.04,
        0.26,
    ),
    def(
        77,
        "Labirintos de Glicóis",
        BiomeClass::CryoVolatileWorld,
        0.14,
        0.44,
    ),
    def(
        78,
        "Encostas de Cianogênio",
        BiomeClass::CryoVolatileWorld,
        0.20,
        0.36,
    ),
    def(
        79,
        "Planícies de Neônio",
        BiomeClass::CryoVolatileWorld,
        0.02,
        0.14,
    ),
    // Legacy anchors: the original four biomes keep their ids and coordinates.
    def(
        10,
        "Tundra Congelada",
        BiomeClass::CryoVolatileWorld,
        0.10,
        0.10,
    ),
    def(12, "Deserto Árido", BiomeClass::HyperAridWorld, 0.80, 0.10),
    def(
        5,
        "Ermos Temperados",
        BiomeClass::ExoticBiosphere,
        0.50,
        0.40,
    ),
    def(
        18,
        "Pântano Tóxico",
        BiomeClass::HydrocarbonWorld,
        0.70,
        0.90,
    ),
    // ── Categoria 6: mundos com acoplamento de maré ────────────────────────
    def(
        80,
        "Oásis do Terminador",
        BiomeClass::TidalLockedWorld,
        0.55,
        0.35,
    ),
    def(
        81,
        "Desertos de Vidro Diurnos",
        BiomeClass::TidalLockedWorld,
        0.80,
        0.06,
    ),
    def(
        82,
        "Glaciares Eternos Noturnos",
        BiomeClass::TidalLockedWorld,
        0.20,
        0.50,
    ),
    def(
        83,
        "Cânions de Transição Térmica",
        BiomeClass::TidalLockedWorld,
        0.40,
        0.44,
    ),
    def(
        84,
        "Condensação Cíclica",
        BiomeClass::TidalLockedWorld,
        0.58,
        0.42,
    ),
    def(
        85,
        "Rios de Degelo Efêmeros",
        BiomeClass::TidalLockedWorld,
        0.38,
        0.56,
    ),
    def(
        86,
        "Cordilheiras de Sombra",
        BiomeClass::TidalLockedWorld,
        0.24,
        0.38,
    ),
    def(
        87,
        "Ciclones Térmicos Globais",
        BiomeClass::TidalLockedWorld,
        0.52,
        0.52,
    ),
    def(
        88,
        "Mares de Basalto Vitrificado",
        BiomeClass::TidalLockedWorld,
        0.68,
        0.08,
    ),
    def(
        89,
        "Nevoeiro Ácido Perpétuo",
        BiomeClass::TidalLockedWorld,
        0.60,
        0.58,
    ),
    // ── Categoria 7: desertos extremos e hiper-áridos ──────────────────────
    def(
        90,
        "Quartzo Ultra-Refinado",
        BiomeClass::HyperAridWorld,
        0.72,
        0.06,
    ),
    def(
        91,
        "Salinas Poligonais",
        BiomeClass::HyperAridWorld,
        0.66,
        0.04,
    ),
    def(
        92,
        "Desfiladeiros de Arenito",
        BiomeClass::HyperAridWorld,
        0.76,
        0.10,
    ),
    def(
        93,
        "Planaltos de Boratos",
        BiomeClass::HyperAridWorld,
        0.70,
        0.16,
    ),
    def(
        94,
        "Dunas de Diatomita",
        BiomeClass::HyperAridWorld,
        0.74,
        0.20,
    ),
    def(
        95,
        "Pavimentos de Cascalho",
        BiomeClass::HyperAridWorld,
        0.82,
        0.14,
    ),
    def(
        96,
        "Argila de Contração",
        BiomeClass::HyperAridWorld,
        0.66,
        0.24,
    ),
    def(
        97,
        "Sulfato de Magnésio",
        BiomeClass::HyperAridWorld,
        0.85,
        0.12,
    ),
    def(
        98,
        "Cânions Calcificados",
        BiomeClass::HyperAridWorld,
        0.62,
        0.12,
    ),
    def(
        99,
        "Mares de Cascalho Vulcânico",
        BiomeClass::HyperAridWorld,
        0.88,
        0.16,
    ),
    // ── Categoria 8: atmosferas densas e supercríticas ─────────────────────
    def(
        100,
        "Planícies de CO₂ Supercrítico",
        BiomeClass::DenseAtmosphereWorld,
        0.72,
        0.82,
    ),
    def(
        101,
        "Cânions de Ácido Sulfúrico",
        BiomeClass::DenseAtmosphereWorld,
        0.78,
        0.88,
    ),
    def(
        102,
        "Nuvens Flutuantes",
        BiomeClass::DenseAtmosphereWorld,
        0.60,
        0.76,
    ),
    def(
        103,
        "Chuva de Ácido Fluorídrico",
        BiomeClass::DenseAtmosphereWorld,
        0.82,
        0.92,
    ),
    def(
        104,
        "Névoa de Enxofre Coloidal",
        BiomeClass::DenseAtmosphereWorld,
        0.68,
        0.86,
    ),
    def(
        105,
        "Vapor Superaquecido",
        BiomeClass::DenseAtmosphereWorld,
        0.92,
        0.94,
    ),
    def(
        106,
        "Ar de Alta Viscosidade",
        BiomeClass::DenseAtmosphereWorld,
        0.64,
        0.80,
    ),
    def(
        107,
        "Descargas Elétricas Globais",
        BiomeClass::DenseAtmosphereWorld,
        0.56,
        0.70,
    ),
    def(
        108,
        "Aerossóis Pesados",
        BiomeClass::DenseAtmosphereWorld,
        0.70,
        0.96,
    ),
    def(
        109,
        "Nuvens de Sais Alcalinos",
        BiomeClass::DenseAtmosphereWorld,
        0.74,
        0.78,
    ),
    // ── Categoria 9: radiação extrema e anomalias magnéticas ───────────────
    def(
        110,
        "Regolito Magnético Ionizado",
        BiomeClass::RadiationWorld,
        0.30,
        0.10,
    ),
    def(
        111,
        "Vales de Corindo",
        BiomeClass::RadiationWorld,
        0.28,
        0.18,
    ),
    def(
        112,
        "Vidro Radiogênico",
        BiomeClass::RadiationWorld,
        0.34,
        0.08,
    ),
    def(
        113,
        "Minérios Radioativos",
        BiomeClass::RadiationWorld,
        0.32,
        0.22,
    ),
    def(
        114,
        "Aço Carbonizado",
        BiomeClass::RadiationWorld,
        0.40,
        0.12,
    ),
    def(
        115,
        "Lagos Ionizados",
        BiomeClass::RadiationWorld,
        0.26,
        0.26,
    ),
    def(
        116,
        "Fissuras de Raios-X",
        BiomeClass::RadiationWorld,
        0.22,
        0.06,
    ),
    def(
        117,
        "Areias de Zircônio",
        BiomeClass::RadiationWorld,
        0.36,
        0.18,
    ),
    def(
        118,
        "Crateras de Fusão Natural",
        BiomeClass::RadiationWorld,
        0.44,
        0.10,
    ),
    def(
        119,
        "Degradação Molecular",
        BiomeClass::RadiationWorld,
        0.24,
        0.14,
    ),
    // ── Categoria 10: biosferas exóticas e astrobiologia ───────────────────
    def(
        120,
        "Cristais Piezoelétricos",
        BiomeClass::ExoticBiosphere,
        0.48,
        0.50,
    ),
    def(
        121,
        "Pradarias de Silicatos",
        BiomeClass::ExoticBiosphere,
        0.44,
        0.56,
    ),
    def(
        122,
        "Tapetes de Ferrobactérias",
        BiomeClass::ExoticBiosphere,
        0.52,
        0.58,
    ),
    def(
        123,
        "Esporos Luminescentes",
        BiomeClass::ExoticBiosphere,
        0.38,
        0.62,
    ),
    def(
        124,
        "Corais Siliciosos",
        BiomeClass::ExoticBiosphere,
        0.42,
        0.46,
    ),
    def(
        125,
        "Fibras de Carbono",
        BiomeClass::ExoticBiosphere,
        0.54,
        0.48,
    ),
    def(
        126,
        "Árvores Metálicas",
        BiomeClass::ExoticBiosphere,
        0.50,
        0.54,
    ),
    def(
        127,
        "Micélio Geotérmico",
        BiomeClass::ExoticBiosphere,
        0.36,
        0.54,
    ),
    def(
        128,
        "Tapetes Fototróficos",
        BiomeClass::ExoticBiosphere,
        0.58,
        0.62,
    ),
    def(
        129,
        "Simbiose Mineral",
        BiomeClass::ExoticBiosphere,
        0.46,
        0.42,
    ),
    // New frontier biomes: IDs leave 130..133 reserved for flora and never
    // renumber old saves. Distinct anchors make every entry reachable.
    def(
        140,
        "Floresta de Samambaias Negras",
        BiomeClass::ExoticBiosphere,
        0.47,
        0.73,
    ),
    def(
        141,
        "Bosque de Micelio Violeta",
        BiomeClass::ExoticBiosphere,
        0.39,
        0.69,
    ),
    def(
        142,
        "Manguezal de Silica Azul",
        BiomeClass::ExoticBiosphere,
        0.56,
        0.79,
    ),
    def(
        143,
        "Tundra de Cristais de Amonia",
        BiomeClass::CryoVolatileWorld,
        0.17,
        0.46,
    ),
    def(
        144,
        "Dunas de Vidro Solar",
        BiomeClass::HyperAridWorld,
        0.83,
        0.17,
    ),
    def(
        145,
        "Canions de Hematita",
        BiomeClass::MetallicWorld,
        0.66,
        0.23,
    ),
    def(
        146,
        "Agulhas de Obsidiana",
        BiomeClass::VolcanicWorld,
        0.73,
        0.37,
    ),
    def(
        147,
        "Estepes de Enxofre Dourado",
        BiomeClass::DenseAtmosphereWorld,
        0.61,
        0.67,
    ),
    def(
        148,
        "Salinas de Carbonato",
        BiomeClass::HyperAridWorld,
        0.71,
        0.13,
    ),
    def(
        149,
        "Pradarias de Liquen Esmeralda",
        BiomeClass::ExoticBiosphere,
        0.33,
        0.47,
    ),
    def(
        150,
        "Mesas de Cobre Oxidado",
        BiomeClass::MetallicWorld,
        0.59,
        0.33,
    ),
    def(
        151,
        "Fiordes de Gelo Cobalto",
        BiomeClass::OceanIceWorld,
        0.23,
        0.67,
    ),
    def(
        152,
        "Pantanos de Turfa Carbonica",
        BiomeClass::HydrocarbonWorld,
        0.35,
        0.83,
    ),
    def(
        153,
        "Jardins de Quartzo Rosa",
        BiomeClass::RadiationWorld,
        0.45,
        0.37,
    ),
    def(
        154,
        "Selva de Cipós Ferruginosos",
        BiomeClass::ExoticBiosphere,
        0.63,
        0.83,
    ),
    def(
        155,
        "Escarpas de Calcita",
        BiomeClass::HyperAridWorld,
        0.67,
        0.43,
    ),
    def(
        156,
        "Campos de Geiseres Criogenicos",
        BiomeClass::CryoVolatileWorld,
        0.13,
        0.77,
    ),
    def(
        157,
        "Deserto de Fuligem",
        BiomeClass::TidalLockedWorld,
        0.87,
        0.31,
    ),
    def(
        158,
        "Savanas de Esporos Dourados",
        BiomeClass::ExoticBiosphere,
        0.57,
        0.53,
    ),
    def(
        159,
        "Vales de Basalto Lunar",
        BiomeClass::TidalLockedWorld,
        0.27,
        0.31,
    ),
    // v7 specification biomes without a catalog equivalent. Layers 146..=254.
    fr(
        160,
        "Floresta Boreal de Silício",
        E,
        0.30,
        [0.26, 0.42, 0.40],
    ),
    fr(161, "Selva Equatorial", E, 0.70, [0.15, 0.46, 0.17]),
    fr(
        162,
        "Deserto de Areia Silicosa",
        A,
        0.60,
        [0.82, 0.72, 0.50],
    ),
    fr(
        163,
        "Planície Oceânica Temperada",
        O,
        0.45,
        [0.22, 0.46, 0.62],
    ),
    fr(164, "Abismo de Água Pesada", O, 0.25, [0.09, 0.20, 0.42]),
    fr(165, "Arco de Ilhas Vulcânicas", V, 0.75, [0.33, 0.29, 0.28]),
    fr(
        166,
        "Floresta Fúngica Luminescente",
        E,
        0.45,
        [0.25, 0.62, 0.72],
    ),
    fr(
        167,
        "Selva de Titãs de Carbono",
        E,
        0.62,
        [0.17, 0.25, 0.20],
    ),
    fr(168, "Floresta Silicificada", E, 0.35, [0.58, 0.54, 0.44]),
    fr(169, "Savana Ferromagnética", M, 0.62, [0.47, 0.33, 0.27]),
    fr(170, "Savana de Basalto Vítreo", V, 0.72, [0.28, 0.30, 0.31]),
    fr(171, "Planalto de Yardangs", A, 0.55, [0.72, 0.55, 0.36]),
    fr(172, "Planícies de Halita", A, 0.66, [0.91, 0.87, 0.80]),
    fr(
        173,
        "Bacia de Metano Criogênico",
        C,
        0.14,
        [0.62, 0.72, 0.68],
    ),
    fr(
        174,
        "Lençóis de Nitrogênio Sólido",
        C,
        0.05,
        [0.80, 0.86, 0.93],
    ),
    fr(
        175,
        "Campos de Clatrato de Xenônio",
        C,
        0.10,
        [0.60, 0.65, 0.86],
    ),
    fr(
        176,
        "Plataformas de Gelo de Argônio",
        C,
        0.02,
        [0.86, 0.82, 0.92],
    ),
    fr(
        177,
        "Floresta Criogênica de Amônia",
        C,
        0.20,
        [0.52, 0.76, 0.78],
    ),
    fr(178, "Margens de Amônia e Água", O, 0.24, [0.46, 0.66, 0.74]),
    fr(179, "Turfa de Permafrost", C, 0.12, [0.39, 0.42, 0.40]),
    fr(
        180,
        "Cavernas de Nitrogênio Congelado",
        C,
        0.03,
        [0.50, 0.60, 0.76],
    ),
    fr(181, "Geleira de Água Pesada", O, 0.08, [0.47, 0.68, 0.84]),
    fr(
        182,
        "Gelo Subsuperficial Pressurizado",
        O,
        0.12,
        [0.32, 0.50, 0.74],
    ),
    fr(
        183,
        "Penhascos de Basalto Vesicular",
        V,
        0.88,
        [0.24, 0.22, 0.23],
    ),
    fr(
        184,
        "Cristas de Obsidiana Fundida",
        V,
        0.93,
        [0.13, 0.10, 0.15],
    ),
    fr(185, "Fendas de Magma Ativas", V, 0.98, [0.62, 0.17, 0.06]),
    fr(186, "Fumarolas de Enxofre", V, 0.80, [0.78, 0.68, 0.18]),
    fr(
        187,
        "Cânions de Agulhas de Pirita",
        M,
        0.70,
        [0.70, 0.62, 0.30],
    ),
    fr(
        188,
        "Crostas de Nitrato de Potássio",
        A,
        0.74,
        [0.87, 0.84, 0.66],
    ),
    fr(189, "Poças de Lama Ácida", D, 0.77, [0.53, 0.56, 0.20]),
    fr(
        190,
        "Bacia de Ácido Clorídrico",
        D,
        0.66,
        [0.60, 0.68, 0.26],
    ),
    fr(
        191,
        "Vales de Cálices de Fluorita",
        R,
        0.55,
        [0.50, 0.36, 0.70],
    ),
    fr(192, "Manguezal Corrosivo", H, 0.60, [0.33, 0.38, 0.14]),
    fr(
        193,
        "Plataforma de Nuvens Sulfúricas",
        D,
        0.85,
        [0.82, 0.72, 0.37],
    ),
    fr(
        194,
        "Planalto de Escória de Chumbo e Zinco",
        M,
        0.82,
        [0.44, 0.45, 0.48],
    ),
    fr(
        195,
        "Poeira Anortosítica Lunar",
        A,
        0.30,
        [0.62, 0.62, 0.63],
    ),
    fr(
        196,
        "Terras Altas de Brecha Craterada",
        T,
        0.25,
        [0.41, 0.41, 0.44],
    ),
    fr(197, "Bacia de Vidro Fundido", T, 0.60, [0.31, 0.37, 0.39]),
    fr(
        198,
        "Agulhas de Kamacita e Taenita",
        M,
        0.40,
        [0.54, 0.55, 0.57],
    ),
    fr(199, "Bacia de Quartzo Chocado", A, 0.50, [0.76, 0.74, 0.70]),
    fr(
        200,
        "Crateras de Níquel Nativo",
        M,
        0.45,
        [0.63, 0.61, 0.52],
    ),
    fr(201, "Mar de Poeira Hiperfina", A, 0.55, [0.66, 0.58, 0.51]),
    fr(202, "Campos de Aglutinados", A, 0.50, [0.40, 0.36, 0.33]),
    fr(
        203,
        "Dunas de Areia de Monazita",
        R,
        0.50,
        [0.68, 0.52, 0.32],
    ),
    fr(
        204,
        "Cristas de Minério de Torita",
        R,
        0.40,
        [0.36, 0.27, 0.22],
    ),
    fr(
        205,
        "Fungos Melânicos Radiotróficos",
        R,
        0.30,
        [0.14, 0.14, 0.13],
    ),
    fr(
        206,
        "Plataforma de Prismas de Quartzo",
        R,
        0.50,
        [0.84, 0.90, 0.92],
    ),
    fr(207, "Colunas de Ferro-Quartzo", M, 0.55, [0.60, 0.40, 0.42]),
    fr(
        208,
        "Floresta de Samambaias de Vidro",
        E,
        0.45,
        [0.58, 0.82, 0.76],
    ),
    fr(
        209,
        "Monólitos de Silício Púrpura",
        R,
        0.38,
        [0.44, 0.16, 0.60],
    ),
    fr(
        210,
        "Planície de Cristais de Fase",
        R,
        0.44,
        [0.80, 0.34, 0.90],
    ),
    fr(
        211,
        "Xisto de Folhas de Grafeno",
        H,
        0.50,
        [0.15, 0.16, 0.17],
    ),
    fr(
        212,
        "Selva de Nanotubos de Carbono",
        E,
        0.60,
        [0.11, 0.16, 0.15],
    ),
    fr(213, "Ermos de Pó de Diamante", A, 0.75, [0.82, 0.86, 0.88]),
    fr(
        214,
        "Agulhas de Tremonhas de Bismuto",
        M,
        0.30,
        [0.60, 0.48, 0.72],
    ),
    fr(
        215,
        "Matriz de Chumbo e Bismuto",
        M,
        0.35,
        [0.40, 0.40, 0.50],
    ),
    fr(
        216,
        "Campos de Detritos de Escória",
        T,
        0.40,
        [0.30, 0.25, 0.25],
    ),
    fr(
        217,
        "Poços de Piche de Asfalteno",
        H,
        0.30,
        [0.11, 0.09, 0.08],
    ),
    fr(
        218,
        "Colinas de Xisto de Querogênio",
        H,
        0.35,
        [0.27, 0.21, 0.15],
    ),
    fr(
        219,
        "Faixa do Crepúsculo Perpétuo",
        T,
        0.50,
        [0.48, 0.34, 0.46],
    ),
    fr(220, "Muralha de Gelo Glacial", O, 0.10, [0.74, 0.86, 0.92]),
    fr(
        221,
        "Obsidiana Calcinada pelo Sol",
        T,
        0.90,
        [0.21, 0.15, 0.13],
    ),
    fr(
        222,
        "Pântano de Esmectita Clorada",
        H,
        0.50,
        [0.48, 0.58, 0.28],
    ),
    fr(
        223,
        "Campos de Cristais de Fluorita",
        R,
        0.45,
        [0.34, 0.62, 0.66],
    ),
    fr(224, "Vale Halogenado", D, 0.60, [0.70, 0.74, 0.38]),
    fr(
        225,
        "Planícies de Nódulos de Manganês",
        O,
        0.20,
        [0.19, 0.17, 0.22],
    ),
    fr(226, "Leito de Argila Pelágica", O, 0.15, [0.45, 0.35, 0.32]),
    fr(227, "Agulhas de Fluorita", R, 0.42, [0.62, 0.42, 0.78]),
    fr(228, "Matriz de Fosforita", A, 0.50, [0.55, 0.52, 0.41]),
    fr(
        229,
        "Cavernas-Lanterna Bioluminescentes",
        E,
        0.46,
        [0.27, 0.70, 0.54],
    ),
    fr(230, "Penhascos de Titanaugita", V, 0.80, [0.27, 0.22, 0.20]),
    fr(231, "Crosta de Chumbo e Zinco", M, 0.70, [0.50, 0.52, 0.56]),
    fr(
        232,
        "Inclusões de Cobre Nativo",
        M,
        0.65,
        [0.67, 0.40, 0.22],
    ),
    fr(
        233,
        "Pântano de Zeólita Porosa",
        E,
        0.48,
        [0.60, 0.68, 0.54],
    ),
    fr(
        234,
        "Afloramentos de Chabazita",
        A,
        0.50,
        [0.80, 0.70, 0.65],
    ),
    fr(235, "Campos de Hidroesponjas", E, 0.55, [0.76, 0.60, 0.40]),
    fr(
        236,
        "Planícies de Lâminas de Obsidiana",
        V,
        0.75,
        [0.10, 0.10, 0.12],
    ),
    fr(237, "Dunas de Cinza e Pomes", T, 0.65, [0.53, 0.51, 0.49]),
    fr(
        238,
        "Ermos de Cactos de Estilhaço",
        A,
        0.70,
        [0.39, 0.46, 0.38],
    ),
    fr(
        239,
        "Agulhas Cársticas de Fosforita",
        A,
        0.45,
        [0.70, 0.66, 0.54],
    ),
    fr(240, "Lodo Organofosforado", H, 0.50, [0.42, 0.45, 0.24]),
    fr(241, "Floresta Bioluminescente", E, 0.55, [0.13, 0.58, 0.60]),
    fr(
        242,
        "Mar de Pedra-Pomes Flutuante",
        O,
        0.40,
        [0.70, 0.71, 0.68],
    ),
    fr(
        243,
        "Fendas Hidrotermais de Basalto",
        V,
        0.70,
        [0.31, 0.27, 0.32],
    ),
    fr(
        244,
        "Praia Radioativa de Tório",
        R,
        0.50,
        [0.73, 0.71, 0.36],
    ),
    fr(
        245,
        "Penhascos do Embasamento Granítico",
        A,
        0.40,
        [0.63, 0.56, 0.55],
    ),
    fr(
        246,
        "Planície de Juncos de Tório",
        R,
        0.60,
        [0.47, 0.60, 0.26],
    ),
    fr(
        247,
        "Planícies de Cristais de Kernita",
        A,
        0.60,
        [0.88, 0.90, 0.84],
    ),
    fr(248, "Deserto de Sal de Borato", A, 0.70, [0.92, 0.82, 0.72]),
    fr(
        249,
        "Camadas de Caliche e Nitrato",
        A,
        0.65,
        [0.79, 0.75, 0.62],
    ),
    fr(
        250,
        "Cristas de Olivina Serpentinizada",
        T,
        0.45,
        [0.34, 0.46, 0.33],
    ),
    fr(251, "Penhascos de Peridotito", T, 0.50, [0.42, 0.50, 0.25]),
    fr(
        252,
        "Planícies de Musgo Magnesiano",
        E,
        0.55,
        [0.42, 0.60, 0.42],
    ),
    fr(
        253,
        "Yardangs de Loess Endurecido",
        A,
        0.50,
        [0.78, 0.65, 0.44],
    ),
    fr(
        254,
        "Planícies de Juncos Assobiantes",
        E,
        0.45,
        [0.65, 0.63, 0.36],
    ),
    fr(
        255,
        "Dunas de Sal de Kieserita",
        A,
        0.75,
        [0.85, 0.80, 0.74],
    ),
    fr(256, "Cristas de Xisto Azul", T, 0.30, [0.25, 0.34, 0.52]),
    fr(
        257,
        "Penhascos Metamórficos de Jadeíta",
        T,
        0.38,
        [0.34, 0.58, 0.46],
    ),
    fr(
        258,
        "Planícies de Alta Pressão",
        D,
        0.45,
        [0.45, 0.47, 0.54],
    ),
    fr(
        259,
        "Colinas de Pó de Buckyball",
        H,
        0.45,
        [0.22, 0.20, 0.24],
    ),
    fr(
        260,
        "Planícies de Lubrificante de Fulereno",
        H,
        0.55,
        [0.30, 0.29, 0.25],
    ),
    fr(
        261,
        "Plataforma de Gelo de Formaldeído",
        C,
        0.10,
        [0.78, 0.81, 0.72],
    ),
    fr(262, "Lodo de Hidrocarbonetos", H, 0.20, [0.24, 0.17, 0.11]),
    fr(
        263,
        "Cavernas de Formaldeído Criogênico",
        C,
        0.05,
        [0.60, 0.69, 0.62],
    ),
    fr(
        264,
        "Cristas de Veios de Electrum",
        M,
        0.55,
        [0.80, 0.71, 0.40],
    ),
    fr(
        265,
        "Placeres de Ouro e Quartzo",
        A,
        0.50,
        [0.86, 0.73, 0.30],
    ),
    fr(
        266,
        "Picos de Eclogito de Granada",
        T,
        0.60,
        [0.53, 0.14, 0.20],
    ),
    fr(267, "Vales Verdes de Onfacita", E, 0.50, [0.26, 0.56, 0.31]),
    fr(268, "Crosta de Dunito", T, 0.70, [0.49, 0.54, 0.24]),
];

const H: BiomeClass = BiomeClass::HydrocarbonWorld;
const M: BiomeClass = BiomeClass::MetallicWorld;
const O: BiomeClass = BiomeClass::OceanIceWorld;
const V: BiomeClass = BiomeClass::VolcanicWorld;
const C: BiomeClass = BiomeClass::CryoVolatileWorld;
const T: BiomeClass = BiomeClass::TidalLockedWorld;
const A: BiomeClass = BiomeClass::HyperAridWorld;
const D: BiomeClass = BiomeClass::DenseAtmosphereWorld;
const R: BiomeClass = BiomeClass::RadiationWorld;
const E: BiomeClass = BiomeClass::ExoticBiosphere;

pub struct BiomeGenerator {
    seed: u64,
}

impl BiomeGenerator {
    pub const fn new(seed: u64) -> Self {
        Self { seed }
    }

    pub fn sample(&self, position: Vec3d) -> Biome {
        let distance = position.length();
        if distance == 0.0 {
            // Stable temperate fallback for the degenerate planet center.
            return Biome::from_surface_id(5).expect("legacy temperate biome in catalog");
        }
        if super::twilight::locked(self.seed) {
            return super::twilight::biome(self.seed, position);
        }
        // Scale with the planet, on the unit sphere, so regions stay continental
        // at any radius and one radial column always has a single biome.
        let d = Vec3d::new(
            position.x / distance,
            position.y / distance,
            position.z / distance,
        );
        let mut field = (value_noise(self.seed, 0x5245_4731, d, 2.1)
            + value_noise(self.seed, 0x5245_4732, d, 4.7) * 0.5
            + value_noise(self.seed, 0x5245_4733, d, 10.3) * 0.25)
            / 1.75;
        // A little ground-scale detail keeps borders from reading as curves.
        let ground = Vec3d::new(d.x * 4e6, d.y * 4e6, d.z * 4e6);
        let mut edge = value_noise(self.seed, 0x5245_4734, ground, 1.0 / 1_500.0) * 0.04;
        // Newest worlds break the continental blocks: two fast octaves turn
        // one endless biome into a mosaic of regions tens of kilometres wide.
        if super::formation::geology(self.seed) {
            field += (value_noise(self.seed, 0x5245_4735, d, 26.0) * 0.30
                + value_noise(self.seed, 0x5245_4736, d, 58.0) * 0.16)
                / 1.75;
            // Ground-scale octaves: regions of a few kilometres, with a
            // ragged border instead of a clean continental curve.
            edge += value_noise(self.seed, 0x5245_4739, ground, 1.0 / 220.0) * 0.02;
        }
        let warmth = (1.0 - 2.0 * d.y.abs()) * 0.25 + field + edge;
        // Logistic spread gives each allowed biome a comparable share.
        let mut quantile = 1.0 / (1.0 + (-warmth / 0.17).exp());
        if super::formation::geology(self.seed) {
            // Shift the palette position at ground scale: the logistic
            // compresses small warmth swings, so adding the octaves before it
            // left whole continents in one bucket. A few kilometres each.
            quantile += value_noise(self.seed, 0x5245_4737, ground, 1.0 / 4_500.0) * 0.46
                + value_noise(self.seed, 0x5245_4738, ground, 1.0 / 1_400.0) * 0.26;
        }
        let quantile = quantile.clamp(0.0, 0.999);
        let palette = super::planet_class::palette_of(self.seed);
        if super::formation::scenic(self.seed) && palette.len() > 4 {
            // 2-D climate selection with feathered ecotone dither so adjacent
            // regions share both temperature and humidity (never jumping straight
            // from humid rainforest to white borate salt flats).
            let dither_t = value_noise(self.seed, 0x4543_4f31, ground, 1.0 / 26.0) * 0.032;
            let dither_h = value_noise(self.seed, 0x4543_4f32, ground, 1.0 / 26.0) * 0.038;
            let hum_raw = value_noise(self.seed, 0x4855_4d31, d, 3.4) * 0.50
                + value_noise(self.seed, 0x4855_4d32, ground, 1.0 / 3_200.0) * 0.34
                + value_noise(self.seed, 0x4855_4d33, ground, 1.0 / 850.0) * 0.16;
            let hum_q = (1.0 / (1.0 + (-hum_raw / 0.24).exp()) + dither_h).clamp(0.0, 1.0);
            let temp_q = (quantile + dither_t).clamp(0.0, 1.0);
            let (mut t_lo, mut t_hi, mut h_lo, mut h_hi) = (1.0_f64, 0.0_f64, 1.0_f64, 0.0_f64);
            for b in palette {
                let def = b.def();
                t_lo = t_lo.min(def.temperature);
                t_hi = t_hi.max(def.temperature);
                h_lo = h_lo.min(def.humidity);
                h_hi = h_hi.max(def.humidity);
            }
            let target_t = t_lo + (t_hi - t_lo) * temp_q;
            let target_h = h_lo + (h_hi - h_lo) * hum_q;
            let mut best = palette[0];
            let mut best_d2 = f64::MAX;
            for &b in palette {
                let def = b.def();
                let dt = def.temperature - target_t;
                let dh = (def.humidity - target_h) * 0.92;
                let d2 = dt * dt + dh * dh;
                if d2 < best_d2 {
                    best_d2 = d2;
                    best = b;
                }
            }
            return best;
        }
        palette[((quantile * palette.len() as f64) as usize).min(palette.len() - 1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn twenty_new_biomes_are_reachable_and_do_not_reuse_flora_ids() {
        for id in 140..=159 {
            let biome = Biome::from_surface_id(id).unwrap();
            assert_eq!(
                Biome::from_climate(biome.def().temperature, biome.def().humidity).surface_id(),
                id
            );
            assert!(!(130..=133).contains(&biome.surface_id()));
        }
    }

    #[test]
    fn climate_matrix_has_all_four_legacy_biomes() {
        assert_eq!(Biome::from_climate(0.1, 0.1).name(), "Tundra Congelada");
        assert_eq!(Biome::from_climate(0.8, 0.1).surface_id(), 12);
        assert_eq!(Biome::from_climate(0.7, 0.9).surface_id(), 18);
        assert_eq!(Biome::from_climate(0.5, 0.4).surface_id(), 5);
    }

    #[test]
    fn same_seed_and_coordinates_same_biome() {
        let generator = BiomeGenerator::new(8);
        let p = Vec3d::new(-3_000_000.0, 20_000.0, 5_000.0);
        assert_eq!(generator.sample(p), generator.sample(p));
    }

    #[test]
    fn catalog_has_233_unique_ids_and_names() {
        assert_eq!(CATALOG.len(), 233);
        for (i, a) in CATALOG.iter().enumerate() {
            for b in CATALOG[i + 1..].iter() {
                assert_ne!(a.id, b.id, "duplicate id {} and {}", a.name, b.name);
                assert_ne!(a.name, b.name, "duplicate name for ids {} {}", a.id, b.id);
            }
        }
    }

    #[test]
    fn surface_id_roundtrip_and_legacy_colors() {
        for biome in CATALOG.iter() {
            assert_eq!(Biome::from_surface_id(biome.id).unwrap().name(), biome.name);
        }
        assert_eq!(
            Biome::from_surface_id(5).unwrap().color_rgb(),
            [0.50, 0.40, 0.29]
        );
        assert_eq!(
            Biome::from_surface_id(10).unwrap().color_rgb(),
            [0.74, 0.80, 0.84]
        );
        assert_eq!(
            Biome::from_surface_id(12).unwrap().color_rgb(),
            [0.62, 0.56, 0.42]
        );
        assert_eq!(
            Biome::from_surface_id(18).unwrap().color_rgb(),
            [0.31, 0.36, 0.21]
        );
    }

    #[test]
    fn colors_stay_in_unit_range() {
        for biome in CATALOG.iter() {
            let c = Biome {
                index: CATALOG.iter().position(|d| d.id == biome.id).unwrap(),
            }
            .color_rgb();
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)));
        }
    }
}
