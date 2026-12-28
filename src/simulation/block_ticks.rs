//! World updates over time: a queue of cells reacting to nearby edits and a
//! slow random tick for loaded chunks near the player (growth and spreading).
use crate::{
    crafting::{family_of, Family},
    voxel::{
        block::Voxel,
        chunk::{ChunkPos, CHUNK_SIZE},
        streamer::ChunkStreamer,
    },
};
use glam::DVec3;
use std::collections::{HashSet, VecDeque};

type CellKey = (ChunkPos, [u8; 3]);

const UPDATES_PER_FRAME: usize = 32;
const FALL_SEARCH: usize = 64;
const RANDOM_TICK_S: f64 = 0.25;
const RANDOM_TICKS_PER_CHUNK: usize = 3;
const RANDOM_TICK_REACH_M: f64 = 96.0;
pub const MOSS: u16 = 133;
/// Surface columns sampled per chunk and random tick for grass growth.
const GRASS_COLUMNS_PER_CHUNK: usize = 8;
/// Neighbours a bare soil block checks for turf each time it is sampled.
const GRASS_TRIES: usize = 9;
/// Cap on blocks turned per random tick (each one remeshes a chunk).
const GRASS_CHANGES_PER_TICK: usize = 6;

pub fn is_loose(voxel: Voxel) -> bool {
    voxel.is_solid() && family_of(voxel.id) == Some(Family::Sediment)
}

fn get(chunks: &ChunkStreamer, (pos, xyz): CellKey) -> Option<Voxel> {
    chunks
        .chunks
        .get(&pos)
        .map(|c| c.get(xyz[0] as usize, xyz[1] as usize, xyz[2] as usize))
}

pub struct BlockTicks {
    queue: VecDeque<CellKey>,
    queued: HashSet<CellKey>,
    timer: f64,
    rng: u64,
    /// Off on worlds with almost no gravity.
    pub loose_falls: bool,
    /// Another player's machine runs grass and leaves around here.
    pub follows: bool,
}

impl Default for BlockTicks {
    fn default() -> Self {
        Self {
            queue: VecDeque::new(),
            queued: HashSet::new(),
            timer: 0.0,
            rng: 0x9e37_79b9_7f4a_7c15,
            loose_falls: true,
            follows: false,
        }
    }
}

impl BlockTicks {
    fn random(&mut self) -> u64 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        self.rng
    }

    fn enqueue(&mut self, cell: CellKey) {
        if self.queued.insert(cell) {
            self.queue.push_back(cell);
        }
    }

    /// Returns how many blocks changed, so the caller can refresh meshes.
    pub fn tick(&mut self, dt: f64, chunks: &mut ChunkStreamer, player: DVec3) -> usize {
        let grid = chunks.grid;
        for (pos, xyz) in std::mem::take(&mut chunks.updates) {
            self.enqueue((pos, xyz));
            self.enqueue(grid.offset(pos, xyz, [0, 0, 1]));
            self.enqueue(grid.offset(pos, xyz, [0, 0, -1]));
        }
        let mut changed = 0;
        for _ in 0..UPDATES_PER_FRAME {
            let Some(cell) = self.queue.pop_front() else {
                break;
            };
            self.queued.remove(&cell);
            changed += usize::from(self.loose_falls && fall(chunks, cell));
            changed += usize::from(smother(chunks, cell));
            changed += super::signal::update(chunks, cell);
        }
        self.timer += dt;
        if self.timer >= RANDOM_TICK_S {
            self.timer = 0.0;
            if !self.follows {
                changed += self.random_ticks(chunks, player);
            }
        }
        changed
    }

    fn random_ticks(&mut self, chunks: &mut ChunkStreamer, player: DVec3) -> usize {
        let grid = chunks.grid;
        let near: Vec<ChunkPos> = chunks
            .chunks
            .keys()
            .copied()
            .filter(|p| grid.chunk_center(*p).distance(player) < RANDOM_TICK_REACH_M)
            .collect();
        let mut changed = 0;
        let mut grown = 0;
        for &pos in &near {
            for _ in 0..GRASS_COLUMNS_PER_CHUNK {
                if grown >= GRASS_CHANGES_PER_TICK {
                    break;
                }
                let r = self.random();
                grown += usize::from(self.grow_grass(chunks, pos, r));
            }
        }
        changed += grown;
        for pos in near {
            for _ in 0..RANDOM_TICKS_PER_CHUNK {
                let r = self.random();
                let size = CHUNK_SIZE as u64;
                let xyz = [r % size, (r >> 8) % size, (r >> 16) % size].map(|v| v as u8);
                if get(chunks, (pos, xyz)).is_some_and(|v| v.id == MOSS) && (r >> 24) % 16 == 0 {
                    let side = [[1, 0], [-1, 0], [0, 1], [0, -1]][((r >> 32) % 4) as usize];
                    let step = ((r >> 40) % 3) as i32 - 1;
                    changed +=
                        usize::from(spread_moss(chunks, (pos, xyz), [side[0], side[1], step]));
                }
            }
        }
        changed
    }
}

impl BlockTicks {
    /// Topmost exposed block of a random column: bare soil next to turf
    /// (up to three blocks higher or one lower) becomes that turf, in light.
    fn grow_grass(&mut self, chunks: &mut ChunkStreamer, pos: ChunkPos, r: u64) -> bool {
        let Some(chunk) = chunks.chunks.get(&pos) else {
            return false;
        };
        let (x, y) = ((r % CHUNK_SIZE as u64) as usize, ((r >> 8) % CHUNK_SIZE as u64) as usize);
        let Some(z) = (0..CHUNK_SIZE - 1)
            .rev()
            .find(|&z| chunk.get(x, y, z).is_solid() && !chunk.get(x, y, z + 1).is_solid())
        else {
            return false;
        };
        let soil = chunk.get(x, y, z);
        if !soil.is_cube() || !super::turf::is_soil(soil.id) || chunk.get(x, y, z + 1).is_liquid() {
            return false;
        }
        let grid = chunks.grid;
        let cell = (pos, [x as u8, y as u8, z as u8]);
        if !lit(chunks, cell) {
            return false;
        }
        for _ in 0..GRASS_TRIES {
            let n = self.random();
            let d = [(n % 3) as i32 - 1, ((n >> 4) % 3) as i32 - 1, ((n >> 8) % 5) as i32 - 1];
            if d == [0, 0, 0] {
                continue;
            }
            let neighbor = grid.offset(cell.0, cell.1, d);
            if let Some(grass) = get(chunks, neighbor).filter(|v| super::turf::is_grass(v.id)) {
                let turf = Voxel { id: grass.id, ..soil };
                return matches!(chunks.edit(cell.0, cell.1, turf), Ok(true));
            }
        }
        false
    }
}

/// Open sky above, or a lamp within four blocks.
fn lit(chunks: &ChunkStreamer, cell: CellKey) -> bool {
    let at = |d| get(chunks, chunks.grid.offset(cell.0, cell.1, d));
    let sky = (1..=32).all(|up| !at([0, 0, up]).is_some_and(|v| v.is_cube() && !v.is_see_through()));
    sky || (-4..=4).any(|x| (-4..=4).any(|y| (0..=4).any(|z| at([x, y, z]).is_some_and(|v| v.emission() >= 9))))
}

/// Turf under a full block dies back to its soil.
fn smother(chunks: &mut ChunkStreamer, cell: CellKey) -> bool {
    let Some(grass) = get(chunks, cell).filter(|v| super::turf::is_grass(v.id)) else {
        return false;
    };
    let above = chunks.grid.offset(cell.0, cell.1, [0, 0, 1]);
    if !get(chunks, above).is_some_and(|v| v.is_cube() && !v.is_see_through()) {
        return false;
    }
    let soil = Voxel { id: super::turf::soil_of(grass.id), ..grass };
    matches!(chunks.edit(cell.0, cell.1, soil), Ok(true))
}

/// A loose block with open space below drops to the first support at once.
fn fall(chunks: &mut ChunkStreamer, cell: CellKey) -> bool {
    let Some(voxel) = get(chunks, cell).filter(|v| is_loose(*v)) else {
        return false;
    };
    let grid = chunks.grid;
    let mut landing = None;
    let mut at = cell;
    for _ in 0..FALL_SEARCH {
        let below = grid.offset(at.0, at.1, [0, 0, -1]);
        match get(chunks, below) {
            Some(v) if !v.is_solid() => {
                landing = Some(below);
                at = below;
            }
            Some(_) => break,
            // Never settle in terrain that has not streamed in yet.
            None => return false,
        }
    }
    let Some(target) = landing else {
        return false;
    };
    // Land first: if the save write fails the block stays where it was
    // instead of being erased from the source and never written below.
    matches!(chunks.edit(target.0, target.1, voxel), Ok(true))
        && matches!(chunks.edit(cell.0, cell.1, Voxel::AIR), Ok(true))
}

fn spread_moss(chunks: &mut ChunkStreamer, from: CellKey, d: [i32; 3]) -> bool {
    let grid = chunks.grid;
    let target = grid.offset(from.0, from.1, d);
    let above = grid.offset(target.0, target.1, [0, 0, 1]);
    let suitable = get(chunks, target).is_some_and(|v| {
        v.is_solid() && matches!(family_of(v.id), Some(Family::Rock | Family::Sediment))
    });
    if !suitable || get(chunks, above) != Some(Voxel::AIR) {
        return false;
    }
    let moss = Voxel {
        id: MOSS,
        orientation: 0,
        state_data: 0,
    };
    matches!(chunks.edit(target.0, target.1, moss), Ok(true))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::chunk::ChunkData;

    const SEDIMENT: Voxel = Voxel {
        id: 26,
        orientation: 0,
        state_data: 0,
    };

    fn world() -> (ChunkStreamer, ChunkPos) {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        let mut chunk = ChunkData::empty();
        for a in 0..32 {
            for b in 0..32 {
                chunk.set(a, b, 2, Voxel::BASALT);
            }
        }
        stream.seed([(pos, chunk)]);
        (stream, pos)
    }

    fn at(stream: &ChunkStreamer, pos: ChunkPos, z: usize) -> Voxel {
        stream.chunks[&pos].get(5, 5, z)
    }

    fn run(ticks: &mut BlockTicks, stream: &mut ChunkStreamer) {
        for _ in 0..8 {
            ticks.tick(0.01, stream, DVec3::X * 1000.0);
        }
    }

    #[test]
    fn a_stack_of_sediment_collapses_when_its_support_is_mined() {
        let (mut stream, pos) = world();
        for z in 3..6 {
            stream.edit(pos, [5, 5, z], SEDIMENT).unwrap();
        }
        stream.edit(pos, [5, 5, 3], Voxel::AIR).unwrap();
        let mut ticks = BlockTicks::default();
        run(&mut ticks, &mut stream);
        assert_eq!(at(&stream, pos, 3), SEDIMENT);
        assert_eq!(at(&stream, pos, 4), SEDIMENT);
        assert_eq!(at(&stream, pos, 5), Voxel::AIR);
    }

    #[test]
    fn rock_stays_in_the_air_and_untouched_sediment_never_moves() {
        let (mut stream, pos) = world();
        stream.edit(pos, [5, 5, 10], Voxel::BASALT).unwrap();
        let mut chunk = (*stream.chunks[&pos]).clone();
        chunk.set(8, 8, 12, SEDIMENT);
        stream.seed([(pos, chunk)]);
        let mut ticks = BlockTicks::default();
        run(&mut ticks, &mut stream);
        assert_eq!(at(&stream, pos, 10), Voxel::BASALT);
        assert_eq!(stream.chunks[&pos].get(8, 8, 12), SEDIMENT);
    }

    #[test]
    fn blocks_do_not_fall_into_unloaded_terrain() {
        let (mut stream, pos) = world();
        let mut chunk = ChunkData::empty();
        chunk.set(5, 5, 1, SEDIMENT);
        stream.seed([(pos, chunk)]);
        stream.edit(pos, [5, 5, 1], SEDIMENT).unwrap();
        let mut ticks = BlockTicks::default();
        run(&mut ticks, &mut stream);
        assert_eq!(at(&stream, pos, 1), SEDIMENT);
    }

    #[test]
    fn grass_spreads_onto_bare_soil_and_dies_under_a_block() {
        let (mut stream, pos) = world();
        let soil = Voxel { id: crate::simulation::turf::LOAM, orientation: 0, state_data: 0 };
        let grass = Voxel { id: 28, orientation: 0, state_data: 0 };
        for a in 0..32 {
            for b in 0..32 {
                stream.edit(pos, [a, b, 3], soil).unwrap();
            }
        }
        stream.edit(pos, [5, 5, 3], grass).unwrap();
        let mut ticks = BlockTicks::default();
        let mut grassy = 0;
        for _ in 0..4000 {
            ticks.timer = RANDOM_TICK_S;
            ticks.tick(0.0, &mut stream, DVec3::X * 1000.0);
            grassy = (0..32).flat_map(|a| (0..32).map(move |b| (a, b))).filter(|&(a, b)| stream.chunks[&pos].get(a, b, 3).id == 28).count();
            if grassy > 20 {
                break;
            }
        }
        assert!(grassy > 20, "grass only reached {grassy} blocks");
        stream.edit(pos, [5, 5, 4], Voxel::BASALT).unwrap();
        run(&mut ticks, &mut stream);
        assert_eq!(at(&stream, pos, 3).id, crate::simulation::turf::soil_of(28));
    }

    #[test]
    fn grass_needs_sky_or_a_lamp() {
        let (mut stream, pos) = world();
        let cell = (pos, [5, 5, 2]);
        assert!(lit(&stream, cell));
        stream.edit(pos, [5, 5, 12], Voxel::BASALT).unwrap();
        assert!(!lit(&stream, cell));
        stream.edit(pos, [7, 5, 3], Voxel { id: crate::voxel::block::LAMP_ID, orientation: 0, state_data: 0 }).unwrap();
        assert!(lit(&stream, cell));
    }

    #[test]
    fn moss_spreads_only_onto_exposed_rock() {
        let (mut stream, pos) = world();
        let moss = Voxel {
            id: MOSS,
            orientation: 0,
            state_data: 0,
        };
        stream.edit(pos, [5, 5, 2], moss).unwrap();
        assert!(spread_moss(&mut stream, (pos, [5, 5, 2]), [1, 0, 0]));
        assert_eq!(stream.chunks[&pos].get(6, 5, 2), moss);
        stream.edit(pos, [4, 5, 3], Voxel::BASALT).unwrap();
        assert!(!spread_moss(&mut stream, (pos, [5, 5, 2]), [-1, 0, 0]));
    }
}
