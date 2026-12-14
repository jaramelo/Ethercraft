//! Items lying in the world: thrown out when mining or dying, pulled in and
//! collected when the player comes close. Kept in memory only.
use crate::inventory::Inventory;
use glam::DVec3;

const MAX_DROPS: usize = 256;
const DESPAWN_S: f64 = 600.0;
const PICKUP_DELAY_S: f64 = 0.5;
const MAGNET_M: f64 = 2.4;
const COLLECT_M: f64 = 0.9;
const MAGNET_SPEED: f64 = 8.0;
/// Above this share of the weight limit common ground stops magnetizing:
/// soil and stone used to fill the whole pack and crowd out ore.
const GROUND_STOP_SHARE: f64 = 0.8;

/// Plain rock, soil or regolith (never ore), the blocks mining throws out
/// by the dozen.
fn common_ground(id: u16) -> bool {
    crate::crafting::is_terrain_block(id)
        && !crate::voxel::block::Voxel { id, orientation: 0, state_data: 0 }.is_ore()
}
/// A stack the player threw away is not pulled back for this long; walking
/// onto it still picks it up after `THROWN_PICKUP_S`.
pub const THROWN_IGNORE_S: f64 = 30.0;
const THROWN_PICKUP_S: f64 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemDrop {
    pub id: u16,
    pub count: u32,
    pub wear: u16,
    pub position: DVec3,
    pub velocity: DVec3,
    pub age: f64,
    pub settled: bool,
    /// Seconds left during which the magnet ignores a player-thrown stack.
    pub owner_drop: f64,
}

#[derive(Default)]
pub struct ItemDrops {
    pub items: Vec<ItemDrop>,
}

impl ItemDrops {
    pub fn spawn(&mut self, id: u16, count: u32, position: DVec3, velocity: DVec3) {
        self.spawn_worn(id, count, 0, position, velocity);
    }

    pub fn spawn_worn(&mut self, id: u16, count: u32, wear: u16, position: DVec3, velocity: DVec3) {
        if count == 0 {
            return;
        }
        if let Some(pile) = self.items.iter_mut().find(|d| {
            d.id == id && d.wear == wear && d.settled && d.position.distance(position) < 1.0
        }) {
            pile.count += count;
            return;
        }
        if self.items.len() >= MAX_DROPS {
            self.items.remove(0);
        }
        self.items.push(ItemDrop {
            id,
            count,
            wear,
            position,
            velocity,
            age: 0.0,
            settled: false,
            owner_drop: 0.0,
        });
    }

    /// A stack the player threw: never merged into a pile, and the magnet
    /// leaves it alone for `THROWN_IGNORE_S`.
    pub fn spawn_thrown(&mut self, id: u16, count: u32, wear: u16, position: DVec3, velocity: DVec3) {
        if count == 0 {
            return;
        }
        if self.items.len() >= MAX_DROPS {
            self.items.remove(0);
        }
        self.items.push(ItemDrop { id, count, wear, position, velocity, age: 0.0, settled: false, owner_drop: THROWN_IGNORE_S });
    }

    pub fn tick(
        &mut self,
        dt: f64,
        player: DVec3,
        gravity: f64,
        inventory: &mut Inventory,
        solid: impl Fn(DVec3) -> bool,
    ) {
        // Snapshot for the tick: the pack crossing the mark mid-tick only
        // stops the next tick's pulls, which is fine.
        let ground_stop = inventory.weight_kg() >= inventory.capacity_kg * GROUND_STOP_SHARE;
        for drop in &mut self.items {
            drop.age += dt;
            drop.owner_drop = (drop.owner_drop - dt).max(0.0);
            let distance = drop.position.distance(player);
            let thrown = drop.owner_drop > 0.0;
            // A thrown stack stays walk-on-able: the stop only affects the
            // automatic magnet.
            let ground_full = !thrown && ground_stop && drop.wear == 0 && common_ground(drop.id);
            let reach = if thrown {
                COLLECT_M
            } else if ground_full {
                0.0
            } else {
                MAGNET_M
            };
            let delay = if thrown { THROWN_PICKUP_S } else { PICKUP_DELAY_S };
            if drop.age > delay && distance < reach {
                if distance < COLLECT_M {
                    while drop.count > 0 && inventory.add_worn(drop.id, drop.wear) {
                        drop.count -= 1;
                    }
                    if drop.count > 0 {
                        // Backpack full: stay on the ground instead of orbiting.
                        continue;
                    }
                } else {
                    drop.settled = false;
                    drop.velocity = (player - drop.position).normalize_or_zero() * MAGNET_SPEED;
                    drop.position += drop.velocity * dt;
                    continue;
                }
            }
            if drop.settled {
                continue;
            }
            drop.velocity -= drop.position.normalize_or_zero() * gravity * dt;
            let next = drop.position + drop.velocity * dt;
            if solid(next) {
                drop.settled = true;
                drop.velocity = DVec3::ZERO;
            } else {
                drop.position = next;
            }
        }
        self.items.retain(|d| d.count > 0 && d.age < DESPAWN_S);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UP: DVec3 = DVec3::X;

    fn ground(p: DVec3) -> bool {
        p.x < 1000.0
    }

    #[test]
    fn drops_fall_rest_and_are_collected_nearby() {
        let mut drops = ItemDrops::default();
        let mut inventory = Inventory::default();
        let before = inventory
            .slots
            .iter()
            .map(|s| u32::from(s.count))
            .sum::<u32>();
        drops.spawn(1, 3, UP * 1003.0, DVec3::ZERO);
        for _ in 0..200 {
            drops.tick(0.02, UP * 2000.0, 9.8, &mut inventory, ground);
        }
        let rest = drops.items[0];
        assert!(rest.settled && rest.position.x >= 1000.0 && rest.position.x < 1001.0);
        for _ in 0..200 {
            drops.tick(0.02, rest.position + UP * 1.5, 9.8, &mut inventory, ground);
        }
        assert!(drops.items.is_empty());
        let after = inventory
            .slots
            .iter()
            .map(|s| u32::from(s.count))
            .sum::<u32>();
        assert_eq!(after, before + 3);
    }

    #[test]
    fn a_full_backpack_leaves_the_item_on_the_ground() {
        let mut drops = ItemDrops::default();
        let mut inventory = Inventory {
            capacity_kg: 0.0,
            ..Default::default()
        };
        drops.spawn(1, 1, UP * 1000.2, DVec3::ZERO);
        for _ in 0..60 {
            drops.tick(0.02, UP * 1000.3, 9.8, &mut inventory, ground);
        }
        assert_eq!(drops.items.len(), 1);
    }

    #[test]
    fn common_ground_stops_short_of_the_limit_but_ore_still_comes_in() {
        let mut drops = ItemDrops::default();
        let mut inventory = Inventory::default();
        inventory.capacity_kg = inventory.weight_kg() + 2.0; // past the 80% mark
        drops.spawn(1, 1, UP * 1000.2, DVec3::ZERO);
        drops.spawn(crate::voxel::block::COAL_ORE, 1, UP * 1000.2, DVec3::ZERO);
        for _ in 0..120 {
            drops.tick(0.02, UP * 1000.3, 9.8, &mut inventory, ground);
        }
        assert!(
            drops.items.iter().any(|d| d.id == 1),
            "common ground should wait on the ground near the limit"
        );
        assert!(
            !drops.items.iter().any(|d| d.id == crate::voxel::block::COAL_ORE),
            "ore must still be collected"
        );
    }

    #[test]
    fn nearby_settled_drops_merge_and_the_world_cap_holds() {
        let mut drops = ItemDrops::default();
        let mut inventory = Inventory::default();
        drops.spawn(1, 1, UP * 1000.001, DVec3::ZERO);
        drops.tick(0.02, UP * 2000.0, 9.8, &mut inventory, ground);
        drops.spawn(1, 2, UP * 1000.001, DVec3::ZERO);
        assert_eq!((drops.items.len(), drops.items[0].count), (1, 3));
        for i in 0..400 {
            drops.spawn(
                2,
                1,
                DVec3::new(1000.0, f64::from(i) * 3.0, 0.0),
                DVec3::ZERO,
            );
        }
        assert_eq!(drops.items.len(), MAX_DROPS);
    }
}
