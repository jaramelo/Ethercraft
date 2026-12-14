/// Beer–Lambert approximation for a uniform optical path. This is not
/// Rayleigh/Mie scattering; a full atmosphere shader remains future work.
pub fn transmittance(extinction_per_m: [f64; 3], path_m: f64) -> [f64; 3] {
    extinction_per_m.map(|coefficient| (-coefficient.max(0.0) * path_m.max(0.0)).exp())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vacuum_is_transparent() {
        assert_eq!(transmittance([0.0; 3], 1000.0), [1.0; 3]);
        assert!(transmittance([0.1; 3], 1000.0)[0] < 1.0);
    }
}
