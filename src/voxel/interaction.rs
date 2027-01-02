use super::{
    block::Voxel, chunk::ChunkPos, cubesphere::Grid, ship_grid::ShipGrid, streamer::ChunkStreamer,
};
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Cell {
    pub chunk: ChunkPos,
    pub xyz: [u8; 3],
}

impl Cell {
    pub fn at(grid: Grid, position: DVec3) -> Self {
        let (chunk, xyz) = grid.cell(position);
        Self { chunk, xyz }
    }

    pub fn center(self, grid: Grid) -> DVec3 {
        let [x, y, z] = self.xyz.map(|v| f64::from(v) + 0.5);
        grid.chunk_point(self.chunk, x, y, z)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub cell: Cell,
    pub previous_air: Option<Cell>,
    pub block: Voxel,
}

/// Fixed-step ray query over loaded chunks only. A true grid DDA would avoid
/// duplicate samples. Unknown chunks stop the ray: unloaded space must never
/// allow mining or building through an unseen wall.
pub fn raycast(origin: DVec3, direction: DVec3, chunks: &ChunkStreamer, max_m: f64) -> Option<Hit> {
    if !origin.is_finite()
        || !direction.is_finite()
        || !max_m.is_finite()
        || max_m < 0.0
        || direction.length_squared() < 1e-12
    {
        return None;
    }
    let direction = direction.normalize();
    let mut previous_air = None;
    for step in 0..=((max_m.min(256.0) / 0.025) as usize) {
        let point = origin + direction * step as f64 * 0.025;
        let cell = Cell::at(chunks.grid, point);
        let block = chunks.chunks.get(&cell.chunk).map(|c| {
            c.get(
                cell.xyz[0] as usize,
                cell.xyz[1] as usize,
                cell.xyz[2] as usize,
            )
        })?;
        let p = chunks.grid.locate(point);
        if block.contains([p.a.fract(), p.b.fract(), p.r.fract()], |dx, dy| {
            let (pos, c) = chunks.grid.offset(cell.chunk, cell.xyz, [dx, dy, 0]);
            chunks.chunks.get(&pos).is_some_and(|chunk| {
                let n = chunk.get(c[0] as usize, c[1] as usize, c[2] as usize);
                n.accepts_rail()
            })
        }) {
            return Some(Hit {
                cell,
                previous_air,
                block,
            });
        }
        previous_air = (!block.is_solid()).then_some(cell);
    }
    None
}

/// A ray hit against the mothership hull (grid-local coordinates).
#[derive(Clone, Copy, Debug)]
pub struct HullHit {
    pub cell: [i64; 3],
    pub previous_air: Option<[i64; 3]>,
    pub block: Voxel,
}

/// Fixed-step ray query over the mothership grid, mirroring [`raycast`] but
/// in the hull-local frame. Cells outside the grid bounds are treated as
/// air. `origin_local`/`direction_local` must already be expressed in the
/// frame `grid.frame` (see `ShipGrid::to_local`).
pub fn hull_raycast(
    grid: &ShipGrid,
    origin_local: DVec3,
    direction_local: DVec3,
    max_m: f64,
) -> Option<HullHit> {
    if direction_local.length_squared() < 1e-12 {
        return None;
    }
    let direction = direction_local.normalize();
    let mut last = None;
    let mut previous_air = None;
    for step in 0..=((max_m / 0.1) as usize) {
        let sample = origin_local + direction * step as f64 * 0.1;
        let Some(cell) = grid.cell_at(sample) else {
            // Outside the hull: the ray can leave the shell.
            continue;
        };
        if last == Some(cell) {
            continue;
        }
        last = Some(cell);
        let block = grid.cells.get(&cell).copied().unwrap_or(Voxel::AIR);
        if block.is_solid() {
            return Some(HullHit {
                cell,
                previous_air,
                block,
            });
        }
        previous_air = Some(cell);
    }
    None
}

pub fn hardness_seconds(id: u16) -> f64 {
    match id {
        _ if crate::compendium::in_range(id) => crate::compendium::hardness(id),
        2 | 3 => 2.5,
        1 | 20 => 1.5,
        15 => 0.2,
        10 | 18 => 0.6,
        // Catalog biome surfaces mine at their structural class rate.
        _ => crate::universe::biome::Biome::from_surface_id(id)
            .map_or(0.9, |biome| biome.class().mining_seconds()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::chunk::ChunkData;
    #[test]
    fn aim_passes_through_missing_fence_rails_and_above_slabs() {
        for (block, y, z, expected_x) in [
            (
                Voxel {
                    id: super::super::block::FENCE,
                    ..Voxel::AIR
                },
                5.1,
                5.6,
                8,
            ),
            (
                Voxel {
                    id: super::super::block::FENCE,
                    ..Voxel::AIR
                },
                5.5,
                5.6,
                6,
            ),
            (Voxel::BASALT.with_quarters(2), 5.5, 5.8, 8),
            (Voxel::BASALT.with_quarters(2), 5.5, 5.2, 6),
        ] {
            let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
            let (pos, _) = chunks.grid.cell(DVec3::X * 1000.5);
            let mut chunk = ChunkData::empty();
            chunk.set(6, 5, 5, block);
            chunk.set(8, 5, 5, Voxel::BASALT);
            chunks.seed([(pos, chunk)]);
            let start = chunks.grid.chunk_point(pos, 5.1, y, z);
            let end = chunks.grid.chunk_point(pos, 9.5, y, z);
            let hit = raycast(start, end - start, &chunks, 8.0).unwrap();
            assert_eq!(hit.cell.xyz[0], expected_x);
        }
    }
    #[test]
    fn ray_reports_solid_and_adjacent_empty_cell() {
        let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, xyz) = chunks.grid.cell(DVec3::X * 1002.5);
        let mut chunk = ChunkData::empty();
        chunk.set(
            xyz[0] as usize,
            xyz[1] as usize,
            xyz[2] as usize,
            Voxel::BASALT,
        );
        chunks.seed([(pos, chunk)]);
        let hit = raycast(DVec3::X * 1000.25, DVec3::X, &chunks, 4.0).unwrap();
        assert_eq!(hit.cell.xyz, xyz);
        assert_eq!(hit.previous_air.unwrap().xyz[2], xyz[2] - 1);
    }

    #[test]
    fn ray_does_not_reach_a_loaded_block_through_unknown_chunks() {
        let mut chunks = ChunkStreamer::new(1, 2, 1000.0, None);
        let (pos, xyz) = chunks.grid.cell(DVec3::X * 1040.5);
        let mut chunk = ChunkData::empty();
        chunk.set(
            xyz[0] as usize,
            xyz[1] as usize,
            xyz[2] as usize,
            Voxel::BASALT,
        );
        chunks.seed([(pos, chunk)]);
        assert!(raycast(DVec3::X * 1000.5, DVec3::X, &chunks, 45.0).is_none());
    }

    #[test]
    fn hull_raycast_hits_shell_from_cabin() {
        use crate::voxel::ship_grid::ShipGrid;
        let grid = ShipGrid::docked_hull(DVec3::ZERO, (DVec3::X, DVec3::Y, DVec3::Z));
        let origin = DVec3::new(0.0, 0.0, 0.0);
        let hit = hull_raycast(&grid, origin, DVec3::new(1.0, 0.0, 0.0), 20.0).expect("shell hit");
        // A central corridor: the first solid along +X is its wall.
        assert_eq!(hit.cell, [3, 0, 0]);
        assert!(hit.previous_air.is_some());
        // z=0 is now a structural steel rib, not a titanium panel.
        assert_eq!(hit.block, Voxel::STEEL);
        let panel = hull_raycast(&grid, DVec3::new(0.0, 0.0, 1.5), DVec3::X, 20.0)
            .expect("adjacent panel hit");
        assert_eq!(panel.cell, [3, 0, 1]);
        assert_eq!(panel.block, Voxel::TITANIUM_PLATE);

        // Directly at an empty cell: the next solid along +X is the shell.
        let hx = 3_i64;
        let direct = hull_raycast(&grid, origin, DVec3::new(1.0, 0.0, 0.0), hx as f64 * 1.0)
            .map(|hit| hit.cell)
            .unwrap_or([0, 0, 0]);
        assert_eq!(direct, [hx, 0, 0]);

        // A hole punched in the shell: the ray passes through to nothing.
        let mut grid = grid;
        grid.set_cell([hx, 0, 0], Voxel::AIR);
        assert!(hull_raycast(&grid, origin, DVec3::new(1.0, 0.0, 0.0), 3.5).is_none());
    }

    #[test]
    fn catalog_biomes_mine_at_class_rates() {
        // Legacy anchors keep their historical timings…
        assert_eq!(hardness_seconds(10), 0.6);
        assert_eq!(hardness_seconds(12), 1.1); // Ermos Temperados
                                               // …while new ids mine at their class rate: metallic 2.3, cryo 0.45.
        assert_eq!(hardness_seconds(40), 2.3); // Desertos de Poeira Magnética
        assert_eq!(hardness_seconds(70), 0.45); // Glaciares de Nitrogênio
        assert_eq!(hardness_seconds(u16::MAX), 0.9); // unknown fallback
    }
}
