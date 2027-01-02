//! Recipe planner: from "I want N of X" and what is in the backpack, the one
//! next action (craft, smelt or gather a raw material). Pure and testable.
use crate::crafting::{all_recipes, Ingredient, Recipe};
use crate::fabrication::satisfies;
use std::collections::HashMap;

/// Tier code for "a furnace is available" (not a crafting station).
pub const FURNACE: u8 = 250;

/// Something to collect from the world.
#[derive(Clone, Copy, Debug)]
pub enum Want {
    Item(u16),
    Kind(Ingredient),
    /// Fuel whose fire reaches at least this temperature (K).
    Fuel(f64),
    /// Any natural block fit for masonry.
    Terrain,
}

impl Want {
    pub fn accepts(&self, id: u16) -> bool {
        match self {
            Want::Item(item) => crate::cuisine::base_produce(id) == *item,
            Want::Kind(ing) => ing.accepts(id),
            Want::Fuel(min_k) => crate::stations::burn_seconds(id) > 0.0 && fire_k(id) >= *min_k,
            Want::Terrain => super::blueprint::terrain(id),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Want::Item(id) => crate::items::definition(*id).map_or(format!("item {id}"), |d| d.name),
            Want::Kind(ing) if ing.exact != 0 => Want::Item(ing.exact).label(),
            Want::Kind(ing) => ing.family.label().to_string(),
            Want::Fuel(k) => format!("combustível ≥ {k:.0} K"),
            Want::Terrain => "pedra ou terra para alvenaria".into(),
        }
    }
}

/// Furnace fire temperature for a fuel (mirrors `Station::tick`).
pub fn fire_k(id: u16) -> f64 {
    match id {
        130 | crate::voxel::block::PLANKS => 1150.0,
        crate::tools::RTG_CELL => 1950.0,
        _ => 1750.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Next {
    Have,
    Craft(&'static Recipe),
    Smelt,
    Gather(Want, u32),
    Stuck,
}

/// Virtual backpack the planner spends from.
#[derive(Clone, Debug, Default)]
pub struct Stock(HashMap<u16, u32>);

impl Stock {
    pub fn of(inventory: &crate::inventory::Inventory) -> Self {
        let mut map = HashMap::new();
        for s in inventory.slots.iter().filter(|s| s.count > 0) {
            *map.entry(s.id).or_insert(0) += u32::from(s.count);
        }
        Self(map)
    }

    pub fn count(&self, want: &Want) -> u32 {
        self.0.iter().filter(|(id, _)| want.accepts(**id)).map(|(_, n)| *n).sum()
    }

    pub fn add(&mut self, id: u16, n: u32) {
        *self.0.entry(id).or_insert(0) += n;
    }

    /// Spends up to `n` accepted items; returns how many were taken.
    pub fn take(&mut self, want: &Want, n: u32) -> u32 {
        let mut ids: Vec<u16> = self.0.keys().copied().filter(|id| want.accepts(*id)).collect();
        ids.sort_unstable();
        let mut left = n;
        for id in ids {
            let have = self.0.get_mut(&id).expect("listed");
            let k = (*have).min(left);
            *have -= k;
            left -= k;
            if left == 0 {
                break;
            }
        }
        n - left
    }
}

fn printer(tier: u8) -> bool {
    (10..=13).contains(&tier)
}

/// Items the furnace turns into `target`, lumps first.
pub(crate) fn smelt_inputs(target: u16) -> Vec<u16> {
    let mut ids: Vec<u16> = (1..1200u16)
        .filter(|id| crate::stations::smelt(*id) == Some(target) && crate::crafting::family_of(*id) != Some(crate::crafting::Family::Ice))
        .collect();
    ids.sort_by_key(|id| *id != crate::tools::IRON_LUMP);
    ids
}

pub struct Planner<'a> {
    pub tiers: &'a [u8],
    /// Wants the agent gave up on (nothing found while exploring).
    pub banned: &'a dyn Fn(&Want) -> bool,
}

impl Planner<'_> {
    /// The next action towards holding `count` of `target`.
    pub fn next(&self, target: u16, count: u32, stock: &mut Stock) -> Next {
        self.item(target, count, stock, 0)
    }

    fn can_use(&self, tier: u8) -> bool {
        !printer(tier) && self.tiers.iter().any(|t| *t != FURNACE && satisfies(*t, tier))
    }

    fn item(&self, target: u16, count: u32, stock: &mut Stock, depth: u8) -> Next {
        let got = stock.take(&Want::Item(target), count);
        if got == count {
            return Next::Have;
        }
        let short = count - got;
        if depth > 7 {
            return Next::Stuck;
        }
        // Iron lumps come out of the ground on every world; magnetite, which
        // they can also be made of, is only on some. It is used if at hand.
        let dug = target == crate::tools::IRON_LUMP;
        for recipe in all_recipes().filter(|r| r.result == target && self.can_use(r.tier)) {
            // One craft possible now: do it (progress beats perfect plans).
            if matches!(self.ingredients(recipe, 1, &mut stock.clone(), depth), Next::Have) {
                return Next::Craft(recipe);
            }
            if dug {
                continue;
            }
            let times = short.div_ceil(u32::from(recipe.amount.max(1)));
            match self.ingredients(recipe, times, &mut stock.clone(), depth) {
                Next::Stuck => continue,
                Next::Have => return Next::Craft(recipe),
                next => return next,
            }
        }
        let inputs = smelt_inputs(target);
        if !inputs.is_empty() {
            if !self.tiers.contains(&FURNACE) {
                // The furnace itself is the next thing to make.
                return match self.item(crate::voxel::block::FURNACE, 1, &mut stock.clone(), depth + 1) {
                    Next::Have => Next::Stuck,
                    next => next,
                };
            }
            let input = inputs.iter().copied().find(|id| stock.count(&Want::Item(*id)) > 0).unwrap_or(inputs[0]);
            let fuel = Want::Fuel(crate::stations::process_temperature(input));
            let has_input = stock.count(&Want::Item(input)) > 0;
            let has_fuel = stock.count(&fuel) > 0;
            if has_input && has_fuel {
                return Next::Smelt;
            }
            if !has_input {
                return self.item(input, short, stock, depth + 1);
            }
            return if (self.banned)(&fuel) { Next::Stuck } else { Next::Gather(fuel, short.div_ceil(8)) };
        }
        let want = Want::Item(target);
        if (self.banned)(&want) || (!dug && all_recipes().any(|r| r.result == target)) || crate::fabrication::element_of(target).is_some() {
            // Crafted things with no usable recipe cannot be dug up; element
            // units only come as by-products of mining.
            return Next::Stuck;
        }
        Next::Gather(want, short)
    }

    fn ingredients(&self, recipe: &Recipe, times: u32, stock: &mut Stock, depth: u8) -> Next {
        let mut first = None;
        for ing in recipe.ingredients {
            let need = u32::from(ing.count) * times;
            let next = if ing.exact != 0 {
                self.item(ing.exact, need, stock, depth + 1)
            } else {
                let want = Want::Kind(*ing);
                let got = stock.take(&want, need);
                if got == need {
                    Next::Have
                } else if (self.banned)(&want) {
                    Next::Stuck
                } else {
                    Next::Gather(want, need - got)
                }
            };
            match next {
                // Any dead end sinks the whole recipe, even after a doable step.
                Next::Stuck => return Next::Stuck,
                Next::Have => {}
                other => {
                    first.get_or_insert(other);
                }
            }
        }
        first.unwrap_or(Next::Have)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabrication::station;
    use crate::inventory::{Inventory, Stack};

    fn inv(items: &[(u16, u16)]) -> Inventory {
        let mut inv = Inventory::default();
        for s in inv.slots.iter_mut() {
            *s = Stack::default();
        }
        for (i, (id, n)) in items.iter().enumerate() {
            inv.slots[i] = Stack { id: *id, count: *n, wear: 0 };
        }
        inv
    }

    #[test]
    fn planks_come_from_logs_and_logs_from_the_world() {
        let never = |_: &Want| false;
        let p = Planner { tiers: &[station::BACKPACK], banned: &never };
        assert!(matches!(p.next(crate::voxel::block::PLANKS, 8, &mut Stock::of(&inv(&[]))), Next::Gather(Want::Item(130), 2)));
        match p.next(crate::voxel::block::PLANKS, 8, &mut Stock::of(&inv(&[(130, 1)]))) {
            Next::Craft(r) => assert_eq!(r.result, crate::voxel::block::PLANKS),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn iron_ingots_need_a_furnace_ore_and_coal() {
        let never = |_: &Want| false;
        let no_furnace = Planner { tiers: &[station::BACKPACK], banned: &never };
        // No furnace yet: the plan asks for stone to build one.
        assert!(matches!(no_furnace.next(crate::tools::IRON_INGOT, 4, &mut Stock::of(&inv(&[]))), Next::Gather(Want::Kind(_), 8)));
        let p = Planner { tiers: &[station::BACKPACK, FURNACE], banned: &never };
        assert!(matches!(p.next(crate::tools::IRON_INGOT, 4, &mut Stock::of(&inv(&[]))), Next::Gather(Want::Item(crate::tools::IRON_LUMP), 4)));
        // Magnetite is used when it is at hand, and never looked for.
        match p.next(crate::tools::IRON_INGOT, 4, &mut Stock::of(&inv(&[(crate::rendering::building_blocks::MAGNETITE, 2)]))) {
            Next::Craft(r) => assert_eq!(r.result, crate::tools::IRON_LUMP),
            other => panic!("{other:?}"),
        }
        match p.next(crate::tools::IRON_INGOT, 4, &mut Stock::of(&inv(&[(crate::tools::IRON_LUMP, 4), (130, 5)]))) {
            Next::Gather(Want::Fuel(k), _) => assert!(k > 1150.0, "wood is too cold for iron"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            p.next(crate::tools::IRON_INGOT, 4, &mut Stock::of(&inv(&[(crate::tools::IRON_LUMP, 4), (crate::tools::COAL_LUMP, 1)]))),
            Next::Smelt
        ));
    }

    #[test]
    fn steel_pickaxe_plan_walks_the_field_path() {
        use crate::voxel::block::{FORGE, PLANKS, WORKBENCH};
        let never = |_: &Want| false;
        let iron = crate::tools::IRON_INGOT;
        // At the forge with enough iron and a housing: craft the pickaxe.
        let forge = Planner { tiers: &[station::BACKPACK, station::ALLOY_FORGE, FURNACE], banned: &never };
        match forge.next(510, 1, &mut Stock::of(&inv(&[(iron, 3), (crate::fabrication::TOOL_HOUSING, 1)]))) {
            Next::Craft(r) => assert_eq!(r.result, 510),
            other => panic!("{other:?}"),
        }
        // Housing missing: it is crafted in the backpack from iron and planks.
        match forge.next(510, 1, &mut Stock::of(&inv(&[(iron, 4), (PLANKS, 1)]))) {
            Next::Craft(r) => assert_eq!(r.result, crate::fabrication::TOOL_HOUSING),
            other => panic!("{other:?}"),
        }
        // The forge needs frames, iron and rock at the workbench, never the printer.
        let bench = Planner { tiers: &[station::BACKPACK, station::ASSEMBLER, FURNACE], banned: &never };
        match bench.next(FORGE, 1, &mut Stock::of(&inv(&[(crate::fabrication::BENCH_FRAME, 2), (iron, 6), (1, 4)]))) {
            Next::Craft(r) => assert_eq!(r.result, FORGE),
            other => panic!("{other:?}"),
        }
        match bench.next(WORKBENCH, 1, &mut Stock::of(&inv(&[(iron, 2), (PLANKS, 2)]))) {
            Next::Craft(r) => assert_eq!(r.result, crate::fabrication::BENCH_FRAME),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn banned_wants_make_the_plan_stuck_instead_of_looping() {
        let all = |_: &Want| true;
        let p = Planner { tiers: &[station::BACKPACK], banned: &all };
        assert!(matches!(p.next(crate::voxel::block::GLASS, 2, &mut Stock::of(&inv(&[]))), Next::Stuck));
    }
}
