//! Space-suit slots (v7 section 8): 4 armor pieces and 5 utility accessories.
//! Item ids 300..=308 map one-to-one to slots 0..=8.
pub const SUIT_BASE: u16 = 300;
pub const SUIT_SLOTS: usize = 9;
/// Payload added by the exo-leggings.
pub const LEGS_CAPACITY_KG: f64 = 24.0;

pub const PIECES: [(&str, &str, &str); SUIT_SLOTS] = [
    ("Cabeça", "Capacete de suporte vital", "Consumo de O₂ -40%"),
    (
        "Peitoral",
        "Traje termorregulado",
        "Bateria gasta metade contra o frio",
    ),
    (
        "Pernas",
        "Exo-pernas de carga",
        "+24 kg e corrida gasta -40% de estamina",
    ),
    (
        "Botas",
        "Botas magnéticas",
        "Quedas toleram o dobro da velocidade",
    ),
    (
        "Acessório 1",
        "Jetpack de manobra",
        "Segure pular no ar; gasta bateria",
    ),
    (
        "Acessório 2",
        "Módulo Cryo-Thermal",
        "Refrigeração: calor gasta -75% e lava fere menos",
    ),
    (
        "Acessório 3",
        "Escudo anti-radiação",
        "Dose de radiação -80%",
    ),
    (
        "Acessório 4",
        "Scanner geofísico",
        "Detecta veios de minério sob os pés",
    ),
    (
        "Acessório 5",
        "Gerador de fusão",
        "Recarrega a bateria continuamente",
    ),
];

pub fn slot_of(id: u16) -> Option<usize> {
    // Mark suits are worn in the chest slot (they replace the thermal suit).
    if suit_mark(id).is_some() {
        return Some(1);
    }
    let index = usize::from(id.checked_sub(SUIT_BASE)?);
    (index < SUIT_SLOTS).then_some(index)
}

// —— Progression P4: environmental suits Mark 0..V (docs/PROGRESSAO.md) ——

/// Hazard dimensions a suit protects against, in this order.
pub const HAZARDS: [&str; 5] = ["calor", "frio", "pressão", "radiação", "corrosão"];
pub const HEAT: usize = 0;
pub const COLD: usize = 1;
pub const PRESSURE: usize = 2;
pub const RADIATION: usize = 3;
pub const TOXIC: usize = 4;

/// Mark suit items: `MARK_BASE + mark` for Mark 0..=5.
pub const MARK_BASE: u16 = 410;
pub const MARK_LAST: u16 = MARK_BASE + 5;
/// The original thermal suit (301) is kept for old saves and counts as Mark I.
pub const LEGACY_THERMAL_SUIT: u16 = SUIT_BASE + 1;

pub const MARKS: [(&str, &str); 6] = [
    ("Macacão de Sobrevivência Leve (EVA-0)", "Espinhos, quedas curtas e variações leves de temperatura"),
    ("Traje de Explorador Climático (Mark I)", "Calor e frio moderados, chuva, poeira e toxicidade leve"),
    ("Traje de Reconhecimento Avançado (Mark II)", "Atmosferas tóxicas e corrosivas moderadas, extremos térmicos maiores"),
    ("Traje Ambiental de Expedição (Mark III)", "Calor intenso, frio criogênico, alta pressão e radiação moderada"),
    ("Exotraje de Assalto e Radiação (Mark IV)", "Radiação alta, corrosão severa, gravidade extrema"),
    ("Traje Guardião da Diáspora (Mark V)", "O ápice da proteção: qualquer mundo no caminho até a Terra"),
];

/// Mark level of a chest-suit item (None if it is not a suit).
pub const fn suit_mark(id: u16) -> Option<u8> {
    if id >= MARK_BASE && id <= MARK_LAST {
        Some((id - MARK_BASE) as u8)
    } else if id == LEGACY_THERMAL_SUIT {
        Some(1)
    } else {
        None
    }
}

/// Protection per hazard (0..=5) of what is worn: the chest suit's Mark on
/// every hazard, plus accessory bonuses (refrigeration +2 heat, radiation
/// shield +2 radiation, helmet +1 pressure and corrosion). No chest suit
/// leaves only the accessory bonuses.
pub fn protection(suit: &[u16; SUIT_SLOTS]) -> [u8; 5] {
    let mark = suit_mark(suit[1]).unwrap_or(0);
    let mut p = [mark; 5];
    if suit[0] != 0 {
        p[PRESSURE] += 1;
        p[TOXIC] += 1;
    }
    if suit[5] != 0 {
        p[HEAT] += 2;
    }
    if suit[6] != 0 {
        p[RADIATION] += 2;
    }
    p.map(|v| v.min(5))
}

/// Combined multipliers of what is currently worn; no suit means 1.0 / false.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SuitStats {
    pub oxygen_use: f64,
    pub cold_use: f64,
    pub hot_use: f64,
    pub stamina_use: f64,
    pub radiation: f64,
    pub safe_fall_m_s: f64,
    pub jetpack: bool,
    pub geoscan: bool,
    pub fusion: bool,
    /// Per-hazard protection level 0..=5 (see [`HAZARDS`]).
    pub protection: [u8; 5],
}

impl Default for SuitStats {
    fn default() -> Self {
        calculate(&[0; SUIT_SLOTS])
    }
}

pub fn calculate(suit: &[u16; SUIT_SLOTS]) -> SuitStats {
    let worn = |slot: usize| suit[slot] != 0;
    let pick = |slot: usize, with: f64, without: f64| if worn(slot) { with } else { without };
    SuitStats {
        oxygen_use: pick(0, 0.6, 1.0),
        cold_use: pick(1, 0.5, 1.0),
        hot_use: pick(5, 0.25, 1.0),
        stamina_use: pick(2, 0.6, 1.0),
        radiation: pick(6, 0.2, 1.0),
        safe_fall_m_s: pick(3, 16.0, 8.0),
        jetpack: worn(4),
        geoscan: worn(7),
        fusion: worn(8),
        protection: protection(suit),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_slot_changes_only_its_own_effect() {
        let bare = SuitStats::default();
        assert!(!bare.jetpack && bare.oxygen_use == 1.0 && bare.safe_fall_m_s == 8.0);
        let mut suit = [0; SUIT_SLOTS];
        suit[3] = SUIT_BASE + 3;
        let boots = calculate(&suit);
        assert_eq!(boots.safe_fall_m_s, 16.0);
        assert_eq!(boots.oxygen_use, 1.0);
        assert_eq!(slot_of(308), Some(8));
        assert_eq!(slot_of(309), None);
        assert_eq!(slot_of(2), None);
    }

    #[test]
    fn mark_suits_protect_by_level_and_accessories_add_on_top() {
        assert_eq!(calculate(&[0; SUIT_SLOTS]).protection, [0; 5]);
        let mut suit = [0; SUIT_SLOTS];
        suit[1] = MARK_BASE + 3;
        assert_eq!(slot_of(MARK_BASE + 3), Some(1));
        assert_eq!(calculate(&suit).protection, [3; 5]);
        // Refrigeration +2 heat, shield +2 radiation, helmet +1 pressure/corrosion.
        suit[0] = 300;
        suit[5] = 305;
        suit[6] = 306;
        assert_eq!(calculate(&suit).protection, [5, 3, 4, 5, 4]);
        // Old saves: the thermal suit is Mark I.
        suit = [0; SUIT_SLOTS];
        suit[1] = LEGACY_THERMAL_SUIT;
        assert_eq!(calculate(&suit).protection, [1; 5]);
        assert_eq!(suit_mark(MARK_BASE + 5), Some(5));
        assert_eq!(suit_mark(MARK_LAST + 1), None);
    }
}
