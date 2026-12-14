//! Camp comforts: rest far from home without moving the return point.
use crate::crafting::{exact, Family, Recipe};

/// Sleeping bag: sleeps outdoors until dawn; reusable; keeps the bed spawn.
pub const SLEEPING_BAG: u16 = 963;

/// Recall flare: from underground, two still seconds lift you to the surface above.
pub const RECALL_FLARE: u16 = 964;

pub const GOODS: [(u16, &str, &str); 2] = [
    (SLEEPING_BAG, "Saco de dormir", "Sobrevivência"),
    (RECALL_FLARE, "Sinalizador de retorno", "Sobrevivência"),
];

pub fn is_comfort(id: u16) -> bool {
    matches!(id, SLEEPING_BAG | RECALL_FLARE)
}

pub fn family(id: u16) -> Option<Family> {
    is_comfort(id).then_some(if id == RECALL_FLARE { Family::Metal } else { Family::Organic })
}

pub fn recipes() -> &'static [Recipe] {
    static RECIPES: std::sync::OnceLock<Vec<Recipe>> = std::sync::OnceLock::new();
    RECIPES.get_or_init(|| {
        let bag = vec![exact(crate::tools::WOOL, 3), exact(crate::items::HARVEST_BASE, 2)];
        let flare = vec![exact(crate::tools::COAL_LUMP, 1), exact(crate::tools::COPPER_LUMP, 1), exact(crate::voxel::block::PLANKS, 1)];
        vec![
            Recipe { result: SLEEPING_BAG, amount: 1, tier: 1, ingredients: Box::leak(bag.into_boxed_slice()) },
            Recipe { result: RECALL_FLARE, amount: 1, tier: 1, ingredients: Box::leak(flare.into_boxed_slice()) },
        ]
    })
}
