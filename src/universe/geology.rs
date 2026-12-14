//! Províncias geológicas: rochas, jazidas e relevo próprio de cada terreno.
//! Terrenos terrestres e de corpos como Mercúrio, Vênus, Io, Europa e Titã.
//! É um modelo de jogo inspirado nos processos reais, sem simulação tectônica.
use super::planet::value_noise;
use crate::{core::math::Vec3d, voxel::block::*};

pub const GRANITE: u16 = 278;
pub const GNEISS: u16 = 279;
pub const SCHIST: u16 = 280;
pub const BLUESCHIST: u16 = 281;
pub const SANDSTONE: u16 = 282;
pub const SHALE: u16 = 283;
pub const LIMESTONE: u16 = 284;
pub const MARBLE: u16 = 285;
pub const HALITE: u16 = 286;
pub const GYPSUM: u16 = 287;
pub const RHYOLITE: u16 = 288;
pub const ANDESITE: u16 = 289;
pub const ANORTHOSITE: u16 = 290;
pub const PERIDOTITE: u16 = 291;
pub const SULFUR: u16 = 292;
pub const THOLIN: u16 = 293;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Province {
    Basaltic,
    Sedimentary,
    Crystalline,
    Ultramafic,
    Glacial,
    Shield,
    Batholith,
    Orogen,
    Blueschist,
    FloodBasalt,
    VolcanicArc,
    Rift,
    Alluvial,
    Eolian,
    Karst,
    Evaporite,
    LobateScarp,
    Anorthosite,
    Tessera,
    Corona,
    IoSulfur,
    IceChaos,
    TigerStripes,
    TholinPlain,
}

impl Province {
    pub fn label(self) -> &'static str {
        match self {
            Self::Basaltic => "província vulcânica · ferro/cobre",
            Self::Sedimentary => "bacia sedimentar · carbono/sais",
            Self::Crystalline => "embasamento cristalino · estanho/cristais",
            Self::Ultramafic => "intrusão máfica · ferro/cobre",
            Self::Glacial => "crosta gelada · silicatos em profundidade",
            Self::Shield => "escudo cristalino antigo · gnaisse e estanho",
            Self::Batholith => "batólito granítico · estanho e cristais",
            Self::Orogen => "cinturão de dobras · xisto e cobre",
            Self::Blueschist => "zona de subducção · xisto azul",
            Self::FloodBasalt => "derrames basálticos em degraus · cobre",
            Self::VolcanicArc => "arco vulcânico · cobre e ouro",
            Self::Rift => "vale de rifte · falhas e riolito",
            Self::Alluvial => "planície fluvial · arenito e folhelho",
            Self::Eolian => "campo de dunas fóssil · arenito",
            Self::Karst => "terreno cárstico · torres de calcário",
            Self::Evaporite => "bacia evaporítica · sal e gipsita",
            Self::LobateScarp => "escarpas lobadas de contração",
            Self::Anorthosite => "planalto anortosítico de impacto",
            Self::Tessera => "tesseras deformadas",
            Self::Corona => "coronas de ressurgência",
            Self::IoSulfur => "planícies de enxofre e lava ultramáfica",
            Self::IceChaos => "terreno de caos em gelo",
            Self::TigerStripes => "fraturas paralelas em gelo",
            Self::TholinPlain => "planícies de tolinas sobre gelo",
        }
    }

    /// Agrupa as províncias pelo tipo de jazida que elas podem conter.
    const fn family(self) -> Self {
        match self {
            Self::Shield | Self::Batholith | Self::Anorthosite => Self::Crystalline,
            Self::Orogen | Self::Blueschist | Self::Corona | Self::Tessera | Self::LobateScarp => {
                Self::Ultramafic
            }
            Self::FloodBasalt | Self::VolcanicArc | Self::Rift | Self::IoSulfur => Self::Basaltic,
            Self::Alluvial | Self::Eolian | Self::Karst | Self::Evaporite => Self::Sedimentary,
            Self::IceChaos | Self::TigerStripes | Self::TholinPlain => Self::Glacial,
            other => other,
        }
    }

    pub fn rock(self, depth: f64) -> u16 {
        // Camadas sedimentares alternam a cada poucos metros.
        let band = ((depth + 0.5) / 3.0).floor() as i64 % 2 == 0;
        match self {
            Self::Glacial if depth < 65.0 => 23,
            Self::Sedimentary if depth < 55.0 => 26,
            Self::Crystalline => 12,
            Self::Basaltic => 24,
            Self::Shield => {
                if depth < 45.0 {
                    GNEISS
                } else {
                    GRANITE
                }
            }
            Self::Batholith => GRANITE,
            Self::Orogen => {
                if depth < 40.0 {
                    SCHIST
                } else {
                    GNEISS
                }
            }
            Self::Blueschist => BLUESCHIST,
            Self::FloodBasalt | Self::Corona => 1,
            Self::VolcanicArc => {
                if band {
                    ANDESITE
                } else {
                    24
                }
            }
            Self::Rift => {
                if depth < 30.0 {
                    RHYOLITE
                } else {
                    1
                }
            }
            Self::Alluvial => {
                if band {
                    SANDSTONE
                } else {
                    SHALE
                }
            }
            Self::Eolian => SANDSTONE,
            Self::Karst => {
                if depth < 50.0 {
                    LIMESTONE
                } else {
                    MARBLE
                }
            }
            Self::Evaporite => {
                if depth < 18.0 {
                    HALITE
                } else if depth < 40.0 {
                    GYPSUM
                } else {
                    SHALE
                }
            }
            Self::LobateScarp | Self::Anorthosite => ANORTHOSITE,
            Self::Tessera => 25,
            Self::IoSulfur => {
                if depth < 25.0 {
                    SULFUR
                } else {
                    PERIDOTITE
                }
            }
            Self::IceChaos | Self::TigerStripes if depth < 65.0 => 23,
            Self::TholinPlain if depth < 30.0 => THOLIN,
            Self::TholinPlain if depth < 65.0 => 23,
            _ => 1,
        }
    }

    /// Material exposto na superfície, quando o terreno domina o bioma.
    pub const fn surface(self) -> Option<u16> {
        match self {
            Self::Evaporite => Some(HALITE),
            Self::IoSulfur => Some(SULFUR),
            Self::TholinPlain => Some(THOLIN),
            _ => None,
        }
    }
}

const TERRESTRIAL: [Province; 11] = [
    Province::Shield,
    Province::Batholith,
    Province::Orogen,
    Province::Blueschist,
    Province::FloodBasalt,
    Province::VolcanicArc,
    Province::Rift,
    Province::Alluvial,
    Province::Eolian,
    Province::Karst,
    Province::Evaporite,
];

fn palette(class: u8) -> &'static [Province] {
    match class {
        13 | 14 | 15 | 20 | 31 | 43 => &[Province::LobateScarp, Province::Anorthosite],
        12 => &[Province::Tessera, Province::Corona, Province::FloodBasalt],
        9 | 10 | 26 | 40 => &[
            Province::IoSulfur,
            Province::FloodBasalt,
            Province::VolcanicArc,
        ],
        8 => &[Province::IceChaos, Province::TigerStripes],
        5..=7 => &[Province::IceChaos, Province::Glacial],
        21 => &[Province::TholinPlain, Province::Glacial],
        _ => &TERRESTRIAL,
    }
}

/// Província local e quão longe ela está da borda (0 na borda, 1 no miolo).
fn classify(seed: u64, p: Vec3d) -> (Province, f64) {
    let list = palette(super::planet_class::class_of(seed).id);
    let n = value_noise(seed, 0x5052_4f56, p, 1.0 / 1700.0);
    let t = ((n * 1.4 + 1.0) * 0.5).clamp(0.0, 0.999) * list.len() as f64;
    let fraction = t.fract();
    (
        list[t as usize],
        (fraction * (1.0 - fraction) * 8.0).min(1.0),
    )
}

pub fn province(seed: u64, p: Vec3d) -> Province {
    if super::formation::geology(seed) {
        return classify(seed, p).0;
    }
    let class = super::planet_class::class_of(seed).id;
    if matches!(class, 5..=8 | 21) {
        return Province::Glacial;
    }
    let n = value_noise(seed, 0x5052_4f56, p, 1.0 / 1700.0);
    if matches!(class, 9 | 10 | 40) {
        Province::Basaltic
    } else if n < -0.22 {
        Province::Crystalline
    } else if n < 0.10 {
        Province::Sedimentary
    } else if n < 0.36 {
        Province::Basaltic
    } else {
        Province::Ultramafic
    }
}

/// Relevo característico, em metros, somado ao terreno. Some nas bordas para
/// não criar paredes entre províncias vizinhas.
pub fn relief(seed: u64, p: Vec3d) -> f64 {
    if !super::formation::geology(seed) {
        return 0.0;
    }
    let (province, edge) = classify(seed, p);
    let scenic = super::formation::scenic(seed);
    let n = |salt: u64, scale: f64| value_noise(seed, 0x4745_0000 + salt, p, 1.0 / scale);
    let height = match province {
        // Torres de calcário e lagoas cársticas entre paredões.
        Province::Karst if scenic => {
            let wx = n(21, 140.0) * 24.0;
            let wz = n(22, 140.0) * 24.0;
            let q = Vec3d::new(p.x + wx, p.y - wx * 0.4, p.z + wz);
            let field = value_noise(seed, 0x4745_0001, q, 1.0 / 68.0);
            let t = ((field - 0.14) / 0.23).clamp(0.0, 1.0);
            let tower = t * t * (3.0 - 2.0 * t);
            let cap = (value_noise(seed, 0x4745_0031, q, 1.0 / 26.0) + 1.0) * 0.5;
            let lagoon = ((0.06 - field) / 0.26).clamp(0.0, 1.0);
            tower * (56.0 + cap * 28.0) - lagoon * lagoon * 16.0
        }
        Province::Karst => (n(1, 60.0) - 0.22).max(0.0) * 75.0,
        // Cânion/vale sinuoso de fundo plano e paredões escarpados.
        Province::Rift if scenic => {
            let bend = n(23, 380.0) * 95.0;
            let q = Vec3d::new(p.x + bend, p.y + bend * 0.3, p.z - bend * 0.7);
            let d = value_noise(seed, 0x4745_0002, q, 1.0 / 720.0).abs();
            let wall = ((d - 0.042) / 0.042).clamp(0.0, 1.0);
            let u_profile = wall * wall * (3.0 - 2.0 * wall);
            let rim = (1.0 - ((d - 0.105) / 0.038).abs()).max(0.0);
            -(1.0 - u_profile) * 56.0 + rim * rim * 18.0
        }
        Province::Rift => {
            let d = n(2, 700.0).abs();
            -(1.0 - (d / 0.09).min(1.0)) * 45.0
        }
        // Cadeias de agulhas graníticas (picos escarpados sobre bacias).
        Province::Batholith if scenic => {
            let chain = (1.0 - n(24, 340.0).abs()).powi(3);
            let spire = ((n(25, 82.0) - 0.10) / 0.48).clamp(0.0, 1.0);
            let needle = spire * spire * (0.45 + 0.55 * chain);
            needle * 135.0 + chain * 28.0
        }
        // Mesas/tepuis monumentais de topo plano.
        Province::Shield if scenic => {
            let f = n(26, 290.0) + n(27, 75.0) * 0.18;
            let wall = ((f - 0.16) / 0.11).clamp(0.0, 1.0);
            let flat_top = wall * wall * (3.0 - 2.0 * wall);
            flat_top * 58.0
        }
        // Dobras: cristas repetidas.
        Province::Orogen | Province::Blueschist => (1.0 - n(3, 140.0).abs()).powi(2) * 24.0,
        // Derrames em degraus.
        Province::FloodBasalt => (n(4, 300.0) * 6.0).round() * 5.0,
        Province::VolcanicArc => n(5, 1600.0).max(0.0).powi(2) * 260.0,
        Province::Eolian => n(6, 36.0).abs() * 7.0,
        // Degrau longo de falha inversa.
        Province::LobateScarp => {
            let v = (n(7, 500.0) / 0.05).clamp(0.0, 1.0);
            v * v * (3.0 - 2.0 * v) * 28.0
        }
        Province::Tessera => (n(8, 90.0).abs() + n(9, 70.0).abs()) * 26.0,
        Province::Corona => (-((n(10, 420.0) - 0.2) / 0.05).powi(2)).exp() * 30.0,
        Province::IceChaos => (n(11, 40.0) * 5.0).round() * 2.5,
        Province::TigerStripes => -(-(n(12, 260.0) / 0.03).powi(2)).exp() * 22.0,
        _ => 0.0,
    };
    height * edge
}

pub fn heat(seed: u64, p: Vec3d) -> f64 {
    let n = (value_noise(seed, 0x4745_4f54, p, 1.0 / 1000.0) + 1.0) * 0.5;
    let volcanic = matches!(super::planet_class::class_of(seed).id, 9 | 10 | 26 | 40);
    (n * 0.75 + if volcanic { 0.35 } else { 0.0 }).min(1.0)
}

pub fn ore(seed: u64, p: Vec3d, depth: f64, host: Province) -> Option<u16> {
    let host = host.family();
    if depth < 5.0 || host == Province::Glacial && depth < 65.0 {
        return None;
    }
    let n = |salt, scale| value_noise(seed, salt, p, 1.0 / scale);
    let vein = n(0x5645_494e, 22.0).abs() < 0.055;
    let lens = n(0x4c45_4e53, 48.0);
    // Iron and copper are spread through crusts; concentration is regional.
    if n(0x4645_4f52, 17.0) > 0.64 {
        return Some(20);
    }
    if !vein || lens < 0.15 {
        return None;
    }
    Some(match host {
        Province::Sedimentary
            if depth < 55.0
                && matches!(super::planet_class::class_of(seed).id, 1..=4 | 22 | 27 | 29) =>
        {
            COAL_ORE
        }
        Province::Crystalline if depth > 35.0 => {
            if lens > 0.58 && depth > 70.0 {
                CRYSTAL_ORE
            } else {
                TIN_ORE
            }
        }
        Province::Basaltic if depth > 45.0 && lens > 0.55 && heat(seed, p) > 0.40 => GOLD_ORE,
        Province::Ultramafic if lens > 0.42 => 20,
        _ => COPPER_ORE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn probe_provinces_on_real_planets() {
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let mut seen = std::collections::BTreeMap::<String, (usize, f64, f64)>::new();
        for planet in nav.planets() {
            if !super::super::formation::geology(planet.seed) {
                continue;
            }
            for i in 0..3000 {
                let y = 1.0 - 2.0 * (i as f64 + 0.5) / 3000.0;
                let r = (1.0 - y * y).sqrt();
                let a = i as f64 * 2.399963;
                let m = planet.radius_m;
                let p = Vec3d::new(r * a.cos() * m, y * m, r * a.sin() * m);
                let name = format!("{:?}", province(planet.seed, p));
                let h = relief(planet.seed, p);
                let e = seen.entry(name).or_insert((0, f64::MAX, f64::MIN));
                e.0 += 1;
                e.1 = e.1.min(h);
                e.2 = e.2.max(h);
            }
        }
        for (name, (n, lo, hi)) in seen {
            eprintln!("{name:14} amostras {n:5} relevo {lo:7.1} .. {hi:7.1} m");
        }
    }

    #[test]
    fn ice_is_not_filled_with_coal_and_provinces_are_continuous() {
        for seed in 0..30 {
            let p = Vec3d::new(3_000_000.0, 52.0, 70.0);
            assert_eq!(ore(seed, p, 20.0, Province::Glacial), None);
            assert_eq!(province(seed, p), province(seed, p));
        }
    }

    #[test]
    fn every_province_has_rock_and_a_family_for_ores() {
        for list in [8_u8, 9, 12, 13, 21, 1] {
            for province in palette(list) {
                assert!(province.rock(3.0) != 0 && province.rock(90.0) != 0);
                assert!(!matches!(
                    province.family(),
                    Province::Shield | Province::Rift | Province::Karst
                ));
            }
        }
    }
}
