//! v10 eruptions write their lava flows into the world through the chunk
//! streamer, so the changes are saved like player edits.
use super::Game;
use crate::{core::math::Vec3d, voxel::{block::Voxel, cubesphere::Grid, streamer::ChunkStreamer}};

const REACH_M: f64 = 160.0;

impl Game {
    /// Returns how many voxels the eruption near the player wrote.
    pub fn tick_eruption(&mut self, dt: f64, chunks: &mut ChunkStreamer) -> usize {
        self.eruption_clock += dt;
        if self.eruption_clock < 2.0 {
            return 0;
        }
        self.eruption_clock = 0.0;
        let seed = self.planet.seed;
        let radius = self.planet.radius_m;
        let day = self.environment.time_s / self.environment.day_period_s().max(1.0);
        let player = self.position();
        let Some(e) = crate::universe::tectonics::eruption(seed, player, radius, day) else {
            return 0;
        };
        let generator = &self.generator;
        let grid = Grid::new(radius);
        let edits: Vec<_> = crate::universe::tectonics::flow_cells(&e.volcano, e.progress, |d| {
            generator.surface_radius(Vec3d::new(d.x, d.y, d.z), radius)
        })
        .into_iter()
        .filter(|(p, _)| p.distance(player) < REACH_M)
        .map(|(p, id)| {
            let (pos, xyz) = grid.cell(p);
            (pos, xyz, Voxel { id, orientation: 0, state_data: 0 })
        })
        .collect();
        chunks.edit_many(&edits).unwrap_or(0)
    }
}
