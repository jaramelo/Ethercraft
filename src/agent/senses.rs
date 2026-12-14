//! Voxel queries for agents: block lookups, neighbours and the nearest
//! block that yields what is wanted.
use super::planner::Want;
use crate::voxel::{block::Voxel, chunk::CHUNK_SIZE, interaction::Cell, streamer::ChunkStreamer};
use glam::DVec3;

pub fn block(chunks: &ChunkStreamer, cell: Cell) -> Option<Voxel> {
    chunks.chunks.get(&cell.chunk).map(|c| c.get(cell.xyz[0] as usize, cell.xyz[1] as usize, cell.xyz[2] as usize))
}

pub fn offset(chunks: &ChunkStreamer, cell: Cell, d: [i32; 3]) -> Cell {
    let (chunk, xyz) = chunks.grid.offset(cell.chunk, cell.xyz, d);
    Cell { chunk, xyz }
}

const FACES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

/// Some face neighbour lets the agent stand or see (not solid).
pub fn exposed(chunks: &ChunkStreamer, cell: Cell) -> bool {
    FACES.iter().any(|d| block(chunks, offset(chunks, cell, *d)).is_some_and(|v| !v.blocks_movement()))
}

/// Block ids whose loot (with `held`) satisfies `want`.
pub fn source_table(want: &Want, held: Option<crate::tools::Tool>) -> Vec<bool> {
    (0..4096u16)
        .map(|id| id != 0 && !crate::tools::is_station(id) && crate::tools::loot(id, held).is_some_and(|item| want.accepts(item)))
        .collect()
}

/// Nearest source block within `radius_m` horizontally and a few metres
/// up or down; exposed blocks are strongly preferred (no tunnelling).
/// `shallow`: only exposed blocks no deeper than knee height (surface
/// quarrying, no pits).
pub fn nearest_source(chunks: &ChunkStreamer, feet: DVec3, table: &[bool], radius_m: f64, shallow: bool, skip: &dyn Fn(Cell) -> bool) -> Option<(Cell, Voxel)> {
    let up = feet.normalize_or_zero();
    let half = CHUNK_SIZE as f64 / 2.0;
    let mut best: Option<(f64, Cell, Voxel)> = None;
    for (pos, data) in &chunks.chunks {
        let middle = chunks.grid.chunk_point(*pos, half, half, half);
        if middle.distance(feet) > radius_m + half * 1.8 {
            continue;
        }
        for x in 0..CHUNK_SIZE {
            for y in 0..CHUNK_SIZE {
                for z in 0..CHUNK_SIZE {
                    let v = data.get(x, y, z);
                    if !table.get(v.id as usize).copied().unwrap_or(false) || !v.is_solid() {
                        continue;
                    }
                    let cell = Cell { chunk: *pos, xyz: [x as u8, y as u8, z as u8] };
                    let center = cell.center(chunks.grid);
                    let delta = center - feet;
                    let rise = delta.dot(up);
                    let flat = (delta - up * rise).length();
                    let floor = if shallow { -1.2 } else { -5.0 };
                    // Never the block underfoot: digging straight down traps.
                    let underfoot = flat < 1.0 && rise < 0.0;
                    if flat > radius_m || rise < floor || rise > 4.0 || underfoot {
                        continue;
                    }
                    let mut score = flat + rise.abs() * 1.5;
                    if best.as_ref().is_some_and(|b| b.0 <= score) {
                        continue;
                    }
                    if !exposed(chunks, cell) {
                        if shallow {
                            continue;
                        }
                        score += 8.0;
                        if best.as_ref().is_some_and(|b| b.0 <= score) {
                            continue;
                        }
                    }
                    if skip(cell) {
                        continue;
                    }
                    best = Some((score, cell, v));
                }
            }
        }
    }
    best.map(|(_, c, v)| (c, v))
}

/// Horizontal (tangent-plane) distance between two points.
pub fn flat_distance(a: DVec3, b: DVec3) -> f64 {
    let up = a.normalize_or_zero();
    let d = b - a;
    (d - up * d.dot(up)).length()
}
