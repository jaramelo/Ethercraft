//! World edit rules shared by the player's viewport and by agents (bot,
//! NPCs): finishing a block break (loot, wear, elements, stations, crops)
//! and placing the held block. No rendering here.
use super::Game;
use crate::voxel::{block::Voxel, interaction::{Cell, Hit}, streamer::ChunkStreamer};

impl Game {
    /// Seconds to break `block_id` with the held tool under survival rules.
    pub fn break_seconds(&self, block_id: u16) -> f64 {
        if self.inventory.creative {
            0.2
        } else {
            crate::tools::mining_seconds(block_id, self.inventory.selected_tool()) / self.progress.mining_factor()
        }
    }

    /// Applies a finished break of `block` at `cell`. False if the edit failed.
    pub fn finish_break(&mut self, chunks: &mut ChunkStreamer, cell: Cell, block: Voxel) -> bool {
        let held = self.inventory.selected_tool();
        let id = block.id;
        let center = cell.center(chunks.grid);
        // Only untouched world cells release elements: a block the
        // player placed (or put back) has a delta record, so
        // place-and-mine can never farm elements.
        let natural = chunks.store.as_ref().is_none_or(|store| {
            let index = crate::voxel::chunk::ChunkData::index(
                cell.xyz[0] as usize,
                cell.xyz[1] as usize,
                cell.xyz[2] as usize,
            ) as u16;
            store
                .load(self.planet.seed, cell.chunk)
                .map_or(false, |edits| !edits.contains_key(&index))
        });
        match chunks.edit(cell.chunk, cell.xyz, Voxel::AIR) {
            Ok(true) => {
                chunks.flood_from(center, &self.generator, self.planet.radius_m);
                self.sounds
                    .push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(id)));
                if crate::tools::is_station(id) {
                    self.break_station(cell, center);
                }
                if id == crate::voxel::block::CROP {
                    self.harvest_crop(
                        cell,
                        block.state_data,
                        block.orientation,
                        center,
                    );
                }
                if !self.inventory.creative {
                    if id != crate::voxel::block::CROP {
                        if let Some(item) = crate::tools::loot(id, held) {
                            if self.slab_mined(item, block.quarters()) {
                                self.drop_block(item, center);
                            }
                        }
                    }
                    if block.is_ore() {
                        self.progress.xp += 5;
                    }
                    let roll = crate::core::seed::spatial_seed(
                        self.planet.seed,
                        0x5745,
                        cell.chunk.x,
                        cell.chunk.y,
                        i64::from(cell.xyz[0]) * 1024
                            + i64::from(cell.xyz[1]) * 32
                            + i64::from(cell.xyz[2]),
                    );
                    // Like Minecraft leaves: now and then a sapling falls.
                    if id == crate::universe::vegetation::FOLIAGE && roll % 8 == 0 {
                        self.drop_block(crate::tools::SAPLING, center);
                    }
                    // Natural blocks also release element units
                    // from their real geochemistry (Fab-Core feedstock).
                    if natural {
                        self.extract_elements(id, center, roll ^ 0xE1E);
                    }
                    if !self.progress.saves_wear(roll)
                        && held
                            .is_some_and(|t| t.kind == crate::tools::best_tool_for(id))
                        && self.inventory.wear_selected()
                    {
                        self.sounds.push(crate::audio::Sfx::ToolBreak);
                    }
                }

                true
            }
            _ => false,
        }
    }

    /// Places the selected block into the air cell `cell` next to `hit`.
    pub fn place_selected(&mut self, chunks: &mut ChunkStreamer, hit: &Hit, cell: Cell) -> bool {
        // Refuse to overwrite a cell the astronaut currently occupies: eyes
        // (self.astronaut) and feet (surface sample 1 m down) — Minecraft rule.
        for foot in [
            self.astronaut,
            self.astronaut - self.astronaut.normalize() * 0.9,
        ] {
            if crate::voxel::interaction::Cell::at(chunks.grid, foot) == cell {
                return false;
            }
        }
        let Some(block) = self.inventory.selected_block() else {
            return false;
        };
        // Slab on top of a slab of the same material: fill that cell first.
        let above = chunks.grid.offset(hit.cell.chunk, hit.cell.xyz, [0, 0, 1]);
        if self.slab_quarters < 4
            && hit.block.id == block.id
            && hit.block.quarters() < 4
            && (cell.chunk, cell.xyz) == above
        {
            let total = hit.block.quarters() + self.slab_quarters;
            let base = Voxel {
                orientation: 0,
                ..hit.block
            };
            if chunks
                .edit(
                    hit.cell.chunk,
                    hit.cell.xyz,
                    base.with_quarters(total.min(4)),
                )
                .is_ok_and(|changed| changed)
            {
                if total > 4 {
                    let _ = chunks.edit(cell.chunk, cell.xyz, base.with_quarters(total - 4));
                }
                self.sounds
                    .push(crate::audio::Sfx::Place(crate::audio::mix::surface_of(
                        block.id,
                    )));
                if self.slab_placed(block.id, self.slab_quarters) {
                    self.inventory.consume_selected();
                }
                return true;
            }
        }
        let mut place = block;
        // Stairs and walls in any ordinary block's material (Z picks).
        if self.build_shape != 0
            && !place.is_shaped()
            && place.id != crate::voxel::block::CROP
            && !crate::tools::is_station(place.id)
            && place.is_solid()
        {
            place = place.with_shape(self.build_shape);
        }
        if place.is_shaped() {
            // Face away from the astronaut, along the dominant chunk axis.
            let at = |dx: f64, dy: f64| {
                let [x, y, z] = cell.xyz.map(|c| f64::from(c) + 0.5);
                chunks.grid.chunk_point(cell.chunk, x + dx, y + dy, z)
            };
            let forward = self.forward_direction();
            let ex = (at(0.5, 0.0) - at(0.0, 0.0)).normalize().dot(forward);
            let ey = (at(0.0, 0.5) - at(0.0, 0.0)).normalize().dot(forward);
            let facing = if ex.abs() >= ey.abs() {
                if ex >= 0.0 {
                    0
                } else {
                    2
                }
            } else if ey >= 0.0 {
                1
            } else {
                3
            };
            place = place.with_facing(facing);
        } else if place.id != crate::voxel::block::CROP && !crate::tools::is_station(place.id) {
            place = place.with_quarters(self.slab_quarters);
        }
        if place.id == crate::voxel::block::CROP {
            let (below, xyz) = chunks.grid.offset(cell.chunk, cell.xyz, [0, 0, -1]);
            let supported = chunks.chunks.get(&below).is_some_and(|c| {
                let soil = c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize);
                soil.is_solid()
                    && (crate::universe::biome::Biome::from_surface_id(soil.id).is_some()
                        || matches!(soil.id, 26 | 28 | crate::rendering::building_blocks::HYDRO_TRAY))
            });
            if !supported {
                return false;
            }
        }
        self.commit_place(chunks, cell, place)
    }

    /// Writes `place` into `cell` and spends one of the selected stack.
    /// Agents call this directly with the slot already selected.
    pub fn commit_place(&mut self, chunks: &mut ChunkStreamer, cell: Cell, place: Voxel) -> bool {
        if !matches!(chunks.edit(cell.chunk, cell.xyz, place), Ok(true)) {
            return false;
        }
        self.sounds.push(crate::audio::Sfx::Place(crate::audio::mix::surface_of(place.id)));
        if place.id == crate::voxel::block::CROP {
            self.plant_crop(cell);
        }
        if matches!(place.id, crate::rendering::building_blocks::HIVE | crate::rendering::building_blocks::MUSHROOM_BED) {
            let key = self.station_key(cell);
            self.producers.insert(key, 0.0);
        }
        if place.id == crate::voxel::block::DOOR {
            self.progress.flags |= crate::progression::FLAG_BUILD;
        }
        if crate::tools::is_station(place.id) {
            let key = self.station_key(cell);
            self.stations.open(key, place.id);
        }
        if self.slab_placed(place.id, place.quarters()) {
            self.inventory.consume_selected();
        }
        true
    }
}
