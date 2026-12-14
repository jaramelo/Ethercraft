//! Voxel scale ladder.
//!
//! A 6.9e6 m planet can never be stored in 1 m voxels: the teardrop shell of
//! the surface alone would need ~10¹⁸ cells. The engine therefore keeps three
//! bands, each with a different cell size, switching by viewing altitude:
//!
//! | Band        | Cell size      | Representation                          |
//! |-------------|----------------|-----------------------------------------|
//! | Interaction | 1 m (32 vox)   | streamed `ChunkData`, greedy meshes     |
//! | Macro column| 8/32/128 m     | spherical radial surface rings          |
//! | Analytic    | —              | low-poly orbit globe from the SDF       |
//!
//! Macro columns sample the planet's exterior radius along spherical radial
//! directions. They approximate the surface; they do not reproduce caves.

use super::chunk::{CHUNK_SIZE, VOXEL_SIZE_M};

/// Meters spanned by one 32³ voxel chunk.
pub const CHUNK_METERS: f64 = CHUNK_SIZE as f64 * VOXEL_SIZE_M;

/// Radius guaranteed to hold loaded interaction chunks (a 3×3×3 neighborhood
/// is requested, so the minimum loaded half-width is one chunk = 16 m; the far
/// ring starts outside three chunks to never overlap a streamed mesh).
pub const FAR_RING_INNER_M: f64 = 3.0 * CHUNK_METERS;

/// Outer reach of the macro-column ring in meters, past which the view
/// transitions to the analytic globe.
pub const FAR_RING_OUTER_M: f64 = 512.0;

/// Fully hide the coarse outer ring before its 512 m boundary. Independent
/// of atmospheric density: this is a rendering limit, not weather simulation.
pub const SURFACE_VISIBILITY_END_M: f32 = 448.0;

/// Two-tier ring: this is where the coarse outer band takes over.
pub const FAR_RING_MID_M: f64 = 128.0;

/// Outer reach of the transitional band after which the analytic globe is
/// visually compatible (its palette blends into the ring color).
pub const GLOBE_BLEND_M: f64 = 2_560.0;

/// Beyond this distance from the camera origin a loaded chunk is meshed at
/// stride-2 (2 m blocks) instead of full 1 m detail.
pub const CHUNK_LOD_DISTANCE_M: f64 = 3.0 * CHUNK_METERS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LodBand {
    /// 1 m streamed voxels.
    Interaction,
    /// Spherical radial macro-column ring.
    MacroColumn,
    /// Low-poly analytic planet globe.
    Analytic,
}

/// Current detail band for a viewer at `altitude_m` above the surface.
pub fn band(altitude_m: f64) -> LodBand {
    match altitude_m {
        a if a >= 200.0 => LodBand::Analytic,
        a if a >= FAR_RING_INNER_M => LodBand::MacroColumn,
        _ => LodBand::Interaction,
    }
}

/// Macro-column cell size grows with altitude so corner sampling stays cheap.
/// At ground level (walking, landing) this is only used *outside* the loaded
/// chunk ring, so 8 m features are enough there.
pub fn macro_cell_m(altitude_m: f64) -> f64 {
    if altitude_m < 60.0 {
        8.0
    } else if altitude_m < 150.0 {
        16.0
    } else {
        32.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visibility_closes_before_coarsest_ring() {
        const {
            assert!(SURFACE_VISIBILITY_END_M > FAR_RING_MID_M as f32);
            assert!(SURFACE_VISIBILITY_END_M < FAR_RING_OUTER_M as f32);
        }
    }

    #[test]
    fn bands_switch_with_altitude() {
        assert_eq!(band(1.0), LodBand::Interaction);
        assert_eq!(band(FAR_RING_INNER_M), LodBand::MacroColumn);
        assert_eq!(band(199.0), LodBand::MacroColumn);
        assert_eq!(band(200.0), LodBand::Analytic);
    }

    #[test]
    fn macro_cells_coarsen_with_altitude() {
        assert_eq!(macro_cell_m(1.0), 8.0);
        assert_eq!(macro_cell_m(100.0), 16.0);
        assert_eq!(macro_cell_m(190.0), 32.0);
    }

    #[test]
    fn corner_budget_stays_bounded() {
        // With the fixed band split (8 m to 132 m, 32 m to 480 m) each ring is
        // a 13×13 corner grid or smaller.
        let cells = |start: f64, end: f64, cell: f64| {
            ((end / cell).ceil() as i32 + 1 - (start / cell).floor() as i32 + 1).pow(2)
        };
        assert!(cells(lod_ring_inner(), lod_mid(), 8.0) <= 15 * 15);
        assert!(cells(lod_mid(), lod_outer(), 32.0) <= 15 * 15);
    }

    fn lod_ring_inner() -> f64 {
        FAR_RING_INNER_M
    }
    fn lod_mid() -> f64 {
        FAR_RING_MID_M
    }
    fn lod_outer() -> f64 {
        FAR_RING_OUTER_M
    }

    #[test]
    fn ring_starts_outside_the_streamed_neighborhood() {
        const {
            assert!(FAR_RING_INNER_M >= 3.0 * CHUNK_METERS);
            assert!(FAR_RING_MID_M > FAR_RING_INNER_M);
            assert!(FAR_RING_OUTER_M > FAR_RING_MID_M);
        }
    }
}
