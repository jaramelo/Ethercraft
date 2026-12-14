//! Crop picking, harvesting and growth ticks.
//! Split out of game.rs; behaviour unchanged.
use super::*;

impl Game {
    /// Pick a mature crop without uprooting bushes and orchard trees.
    pub fn pick_crop(
        &mut self,
        cell: crate::voxel::interaction::Cell,
        voxel: crate::voxel::block::Voxel,
        chunks: &mut ChunkStreamer,
    ) -> bool {
        if voxel.state_data != 3 {
            return false;
        }
        let species = crate::universe::food_plants::species(
            self.planet.seed,
            voxel.orientation.saturating_sub(1),
        );
        let reset = if species.form == crate::universe::food_plants::Form::Grain {
            0
        } else {
            2
        };
        let next = crate::voxel::block::Voxel {
            state_data: reset,
            ..voxel
        };
        if !matches!(chunks.edit(cell.chunk, cell.xyz, next), Ok(true)) {
            return false;
        }
        let species = crate::universe::food_plants::species(
            self.planet.seed,
            voxel.orientation.saturating_sub(1),
        );
        let at = cell.center(chunks.grid);
        let produce = crate::cuisine::produce(species.slot);
        self.drop_block(produce, at);
        self.drop_block(produce, at);
        self.drop_block(species.seed_id(), at);
        self.crops.insert(
            self.station_key(cell),
            species.stage_seconds * f64::from(reset),
        );
        self.progress.flags |= crate::progression::FLAG_CROP;
        self.sounds.push(crate::audio::Sfx::Plant);
        true
    }

    /// A mature bed gives food and more seeds; a young one just its seed.
    pub fn harvest_crop(
        &mut self,
        cell: crate::voxel::interaction::Cell,
        state: u8,
        orientation: u8,
        at: DVec3,
    ) {
        use crate::voxel::block::CROP;
        let key = self.station_key(cell);
        let seed = if orientation == 0 {
            CROP
        } else {
            crate::universe::food_plants::species(self.planet.seed, orientation - 1).seed_id()
        };
        self.crops.remove(&key);
        if self.inventory.creative {
            return;
        }
        if state >= 3 {
            let produce = if orientation == 0 {
                crate::tools::FRUIT
            } else {
                crate::cuisine::produce(orientation - 1)
            };
            self.drop_block(produce, at);
            self.drop_block(produce, at);
            // v10 old-growth stands yield one extra crop; elsewhere the
            // bonus is exactly 1.0 and nothing changes.
            if crate::universe::ecology_v10::harvest_bonus(self.planet.seed, at) > 1.0 {
                self.drop_block(produce, at);
            }
            self.drop_block(seed, at);
            self.drop_block(seed, at);
            self.progress.flags |= crate::progression::FLAG_CROP;
            self.progress.xp += 3;
        } else {
            self.drop_block(seed, at);
        }
    }

    /// Advances crops every two seconds; water within three cells doubles it.
    pub fn tick_crops(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        const STEP_S: f64 = 2.0;
        self.crop_timer += dt;
        if self.crop_timer < STEP_S {
            return 0;
        }
        self.crop_timer = 0.0;
        let grid = chunks.grid;
        let planet = self.planet.seed;
        let mut changed = 0;
        let keys: Vec<_> = self
            .crops
            .keys()
            .copied()
            .filter(|k| k.0 == planet)
            .collect();
        for key in keys {
            let (_, pos, xyz) = key;
            let Some(voxel) = chunks
                .chunks
                .get(&pos)
                .map(|c| c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize))
            else {
                continue;
            };
            if voxel.id != crate::voxel::block::CROP {
                self.crops.remove(&key);
                continue;
            }
            let p = crate::voxel::interaction::Cell { chunk: pos, xyz }.center(grid);
            let species =
                crate::universe::food_plants::species(planet, voxel.orientation.saturating_sub(1));
            let raw_temp =
                crate::universe::food_plants::temperature(planet, self.planet.radius_m, p);
            let daylight = self.environment.sun_elevation(p.to_array()) > -0.05;
            let mut glass_roof = false;
            let sky_clear = (1..=6).all(|height| {
                let (above, c) = grid.offset(pos, xyz, [0, 0, height]);
                chunks.chunks.get(&above).is_some_and(|chunk| {
                    let v = chunk.get(c[0] as usize, c[1] as usize, c[2] as usize);
                    if v.is_see_through() && !matches!(v.id, 131 | 132) {
                        glass_roof = true;
                        true
                    } else {
                        !v.is_solid()
                            || matches!(
                                v.id,
                                crate::voxel::block::CROP
                                    | crate::voxel::block::LAMP_ID
                                    | crate::voxel::block::BIOLUM_LAMP
                            )
                    }
                })
            });
            let artificial_light = (-3..=3).any(|a| {
                (-3..=3).any(|b| {
                    (0..=4).any(|h| {
                        let (lp, lc) = grid.offset(pos, xyz, [a, b, h]);
                        chunks.chunks.get(&lp).is_some_and(|chunk| {
                            chunk
                                .get(lc[0] as usize, lc[1] as usize, lc[2] as usize)
                                .emission()
                                >= 14
                        })
                    })
                })
            });
            let greenhouse = glass_roof && (daylight || artificial_light);
            let temp = if greenhouse { 291.0 } else { raw_temp };
            if !greenhouse
                && (!(276.0..=310.0).contains(&temp)
                    || !crate::universe::ecology::biosphere(planet)
                    || !sky_clear
                    || !(daylight || artificial_light))
            {
                continue;
            }
            if greenhouse && !sky_clear && !artificial_light {
                continue;
            }
            let (below_pos, below_xyz) = grid.offset(pos, xyz, [0, 0, -1]);
            let hydroponic = chunks.chunks.get(&below_pos).is_some_and(|c| {
                c.get(below_xyz[0] as usize, below_xyz[1] as usize, below_xyz[2] as usize).id
                    == crate::rendering::building_blocks::HYDRO_TRAY
            });
            let watered = hydroponic || (-3..=3).any(|a| {
                (-3..=3).any(|b| {
                    let (p, c) = grid.offset(pos, xyz, [a, b, -1]);
                    chunks.chunks.get(&p).is_some_and(|chunk| {
                        chunk.get(c[0] as usize, c[1] as usize, c[2] as usize).id == 270
                    })
                })
            });
            let age = self.crops.entry(key).or_insert(0.0);
            let climate = if species.cultivar == 0 {
                1.0
            } else {
                (1.0 - (temp - species.ideal_temperature).abs() / 18.0).clamp(0.2, 1.0)
            };
            *age += STEP_S * if watered { 2.0 } else { 1.0 } * climate;
            let stage = (*age / species.stage_seconds).min(3.0) as u8;
            if stage != voxel.state_data {
                if greenhouse {
                    self.progress.flags |= crate::progression::FLAG_GREENHOUSE;
                }
                self.sounds.push(crate::audio::Sfx::CropGrown);
                let next = crate::voxel::block::Voxel {
                    state_data: stage,
                    ..voxel
                };
                changed += usize::from(matches!(chunks.edit(pos, xyz, next), Ok(true)));
            }
        }
        changed
    }

    /// Hives fill with honey beside ripening crops in daylight; mushroom
    /// beds fill in the dark (covered, or at night). The fill level (0..=3)
    /// lives in the block's `state_data`.
    pub fn tick_producers(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        use crate::rendering::building_blocks::{HIVE, MUSHROOM_BED};
        const STEP_S: f64 = 5.0;
        self.producer_timer += dt;
        if self.producer_timer < STEP_S {
            return 0;
        }
        self.producer_timer = 0.0;
        let grid = chunks.grid;
        let planet = self.planet.seed;
        let mut changed = 0;
        let keys: Vec<_> = self.producers.keys().copied().filter(|k| k.0 == planet).collect();
        for key in keys {
            let (_, pos, xyz) = key;
            let Some(voxel) = chunks.chunks.get(&pos).map(|c| c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize)) else {
                continue;
            };
            if !matches!(voxel.id, HIVE | MUSHROOM_BED) {
                self.producers.remove(&key);
                continue;
            }
            if voxel.state_data >= 3 {
                continue;
            }
            let at = |d: [i32; 3]| {
                let (p, c) = grid.offset(pos, xyz, d);
                chunks.chunks.get(&p).map(|ch| ch.get(c[0] as usize, c[1] as usize, c[2] as usize))
            };
            let center = crate::voxel::interaction::Cell { chunk: pos, xyz }.center(grid);
            let daylight = self.environment.sun_elevation(center.to_array()) > 0.0;
            let rate = if voxel.id == HIVE {
                // Pollinators need flowering crops nearby and daylight.
                let flowers = (-4..=4)
                    .flat_map(|a| (-4..=4).flat_map(move |b| (-2..=2).map(move |c| [a, b, c])))
                    .filter(|d| at(*d).is_some_and(|v| v.id == crate::voxel::block::CROP && v.state_data >= 2))
                    .count();
                if daylight && flowers >= 2 { 1.0 + (flowers as f64 / 8.0).min(2.0) } else { 0.0 }
            } else {
                // Mushrooms want darkness: a roof within six cells, or night.
                let covered = (1..=6).any(|h| at([0, 0, h]).is_some_and(|v| v.is_solid() && !v.is_see_through()));
                if covered || !daylight { 1.0 } else { 0.0 }
            };
            if rate <= 0.0 {
                continue;
            }
            let t = self.producers.entry(key).or_insert(0.0);
            *t += STEP_S * rate;
            let period = if voxel.id == HIVE { 90.0 } else { 75.0 };
            if *t >= period {
                *t = 0.0;
                let next = crate::voxel::block::Voxel { state_data: voxel.state_data + 1, ..voxel };
                changed += usize::from(matches!(chunks.edit(pos, xyz, next), Ok(true)));
            }
        }
        changed
    }

    /// Right click on a hive or mushroom bed: collect what it has made.
    pub fn harvest_producer(&mut self, cell: crate::voxel::interaction::Cell, voxel: crate::voxel::block::Voxel, chunks: &mut ChunkStreamer) -> bool {
        use crate::rendering::building_blocks::{HIVE, MUSHROOM_BED};
        if !matches!(voxel.id, HIVE | MUSHROOM_BED) {
            return false;
        }
        let key = self.station_key(cell);
        self.producers.entry(key).or_insert(0.0);
        let fill = voxel.state_data.min(3);
        if fill == 0 {
            let hint = if voxel.id == HIVE {
                "A colmeia ainda está vazia. As abelhas precisam de plantação madura por perto e de sol."
            } else {
                "Nada brotou ainda. Cogumelo gosta de escuro: um teto em cima ou a noite."
            };
            self.vesper.announce("producer_empty", crate::vesper::Mood::Info, hint);
            return true;
        }
        let at = cell.center(chunks.grid);
        for _ in 0..fill {
            if voxel.id == HIVE {
                self.drop_block(crate::tools::HONEY, at);
            } else {
                self.drop_block(crate::tools::MUSHROOM, at);
                self.drop_block(crate::tools::MUSHROOM, at);
            }
        }
        if voxel.id == HIVE {
            self.drop_block(crate::tools::WAX, at);
        }
        self.progress.xp += u32::from(fill);
        let _ = chunks.edit(cell.chunk, cell.xyz, crate::voxel::block::Voxel { state_data: 0, ..voxel });
        self.sounds.push(crate::audio::Sfx::CropGrown);
        true
    }
}

