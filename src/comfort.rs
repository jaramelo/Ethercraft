//! Camp comforts: rest far from home without moving the return point, fish
//! and feed the soil (`game::angling`).
use crate::crafting::{exact, Family, Recipe};

/// Sleeping bag: sleeps outdoors until dawn; reusable; keeps the bed spawn.
pub const SLEEPING_BAG: u16 = 963;

/// Recall flare: from underground, two still seconds lift you to the surface above.
pub const RECALL_FLARE: u16 = 964;

pub const ROD: u16 = 973;
pub const FISH: u16 = 974;
pub const GRILLED_FISH: u16 = 975;
pub const FERTILIZER: u16 = 976;
/// Tuning fork: strikes a note that hollow basalt answers.
pub const FORK: u16 = 977;

pub const GOODS: [(u16, &str, &str); 7] = [
    (SLEEPING_BAG, "Saco de dormir", "Sobrevivência"),
    (RECALL_FLARE, "Sinalizador de retorno", "Sobrevivência"),
    (ROD, "Vara de pesca", "Ferramentas"),
    (FISH, "Peixe cru", "Comida"),
    (GRILLED_FISH, "Peixe grelhado", "Comida"),
    (FERTILIZER, "Adubo", "Agricultura"),
    (FORK, "Diapasão", "Ferramentas"),
];

pub fn is_comfort(id: u16) -> bool {
    matches!(id, SLEEPING_BAG | RECALL_FLARE | ROD..=FORK)
}

pub fn family(id: u16) -> Option<Family> {
    is_comfort(id).then_some(if matches!(id, RECALL_FLARE | FORK) { Family::Metal } else { Family::Organic })
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let bag = vec![exact(crate::tools::WOOL, 3), exact(crate::items::HARVEST_BASE, 2)];
        let flare = vec![exact(crate::tools::COAL_LUMP, 1), exact(crate::tools::COPPER_LUMP, 1), exact(crate::voxel::block::PLANKS, 1)];
        let fork = vec![exact(crate::tools::COPPER_LUMP, 3), exact(crate::voxel::block::PLANKS, 1)];
        let rod = vec![exact(crate::voxel::block::PLANKS, 1), exact(crate::items::HARVEST_BASE, 3)];
        vec![
            Recipe { result: FORK, amount: 1, tier: 1, ingredients: Box::leak(fork.into_boxed_slice()) },
            Recipe { result: ROD, amount: 1, tier: 1, ingredients: Box::leak(rod.into_boxed_slice()) },
            Recipe { result: SLEEPING_BAG, amount: 1, tier: 1, ingredients: Box::leak(bag.into_boxed_slice()) },
            Recipe { result: RECALL_FLARE, amount: 1, tier: 1, ingredients: Box::leak(flare.into_boxed_slice()) },
        ]
    })
}
