//! Grass blocks: turf spreads onto exposed soil next to it and dies back to
//! soil when a full block covers it. Mined turf yields its soil.
use std::sync::OnceLock;

/// Soil every grass reverts to when it has no lighter-coloured substrate.
pub const LOAM: u16 = 26;

pub fn is_grass(id: u16) -> bool {
    crate::rendering::blocks_textures::turf_side_layer(id).is_some()
}

/// The soil a grass grows on (and leaves behind when smothered or mined).
pub fn soil_of(grass: u16) -> u16 {
    let substrate = crate::universe::biome::Biome::from_surface_id(grass)
        .map_or(LOAM, |biome| biome.class().substrate_id());
    if is_grass(substrate) || crate::crafting::family_of(substrate) != Some(crate::crafting::Family::Sediment) {
        LOAM
    } else {
        substrate
    }
}

/// Bare soil that turf can colonize.
pub fn is_soil(id: u16) -> bool {
    static SOILS: OnceLock<Vec<u16>> = OnceLock::new();
    SOILS
        .get_or_init(|| {
            let mut soils = vec![LOAM];
            for &grass in crate::rendering::blocks_textures::grass_ids() {
                let soil = soil_of(grass);
                if !soils.contains(&soil) {
                    soils.push(soil);
                }
            }
            soils
        })
        .contains(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grass_reverts_to_a_soil_that_is_not_grass() {
        assert!(is_grass(28));
        assert!(!is_grass(LOAM));
        for &grass in crate::rendering::blocks_textures::grass_ids() {
            let soil = soil_of(grass);
            assert!(!is_grass(soil) && is_soil(soil), "{grass} -> {soil}");
        }
        assert!(!is_soil(1));
    }
}
