use std::ops::{Add, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3d {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3d {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub fn length(self) -> f64 {
        self.x.hypot(self.y).hypot(self.z)
    }

    /// Subtract in double precision; only then narrow to GPU/local coordinates.
    pub fn relative_to(self, origin: Self) -> [f32; 3] {
        let delta = self - origin;
        [delta.x as f32, delta.y as f32, delta.z as f32]
    }
}

impl Add for Vec3d {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3d {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_relative_retains_small_offsets_at_large_distances() {
        let base = 1.0e12;
        assert_eq!(
            Vec3d::new(base + 0.5, 0.0, 0.0).relative_to(Vec3d::new(base, 0.0, 0.0)),
            [0.5, 0.0, 0.0]
        );
    }
}
