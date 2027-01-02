//! Mothership life support: the zero-point core that powers fabrication
//! aboard, its coolant water and the alignment that decays with use.

/// Saved with the mothership. Defaults keep old saves flying.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ShipSystems {
    /// Stored energy, 0..=100 %.
    pub energy: f64,
    /// Coolant water, 0..=100 %.
    pub water: f64,
    /// Core alignment, 0..=1. Output falls with it.
    pub alignment: f64,
    /// Hydroponic greenhouse module installed: grows rations.
    pub greenhouse: bool,
    /// Infirmary module installed: heals while aboard.
    pub infirmary: bool,
    /// The biosphere of collected life.
    pub dome: crate::vivarium::Dome,
    /// Plants of many worlds, each under its plate.
    pub garden: crate::memorial::Garden,
    /// Modules of both ships, one bit each (see `ship_modules`).
    pub refit: u32,
    /// Orders worked while the astronaut is anywhere.
    pub line: crate::production::Line,
    /// Propellant, hull and engines of the SSTO.
    pub craft: crate::craft::Craft,
    /// Seconds towards the next ration (runtime only).
    #[serde(skip)]
    pub grow_s: f64,
}

impl Default for ShipSystems {
    fn default() -> Self {
        Self {
            energy: 100.0,
            water: 100.0,
            alignment: 1.0,
            greenhouse: false,
            infirmary: false,
            dome: Default::default(),
            garden: Default::default(),
            refit: 0,
            line: Default::default(),
            craft: Default::default(),
            grow_s: 0.0,
        }
    }
}

impl ShipSystems {
    /// Coolant burnt per second while the core runs (before recycling).
    pub const WATER_PER_S: f64 = 0.02;
    /// Share of the coolant recovered by the closed loop.
    pub const RECYCLED: f64 = 0.6;
    /// Alignment lost per second of extraction.
    pub const ALIGN_PER_S: f64 = 0.0004;
    /// Seconds per ration in the hydroponic greenhouse.
    pub const GROW_S: f64 = 150.0;
    /// Extra coolant the greenhouse drinks per second.
    pub const GREENHOUSE_WATER_PER_S: f64 = 0.03;
    pub const GREENHOUSE_COST: [(u16, u16); 3] = [
        (crate::fabrication::FILAMENT, 4),
        (crate::fabrication::COPPER_COIL, 2),
        (crate::fabrication::SIMPLE_BATTERY, 2),
    ];
    pub const INFIRMARY_COST: [(u16, u16); 3] = [
        (crate::fabrication::CIRCUIT_BOARD, 2),
        (crate::fabrication::LITHIUM_BATTERY, 1),
        (crate::fabrication::SEALED_VALVES, 2),
    ];

    /// The core can power the printer and the hull benches.
    pub fn powered(&self) -> bool {
        self.energy > 0.5 && self.alignment > 0.02 && self.water > 0.0
    }

    /// Advances the core and the greenhouse; returns rations grown.
    pub fn tick(&mut self, dt: f64) -> u32 {
        if !dt.is_finite() || dt <= 0.0 {
            return 0;
        }
        if self.water > 0.0 && self.alignment > 0.02 {
            self.energy = (self.energy + 1.4 * self.alignment * dt).min(100.0);
            let spent = 1.0 - Self::RECYCLED - self.dome.recycling() - self.garden.recycling();
            self.water = (self.water - Self::WATER_PER_S * spent * dt).max(0.0);
            self.alignment = (self.alignment - Self::ALIGN_PER_S * dt).max(0.0);
        } else {
            // No coolant or a dead core: the ship slowly loses power.
            self.energy = (self.energy - 0.8 * dt).max(0.0);
        }
        // The greenhouse runs off the same core and coolant.
        let mut grown = 0;
        if self.greenhouse && self.powered() && self.water > 5.0 {
            self.water = (self.water - Self::GREENHOUSE_WATER_PER_S * dt).max(0.0);
            self.grow_s += dt;
            while self.grow_s >= Self::GROW_S {
                self.grow_s -= Self::GROW_S;
                grown += 1;
            }
        } else {
            self.grow_s = 0.0;
        }
        grown
    }

    /// One line for the fabrication panel.
    pub fn label(&self) -> String {
        format!(
            "ZPE {:.0}% · água {:.0}% · alinhamento {:.0}%",
            self.energy,
            self.water,
            self.alignment * 100.0
        )
    }
}

fn count_of(inventory: &crate::inventory::Inventory, id: u16) -> u32 {
    inventory
        .slots
        .iter()
        .filter(|s| s.id == id)
        .map(|s| u32::from(s.count))
        .sum()
}

/// Does the backpack hold everything in `cost`?
pub fn has_materials(inventory: &crate::inventory::Inventory, cost: &[(u16, u16)]) -> bool {
    cost.iter()
        .all(|(id, n)| count_of(inventory, *id) >= u32::from(*n))
}

/// Consumes `cost` from the backpack if it holds everything.
pub fn take_materials(inventory: &mut crate::inventory::Inventory, cost: &[(u16, u16)]) -> bool {
    if !has_materials(inventory, cost) {
        return false;
    }
    for (id, n) in cost {
        let mut left = *n;
        for slot in inventory.slots.iter_mut().filter(|s| s.id == *id && s.count > 0) {
            let take = slot.count.min(left);
            slot.count -= take;
            left -= take;
            if slot.count == 0 {
                *slot = Default::default();
            }
            if left == 0 {
                break;
            }
        }
    }
    true
}

impl super::Game {
    /// Worlds already explored, one globe each in the ship's corridor.
    pub fn explored_worlds(&self) -> Vec<u64> {
        let mut worlds = self.progress.surveyed_planets.clone();
        for seed in &self.progress.ruin_planets {
            if !worlds.contains(seed) {
                worlds.push(*seed);
            }
        }
        worlds
    }

    /// Back aboard: points at what the expedition added to the ship.
    pub(crate) fn show_new_globes(&mut self) {
        let worlds = self.explored_worlds().len();
        if worlds > self.progress.globes_seen {
            self.progress.globes_seen = worlds;
            self.vesper.announce(
                "globe",
                crate::vesper::Mood::Info,
                format!("Pendurei um globo do mundo novo no corredor. Já são {worlds}. Isto aqui está virando casa."),
            );
        }
    }

    /// Energy spent by one fabrication batch aboard; free on the surface.
    pub fn spend_craft_energy(&mut self, made: u16) {
        if self.mode == super::Mode::Mothership {
            self.ship_systems.energy =
                (self.ship_systems.energy - f64::from(made) * 0.8).max(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_recycles_coolant_and_dies_without_water() {
        let mut s = ShipSystems::default();
        let before = s.water;
        s.tick(100.0);
        let spent = before - s.water;
        let expected = 100.0 * ShipSystems::WATER_PER_S * (1.0 - ShipSystems::RECYCLED);
        assert!((spent - expected).abs() < 1e-6, "{spent} vs {expected}");
        assert!(s.energy <= 100.0 + 1e-9);
        // No coolant: the core coasts down and stops powering anything.
        s.water = 0.0;
        let energy = s.energy;
        s.tick(1.0);
        assert!(s.energy < energy);
        assert!(!s.powered());
    }

    #[test]
    fn alignment_decays_only_while_the_core_runs() {
        let mut s = ShipSystems::default();
        s.tick(10.0);
        let decayed = s.alignment;
        assert!(decayed < 1.0);
        s.water = 0.0;
        let held = s.alignment;
        s.tick(10.0);
        assert!((s.alignment - held).abs() < 1e-12, "no extraction, no wear");
    }

    #[test]
    fn greenhouse_grows_only_while_powered() {
        let mut s = ShipSystems::default();
        let mut grown = 0;
        for _ in 0..200 {
            grown += s.tick(1.0);
        }
        assert_eq!(grown, 0, "no greenhouse installed");
        s.greenhouse = true;
        for _ in 0..200 {
            grown += s.tick(1.0);
        }
        assert!(grown >= 1, "{grown} rations");
        s.water = 0.0;
        let before = grown;
        for _ in 0..200 {
            grown += s.tick(1.0);
        }
        assert_eq!(grown, before, "no coolant, no harvest");
    }
}
