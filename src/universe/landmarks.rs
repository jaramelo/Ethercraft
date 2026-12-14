//! Planet-scale landmarks, anchored in 3D on the sphere. Independent of
//! streaming order and latitude/longitude seams; no horizontal height map.
use crate::core::seed::{mix64, unit_float};
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub direction: DVec3,
    pub radius_m: f64,
    pub depth_m: f64,
}

impl Impact {
    /// One signature impact structure per solid planet, 1.6–6 km across.
    pub fn for_planet(seed: u64, radius_m: f64) -> Self {
        let h = mix64(seed ^ 0x494d_5041_4354);
        let y = unit_float(h) * 2.0 - 1.0;
        let angle = unit_float(mix64(h)) * std::f64::consts::TAU;
        let ring = (1.0 - y * y).sqrt();
        let radius = (800.0 + unit_float(mix64(h ^ 2)) * 2200.0).min(radius_m * 0.025);
        Self {
            direction: DVec3::new(ring * angle.cos(), y, ring * angle.sin()),
            radius_m: radius,
            depth_m: radius * (0.10 + unit_float(mix64(h ^ 3)) * 0.08),
        }
    }

    /// Smooth bowl, raised rim, central uplift and ejecta apron. A compact
    /// support smoothly returns to zero outside 1.6 crater radii.
    pub fn relief(self, direction: DVec3, planet_radius: f64) -> f64 {
        let distance = direction.normalize_or_zero().distance(self.direction) * planet_radius;
        let r = distance / self.radius_m.max(1.0);
        if r >= 1.6 {
            return 0.0;
        }
        let bowl = -(1.0 - r * r).max(0.0).powi(2) * self.depth_m;
        let central = (1.0 - r / 0.23).max(0.0).powi(2) * self.depth_m * 0.32;
        let rim = (1.0 - ((r - 1.0) / 0.22).abs()).max(0.0);
        let rim = rim * rim * (3.0 - 2.0 * rim) * self.depth_m * 0.24;
        let apron = (1.0 - ((r - 1.15) / 0.45).abs()).max(0.0).powi(2) * self.depth_m * 0.025;
        bowl + central + rim + apron
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signature_impacts_are_deterministic_bounded_and_have_a_bowl_and_rim() {
        let radius = 6_000_000.0;
        for seed in 0..80 {
            let crater = Impact::for_planet(seed, radius);
            assert_eq!(crater, Impact::for_planet(seed, radius));
            assert!((crater.direction.length() - 1.0).abs() < 1e-10);
            assert!(crater.relief(crater.direction, radius) < -crater.depth_m * 0.5);
            let axis = crater
                .direction
                .cross(if crater.direction.y.abs() > 0.9 {
                    DVec3::X
                } else {
                    DVec3::Y
                })
                .normalize();
            let at = |r: f64| (crater.direction * radius + axis * crater.radius_m * r).normalize();
            assert!(crater.relief(at(1.0), radius) > 0.0);
            assert_eq!(crater.relief(at(2.0), radius), 0.0);
        }
    }
}
