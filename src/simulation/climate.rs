/// Analytic atmospheric layer, not a fluid simulation. No local weather yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atmosphere {
    pub surface_pressure_pa: f64,
    pub surface_temperature_k: f64,
    pub scale_height_m: f64,
    pub lapse_rate_k_per_m: f64,
    pub oxygen_fraction: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct ClimateSample {
    pub pressure_pa: f64,
    pub temperature_k: f64,
    pub oxygen_partial_pressure_pa: f64,
}

impl Atmosphere {
    pub fn sample(self, altitude_m: f64) -> ClimateSample {
        let altitude = altitude_m.max(0.0);
        let pressure_pa = if self.scale_height_m > 0.0 {
            self.surface_pressure_pa.max(0.0) * (-altitude / self.scale_height_m).exp()
        } else {
            0.0
        };
        let temperature_k =
            (self.surface_temperature_k - altitude * self.lapse_rate_k_per_m).max(2.7);
        ClimateSample {
            pressure_pa,
            temperature_k,
            oxygen_partial_pressure_pa: pressure_pa * self.oxygen_fraction.clamp(0.0, 1.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_falls_with_altitude() {
        let atmosphere = Atmosphere {
            surface_pressure_pa: 100_000.0,
            surface_temperature_k: 300.0,
            scale_height_m: 8000.0,
            lapse_rate_k_per_m: 0.0065,
            oxygen_fraction: 0.21,
        };
        assert!(atmosphere.sample(8000.0).pressure_pa < atmosphere.sample(0.0).pressure_pa);
        assert_eq!(atmosphere.sample(0.0).oxygen_partial_pressure_pa, 21_000.0);
    }
}
