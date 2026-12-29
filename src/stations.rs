//! Blocks with contents: chests and furnaces, stored per planet and cell.
use crate::{
    crafting::{family_of, Family},
    inventory::{Inventory, Stack},
    tools,
    voxel::{block::FURNACE, chunk::ChunkPos, cubesphere::Grid},
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const CHEST_SLOTS: usize = 27;
pub const INPUT: usize = 0;
pub const FUEL: usize = 1;
pub const OUTPUT: usize = 2;
pub const COOK_SECONDS: f64 = 6.0;
pub const FUNNEL_SECONDS: f64 = 0.5;

pub type StationKey = (u64, ChunkPos, [u8; 3]);

pub fn smelt(id: u16) -> Option<u16> {
    let id = crate::cuisine::base_produce(id);
    Some(match id {
        tools::IRON_LUMP | 404 => tools::IRON_INGOT,
        tools::COPPER_LUMP => tools::COPPER_INGOT,
        tools::TIN_LUMP => tools::TIN_INGOT,
        tools::GOLD_LUMP => tools::GOLD_INGOT,
        tools::FRUIT => tools::ROAST,
        _ if crate::orchard::fruit_of(id).is_some() => tools::ROAST,
        tools::EGG => tools::COOKED_EGG,
        tools::MEAT => tools::COOKED_MEAT,
        crate::comfort::FISH => crate::comfort::GRILLED_FISH,
        // Harvested grain bakes into bread; berries and fruit roast.
        590 | 591 => crate::cuisine::BREAD,
        592..=595 => tools::ROAST,
        // Ice of any kind melts and is boiled off: distilled water.
        _ if family_of(id) == Some(Family::Ice) => tools::WATER,
        _ => return None,
    })
}

pub fn burn_seconds(id: u16) -> f64 {
    match id {
        tools::RTG_CELL => 120.0,
        tools::COAL_LUMP => 60.0,
        crate::comfort::FLASK_METHANE => 90.0,
        130 | crate::voxel::block::PLANKS => 15.0,
        _ if crate::orchard::heartwood(id).is_some() => crate::orchard::heartwood(id).map_or(0.0, |w| w.burn_s),
        _ if family_of(id) == Some(Family::Carbon) => 20.0,
        _ => 0.0,
    }
}

/// Simplified process temperatures, not melting points: iron is reduced as a
/// solid bloom; tin/copper/gold are heated for reduction and casting.
pub fn process_temperature(id: u16) -> f64 {
    let id = crate::cuisine::base_produce(id);
    match id {
        tools::IRON_LUMP | 404 => 1500.0,
        tools::COPPER_LUMP => 1400.0,
        tools::TIN_LUMP => 800.0,
        tools::GOLD_LUMP => 1350.0,
        tools::FRUIT | tools::MEAT | crate::comfort::FISH | tools::EGG | 590..=595 => 450.0,
        _ if crate::orchard::fruit_of(id).is_some() => 450.0,
        // Boiling point at one atmosphere: the steam is condensed clean.
        _ if family_of(id) == Some(Family::Ice) => 373.0,
        _ => f64::INFINITY,
    }
}

fn room_temperature() -> f64 {
    293.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Station {
    #[serde(default)]
    pub crafting: u8,
    pub furnace: bool,
    #[serde(default)]
    pub funnel: bool,
    pub slots: Vec<Stack>,
    pub burn_left: f64,
    pub burn_total: f64,
    pub progress: f64,
    #[serde(default = "room_temperature")]
    pub temperature_k: f64,
    #[serde(default = "room_temperature")]
    pub fire_temperature_k: f64,
    #[serde(default)]
    processing_id: u16,
}

impl Station {
    /// Fit to be stored: it came from another machine.
    pub fn valid(&self) -> bool {
        let slots = match (self.crafting > 0, self.furnace, self.funnel) {
            (true, ..) => 0,
            (_, true, _) => 3,
            (_, _, true) => 1,
            _ => CHEST_SLOTS,
        };
        self.slots.len() == slots
            && self.slots.iter().all(|s| s.count == 0 || crate::items::definition(s.id).is_some())
            && [self.burn_left, self.burn_total, self.progress, self.temperature_k, self.fire_temperature_k].iter().all(|v| v.is_finite())
    }

    pub fn new(block: u16) -> Self {
        // Station code (fabrication::station): assembler, alloy forge, or one
        // of the specialised P3 benches.
        let crafting = crate::fabrication::station_code(block);
        let furnace = block == FURNACE;
        let funnel = block == crate::voxel::block::FUNNEL;
        let slots = if crafting > 0 {
            0
        } else {
            match (furnace, funnel) {
                (true, _) => 3,
                (_, true) => 1,
                _ => CHEST_SLOTS,
            }
        };
        Self {
            crafting,
            furnace,
            funnel,
            slots: vec![Stack::default(); slots],
            burn_left: 0.0,
            burn_total: 0.0,
            progress: 0.0,
            temperature_k: room_temperature(),
            fire_temperature_k: room_temperature(),
            processing_id: 0,
        }
    }

    fn accepts(&self, index: usize, id: u16) -> bool {
        if index >= self.slots.len() {
            return false;
        }
        if !self.furnace {
            return index < CHEST_SLOTS;
        }
        match index {
            INPUT => smelt(id).is_some(),
            FUEL => burn_seconds(id) > 0.0,
            _ => false,
        }
    }

    /// Moves a backpack stack into a slot, merging or swapping with it.
    pub fn put(&mut self, index: usize, stack: &mut Stack) -> bool {
        if stack.count == 0 || !self.accepts(index, stack.id) {
            return false;
        }
        let slot = &mut self.slots[index];
        if slot.id == stack.id && slot.wear == stack.wear && slot.count > 0 {
            let room = crate::items::max_stack(slot.id).saturating_sub(slot.count);
            let n = stack.count.min(room);
            if n == 0 {
                return false;
            }
            slot.count += n;
            stack.count -= n;
            if stack.count == 0 {
                *stack = Stack::default();
            }
        } else {
            std::mem::swap(slot, stack);
        }
        true
    }

    /// Moves as much of a slot as fits back into the backpack.
    pub fn take(&mut self, index: usize, inventory: &mut Inventory) {
        // Creative `add_worn` stores nothing, so taking would destroy the item.
        if inventory.creative {
            return;
        }
        let Some(slot) = self.slots.get_mut(index) else {
            return;
        };
        while slot.count > 0 && inventory.add_worn(slot.id, slot.wear) {
            slot.count -= 1;
        }
        if slot.count == 0 {
            *slot = Stack::default();
        }
    }

    /// Shift insertion never swaps unrelated items. Route furnace material
    /// and fuel automatically, retaining any remainder in the backpack.
    pub fn quick_insert(&mut self, stack: &mut Stack) -> u16 {
        if stack.count == 0 {
            return 0;
        }
        if !self.furnace && !self.funnel {
            return self.deposit(stack);
        }
        let index = if self.furnace {
            if smelt(stack.id).is_some() {
                INPUT
            } else if burn_seconds(stack.id) > 0.0 {
                FUEL
            } else {
                return 0;
            }
        } else {
            0
        };
        let Some(slot) = self.slots.get_mut(index) else {
            return 0;
        };
        if slot.count > 0 && (slot.id != stack.id || slot.wear != stack.wear) {
            return 0;
        }
        let count = stack
            .count
            .min(crate::items::max_stack(stack.id).saturating_sub(slot.count));
        if count == 0 {
            return 0;
        }
        *slot = Stack {
            count: slot.count + count,
            ..*stack
        };
        stack.count -= count;
        if stack.count == 0 {
            *stack = Stack::default();
        }
        count
    }

    pub fn status(&self) -> &'static str {
        let input = self.slots.get(INPUT).copied().unwrap_or_default();
        let output = self.slots.get(OUTPUT).copied().unwrap_or_default();
        if input.count == 0 {
            return "Sem material";
        }
        let Some(result) = smelt(input.id) else {
            return "Material incompatível";
        };
        if output.count > 0
            && (output.id != result || output.count >= crate::items::max_stack(result))
        {
            return "Saída bloqueada — recolha o resultado";
        }
        if self.burn_left <= 0.0 {
            return "Sem combustível aceso";
        }
        let required = process_temperature(input.id);
        if self.fire_temperature_k < required {
            return "Combustível frio demais — use carvão";
        }
        if self.temperature_k < required {
            "Aquecendo"
        } else {
            "Processando"
        }
    }

    /// Chest only: merge a whole stack into matching slots, then empty ones.
    /// Returns how many items moved; leftovers stay in `stack`.
    pub fn deposit(&mut self, stack: &mut Stack) -> u16 {
        if self.furnace || self.funnel || stack.count == 0 {
            return 0;
        }
        let before = stack.count;
        for empty in [false, true] {
            for slot in self.slots.iter_mut() {
                if stack.count == 0 {
                    break;
                }
                let fits = if empty {
                    slot.count == 0
                } else {
                    slot.count > 0 && slot.id == stack.id && slot.wear == stack.wear
                };
                if !fits {
                    continue;
                }
                let room = crate::items::max_stack(stack.id).saturating_sub(slot.count);
                let n = stack.count.min(room);
                if n == 0 {
                    continue;
                }
                *slot = Stack {
                    count: slot.count + n,
                    ..*stack
                };
                stack.count -= n;
            }
        }
        if stack.count == 0 {
            *stack = Stack::default();
        }
        before - stack.count
    }

    /// Store backpack stacks (never the hotbar). With `matching`, only items
    /// the chest already holds — the "guardar iguais" sort-into-chest move.
    pub fn deposit_backpack(&mut self, inventory: &mut Inventory, matching: bool) -> u32 {
        let held: Vec<u16> = self
            .slots
            .iter()
            .filter(|s| s.count > 0)
            .map(|s| s.id)
            .collect();
        let mut moved = 0;
        for index in 9..inventory.slots.len() {
            let mut stack = inventory.slots[index];
            if stack.count == 0 || (matching && !held.contains(&stack.id)) {
                continue;
            }
            moved += u32::from(self.deposit(&mut stack));
            inventory.slots[index] = stack;
        }
        moved
    }

    pub fn take_all(&mut self, inventory: &mut Inventory) {
        for index in 0..self.slots.len() {
            self.take(index, inventory);
        }
    }

    /// Chest only: merge partial stacks and order by category/name.
    pub fn organize(&mut self) {
        if self.furnace || self.funnel {
            return;
        }
        let mut items: Vec<Stack> = self.slots.iter().copied().filter(|s| s.count > 0).collect();
        self.slots.fill(Stack::default());
        items.sort_by_cached_key(|s| {
            let d = crate::items::definition(s.id);
            (
                d.as_ref().map_or("", |d| d.category),
                d.map_or(String::new(), |d| d.name),
                s.id,
                s.wear,
            )
        });
        for mut item in items {
            self.deposit(&mut item);
        }
    }

    /// Index of the next item a funnel can pull out.
    fn extractable(&self) -> Option<usize> {
        if self.furnace {
            return (self.slots[OUTPUT].count > 0).then_some(OUTPUT);
        }
        self.slots.iter().position(|s| s.count > 0)
    }

    /// Accepts one item from a funnel, in whichever slot it belongs.
    fn receive(&mut self, item: Stack) -> bool {
        let fits = |s: &Stack| s.id == item.id && s.count < crate::items::max_stack(s.id);
        let target = if self.furnace {
            if smelt(item.id).is_some() {
                Some(INPUT)
            } else if burn_seconds(item.id) > 0.0 {
                Some(FUEL)
            } else {
                None
            }
            .filter(|i| self.slots[*i].count == 0 || fits(&self.slots[*i]))
        } else {
            self.slots
                .iter()
                .position(|s| s.count > 0 && fits(s))
                .or_else(|| self.slots.iter().position(|s| s.count == 0))
        };
        let Some(index) = target else {
            return false;
        };
        let slot = &mut self.slots[index];
        if slot.count == 0 {
            *slot = Stack { count: 1, ..item };
        } else {
            slot.count += 1;
        }
        true
    }

    /// `air` scales how long a fire burns (see `game::planet_rules`).
    fn tick(&mut self, dt: f64, air: f64) {
        if self.funnel {
            self.progress += dt;
        }
        if !self.furnace {
            return;
        }
        let input = self.slots[INPUT];
        if input.id != self.processing_id {
            self.progress = 0.0;
            self.processing_id = input.id;
        }
        let output = self.slots[OUTPUT];
        let result = smelt(input.id).filter(|out| {
            input.count > 0
                && (output.count == 0
                    || (output.id == *out && output.count < crate::items::max_stack(*out)))
        });
        if self.burn_left <= 0.0 && result.is_some() {
            let fuel = &mut self.slots[FUEL];
            // The RTG cell is no fire: air does not matter to it.
            let air = if fuel.id == tools::RTG_CELL { 1.0 } else { air };
            let seconds = burn_seconds(fuel.id) * air;
            if fuel.count > 0 && seconds > 0.0 {
                self.fire_temperature_k = if matches!(fuel.id, 130 | crate::voxel::block::PLANKS) {
                    1150.0
                } else if fuel.id == tools::RTG_CELL {
                    1950.0
                } else {
                    1750.0
                };
                self.burn_left = seconds;
                self.burn_total = seconds;
                fuel.count -= 1;
                if fuel.count == 0 {
                    *fuel = Stack::default();
                }
            }
        }
        let burning = self.burn_left > 0.0;
        self.burn_left = (self.burn_left - dt).max(0.0);
        let target = if burning {
            self.fire_temperature_k
        } else {
            room_temperature()
        };
        let rate = if burning { 1.5 } else { 0.08 };
        self.temperature_k += (target - self.temperature_k) * (1.0 - (-rate * dt).exp());
        match result.filter(|_| burning && self.temperature_k >= process_temperature(input.id)) {
            Some(out) => {
                self.progress += dt;
                if self.progress >= COOK_SECONDS {
                    self.progress = 0.0;
                    self.slots[INPUT].count -= 1;
                    if self.slots[INPUT].count == 0 {
                        self.slots[INPUT] = Stack::default();
                    }
                    let slot = &mut self.slots[OUTPUT];
                    slot.id = out;
                    slot.count += 1;
                }
            }
            None => self.progress = 0.0,
        }
    }
}

#[derive(Clone, Default)]
pub struct Stations {
    pub map: HashMap<StationKey, Station>,
}

impl Stations {
    pub fn open(&mut self, key: StationKey, block: u16) -> &mut Station {
        self.map.entry(key).or_insert_with(|| Station::new(block))
    }

    #[cfg(test)]
    pub fn tick(&mut self, dt: f64, planet: u64, grid: Grid) {
        self.tick_with_lock(dt, planet, 1.0, grid, |_| true, |_| false);
    }

    pub fn tick_with_lock(
        &mut self,
        dt: f64,
        planet: u64,
        air: f64,
        grid: Grid,
        mine: impl Fn(&StationKey) -> bool,
        locked: impl Fn(StationKey) -> bool,
    ) {
        for (key, station) in self.map.iter_mut().filter(|(key, _)| mine(key)) {
            station.tick(dt, if key.0 == planet { air } else { 1.0 });
        }
        let due: Vec<StationKey> = self
            .map
            .iter()
            .filter(|(key, s)| {
                key.0 == planet && s.funnel && s.progress >= FUNNEL_SECONDS && mine(key) && !locked(**key)
            })
            .map(|(key, _)| *key)
            .collect();
        for key in due {
            self.map.get_mut(&key).expect("listed above").progress = 0.0;
            self.run_funnel(key, grid);
        }
    }

    /// An hour of unattended work, for bases left behind for years.
    pub fn run_alone(&mut self, planet: u64, air: f64) {
        for (_, station) in self.map.iter_mut().filter(|(k, _)| k.0 == planet) {
            for _ in 0..3600 {
                station.tick(1.0, air);
            }
        }
    }

    /// One step: hand the buffered item down, then pull another from above.
    fn run_funnel(&mut self, key: StationKey, grid: Grid) {
        let (planet, pos, xyz) = key;
        let neighbor = |dz: i32| {
            let (p, c) = grid.offset(pos, xyz, [0, 0, dz]);
            (planet, p, c)
        };
        let held = self.map[&key].slots[0];
        if held.count > 0
            && self
                .map
                .get_mut(&neighbor(-1))
                .is_some_and(|below| below.receive(held))
        {
            let slot = &mut self.map.get_mut(&key).expect("funnel").slots[0];
            slot.count -= 1;
            if slot.count == 0 {
                *slot = Stack::default();
            }
        }
        let held = self.map[&key].slots[0];
        let Some(above) = self.map.get_mut(&neighbor(1)) else {
            return;
        };
        let Some(index) = above.extractable() else {
            return;
        };
        let source = above.slots[index];
        if held.count > 0
            && (held.id != source.id || held.count >= crate::items::max_stack(held.id))
        {
            return;
        }
        let slot = &mut above.slots[index];
        slot.count -= 1;
        if slot.count == 0 {
            *slot = Stack::default();
        }
        self.map.get_mut(&key).expect("funnel").slots[0] = Stack {
            count: held.count + 1,
            ..source
        };
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SavedStation {
    pub planet: u64,
    pub pos: [i64; 3],
    pub xyz: [u8; 3],
    pub station: Station,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::block::CHEST;

    #[test]
    fn workstations_persist_their_tier_and_do_not_act_as_chests() {
        for (id, tier) in [
            (crate::voxel::block::WORKBENCH, 2),
            (crate::voxel::block::FORGE, 3),
        ] {
            let mut station = Station::new(id);
            assert_eq!(station.crafting, tier);
            assert!(station.slots.is_empty());
            let mut rock = stack(1, 4);
            assert_eq!(station.quick_insert(&mut rock), 0);
            assert!(!station.put(0, &mut rock));
            assert_eq!(rock.count, 4);
            let text = ron::to_string(&station).unwrap();
            let restored: Station = ron::from_str(&text).unwrap();
            assert_eq!(restored, station);
        }
    }

    fn stack(id: u16, count: u16) -> Stack {
        Stack { id, count, wear: 0 }
    }

    fn furnace(input: Stack, fuel: Stack) -> Station {
        let mut s = Station::new(FURNACE);
        s.slots[INPUT] = input;
        s.slots[FUEL] = fuel;
        s
    }

    fn run(s: &mut Station, seconds: f64) {
        for _ in 0..(seconds * 10.0) as usize {
            s.tick(0.1, 1.0);
        }
    }

    #[test]
    fn shift_routes_fuel_and_material_without_swapping() {
        let mut s = Station::new(FURNACE);
        let mut ore = stack(tools::IRON_LUMP, 10);
        let mut coal = stack(tools::COAL_LUMP, 5);
        assert_eq!(s.quick_insert(&mut ore), 10);
        assert_eq!(s.quick_insert(&mut coal), 5);
        assert_eq!(s.slots[INPUT], stack(tools::IRON_LUMP, 10));
        assert_eq!(s.slots[FUEL], stack(tools::COAL_LUMP, 5));
        let mut copper = stack(tools::COPPER_LUMP, 3);
        assert_eq!(s.quick_insert(&mut copper), 0);
        assert_eq!(copper.count, 3);
        assert!(!s.put(999, &mut copper));
        assert!(!Station::new(crate::voxel::block::FUNNEL).put(2, &mut copper));
    }

    #[test]
    fn furnace_status_explains_blockage_and_input_switch_resets_progress() {
        let mut s = furnace(stack(tools::TIN_LUMP, 3), stack(130, 1));
        run(&mut s, 3.0);
        assert!(s.progress > 0.0);
        s.slots[INPUT] = stack(tools::IRON_LUMP, 1);
        s.tick(0.01, 1.0);
        assert_eq!(s.progress, 0.0);
        assert_eq!(s.status(), "Combustível frio demais — use carvão");
        s.slots[OUTPUT] = stack(tools::TIN_INGOT, 1);
        assert_eq!(s.status(), "Saída bloqueada — recolha o resultado");
        s.slots[INPUT] = Stack::default();
        assert_eq!(s.status(), "Sem material");
        assert_eq!(burn_seconds(crate::voxel::block::PLANKS), 15.0);
    }

    #[test]
    fn furnace_turns_lumps_into_ingots_and_spends_fuel() {
        let mut s = furnace(stack(tools::IRON_LUMP, 2), stack(tools::COAL_LUMP, 1));
        run(&mut s, 16.0);
        assert_eq!(s.slots[OUTPUT], stack(tools::IRON_INGOT, 2));
        assert_eq!(s.slots[INPUT].count, 0);
        assert_eq!(s.slots[FUEL].count, 0);
    }

    #[test]
    fn furnace_never_burns_fuel_without_work_and_stops_without_fuel() {
        let mut idle = furnace(Stack::default(), stack(tools::COAL_LUMP, 1));
        run(&mut idle, 10.0);
        assert_eq!(idle.slots[FUEL].count, 1);
        let mut cold = furnace(stack(tools::IRON_LUMP, 1), Stack::default());
        run(&mut cold, 20.0);
        assert_eq!(cold.slots[OUTPUT].count, 0);
        assert_eq!(cold.slots[INPUT].count, 1);
    }

    #[test]
    fn a_funnel_moves_output_from_a_furnace_above_into_a_chest_below() {
        let grid = Grid::new(1000.0);
        let (pos, _) = grid.cell(glam::DVec3::X * 1000.5);
        let key = |z: u8| (9_u64, pos, [5, 5, z]);
        let mut stations = Stations::default();
        stations.open(key(10), FURNACE).slots[OUTPUT] = stack(tools::IRON_INGOT, 2);
        stations.open(key(9), crate::voxel::block::FUNNEL);
        stations.open(key(8), CHEST);
        for _ in 0..40 {
            stations.tick(0.1, 9, grid);
        }
        assert_eq!(stations.map[&key(10)].slots[OUTPUT].count, 0);
        assert_eq!(stations.map[&key(8)].slots[0], stack(tools::IRON_INGOT, 2));
        assert_eq!(stations.map[&key(9)].slots[0].count, 0);
    }

    #[test]
    fn furnace_slots_reject_the_wrong_items() {
        let mut s = Station::new(FURNACE);
        let mut rock = stack(1, 5);
        assert!(!s.put(INPUT, &mut rock));
        assert!(!s.put(FUEL, &mut rock));
        assert!(!s.put(OUTPUT, &mut stack(tools::IRON_LUMP, 1)));
        assert_eq!(rock.count, 5);
    }

    #[test]
    fn wood_can_reduce_tin_but_not_iron_and_furnaces_cool() {
        let mut iron = furnace(stack(tools::IRON_LUMP, 1), stack(130, 1));
        let mut tin = furnace(stack(tools::TIN_LUMP, 1), stack(130, 1));
        run(&mut iron, 14.0);
        run(&mut tin, 14.0);
        assert_eq!(iron.slots[OUTPUT].count, 0);
        assert_eq!(iron.slots[INPUT].count, 1);
        assert_eq!(tin.slots[OUTPUT], stack(tools::TIN_INGOT, 1));
        let hot = iron.temperature_k;
        run(&mut iron, 30.0);
        assert!(iron.temperature_k < hot);
        let saved = ron::to_string(&iron).unwrap();
        let restored: Station = ron::from_str(&saved).unwrap();
        assert_eq!(restored, iron);
    }

    #[test]
    fn chest_bulk_moves_conserve_items_and_spare_the_hotbar() {
        let mut chest = Station::new(CHEST);
        chest.slots[5] = stack(1, 10);
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        inv.capacity_kg = 10_000.0;
        inv.slots[0] = stack(1, 30); // hotbar: never auto-stored
        inv.slots[9] = stack(1, 60);
        inv.slots[10] = stack(2, 20);
        inv.slots[11] = Stack {
            id: 510,
            count: 1,
            wear: 9,
        };
        let total = |c: &Station, i: &Inventory| -> u32 {
            c.slots
                .iter()
                .chain(i.slots.iter())
                .map(|s| u32::from(s.count))
                .sum()
        };
        let before = total(&chest, &inv);
        assert_eq!(chest.deposit_backpack(&mut inv, true), 60);
        assert_eq!(inv.slots[10], stack(2, 20));
        assert_eq!(inv.slots[0], stack(1, 30));
        chest.deposit_backpack(&mut inv, false);
        assert!(inv.slots[9..].iter().all(|s| s.count == 0));
        assert!(chest.slots.contains(&Stack {
            id: 510,
            count: 1,
            wear: 9
        }));
        chest.organize();
        assert_eq!(total(&chest, &inv), before);
        // 70 basalt consolidate into one full stack plus a remainder.
        assert!(chest.slots.contains(&stack(1, 64)) && chest.slots.contains(&stack(1, 6)));
        let used = chest.slots.iter().filter(|s| s.count > 0).count();
        assert_eq!(used, 4);
        assert!(chest.slots[used..].iter().all(|s| s.count == 0));
        chest.take_all(&mut inv);
        assert_eq!(total(&chest, &inv), before);
        assert!(inv.slots.contains(&Stack {
            id: 510,
            count: 1,
            wear: 9
        }));
        let mut ore = stack(tools::IRON_LUMP, 3);
        assert_eq!(Station::new(FURNACE).deposit(&mut ore), 0);
    }

    #[test]
    fn chest_stores_merges_and_returns_tools_with_their_wear() {
        let mut chest = Station::new(CHEST);
        let mut inv = Inventory::default();
        inv.slots.fill(Stack::default());
        let mut rock = stack(1, 10);
        assert!(chest.put(3, &mut rock));
        let mut more = stack(1, 60);
        assert!(chest.put(3, &mut more));
        assert_eq!((chest.slots[3].count, more.count), (64, 6));
        let mut pick = Stack {
            id: 510,
            count: 1,
            wear: 77,
        };
        chest.put(4, &mut pick);
        chest.take(4, &mut inv);
        assert_eq!(inv.slots[0].wear, 77);
        assert_eq!(chest.slots[4].count, 0);
    }
}
