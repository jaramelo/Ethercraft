//! The Lázaro-09 keeps working while the astronaut is away: orders feed on
//! the depot, batch by batch. Also what a dismantled item gives back.
use crate::{
    crafting::{all_recipes, plan, Recipe},
    depot::Depot,
    inventory::Stack,
};
use serde::{Deserialize, Serialize};

pub const MAX_ORDERS: usize = 6;
pub const MAX_BATCHES: u32 = 99;
pub const BATCH_S: f64 = 12.0;
/// Energy of one batch, and what production never touches: jumps, printing
/// by hand and life support need it.
pub const BATCH_ENERGY: f64 = 0.8;
pub const ENERGY_RESERVE: f64 = 20.0;
/// Seconds between two looks at the depot for a missing material.
const RETRY_S: f64 = 1.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Waiting,
    Running,
    NoMaterial,
    NoStation,
    NoEnergy,
    DepotFull,
}

impl State {
    pub fn label(self) -> &'static str {
        match self {
            Self::Waiting => "na fila",
            Self::Running => "fabricando",
            Self::NoMaterial => "falta material no depósito",
            Self::NoStation => "falta a bancada no casco",
            Self::NoEnergy => "energia na reserva",
            Self::DepotFull => "depósito cheio",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Order {
    pub result: u16,
    pub amount: u16,
    pub tier: u8,
    /// Batches still to finish.
    pub left: u32,
    #[serde(default)]
    pub done_s: f64,
    /// Materials of the batch on the bench; given back if it is cancelled.
    #[serde(default)]
    pub loaded: Vec<(u16, u32)>,
    #[serde(skip)]
    pub state: State,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub orders: Vec<Order>,
    #[serde(skip)]
    retry_s: f64,
}

impl Line {
    pub fn order(&mut self, recipe: &Recipe, batches: u32) -> Result<(), &'static str> {
        if let Some(same) = self.orders.iter_mut().find(|o| o.result == recipe.result && o.tier == recipe.tier && o.amount == recipe.amount) {
            same.left = (same.left + batches).min(MAX_BATCHES);
            return Ok(());
        }
        if self.orders.len() >= MAX_ORDERS {
            return Err("A linha de produção já tem seis pedidos.");
        }
        self.orders.push(Order {
            result: recipe.result,
            amount: recipe.amount,
            tier: recipe.tier,
            left: batches.clamp(1, MAX_BATCHES),
            done_s: 0.0,
            loaded: Vec::new(),
            state: State::Waiting,
        });
        Ok(())
    }

    pub fn cancel(&mut self, i: usize, depot: &mut Depot) {
        if i < self.orders.len() {
            // Over capacity for once beats losing the player's material.
            for (id, n) in self.orders.remove(i).loaded {
                *depot.items.entry(id).or_insert(0) += n;
            }
        }
    }

    /// Advances up to `arms` orders; returns what came out. `station` tells
    /// whether the hull can make a recipe of that tier.
    pub fn tick(&mut self, dt: f64, arms: usize, energy: &mut f64, depot: &mut Depot, station: impl Fn(u8) -> bool) -> Vec<(u16, u16)> {
        let mut out = Vec::new();
        if self.orders.is_empty() || !dt.is_finite() || dt <= 0.0 {
            return out;
        }
        self.retry_s -= dt;
        let look = self.retry_s <= 0.0;
        if look {
            self.retry_s = RETRY_S;
        }
        let mut busy = 0;
        for order in &mut self.orders {
            if order.loaded.is_empty() {
                if busy >= arms {
                    order.state = State::Waiting;
                    continue;
                }
                if !look {
                    // The arm stays with an order between two batches.
                    busy += usize::from(order.state == State::Running);
                    continue;
                }
                order.state = if !station(order.tier) {
                    State::NoStation
                } else if *energy < ENERGY_RESERVE + BATCH_ENERGY {
                    State::NoEnergy
                } else if let Some(taken) = load(order, depot) {
                    *energy -= BATCH_ENERGY;
                    order.loaded = taken;
                    order.done_s = 0.0;
                    State::Running
                } else {
                    State::NoMaterial
                };
                if order.state != State::Running {
                    continue;
                }
            } else if busy >= arms {
                continue;
            }
            busy += 1;
            order.done_s += dt;
            if order.done_s < BATCH_S {
                order.state = State::Running;
            } else if depot.free() < u32::from(order.amount) {
                order.state = State::DepotFull;
            } else {
                *depot.items.entry(order.result).or_insert(0) += u32::from(order.amount);
                out.push((order.result, order.amount));
                order.loaded.clear();
                order.left -= 1;
            }
        }
        self.orders.retain(|o| o.left > 0);
        out
    }

    /// Drops what a damaged save could carry.
    pub fn sanitize(&mut self) {
        self.orders.truncate(MAX_ORDERS);
        self.orders.retain_mut(|o| {
            o.left = o.left.min(MAX_BATCHES);
            o.loaded.retain(|(id, n)| *n > 0 && crate::items::definition(*id).is_some());
            o.left > 0 && o.amount > 0 && o.done_s.is_finite() && crate::items::definition(o.result).is_some()
        });
    }
}

/// Takes one batch of materials out of the depot, by any recipe that fits.
fn load(order: &Order, depot: &mut Depot) -> Option<Vec<(u16, u32)>> {
    let slots: Vec<Stack> = depot.items.iter().map(|(id, n)| Stack { id: *id, count: (*n).min(u32::from(u16::MAX)) as u16, wear: 0 }).collect();
    let taken = all_recipes()
        .filter(|r| r.result == order.result && r.tier == order.tier && r.amount == order.amount)
        .find_map(|r| plan(&slots, r))?;
    let mut loaded: Vec<(u16, u32)> = Vec::new();
    for (slot, n) in taken {
        let id = slots[slot].id;
        let left = depot.items.get_mut(&id)?;
        *left -= u32::from(n);
        if *left == 0 {
            depot.items.remove(&id);
        }
        loaded.push((id, u32::from(n)));
    }
    Some(loaded)
}

/// Parts recovered from `units` of an item at `rate` (below 1). With more
/// than one recipe, only what all of them use and the smallest count comes
/// back, so making it one way and dismantling it never turns a profit.
pub fn salvage(stack: Stack, rate: f64) -> Option<(u16, Vec<(u16, u16)>)> {
    if stack.count == 0 || crate::tools::nutrition(stack.id).is_some() || crate::crafting::family_of(stack.id).is_some() {
        return None;
    }
    let recipes: Vec<&Recipe> = all_recipes().filter(|r| r.result == stack.id && r.amount > 0).collect();
    let units = recipes.iter().map(|r| r.amount).max()?;
    let worn = crate::tools::tool(stack.id).map_or(1.0, |t| 1.0 - f64::from(stack.wear.min(t.durability)) / f64::from(t.durability.max(1)));
    let parts: Vec<(u16, u16)> = recipes[0]
        .ingredients
        .iter()
        .filter(|i| i.exact != 0)
        .filter_map(|part| {
            let least = recipes
                .iter()
                .map(|r| {
                    let used: u16 = r.ingredients.iter().filter(|i| i.exact == part.exact).map(|i| i.count).sum();
                    f64::from(used) * f64::from(units) / f64::from(r.amount)
                })
                .fold(f64::INFINITY, f64::min);
            let n = (least * rate * worn).floor() as u16;
            (n > 0).then_some((part.exact, n))
        })
        .collect();
    (!parts.is_empty()).then_some((units, parts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fabrication::{self as fab, el};

    fn recipe(id: u16) -> &'static Recipe {
        all_recipes().find(|r| r.result == id).unwrap()
    }

    fn run(line: &mut Line, seconds: u32, arms: usize, energy: &mut f64, depot: &mut Depot) {
        for _ in 0..seconds * 4 {
            line.tick(0.25, arms, energy, depot, |t| fab::satisfies(10, t));
        }
    }

    #[test]
    fn orders_turn_depot_material_into_parts_and_stop_without_it() {
        let mut depot = Depot::default();
        depot.items.insert(el::CU, 4);
        let (mut line, mut energy) = (Line::default(), 100.0);
        line.order(recipe(fab::COPPER_COIL), 3).unwrap();
        run(&mut line, 60, 1, &mut energy, &mut depot);
        assert_eq!(depot.items.get(&fab::COPPER_COIL), Some(&4), "two batches of two");
        assert_eq!(depot.items.get(&el::CU), None);
        assert_eq!((line.orders[0].left, line.orders[0].state), (1, State::NoMaterial));
        assert!((energy - (100.0 - 2.0 * BATCH_ENERGY)).abs() < 1e-9);
        depot.items.insert(el::CU, 2);
        run(&mut line, 20, 1, &mut energy, &mut depot);
        assert!(line.orders.is_empty(), "finished orders leave the line");
    }

    #[test]
    fn a_blocked_order_lets_the_next_one_work_and_a_cancelled_one_pays_back() {
        let mut depot = Depot::default();
        depot.items.insert(el::CU, 2);
        let (mut line, mut energy) = (Line::default(), 100.0);
        line.order(recipe(fab::FILAMENT), 1).unwrap();
        line.order(recipe(fab::COPPER_COIL), 1).unwrap();
        run(&mut line, 5, 1, &mut energy, &mut depot);
        assert_eq!(line.orders[0].state, State::NoMaterial);
        assert_eq!(line.orders[1].state, State::Running);
        line.cancel(1, &mut depot);
        assert_eq!(depot.items.get(&el::CU), Some(&2));
        // Printer Mk I cannot sinter aluminium; reserve energy is kept.
        line.orders.clear();
        depot.items.insert(el::AL, 9);
        line.order(recipe(fab::ALUMINIUM_SHELL), 1).unwrap();
        run(&mut line, 5, 1, &mut energy, &mut depot);
        assert_eq!(line.orders[0].state, State::NoStation);
        line.orders.clear();
        line.order(recipe(fab::COPPER_COIL), 1).unwrap();
        energy = ENERGY_RESERVE;
        run(&mut line, 5, 1, &mut energy, &mut depot);
        assert_eq!(line.orders[0].state, State::NoEnergy);
    }

    #[test]
    fn two_arms_work_side_by_side_and_orders_survive_a_save() {
        let mut depot = Depot::default();
        depot.items.extend([(el::CU, 20), (el::FE, 20), (el::S, 20)]);
        let (mut line, mut energy) = (Line::default(), 100.0);
        line.order(recipe(fab::COPPER_COIL), 2).unwrap();
        line.order(recipe(fab::SIMPLE_BATTERY), 2).unwrap();
        run(&mut line, 5, 2, &mut energy, &mut depot);
        assert!(line.orders.iter().all(|o| o.state == State::Running));
        let mut back: Line = ron::from_str(&ron::to_string(&line).unwrap()).unwrap();
        back.sanitize();
        run(&mut back, 40, 2, &mut energy, &mut depot);
        assert!(back.orders.is_empty());
        assert_eq!((depot.items[&fab::COPPER_COIL], depot.items[&fab::SIMPLE_BATTERY]), (4, 2));
    }

    #[test]
    fn dismantling_never_returns_more_than_any_recipe_spent() {
        let mut some = 0;
        for made in all_recipes() {
            let Some((units, parts)) = salvage(Stack { id: made.result, count: made.amount, wear: 0 }, 0.75) else { continue };
            some += 1;
            for (id, n) in parts {
                let used: u16 = made.ingredients.iter().filter(|i| i.exact == id).map(|i| i.count).sum();
                assert!(f64::from(n) <= 0.75 * f64::from(used) * f64::from(units) / f64::from(made.amount) + 1e-9, "{} gives {n}× {id}", made.result);
            }
        }
        assert!(some > 20, "{some}");
        let worn = |wear| salvage(Stack { id: 525, count: 1, wear }, 0.5).map_or(0, |(_, p)| p.iter().map(|x| x.1).sum::<u16>());
        assert!(worn(0) > worn(crate::tools::tool(525).unwrap().durability * 9 / 10));
        assert!(salvage(Stack { id: 1, count: 9, wear: 0 }, 0.75).is_none(), "stone is not scrap");
    }
}
