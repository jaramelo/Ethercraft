//! Spawn seed row: the three chunks the world starts from.

use crate::{
    core::math::Vec3d,
    universe::planet::PlanetGenerator,
    voxel::{
        chunk::{ChunkPos, CHUNK_SIZE, VOXEL_SIZE_M},
        cubesphere::Grid,
    },
};

/// Keep exactly the same anchoring rule as `app::run`: the three-chunk row is
/// centred on the *solid* column just below the spawn surface.
pub fn spawn_seed_row(generator: &PlanetGenerator, radius_m: f64) -> [ChunkPos; 3] {
    let surface_radius = generator.surface_radius(Vec3d::new(1.0, 0.0, 0.0), radius_m);
    let solid_voxel = ((surface_radius - VOXEL_SIZE_M) / VOXEL_SIZE_M).floor() as i64;
    let c = Grid::new(radius_m).chunk(glam::DVec3::X * ((solid_voxel as f64 + 0.5) * VOXEL_SIZE_M));
    let _ = CHUNK_SIZE;
    [
        ChunkPos::new(c.x, c.y, c.z - 1),
        c,
        ChunkPos::new(c.x, c.y, c.z + 1),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        universe::planet::Planet,
        voxel::chunk::ChunkData,
    };

    // Regression: the earlier seeding anchored on the *air* voxel the player
    // spawns in. For some seeds that voxel sat at the low face of a chunk
    // whose interior was entirely air (e.g. seed 1), leaving the diagnostic
    // and play-scene base chunks empty. Only the centre chunk (positions[1])
    // carries the spawn column, so it is the one that must never be empty;
    // the outer chunks are allowed to be all rock.
    #[test]
    fn seed_row_centre_chunk_holds_the_spawn_surface() {
        for planet_seed in [1_u64, 12345, 42] {
            let planet = Planet::generate(planet_seed, 0);
            let generator = PlanetGenerator::new(planet.seed);
            let positions = spawn_seed_row(&generator, planet.radius_m);
            let centre = ChunkData::generate(positions[1], &generator, planet.radius_m);
            assert!(
                centre.voxels().iter().any(|voxel| voxel.is_solid()),
                "seed {planet_seed} generated an empty centre chunk at {:?}",
                positions[1]
            );
        }
    }
}
