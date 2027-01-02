//! Reduced planet-formation model, not a calibrated population synthesis.
//! The seed carries the class and thermal state so streaming workers can
//! reconstruct the same world without global registries or generation order.
use super::{
    planet::Planet,
    star_system::{parameter as p, StarKind},
};
use crate::core::seed::mix64;

/// Universe version for new games. v8 (marker A378) = "Worldgen V5" in the
/// docs; see docs/WORLDGEN_V8.md. Versions 5 and 6 share marker A376 (known,
/// intentionally left as is so existing saves keep their worlds).
pub const VERSION: u8 = 8;
/// Worldgen v9 (marker A379): inherits every v8 feature and adds its own
/// behind [`v9`]. Frozen; set `AETHER_WORLDGEN=9` to create a v9 universe.
/// See docs/WORLDGEN_V9.md.
pub const V9: u8 = 9;
#[cfg(test)]
pub const V9_MARKER: u64 = 0xA379_0000_0000_0000;
pub const V10: u8 = 10;
#[cfg(test)]
pub const V10_MARKER: u64 = 0xA37A_0000_0000_0000;
/// Worldgen v11 (marker A37B): v10 plus wide rivers, shaped lakes and
/// structures that follow the land. v10 is frozen from here on.
pub const V11: u8 = 11;
/// Worldgen v12 (marker A37C): v11 plus titan basins, worm tunnels and
/// world-trees. v11 is frozen from here on.
pub const V12: u8 = 12;
/// Worldgen v13 (marker A37D): the land rules of v12 plus the arthropod
/// phyla (see `exobio::known`). v12 is frozen from here on.
pub const V13: u8 = 13;
/// Worldgen v14 (marker A37E): the land of v13 plus the tree lineages of
/// `arbor`. v13 is frozen from here on.
pub const V14: u8 = 14;
/// Worldgen v15 (marker A37F): the land of v14 plus the nests of `builders`.
/// v14 is frozen from here on.
pub const V15: u8 = 15;
/// Worldgen v16 (marker A380): the land of v15 plus the basalt continents of
/// `resonance`. v15 is frozen from here on.
pub const V16: u8 = 16;
/// Worldgen v17 (marker A381): the land of v16, and planets locked by the tide
/// with their belt of `twilight`. v16 is frozen from here on.
pub const V17: u8 = 17;
/// Worldgen v18 (marker A382): the land of v17 plus the abandoned gardens of
/// `terragarden`. v17 is frozen from here on.
pub const V18: u8 = 18;
/// Worldgen v19 (marker A383): the land of v18 plus the hills of ruins of
/// `tell`. v18 is frozen from here on.
pub const V19: u8 = 19;
/// Worldgen v20 (marker A384): the land of v19 plus the magnetic mountains of
/// `lodestone`. v19 is frozen from here on.
pub const V20: u8 = 20;
/// Worldgen v21 (marker A385): the land of v20 plus the fallen arks of `hulk`.
/// v20 is frozen from here on.
pub const V21: u8 = 21;
/// Worldgen v22 (marker A386): the land of v21 plus the buried towns of
/// `warren`. v21 is frozen from here on.
pub const V22: u8 = 22;
/// Worldgen v23 (marker A387): the land of v22 plus `metropolis` and `vents`.
/// v22 is frozen from here on.
pub const V23: u8 = 23;

/// Version given to a brand-new universe (saves keep their own). New
/// universes are v23; `AETHER_WORLDGEN=8`..`22` creates an older one.
pub fn new_universe_version() -> u8 {
    match std::env::var("AETHER_WORLDGEN").ok().as_deref() {
        Some("8") => VERSION,
        Some("9") => V9,
        Some("10") => V10,
        Some("11") => V11,
        Some("12") => V12,
        Some("13") => V13,
        Some("14") => V14,
        Some("15") => V15,
        Some("16") => V16,
        Some("17") => V17,
        Some("18") => V18,
        Some("19") => V19,
        Some("20") => V20,
        Some("21") => V21,
        Some("22") => V22,
        _ => V23,
    }
}
const MARKER: u64 = 0xA376_0000_0000_0000;
pub const AU: f64 = 149_597_870_700.0;

pub fn modern(seed: u64) -> bool {
    matches!(seed >> 48, 0xA372..=0xA387)
}
pub fn hydrology(seed: u64) -> bool {
    matches!(seed >> 48, 0xA373..=0xA387)
}
pub fn subbiomes(seed: u64) -> bool {
    matches!(seed >> 48, 0xA374..=0xA387)
}
pub fn geology(seed: u64) -> bool {
    matches!(seed >> 48, 0xA375..=0xA387)
}
/// V6 worlds draw their archetype from every thermodynamically compatible
/// class and carry a curated palette of 40 macro-biomes instead of 4.
pub fn curated(seed: u64) -> bool {
    matches!(seed >> 48, 0xA376..=0xA387)
}
/// Composed groves, branching canopies and ecological ground dressing.
/// v8 and v9 worlds inherit every v7 scenic feature.
pub fn scenic(seed: u64) -> bool {
    matches!(seed >> 48, 0xA377..=0xA387)
}
/// Worldgen v8 features: weighted regime formation, biosphere levels,
/// mineral ecology. True for v8 **and later** (v9 inherits all of it).
pub fn v8(seed: u64) -> bool {
    matches!(seed >> 48, 0xA378..=0xA387)
}
/// Worldgen v9 features, true for v9 **and later** (v10 inherits them),
/// so v8 universes keep generating exactly the same worlds.
pub fn v9(seed: u64) -> bool {
    matches!(seed >> 48, 0xA379..=0xA387)
}
/// Worldgen v10 **and later**: the single gate for every v10 feature.
/// See docs/WORLDGEN_V10.md.
pub fn v10(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37A..=0xA387)
}
pub fn v11(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37B..=0xA387)
}
/// Worldgen v12 **and later**: land shaped for the giants (see `megaslots`).
pub fn v12(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37C..=0xA387)
}
/// Worldgen v14 **and later**.
pub fn v14(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37E..=0xA387)
}
/// Worldgen v15 **and later**: colonies that build (see `builders`).
pub fn v15(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37F..=0xA387)
}
/// Worldgen v16 **and later**: continents of basalt that sing (see `resonance`).
pub fn v16(seed: u64) -> bool {
    matches!(seed >> 48, 0xA380..=0xA387)
}
/// Worldgen v17 **and later**: worlds of endless twilight (see `twilight`).
pub fn v17(seed: u64) -> bool {
    matches!(seed >> 48, 0xA381..=0xA387)
}
/// Worldgen v18 **and later**: abandoned gardens (see `terragarden`).
pub fn v18(seed: u64) -> bool {
    matches!(seed >> 48, 0xA382..=0xA387)
}
/// Worldgen v19 **and later**: hills made of cities (see `tell`).
pub fn v19(seed: u64) -> bool {
    matches!(seed >> 48, 0xA383..=0xA387)
}
/// Worldgen v20 **and later**: magnetic mountains (see `lodestone`).
pub fn v20(seed: u64) -> bool {
    matches!(seed >> 48, 0xA384..=0xA387)
}
/// Worldgen v21 **and later**: fallen arks (see `hulk`).
pub fn v21(seed: u64) -> bool {
    matches!(seed >> 48, 0xA385..=0xA387)
}
/// Worldgen v22: buried towns (see `warren`).
pub fn v22(seed: u64) -> bool {
    matches!(seed >> 48, 0xA386 | 0xA387)
}
/// Dead metropolises, vents of the deep and wild giants.
pub fn v23(seed: u64) -> bool {
    seed >> 48 == 0xA387
}
/// Worldgen v13 **and later**.
pub fn v13(seed: u64) -> bool {
    matches!(seed >> 48, 0xA37D..=0xA387)
}
/// v10: share of a planet's structure sites that are built, drawn once per
/// planet. About one world in six has none; most are sparse; a few are dense.
/// This gives every world its own random number of ruins and wonders across
/// all structure systems instead of one per lattice cell everywhere.
pub fn structure_density(seed: u64) -> f64 {
    let u = crate::core::seed::unit_float(mix64(seed ^ 0x4445_4e53));
    if u < 0.16 {
        0.0
    } else {
        ((u - 0.16) / 0.84).powi(2)
    }
}

/// Whether the structure site with `site_hash` exists. Always true before
/// v10, so v8 and v9 worlds keep exactly the same structures.
pub fn structure_keep(seed: u64, site_hash: u64) -> bool {
    !v10(seed) || crate::core::seed::unit_float(mix64(site_hash ^ 0x5354_5255)) < structure_density(seed)
}

/// Hard Sci-Fi "Protocolo Quimera" anomaly: pre-War self-replicating myoglobin
/// & osteogenic tissue-vat terraformers left without orbital inhibitors for a
/// millennium, turning the planet's crust into living flesh and calcified bone.
pub fn is_flesh_world(seed: u64) -> bool {
    if !scenic(seed) {
        return false;
    }
    let Some(cid) = class_id(seed) else {
        return false;
    };
    if matches!(cid, 1 | 9 | 12 | 41 | 42 | 43) || super::twilight::locked(seed) {
        return false;
    }
    let Some(tk) = temperature(seed) else {
        return false;
    };
    (240.0..=355.0).contains(&tk) && mix64(seed ^ 0x4348_494d_4552_4137) % 6 == 0
}
pub fn class_id(seed: u64) -> Option<u8> {
    modern(seed).then_some(((seed >> 40) & 255) as u8)
}
pub fn temperature(seed: u64) -> Option<f64> {
    let orbit_k = modern(seed).then_some(((seed >> 28) & 4095) as f64)?;
    // A world locked by the tide is measured in its belt.
    Some(if super::twilight::locked(seed) { super::twilight::belt_k(orbit_k) } else { orbit_k })
}
fn encode(seed: u64, class: u8, temperature: f64) -> u64 {
    MARKER
        | (u64::from(class) << 40)
        | ((temperature.clamp(35.0, 3000.0) as u64) << 28)
        | (seed & 0x0fff_ffff)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarPhysics {
    pub mass_solar: f64,
    pub luminosity_solar: f64,
    pub age_gyr: f64,
    pub metallicity_dex: f64,
}
impl StarPhysics {
    pub fn new(seed: u64, kind: StarKind) -> Self {
        let mass = match kind {
            StarKind::RedDwarf => 0.18 + p(seed, 71) * 0.40,
            StarKind::YellowDwarf => 0.75 + p(seed, 71) * 0.40,
            StarKind::BlueWhite => 1.4 + p(seed, 71) * 1.1,
        };
        let luminosity = if mass < 0.43 {
            0.23 * mass.powf(2.3)
        } else {
            mass.powf(4.0)
        };
        Self {
            mass_solar: mass,
            luminosity_solar: luminosity,
            age_gyr: (0.6 + p(seed, 72) * 9.0).min(9.5 / mass.powf(2.5)),
            metallicity_dex: -0.65 + p(seed, 73) * 1.05,
        }
    }
    pub fn snow_line_au(self) -> f64 {
        2.7 * self.luminosity_solar.sqrt()
    }
}

pub fn planets(seed: u64, star: StarPhysics, starter: bool) -> Vec<Planet> {
    let count = 4 + (mix64(seed ^ 0x0043_4f55_4e54) % 4) as usize;
    // Some compact systems, some extended systems; geometrical, non-crossing
    // spacing with modest eccentricity. Not an N-body stability proof.
    let compact = p(seed, 80) < 0.40;
    let start = if starter {
        1.0
    } else if compact {
        0.08
    } else {
        0.30
    };
    let mut a = (star.luminosity_solar.sqrt() * start).max(0.018);
    (0..count)
        .map(|index| {
            let h = mix64(seed ^ mix64(index as u64 ^ 0x504c_414e_4554));
            if index > 0 {
                a *= if compact {
                    1.65 + p(h, 81) * 0.35
                } else {
                    1.9 + p(h, 81) * 0.7
                };
            }
            let flux = star.luminosity_solar / (a * a);
            let eq = 255.0 * flux.powf(0.25);
            let beyond_ice = a > star.snow_line_au();
            let giant_chance =
                (0.10 * 10.0_f64.powf(star.metallicity_dex) * star.mass_solar.sqrt())
                    .clamp(0.02, 0.32);
            let giant = index > 0 && p(h, 82) < giant_chance && (beyond_ice || p(h, 83) < 0.12);
            let neptune = index > 0 && !giant && p(h, 84) < if beyond_ice { 0.38 } else { 0.18 };
            let wet = p(h, 85);
            let class = if starter && index == 0 {
                1
            } else if giant {
                41
            } else if neptune {
                42
            } else if eq > 1200.0 {
                9
            } else if eq > 390.0 {
                if wet > 0.65 {
                    12
                } else {
                    43
                }
            } else if eq > 300.0 {
                if wet > 0.75 {
                    12
                } else {
                    4
                }
            } else if eq > 215.0 {
                if wet < 0.25 {
                    15
                } else if wet > 0.84 {
                    2
                } else if star.mass_solar < 0.5 && a < 0.15 {
                    22
                } else {
                    1
                }
            } else if eq > 145.0 {
                if wet > 0.35 {
                    8
                } else {
                    15
                }
            } else if eq > 85.0 {
                if wet > 0.65 {
                    21
                } else {
                    6
                }
            } else {
                7
            };
            // V6: the coarse ladder above only ever reached a third of the
            // archetype table. Keep its hard physical gates (giants, magma,
            // Venusian runaway) and, for everything else, draw from every
            // class whose own thermal envelope contains this planet. The
            // envelope is the restriction matrix: an archetype can never be
            // picked for a temperature it does not support.
            let class = if matches!(class, 41 | 42 | 9 | 12 | 43) || (starter && index == 0) {
                class
            } else {
                super::planet_class::archetype_for(h, eq)
            };
            let greenhouse = match class {
                1 | 2 | 22 => 30.0,
                12 => 280.0,
                21 => 8.0,
                _ => 0.0,
            };
            let t = if starter && index == 0 {
                288.0
            } else if giant || neptune {
                // Cooling contributes to effective emission on distant gas
                // planets; stellar heating alone would make old/new giants
                // indistinguishable. This is a deliberately coarse model.
                let internal = 110.0 * (-star.age_gyr / 4.0).exp() + 25.0;
                (eq.powi(4) + internal.powi(4)).powf(0.25)
            } else {
                eq + greenhouse
            };
            let radius_earth = if giant {
                8.0 + p(h, 86) * 4.0 + 1.5 * (-star.age_gyr / 0.5).exp()
            } else if neptune {
                2.1 + p(h, 86) * 2.0
            } else if starter && index == 0 {
                0.95
            } else {
                0.35 + p(h, 86) * 1.25
            };
            let density = if giant {
                1300.0
            } else if neptune {
                1800.0
            } else if beyond_ice {
                2200.0 + p(h, 87) * 1300.0
            } else {
                3900.0 + p(h, 87) * 2000.0
            };
            let radius = radius_earth * 6_371_000.0;
            Planet {
                seed: encode(h, class, t),
                radius_m: radius,
                surface_gravity_m_s2: 4.0 / 3.0
                    * std::f64::consts::PI
                    * 6.67430e-11
                    * density
                    * radius,
                semi_major_axis_m: a * AU,
                eccentricity: p(h, 88) * 0.055,
                moon_of: None,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn v13_keeps_every_older_rule_and_v12_gains_none() {
        let (old, new) = (0xA37C_0000_0000_0001, 0xA37D_0000_0000_0001);
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12] {
            assert!(gate(old) && gate(new));
        }
        assert!(v13(new) && !v13(old));
        let trees = 0xA37E_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13] {
            assert!(gate(trees));
        }
        assert!(v14(trees) && !v14(new));
        let nests = 0xA37F_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14] {
            assert!(gate(nests));
        }
        assert!(v15(nests) && !v15(trees));
        let pipes = 0xA380_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15] {
            assert!(gate(pipes));
        }
        assert!(v16(pipes) && !v16(nests));
        let dusk = 0xA381_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16] {
            assert!(gate(dusk));
        }
        assert!(v17(dusk) && !v17(pipes));
        let gardens = 0xA382_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17] {
            assert!(gate(gardens));
        }
        assert!(v18(gardens) && !v18(dusk));
        let hills = 0xA383_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18] {
            assert!(gate(hills));
        }
        assert!(v19(hills) && !v19(gardens));
        let lodes = 0xA384_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19] {
            assert!(gate(lodes));
        }
        assert!(v20(lodes) && !v20(hills));
        let arks = 0xA385_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19, v20] {
            assert!(gate(arks));
        }
        assert!(v21(arks) && !v21(lodes));
        let towns = 0xA386_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19, v20, v21] {
            assert!(gate(towns));
        }
        assert!(v22(towns) && !v22(arks));
        let ruins = 0xA387_0000_0000_0001;
        for gate in [modern, hydrology, subbiomes, geology, curated, scenic, v8, v9, v10, v11, v12, v13, v14, v15, v16, v17, v18, v19, v20, v21, v22] {
            assert!(gate(ruins));
        }
        assert!(v23(ruins) && !v23(towns));
    }

    #[test]
    fn v10_planets_draw_their_own_structure_count_and_v9_never_changes() {
        let densities: Vec<f64> = (0..400).map(|i| structure_density(V10_MARKER | i)).collect();
        assert!(densities.iter().any(|&d| d == 0.0), "some worlds have no structures");
        assert!(densities.iter().any(|&d| d > 0.6), "some worlds are dense");
        let kept = |planet: u64| (0..2000).filter(|&h| structure_keep(planet, mix64(h))).count();
        let (sparse, dense) = (V10_MARKER | 3, (0..400).map(|i| V10_MARKER | i).max_by(|a, b| structure_density(*a).total_cmp(&structure_density(*b))).unwrap());
        assert!(kept(dense) > kept(sparse));
        assert_eq!(kept(V9_MARKER | 3), 2000, "v9 keeps every site");
    }
    #[test]
    fn giant_planets_are_orbital_destinations_not_fake_rocky_worlds() {
        let world = (0..300)
            .find_map(|seed| {
                planets(seed, StarPhysics::new(seed, StarKind::YellowDwarf), false)
                    .into_iter()
                    .find(|p| p.class().id == 41)
            })
            .unwrap();
        assert!(!world.landable());
        let generator = super::super::planet::PlanetGenerator::new(world.seed);
        let pos = crate::voxel::cubesphere::Grid::new(world.radius_m)
            .chunk(glam::DVec3::X * world.radius_m);
        let chunk = crate::voxel::chunk::ChunkData::generate(pos, &generator, world.radius_m);
        assert!(chunk
            .voxels()
            .iter()
            .all(|voxel| *voxel == crate::voxel::block::Voxel::AIR));
        let mut game = crate::game::Game::new(world, 123);
        game.park_in_orbit();
        assert!(!game.begin_transfer(true));
        assert!(game.transfer.is_none());
    }
    #[test]
    fn architectures_are_repeatable_ordered_and_have_diverse_families() {
        let mut giants = 0;
        let mut ice = 0;
        for seed in 0..200 {
            let star = StarPhysics::new(seed, StarKind::YellowDwarf);
            let worlds = planets(seed, star, false);
            assert_eq!(worlds, planets(seed, star, false));
            for pair in worlds.windows(2) {
                assert!(
                    pair[0].semi_major_axis_m * (1.0 + pair[0].eccentricity)
                        < pair[1].semi_major_axis_m * (1.0 - pair[1].eccentricity)
                );
            }
            for world in worlds {
                assert!(modern(world.seed));
                assert!(world.surface_gravity_m_s2.is_finite() && world.surface_gravity_m_s2 > 0.0);
                giants += usize::from(world.class().id == 41);
                ice += usize::from(matches!(world.class().id, 6..=8 | 21));
            }
            let home = &planets(seed, star, true)[0];
            assert_eq!(home.class().id, 1);
            assert_eq!(temperature(home.seed), Some(288.0));
        }
        assert!(giants > 10 && ice > 10);
    }
}
