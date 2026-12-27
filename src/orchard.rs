//! What the tree lineages of `universe::arbor` give: a sapling and a fruit of
//! each, three saps, and the heartwood of each of the twelve builds.
use crate::{
    crafting::{any_of, exact, Family, Recipe},
    fabrication::{self, station},
    universe::{arbor::ARBORS, arbor_life::{Sap, LIVES}},
};

const COUNT: u16 = 72;
pub const SAPLING_FIRST: u16 = 1200;
pub const FRUIT_FIRST: u16 = SAPLING_FIRST + COUNT;
pub const SYRUP: u16 = FRUIT_FIRST + COUNT;
pub const LATEX: u16 = SYRUP + 1;
pub const GLOW_SAP: u16 = SYRUP + 2;
/// Heartwood, one per `arbor::Build`, in its order.
pub const HEARTWOOD_FIRST: u16 = SYRUP + 3;
pub const LAST: u16 = HEARTWOOD_FIRST + 11;

pub struct Wood {
    pub name: &'static str,
    pub color: [u8; 3],
    pub hardness: f32,
    pub burn_s: f64,
}
const fn w(name: &'static str, color: [u8; 3], hardness: f32, burn_s: f64) -> Wood {
    Wood { name, color, hardness, burn_s }
}
pub const WOODS: [Wood; 12] = [
    w("espiralheira", [178, 122, 66], 2.4, 22.0),
    w("arqueira", [150, 84, 52], 3.2, 30.0),
    w("caliceira", [206, 166, 108], 1.8, 16.0),
    w("vimeira", [214, 192, 132], 1.4, 12.0),
    w("barriguda", [226, 210, 176], 1.0, 8.0),
    w("leque", [164, 138, 84], 2.0, 18.0),
    w("castiçal", [118, 74, 44], 3.6, 36.0),
    w("coroa", [196, 142, 92], 2.2, 20.0),
    w("galhada", [108, 92, 84], 4.0, 40.0),
    w("véu", [134, 98, 122], 1.8, 15.0),
    w("quina", [92, 58, 42], 4.4, 45.0),
    w("palafita", [96, 104, 82], 3.0, 24.0),
];

/// Lineage + 1 carried by a sapling item; 0 is the common tree.
pub fn sapling_slot(id: u16) -> Option<u8> {
    match id {
        crate::tools::SAPLING => Some(0),
        SAPLING_FIRST..FRUIT_FIRST => Some((id - SAPLING_FIRST) as u8 + 1),
        _ => None,
    }
}
pub fn sapling(slot: u8) -> u16 {
    match slot {
        1..=72 => SAPLING_FIRST + u16::from(slot) - 1,
        _ => crate::tools::SAPLING,
    }
}
pub fn fruit_of(id: u16) -> Option<usize> {
    (FRUIT_FIRST..SYRUP).contains(&id).then(|| usize::from(id - FRUIT_FIRST))
}
pub fn heartwood(id: u16) -> Option<&'static Wood> {
    WOODS.get(usize::from(id.checked_sub(HEARTWOOD_FIRST)?))
}
pub fn sap(sap: Sap) -> u16 {
    match sap {
        Sap::Water => crate::tools::WATER,
        Sap::Syrup => SYRUP,
        Sap::Latex => LATEX,
        Sap::Resin => crate::biomatter::RESIN,
        Sap::Light => GLOW_SAP,
    }
}

pub fn all_ids() -> std::ops::RangeInclusive<u16> {
    SAPLING_FIRST..=LAST
}

/// Name and category.
pub fn definition(id: u16) -> Option<(String, &'static str)> {
    if !all_ids().contains(&id) {
        return None;
    }
    Some(match id {
        SAPLING_FIRST..FRUIT_FIRST => (format!("Muda de {}", ARBORS[usize::from(id - SAPLING_FIRST)].name), "Agricultura"),
        FRUIT_FIRST..SYRUP => (format!("Fruto de {}", ARBORS[usize::from(id - FRUIT_FIRST)].name), "Comida"),
        SYRUP => ("Xarope de seiva".into(), "Comida"),
        LATEX => ("Látex".into(), "Recursos"),
        GLOW_SAP => ("Seiva luminosa".into(), "Recursos"),
        _ => (format!("Cerne de {}", heartwood(id)?.name), "Recursos"),
    })
}

pub fn family(id: u16) -> Option<Family> {
    all_ids().contains(&id).then_some(Family::Organic)
}

pub fn nutrition(id: u16) -> Option<f64> {
    if id == SYRUP {
        return Some(26.0);
    }
    Some(match LIVES[fruit_of(id)?].sap {
        Sap::Syrup => 28.0,
        Sap::Light => 22.0,
        Sap::Latex => 20.0,
        Sap::Water => 18.0,
        Sap::Resin => 14.0,
    })
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        [
            (fabrication::FILAMENT, 3, station::ASSEMBLER, vec![exact(LATEX, 2), any_of(Family::Carbon, 1)]),
            (crate::voxel::block::LAMP_ID, 2, station::BACKPACK, vec![exact(GLOW_SAP, 1), exact(crate::voxel::block::GLASS, 1)]),
        ]
        .into_iter()
        .map(|(result, amount, tier, parts)| Recipe { result, amount, tier, ingredients: Box::leak(parts.into_boxed_slice()) })
        .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tree_good_is_named_once_and_has_a_use() {
        assert_eq!(usize::from(COUNT), ARBORS.len());
        let names: std::collections::HashSet<_> = all_ids().map(|id| crate::items::definition(id).unwrap().name).collect();
        assert_eq!(names.len(), all_ids().count());
        for id in all_ids() {
            let made = crate::crafting::all_recipes().any(|r| r.ingredients.iter().any(|i| i.exact == id));
            assert!(made || nutrition(id).is_some() || crate::items::is_placeable(id), "{id} has no use");
            assert_eq!(sapling_slot(id).map(sapling), (id < FRUIT_FIRST).then_some(id));
        }
        assert_eq!(sapling_slot(sapling(0)), Some(0));
    }
}
