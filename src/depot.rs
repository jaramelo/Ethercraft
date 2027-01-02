//! The mothership depot: a large store aboard the Lázaro-09. Aboard, items
//! move in and out freely; from a planet the suit can beam cargo up to it at
//! a battery cost proportional to the mass sent.
use crate::inventory::{block_weight, Inventory, Stack};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Units the depot holds in total.
pub const CAPACITY: u32 = 50_000;
/// Suit battery (percentage points) spent per kilogram beamed from a planet.
pub const BATTERY_PER_KG: f64 = 0.6;
/// A transfer never drains the suit below this battery level.
pub const BATTERY_RESERVE: f64 = 15.0;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Depot {
    /// Item id → units stored. Worn tools are not accepted (they keep their
    /// wear only as a stack in a slot).
    pub items: BTreeMap<u16, u32>,
    /// Room added by the ship parts fitted now.
    #[serde(skip)]
    pub extra: u32,
}

impl Depot {
    pub fn total(&self) -> u32 {
        self.items.values().sum()
    }

    pub fn capacity(&self) -> u32 {
        CAPACITY + self.extra
    }

    pub fn free(&self) -> u32 {
        self.capacity().saturating_sub(self.total())
    }

    /// Can this stack be stored? Empty slots and worn tools cannot.
    pub fn accepts(stack: Stack) -> bool {
        stack.count > 0 && stack.wear == 0 && crate::items::definition(stack.id).is_some()
    }

    /// Mass (kg) of the storable stacks among `slots`.
    pub fn mass_of(inventory: &Inventory, slots: impl Iterator<Item = usize>) -> f64 {
        slots
            .map(|i| inventory.slots[i])
            .filter(|s| Self::accepts(*s))
            .map(|s| f64::from(s.count) * block_weight(s.id))
            .sum()
    }

    /// Moves every storable stack in `slots` into the depot, as far as it
    /// fits. Returns the units stored.
    pub fn store(&mut self, inventory: &mut Inventory, slots: impl Iterator<Item = usize>) -> u32 {
        let mut stored = 0;
        for i in slots {
            let stack = inventory.slots[i];
            if !Self::accepts(stack) {
                continue;
            }
            let n = u32::from(stack.count).min(self.free());
            if n == 0 {
                break;
            }
            *self.items.entry(stack.id).or_insert(0) += n;
            stored += n;
            let left = stack.count - n as u16;
            inventory.slots[i] = if left == 0 {
                Stack::default()
            } else {
                Stack { count: left, ..stack }
            };
        }
        stored
    }

    /// Takes up to `amount` units of `id` into the inventory (stops when the
    /// backpack is full or too heavy). Returns the units taken.
    pub fn withdraw(&mut self, inventory: &mut Inventory, id: u16, amount: u32) -> u32 {
        // Creative `add_block` stores nothing, so taking would destroy the item.
        if inventory.creative {
            return 0;
        }
        let have = self.items.get(&id).copied().unwrap_or(0);
        let mut taken = 0;
        while taken < amount.min(have) && inventory.add_block(id) {
            taken += 1;
        }
        if have - taken == 0 {
            self.items.remove(&id);
        } else {
            self.items.insert(id, have - taken);
        }
        taken
    }
}

/// Battery (percentage points) needed to beam `kg` up from a planet.
pub fn send_cost(kg: f64) -> f64 {
    if kg <= 0.0 {
        0.0
    } else {
        (kg * BATTERY_PER_KG).max(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depot_conserves_items_and_respects_capacity_and_wear() {
        let mut inv = Inventory::default();
        let mut depot = Depot::default();
        let before: u32 = inv.slots.iter().map(|s| u32::from(s.count)).sum();
        inv.slots[20] = Stack { id: 505, count: 1, wear: 7 }; // worn tool
        let stored = depot.store(&mut inv, 0..crate::inventory::SLOT_COUNT);
        assert_eq!(stored, before, "everything unworn is stored");
        assert_eq!(inv.slots[20].count, 1, "worn tools stay in the backpack");
        let id = *depot.items.keys().next().unwrap();
        let have = depot.items[&id];
        assert_eq!(depot.withdraw(&mut inv, id, 3), 3.min(have));
        assert_eq!(depot.total() + 3.min(have), before);
        inv.set_creative(true);
        let kept = depot.total();
        assert_eq!(depot.withdraw(&mut inv, id, 1), 0, "creative destroys nothing");
        assert_eq!(depot.total(), kept);
        inv.set_creative(false);
        depot.items.insert(1, CAPACITY);
        inv.slots[30] = Stack { id: 2, count: 5, wear: 0 };
        assert_eq!(depot.store(&mut inv, 30..31), 0, "a full depot refuses");
        assert_eq!(inv.slots[30].count, 5);
        assert!(send_cost(0.0) == 0.0 && send_cost(0.1) == 1.0 && send_cost(10.0) == 6.0);
    }
}
