//! Worldgen v10 · water: ocean share per world, ice caps, glaciers and frozen
//! lakes by climate, five lake kinds, salt pans in closed arid basins and
//! navigable aquifers in caves. No tides and no currents (design decision).
use super::v10::{noise, on, smooth, unit, Feature};
use glam::DVec3;

/// Share of the surface under sea, per world (0 on dry classes).
pub fn ocean_fraction(seed: u64) -> f64 {
    let class = super::planet_class::class_of(seed).id;
    if super::planet_class::sea_of(class).is_none() {
        return 0.0;
    }
    if !on(seed, Feature::Hydrology) {
        return 0.5;
    }
    match unit(seed, 0x4f43_4541) {
        r if r < 0.15 => 0.15 + r,           // continents with inland seas
        r if r < 0.75 => 0.35 + (r - 0.15) * 0.6, // balanced
        r => 0.72 + (r - 0.75) * 0.9,        // archipelagos and abysses
    }
}

/// Relief offset (m) that moves the continents up or down so the sea covers
/// about `ocean_fraction` of the globe. The continent noise is centred, so a
/// shift of ±210 m spans islands to supercontinents.
pub fn continent_shift(seed: u64) -> f64 {
    if !on(seed, Feature::Hydrology) || ocean_fraction(seed) == 0.0 {
        return 0.0;
    }
    (0.5 - ocean_fraction(seed)) * 420.0
}

/// Ice cover state at a surface point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ice {
    None,
    /// Snow over the ground.
    Snow,
    /// Polar cap or glacier: solid ice surface.
    Glacier,
}

pub fn ice(seed: u64, planet_k: f64, dir: DVec3, altitude_m: f64) -> Ice {
    if !on(seed, Feature::Hydrology) || planet_k > 330.0 || planet_k < 150.0 {
        return Ice::None;
    }
    let f = super::climate_v10::frozen(seed, planet_k, dir, altitude_m);
    let edge = noise(seed, 0x4943_4543, dir * 4000.0, 1.0 / 90.0) * 0.18;
    if f + edge > 0.85 {
        Ice::Glacier
    } else if f + edge > 0.45 {
        Ice::Snow
    } else {
        Ice::None
    }
}

/// Lakes freeze over only where the mean temperature is below freezing.
pub fn lake_frozen(seed: u64, planet_k: f64, dir: DVec3, altitude_m: f64) -> bool {
    on(seed, Feature::Hydrology)
        && super::climate_v10::mean_temperature(seed, planet_k, dir, altitude_m) < 268.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LakeKind {
    Tectonic,
    Volcanic,
    Glacial,
    Saline,
    Artificial,
}

impl LakeKind {
    pub const fn label(self) -> &'static str {
        match self {
            LakeKind::Tectonic => "lago tectônico",
            LakeKind::Volcanic => "lago de cratera",
            LakeKind::Glacial => "lago glacial",
            LakeKind::Saline => "lago salino",
            LakeKind::Artificial => "represa antiga",
        }
    }
    /// A saline lake has no outlet: it only loses water to evaporation.
    pub const fn has_outlet(self) -> bool {
        !matches!(self, LakeKind::Saline)
    }
}

pub fn lake_kind(seed: u64, planet_k: f64, dir: DVec3, radius: f64, altitude_m: f64) -> LakeKind {
    let p = dir.normalize() * radius;
    if super::tectonics::volcano_near(seed, p, radius)
        .is_some_and(|v| v.kind == super::tectonics::Kind::Caldera)
    {
        return LakeKind::Volcanic;
    }
    if super::climate_v10::frozen(seed, planet_k, dir, altitude_m) > 0.2 {
        return LakeKind::Glacial;
    }
    let wet = super::planet_class::sea_of(super::planet_class::class_of(seed).id).is_some();
    if super::climate_v10::aridity(seed, dir, wet) > 0.62 {
        return LakeKind::Saline;
    }
    if unit(crate::core::seed::spatial_seed(seed, 0x4441_4d, (p.x / 4000.0) as i64, (p.y / 4000.0) as i64, (p.z / 4000.0) as i64), 1) < 0.07 {
        return LakeKind::Artificial;
    }
    LakeKind::Tectonic
}

/// Salt pan around a saline lake or a dry closed basin (`basin_depth` m below
/// its surroundings): halite near the water, gypsum further out.
pub fn evaporite(seed: u64, dir: DVec3, wet_world: bool, basin_depth: f64) -> Option<u16> {
    if !on(seed, Feature::Hydrology) || super::climate_v10::aridity(seed, dir, wet_world) < 0.6 {
        return None;
    }
    if basin_depth > 18.0 {
        Some(super::geology::HALITE)
    } else if basin_depth > 8.0 {
        Some(super::geology::GYPSUM)
    } else {
        None
    }
}

/// Water table in caves: humid regions flood cave voids between 22 and 75 m
/// down, making navigable underground rivers that meet the surface caves.
pub fn aquifer(seed: u64, p: DVec3, depth: f64, wet_world: bool) -> bool {
    if !on(seed, Feature::Hydrology) || !(22.0..75.0).contains(&depth) {
        return false;
    }
    let dir = p.normalize();
    let humid = 1.0 - super::climate_v10::aridity(seed, dir, wet_world);
    let table = 22.0 + (1.0 - humid) * 60.0 + noise(seed, 0x4151_5549, p, 1.0 / 180.0) * 8.0;
    humid > 0.45 && depth > table
}

/// Meander amplitude multiplier for rivers (wider loops on flat, wet land).
pub fn meander(seed: u64, dir: DVec3, slope: f64) -> f64 {
    if !on(seed, Feature::Hydrology) {
        return 1.0;
    }
    // Loops widen on flat ground and where the channel runs across the slope.
    let flat = smooth(0.15, 0.02, slope);
    let cross = 1.0 - dir.dot(DVec3::Y).abs() * 0.3;
    1.0 + flat * cross * (0.8 + 0.4 * unit(seed, 0x4d45_414e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn caps_freeze_only_in_cold_climates() {
        let cold = V10_MARKER | (1 << 40) | (262 << 28) | 3;
        let hot = V10_MARKER | (1 << 40) | (318 << 28) | 3;
        let pole = super::super::climate_v10::pole(cold);
        assert_ne!(ice(cold, 262.0, pole, 0.0), Ice::None);
        let pole_hot = super::super::climate_v10::pole(hot);
        assert_eq!(ice(hot, 318.0, pole_hot, 0.0), Ice::None);
        let eq = pole_hot.cross(DVec3::X).normalize();
        assert_eq!(ice(hot, 318.0, eq, 0.0), Ice::None);
    }

    #[test]
    fn saline_lakes_have_no_outlet_and_ocean_share_varies() {
        assert!(!LakeKind::Saline.has_outlet());
        assert!(LakeKind::Tectonic.has_outlet());
        let shares: Vec<f64> = (0..200u64).map(|i| ocean_fraction(V10_MARKER | (2 << 40) | (290 << 28) | i)).collect();
        let lo = shares.iter().cloned().fold(1.0, f64::min);
        let hi = shares.iter().cloned().fold(0.0, f64::max);
        assert!(lo < 0.3 && hi > 0.8, "{lo} {hi}");
        assert_eq!(ocean_fraction(V10_MARKER | (15 << 40) | (290 << 28)), 0.0);
    }
}
