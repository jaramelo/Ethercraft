//! What an agent can sense and do. The brain talks only to a `Body`, so the
//! same brain drives the astronaut (QA bot) today and NPC bodies later.
//! Every action goes through the game's own survival rules.
use crate::game::Game;
use crate::inventory::Inventory;
use crate::stations::Station;
use crate::voxel::{block::Voxel, interaction::Cell, streamer::ChunkStreamer};
use glam::DVec3;

/// Movement intent for one frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Drive {
    pub to: Option<DVec3>,
    pub look: Option<DVec3>,
    pub sprint: bool,
    pub jump: bool,
}

/// A harvestable plant the body can see.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub position: DVec3,
    pub yields: u16,
}

pub const REACH_M: f64 = 5.5;

pub trait Body {
    /// Eye position.
    fn eye(&self) -> DVec3;
    fn feet(&self) -> DVec3 {
        self.eye() - self.up() * crate::core::player::PLAYER_EYE_HEIGHT_M
    }
    fn up(&self) -> DVec3 {
        self.eye().normalize_or_zero()
    }
    fn inventory(&self) -> &Inventory;
    fn inventory_mut(&mut self) -> &mut Inventory;
    fn health(&self) -> f64;
    fn hunger(&self) -> f64;
    /// Worst uncovered suit hazard level (0 = fully protected).
    fn hazard_gap(&self) -> u8 {
        0
    }
    fn oxygen(&self) -> f64 {
        100.0
    }
    fn battery(&self) -> f64 {
        100.0
    }
    fn in_water(&self) -> bool;
    fn is_night(&self) -> bool;
    fn drive(&mut self, drive: Drive);
    /// Eats the selected stack.
    fn eat(&mut self) -> bool;
    /// Melee strike along the facing direction.
    fn strike(&mut self) -> bool;
    /// Fires the held ranged weapon along the facing direction.
    fn fire(&mut self, _chunks: &ChunkStreamer) -> bool {
        false
    }
    fn threats(&self) -> Vec<DVec3>;
    fn plants(&self) -> Vec<Sight>;
    /// Loose item drops on the ground: (item, position).
    fn loose_items(&self) -> Vec<(u16, DVec3)>;
    /// Harvests the nearest plant in reach (F).
    fn pick_plant(&mut self) -> bool;
    fn break_seconds(&self, block: u16) -> f64;
    /// Arm swing feedback while working a block.
    fn swing(&mut self, dt: f64);
    fn finish_break(&mut self, chunks: &mut ChunkStreamer, cell: Cell, block: Voxel) -> bool;
    /// Places `voxel` from the selected stack.
    fn place(&mut self, chunks: &mut ChunkStreamer, cell: Cell, voxel: Voxel) -> bool;
    /// Crafting tier while standing at `station` (None: backpack).
    fn station_tier(&mut self, chunks: &ChunkStreamer, station: Option<Cell>) -> u8;
    fn with_station(&mut self, chunks: &ChunkStreamer, cell: Cell, block: u16, work: &mut dyn FnMut(&mut Station, &mut Inventory));
    fn rest(&mut self, chunks: &ChunkStreamer, bed: Cell) -> bool;
    fn drop_slot(&mut self, slot: usize);
    /// No standing water over the column at `dir`.
    fn dry(&self, dir: DVec3) -> bool;
    /// Ground radius under `dir` (edits included where loaded).
    fn ground(&self, chunks: &ChunkStreamer, dir: DVec3) -> f64;
    /// Station codes available where the body stands (benches in the hull).
    fn station_tiers(&self) -> Vec<u8> {
        Vec::new()
    }
    /// Selects one of `station_tiers` as the active bench.
    fn select_station(&mut self, _tier: u8) {}
    /// Standing inside the mothership hull.
    fn is_aboard(&self) -> bool {
        false
    }
}

impl Body for Game {
    fn eye(&self) -> DVec3 {
        self.eye_position()
    }
    /// Soles: `astronaut` is the torso, one metre up.
    fn feet(&self) -> DVec3 {
        self.astronaut - self.astronaut.normalize_or_zero() * crate::core::player::PLAYER_TORSO_HEIGHT_M
    }
    fn inventory(&self) -> &Inventory {
        &self.inventory
    }
    fn inventory_mut(&mut self) -> &mut Inventory {
        &mut self.inventory
    }
    fn health(&self) -> f64 {
        self.health
    }
    fn hunger(&self) -> f64 {
        self.hunger
    }
    fn hazard_gap(&self) -> u8 {
        self.environment
            .hazard_gap()
            .into_iter()
            .max()
            .unwrap_or(0)
    }
    fn oxygen(&self) -> f64 {
        self.environment.oxygen
    }
    fn battery(&self) -> f64 {
        self.environment.battery
    }
    fn in_water(&self) -> bool {
        self.swimming || self.eye_liquid.is_some()
    }
    fn is_night(&self) -> bool {
        if crate::universe::twilight::locked(self.planet.seed) {
            return self.environment.resting_time(0.0);
        }
        self.environment.sun_elevation(self.astronaut.to_array()) < -0.08
    }

    fn drive(&mut self, drive: Drive) {
        self.input.forward = false;
        self.input.sprint = false;
        // Jumps fire on the press edge: release while latched so holding
        // "jump" keeps hopping.
        self.input.up = drive.jump && !self.jump_latched;
        self.input.mine = false;
        if let Some(to) = drive.to {
            let (_, bearing) = self.bearing_to(to);
            self.yaw -= bearing.clamp(-0.25, 0.25);
            self.input.forward = bearing.abs() < 1.1;
            self.input.sprint = drive.sprint && self.stamina > 35.0;
        }
        if let Some(at) = drive.look {
            if drive.to.is_none() {
                let (_, bearing) = self.bearing_to(at);
                self.yaw -= bearing.clamp(-0.35, 0.35);
            }
            let delta = at - self.eye_position();
            let up = self.astronaut.normalize_or_zero();
            let rise = delta.dot(up);
            let flat = (delta - up * rise).length();
            self.pitch = rise.atan2(flat).clamp(-1.5, 1.5);
        } else if drive.to.is_some() {
            self.pitch = -0.15;
        }
    }

    fn eat(&mut self) -> bool {
        self.try_eat()
    }
    fn strike(&mut self) -> bool {
        self.try_melee(6.0)
    }
    fn fire(&mut self, chunks: &ChunkStreamer) -> bool {
        let range = crate::tools::BLASTER_RANGE_M;
        let wall = crate::voxel::interaction::raycast(
            self.eye_position(),
            self.forward_direction(),
            chunks,
            range,
        )
        .map_or(f64::MAX, |hit| hit.cell.center(chunks.grid).distance(self.eye_position()));
        self.try_fire(wall)
    }
    fn threats(&self) -> Vec<DVec3> {
        self.enemies.items.iter().map(|e| e.position).collect()
    }
    fn plants(&self) -> Vec<Sight> {
        self.nearby_props
            .iter()
            .filter(|p| p.yields != 0 && !self.harvested.contains(&p.id))
            .map(|p| Sight { position: p.position, yields: p.yields })
            .collect()
    }
    fn pick_plant(&mut self) -> bool {
        self.interact()
    }
    fn loose_items(&self) -> Vec<(u16, DVec3)> {
        self.drops.items.iter().map(|d| (d.id, d.position)).collect()
    }
    fn break_seconds(&self, block: u16) -> f64 {
        Game::break_seconds(self, block)
    }
    fn swing(&mut self, dt: f64) {
        self.arm_phase = (self.arm_phase + dt * 2.5).fract();
        self.arm_active = 1.0;
    }
    fn finish_break(&mut self, chunks: &mut ChunkStreamer, cell: Cell, block: Voxel) -> bool {
        Game::finish_break(self, chunks, cell, block)
    }
    fn place(&mut self, chunks: &mut ChunkStreamer, cell: Cell, voxel: Voxel) -> bool {
        // Never build into the body (eyes or feet).
        for p in [self.astronaut, self.astronaut - self.astronaut.normalize_or_zero() * 0.9, self.eye_position()] {
            if Cell::at(chunks.grid, p) == cell {
                return false;
            }
        }
        self.commit_place(chunks, cell, voxel)
    }
    fn station_tier(&mut self, chunks: &ChunkStreamer, station: Option<Cell>) -> u8 {
        self.open_station = station
            .filter(|c| c.center(chunks.grid).distance(self.astronaut) < 6.0)
            .map(|c| self.station_key(c))
            .filter(|key| self.stations.map.contains_key(key));
        self.crafting_tier()
    }
    fn station_tiers(&self) -> Vec<u8> {
        if self.mode == crate::game::Mode::Mothership {
            self.aboard_stations()
        } else {
            Vec::new()
        }
    }
    fn select_station(&mut self, tier: u8) {
        if self.aboard_stations().contains(&tier) {
            self.aboard_station = Some(tier);
        }
    }
    fn is_aboard(&self) -> bool {
        self.mode == crate::game::Mode::Mothership
    }
    fn with_station(&mut self, chunks: &ChunkStreamer, cell: Cell, block: u16, work: &mut dyn FnMut(&mut Station, &mut Inventory)) {
        if cell.center(chunks.grid).distance(self.astronaut) > 6.0 {
            return;
        }
        let key = self.station_key(cell);
        let station = self.stations.open(key, block);
        work(station, &mut self.inventory);
    }
    fn rest(&mut self, chunks: &ChunkStreamer, bed: Cell) -> bool {
        self.rest_in_bed(bed, chunks)
    }
    fn drop_slot(&mut self, slot: usize) {
        let keep = self.inventory.selected;
        self.inventory.selected = slot;
        self.drop_selected(true);
        self.inventory.selected = keep;
    }
    fn dry(&self, dir: DVec3) -> bool {
        let d = dir.normalize();
        let column = self.generator.column(crate::core::math::Vec3d::new(d.x, d.y, d.z), self.planet.radius_m);
        !column.water_level().is_some_and(|level| level > column.ground() - 0.5)
    }
    fn ground(&self, chunks: &ChunkStreamer, dir: DVec3) -> f64 {
        chunks.ground_radius(dir, &self.generator, self.planet.radius_m, 40.0)
    }
}
