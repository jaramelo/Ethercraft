//! Procedural cuisine. Each of the six Earth food lineages yields its own
//! produce; grain bakes into bread. Dishes are not hand-written: every
//! unordered pair of the ten kitchen ingredients becomes one dish whose name,
//! nutrition, healing and side effect derive from what went into it
//! (45 combinations). Ids are stable because the pair order is fixed.
use crate::{crafting::Recipe, tools};
use std::sync::OnceLock;

/// Produce of food lineage `slot` (wheat, sorghum, blackberry, blueberry,
/// apple, plum), then bread.
pub const PRODUCE_FIRST: u16 = 590;
pub const BREAD: u16 = 596;
pub const DISH_FIRST: u16 = 600;

pub fn produce(slot: u8) -> u16 {
    if slot < 6 {
        PRODUCE_FIRST + u16::from(slot)
    } else {
        750 + u16::from(slot % 42 - 6)
    }
}

pub fn base_produce(id: u16) -> u16 {
    if (750..786).contains(&id) {
        PRODUCE_FIRST + (id - 750) % 6
    } else {
        id
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Grain,
    Berry,
    Fruit,
    Meat,
    Dairy,
    Fungus,
    Liquid,
}

struct Ingredient {
    id: u16,
    /// Word used inside a dish name ("de trigo", "com amora").
    word: &'static str,
    kind: Kind,
    food: f64,
}

const fn ing(id: u16, word: &'static str, kind: Kind, food: f64) -> Ingredient {
    Ingredient {
        id,
        word,
        kind,
        food,
    }
}

const KITCHEN: [Ingredient; 10] = [
    ing(PRODUCE_FIRST, "trigo", Kind::Grain, 8.0),
    ing(PRODUCE_FIRST + 1, "sorgo", Kind::Grain, 8.0),
    ing(PRODUCE_FIRST + 2, "amora", Kind::Berry, 14.0),
    ing(PRODUCE_FIRST + 3, "mirtilo", Kind::Berry, 14.0),
    ing(PRODUCE_FIRST + 4, "maçã", Kind::Fruit, 18.0),
    ing(PRODUCE_FIRST + 5, "ameixa", Kind::Fruit, 18.0),
    ing(tools::COOKED_MEAT, "carne", Kind::Meat, 50.0),
    ing(tools::MILK, "leite", Kind::Dairy, 25.0),
    ing(tools::MUSHROOM, "cogumelo", Kind::Fungus, 12.0),
    ing(tools::WATER, "água", Kind::Liquid, 0.0),
];

#[derive(Clone, Debug)]
pub struct Dish {
    pub id: u16,
    pub name: String,
    pub nutrition: f64,
    pub healing: f64,
    /// Index into `progression::EFFECTS` and its duration in seconds.
    pub effect: Option<(usize, f64)>,
    pub parts: [u16; 2],
}

/// Cooking technique chosen by the pair of ingredient kinds.
fn technique(a: Kind, b: Kind) -> &'static str {
    use Kind::*;
    let has = |k| a == k || b == k;
    match (a, b) {
        (Grain, Grain) => "Pão misto",
        _ if has(Liquid) && has(Grain) => "Mingau",
        _ if has(Liquid) && has(Meat) => "Caldo",
        _ if has(Liquid) && has(Fungus) => "Sopa",
        _ if has(Liquid) => "Suco",
        _ if has(Meat) && has(Grain) => "Empadão",
        _ if has(Meat) && has(Fungus) => "Guisado",
        _ if has(Meat) && has(Dairy) => "Fricassê",
        _ if has(Meat) => "Carne glaceada",
        _ if has(Dairy) && has(Grain) => "Panqueca",
        _ if has(Dairy) && has(Fungus) => "Creme",
        _ if has(Dairy) => "Iogurte",
        _ if has(Fungus) && has(Grain) => "Risoto",
        _ if has(Fungus) => "Salteado",
        _ if has(Grain) => "Torta",
        _ => "Compota",
    }
}

fn effect(a: Kind, b: Kind) -> Option<(usize, f64)> {
    use Kind::*;
    let has = |k| a == k || b == k;
    // Protein steadies the body, berries sharpen focus, sugar + starch is
    // quick energy. Plain combinations simply feed.
    if has(Meat) {
        Some((2, 90.0))
    } else if has(Berry) && (has(Dairy) || has(Berry)) {
        Some((1, 60.0))
    } else if has(Grain) && (has(Fruit) || has(Berry)) {
        Some((0, 60.0))
    } else {
        None
    }
}

pub fn dishes() -> &'static [Dish] {
    static DISHES: OnceLock<Vec<Dish>> = OnceLock::new();
    DISHES.get_or_init(|| {
        let mut out = Vec::new();
        for (i, a) in KITCHEN.iter().enumerate() {
            for b in &KITCHEN[i + 1..] {
                let name = format!("{} de {} com {}", technique(a.kind, b.kind), a.word, b.word);
                // Cooking together is worth more than eating raw apart.
                let nutrition = ((a.food + b.food) * 1.35 + 10.0).min(95.0);
                out.push(Dish {
                    id: DISH_FIRST + out.len() as u16,
                    name,
                    nutrition,
                    healing: (nutrition * 0.08).round().clamp(2.0, 8.0),
                    effect: effect(a.kind, b.kind),
                    parts: [a.id, b.id],
                });
            }
        }
        out
    })
}

pub fn dish(id: u16) -> Option<&'static Dish> {
    dishes().get(usize::from(id.checked_sub(DISH_FIRST)?))
}

/// Name and category of produce, bread and dishes.
pub fn name(id: u16) -> Option<String> {
    const PRODUCE: [&str; 6] = ["Trigo", "Sorgo", "Amora", "Mirtilo", "Maçã", "Ameixa"];
    if (750..786).contains(&id) {
        let slot = id - 750 + 6;
        return Some(format!(
            "{} · {}",
            PRODUCE[usize::from(slot % 6)],
            crate::universe::food_plants::CULTIVAR_NAMES[usize::from(slot / 6)]
        ));
    }
    if id == BREAD {
        return Some("Pão".into());
    }
    if let Some(n) = id
        .checked_sub(PRODUCE_FIRST)
        .and_then(|i| PRODUCE.get(usize::from(i)))
    {
        return Some((*n).into());
    }
    dish(id).map(|d| d.name.clone())
}

pub fn all_ids() -> impl Iterator<Item = u16> {
    (PRODUCE_FIRST..=BREAD)
        .chain(750..786)
        .chain(dishes().iter().map(|d| d.id))
}

/// Raw nutrition of produce and bread (dishes carry their own).
pub fn nutrition(id: u16) -> Option<f64> {
    let id = base_produce(id);
    if id == BREAD {
        return Some(32.0);
    }
    if let Some(d) = dish(id) {
        return Some(d.nutrition);
    }
    KITCHEN
        .iter()
        .find(|i| i.id == id && (PRODUCE_FIRST..BREAD).contains(&id))
        .map(|i| i.food)
}

/// Dish recipes for the fabrication panel: one of each ingredient.
pub fn recipes() -> &'static [Recipe] {
    static RECIPES: OnceLock<Vec<Recipe>> = OnceLock::new();
    RECIPES.get_or_init(|| {
        dishes()
            .iter()
            .map(|d| Recipe {
                result: d.id,
                amount: 1,
                tier: 1,
                ingredients: Box::leak(Box::new([
                    crate::crafting::exact(d.parts[0], 1),
                    crate::crafting::exact(d.parts[1], 1),
                ])),
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn at_least_forty_distinct_procedural_dishes() {
        let d = dishes();
        assert!(d.len() >= 40);
        let names: std::collections::HashSet<_> = d.iter().map(|d| &d.name).collect();
        assert_eq!(names.len(), d.len());
        for dish in d {
            assert!(dish.nutrition > 0.0 && dish.nutrition <= 95.0);
            assert_ne!(dish.parts[0], dish.parts[1]);
            assert!(crate::items::definition(dish.id).is_some());
            assert!(crate::tools::nutrition(dish.id).is_some());
        }
        // Every kitchen ingredient appears in exactly nine dishes.
        for i in &KITCHEN {
            assert_eq!(d.iter().filter(|x| x.parts.contains(&i.id)).count(), 9);
        }
        assert!(d.iter().any(|x| x.effect.is_some()) && d.iter().any(|x| x.effect.is_none()));
    }

    #[test]
    fn dish_recipes_cook_from_their_two_ingredients() {
        let mut inv = crate::inventory::Inventory::default();
        inv.slots.fill(Default::default());
        inv.capacity_kg = 1000.0;
        inv.slots[0] = crate::inventory::Stack {
            id: produce(0),
            count: 1,
            wear: 0,
        };
        inv.slots[1] = crate::inventory::Stack {
            id: produce(4),
            count: 1,
            wear: 0,
        };
        let recipe = recipes()
            .iter()
            .find(|r| dish(r.result).unwrap().parts == [produce(0), produce(4)])
            .unwrap();
        assert!(crate::crafting::craft(&mut inv, recipe, 1));
        assert_eq!(
            inv.slots.iter().filter(|s| s.id == recipe.result).count(),
            1
        );
        assert!(inv
            .slots
            .iter()
            .all(|s| s.id != produce(0) && s.id != produce(4)));
        assert_eq!(dish(recipe.result).unwrap().name, "Torta de trigo com maçã");
    }
}
