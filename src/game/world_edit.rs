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
            crate::tools::mining_seconds(block_id, self.inventory.selected_tool()) / (self.progress.mining_factor() * self.bonus(crate::compendium::K::Mining))
        }
    }

    /// Applies a finished break of `block` at `cell`, plus whatever the held
    /// tool's Mark takes along. False if the edit failed.
    pub fn finish_break(&mut self, chunks: &mut ChunkStreamer, cell: Cell, block: Voxel) -> bool {
        use crate::universe::vegetation::{BARK, FOLIAGE};
        let held = self.digging_tool();
        let id = block.id;
        let center = cell.center(chunks.grid);
        let mut cells = vec![(cell, block)];
        cells.extend(self.mark_targets(chunks, cell, block));
        // Only untouched world cells release elements: a block the
        // player placed (or put back) has a delta record, so
        // place-and-mine can never farm elements.
        let mut records = std::collections::HashMap::new();
        let mut natural: Vec<bool> = cells
            .iter()
            .map(|(cell, _)| {
                let [x, y, z] = cell.xyz.map(usize::from);
                let index = crate::voxel::chunk::ChunkData::index(x, y, z) as u16;
                chunks.store.as_ref().is_none_or(|store| {
                    records
                        .entry(cell.chunk)
                        .or_insert_with(|| store.load(self.planet.seed, cell.chunk).ok())
                        .as_ref()
                        .is_some_and(|edits| !edits.contains_key(&index))
                })
            })
            .collect();
        if !self.spare(chunks.grid, &mut cells, &mut natural) {
            return false;
        }
        let edits: Vec<_> = cells.iter().map(|(c, _)| (c.chunk, c.xyz, Voxel::AIR)).collect();
        if !chunks.edit_many(&edits).is_ok_and(|written| written > 0) {
            return false;
        }
        self.record_felling(chunks, &cells, &natural);
        // A felled tree is all above ground: no sea can reach its cells.
        for (cell, _) in cells.iter().filter(|(_, v)| !matches!(v.id, BARK | FOLIAGE) || cells.len() == 1) {
            chunks.flood_from(cell.center(chunks.grid), &self.generator, self.planet.radius_m);
        }
        self.sounds
            .push(crate::audio::Sfx::Dug(crate::audio::mix::surface_of(id)));
        if crate::tools::is_station(id) {
            self.break_station(cell, center);
        }
        if id == crate::voxel::block::CROP {
            self.harvest_crop(cell, block.state_data, block.orientation, center);
        }
        let felled = id == BARK && cells.len() > 1 && self.fells_trees();
        if natural[0] && held.is_some_and(|t| t.kind == crate::tools::ToolKind::Pick) {
            self.reveal_vein(chunks, center);
        }
        if !self.inventory.creative {
            let mut loot = std::collections::BTreeMap::<u16, u32>::new();
            use crate::{orchard, universe::arbor_life};
            let lineage = matches!(id, BARK | FOLIAGE).then(|| arbor_life::owner(&self.generator, self.planet.radius_m, center, block)).flatten();
            let day = self.environment.time_s / self.environment.day_period_s().max(1.0);
            let fruiting = lineage.is_some_and(|k| arbor_life::stage(k, self.planet.seed, center.normalize_or_zero(), day) == arbor_life::Stage::Fruit);
            for ((cell, block), natural) in cells.iter().zip(natural) {
                let id = block.id;
                let center = cell.center(chunks.grid);
                if id != crate::voxel::block::CROP {
                    if let Some(item) = crate::tools::loot(id, held) {
                        if self.slab_mined(item, block.quarters()) {
                            *loot.entry(item).or_insert(0) += 1;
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
                if id == FOLIAGE && roll % 8 == 0 {
                    *loot.entry(orchard::sapling(lineage.map_or(0, |k| k as u8 + 1))).or_insert(0) += 1;
                }
                if let Some(k) = lineage {
                    if id == FOLIAGE && fruiting && (roll % 12 == 1 || roll % 12 == 2 && self.lab_tree(k)) {
                        *loot.entry(orchard::FRUIT_FIRST + k as u16).or_insert(0) += 1;
                    }
                    if id == BARK && held.is_some_and(|t| t.kind == crate::tools::ToolKind::Axe) {
                        if roll % 3 == 0 {
                            *loot.entry(orchard::HEARTWOOD_FIRST + crate::universe::arbor::ARBORS[k].build as u16).or_insert(0) += 1;
                        }
                        if roll % 5 == 1 {
                            *loot.entry(orchard::sap(arbor_life::LIVES[k].sap)).or_insert(0) += 1;
                        }
                    }
                }
                // Natural blocks also release element units
                // from their real geochemistry (Fab-Core feedstock).
                if natural {
                    let groups = super::gear::ground_groups(self, id, center);
                    if let Some(first) = groups.first() {
                        let more = self.kit.stats.get(crate::compendium::yield_key(first));
                        if let Some(item) = crate::tools::loot(id, held).filter(|_| super::planet_rules::chance(roll ^ 0x594C, more)) {
                            *loot.entry(item).or_insert(0) += 1;
                        }
                    }
                    for item in self.ground_finds(&groups, roll) {
                        *loot.entry(item).or_insert(0) += 1;
                    }
                    // A rock family read in the laboratory gives more now and then.
                    let known = crate::core::seed::mix64(roll ^ 0x4c41_4252) % 3 == 0 && self.lab_rock(id);
                    let extra = if known { self.extract_elements(id, center, roll ^ 0x1AB) } else { Vec::new() };
                    for item in self.extract_elements(id, center, roll ^ 0xE1E).into_iter().chain(extra.into_iter().take(1)) {
                        *loot.entry(item).or_insert(0) += 1;
                    }
                }
                // Leaves that come down with their log do not wear the axe.
                if (cells.len() == 1 || id != FOLIAGE)
                    && !self.progress.saves_wear(roll)
                    && held.is_some_and(|t| t.kind == crate::tools::best_tool_for(id))
                    && self.wear_tool(roll)
                {
                    self.sounds.push(crate::audio::Sfx::ToolBreak);
                }
            }
            let up = center.normalize_or_zero();
            for (item, count) in loot {
                self.drops.spawn(item, count, center, up * 2.5);
            }
        }
        if felled {
            let blocks = cells.iter().map(|(c, v)| (c.center(chunks.grid) - center, v.id)).collect();
            self.start_falling(center, blocks);
        }
        self.collapse(chunks, &cells.iter().map(|c| c.0).collect::<Vec<_>>());
        true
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
        if block.is_cube() && !self.beam_holds(chunks, cell) {
            return false;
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
        if !self.may_set_instrument(place.id) || !self.may_set_plot(place.id) || !self.may_set_reserve(place.id) || !matches!(chunks.edit(cell.chunk, cell.xyz, place), Ok(true)) {
            return false;
        }
        self.set_instrument(cell, place.id);
        self.set_device(cell, place.id);
        self.set_plot(cell, place.id);
        self.set_reserve(cell, place.id);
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
