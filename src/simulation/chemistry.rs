use super::climate::ClimateSample;
use crate::voxel::block::Voxel;

/// Coarse single-step corrosion for exposed steel (material 3). `state_data`
/// tracks integrity here only; other materials may interpret that byte differently.
pub fn corrode_exposed(voxel: Voxel, climate: ClimateSample) -> Voxel {
    if voxel.id != Voxel::STEEL.id
        || climate.oxygen_partial_pressure_pa < 1_000.0
        || climate.temperature_k < 250.0
    {
        return voxel;
    }
    Voxel {
        state_data: voxel.state_data.saturating_sub(1),
        ..voxel
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn steel_corrosion_requires_oxygen() {
        let air = ClimateSample {
            pressure_pa: 100_000.0,
            temperature_k: 290.0,
            oxygen_partial_pressure_pa: 20_000.0,
        };
        assert_eq!(corrode_exposed(Voxel::STEEL, air).state_data, 254);
        assert_eq!(
            corrode_exposed(Voxel::TITANIUM_PLATE, air),
            Voxel::TITANIUM_PLATE
        );
        assert_eq!(
            corrode_exposed(
                Voxel::STEEL,
                ClimateSample {
                    oxygen_partial_pressure_pa: 0.0,
                    ..air
                }
            ),
            Voxel::STEEL
        );
    }
}
