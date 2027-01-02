//! Property-based fabrication (v7 section 7). Ingredients ask for a material
//! family and minimum physical values, never a fixed item id.
use crate::{
    inventory::{Inventory, Stack},
    universe::biome::{Biome, BiomeClass},
    voxel::block::Voxel,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Metal,
    Alloy,
    Rock,
    Ice,
    Carbon,
    Sediment,
    Radioactive,
    Organic,
}

impl Family {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Metal => "metal",
            Self::Alloy => "liga",
            Self::Rock => "rocha",
            Self::Ice => "gelo",
            Self::Carbon => "carbono",
            Self::Sediment => "sedimento",
            Self::Radioactive => "radioativo",
            Self::Organic => "orgânico",
        }
    }
}

pub fn family_of(id: u16) -> Option<Family> {
    // Their recipes name them one by one.
    if crate::compendium::in_range(id) {
        return None;
    }
    if crate::rendering::building_blocks::in_range(id) {
        return crate::rendering::building_blocks::family(id);
    }
    if let Some(family) = crate::biomatter::family(id) {
        return Some(family);
    }
    if let Some(family) = crate::orchard::family(id) {
        return Some(family);
    }
    if crate::crafts::is_craft(id) {
        return crate::crafts::family(id);
    }
    if crate::comfort::is_comfort(id) {
        return crate::comfort::family(id);
    }
    if crate::archaeology::is_archaeology(id) {
        return crate::archaeology::family(id);
    }
    Some(match id {
        0 => return None,
        crate::tools::HONEY | crate::tools::WOOL => Family::Organic,
        crate::tools::WAX => Family::Carbon,
        crate::voxel::block::LAMP_ID => Family::Carbon,
        // Blocks and resources from the mining chain.
        crate::voxel::block::COAL_ORE | crate::tools::COAL_LUMP => Family::Carbon,
        7 | 8 | 9 | 531..=534 | 540..=543 => Family::Metal,
        crate::tools::BRONZE_INGOT => Family::Alloy,
        11 | crate::tools::CRYSTAL => Family::Sediment,
        crate::voxel::block::FURNACE | crate::voxel::block::CHEST => Family::Rock,
        crate::voxel::block::CROP => Family::Organic,
        crate::voxel::block::PLANKS | crate::voxel::block::FENCE | crate::voxel::block::DOOR => {
            Family::Organic
        }
        crate::voxel::block::GLASS => Family::Sediment,
        crate::voxel::block::STAIRS => Family::Rock,
        crate::voxel::block::WORKBENCH
        | crate::voxel::block::BED
        | crate::voxel::block::BIOLUM_LAMP
        | crate::voxel::block::FLESH_TISSUE
        | crate::voxel::block::BOOKSHELF
        | crate::voxel::block::HEARTWOOD_AMBER => Family::Organic,
        crate::voxel::block::OSSIFIED_BONE | crate::voxel::block::STAINED_GLASS => Family::Sediment,
        crate::voxel::block::SACRED_BRONZE => Family::Alloy,
        crate::voxel::block::FORGE => Family::Metal,
        16 | 17 | 19 | 29 => Family::Rock,
        // Tools, food, potions, books, relics and the final core are never raw material.
        500..=529 | 536..=539 | 550..=570 | 573..=577 | 900..=929 => return None,
        300..=308 => return None,
        400..=407 => crate::items::HARVEST[usize::from(id - 400)].1,
        2 | 3 => Family::Alloy,
        20 | 22 => Family::Metal,
        1 | 24 | 25 | 278..=281 | 288..=291 => Family::Rock,
        282..=287 => Family::Sediment,
        292 | 293 => Family::Carbon,
        // Element items and printed components (fabrication.rs).
        crate::fabrication::ELEMENT_BASE..=crate::fabrication::ELEMENT_LAST => {
            crate::fabrication::element_family(crate::fabrication::element_of(id)?)
        }
        crate::fabrication::COMPONENT_FIRST..=crate::fabrication::COMPONENT_LAST => return None,
        // Complex bench materials.
        crate::fabrication::AL_MG_ALLOY
        | crate::fabrication::STAINLESS
        | crate::fabrication::TITANIUM_ALLOY
        | crate::fabrication::SUPERALLOY
        | crate::fabrication::PGM_SUPERALLOY => Family::Alloy,
        crate::fabrication::EPOXY
        | crate::fabrication::CARBON_COMPOSITE
        | crate::fabrication::EXOTIC_COMPOSITE => Family::Carbon,
        crate::fabrication::SULFURIC_ACID
        | crate::fabrication::REFRACTORY
        | crate::fabrication::OPTICAL_GLASS => Family::Sediment,
        crate::fabrication::MAGNET
        | crate::fabrication::SUPERCONDUCTOR
        | crate::fabrication::RAD_SHIELDING
        | crate::fabrication::PRECISION_CIRCUIT => Family::Metal,
        crate::fabrication::FUEL => Family::Radioactive,
        // v9 hot-spring mats and sinter.
        817..=820 => Family::Organic,
        821 | 823 | 825 | 827 => Family::Sediment,
        822 | 829 => Family::Metal,
        824 => Family::Ice,
        826 => Family::Carbon,
        828 => Family::Radioactive,
        839 => Family::Metal,
        830..=847 => Family::Sediment,
        // v8 exclusive resources (rock_blocks 294..=299).
        294..=296 => Family::Sediment,
        297 | 299 => Family::Metal,
        298 => Family::Radioactive,
        23 | 10 => Family::Ice,
        21 => Family::Carbon,
        5 | 12 | 26 => Family::Sediment,
        27 => Family::Radioactive,
        28 | 130..=133 => Family::Organic,
        _ => match Biome::from_surface_id(id)?.class() {
            BiomeClass::HydrocarbonWorld => Family::Carbon,
            BiomeClass::MetallicWorld => Family::Metal,
            BiomeClass::OceanIceWorld | BiomeClass::CryoVolatileWorld => Family::Ice,
            BiomeClass::VolcanicWorld | BiomeClass::TidalLockedWorld => Family::Rock,
            BiomeClass::HyperAridWorld | BiomeClass::DenseAtmosphereWorld => Family::Sediment,
            BiomeClass::RadiationWorld => Family::Radioactive,
            BiomeClass::ExoticBiosphere => Family::Organic,
        },
    })
}

#[derive(Clone, Copy, Debug)]
pub struct Ingredient {
    pub family: Family,
    pub min_hardness: f32,
    pub min_melting_k: f32,
    pub count: u16,
    /// When nonzero, only this exact item is accepted.
    pub exact: u16,
    /// Any raw ground block (stone, soil or regolith), whatever its family.
    pub terrain: bool,
}

/// Raw ground: natural rock, sediment or metallic regolith blocks.
pub fn is_terrain_block(id: u16) -> bool {
    id < 300
        && id != crate::voxel::block::GLASS
        && matches!(family_of(id), Some(Family::Rock | Family::Sediment | Family::Metal))
}

impl Ingredient {
    pub fn accepts(&self, id: u16) -> bool {
        if self.exact != 0 {
            return crate::cuisine::base_produce(id) == self.exact;
        }
        if self.terrain {
            return is_terrain_block(id);
        }
        // Sedimentary stone (sandstone, shale, limestone, marble, halite,
        // gypsum) is stone too: on worlds made of it the first pickaxe and
        // furnace must not be impossible. Hardness limits still apply.
        let stone = self.family == Family::Rock && matches!(id, 282..=287);
        if family_of(id) != Some(self.family) && !stone {
            return false;
        }
        let p = Voxel {
            id,
            orientation: 0,
            state_data: 0,
        }
        .properties();
        p.hardness_mohs >= self.min_hardness && p.melting_point_k >= self.min_melting_k
    }

    pub fn describe(&self) -> String {
        if self.exact != 0 {
            let name = crate::items::definition(self.exact).map_or(String::new(), |d| d.name);
            return format!("{}× {name}", self.count);
        }
        if self.terrain {
            return format!("{}× bloco de terreno", self.count);
        }
        let mut text = format!("{}× {}", self.count, self.family.label());
        if self.min_hardness > 0.0 {
            text += &format!(" (dureza ≥ {:.1})", self.min_hardness);
        }
        if self.min_melting_k > 0.0 {
            text += &format!(" (fusão ≥ {:.0} K)", self.min_melting_k);
        }
        text
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub result: u16,
    pub amount: u16,
    pub tier: u8,
    pub ingredients: &'static [Ingredient],
}

const fn any(family: Family, count: u16) -> Ingredient {
    strict(family, 0.0, 0.0, count)
}

/// Public form of `any` for recipe tables in other modules.
pub const fn any_of(family: Family, count: u16) -> Ingredient {
    any(family, count)
}

const fn strict(family: Family, min_hardness: f32, min_melting_k: f32, count: u16) -> Ingredient {
    Ingredient {
        family,
        min_hardness,
        min_melting_k,
        count,
        exact: 0,
        terrain: false,
    }
}

/// Any raw ground block (see `is_terrain_block`).
pub const fn terrain(count: u16) -> Ingredient {
    Ingredient { terrain: true, ..strict(Family::Rock, 0.0, 0.0, count) }
}

pub const fn exact(id: u16, count: u16) -> Ingredient {
    item(id, count)
}

/// Fixed recipes followed by the procedural kitchen.
pub fn all_recipes() -> impl Iterator<Item = &'static Recipe> {
    RECIPES
        .iter()
        .chain(WORKSHOP_RECIPES)
        .chain(crate::fabrication::PRINTER_RECIPES)
        .chain(crate::fabrication::BENCH_RECIPES)
        .chain(crate::cuisine::recipes())
        .chain(crate::rendering::building_blocks::recipes())
        .chain(crate::crafts::recipes())
        .chain(crate::biomatter::recipes())
        .chain(crate::archaeology::recipes())
        .chain(crate::comfort::recipes())
        .chain(crate::orchard::recipes())
        .chain(crate::expedition_kit::recipes())
        .chain(crate::compendium::recipes())
        .chain(crate::arsenal::recipes())
}

/// Recipe-book focus: `uses` lists recipes that take `id`, otherwise those that make it.
pub fn focus_matches(recipe: &Recipe, id: u16, uses: bool) -> bool {
    if uses {
        recipe.ingredients.iter().any(|i| i.accepts(id))
    } else {
        recipe.result == id
    }
}

/// Station code a recipe needs (see `fabrication::station`).
pub fn required_tier(recipe: &Recipe) -> u8 {
    recipe.tier
}

/// Can the crafter's current station (`tier`) make this recipe?
pub fn station_allows(tier: u8, recipe: &Recipe) -> bool {
    crate::fabrication::satisfies(tier, required_tier(recipe))
}

pub fn tier_name(tier: u8) -> &'static str {
    crate::fabrication::station_name(tier)
}

pub fn category(id: u16) -> u8 {
    use crate::compendium::{get, Dose, Effect};
    if let Some(item) = get(id) {
        if item.effects.iter().any(|e| matches!(e, Effect::Wear(..))) {
            return 3;
        }
        if item.effects.iter().any(|e| matches!(e, Effect::Use(Dose::Food(_)))) {
            return 4;
        }
        if item.effects.iter().any(|e| matches!(e, Effect::Throw { .. })) {
            return 2;
        }
    }
    if let Some(tool) = crate::tools::tool(id) {
        return if matches!(
            tool.kind,
            crate::tools::ToolKind::Sword
                | crate::tools::ToolKind::Blaster
                | crate::tools::ToolKind::Shield
        ) {
            2
        } else {
            1
        };
    }
    if crate::equipment::slot_of(id).is_some() {
        3
    } else if crate::tools::nutrition(id).is_some() {
        4
    } else if crate::items::is_placeable(id) {
        5
    } else {
        6
    }
}

/// Field recipes kept from the original set. Benches, tools, weapons and
/// suit parts moved to `fabrication::BENCH_RECIPES` (progression P3).
pub static WORKSHOP_RECIPES: &[Recipe] = &[
    Recipe {
        result: 509,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 1), item(crate::voxel::block::PLANKS, 2)],
    },
    // Base shelter & greenhouse lighting
    Recipe {
        result: crate::voxel::block::BED,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::voxel::block::PLANKS, 3), item(400, 3)],
    },
    Recipe {
        result: crate::voxel::block::BIOLUM_LAMP,
        amount: 2,
        tier: 1,
        ingredients: &[item(402, 2), item(crate::voxel::block::GLASS, 1)],
    },
    // Field survival & planetary resource synthesis (v7 Section 14)
    Recipe {
        result: crate::tools::ORE_DETECTOR,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::tools::COPPER_INGOT, 2), item(crate::voxel::block::GLASS, 1), terrain(2)],
    },
    Recipe {
        result: crate::tools::ORE_DETECTOR,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::tools::BRONZE_INGOT, 1), item(crate::voxel::block::GLASS, 1), terrain(2)],
    },
    Recipe {
        result: crate::tools::CLIMBING_GEAR,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::tools::IRON_INGOT, 2), item(400, 2)],
    },
    Recipe {
        result: crate::tools::MEDKIT,
        amount: 1,
        tier: 1,
        ingredients: &[item(400, 2), item(crate::tools::WATER, 1)],
    },
    Recipe {
        result: crate::tools::MEDKIT,
        amount: 2,
        tier: 1,
        ingredients: &[item(401, 1), item(400, 1)],
    },
    Recipe {
        result: crate::tools::RTG_CELL,
        amount: 1,
        tier: 2,
        ingredients: &[item(407, 2), item(crate::tools::COPPER_INGOT, 1)],
    },
    Recipe {
        result: crate::tools::CRYSTAL,
        amount: 1,
        tier: 2,
        ingredients: &[item(403, 4)],
    },
];

pub fn repair_material(id: u16) -> Option<Ingredient> {
    let tool = crate::tools::tool(id)?;
    Some(match id {
        505..=508 | 515 => item(crate::tools::BRONZE_INGOT, 1),
        525..=529 => item(crate::fabrication::SUPERALLOY, 1),
        573..=577 => item(crate::fabrication::EXOTIC_COMPOSITE, 1),
        516 | 520..=523 => item(crate::tools::CRYSTAL, 1),
        _ if tool.level >= 2 => item(crate::tools::IRON_INGOT, 1),
        _ => any(Family::Rock, 1),
    })
}

/// Restore a quarter of durability for one matching material, without
/// replacing the tool or losing its identity. No material is spent at full HP.
pub fn repair_selected(inventory: &mut Inventory, tier: u8) -> bool {
    let selected = inventory.selected;
    let stack = inventory.slots[selected];
    let Some(tool) = crate::tools::tool(stack.id) else {
        return false;
    };
    // Bronze/steel tools repair at the assembler, crystal ones at the forge.
    let bench = if tool.level >= 3 {
        crate::fabrication::station::ALLOY_FORGE
    } else {
        crate::fabrication::station::ASSEMBLER
    };
    if stack.count == 0 || stack.wear == 0 || !crate::fabrication::satisfies(tier, bench) {
        return false;
    }
    let Some(material) = repair_material(stack.id) else {
        return false;
    };
    let Some(from) = inventory
        .slots
        .iter()
        .enumerate()
        .position(|(i, s)| i != selected && s.count > 0 && material.accepts(s.id))
    else {
        return false;
    };
    inventory.slots[from].count -= 1;
    if inventory.slots[from].count == 0 {
        inventory.slots[from] = Stack::default();
    }
    inventory.slots[selected].wear = stack.wear.saturating_sub(tool.durability.div_ceil(4));
    true
}

const fn item(exact: u16, count: u16) -> Ingredient {
    Ingredient {
        family: Family::Metal,
        min_hardness: 0.0,
        min_melting_k: 0.0,
        count,
        exact,
        terrain: false,
    }
}

/// Basic recipes (building, food, electrolysis, synthesis). Tier = station
/// code (see `fabrication::station`): 1 backpack, 2 assembler, 3 alloy forge.
pub static RECIPES: &[Recipe] = &[
    // Building set: planks from trunks; fences/doors from planks; fused
    // sediment for glass; dressed rock for stairs.
    Recipe {
        result: crate::voxel::block::PLANKS,
        amount: 4,
        tier: 1,
        ingredients: &[item(130, 1)],
    },
    Recipe {
        result: crate::voxel::block::FENCE,
        amount: 4,
        tier: 1,
        ingredients: &[item(crate::voxel::block::PLANKS, 3)],
    },
    Recipe {
        result: crate::voxel::block::DOOR,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::voxel::block::PLANKS, 4)],
    },
    Recipe {
        result: crate::voxel::block::GLASS,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Sediment, 2), any(Family::Carbon, 1)],
    },
    Recipe {
        result: crate::voxel::block::STAIRS,
        amount: 4,
        tier: 1,
        ingredients: &[any(Family::Rock, 3)],
    },
    Recipe {
        result: 503,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 2)],
    },
    // Electrolysis cell: copper electrodes in a steel housing.
    Recipe {
        result: crate::tools::ELECTROLYZER,
        amount: 1,
        tier: 1,
        ingredients: &[
            item(crate::tools::COPPER_INGOT, 2),
            item(crate::tools::IRON_INGOT, 1),
        ],
    },
    Recipe {
        result: crate::tools::ENERGY_CELL,
        amount: 8,
        tier: 1,
        ingredients: &[
            item(crate::tools::COAL_LUMP, 1),
            item(crate::tools::COPPER_INGOT, 1),
        ],
    },
    Recipe {
        result: crate::voxel::block::SWITCH,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 2)],
    },
    Recipe {
        result: crate::voxel::block::WIRE,
        amount: 8,
        tier: 1,
        ingredients: &[item(crate::tools::COPPER_INGOT, 1)],
    },
    Recipe {
        result: crate::voxel::block::SIGNAL_LAMP,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::tools::COPPER_INGOT, 1), any(Family::Rock, 1)],
    },
    Recipe {
        result: crate::voxel::block::FUNNEL,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::tools::IRON_INGOT, 3)],
    },
    Recipe {
        result: 560,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Organic, 2), item(crate::tools::COAL_LUMP, 1)],
    },
    Recipe {
        result: 561,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Organic, 2), item(crate::tools::GOLD_INGOT, 1)],
    },
    Recipe {
        result: 562,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Organic, 2), item(crate::tools::TIN_INGOT, 1)],
    },
    // Star Core: the campaign's last artefact. It is built only at the Master
    // Frontier Fabricator, so finishing the story requires the industrial
    // progression (printer Mk IV → benches → master fabricator).
    Recipe {
        result: 570,
        amount: 1,
        tier: crate::fabrication::station::MASTER,
        ingredients: &[
            item(crate::tools::GOLD_INGOT, 8),
            item(crate::tools::CRYSTAL, 8),
            item(crate::fabrication::SUPERCONDUCTOR, 2),
            item(crate::fabrication::PRECISION_CIRCUIT, 2),
        ],
    },
    Recipe {
        result: 500,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 3)],
    },
    // Vesper's humanoid body: a metal frame, an organic skin, carbon nerves.
    Recipe {
        result: crate::tools::VESPER_BODY,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Metal, 6), any(Family::Organic, 6), any(Family::Carbon, 2)],
    },
    Recipe {
        result: 501,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 1)],
    },
    Recipe {
        result: 502,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 3)],
    },
    Recipe {
        result: crate::voxel::block::FURNACE,
        amount: 1,
        tier: 1,
        ingredients: &[any(Family::Rock, 8)],
    },
    Recipe {
        result: crate::voxel::block::CHEST,
        amount: 1,
        tier: 1,
        // Any ground the player dug: on regolith worlds too.
        ingredients: &[terrain(4)],
    },
    Recipe {
        result: crate::tools::BRONZE_INGOT,
        amount: 4,
        tier: 1,
        ingredients: &[
            item(crate::tools::COPPER_INGOT, 3),
            item(crate::tools::TIN_INGOT, 1),
        ],
    },
    Recipe {
        result: crate::tools::RATION,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Organic, 2)],
    },
    Recipe {
        result: crate::voxel::block::LAMP_ID,
        amount: 4,
        tier: 1,
        ingredients: &[any(Family::Rock, 1), any(Family::Organic, 1)],
    },
    Recipe {
        result: 26,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Sediment, 3)],
    },
    Recipe {
        result: 1,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Rock, 3)],
    },
    Recipe {
        result: 23,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Ice, 3)],
    },
    Recipe {
        result: 28,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Organic, 3)],
    },
    Recipe {
        result: 21,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Carbon, 3)],
    },
    Recipe {
        result: 27,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Radioactive, 3)],
    },
    Recipe {
        result: 22,
        amount: 2,
        tier: 1,
        ingredients: &[any(Family::Metal, 2), any(Family::Sediment, 1)],
    },
    Recipe {
        result: 24,
        amount: 2,
        tier: 1,
        ingredients: &[strict(Family::Rock, 0.0, 1200.0, 2), any(Family::Carbon, 1)],
    },
    Recipe {
        result: 20,
        amount: 1,
        tier: 2,
        ingredients: &[strict(Family::Metal, 3.0, 0.0, 4)],
    },
    Recipe {
        result: 3,
        amount: 2,
        tier: 2,
        ingredients: &[strict(Family::Metal, 5.0, 0.0, 2), any(Family::Carbon, 1)],
    },
    Recipe {
        result: 2,
        amount: 2,
        tier: 2,
        ingredients: &[strict(Family::Metal, 6.0, 1400.0, 3), any(Family::Rock, 1)],
    },
    Recipe {
        result: crate::voxel::block::STAINED_GLASS,
        amount: 2,
        tier: 1,
        ingredients: &[item(crate::voxel::block::GLASS, 2), item(403, 1)],
    },
    Recipe {
        result: crate::voxel::block::SACRED_BRONZE,
        amount: 2,
        tier: 2,
        ingredients: &[item(crate::tools::BRONZE_INGOT, 2), any(Family::Rock, 1)],
    },
    Recipe {
        result: crate::voxel::block::BOOKSHELF,
        amount: 1,
        tier: 1,
        ingredients: &[item(crate::voxel::block::PLANKS, 4), item(400, 2)],
    },
];

/// Slot withdrawals, or `None` when the backpack lacks something. Scarcest
/// ingredient first, so a broad request cannot eat what a narrow one needs.
pub(crate) fn plan(slots: &[Stack], recipe: &Recipe) -> Option<Vec<(usize, u16)>> {
    let mut order: Vec<&Ingredient> = recipe.ingredients.iter().collect();
    let supply = |ingredient: &Ingredient| -> u32 {
        slots
            .iter()
            .filter(|s| s.count > 0 && s.id != recipe.result && ingredient.accepts(s.id))
            .map(|s| u32::from(s.count))
            .sum()
    };
    order.sort_by_key(|i| supply(i));
    let mut left: Vec<u16> = slots.iter().map(|s| s.count).collect();
    let mut taken = Vec::new();
    for ingredient in order {
        let mut need = ingredient.count;
        for (index, stack) in slots.iter().enumerate() {
            if need == 0 {
                break;
            }
            if left[index] > 0 && stack.id != recipe.result && ingredient.accepts(stack.id) {
                let n = need.min(left[index]);
                left[index] -= n;
                need -= n;
                taken.push((index, n));
            }
        }
        if need > 0 {
            return None;
        }
    }
    Some(taken)
}

pub fn can_craft(inventory: &Inventory, recipe: &Recipe, tier: u8) -> bool {
    preview(inventory, recipe, tier).is_some()
}

pub fn has_ingredients(inventory: &Inventory, recipe: &Recipe) -> bool {
    plan(&inventory.slots, recipe).is_some()
}

fn preview(inventory: &Inventory, recipe: &Recipe, tier: u8) -> Option<Inventory> {
    if inventory.creative || !station_allows(tier, recipe) || recipe.amount == 0 {
        return None;
    }
    let withdrawals = plan(&inventory.slots, recipe)?;
    let mut after = inventory.clone();
    for (index, n) in withdrawals {
        let slot = &mut after.slots[index];
        slot.count -= n;
        if slot.count == 0 {
            *slot = Stack::default();
        }
    }
    for _ in 0..recipe.amount {
        if !after.add_block(recipe.result) {
            return None;
        }
    }
    Some(after)
}

/// All-or-nothing: if the output cannot fit, the backpack is left untouched.
pub fn craft(inventory: &mut Inventory, recipe: &Recipe, tier: u8) -> bool {
    let Some(after) = preview(inventory, recipe, tier) else {
        return false;
    };
    inventory.slots = after.slots;
    true
}

/// Bounded bulk fabrication. Each complete batch commits independently; a
/// blocked final batch never consumes ingredients or overflows the backpack.
pub fn craft_many(inventory: &mut Inventory, recipe: &Recipe, tier: u8, limit: u16) -> u16 {
    let mut crafted = 0;
    for _ in 0..limit.min(64) {
        if !craft(inventory, recipe, tier) {
            break;
        }
        crafted += 1;
    }
    crafted
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recipe_focus_finds_how_to_make_and_what_for() {
        let planks = crate::voxel::block::PLANKS;
        assert!(all_recipes().any(|r| focus_matches(r, planks, false)), "planks have a recipe");
        let uses: Vec<_> = all_recipes().filter(|r| focus_matches(r, planks, true)).collect();
        assert!(uses.len() >= 3, "planks feed several recipes");
        assert!(uses.iter().all(|r| r.ingredients.iter().any(|i| i.accepts(planks))));
    }
    #[test]
    fn benches_are_specialised_and_follow_the_progression_tiers() {
        use crate::fabrication::{station::*, *};
        let work = |id| all_recipes().find(|r| r.result == id).unwrap();
        assert_eq!(required_tier(work(crate::voxel::block::WORKBENCH)), BACKPACK);
        assert_eq!(required_tier(work(crate::voxel::block::FORGE)), ASSEMBLER);
        assert_eq!(required_tier(work(505)), ASSEMBLER);
        assert_eq!(required_tier(work(510)), ALLOY_FORGE);
        assert_eq!(required_tier(work(521)), station::SUPERALLOY);
        assert_eq!(required_tier(work(300)), SUIT_GEAR);
        // Bronze pick: housing from the printer plus bronze, at the assembler.
        let mut bronze = backpack(&[(TOOL_HOUSING, 1), (crate::tools::BRONZE_INGOT, 2)]);
        assert!(!craft(&mut bronze, work(505), BACKPACK));
        assert!(craft(&mut bronze, work(505), ASSEMBLER));
        // Crystal tools: the superalloy station, not the alloy forge.
        let crystal_kit = [(ALLOY_CHASSIS, 1), (TITANIUM_ALLOY, 1), (crate::tools::CRYSTAL, 1)];
        assert!(!craft(&mut backpack(&crystal_kit), work(521), ALLOY_FORGE));
        assert!(craft(&mut backpack(&crystal_kit), work(521), station::SUPERALLOY));
        // The master fabricator covers every bench; the ship printer none of them.
        assert!(craft(&mut backpack(&crystal_kit), work(521), MASTER));
        assert!(!craft(&mut backpack(&crystal_kit), work(521), 13));
        for recipe in all_recipes() {
            assert!(crate::items::definition(recipe.result).is_some());
        }
    }

    #[test]
    fn star_core_needs_master_fabricator_and_vesper_quotes_real_recipes() {
        use crate::fabrication::{station::*, *};
        let work = |id| all_recipes().find(|r| r.result == id).unwrap();
        assert_eq!(required_tier(work(crate::progression::STAR_CORE)), MASTER);
        let exact = |recipe: &Recipe, id: u16| {
            recipe
                .ingredients
                .iter()
                .find(|i| i.exact == id)
                .map_or(0, |i| i.count)
        };
        // The "Melhorar ferramentas" guidance step quotes these numbers.
        let bench = work(crate::voxel::block::WORKBENCH);
        assert_eq!(required_tier(bench), BACKPACK);
        assert_eq!(exact(bench, BENCH_FRAME), 1);
        let frame = work(BENCH_FRAME);
        assert_eq!(required_tier(frame), printer_tier(1));
        assert_eq!(exact(frame, FILAMENT), 2);
        assert_eq!(exact(frame, crate::fabrication::el::FE), 3);
        let forge = work(crate::voxel::block::FORGE);
        assert_eq!(required_tier(forge), ASSEMBLER);
        assert_eq!(exact(forge, BENCH_FRAME), 2);
        assert_eq!(exact(forge, crate::tools::IRON_INGOT), 4);
        assert_eq!(exact(forge, ALUMINIUM_SHELL), 1);
        assert_eq!(exact(forge, COPPER_COIL), 2);
        assert_eq!(required_tier(work(ALUMINIUM_SHELL)), printer_tier(2));
        let (_, text) = crate::progression::Progress {
            goals: 0b111 | (1 << 14) | (1 << 13),
            ..Default::default()
        }
        .next_action();
        // The guidance now quotes the surface (field) path.
        let field = |result: u16, tier: u8| {
            crate::fabrication::BENCH_RECIPES
                .iter()
                .find(|r| r.result == result && r.tier == tier && !r.ingredients.iter().any(|i| i.accepts(ALUMINIUM_SHELL)))
                .expect("field recipe")
        };
        let field_frame = field(BENCH_FRAME, BACKPACK);
        assert_eq!((exact(field_frame, crate::tools::IRON_INGOT), exact(field_frame, crate::voxel::block::PLANKS)), (2, 2));
        let field_forge = crate::fabrication::BENCH_RECIPES
            .iter()
            .filter(|r| r.result == crate::voxel::block::FORGE)
            .last()
            .unwrap();
        assert_eq!((exact(field_forge, BENCH_FRAME), exact(field_forge, crate::tools::IRON_INGOT)), (2, 6));
        let housing = field(TOOL_HOUSING, BACKPACK);
        assert_eq!((exact(housing, crate::tools::IRON_INGOT), exact(housing, crate::voxel::block::PLANKS)), (1, 1));
        let pick = crate::fabrication::BENCH_RECIPES.iter().filter(|r| r.result == 510).last().unwrap();
        assert_eq!(exact(pick, crate::tools::IRON_INGOT), 3);
        assert!(text.contains("2 lingotes + 2 tábuas") && text.contains("2 estruturas + 6 lingotes + 4 rochas") && text.contains("+ 3 lingotes"));
    }

    #[test]
    fn every_bench_recipe_is_reachable_without_cycles() {
        use crate::fabrication::*;
        // Iteratively mark what can be made: elements, mined/smelted basics
        // and anything whose ingredients and station are already available.
        let mut have: std::collections::HashSet<u16> = (ELEMENT_BASE..=ELEMENT_LAST).collect();
        have.extend([
            crate::tools::IRON_INGOT,
            crate::tools::COPPER_INGOT,
            crate::tools::TIN_INGOT,
            crate::tools::GOLD_INGOT,
            crate::tools::BRONZE_INGOT,
            crate::tools::CRYSTAL,
            crate::tools::WATER,
            crate::voxel::block::GLASS,
            crate::voxel::block::PLANKS,
            3,   // pre-Rupture steel plate from wrecks
            400, // plant fibre
        ]);
        let mut stations: std::collections::HashSet<u8> = [station::BACKPACK, 10, 11, 12, 13].into();
        let station_of_block = |id: u16| station_code(id);
        let recipes: Vec<&Recipe> = all_recipes().collect();
        loop {
            let mut changed = false;
            for r in &recipes {
                if have.contains(&r.result) {
                    continue;
                }
                let station_ok = stations.iter().any(|s| satisfies(*s, r.tier));
                let inputs_ok = r.ingredients.iter().all(|i| {
                    if i.exact != 0 {
                        have.contains(&i.exact)
                    } else {
                        true // family ingredients are always gatherable
                    }
                });
                if station_ok && inputs_ok {
                    have.insert(r.result);
                    let code = station_of_block(r.result);
                    if code > 0 {
                        stations.insert(code);
                    }
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        for r in BENCH_RECIPES {
            assert!(have.contains(&r.result), "unreachable: {:?}", crate::items::definition(r.result).map(|d| d.name));
        }
        assert!(stations.contains(&station::MASTER), "the master fabricator must be reachable");
    }

    #[test]
    fn repairs_preserve_tools_and_consume_only_the_matching_material() {
        let mut inv = backpack(&[(505, 1), (crate::tools::BRONZE_INGOT, 2)]);
        inv.selected = 0;
        inv.slots[0].wear = 150;
        let before = inv.slots;
        assert!(!repair_selected(&mut inv, 1));
        assert_eq!(before, inv.slots);
        assert!(repair_selected(&mut inv, 2));
        assert_eq!(inv.slots[0].id, 505);
        assert_eq!(inv.slots[0].wear, 80);
        assert_eq!(inv.slots[1].count, 1);
        inv.slots[0].wear = 1;
        assert!(repair_selected(&mut inv, 2));
        assert_eq!(inv.slots[0].wear, 0);
        let before = inv.slots;
        assert!(!repair_selected(&mut inv, 3));
        assert_eq!(before, inv.slots);
    }

    fn backpack(items: &[(u16, u16)]) -> Inventory {
        let mut inventory = Inventory::default();
        inventory.slots.fill(Stack::default());
        inventory.capacity_kg = 10_000.0;
        for (i, (id, count)) in items.iter().enumerate() {
            inventory.slots[i] = Stack {
                id: *id,
                count: *count,
                wear: 0,
            };
        }
        inventory
    }

    fn recipe(result: u16) -> &'static Recipe {
        RECIPES.iter().find(|r| r.result == result).unwrap()
    }

    fn count(inventory: &Inventory, id: u16) -> u16 {
        inventory
            .slots
            .iter()
            .filter(|s| s.id == id)
            .map(|s| s.count)
            .sum()
    }

    #[test]
    fn availability_includes_output_weight_and_does_not_mutate_inventory() {
        let mut inv = backpack(&[(181, 3)]);
        let recipe = recipe(23);
        inv.capacity_kg = 0.1;
        let before = inv.slots;
        assert!(!can_craft(&inv, recipe, 1));
        assert_eq!(inv.slots, before);
        assert!(!craft(&mut inv, recipe, 1));
        assert_eq!(inv.slots, before);
        inv.capacity_kg = 100.0;
        assert!(can_craft(&inv, recipe, 1));
    }

    #[test]
    fn bulk_fabrication_stops_cleanly_and_respects_batch_limit() {
        let mut inv = backpack(&[(181, 12)]);
        let r = recipe(23);
        assert_eq!(craft_many(&mut inv, r, 1, 2), 2);
        assert_eq!(count(&inv, 23), 4);
        assert_eq!(count(&inv, 181), 6);
        assert_eq!(craft_many(&mut inv, r, 1, 64), 2);
        assert_eq!(count(&inv, 23), 8);
        assert_eq!(count(&inv, 181), 0);
        let before = inv.slots;
        assert_eq!(craft_many(&mut inv, r, 1, 64), 0);
        assert_eq!(inv.slots, before);
    }

    #[test]
    fn every_recipe_makes_a_real_item_and_every_item_has_a_family() {
        for r in RECIPES.iter().chain(WORKSHOP_RECIPES) {
            assert!(crate::items::definition(r.result).is_some());
            assert!(!r.ingredients.is_empty());
            // Replaced recipes live only in fabrication::BENCH_RECIPES.
            assert!(!crate::fabrication::replaced(r.result), "old recipe for {} still present", r.result);
        }
        for item in crate::items::catalog() {
            assert!(
                crate::equipment::slot_of(item.id).is_some()
                    || family_of(item.id).is_some()
                    // Printed components are manufactured parts, not raw material.
                    || crate::fabrication::component(item.id).is_some()
                    || item.id >= 500,
                "{}",
                item.name
            );
        }
    }

    #[test]
    fn any_item_of_the_family_works_and_quantities_are_exact() {
        // Two different ice biomes from different planets combine.
        let mut inv = backpack(&[(181, 2), (174, 2)]);
        assert!(craft(&mut inv, recipe(23), 1));
        assert_eq!(count(&inv, 23), 2);
        assert_eq!(count(&inv, 181) + count(&inv, 174), 1);
    }

    #[test]
    fn properties_and_station_tier_are_enforced() {
        // Metallic class biomes have hardness 6, regolith 22 only 3.5.
        let mut soft = backpack(&[(22, 9), (1, 2)]);
        assert!(!craft(&mut soft, recipe(2), 2));
        let mut hard = backpack(&[(198, 3), (1, 1)]);
        assert!(!craft(&mut hard, recipe(2), 1), "needs the mothership");
        assert!(craft(&mut hard, recipe(2), 2));
        assert_eq!(count(&hard, 2), 2);
        assert_eq!(count(&hard, 198), 0);
    }

    #[test]
    fn nothing_is_lost_when_it_fails_and_alloys_are_never_consumed() {
        let mut inv = backpack(&[(181, 3)]);
        inv.capacity_kg = 0.0;
        let before = inv.slots;
        assert!(!craft(&mut inv, recipe(23), 1));
        assert_eq!(inv.slots, before);
        let mut alloys = backpack(&[(2, 12), (3, 12), (1, 1)]);
        assert!(!craft(&mut alloys, recipe(2), 2));
        assert_eq!(count(&alloys, 2), 12);
        let mut creative = backpack(&[(181, 3)]);
        creative.set_creative(true);
        assert!(!craft(&mut creative, recipe(23), 1));
    }
}

#[cfg(test)]
mod stone_tests {
    #[test]
    fn sedimentary_stone_makes_the_first_pickaxe() {
        let mut inv = crate::inventory::Inventory::default();
        inv.slots = [crate::inventory::Stack::default(); crate::inventory::SLOT_COUNT];
        for _ in 0..3 {
            assert!(inv.add_block(284)); // limestone
        }
        let recipe = super::all_recipes().find(|r| r.result == 500).expect("stone pickaxe recipe");
        assert!(super::can_craft(&inv, recipe, 1), "limestone counts as stone");
    }
}
