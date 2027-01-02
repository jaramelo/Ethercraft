//! Block and hull mining and building under the crosshair.
//! Split out of window.rs; behaviour unchanged.
use super::*;

impl Viewport {
    /// Per-strike feedback while a block is being worked: a few chips of its
    /// own colour, plus hot sparks off metal and ore.
    fn strike_chips(&mut self, game: &Game, chunks: &ChunkStreamer, hit: &interaction::Hit) {
        use crate::crafting::Family;
        let eye = game.eye_position();
        let center = hit.cell.center(chunks.grid);
        let face = center + (eye - center).normalize_or_zero() * 0.55;
        let delta = face - self.origin;
        let point = [delta.dot(self.basis.0) as f32, delta.dot(self.basis.1) as f32, delta.dot(self.basis.2) as f32];
        let back = (eye - center).normalize_or_zero();
        let b = [back.dot(self.basis.0) as f32, back.dot(self.basis.1) as f32, back.dot(self.basis.2) as f32];
        let layer = self.blocks.voxel_texture(hit.block) as usize;
        let palette = self.fragment_palette.get(layer).copied();
        let seed = crate::core::seed::mix64(game.planet.seed ^ (game.environment.time_s * 977.0) as u64);
        let metal = matches!(
            crate::crafting::family_of(hit.block.id),
            Some(Family::Metal | Family::Alloy | Family::Radioactive)
        ) || hit.block.is_ore();
        let count = if metal { 10 } else { 4 };
        for i in 0..count {
            let hash = crate::core::seed::mix64(seed ^ i);
            let unit = |shift: u32| ((hash >> shift) & 1023) as f32 / 1023.0 - 0.5;
            let spark = metal && i >= 4;
            let speed = if spark { 5.0 } else { 1.8 };
            let velocity = [
                (b[0] + unit(0)) * speed,
                (b[1] + unit(10)).abs() * speed + 0.8,
                (b[2] + unit(20)) * speed,
            ];
            let color = if spark {
                [1.0, 0.62 + unit(30) * 0.3, 0.22]
            } else {
                palette.map_or([0.4; 3], |p| p[(hash >> 40) as usize % 16])
            };
            self.gpu_particles.emit_fragment(&self.queue, point, velocity, if spark { 0.22 } else { 0.45 }, color);
        }
    }

    pub(super) fn mine(&mut self, chunks: &mut ChunkStreamer, game: &mut Game, dt: f64) -> MineOutcome {
        if game.spectator {
            return MineOutcome::NoTarget;
        }
        let hit = interaction::raycast(game.eye_position(), game.forward_direction(), chunks, reach(game));
        if let Some(near) = game.colossus_ahead(reach(game)) {
            if hit.as_ref().is_none_or(|h| h.cell.center(chunks.grid).distance(game.eye_position()) > near) {
                game.arm_phase = (game.arm_phase + dt * 2.5).fract();
                game.arm_active = 1.0;
                self.mining = None;
                let wait = if game.inventory.creative { 0.2 } else { 0.45 };
                if self.creative_break.is_some_and(|t| t.elapsed().as_secs_f64() < wait) {
                    return MineOutcome::Working;
                }
                self.creative_break = Some(std::time::Instant::now());
                let held = game.inventory.slots[game.inventory.selected];
                let harm = crate::tools::melee_damage(if held.count > 0 { held.id } else { 0 });
                return if game.dig_colossus(reach(game), harm) { MineOutcome::Broken } else { MineOutcome::NoTarget };
            }
        }
        let Some(hit) = hit else {
            return MineOutcome::NoTarget;
        };
        // ~2.5 strikes per second while a target is being worked.
        game.arm_phase = (game.arm_phase + dt * 2.5).fract();
        game.arm_active = 1.0;
        let held = game.inventory.selected_tool();
        let needed = if game.inventory.creative {
            // Minecraft rhythm: the first block breaks at once, then one
            // every ~0.2 s while the button stays down.
            if self.creative_break.is_some_and(|t| t.elapsed().as_secs_f64() < 0.35) { 0.2 } else { 0.0 }
        } else {
            let melt = if crate::handling::melts(game.held_id(), hit.block.id) { 0.33 } else { 1.0 };
            crate::tools::mining_seconds(hit.block.id, held) * melt / game.progress.mining_factor()
        };
        match self.mining.clone() {
            Some(active) if active.cell == hit.cell && active.block_id == hit.block.id => {
                let new_progress = active.progress + dt;
                if (new_progress / 0.3).floor() != (active.progress / 0.3).floor() {
                    game.sounds
                        .push(crate::audio::Sfx::Dig(crate::audio::mix::surface_of(
                            hit.block.id,
                        )));
                    self.strike_chips(game, chunks, &hit);
                }
                if new_progress >= needed {
                    self.mining = None;
                    if game.inventory.creative {
                        self.creative_break = Some(std::time::Instant::now());
                    }
                    let id = hit.block.id;
                    let center = hit.cell.center(chunks.grid);
                    match game.finish_break(chunks, hit.cell, hit.block) {
                        true => {
                            let delta = center - self.origin;
                            let point = [
                                delta.dot(self.basis.0) as f32,
                                delta.dot(self.basis.1) as f32,
                                delta.dot(self.basis.2) as f32,
                            ];
                            // Chips of the broken block, colored by pixels of its own texture.
                            let layer = self.blocks.voxel_texture(Voxel {
                                id,
                                orientation: 0,
                                state_data: 0,
                            }) as usize;
                            let palette = self.fragment_palette.get(layer).copied();
                            for i in 0..20_i64 {
                                let hash =
                                    crate::core::seed::mix64(crate::core::seed::spatial_seed(
                                        game.planet.seed,
                                        0x4652_4147,
                                        hit.cell.chunk.x,
                                        hit.cell.chunk.y,
                                        (i64::from(hit.cell.xyz[0]) << 24)
                                            + (i64::from(hit.cell.xyz[1]) << 16)
                                            + (i64::from(hit.cell.xyz[2]) << 8)
                                            + i,
                                    ));
                                let unit = |shift: u32| ((hash >> shift) & 1023) as f32 / 1023.0;
                                let spread = [unit(0) - 0.5, unit(10) - 0.5, unit(20) - 0.5];
                                let position = [
                                    point[0] + spread[0] * 0.8,
                                    point[1] + spread[1] * 0.8,
                                    point[2] + spread[2] * 0.8,
                                ];
                                let velocity =
                                    [spread[0] * 3.0, 1.2 + unit(30) * 2.2, spread[2] * 3.0];
                                let color =
                                    palette.map_or([0.4; 3], |p| p[(hash >> 40) as usize % 16]);
                                self.gpu_particles.emit_fragment(
                                    &self.queue,
                                    position,
                                    velocity,
                                    0.55 + unit(50) * 0.45,
                                    color,
                                );
                            }
                            game.particles.emit(crate::simulation::particles::Particle {
                                position: center,
                                velocity: game.astronaut.normalize_or_zero() * 2.0,
                                lifetime: 0.6,
                            });
                            MineOutcome::Broken
                        }
                        false => MineOutcome::Failed,
                    }
                } else {
                    self.mining = Some(MiningSession {
                        progress: new_progress,
                        ..active
                    });
                    MineOutcome::Working
                }
            }
            _ if game.digging_refused(chunks, hit.cell, hit.block) => {
                self.mining = None;
                MineOutcome::NoTarget
            }
            _ => {
                self.mining = Some(MiningSession {
                    cell: hit.cell,
                    block_id: hit.block.id,
                    progress: 0.0,
                });
                MineOutcome::Started
            }
        }
    }

    pub(super) fn stop_mining(&mut self) {
        self.mining = None;
    }

    /// Mining the mothership hull (grid-local). Uses the hull-local frame for
    /// the raycast; the hull mesh is rebuilt per frame so edits are visible
    /// immediately.
    pub(super) fn mine_hull(&mut self, game: &mut Game, dt: f64) -> MineOutcome {
        let Some(grid) = game.mothership.as_ref() else {
            return MineOutcome::NoTarget;
        };
        let forward = game.forward_direction();
        let frame = grid.frame;
        let local_origin = grid.to_local(game.astronaut) + glam::DVec3::new(0.0, 0.8, 0.0);
        let local_dir = glam::DVec3::new(
            forward.dot(frame.0),
            forward.dot(frame.1),
            forward.dot(frame.2),
        );
        let Some(hit) = interaction::hull_raycast(grid, local_origin, local_dir, 6.0) else {
            return MineOutcome::NoTarget;
        };
        let needed = if game.inventory.creative {
            0.0
        } else {
            interaction::hardness_seconds(hit.block.id)
        };
        match self.hull_mining {
            Some(active) if active.cell == hit.cell && active.block_id == hit.block.id => {
                let progress = active.progress + dt;
                if progress >= needed {
                    self.hull_mining = None;
                    let id = hit.block.id;
                    game.mothership
                        .as_mut()
                        .expect("mothership persists")
                        .set_cell(hit.cell, Voxel::AIR);
                    if !game.inventory.creative {
                        game.collect_block(id, game.astronaut);
                    }
                    MineOutcome::Broken
                } else {
                    self.hull_mining = Some(HullMiningSession { progress, ..active });
                    MineOutcome::Working
                }
            }
            _ => {
                self.hull_mining = Some(HullMiningSession {
                    cell: hit.cell,
                    block_id: hit.block.id,
                    progress: 0.0,
                });
                MineOutcome::Started
            }
        }
    }

    pub(super) fn stop_hull_mining(&mut self) {
        self.hull_mining = None;
    }

    /// Placing a block into the hull grid along the same raycast. Mirrors
    /// `build` but in hull-local cells; blocks refused when the astronaut
    /// occupies the target cell.
    pub(super) fn build_hull(&mut self, game: &mut Game) -> bool {
        let Some(grid) = game.mothership.as_ref() else {
            return false;
        };
        let forward = game.forward_direction();
        let frame = grid.frame;
        let local_origin = grid.to_local(game.astronaut) + glam::DVec3::new(0.0, 0.8, 0.0);
        let local_dir = glam::DVec3::new(
            forward.dot(frame.0),
            forward.dot(frame.1),
            forward.dot(frame.2),
        );
        let Some(hit) = interaction::hull_raycast(grid, local_origin, local_dir, 6.0) else {
            return false;
        };
        if hit.block.id == crate::rendering::building_blocks::DISPLAY_CASE {
            if let Some(code) = game.use_display_case() {
                let next = Voxel { state_data: code, ..hit.block };
                game.mothership
                    .as_mut()
                    .expect("mothership persists")
                    .set_cell(hit.cell, next);
            }
            return false;
        }
        let Some(cell) = hit.previous_air else {
            return false;
        };
        // Minecraft rule: don't place a block on the cell the astronaut stands on.
        if grid.cell_at(grid.to_local(game.astronaut)) == Some(cell) {
            return false;
        }
        let Some(block) = game.inventory.selected_block() else {
            return false;
        };

        game.mothership
            .as_mut()
            .expect("mothership persists")
            .set_cell(cell, block);
        game.inventory.consume_selected();
        true
    }

    pub(super) fn build(&mut self, chunks: &mut ChunkStreamer, game: &mut Game) -> bool {
        if game.spectator {
            return false;
        }
        let target =
            interaction::raycast(game.eye_position(), game.forward_direction(), chunks, reach(game));
        if let Some(hit) = target {
            if game.harvest_producer(hit.cell, hit.block, chunks) || game.fertilize(hit.cell, hit.block, chunks) {
                return true;
            }
            if game.read_ark_log(hit.cell, hit.block) || game.use_heart(hit.cell, hit.block) || game.read_plaque(hit.cell, hit.block) || game.read_instrument(hit.cell, hit.block) || game.use_plot(hit.cell, hit.block) || game.use_reserve(hit.cell, hit.block) {
                return false;
            }
            if let Some(changed) = game.use_composter(hit.cell, hit.block, chunks) {
                return changed;
            }
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::voxel::block::SWITCH) {
            game.sounds.push(crate::audio::Sfx::Switch);
            let next = Voxel {
                state_data: hit.block.state_data ^ 1,
                ..hit.block
            };
            return matches!(chunks.edit(hit.cell.chunk, hit.cell.xyz, next), Ok(true));
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::rendering::building_blocks::SUSPICIOUS) {
            return game
                .brush_suspicious(hit.cell, hit.block)
                .is_some_and(|next| matches!(chunks.edit(hit.cell.chunk, hit.cell.xyz, next), Ok(true)));
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::rendering::building_blocks::DISPLAY_CASE) {
            if let Some(code) = game.use_display_case() {
                let next = Voxel { state_data: code, ..hit.block };
                let _ = chunks.edit(hit.cell.chunk, hit.cell.xyz, next);
            }
            return false;
        }
        if let Some(hit) = target.filter(|h| crate::tools::is_station(h.block.id)) {
            if let Some(friend) = game.party.using(&game.station_key(hit.cell)) {
                let line = format!("{} está usando.", game.party.name(friend));
                game.chat.print(line);
                return false;
            }
            if game.crouched
                && hit.block.id == crate::voxel::block::CHEST
                && matches!(hit.block.state_data, crate::universe::ruins::LOOT_CHEST | crate::universe::ruins::RELIC_CHEST)
                && game.start_trial(hit.cell, hit.cell.center(chunks.grid))
            {
                return false;
            }
            if hit.block.state_data == crate::universe::ruins::LOOT_CHEST {
                game.open_loot_chest(hit.cell);
            } else if hit.block.state_data == crate::universe::ruins::RELIC_CHEST {
                game.open_relic_chest(hit.cell);
            }
            game.sounds.push(crate::audio::Sfx::ChestOpen);
            let key = game.station_key(hit.cell);
            game.stations.open(key, hit.block.id);
            game.open_station = Some(key);
            game.inventory_open = true;
            return false;
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::voxel::block::BOOKSHELF) {
            let was_loot = hit.block.state_data == crate::universe::ruins::LOOT_CHEST;
            game.interact_bookshelf(hit.cell, hit.block, chunks);
            return was_loot;
        }
        if let Some(hit) =
            target.filter(|h| h.block.id == crate::voxel::block::CROP && h.block.state_data == 3 && h.block.orientation != crate::voxel::block::SAPLING_ORIENTATION)
        {
            return game.pick_crop(hit.cell, hit.block, chunks);
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::voxel::block::DOOR) {
            let toggled = Voxel {
                state_data: hit.block.state_data ^ 1,
                ..hit.block
            };
            if chunks
                .edit(hit.cell.chunk, hit.cell.xyz, toggled)
                .is_ok_and(|c| c)
            {
                game.sounds.push(crate::audio::Sfx::Click);
                return true;
            }
            return false;
        }
        // Crouched, one builds against a device instead of opening it.
        if let Some(hit) = target.filter(|_| !game.crouched) {
            if game.open_device(hit.cell, hit.block) {
                return false;
            }
        }
        let empty_hand = game.inventory.slots[game.inventory.selected].count == 0;
        if let Some(hit) = target.filter(|h| empty_hand && (h.block.id == crate::voxel::block::STAIRS || h.block.shape() == 1)) {
            game.sit_on(hit.cell, chunks);
            return false;
        }
        if let Some(hit) = target.filter(|h| h.block.id == crate::voxel::block::BED) {
            game.rest_in_bed(hit.cell, chunks);
            return false;
        }
        if game.use_rod(chunks) || game.try_guard() {
            return false;
        }
        let used = game.held_id();
        if game.try_eat() {
            game.show_use(used);
            return false;
        }
        let Some(hit) = target else {
            return false;
        };
        let Some(cell) = hit.previous_air else {
            return false;
        };
        game.place_selected(chunks, &hit, cell)
    }
}

/// Hand reach: 6 m on foot, 9 m in creative.
fn reach(game: &Game) -> f64 {
    if game.inventory.creative { 9.0 } else { 6.0 }
}
