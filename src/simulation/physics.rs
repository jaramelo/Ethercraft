use crate::core::math::Vec3d;

/// Radial gravity with a uniform-density interior approximation. Not a rigid body solver.
pub fn spherical_gravity(
    position_from_center_m: Vec3d,
    radius_m: f64,
    surface_g_m_s2: f64,
) -> Vec3d {
    let distance = position_from_center_m.length();
    if distance == 0.0 || radius_m <= 0.0 || surface_g_m_s2 <= 0.0 {
        return Vec3d::new(0.0, 0.0, 0.0);
    }
    let magnitude = if distance < radius_m {
        surface_g_m_s2 * distance / radius_m
    } else {
        surface_g_m_s2 * (radius_m / distance).powi(2)
    };
    let factor = -magnitude / distance;
    Vec3d::new(
        position_from_center_m.x * factor,
        position_from_center_m.y * factor,
        position_from_center_m.z * factor,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn radial_acceleration() {
        assert_eq!(
            spherical_gravity(Vec3d::new(0.0, 0.0, 0.0), 100.0, 10.0),
            Vec3d::new(0.0, 0.0, 0.0)
        );
        assert_eq!(
            spherical_gravity(Vec3d::new(200.0, 0.0, 0.0), 100.0, 10.0).x,
            -2.5
        );
        assert_eq!(
            spherical_gravity(Vec3d::new(50.0, 0.0, 0.0), 100.0, 10.0).x,
            -5.0
        );
    }
}
