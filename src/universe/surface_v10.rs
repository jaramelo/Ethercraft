//! Worldgen v10 · surface materials: lava fields and ash around volcanoes,
//! glaciers and snow from the v10 climate, salt pans in dry basins and the
//! named strata on exposed cliffs. Returns `None` to keep the v9 material.
use super::v10::{on, Feature};
use glam::DVec3;

pub struct Ground {
    pub dir: DVec3,
    pub surface_m: f64,
    pub radius_m: f64,
    pub under_water: bool,
    pub bank: bool,
    pub cliff: bool,
    pub wet_world: bool,
}

/// Snow block id: a thin layer in voxels, white ground everywhere else.
pub const SNOW: u16 = 23;

pub fn surface_block(seed: u64, g: &Ground) -> Option<u16> {
    if !super::formation::v10(seed) || g.bank {
        return None;
    }
    let at = g.dir * g.radius_m;
    let altitude = g.surface_m - g.radius_m;
    if !g.under_water {
        if let Some(micro) = super::ecology_v10::micro_biome(seed, at, g.radius_m) {
            return Some(micro.block());
        }
        if let Some(b) = super::tectonics::surface_block(seed, at, g.radius_m) {
            return Some(b);
        }
    }
    // One marker voxel at the centre lets the zone read from a distance.
    if let Some(zone) = super::anomalies::zone_at(seed, g.radius_m, at) {
        let d = (at - zone.center).length();
        if d < 1.5 {
            return Some(zone.hazard.marker_block());
        }
    }
    if g.cliff && on(seed, Feature::Atlas) {
        return Some(super::atlas::stratum_block(seed, altitude));
    }
    if g.under_water {
        return None;
    }
    let sea = super::planet_class::sea_of(super::planet_class::class_of(seed).id).map_or(0.0, |s| s.1);
    if let Some(salt) = super::twilight::salt(seed, g.dir, altitude - sea) {
        return Some(salt);
    }
    let planet_k = super::formation::temperature(seed).unwrap_or(280.0);
    match super::hydrology_v10::ice(seed, planet_k, g.dir, altitude) {
        super::hydrology_v10::Ice::Glacier => return Some(10),
        super::hydrology_v10::Ice::Snow => return Some(SNOW),
        super::hydrology_v10::Ice::None => {}
    }
    super::hydrology_v10::evaporite(seed, g.dir, g.wet_world, (-altitude).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn v9_ground_is_untouched_and_cliffs_show_strata() {
        let g = Ground { dir: DVec3::Z, surface_m: 2_000_040.0, radius_m: 2_000_000.0, under_water: false, bank: false, cliff: true, wet_world: true };
        assert_eq!(surface_block(288 << 28, &g), None);
        let seed = V10_MARKER | (2 << 40) | (288 << 28) | 0x77;
        let block = surface_block(seed, &g);
        assert!(block.is_some());
        let mut seen = std::collections::HashSet::new();
        for h in 0..60 {
            seen.insert(super::super::atlas::stratum_block(seed, h as f64 * 4.0));
        }
        assert!(seen.len() >= 3, "cliff shows a single rock: {seen:?}");
    }

    #[test]
    fn snow_is_a_thin_layer_over_the_ground() {
        use crate::core::math::Vec3d;
        let planets = (1..6_u64).flat_map(|s| crate::navigation::MothershipNavigationController::new(s * 7919).planets().to_vec());
        // Bodies without an accessible surface have no voxel ground at all.
        for planet in planets.filter(|p| p.landable()) {
            let (seed, radius) = (planet.seed, planet.radius_m);
            let generator = crate::universe::planet::PlanetGenerator::new(seed);
            for i in 0..600 {
                let t = f64::from(i) * 0.7;
                let lat = 0.2 + f64::from(i % 6) * 0.3;
                let d = DVec3::new(t.cos() * lat, t.sin() * lat, if i % 2 == 0 { 1.0 } else { -1.0 }).normalize();
                let dir = Vec3d::new(d.x, d.y, d.z);
                let column = generator.column(dir, radius);
                if !column.snowy() {
                    continue;
                }
                assert!(column.surface_block() == SNOW || crate::universe::planet::is_snow_surface(column.surface_block()));
                let at = |depth: f64| {
                    let r = column.ground() - depth;
                    generator.voxel_in_column(Vec3d::new(d.x * r, d.y * r, d.z * r), radius, &column)
                };
                let (skin, ground) = (at(0.0), at(1.0));
                // Snowball worlds: the substrate is snow itself, so packed
                // snow (by design, see `Column::under_snow`) goes down to rock.
                if ground.id == SNOW {
                    continue;
                }
                assert_eq!((skin.id, skin.quarters()), (crate::universe::planet::SNOW_LAYER, 1));
                assert!(!crate::universe::planet::is_snow_surface(ground.id) && ground.id != SNOW);
                return;
            }
        }
        panic!("no snowy column found");
    }
}
