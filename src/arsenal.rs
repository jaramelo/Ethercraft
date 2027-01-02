//! Ten charges, missiles and what they blow up, a canister for every element, fire tools and the beacons that
//! call the giants: names and numbers only, `game::{blast, gas, fire, colossi}`
//! put them to work.

use crate::{crafting::{exact, Recipe}, simulation::enemies::EnemyKind};

pub const FIRST: u16 = 3000;
pub const BEACON_FIRST: u16 = 3010;
pub const LIGHTER: u16 = 3015;
pub const EXTINGUISHER: u16 = 3016;
/// Tube that fires `MISSILES`.
pub const LAUNCHER: u16 = 3017;
pub const MISSILE_FIRST: u16 = 3018;
/// Blood of a colossus.
pub const BLOOD: u16 = 3024;
pub const SPIDER_FIRST: u16 = 3025;
pub const COMETS: u16 = 3029;
pub const VOLCANO: u16 = 3030;
/// `GAS_BASE + z`.
pub const GAS_BASE: u16 = 3100;
const LAST: u16 = GAS_BASE + 118;

pub struct Charge {
    pub name: &'static str,
    /// Radius of the hole, metres.
    pub hole: f64,
    /// How far the wave hurts, and how much at its middle.
    pub wave: f64,
    pub harm: f64,
    /// What it does to a giant.
    pub power: f64,
    pub fuse: f64,
    /// Things set on fire around.
    pub sparks: u32,
    pub tint: [f32; 3],
}

pub const TNT: usize = 0;
#[cfg(test)]
pub const BUNDLE: usize = 1;
pub const CLUSTER: usize = 2;
pub const INCENDIARY: usize = 3;
pub const THERMOBARIC: usize = 4;
pub const CRYO: usize = 5;
pub const PULSE: usize = 6;
pub const PIERCER: usize = 7;
pub const METEOR: usize = 8;
pub const NUCLEAR: usize = 9;
/// The first ones are things to throw; the others only go off.
const THROWN: usize = 10;
const MISSILE: usize = 10;
pub const SHELL: usize = 11;
pub const LAVA: usize = 12;
pub const STONE: usize = 13;
pub const COMET: usize = 14;
const BLOODY: usize = 15;

const fn charge(name: &'static str, hole: f64, wave: f64, harm: f64, power: f64, fuse: f64, sparks: u32, tint: [f32; 3]) -> Charge {
    Charge { name, hole, wave, harm, power, fuse, sparks, tint }
}

pub const CHARGES: [Charge; 16] = [
    charge("TNT", 5.0, 14.0, 60.0, 150.0, 4.0, 6, [0.85, 0.20, 0.16]),
    charge("Feixe de dinamite", 8.0, 22.0, 90.0, 400.0, 5.0, 12, [0.80, 0.42, 0.22]),
    charge("Bomba de fragmentação", 3.5, 12.0, 45.0, 90.0, 3.0, 4, [0.45, 0.48, 0.30]),
    charge("Bomba incendiária", 2.5, 12.0, 30.0, 120.0, 3.0, 400, [0.95, 0.50, 0.10]),
    charge("Bomba termobárica", 11.0, 46.0, 130.0, 1200.0, 5.0, 90, [0.90, 0.75, 0.55]),
    charge("Bomba criogênica", 13.0, 22.0, 40.0, 300.0, 4.0, 0, [0.55, 0.85, 1.00]),
    charge("Bomba de pulso", 0.0, 60.0, 0.0, 700.0, 3.0, 0, [0.45, 0.55, 1.00]),
    charge("Perfuradora antibunker", 7.0, 18.0, 80.0, 2500.0, 5.0, 8, [0.40, 0.42, 0.46]),
    charge("Farol de meteoro", 18.0, 90.0, 200.0, 5000.0, 7.0, 160, [0.60, 0.36, 0.22]),
    charge("Ogiva nuclear", 42.0, 400.0, 900.0, 16000.0, 12.0, 1500, [0.90, 0.85, 0.20]),
    charge("Míssil explosivo", 4.0, 13.0, 85.0, 140.0, 0.0, 10, [0.55, 0.60, 0.50]),
    charge("Obus Égide", 1.6, 7.0, 24.0, 60.0, 0.0, 0, [1.00, 0.70, 0.30]),
    charge("Bomba de lava", 2.2, 9.0, 32.0, 90.0, 0.0, 30, [1.00, 0.42, 0.10]),
    charge("Meteorito", 2.5, 12.0, 45.0, 250.0, 0.0, 12, [0.80, 0.55, 0.35]),
    charge("Cometa", 9.0, 42.0, 130.0, 2500.0, 0.0, 120, [0.75, 0.85, 1.00]),
    charge("Míssil de sangue", 6.0, 17.0, 95.0, 4500.0, 0.0, 160, [0.75, 0.05, 0.08]),
];

/// What the launcher takes: name and charge.
pub const MISSILES: [(&str, usize); 6] = [
    ("Míssil explosivo", MISSILE),
    ("Míssil incendiário", INCENDIARY),
    ("Míssil criogênico", CRYO),
    ("Míssil de pulso", PULSE),
    ("Míssil antibunker", PIERCER),
    ("Míssil de sangue de colosso", BLOODY),
];

pub const SPIDERS: [EnemyKind; 4] = [EnemyKind::SpiderCannon, EnemyKind::SpiderMissile, EnemyKind::SpiderFlame, EnemyKind::SpiderCryo];

pub const BEACONS: [&str; 5] = [
    "Farol: Sentinela de Basalto (60 blocos)",
    "Farol: Portador de Ferro (250 blocos)",
    "Farol: Jardim Andante (1200 blocos)",
    "Farol: Atlas-Zero (10000 blocos)",
    "Farol: Leviatã Milenar (1000 blocos)",
];

pub const fn in_range(id: u16) -> bool {
    id >= FIRST && id <= LAST
}

pub fn ids() -> impl Iterator<Item = u16> {
    (FIRST..=VOLCANO).chain(GAS_BASE + 1..=LAST)
}

pub fn charge_of(id: u16) -> Option<usize> {
    id.checked_sub(FIRST).map(usize::from).filter(|k| *k < THROWN)
}

fn missile_of(id: u16) -> Option<usize> {
    id.checked_sub(MISSILE_FIRST).map(usize::from).filter(|k| *k < MISSILES.len())
}

pub fn spider_of(id: u16) -> Option<usize> {
    id.checked_sub(SPIDER_FIRST).map(usize::from).filter(|k| *k < SPIDERS.len())
}

pub fn gas_of(id: u16) -> Option<u8> {
    id.checked_sub(GAS_BASE).filter(|z| (1..=118).contains(z)).map(|z| z as u8)
}

/// Name and shelf.
pub fn definition(id: u16) -> Option<(String, &'static str)> {
    if let Some(k) = charge_of(id) {
        return Some((CHARGES[k].name.into(), "Explosivos"));
    }
    if let Some(z) = gas_of(id) {
        let g = element(z);
        return Some((format!("Cilindro de {} ({})", g.name, g.formula()), "Gases"));
    }
    if let Some(k) = missile_of(id) {
        return Some((MISSILES[k].0.into(), if k == 5 { "Sangue de colosso" } else { "Mísseis" }));
    }
    if let Some(k) = spider_of(id) {
        return Some((format!("Baliza: {}", crate::simulation::enemies::spec(SPIDERS[k]).name), "Robôs de guerra"));
    }
    match id {
        LIGHTER => Some(("Maçarico".into(), "Fogo")),
        EXTINGUISHER => Some(("Extintor".into(), "Fogo")),
        LAUNCHER => Some(("Lança-mísseis".into(), "Mísseis")),
        BLOOD => Some(("Sangue de colosso".into(), "Sangue de colosso")),
        COMETS => Some(("Chuva de cometas".into(), "Céu e vulcões")),
        VOLCANO => Some(("Semente de vulcão".into(), "Céu e vulcões")),
        _ => BEACONS.get(usize::from(id.checked_sub(BEACON_FIRST)?)).map(|n| ((*n).into(), "Colossos")),
    }
}

pub fn color(id: u16) -> [f32; 3] {
    if let Some(k) = charge_of(id) {
        return CHARGES[k].tint;
    }
    if let Some(z) = gas_of(id) {
        return element(z).flame;
    }
    if let Some(k) = missile_of(id) {
        return CHARGES[MISSILES[k].1].tint;
    }
    if let Some(k) = spider_of(id) {
        return crate::simulation::enemies::spec(SPIDERS[k]).color;
    }
    match id {
        LAUNCHER => [0.34, 0.40, 0.28],
        BLOOD => [0.70, 0.03, 0.06],
        COMETS => [0.60, 0.80, 1.00],
        VOLCANO => [0.95, 0.35, 0.08],
        LIGHTER => [1.0, 0.55, 0.15],
        EXTINGUISHER => [0.86, 0.14, 0.12],
        _ => [0.35, 0.85, 0.80],
    }
}

/// What is worth knowing before opening it.
pub fn note(id: u16) -> Option<String> {
    if let Some(k) = charge_of(id) {
        let c = &CHARGES[k];
        return Some(format!("Arremesse com o botão direito. Estopim: {:.0} s. Cratera: {:.0} m. Onda: {:.0} m.", c.fuse, c.hole, c.wave));
    }
    if let Some(k) = missile_of(id) {
        let c = &CHARGES[MISSILES[k].1];
        return Some(format!("Munição do lança-mísseis; botão direito escolhe este tipo. Persegue o alvo perto da mira. Cratera: {:.0} m. Onda: {:.0} m.", c.hole, c.wave));
    }
    let fixed = match id {
        LAUNCHER => "Botão esquerdo dispara, direito mira, R recarrega. Fere robôs, animais e colossos.",
        BLOOD => "Cura 40 de vida e enche o fôlego, mas irradia 4 mSv. Inflamável. Vira míssil, célula ou núcleo de energia.",
        COMETS => "Quarenta segundos de cometas: explodem, abrem crateras com minério e acendem fogo. Obras ficam de pé.",
        VOLCANO => "Faz nascer um vulcão ativo a 48 m. Não cobre blocos que já existem.",
        _ if spider_of(id).is_some() => "Chama uma aranha de guerra. Ela ataca colossos e, fora do criativo, você.",
        _ => "",
    };
    if !fixed.is_empty() {
        return Some(fixed.to_owned());
    }
    let g = element(gas_of(id)?);
    let boil = match g.boil {
        0.0 => "ebulição nunca medida".to_owned(),
        b if g.guessed => format!("ferve a cerca de {b:.0} K (previsto)"),
        b => format!("ferve a {b:.0} K"),
    };
    let mut text = format!("Z = {} · {:.3} u · {boil} · {:.2}× a densidade do ar.", g.z, g.mass, g.density(293.0));
    for (is, word) in [(g.burns(), "Inflamável."), (g.has(AIR_LIT), "Acende sozinho no ar."), (g.has(OXIDISER), "Alimenta o fogo."), (g.has(TOXIC), "Tóxico."), (g.has(RADIOACTIVE), "Radioativo."), (g.has(INERT), "Inerte.")] {
        if is {
            text.push(' ');
            text.push_str(word);
        }
    }
    Some(text)
}

// Traits of a gas.
pub const FLAMMABLE: u8 = 1;
pub const TOXIC: u8 = 2;
pub const RADIOACTIVE: u8 = 4;
pub const OXIDISER: u8 = 8;
pub const INERT: u8 = 16;
/// Burns as soon as it meets air.
pub const AIR_LIT: u8 = 32;

/// Charges and tools at the chemistry bench; a canister is filled with four
/// units of its own element, where the land gives any.
pub fn recipes() -> &'static [Recipe] {
    static ALL: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        use crate::{fabrication as f, tools as t};
        let make = |id: u16, parts: &[(u16, u16)]| {
            let parts: Vec<_> = parts.iter().map(|(id, n)| exact(*id, *n)).collect();
            Recipe { result: id, amount: 1, tier: 1, ingredients: Box::leak(parts.into_boxed_slice()) }
        };
        let (coal, iron, sulfur) = (t::COAL_LUMP, t::IRON_INGOT, f::el::S);
        let mut all = vec![
            make(FIRST, &[(coal, 3), (sulfur, 2)]),
            make(FIRST + 1, &[(FIRST, 3), (crate::items::HARVEST_BASE, 1)]),
            make(FIRST + 2, &[(FIRST, 2), (iron, 2)]),
            make(FIRST + 3, &[(coal, 4), (sulfur, 1), (crate::voxel::block::GLASS, 1)]),
            make(FIRST + 4, &[(FIRST + 1, 1), (FIRST + 3, 2), (iron, 1)]),
            make(FIRST + 5, &[(crate::comfort::FLASK_NITROGEN, 2), (iron, 1)]),
            make(FIRST + 6, &[(f::COPPER_COIL, 2), (f::CIRCUIT_BOARD, 1)]),
            make(FIRST + 7, &[(FIRST + 1, 2), (iron, 4)]),
            make(FIRST + 8, &[(f::POWER_CORE, 1), (f::SPECTRO_SENSOR, 1), (f::CIRCUIT_BOARD, 2)]),
            make(FIRST + 9, &[(f::element_item(92).expect("uranium is an item"), 12), (FIRST + 1, 2), (f::CIRCUIT_BOARD, 1)]),
            make(LIGHTER, &[(iron, 1), (coal, 1)]),
            make(EXTINGUISHER, &[(iron, 2), (t::WATER, 1)]),
            make(LAUNCHER, &[(iron, 6), (f::COPPER_COIL, 1), (f::CIRCUIT_BOARD, 1)]),
            make(COMETS, &[(FIRST + 8, 1), (BLOOD, 2)]),
            make(VOLCANO, &[(FIRST + 4, 1), (BLOOD, 2), (coal, 4)]),
            Recipe { amount: 3, ..make(t::ENERGY_CELL, &[(BLOOD, 1), (t::COPPER_INGOT, 1)]) },
            make(f::POWER_CORE, &[(BLOOD, 4), (f::CIRCUIT_BOARD, 1)]),
        ];
        let heads = [FIRST, FIRST + 3, FIRST + 5, FIRST + 6, FIRST + 7, BLOOD];
        all.extend(heads.iter().zip(MISSILE_FIRST..).map(|(head, id)| Recipe { amount: 2, ..make(id, &[(*head, 1), (iron, 1)]) }));
        all.extend((1..=118).filter_map(|z| Some(make(GAS_BASE + u16::from(z), &[(f::element_item(z)?, 4), (iron, 1)]))));
        all
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Gas {
    pub z: u8,
    pub symbol: &'static str,
    pub name: &'static str,
    pub mass: f64,
    /// Kelvin at one atmosphere (arsenic and carbon sublime); 0 = not known.
    pub boil: f64,
    /// The boiling point is a prediction, never measured.
    pub guessed: bool,
    /// Atoms in a molecule of its vapour.
    pub atoms: u8,
    traits: u8,
    /// Colour it gives to a flame or to a discharge.
    pub flame: [f32; 3],
}

impl Gas {
    pub fn has(&self, t: u8) -> bool {
        self.traits & t != 0
    }

    pub fn burns(&self) -> bool {
        self.has(FLAMMABLE | AIR_LIT)
    }

    pub fn formula(&self) -> String {
        let n = ["", "", "₂", "₃", "₄"][usize::from(self.atoms.min(4))];
        format!("{}{n}", self.symbol)
    }

    /// Temperature at which it leaves the canister.
    pub fn leaves_at(&self) -> f64 {
        // What has no known boiling point is given that of its neighbours.
        let boil = if self.boil > 0.0 { self.boil } else { 1400.0 };
        (boil * 1.05).max(293.0)
    }

    /// Against air at 293 K, by the ideal gas law.
    pub fn density(&self, kelvin: f64) -> f64 {
        self.mass * f64::from(self.atoms) / 28.96 * 293.0 / kelvin.max(1.0)
    }

    /// Colour of the gas itself; most have none and show only faintly.
    pub fn tint(&self, kelvin: f64) -> ([f32; 3], f32) {
        if kelvin > 800.0 {
            let heat = ((kelvin - 800.0) / 2200.0).min(1.0) as f32;
            return ([1.0, 0.25 + 0.6 * heat, 0.08 + 0.6 * heat * heat], 0.8);
        }
        match self.z {
            9 => ([0.88, 0.90, 0.50], 0.5),
            17 => ([0.66, 0.85, 0.22], 0.7),
            35 => ([0.62, 0.20, 0.08], 0.9),
            53 => ([0.50, 0.12, 0.62], 0.9),
            16 | 34 => ([0.85, 0.75, 0.25], 0.5),
            _ => (self.flame.map(|c| 0.6 + 0.4 * c), 0.22),
        }
    }
}

pub fn element(z: u8) -> Gas {
    let (symbol, name, mass, boil, atoms, traits, [r, g, b]) = TABLE[usize::from(z.clamp(1, 118)) - 1];
    Gas { z, symbol, name, mass, boil, guessed: matches!(z, 85 | 87 | 91 | 97..=99 | 112..=118), atoms, traits, flame: [r, g, b].map(|c| f32::from(c) / 255.0) }
}

type Row = (&'static str, &'static str, f64, f64, u8, u8, [u8; 3]);

const F: u8 = FLAMMABLE;
const X: u8 = TOXIC;
const R: u8 = RADIOACTIVE;
const O: u8 = OXIDISER;
const I: u8 = INERT;
const A: u8 = AIR_LIT;
const HOT: [u8; 3] = [255, 190, 110];

/// Symbol, name, atomic mass, boiling point (K), atoms, traits, flame.
const TABLE: [Row; 118] = [
    ("H", "Hidrogênio", 1.008, 20.27, 2, F, [170, 200, 255]),
    ("He", "Hélio", 4.003, 4.22, 1, I, [255, 190, 150]),
    ("Li", "Lítio", 6.94, 1603.0, 1, A, [255, 40, 60]),
    ("Be", "Berílio", 9.012, 2742.0, 1, F | X, [255, 255, 255]),
    ("B", "Boro", 10.81, 4200.0, 1, F, [90, 255, 90]),
    ("C", "Carbono", 12.011, 3915.0, 1, F, [255, 170, 70]),
    ("N", "Nitrogênio", 14.007, 77.36, 2, I, [190, 120, 255]),
    ("O", "Oxigênio", 15.999, 90.19, 2, O, [170, 200, 255]),
    ("F", "Flúor", 18.998, 85.03, 2, O | X, [255, 230, 160]),
    ("Ne", "Neônio", 20.18, 27.07, 1, I, [255, 80, 30]),
    ("Na", "Sódio", 22.99, 1156.0, 1, A | X, [255, 190, 20]),
    ("Mg", "Magnésio", 24.305, 1363.0, 1, F, [255, 255, 255]),
    ("Al", "Alumínio", 26.982, 2743.0, 1, F, [235, 240, 255]),
    ("Si", "Silício", 28.085, 3538.0, 1, F, HOT),
    ("P", "Fósforo", 30.974, 553.7, 4, A | X, [190, 255, 170]),
    ("S", "Enxofre", 32.06, 717.8, 2, F | X, [70, 90, 255]),
    ("Cl", "Cloro", 35.45, 239.11, 2, O | X, [150, 255, 110]),
    ("Ar", "Argônio", 39.95, 87.3, 1, I, [170, 90, 255]),
    ("K", "Potássio", 39.098, 1032.0, 1, A | X, [200, 130, 255]),
    ("Ca", "Cálcio", 40.078, 1757.0, 1, F, [255, 100, 40]),
    ("Sc", "Escândio", 44.956, 3109.0, 1, F, [255, 130, 60]),
    ("Ti", "Titânio", 47.867, 3560.0, 1, F, [240, 245, 255]),
    ("V", "Vanádio", 50.942, 3680.0, 1, X, [200, 220, 90]),
    ("Cr", "Cromo", 51.996, 2944.0, 1, X, [220, 230, 255]),
    ("Mn", "Manganês", 54.938, 2334.0, 1, X, [190, 240, 90]),
    ("Fe", "Ferro", 55.845, 3134.0, 1, F, [255, 180, 60]),
    ("Co", "Cobalto", 58.933, 3200.0, 1, X, [180, 200, 255]),
    ("Ni", "Níquel", 58.693, 3003.0, 1, X, [200, 210, 240]),
    ("Cu", "Cobre", 63.546, 2835.0, 1, 0, [30, 235, 130]),
    ("Zn", "Zinco", 65.38, 1180.0, 1, F | X, [130, 245, 215]),
    ("Ga", "Gálio", 69.723, 2673.0, 1, 0, [150, 120, 255]),
    ("Ge", "Germânio", 72.63, 3106.0, 1, 0, [180, 210, 255]),
    ("As", "Arsênio", 74.922, 887.0, 4, F | X, [110, 150, 255]),
    ("Se", "Selênio", 78.971, 958.0, 2, F | X, [60, 120, 255]),
    ("Br", "Bromo", 79.904, 332.0, 2, O | X, [255, 140, 70]),
    ("Kr", "Criptônio", 83.798, 119.93, 1, I, [225, 235, 255]),
    ("Rb", "Rubídio", 85.468, 961.0, 1, A, [220, 60, 160]),
    ("Sr", "Estrôncio", 87.62, 1650.0, 1, F, [255, 25, 35]),
    ("Y", "Ítrio", 88.906, 3203.0, 1, F, [255, 90, 80]),
    ("Zr", "Zircônio", 91.224, 4650.0, 1, F, [255, 240, 225]),
    ("Nb", "Nióbio", 92.906, 5017.0, 1, 0, [190, 225, 160]),
    ("Mo", "Molibdênio", 95.95, 4912.0, 1, 0, [200, 245, 130]),
    ("Tc", "Tecnécio", 98.0, 4538.0, 1, R, HOT),
    ("Ru", "Rutênio", 101.07, 4423.0, 1, X, HOT),
    ("Rh", "Ródio", 102.906, 3968.0, 1, 0, HOT),
    ("Pd", "Paládio", 106.42, 3236.0, 1, 0, HOT),
    ("Ag", "Prata", 107.868, 2435.0, 1, 0, [160, 255, 200]),
    ("Cd", "Cádmio", 112.414, 1040.0, 1, F | X, [255, 120, 70]),
    ("In", "Índio", 114.818, 2345.0, 1, X, [90, 70, 255]),
    ("Sn", "Estanho", 118.71, 2875.0, 1, 0, [170, 205, 255]),
    ("Sb", "Antimônio", 121.76, 1908.0, 4, F | X, [150, 220, 190]),
    ("Te", "Telúrio", 127.6, 1261.0, 2, F | X, [120, 220, 180]),
    ("I", "Iodo", 126.904, 457.4, 2, O | X, [190, 80, 255]),
    ("Xe", "Xenônio", 131.293, 165.05, 1, I, [110, 140, 255]),
    ("Cs", "Césio", 132.905, 944.0, 1, A, [130, 90, 255]),
    ("Ba", "Bário", 137.327, 2118.0, 1, F | X, [150, 255, 60]),
    ("La", "Lantânio", 138.905, 3737.0, 1, F, HOT),
    ("Ce", "Cério", 140.116, 3716.0, 1, F, [255, 220, 130]),
    ("Pr", "Praseodímio", 140.908, 3403.0, 1, F, HOT),
    ("Nd", "Neodímio", 144.242, 3347.0, 1, F, HOT),
    ("Pm", "Promécio", 145.0, 3273.0, 1, R, [140, 255, 190]),
    ("Sm", "Samário", 150.36, 2173.0, 1, F, HOT),
    ("Eu", "Európio", 151.964, 1802.0, 1, A, [255, 60, 80]),
    ("Gd", "Gadolínio", 157.25, 3546.0, 1, F, HOT),
    ("Tb", "Térbio", 158.925, 3396.0, 1, F, [130, 255, 130]),
    ("Dy", "Disprósio", 162.5, 2840.0, 1, F, HOT),
    ("Ho", "Hólmio", 164.93, 2873.0, 1, F, HOT),
    ("Er", "Érbio", 167.259, 3141.0, 1, F, HOT),
    ("Tm", "Túlio", 168.934, 2223.0, 1, F, [120, 210, 255]),
    ("Yb", "Itérbio", 173.045, 1469.0, 1, F, [170, 255, 120]),
    ("Lu", "Lutécio", 174.967, 3675.0, 1, F, HOT),
    ("Hf", "Háfnio", 178.486, 4876.0, 1, F, [250, 245, 235]),
    ("Ta", "Tântalo", 180.948, 5731.0, 1, 0, HOT),
    ("W", "Tungstênio", 183.84, 6203.0, 1, 0, [255, 240, 205]),
    ("Re", "Rênio", 186.207, 5869.0, 1, 0, HOT),
    ("Os", "Ósmio", 190.23, 5285.0, 1, X, HOT),
    ("Ir", "Irídio", 192.217, 4403.0, 1, 0, HOT),
    ("Pt", "Platina", 195.084, 4098.0, 1, 0, HOT),
    ("Au", "Ouro", 196.967, 3243.0, 1, 0, [255, 215, 90]),
    ("Hg", "Mercúrio", 200.592, 629.88, 1, X, [150, 190, 255]),
    ("Tl", "Tálio", 204.38, 1746.0, 1, X, [60, 255, 70]),
    ("Pb", "Chumbo", 207.2, 2022.0, 1, X, [170, 200, 255]),
    ("Bi", "Bismuto", 208.98, 1837.0, 2, 0, [150, 180, 255]),
    ("Po", "Polônio", 209.0, 1235.0, 1, X | R, [110, 170, 255]),
    ("At", "Astato", 210.0, 503.0, 2, X | R, [160, 90, 200]),
    ("Rn", "Radônio", 222.0, 211.5, 1, R, [120, 255, 210]),
    ("Fr", "Frâncio", 223.0, 950.0, 1, A | R, [190, 70, 230]),
    ("Ra", "Rádio", 226.0, 2010.0, 1, X | R, [255, 60, 90]),
    ("Ac", "Actínio", 227.0, 3471.0, 1, R, [110, 190, 255]),
    ("Th", "Tório", 232.038, 5061.0, 1, F | R, [255, 245, 220]),
    ("Pa", "Protactínio", 231.036, 4300.0, 1, X | R, HOT),
    ("U", "Urânio", 238.029, 4404.0, 1, F | X | R, [170, 255, 90]),
    ("Np", "Netúnio", 237.0, 4447.0, 1, X | R, HOT),
    ("Pu", "Plutônio", 244.0, 3505.0, 1, F | X | R, [255, 150, 80]),
    ("Am", "Amerício", 243.0, 2880.0, 1, X | R, HOT),
    ("Cm", "Cúrio", 247.0, 3383.0, 1, X | R, [190, 110, 255]),
    ("Bk", "Berquélio", 247.0, 2900.0, 1, X | R, HOT),
    ("Cf", "Califórnio", 251.0, 1743.0, 1, X | R, HOT),
    ("Es", "Einstênio", 252.0, 1269.0, 1, X | R, [110, 170, 255]),
    ("Fm", "Férmio", 257.0, 0.0, 1, X | R, HOT),
    ("Md", "Mendelévio", 258.0, 0.0, 1, X | R, HOT),
    ("No", "Nobélio", 259.0, 0.0, 1, X | R, HOT),
    ("Lr", "Laurêncio", 266.0, 0.0, 1, X | R, HOT),
    ("Rf", "Rutherfórdio", 267.0, 0.0, 1, X | R, HOT),
    ("Db", "Dúbnio", 268.0, 0.0, 1, X | R, HOT),
    ("Sg", "Seabórgio", 269.0, 0.0, 1, X | R, HOT),
    ("Bh", "Bóhrio", 270.0, 0.0, 1, X | R, HOT),
    ("Hs", "Hássio", 277.0, 0.0, 1, X | R, HOT),
    ("Mt", "Meitnério", 278.0, 0.0, 1, X | R, HOT),
    ("Ds", "Darmstádtio", 281.0, 0.0, 1, X | R, HOT),
    ("Rg", "Roentgênio", 282.0, 0.0, 1, X | R, HOT),
    ("Cn", "Copernício", 285.0, 340.0, 1, X | R, [150, 190, 255]),
    ("Nh", "Nihônio", 286.0, 1430.0, 1, X | R, HOT),
    ("Fl", "Fleróvio", 289.0, 380.0, 1, X | R, HOT),
    ("Mc", "Moscóvio", 290.0, 1400.0, 1, X | R, HOT),
    ("Lv", "Livermório", 293.0, 1085.0, 1, X | R, HOT),
    ("Ts", "Tenesso", 294.0, 883.0, 1, X | R, HOT),
    ("Og", "Oganessônio", 294.0, 450.0, 1, R, [130, 160, 255]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_is_whole_and_agrees_with_the_geology() {
        let mut seen = std::collections::HashSet::new();
        for z in 1..=118 {
            let g = element(z);
            assert!(seen.insert(g.symbol) && g.mass > 1.0 && g.mass < 300.0, "{z}");
            if let Some(e) = crate::universe::geochemistry::ELEMENTS.iter().find(|e| e.z == z) {
                assert_eq!((e.symbol, e.name), (g.symbol, g.name));
            }
            assert!(note(GAS_BASE + u16::from(z)).is_some());
        }
        // Lighter than air at room temperature, among real gases: only these.
        let light: Vec<_> = (1..=118).map(element).filter(|g| (1.0..293.0).contains(&g.boil) && g.density(293.0) < 1.0).map(|g| g.symbol).collect();
        assert_eq!(light, ["H", "He", "N", "Ne"]);
        assert_eq!(ids().filter(|i| definition(*i).is_some()).count(), 31 + 118);
        assert!(ids().all(|i| in_range(i) && crate::items::definition(i).is_some()));
    }
}
