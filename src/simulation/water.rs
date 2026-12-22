//! Living liquids. World liquid (`state_data` 0) is a spring that never runs
//! dry; what leaves it is flow: 1..=7 blocks from a spring, 8 while falling.
//! Flow looks for a drop up to four blocks away and dries when cut off.
//! Only cells next to an edit ever move, so untouched seas cost nothing.
use crate::voxel::{block::Voxel, chunk::ChunkPos, streamer::ChunkStreamer};
use glam::DVec3;
use std::collections::{HashMap, HashSet};

type CellKey = (ChunkPos, [u8; 3]);

const FALLING: u8 = 8;
const REACH: u8 = 7;
const DROP_SEARCH: u8 = 4;
/// Moves are batched: every batch writes the save once per chunk.
const STEP_S: f64 = 0.25;
const CELLS_PER_STEP: usize = 256;
const MAX_PENDING: usize = 4096;
const SIDES: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0]];

/// Seconds per block and blocks of reach lost per block, by viscosity.
fn nature(id: u16) -> (f64, u8) {
    match id {
        273 => (1.5, 2),
        276 => (1.0, 2),
        274 | 275 => (0.35, 1),
        271 | 277 => (0.2, 1),
        272 => (0.15, 1),
        _ => (0.25, 1),
    }
}

fn molten(id: u16) -> bool {
    matches!(id, 273 | 276)
}

fn distance(v: Voxel) -> u8 {
    if v.state_data >= FALLING { 0 } else { v.state_data }
}

/// Cells changed in this step, seen before they reach the chunks.
struct Scene<'a> {
    chunks: &'a ChunkStreamer,
    changed: HashMap<CellKey, Voxel>,
}

impl Scene<'_> {
    /// `None` outside loaded terrain: nothing flows there.
    // shortcut: flow stops at the edge of loaded chunks, resume it on load if players notice.
    fn get(&self, cell: CellKey) -> Option<Voxel> {
        self.changed.get(&cell).copied().or_else(|| {
            let [x, y, z] = cell.1.map(usize::from);
            self.chunks.chunks.get(&cell.0).map(|c| c.get(x, y, z))
        })
    }

    fn near(&self, cell: CellKey, d: [i32; 3]) -> CellKey {
        self.chunks.grid.offset(cell.0, cell.1, d)
    }

    fn enters(&self, cell: CellKey, id: u16, state: u8) -> bool {
        self.get(cell).is_some_and(|t| {
            t == Voxel::AIR
                || t.id == id && t.state_data != 0 && t.state_data != FALLING && (state == FALLING || state < t.state_data)
                || t.is_liquid() && molten(t.id) != molten(id)
        })
    }

    /// Open to flow of `id`, or already carrying it.
    fn passable(&self, cell: CellKey, id: u16) -> bool {
        self.enters(cell, id, FALLING) || self.get(cell).is_some_and(|t| t.id == id && t.state_data != 0)
    }

    /// Fire and water make stone; anything else simply takes the cell.
    fn pour(&mut self, cell: CellKey, id: u16, state: u8) {
        let meets = self.get(cell).is_some_and(|t| t.is_liquid() && t.id != id);
        let voxel = if meets { Voxel::BASALT } else { Voxel { id, orientation: 0, state_data: state } };
        self.changed.insert(cell, voxel);
    }

    /// State a flowing cell should have now, or `None` when it dries.
    fn settle(&self, cell: CellKey, id: u16, loss: u8) -> Option<u8> {
        let same = |c: CellKey| self.get(c).filter(|v| v.id == id);
        if same(self.near(cell, [0, 0, 1])).is_some() {
            return Some(FALLING);
        }
        let sides: Vec<Voxel> = SIDES.iter().filter_map(|d| same(self.near(cell, *d))).collect();
        let springs = sides.iter().filter(|v| v.state_data == 0).count();
        let floor = self.get(self.near(cell, [0, 0, -1]));
        if springs >= 2 && loss == 1 && floor.is_some_and(|f| f.is_solid() || f.id == id && f.state_data == 0) {
            return Some(0);
        }
        let next = sides.into_iter().map(distance).min()? + loss;
        (next <= REACH).then_some(next)
    }

    /// Blocks until flow going through `start` finds a drop.
    fn drop_distance(&self, start: CellKey, from: CellKey, id: u16) -> u8 {
        let mut seen = HashSet::from([start, from]);
        let mut ring = vec![start];
        for step in 0..=DROP_SEARCH {
            let mut next = Vec::new();
            for cell in ring {
                if self.passable(self.near(cell, [0, 0, -1]), id) {
                    return step;
                }
                for d in SIDES {
                    let side = self.near(cell, d);
                    if seen.insert(side) && self.passable(side, id) {
                        next.push(side);
                    }
                }
            }
            ring = next;
        }
        u8::MAX
    }

    fn step(&mut self, cell: CellKey) {
        let Some(mut here) = self.get(cell).filter(|v| v.is_liquid()) else { return };
        let (_, loss) = nature(here.id);
        if here.state_data != 0 {
            match self.settle(cell, here.id, loss) {
                Some(state) if state != here.state_data => {
                    here.state_data = state;
                    self.changed.insert(cell, here);
                }
                Some(_) => {}
                None => {
                    self.changed.insert(cell, Voxel::AIR);
                    return;
                }
            }
        }
        let below = self.near(cell, [0, 0, -1]);
        if self.enters(below, here.id, FALLING) {
            return self.pour(below, here.id, FALLING);
        }
        match self.get(below) {
            None => return,
            // Flow that lands on its own liquid is absorbed.
            Some(b) if b.id == here.id && here.state_data != 0 => return,
            Some(_) => {}
        }
        let next = distance(here) + loss;
        if next > REACH {
            return;
        }
        let open: Vec<(CellKey, u8)> = SIDES
            .iter()
            .map(|d| self.near(cell, *d))
            .filter(|s| self.passable(*s, here.id))
            // A lake's surface takes it in: rivers do not climb over themselves.
            .filter(|s| !self.get(self.near(*s, [0, 0, -1])).is_some_and(|b| b.id == here.id && b.state_data == 0))
            .map(|s| (s, self.drop_distance(s, cell, here.id)))
            .collect();
        let best = open.iter().map(|(_, d)| *d).min();
        for (side, _) in open.into_iter().filter(|(_, d)| Some(*d) == best) {
            if self.enters(side, here.id, next) {
                self.pour(side, here.id, next);
            }
        }
    }
}

#[derive(Default)]
pub struct Water {
    /// Cells waiting to move and the clock at which they do.
    pending: HashMap<CellKey, f64>,
    clock: f64,
    next: f64,
    /// Thin gravity pours slowly.
    pub gravity_g: f64,
}

impl Water {
    /// An edit at `cell` disturbs the liquid in and around it.
    pub fn wake(&mut self, chunks: &ChunkStreamer, cell: CellKey) {
        let scene = Scene { chunks, changed: HashMap::new() };
        let slow = (1.0 / self.gravity_g.max(0.05)).sqrt().clamp(0.6, 2.5);
        for d in [[0, 0, 0], [0, 0, 1], [0, 0, -1]].into_iter().chain(SIDES) {
            let at = scene.near(cell, d);
            if let Some(v) = scene.get(at).filter(|v| v.is_liquid()) {
                if self.pending.len() < MAX_PENDING {
                    self.pending.entry(at).or_insert(self.clock + nature(v.id).0 * slow);
                }
            }
        }
    }

    /// Returns how many blocks changed.
    pub fn tick(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.clock += dt;
        if self.pending.is_empty() || self.clock < self.next {
            return 0;
        }
        self.next = self.clock + STEP_S;
        let mut due: Vec<(f64, CellKey)> =
            self.pending.iter().filter(|(_, at)| **at <= self.clock).map(|(c, at)| (*at, *c)).collect();
        due.sort_by(|a, b| a.0.total_cmp(&b.0));
        due.truncate(CELLS_PER_STEP);
        let mut scene = Scene { chunks, changed: HashMap::new() };
        for (_, cell) in &due {
            self.pending.remove(cell);
            scene.step(*cell);
        }
        let edits: Vec<_> = scene.changed.into_iter().map(|((pos, xyz), v)| (pos, xyz, v)).collect();
        if edits.is_empty() {
            return 0;
        }
        match chunks.edit_many(&edits) {
            Ok(written) => {
                // `updates` only samples large batches, so wake them all here.
                for (pos, xyz, _) in &edits {
                    self.wake(chunks, (*pos, *xyz));
                }
                written
            }
            Err(error) => {
                eprintln!("Flow not saved: {error}");
                0
            }
        }
    }
}

/// Direction flowing liquid drags a body at `p`; zero in still liquid.
pub fn drag(chunks: &ChunkStreamer, p: DVec3) -> DVec3 {
    let cell = chunks.grid.cell(p);
    let scene = Scene { chunks, changed: HashMap::new() };
    let Some(here) = scene.get(cell).filter(|v| v.is_liquid() && v.state_data != 0) else {
        return DVec3::ZERO;
    };
    let center = |c: CellKey| chunks.grid.chunk_point(c.0, f64::from(c.1[0]) + 0.5, f64::from(c.1[1]) + 0.5, f64::from(c.1[2]) + 0.5);
    SIDES
        .iter()
        .map(|d| scene.near(cell, *d))
        .map(|side| {
            let slope = match scene.get(side) {
                Some(v) if v.id == here.id => f64::from(distance(v)) - f64::from(distance(here)),
                Some(v) if v == Voxel::AIR => 1.0,
                _ => 0.0,
            };
            (center(side) - center(cell)) * slope
        })
        .sum::<DVec3>()
        .normalize_or_zero()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::chunk::ChunkData;

    const WATER: Voxel = Voxel { id: 270, orientation: 0, state_data: 0 };

    /// A floor at z = 4 in one loaded chunk.
    fn world() -> (ChunkStreamer, ChunkPos) {
        let mut stream = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, _) = stream.grid.cell(DVec3::X * 1000.5);
        let mut chunk = ChunkData::empty();
        for a in 0..32 {
            for b in 0..32 {
                for z in 0..=4 {
                    chunk.set(a, b, z, Voxel::BASALT);
                }
            }
        }
        stream.seed([(pos, chunk)]);
        (stream, pos)
    }

    fn run(water: &mut Water, stream: &mut ChunkStreamer) {
        for _ in 0..600 {
            for cell in std::mem::take(&mut stream.updates) {
                water.wake(stream, cell);
            }
            water.tick(0.1, stream);
        }
        assert!(water.pending.is_empty(), "the flow must come to rest");
    }

    fn wet(stream: &ChunkStreamer, pos: ChunkPos) -> usize {
        stream.chunks[&pos].voxels().iter().filter(|v| v.is_liquid()).count()
    }

    #[test]
    fn a_spring_spreads_seven_blocks_and_dries_when_removed() {
        let (mut stream, pos) = world();
        let mut water = Water { gravity_g: 1.0, ..Default::default() };
        stream.edit(pos, [16, 16, 5], WATER).unwrap();
        run(&mut water, &mut stream);
        let get = |s: &ChunkStreamer, x| s.chunks[&pos].get(x, 16, 5);
        assert_eq!(get(&stream, 23).state_data, 7);
        assert_eq!(get(&stream, 24), Voxel::AIR);
        assert_eq!(wet(&stream, pos), 113, "a full diamond of radius 7");
        assert!(drag(&stream, stream.grid.chunk_point(pos, 18.5, 16.5, 5.5)).length() > 0.9);
        stream.edit(pos, [16, 16, 5], Voxel::AIR).unwrap();
        run(&mut water, &mut stream);
        assert_eq!(wet(&stream, pos), 0);
    }

    #[test]
    fn flow_heads_for_the_nearest_drop() {
        let (mut stream, pos) = world();
        let mut water = Water { gravity_g: 1.0, ..Default::default() };
        for z in 1..=4 {
            stream.edit(pos, [19, 16, z], Voxel::AIR).unwrap();
        }
        stream.edit(pos, [16, 16, 5], WATER).unwrap();
        run(&mut water, &mut stream);
        let c = &stream.chunks[&pos];
        assert!(c.get(19, 16, 1).is_liquid(), "the shaft catches it");
        assert_eq!(c.get(13, 16, 5), Voxel::AIR, "nothing goes the other way");
    }

    #[test]
    fn a_breached_lake_floods_the_pit_and_keeps_its_own_water() {
        let (mut stream, pos) = world();
        let mut water = Water { gravity_g: 1.0, ..Default::default() };
        for a in 4..10 {
            for b in 4..10 {
                stream.edit(pos, [a, b, 4], WATER).unwrap();
            }
        }
        run(&mut water, &mut stream);
        assert_eq!(wet(&stream, pos), 36, "a contained lake is at rest");
        for a in 10..13 {
            for b in 6..8 {
                stream.edit(pos, [a, b, 4], Voxel::AIR).unwrap();
            }
        }
        run(&mut water, &mut stream);
        assert_eq!(wet(&stream, pos), 42);
        assert!(stream.chunks[&pos].get(12, 6, 4).is_liquid());
    }

    #[test]
    fn lava_reached_by_water_turns_to_stone() {
        let (mut stream, pos) = world();
        let mut water = Water { gravity_g: 1.0, ..Default::default() };
        stream.edit(pos, [18, 16, 4], Voxel { id: 273, orientation: 0, state_data: 0 }).unwrap();
        stream.edit(pos, [16, 16, 5], WATER).unwrap();
        run(&mut water, &mut stream);
        assert_eq!(stream.chunks[&pos].get(18, 16, 4), Voxel::BASALT);
    }
}
