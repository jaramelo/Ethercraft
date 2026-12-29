//! Voxel scale ladder.
//!
//! A 6.9e6 m planet can never be stored in 1 m voxels: the teardrop shell of
//! the surface alone would need ~10¹⁸ cells. The engine therefore keeps three
//! bands, each with a different cell size, switching by viewing altitude:
//!
//! | Band        | Cell size      | Representation                          |
//! |-------------|----------------|-----------------------------------------|
//! | Interaction | 1 m (32 vox)   | streamed `ChunkData`, greedy meshes     |
//! | Macro column| 4 to 256 m     | `horizon` tiles, 14 km around           |
//! | Analytic    | —              | low-poly orbit globe from the SDF       |
//!
//! Macro columns sample the planet's exterior radius along spherical radial
//! directions. They approximate the surface; they do not reproduce caves.

use super::chunk::{CHUNK_SIZE, VOXEL_SIZE_M};

/// Meters spanned by one 32³ voxel chunk.
pub const CHUNK_METERS: f64 = CHUNK_SIZE as f64 * VOXEL_SIZE_M;

/// Radius guaranteed to hold loaded interaction chunks (a 3×3×3 neighborhood
/// is requested, so the minimum loaded half-width is one chunk = 16 m; the
/// `MacroColumn` band starts here).
pub const FAR_RING_INNER_M: f64 = 3.0 * CHUNK_METERS;

/// How far tall crystals are looked for.
pub const FAR_RING_OUTER_M: f64 = 512.0;

/// Where the curtain stands until the horizon tiles cover every direction.
pub const SURFACE_VISIBILITY_END_M: f32 = 448.0;

/// How far wonders, citadels and towers show as silhouettes.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_switch_with_altitude() {
        assert_eq!(band(1.0), LodBand::Interaction);
        assert_eq!(band(FAR_RING_INNER_M), LodBand::MacroColumn);
        assert_eq!(band(199.0), LodBand::MacroColumn);
        assert_eq!(band(200.0), LodBand::Analytic);
    }
}
