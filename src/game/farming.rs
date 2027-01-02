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
        if voxel.state_data != 3 || voxel.orientation == crate::voxel::block::SAPLING_ORIENTATION {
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
        if planet_rules::chance(self.environment.time_s.to_bits(), self.kit.stats.get(crate::compendium::K::YieldPlant)) {
            self.drop_block(produce, at);
        }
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
        if orientation == crate::voxel::block::SAPLING_ORIENTATION {
            self.crops.remove(&key);
            if !self.inventory.creative {
                self.drop_block(crate::orchard::sapling(state), at);
            }
            return;
        }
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
            // Whoever is nearest grows it; the others hear the result.
            let at = crate::voxel::interaction::Cell { chunk: pos, xyz }.center(grid);
            if self.party.keeper(at) != self.party.me {
                continue;
            }
            if voxel.orientation == crate::voxel::block::SAPLING_ORIENTATION {
                let salt = crate::core::seed::spatial_seed(
                    planet,
                    0x7EE,
                    pos.x,
                    pos.y,
                    pos.z * 32768 + i64::from(xyz[0]) * 1024 + i64::from(xyz[1]) * 32 + i64::from(xyz[2]),
                );
                let lineage = voxel.state_data.checked_sub(1).map(usize::from).filter(|k| *k < crate::universe::arbor::ARBORS.len());
                // Wrong air, cold or radiation: it stays a sapling.
                if lineage.is_some_and(|k| !crate::universe::arbor_life::thrives(k, planet)) {
                    continue;
                }
                let owed = self.owed_growth(&key);
                let age = self.crops.entry(key).or_insert(0.0);
                *age += STEP_S + owed;
                // One to three minutes, fixed per cell, like a random tick.
                if *age >= 60.0 + (salt % 120) as f64 {
                    let leaf = [0, 4, 3, 5][(crate::core::seed::mix64(planet) % 4) as usize];
                    let grown = match lineage {
                        Some(k) => grow_lineage(chunks, pos, xyz, salt, k),
                        None => grow_tree(chunks, pos, xyz, salt, leaf),
                    };
                    if grown > 0 {
                        self.crops.remove(&key);
                        self.sounds.push(crate::audio::Sfx::CropGrown);
                        changed += grown;
                    }
                }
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
            // Rows of one crop, with another or none between them, grow faster;
            // so does a field that bees visit.
            let near = |a: i32, b: i32, h: i32| {
                let (p, c) = grid.offset(pos, xyz, [a, b, h]);
                chunks.chunks.get(&p).map(|chunk| chunk.get(c[0] as usize, c[1] as usize, c[2] as usize))
            };
            let same = |a, b| near(a, b, 0).is_some_and(|v| v.id == voxel.id && v.orientation == voxel.orientation);
            let rows = (same(1, 0) || same(-1, 0)) != (same(0, 1) || same(0, -1));
            let bees = (-4..=4).any(|a| (-4..=4).any(|b| (-1..=2).any(|h| near(a, b, h).is_some_and(|v| v.id == crate::rendering::building_blocks::HIVE))));
            let ash = if greenhouse || hydroponic { 1.0 } else {
                let at = crate::voxel::interaction::Cell { chunk: pos, xyz }.center(grid);
                self.ash(at) * self.blight(at)
            };
            // The shadow of the moon or of the rings slows what grows in the open.
            let light = if greenhouse || artificial_light { 1.0 } else { 0.25 + 0.75 * self.environment.light_at(p.to_array()) };
            let care = if rows { 1.5 } else { 1.0 } * if bees { 1.25 } else { 1.0 } * ash * light;
            let owed = self.owed_growth(&key);
            let age = self.crops.entry(key).or_insert(0.0);
            let climate = if species.cultivar == 0 {
                1.0
            } else {
                (1.0 - (temp - species.ideal_temperature).abs() / 18.0).clamp(0.2, 1.0)
            };
            *age += (STEP_S + owed) * if watered { 2.0 } else { 1.0 } * climate * care;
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
            if self.party.keeper(center) != self.party.me {
                continue;
            }
            let daylight = self.environment.sun_elevation(center.to_array()) > 0.0;
            let rate = if voxel.id == HIVE {
                // Pollinators need flowering crops nearby and daylight.
                let flowers = (-4..=4)
                    .flat_map(|a| (-4..=4).flat_map(move |b| (-2..=2).map(move |c| [a, b, c])))
                    .filter(|d| at(*d).is_some_and(|v| v.id == crate::voxel::block::CROP && v.state_data >= 2))
                    .count();
                let wild = self.bloom_share();
                (if daylight && (flowers >= 2 || wild > 0.0) { 1.0 + (flowers as f64 / 8.0 + wild).min(2.0) } else { 0.0 })
                * self.lab_hives()
                * self.nectar()
            } else {
                // Mushrooms want darkness: a roof within six cells, or night.
                let covered = (1..=6).any(|h| at([0, 0, h]).is_some_and(|v| v.is_solid() && !v.is_see_through()));
                if covered || !daylight { 1.0 } else { 0.0 }
            };
            if rate <= 0.0 {
                continue;
            }
            let owed = self.owed_growth(&key);
            let t = self.producers.entry(key).or_insert(0.0);
            *t += (STEP_S + owed) * rate;
            let period = if voxel.id == HIVE { 90.0 } else { 75.0 };
            if *t >= period {
                let fills = (*t / period).min(3.0) as u8;
                *t = 0.0;
                let next = crate::voxel::block::Voxel { state_data: (voxel.state_data + fills).min(3), ..voxel };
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

/// Minecraft-style tree from a sapling at `xyz`: a 4..=6 log trunk under a
/// crown of two 5×5 and two 3×3 leaf layers, corners trimmed (top layer
/// always, the rest at random). Waits while any cell is unloaded or the trunk
/// is blocked; leaves only fill air. Returns cells written.
pub(crate) fn grow_tree(
    chunks: &mut ChunkStreamer,
    pos: crate::voxel::chunk::ChunkPos,
    xyz: [u8; 3],
    salt: u64,
    leaf: u8,
) -> usize {
    use crate::{universe::vegetation::{BARK, FOLIAGE}, voxel::block::Voxel};
    let grid = chunks.grid;
    let height = 4 + (salt % 3) as i32;
    let at = |d: [i32; 3]| grid.offset(pos, xyz, d);
    let get = |(c, x): (crate::voxel::chunk::ChunkPos, [u8; 3])| {
        chunks.chunks.get(&c).map(|k| k.get(x[0] as usize, x[1] as usize, x[2] as usize))
    };
    let log = Voxel { id: BARK, orientation: 0, state_data: ((salt >> 8) & 7) as u8 };
    let leaves = Voxel { id: FOLIAGE, orientation: 0, state_data: leaf };
    let mut edits = Vec::new();
    for h in 0..height {
        let cell = at([0, 0, h]);
        if h > 0 && get(cell) != Some(Voxel::AIR) {
            return 0;
        }
        edits.push((cell.0, cell.1, log));
    }
    for h in height - 3..=height {
        let r: i32 = if h >= height - 1 { 1 } else { 2 };
        for a in -r..=r {
            for b in -r..=r {
                let corner = a.abs() == r && b.abs() == r;
                let coin = (salt >> (8 + ((h * 25 + (a + 2) * 5 + b + 2) as u64 % 48))) & 1 == 0;
                if (a, b) == (0, 0) && h < height || corner && (h == height || coin) {
                    continue;
                }
                let cell = at([a, b, h]);
                match get(cell) {
                    None => return 0,
                    Some(Voxel::AIR) => edits.push((cell.0, cell.1, leaves)),
                    Some(_) => {}
                }
            }
        }
    }
    chunks.edit_many(&edits).unwrap_or(0)
}

/// The full tree of lineage `id` from its sapling. Waits while a cell is
/// unloaded or more than a fifth of its wood is blocked.
pub(crate) fn grow_lineage(
    chunks: &mut ChunkStreamer,
    pos: crate::voxel::chunk::ChunkPos,
    xyz: [u8; 3],
    salt: u64,
    id: usize,
) -> usize {
    use crate::{universe::{arbor::{Part, Tree, ARBORS}, arbor_life, planet_context, vegetation::{BARK, FOLIAGE, VINE}}, voxel::block::Voxel};
    let seed = chunks.planet_seed;
    let kind = &ARBORS[id];
    let tree = Tree::new(kind, planet_context::get(seed).map_or(1.0, |c| planet_context::tree_height_factor(c.gravity_g)), salt);
    let leaf = arbor_life::leaves(id, seed)[0];
    let reach = tree.reach.ceil() as i32 + 1;
    let (mut wood, mut blocked) = (0, 0);
    // The sapling goes even where the middle of the tree is empty (an arch).
    let mut edits = vec![(pos, xyz, Voxel::AIR)];
    for h in 0..=tree.height.ceil() as i32 + 2 {
        for a in -reach..=reach {
            for b in -reach..=reach {
                let (id, state_data) = match tree.part(DVec3::new(f64::from(a), f64::from(h), f64::from(b))) {
                    Some(Part::Wood) => (BARK, kind.bark),
                    Some(Part::Leaf) => (FOLIAGE, leaf),
                    Some(Part::Pod) => (FOLIAGE, kind.leaves[1]),
                    Some(Part::Vine) => (VINE, leaf),
                    None => continue,
                };
                let (c, x) = chunks.grid.offset(pos, xyz, [a, b, h]);
                let Some(chunk) = chunks.chunks.get(&c) else { return 0 };
                let free = [a, b, h] == [0; 3] || chunk.get(x[0] as usize, x[1] as usize, x[2] as usize) == Voxel::AIR;
                wood += i32::from(id == BARK);
                if free {
                    edits.push((c, x, Voxel { id, orientation: 0, state_data }));
                } else {
                    blocked += i32::from(id == BARK);
                }
            }
        }
    }
    if blocked * 5 > wood {
        return 0;
    }
    chunks.edit_many(&edits).unwrap_or(0)
}

#[cfg(test)]
mod tree_tests {
    use super::{grow_lineage, grow_tree};
    use crate::{
        universe::vegetation::{BARK, FOLIAGE},
        voxel::{block::Voxel, chunk::ChunkData, streamer::ChunkStreamer},
    };
    use glam::DVec3;

    #[test]
    fn sapling_grows_a_trunk_and_crown_only_where_clear() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, xyz) = stream.grid.cell(DVec3::X * 1004.5);
        let grid = stream.grid;
        let mut chunks = vec![pos];
        for d in [[2, 2, 7], [-2, -2, 0], [2, -2, 7], [-2, 2, 0]] {
            chunks.push(grid.offset(pos, xyz, d).0);
        }
        stream.seed(chunks.iter().map(|p| (*p, ChunkData::empty())).collect::<Vec<_>>());
        let salt = 0x1234_5678_9abc;
        let height = 4 + (salt % 3) as i32;
        let at = |s: &ChunkStreamer, d: [i32; 3]| {
            let (c, x) = grid.offset(pos, xyz, d);
            s.chunks[&c].get(x[0] as usize, x[1] as usize, x[2] as usize)
        };
        assert!(grow_tree(&mut stream, pos, xyz, salt, 0) > 0);
        for h in 0..height {
            assert_eq!(at(&stream, [0, 0, h]).id, BARK, "trunk at {h}");
        }
        assert_eq!(at(&stream, [0, 0, height]).id, FOLIAGE, "leaf cap");
        assert_eq!(at(&stream, [1, 1, height]), Voxel::AIR, "top corners trimmed");
        assert_eq!(at(&stream, [-2, 0, height - 3]).id, FOLIAGE, "wide lower crown");

        stream.seed(chunks.iter().map(|p| (*p, ChunkData::empty())).collect::<Vec<_>>());
        let (c, x) = grid.offset(pos, xyz, [0, 0, 2]);
        let mut blocked = ChunkData::empty();
        blocked.set(x[0] as usize, x[1] as usize, x[2] as usize, Voxel::BASALT);
        stream.seed([(c, blocked)]);
        assert_eq!(grow_tree(&mut stream, pos, xyz, salt, 0), 0);
        assert_eq!(at(&stream, [0, 0, 0]), Voxel::AIR, "nothing written");
    }

    #[test]
    fn a_lineage_sapling_grows_its_own_tree() {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, xyz) = stream.grid.cell(DVec3::X * 1016.5);
        let grid = stream.grid;
        let mut near = std::collections::HashSet::new();
        for x in [-14, 0, 14] { for y in [-14, 0, 14] { for z in [0, 14, 28] { near.insert(grid.offset(pos, xyz, [x, y, z]).0); } } }
        let mut shapes = std::collections::HashSet::new();
        for id in [0, 6, 12, 30, 48, 66] {
            stream.seed(near.iter().map(|p| (*p, ChunkData::empty())).collect::<Vec<_>>());
            assert!(grow_lineage(&mut stream, pos, xyz, 77, id) > 30, "lineage {id}");
            let count = |want: u16| near.iter().map(|c| {
                let chunk = &stream.chunks[c];
                (0..32 * 32 * 32).filter(|i| chunk.get(i % 32, i / 32 % 32, i / 1024).id == want).count()
            }).sum::<usize>();
            let (wood, leaves) = (count(BARK), count(FOLIAGE));
            assert!(wood >= 8 && leaves >= 25, "lineage {id}: {wood} wood {leaves} leaves");
            shapes.insert((wood, leaves));
        }
        assert_eq!(shapes.len(), 6);
        // Nothing grows into unloaded ground.
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        stream.seed([(pos, ChunkData::empty())]);
        assert_eq!(grow_lineage(&mut stream, pos, xyz, 77, 1), 0);
    }
}
