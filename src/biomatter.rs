//! What the giants and the exotic phyla yield beyond plain elements, and the
//! passive gear made from it. Gear works from the backpack; nothing to equip.
use crate::{
    crafting::{any_of, exact, Family, Recipe},
    equipment::{COLD, HEAT, RADIATION, TOXIC},
    fabrication::{self, station},
};

pub const CHITIN: u16 = 965;
pub const RESIN: u16 = 966;
pub const CORE: u16 = 967;
pub const FILTER_ACID: u16 = 968;
pub const FILTER_RADIATION: u16 = 969;
pub const FILTER_THERMAL: u16 = 970;
pub const STABILIZER: u16 = 971;
pub const SCAN_MODULE: u16 = 972;

pub const GOODS: [(u16, &str, &str); 8] = [
    (CHITIN, "Placa de quitina metálica", "Biomateriais"),
    (RESIN, "Resina bioativa", "Biomateriais"),
    (CORE, "Núcleo exótico", "Biomateriais"),
    (FILTER_ACID, "Filtro de ácido (corrosão +1)", "Módulos"),
    (FILTER_RADIATION, "Filtro de radiação (radiação +1)", "Módulos"),
    (FILTER_THERMAL, "Filtro térmico (calor e frio +1)", "Módulos"),
    (STABILIZER, "Estabilizador de voo (segure Espaço na queda)", "Módulos"),
    (SCAN_MODULE, "Módulo de varredura (scanner 4x)", "Módulos"),
];

pub fn family(id: u16) -> Option<Family> {
    match id {
        CHITIN => Some(Family::Alloy),
        RESIN => Some(Family::Organic),
        CORE => Some(Family::Radioactive),
        _ if GOODS.iter().any(|g| g.0 == id) => Some(Family::Alloy),
        _ => None,
    }
}

/// Protection added by the filters in the backpack.
pub fn filter(protection: &mut [u8; 5], carries: impl Fn(u16) -> bool) {
    for (id, hazards) in [(FILTER_ACID, &[TOXIC][..]), (FILTER_RADIATION, &[RADIATION]), (FILTER_THERMAL, &[HEAT, COLD])] {
        if carries(id) {
            for h in hazards {
                protection[*h] = (protection[*h] + 1).min(5);
            }
        }
    }
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let table = [
            // The living resin prints: filament without a mine.
            (fabrication::FILAMENT, 4, station::ASSEMBLER, vec![exact(RESIN, 1), any_of(Family::Carbon, 1)]),
            (fabrication::EPOXY, 2, station::CHEMISTRY, vec![exact(RESIN, 2)]),
            (fabrication::CARBON_COMPOSITE, 1, station::SUPERALLOY, vec![exact(CHITIN, 2), exact(RESIN, 1)]),
            (FILTER_ACID, 1, station::SUIT_GEAR, vec![exact(RESIN, 3), exact(fabrication::SULFURIC_ACID, 1), exact(fabrication::FILAMENT, 2)]),
            (FILTER_RADIATION, 1, station::SUIT_GEAR, vec![exact(CHITIN, 3), exact(fabrication::RAD_SHIELDING, 1), exact(RESIN, 1)]),
            (FILTER_THERMAL, 1, station::SUIT_GEAR, vec![exact(RESIN, 2), exact(fabrication::REFRACTORY, 1), exact(CHITIN, 1)]),
            (STABILIZER, 1, station::SUIT_GEAR, vec![exact(CHITIN, 2), exact(fabrication::MAGNET, 1), exact(CORE, 1)]),
            (SCAN_MODULE, 1, station::ELECTRONICS, vec![exact(CORE, 1), exact(fabrication::OPTICAL_GLASS, 1), exact(fabrication::PRECISION_CIRCUIT, 1)]),
        ];
        table
            .into_iter()
            .map(|(result, amount, tier, parts)| Recipe { result, amount, tier, ingredients: Box::leak(parts.into_boxed_slice()) })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_add_one_level_and_every_module_can_be_made() {
        let mut p = [5, 0, 0, 2, 0];
        filter(&mut p, |id| id != FILTER_ACID);
        assert_eq!(p, [5, 1, 0, 3, 0]);
        for id in FILTER_ACID..=SCAN_MODULE {
            assert!(recipes().iter().any(|r| r.result == id), "{id} has no recipe");
        }
        for (id, ..) in GOODS {
            assert_eq!(crate::items::catalog().iter().filter(|c| c.id == id).count(), 1, "{id} is not unique");
        }
    }
}
