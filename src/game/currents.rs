//! Currents: rivers and spilled liquid carry swimmers and floating items, and
//! Vesper names each new body of water.
use super::*;
use crate::universe::hydrology;

const SPILL_M_S: f64 = 1.4;

impl Game {
    /// Velocity the liquid at `p` gives a floating body.
    pub(super) fn current_at(&self, p: DVec3, chunks: &ChunkStreamer) -> DVec3 {
        let voxel = chunks.voxel_at(p, &self.generator, self.planet.radius_m);
        if !voxel.is_liquid() {
            return DVec3::ZERO;
        }
        if voxel.state_data != 0 {
            return crate::simulation::water::drag(chunks, p) * SPILL_M_S;
        }
        hydrology::stream_at(&self.generator, self.planet.radius_m, p).map_or(DVec3::ZERO, |s| s.velocity)
    }

    pub(super) fn tick_currents(&mut self, dt: f64, chunks: &ChunkStreamer) {
        for i in 0..self.drops.items.len() {
            let at = self.drops.items[i].position;
            if at.distance(self.astronaut) > 48.0 {
                continue;
            }
            let push = self.current_at(at, chunks) * dt;
            if push == DVec3::ZERO || chunks.voxel_at(at + push, &self.generator, self.planet.radius_m).is_solid() {
                continue;
            }
            self.drops.items[i].position += push;
            self.drops.items[i].settled = false;
        }
        if !self.swimming {
            return;
        }
        let Some(name) = hydrology::stream_at(&self.generator, self.planet.radius_m, self.astronaut).map(|s| s.name()) else {
            return;
        };
        if !self.waters_named.contains(&name) {
            self.vesper.announce("water_named", crate::vesper::Mood::Info, format!("{name}."));
            self.waters_named.push(name);
        }
    }
}
