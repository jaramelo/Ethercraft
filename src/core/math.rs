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
        self.x.same_hypot(self.y).same_hypot(self.z)
    }

    /// Subtract in double precision; only then narrow to GPU/local coordinates.
    pub fn relative_to(self, origin: Self) -> [f32; 3] {
        let delta = self - origin;
        [delta.x as f32, delta.y as f32, delta.z as f32]
    }
}

/// `sqrt(a² + b²)` for anything that decides a voxel. `f64::hypot` calls the C
/// library, and glibc rounds the last bit differently from the Windows runtime
/// on which every published land was made: the same v8 planet opened on Linux
/// with other blocks. Windows keeps the call it always had, so no world there
/// moves; elsewhere the plain formula gives those same lands, which
/// `frozen_terrain` checks. Not for lengths near 1e154, whose squares overflow.
pub trait SameHypot {
    fn same_hypot(self, other: Self) -> Self;
}

impl SameHypot for f64 {
    #[inline]
    fn same_hypot(self, other: f64) -> f64 {
        #[cfg(windows)]
        return self.hypot(other);
        #[cfg(not(windows))]
        return (self * self + other * other).sqrt();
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

    /// Every system must round as this formula does. If it fails on Windows,
    /// its runtime is not what `same_hypot` assumes for the other systems: fix
    /// that branch, never the Windows one, or published worlds would move.
    #[test]
    fn same_hypot_rounds_alike_on_every_system() {
        let mut seed = 0x7E44_u64;
        let mut next = |size: f64| {
            seed = seed.wrapping_mul(0x5851_F42D_4C95_7F2D).wrapping_add(0x1405_7B7E_F767_814F);
            ((seed >> 11) as f64 / (1_u64 << 53) as f64 - 0.5) * size
        };
        for size in [2.0, 64.0, 1.3e7] {
            for _ in 0..50_000 {
                let (a, b) = (next(size), next(size));
                assert_eq!(a.same_hypot(b).to_bits(), (a * a + b * b).sqrt().to_bits(), "{a:e} {b:e}");
            }
        }
    }
}
