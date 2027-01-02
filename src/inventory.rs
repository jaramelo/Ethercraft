//! Nine-slot construction hotbar. Mining only yields blocks that fit in it;
//! weight influences movement. Equipment durability is a separate concern.
use crate::voxel::block::Voxel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Stack {
    pub id: u16,
    pub count: u16,
    /// Uses spent by a tool; always 0 for everything else.
    #[serde(default)]
    pub wear: u16,
}

/// Hotbar (0..9) plus backpack (9..36).
pub const PACK_SLOTS: usize = 36;
/// Sample case: elements, printed components and complex materials only.
pub const SAMPLE_SLOTS: usize = 81;
pub const SLOT_COUNT: usize = PACK_SLOTS + SAMPLE_SLOTS;
/// Slot indices of the sample case.
pub const SAMPLES: std::ops::Range<usize> = PACK_SLOTS..SLOT_COUNT;

/// Does this item belong in the sample case (and stack to 256)?
pub const fn is_sample(id: u16) -> bool {
    use crate::fabrication::{COMPONENT_FIRST, COMPONENT_LAST, ELEMENT_BASE, ELEMENT_LAST};
    matches!(id, ELEMENT_BASE..=ELEMENT_LAST | COMPONENT_FIRST..=COMPONENT_LAST)
        || matches!(id, crate::fabrication::AL_MG_ALLOY..=crate::fabrication::EXOTIC_COMPOSITE)
}

/// May item `id` sit in slot `index`? The sample case takes samples only.
pub const fn fits(index: usize, id: u16) -> bool {
    index < PACK_SLOTS || id == 0 || is_sample(id)
}

/// Slots a new item of `id` is placed in, in order of preference.
fn landing(id: u16) -> impl Iterator<Item = usize> + Clone {
    let samples = if is_sample(id) { SAMPLES } else { 0..0 };
    samples.chain(0..PACK_SLOTS)
}

/// The region (hotbar+backpack, or sample case) that holds `index`.
fn region_of(index: usize) -> std::ops::Range<usize> {
    if index >= PACK_SLOTS {
        SAMPLES
    } else {
        0..PACK_SLOTS
    }
}
#[derive(Clone)]
pub struct Inventory {
    pub slots: [Stack; SLOT_COUNT],
    pub selected: usize,
    pub capacity_kg: f64,
    pub creative: bool,
    pub survival_slots: Option<Vec<Stack>>,
    /// Worn item id per suit slot; 0 is empty. Worn pieces weigh nothing.
    pub suit: [u16; crate::equipment::SUIT_SLOTS],
}

impl Default for Inventory {
    fn default() -> Self {
        let mut slots = [Stack::default(); SLOT_COUNT];
        // A light kit: the starting backpack must leave room for the first
        // objective (collect rock). 12 + 12 of these filled it to ~48 kg.
        slots[0] = Stack {
            id: Voxel::TITANIUM_PLATE.id,
            count: 4,
            wear: 0,
        };
        slots[1] = Stack {
            id: Voxel::STEEL.id,
            count: 4,
            wear: 0,
        };
        slots[2] = Stack {
            id: crate::tools::FRUIT,
            count: 5,
            wear: 0,
        };
        Self {
            slots,
            selected: 0,
            capacity_kg: 48.0,
            creative: false,
            survival_slots: None,
            suit: [0; crate::equipment::SUIT_SLOTS],
        }
    }
}

impl Inventory {
    /// Novo astronauta: capacete e traje vestidos, removíveis no inventário.
    pub fn with_starting_suit() -> Self {
        let mut inventory = Self::default();
        inventory.slots[3] = Stack {
            id: crate::tools::RATION,
            count: 3,
            wear: 0,
        };
        inventory.slots[4] = Stack {
            id: crate::universe::food_plants::SEED_FIRST,
            count: 2,
            wear: 0,
        };
        // The first stone pickaxe comes in the kit: the first minutes go to
        // mining and building, not to finding three loose stones.
        inventory.slots[5] = Stack {
            id: 500,
            count: 1,
            wear: 0,
        };
        debug_assert!(inventory.weight_kg() < inventory.capacity_kg * 0.5, "starting kit leaves room to collect");
        inventory.suit[0] = crate::equipment::SUIT_BASE;
        inventory.suit[1] = crate::equipment::SUIT_BASE + 1;
        inventory
    }

    pub fn weight_kg(&self) -> f64 {
        if self.creative {
            return 0.0;
        }
        self.slots
            .iter()
            .map(|stack| stack.count as f64 * block_weight(stack.id))
            .sum()
    }

    /// Item mais pesado, somando o mesmo id espalhado em vários slots:
    /// `(id, quantidade, kg)`. No criativo devolve `None`.
    pub fn heaviest(&self) -> Option<(u16, u32, f64)> {
        if self.creative {
            return None;
        }
        let mut por_id: std::collections::HashMap<u16, (u32, f64)> = std::collections::HashMap::new();
        for stack in self.slots.iter().filter(|s| s.count > 0) {
            let entry = por_id.entry(stack.id).or_insert((0, 0.0));
            entry.0 += u32::from(stack.count);
            entry.1 += f64::from(stack.count) * block_weight(stack.id);
        }
        por_id
            .into_iter()
            .filter(|(_, (_, kg))| *kg > 0.0)
            .max_by(|a, b| a.1 .1.total_cmp(&b.1 .1))
            .map(|(id, (count, kg))| (id, count, kg))
    }

    /// Remove a pilha de terreno comum mais pesada e devolve o que saiu.
    /// O chamador decide onde ela vai parar (nada some sem destino).
    pub fn take_heaviest_terrain(&mut self) -> Option<Stack> {
        let (i, _) = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, s)| s.count > 0 && crate::crafting::is_terrain_block(s.id))
            .max_by(|a, b| {
                let wa = f64::from(a.1.count) * block_weight(a.1.id);
                let wb = f64::from(b.1.count) * block_weight(b.1.id);
                wa.total_cmp(&wb)
            })?;
        Some(std::mem::take(&mut self.slots[i]))
    }

    pub fn add_block(&mut self, id: u16) -> bool {
        if self.creative {
            return true;
        }
        if crate::items::definition(id).is_none()
            || self.weight_kg() + block_weight(id) > self.capacity_kg
        {
            return false;
        }
        let max = crate::items::max_stack(id);
        if let Some(i) = landing(id).find(|&i| self.slots[i].id == id && self.slots[i].count > 0 && self.slots[i].count < max) {
            self.slots[i].count += 1;
            return true;
        }
        if let Some(i) = landing(id).find(|&i| self.slots[i].count == 0) {
            self.slots[i] = Stack {
                id,
                count: 1,
                wear: 0,
            };
            return true;
        }
        false
    }

    /// `/give`: in creative, pickups are discarded, so the item takes the first
    /// free slot (or the selected one) and its count never runs out.
    pub fn give(&mut self, id: u16) -> bool {
        if !self.creative {
            return self.add_block(id);
        }
        if !self.slots.iter().any(|s| s.id == id && s.count > 0) {
            let i = landing(id).find(|&i| self.slots[i].count == 0).unwrap_or(self.selected);
            self.slots[i] = Stack { id, count: 1, wear: 0 };
        }
        true
    }

    /// Like `add_block`, but a worn tool keeps its wear.
    pub fn add_worn(&mut self, id: u16, wear: u16) -> bool {
        if wear == 0 || self.creative {
            return self.add_block(id);
        }
        if self.weight_kg() + block_weight(id) > self.capacity_kg {
            return false;
        }
        match self.slots[..PACK_SLOTS].iter_mut().find(|slot| slot.count == 0) {
            Some(slot) => {
                *slot = Stack { id, count: 1, wear };
                true
            }
            None => false,
        }
    }

    /// Middle click in survival: brings a block you own to the hand.
    pub fn pick_block(&mut self, id: u16) -> bool {
        let Some(found) = self.slots.iter().position(|s| s.id == id && s.count > 0) else {
            return false;
        };
        if found < 9 {
            self.selected = found;
        } else {
            self.slots.swap(found, self.selected);
        }
        true
    }

    pub fn selected_tool(&self) -> Option<crate::tools::Tool> {
        let stack = self.slots[self.selected];
        crate::tools::tool(stack.id).filter(|_| stack.count > 0)
    }

    /// One use of the held tool; returns true when it just broke.
    pub fn wear_selected(&mut self) -> bool {
        if self.creative {
            return false;
        }
        let Some(tool) = self.selected_tool() else {
            return false;
        };
        let stack = &mut self.slots[self.selected];
        stack.wear += 1;
        if stack.wear >= tool.durability {
            *stack = Stack::default();
            return true;
        }
        false
    }

    pub fn selected_block(&self) -> Option<Voxel> {
        let stack = self.slots[self.selected];
        let seed = crate::universe::food_plants::seed_slot(stack.id);
        let sapling = crate::orchard::sapling_slot(stack.id);
        (stack.count > 0 && crate::items::is_placeable(stack.id)).then_some(Voxel {
            id: if seed.is_some() || sapling.is_some() {
                crate::voxel::block::CROP
            } else {
                stack.id
            },
            orientation: if sapling.is_some() {
                crate::voxel::block::SAPLING_ORIENTATION
            } else {
                seed.map_or(0, |s| s + 1)
            },
            state_data: sapling.unwrap_or(0),
        })
    }

    pub fn consume_selected(&mut self) -> bool {
        if self.creative {
            return self.selected_block().is_some();
        }
        let stack = &mut self.slots[self.selected];
        if stack.count == 0 {
            return false;
        }
        stack.count -= 1;
        if stack.count == 0 {
            stack.id = 0;
            stack.wear = 0;
        }
        true
    }

    pub fn suit_stats(&self) -> crate::equipment::SuitStats {
        let mut stats = crate::equipment::calculate(&self.suit);
        crate::biomatter::filter(&mut stats.protection, |id| self.carries(id));
        stats
    }

    pub fn carries(&self, id: u16) -> bool {
        self.slots.iter().any(|s| s.id == id && s.count > 0)
    }

    /// Wear the piece in a backpack slot, swapping with whatever was worn.
    pub fn equip_from(&mut self, from: usize) -> bool {
        let Some(&stack) = self.slots.get(from) else {
            return false;
        };
        let Some(slot) = crate::equipment::slot_of(stack.id).filter(|_| stack.count > 0) else {
            return false;
        };
        let worn = self.suit[slot];
        if stack.count > 1 && worn != 0 && !self.slots[..PACK_SLOTS].iter().any(|s| s.count == 0) {
            return false;
        }
        self.slots[from].count -= 1;
        if self.slots[from].count == 0 {
            self.slots[from].id = 0;
        }
        self.suit[slot] = stack.id;
        if worn != 0 {
            let empty = self.slots[..PACK_SLOTS]
                .iter()
                .position(|s| s.count == 0)
                .expect("freed or checked");
            self.slots[empty] = Stack {
                id: worn,
                count: 1,
                wear: 0,
            };
        } else if slot == 2 {
            self.capacity_kg += crate::equipment::LEGS_CAPACITY_KG;
        }
        true
    }

    /// Back to the backpack; refused when it would not fit afterwards.
    pub fn unequip(&mut self, slot: usize) -> bool {
        // Creative `add_block` stores nothing: the piece would be destroyed.
        if self.creative {
            return false;
        }
        let Some(&id) = self.suit.get(slot).filter(|id| **id != 0) else {
            return false;
        };
        let lost = if slot == 2 {
            crate::equipment::LEGS_CAPACITY_KG
        } else {
            0.0
        };
        if self.weight_kg() + block_weight(id) > self.capacity_kg - lost {
            return false;
        }
        self.capacity_kg -= lost;
        if !self.add_block(id) {
            self.capacity_kg += lost;
            return false;
        }
        self.suit[slot] = 0;
        true
    }

    pub fn set_creative(&mut self, enabled: bool) {
        if enabled == self.creative {
            return;
        }
        if enabled {
            self.survival_slots = Some(self.slots.to_vec());
        } else if let Some(slots) = self.survival_slots.take() {
            self.slots.fill(Stack::default());
            for (to, from) in self.slots.iter_mut().zip(slots) {
                *to = from;
            }
        }
        self.creative = enabled;
    }
    pub fn equip_creative(&mut self, id: u16) -> bool {
        if !self.creative || crate::items::definition(id).is_none() {
            return false;
        }
        self.slots[self.selected] = Stack {
            id,
            count: crate::items::max_stack(id),
            wear: 0,
        };
        true
    }
    /// Click one slot then another: merge equal stacks or swap different ones.
    pub fn move_stack(&mut self, from: usize, to: usize) {
        if from >= SLOT_COUNT || to >= SLOT_COUNT || from == to {
            return;
        }
        let (a, b) = (self.slots[from], self.slots[to]);
        if !fits(to, a.id) || !fits(from, b.id) {
            return;
        }
        if a.id == b.id && a.wear == b.wear && a.count > 0 {
            let n = a
                .count
                .min(crate::items::max_stack(a.id).saturating_sub(b.count));
            self.slots[from].count -= n;
            self.slots[to].count += n;
            if self.slots[from].count == 0 {
                self.slots[from] = Stack::default();
            }
        } else {
            self.slots.swap(from, to);
        }
    }

    /// Move a bounded quantity without swapping unrelated items or tool wear.
    pub fn move_amount(&mut self, from: usize, to: usize, amount: u16) -> u16 {
        if from >= SLOT_COUNT || to >= SLOT_COUNT || from == to {
            return 0;
        }
        let (a, b) = (self.slots[from], self.slots[to]);
        if a.count == 0 || !fits(to, a.id) || (b.count > 0 && (a.id != b.id || a.wear != b.wear)) {
            return 0;
        }
        let room = crate::items::max_stack(a.id).saturating_sub(b.count);
        let count = amount.min(a.count).min(room);
        if count == 0 {
            return 0;
        }
        self.slots[to] = Stack {
            count: b.count + count,
            ..a
        };
        self.slots[from].count -= count;
        if self.slots[from].count == 0 {
            self.slots[from] = Stack::default();
        }
        count
    }

    pub fn split_stack(&mut self, from: usize) -> Option<usize> {
        let stack = *self.slots.get(from)?;
        if stack.count < 2 {
            return None;
        }
        let to = region_of(from).find(|&i| self.slots[i].count == 0)?;
        (self.move_amount(from, to, stack.count.div_ceil(2)) > 0).then_some(to)
    }

    /// Shift-click moves between hotbar and backpack, merging before filling.
    pub fn quick_move(&mut self, from: usize) {
        if from >= SLOT_COUNT {
            return;
        }
        let sample = is_sample(self.slots[from].id);
        // Hotbar → case/backpack; backpack → case (samples) or hotbar;
        // case → backpack, then hotbar.
        let range: Vec<usize> = if from < 9 {
            if sample { SAMPLES.chain(9..PACK_SLOTS).collect() } else { (9..PACK_SLOTS).collect() }
        } else if from < PACK_SLOTS {
            if sample { SAMPLES.collect() } else { (0..9).collect() }
        } else {
            (9..PACK_SLOTS).chain(0..9).collect()
        };
        for empty in [false, true] {
            for to in range.iter().copied() {
                if (self.slots[to].count == 0) == empty {
                    self.move_amount(from, to, u16::MAX);
                }
            }
        }
    }

    /// Keep the player's hotbar intact. Consolidate compatible backpack stacks
    /// first, then deterministically order them by category/name/wear.
    pub fn organize_backpack(&mut self) {
        self.organize(9..PACK_SLOTS);
    }

    /// Merges and sorts the sample case by item id (element order).
    pub fn organize_samples(&mut self) {
        self.organize(SAMPLES);
    }

    /// Moves every sample from hotbar and backpack into the case. Returns
    /// how many units moved.
    pub fn stow_samples(&mut self) -> u32 {
        let mut moved = 0;
        for from in 0..PACK_SLOTS {
            if !is_sample(self.slots[from].id) || self.slots[from].count == 0 {
                continue;
            }
            for empty in [false, true] {
                for to in SAMPLES {
                    if (self.slots[to].count == 0) == empty {
                        moved += u32::from(self.move_amount(from, to, u16::MAX));
                    }
                }
            }
        }
        moved
    }

    fn organize(&mut self, range: std::ops::Range<usize>) {
        for to in range.clone() {
            if self.slots[to].count == 0 {
                continue;
            }
            for from in to + 1..range.end {
                self.move_amount(from, to, u16::MAX);
            }
        }
        self.slots[range].sort_by_cached_key(|s| {
            let item = crate::items::definition(s.id);
            (
                s.count == 0,
                item.as_ref().map_or("", |d| d.category),
                item.map_or(String::new(), |d| d.name),
                s.id,
                s.wear,
            )
        });
    }
}

pub fn block_weight(id: u16) -> f64 {
    use crate::fabrication::{COMPONENT_FIRST, COMPONENT_LAST, ELEMENT_BASE, ELEMENT_LAST};
    match id {
        _ if crate::compendium::in_range(id) => crate::compendium::weight(id),
        _ if crate::arsenal::in_range(id) => 1.0,
        // Samples are small: an element vial, a printed part, an alloy bar.
        // Element vials live in their own case, limited by count (256 per
        // stack), so they do not fill the backpack's weight budget.
        ELEMENT_BASE..=ELEMENT_LAST => 0.0,
        COMPONENT_FIRST..=COMPONENT_LAST => 0.25,
        crate::fabrication::AL_MG_ALLOY..=crate::fabrication::EXOTIC_COMPOSITE => 0.1,
        2 | 3 | crate::voxel::block::SACRED_BRONZE => 1.2,
        900..=919 => 0.3,
        920..=929 => 0.6,
        18 => 1.4,
        // Ore keeps its weight; common stone, soil and regolith are light
        // enough to carry a building's worth.
        ore if crate::voxel::block::Voxel { id: ore, orientation: 0, state_data: 0 }.is_ore() => 1.8,
        10 => 0.5,
        // Terreno comum é leve de propósito: o bolso padrão leva ~137 blocos
        // em vez de 80, para minerar e construir sem encher a mochila de terra.
        ground if crate::crafting::is_terrain_block(ground) => 0.35,
        _ => 0.8,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn give_in_creative_puts_the_item_in_a_free_slot_once() {
        let mut inv = super::Inventory::default();
        inv.set_creative(true);
        let before = inv.slots.iter().filter(|s| s.count > 0).count();
        assert!(inv.give(crate::comfort::SLEEPING_BAG) && inv.give(crate::comfort::SLEEPING_BAG));
        assert_eq!(inv.slots.iter().filter(|s| s.count > 0).count(), before + 1);
        assert!(inv.slots.iter().any(|s| s.id == crate::comfort::SLEEPING_BAG));
    }

    #[test]
    fn samples_go_to_their_case_stack_to_256_and_other_items_stay_out() {
        use super::*;
        let iron = crate::fabrication::ELEMENT_BASE;
        let mut inv = Inventory::default();
        inv.capacity_kg = 1000.0;
        for _ in 0..300 {
            assert!(inv.add_block(iron));
        }
        assert_eq!(inv.slots[PACK_SLOTS].id, iron);
        assert_eq!(inv.slots[PACK_SLOTS].count, 256);
        assert_eq!(inv.slots[PACK_SLOTS + 1].count, 44);
        assert!(inv.slots[..PACK_SLOTS].iter().all(|s| s.id != iron));
        // A rock never enters the case, by move or by swap.
        inv.slots[10] = Stack { id: 1, count: 5, wear: 0 };
        inv.move_stack(10, PACK_SLOTS + 5);
        assert_eq!(inv.slots[10].count, 5);
        inv.move_stack(PACK_SLOTS, 10);
        assert_eq!(inv.slots[10].id, 1, "a swap would put the rock in the case");
        assert_eq!(inv.move_amount(10, PACK_SLOTS + 5, 3), 0);
        // Samples picked up earlier in the backpack can be stowed.
        inv.slots[12] = Stack { id: iron + 1, count: 9, wear: 0 };
        assert_eq!(inv.stow_samples(), 9);
        assert_eq!(inv.slots[12].count, 0);
        // Old 36-slot saves still describe the first region exactly.
        assert_eq!(SLOT_COUNT, PACK_SLOTS + SAMPLE_SLOTS);
    }

    #[test]
    fn food_seeds_keep_their_lineage_when_planted() {
        let mut inventory = super::Inventory::default();
        for slot in 0..crate::universe::food_plants::COUNT {
            inventory.slots[inventory.selected] = super::Stack {
                id: crate::universe::food_plants::seed_id(slot),
                count: 1,
                wear: 0,
            };
            let block = inventory.selected_block().unwrap();
            assert_eq!(block.id, crate::voxel::block::CROP);
            assert_eq!(block.orientation, slot + 1);
            assert_eq!(block.state_data, 0);
            let mut chunk = crate::voxel::chunk::ChunkData::empty();
            chunk.set(1, 2, 3, block);
            let loaded = crate::voxel::chunk::ChunkData::decode_rle(&chunk.encode_rle()).unwrap();
            assert_eq!(loaded.get(1, 2, 3), block);
        }
    }
    use super::*;

    #[test]
    fn splitting_and_single_moves_conserve_items_and_wear() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        inv.slots[0] = Stack {
            id: 1,
            count: 9,
            wear: 0,
        };
        let split = inv.split_stack(0).unwrap();
        assert_eq!((inv.slots[0].count, inv.slots[split].count), (4, 5));
        assert_eq!(inv.move_amount(split, 0, 1), 1);
        assert_eq!((inv.slots[0].count, inv.slots[split].count), (5, 4));
        inv.slots[2] = Stack {
            id: 500,
            count: 1,
            wear: 42,
        };
        inv.quick_move(2);
        assert_eq!(
            inv.slots[9],
            Stack {
                id: 500,
                count: 1,
                wear: 42
            }
        );
        assert_eq!(inv.slots[2], Stack::default());
        assert_eq!(inv.move_amount(9, 0, 1), 0);
        assert_eq!(inv.move_amount(100, 0, 1), 0);
    }

    #[test]
    fn organizing_preserves_hotbar_totals_and_tool_durability() {
        let mut inv = Inventory::default();
        let hotbar: Vec<_> = inv.slots[..9].to_vec();
        inv.slots[9] = Stack {
            id: 1,
            count: 40,
            wear: 0,
        };
        inv.slots[15] = Stack {
            id: 1,
            count: 40,
            wear: 0,
        };
        inv.slots[20] = Stack {
            id: 500,
            count: 1,
            wear: 42,
        };
        inv.slots[21] = Stack {
            id: 500,
            count: 1,
            wear: 13,
        };
        let weight = inv.weight_kg();
        inv.organize_backpack();
        assert_eq!(&inv.slots[..9], hotbar.as_slice());
        assert_eq!(
            inv.slots
                .iter()
                .filter(|s| s.id == 1)
                .map(|s| u32::from(s.count))
                .sum::<u32>(),
            80
        );
        assert!(inv
            .slots
            .iter()
            .all(|s| s.count <= crate::items::max_stack(s.id)));
        assert!(inv.slots.contains(&Stack {
            id: 500,
            count: 1,
            wear: 42
        }));
        assert!(inv.slots.contains(&Stack {
            id: 500,
            count: 1,
            wear: 13
        }));
        assert!((inv.weight_kg() - weight).abs() < 1e-9);
        let once = inv.slots;
        inv.organize_backpack();
        assert_eq!(inv.slots, once);
    }

    #[test]
    fn quick_transfer_merges_before_using_empty_slots_and_handles_full_bag() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack {
            id: 2,
            count: 64,
            wear: 0,
        });
        inv.slots[0] = Stack {
            id: 1,
            count: 10,
            wear: 0,
        };
        inv.slots[12] = Stack {
            id: 1,
            count: 60,
            wear: 0,
        };
        inv.slots[9] = Stack::default();
        inv.quick_move(0);
        assert_eq!(inv.slots[12].count, 64);
        assert_eq!(inv.slots[9].count, 6);
        assert_eq!(inv.slots[0], Stack::default());
        let before = inv.slots;
        inv.quick_move(1);
        assert_eq!(inv.slots, before);
    }

    #[test]
    fn tools_do_not_stack_wear_out_and_break() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        assert!(inv.add_block(500) && inv.add_block(500));
        assert_eq!((inv.slots[0].count, inv.slots[1].count), (1, 1));
        inv.slots[0].wear = 129;
        assert!(inv.wear_selected());
        assert_eq!(inv.slots[0], Stack::default());
    }
    #[test]
    fn stack_limit_and_backpack_are_used_without_losing_blocks() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        inv.capacity_kg = 10_000.0;
        for _ in 0..65 {
            assert!(inv.add_block(1));
        }
        assert_eq!(
            inv.slots[0],
            Stack {
                id: 1,
                count: 64,
                wear: 0
            }
        );
        assert_eq!(
            inv.slots[1],
            Stack {
                id: 1,
                count: 1,
                wear: 0
            }
        );
        inv.move_stack(1, 12);
        assert_eq!(inv.slots[12].count, 1);
        assert_eq!(
            inv.slots.iter().map(|s| u32::from(s.count)).sum::<u32>(),
            65
        );
    }
    #[test]
    fn creative_is_infinite_and_does_not_inject_items_into_survival() {
        let mut inv = Inventory::default();
        let before = inv.slots;
        inv.set_creative(true);
        assert!(inv.equip_creative(159));
        for _ in 0..100 {
            assert!(inv.consume_selected());
        }
        assert_eq!(inv.slots[0].count, 64);
        assert_eq!(inv.weight_kg(), 0.0);
        inv.set_creative(false);
        assert_eq!(inv.slots, before);
        assert!(!inv.equip_creative(159));
    }
    #[test]
    fn collected_blocks_fill_slots_and_are_consumed() {
        let mut inventory = Inventory::default();
        assert!(inventory.add_block(Voxel::REGOLITH.id));
        inventory.selected = 3;
        assert_eq!(inventory.selected_block().unwrap().id, Voxel::REGOLITH.id);
        assert!(inventory.consume_selected());
        assert!(inventory.selected_block().is_none());
    }

    #[test]
    fn suit_pieces_equip_swap_and_only_legs_change_capacity() {
        let mut inv = Inventory::default();
        inv.slots[5] = Stack {
            id: 302,
            count: 1,
            wear: 0,
        };
        let weight = inv.weight_kg();
        assert!(inv.equip_from(5));
        assert_eq!(inv.suit[2], 302);
        assert_eq!(inv.capacity_kg, 72.0);
        assert!(inv.weight_kg() < weight, "worn pieces weigh nothing");
        inv.slots[6] = Stack {
            id: 2,
            count: 5,
            wear: 0,
        };
        assert!(!inv.equip_from(6), "a block is not armor");
        inv.set_creative(true);
        assert!(!inv.unequip(2) && inv.suit[2] == 302);
        inv.set_creative(false);
        assert!(inv.unequip(2));
        assert_eq!(inv.capacity_kg, 48.0);
        inv.selected = inv.slots.iter().position(|s| s.id == 302).unwrap();
        assert!(
            inv.selected_block().is_none(),
            "suit parts cannot be placed"
        );
    }

    #[test]
    fn maximum_weight_is_enforced() {
        let mut inventory = Inventory::default();
        inventory.capacity_kg = inventory.weight_kg();
        assert!(!inventory.add_block(Voxel::BASALT.id));
    }

    #[test]
    fn heaviest_terrain_comes_out_first_and_is_returned() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        inv.slots[2] = Stack { id: Voxel::REGOLITH.id, count: 10, wear: 0 };
        inv.slots[4] = Stack { id: Voxel::BASALT.id, count: 20, wear: 0 };
        inv.slots[5] = Stack { id: 500, count: 1, wear: 0 };
        let out = inv.take_heaviest_terrain().unwrap();
        assert_eq!(out.count, 20);
        assert_eq!(inv.slots[4], Stack::default());
        // Ferramenta não é terreno: sem terreno, não sai nada.
        inv.slots.fill(Stack::default());
        inv.slots[0] = Stack { id: 500, count: 1, wear: 0 };
        assert!(inv.take_heaviest_terrain().is_none());
    }

    #[test]
    fn heaviest_merges_the_same_item_across_slots() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        inv.slots[0] = Stack { id: 1, count: 3, wear: 0 };
        inv.slots[5] = Stack { id: 1, count: 4, wear: 0 };
        inv.slots[6] = Stack { id: 2, count: 1, wear: 0 };
        let (id, count, kg) = inv.heaviest().unwrap();
        assert_eq!(id, 1);
        assert_eq!(count, 7);
        assert!(kg > 0.0);
        inv.set_creative(true);
        assert!(inv.heaviest().is_none());
    }

    #[test]
    fn default_backpack_carries_a_building_worth_of_terrain() {
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        let mut n = 0;
        while inv.add_block(Voxel::REGOLITH.id) {
            n += 1;
        }
        assert!(n >= 120, "só couberam {n} blocos de terreno");
    }
}
