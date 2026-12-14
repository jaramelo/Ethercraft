//! Worldgen v10 shared helpers: the diagnostic switches and small math used by
//! every v10 module. `on(seed, feature)` is the only gate the modules read.
use crate::core::seed::{mix64, unit_float};
use glam::DVec3;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feature {
    Space,
    Relief,
    Tectonics,
    Hydrology,
    Climate,
    Atmosphere,
    Ecology,
    Structures,
    Atlas,
    Anomalies,
}

impl Feature {
    pub const ALL: [Feature; 10] = [
        Feature::Space,
        Feature::Relief,
        Feature::Tectonics,
        Feature::Hydrology,
        Feature::Climate,
        Feature::Atmosphere,
        Feature::Ecology,
        Feature::Structures,
        Feature::Atlas,
        Feature::Anomalies,
    ];
    pub const fn key(self) -> &'static str {
        match self {
            Feature::Space => "espaco",
            Feature::Relief => "relevo",
            Feature::Tectonics => "tectonica",
            Feature::Hydrology => "hidrologia",
            Feature::Climate => "clima",
            Feature::Atmosphere => "atmosfera",
            Feature::Ecology => "ecologia",
            Feature::Structures => "estruturas",
            Feature::Atlas => "atlas",
            Feature::Anomalies => "anomalias",
        }
    }
    const fn bit(self) -> u32 {
        1 << self as u32
    }
}

/// Diagnostic switch: `AETHER_V10_OFF=relevo,clima` disables those systems
/// (read once). Generation stays deterministic for a given switch set.
fn disabled() -> u32 {
    static OFF: OnceLock<u32> = OnceLock::new();
    *OFF.get_or_init(|| {
        std::env::var("AETHER_V10_OFF").map_or(0, |list| {
            list.split(',')
                .filter_map(|k| Feature::ALL.into_iter().find(|f| f.key() == k.trim()))
                .fold(0, |m, f| m | f.bit())
        })
    })
}

pub fn on(seed: u64, feature: Feature) -> bool {
    super::formation::v10(seed) && disabled() & feature.bit() == 0
}

pub fn unit(seed: u64, salt: u64) -> f64 {
    unit_float(mix64(seed ^ salt))
}

pub fn noise(seed: u64, domain: u64, p: DVec3, scale: f64) -> f64 {
    super::planet::value_noise(seed, domain, crate::core::math::Vec3d::new(p.x, p.y, p.z), scale)
}

pub fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Deterministic tangent frame at a unit direction (east, north).
pub fn frame(up: DVec3) -> (DVec3, DVec3) {
    let reference = if up.z.abs() > 0.95 { DVec3::X } else { DVec3::Z };
    let east = reference.cross(up).normalize();
    (east, up.cross(east))
}

/// Feature cells on the sphere: a 3-D lattice of `cell` metres where each
/// cell owns at most one feature. Its centre is projected onto the sphere and
/// kept only if it still sits `margin` away from every cell wall, so a point
/// within `margin` of a centre always lies in that same cell: one hash per
/// lookup and no seams.
pub struct Cell {
    pub hash: u64,
    pub center: DVec3,
}

pub fn own_cell(seed: u64, domain: u64, p: DVec3, radius: f64, cell: f64, margin: f64) -> Option<Cell> {
    let base = (p / cell).floor();
    let hash = crate::core::seed::spatial_seed(seed, domain, base.x as i64, base.y as i64, base.z as i64);
    let lo = base * cell;
    let raw = lo + DVec3::new(unit(hash, 1), unit(hash, 2), unit(hash, 3)) * cell;
    let center = raw.normalize_or_zero() * radius;
    let local = center - lo;
    let inside = |v: f64| v >= margin && v <= cell - margin;
    (inside(local.x) && inside(local.y) && inside(local.z)).then_some(Cell { hash, center })
}
