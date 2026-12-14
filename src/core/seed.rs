/// Stable SplitMix64 finalizer. Never replace it without versioning generated worlds.
pub const fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Coordinates are mixed separately so each axis contributes all of its 64 bits.
pub fn spatial_seed(seed: u64, domain: u64, x: i64, y: i64, z: i64) -> u64 {
    let mut hash = mix64(seed ^ domain);
    for coordinate in [x, y, z] {
        hash = mix64(hash ^ mix64(coordinate as u64));
    }
    hash
}

pub fn unit_float(hash: u64) -> f64 {
    (hash >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_and_sensitive_to_coordinates() {
        let a = spatial_seed(42, 1, -1, 2, 3);
        assert_eq!(a, spatial_seed(42, 1, -1, 2, 3));
        assert_ne!(a, spatial_seed(42, 1, 0, 2, 3));
        assert_ne!(a, spatial_seed(42, 2, -1, 2, 3));
        assert!(unit_float(a) < 1.0);
    }
}
