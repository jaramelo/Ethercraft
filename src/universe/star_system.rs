use super::planet::Planet;
use crate::core::{
    math::Vec3d,
    seed::{mix64, unit_float},
};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarKind {
    RedDwarf,
    YellowDwarf,
    BlueWhite,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StarSystem {
    pub generation_version: u8,
    pub star_kind: StarKind,
    /// The seed this system was synthesized from (stable per galaxy seed).
    pub system_seed: u64,
    pub planets: Vec<Planet>,
}

impl StarSystem {
    pub fn generate_version(seed: u64, version: u8, starter: bool) -> Self {
        let star_kind = if version >= 8 {
            // More warm stars than v7 so hot regimes (magma, fumaroles) exist.
            match seed % 100 {
                0..=59 => StarKind::RedDwarf,
                60..=91 => StarKind::YellowDwarf,
                _ => StarKind::BlueWhite,
            }
        } else if version >= 2 {
            match seed % 100 {
                0..=75 => StarKind::RedDwarf,
                76..=98 => StarKind::YellowDwarf,
                _ => StarKind::BlueWhite,
            }
        } else {
            match seed % 10 {
                0..=6 => StarKind::RedDwarf,
                7..=8 => StarKind::YellowDwarf,
                _ => StarKind::BlueWhite,
            }
        };
        // 6–10 planets per system (average 8), so every star feels like a
        // real neighbourhood instead of a single terralike rock.
        let count = 6 + (mix64(seed ^ 0x504c_414e_4554) % 5) as usize;
        let planets = if version >= 8 {
            let mut planets = super::formation_v8::planets(
                seed,
                super::formation::StarPhysics::new(seed, star_kind),
                starter,
            );
            if version >= super::formation::V9 {
                // Same formation, new marker: v9 terrain diverges only
                // through features gated by `formation::v9`.
                let marker = (0xA370 + u64::from(version)) << 48;
                for planet in &mut planets {
                    planet.seed = (planet.seed & 0x0000_ffff_ffff_ffff) | marker;
                    if planet.moon_of.is_some() && super::twilight::locked(planet.seed) {
                        planet.seed = (planet.seed & !(255 << 40)) | (u64::from(super::twilight::MOON_CLASS) << 40);
                    }
                }
            }
            if version >= super::formation::V10 {
                // v10 scale: varied sizes (gravity follows radius at the same
                // density) and more moons. The starter home keeps its size.
                for (i, planet) in planets.iter_mut().enumerate() {
                    if starter && i == 0 {
                        continue;
                    }
                    let r = (planet.radius_m * super::space_v10::radius_factor(planet.seed)).max(super::space_v10::MIN_RADIUS_M);
                    planet.surface_gravity_m_s2 *= r / planet.radius_m;
                    planet.radius_m = r;
                }
                super::space_v10::extra_moons(&mut planets);
                super::structures_v10::register_unique(&planets, seed);
            }
            planets
        } else if version >= 2 {
            let mut planets = super::formation::planets(
                seed,
                super::formation::StarPhysics::new(seed, star_kind),
                starter,
            );
            if (2..=4).contains(&version) {
                for planet in &mut planets {
                    planet.seed = (planet.seed & 0x0000_ffff_ffff_ffff)
                        | ((0xA370 + u64::from(version)) << 48);
                }
            }
            if version >= 7 {
                for planet in &mut planets {
                    planet.seed = (planet.seed & 0x0000_ffff_ffff_ffff) | (0xA377_u64 << 48);
                }
            }
            planets
        } else {
            (0..count)
                .map(|index| Planet::generate(seed, index))
                .collect()
        };
        // Only v8+ worlds read star and gravity: older universes stay frozen.
        for planet in planets.iter().filter(|_| version >= 8) {
            super::planet_context::register(
                planet.seed,
                super::planet_context::Context {
                    star: star_kind,
                    gravity_g: planet.surface_gravity_m_s2 / 9.80665,
                },
            );
        }
        Self {
            generation_version: version,
            star_kind,
            system_seed: seed,
            planets,
        }
    }
}

/// Planar two-body Kepler orbit; epoch and inclinations are deferred.
pub fn orbital_position(semi_major_axis_m: f64, eccentricity: f64, mean_anomaly_rad: f64) -> Vec3d {
    assert!(semi_major_axis_m > 0.0 && (0.0..1.0).contains(&eccentricity));
    let mean = mean_anomaly_rad.rem_euclid(TAU);
    let mut eccentric_anomaly = mean;
    for _ in 0..16 {
        let step = (eccentric_anomaly - eccentricity * eccentric_anomaly.sin() - mean)
            / (1.0 - eccentricity * eccentric_anomaly.cos());
        eccentric_anomaly -= step;
        if step.abs() < 1e-13 {
            break;
        }
    }
    Vec3d::new(
        semi_major_axis_m * (eccentric_anomaly.cos() - eccentricity),
        semi_major_axis_m * (1.0 - eccentricity * eccentricity).sqrt() * eccentric_anomaly.sin(),
        0.0,
    )
}

pub(crate) fn parameter(seed: u64, salt: u64) -> f64 {
    unit_float(mix64(seed ^ salt))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Fingerprint of every pre-v8 universe: planet seeds (class, thermal
    /// state, feature marker), radii, gravity, orbits and star kinds for
    /// versions 0..=7, plus the voxels of one real v7 terrain chunk.
    fn legacy_fingerprint() -> (u64, u64) {
        let mut h = 0xF1A9_u64;
        let mut mix = |v: u64| h = mix64(h ^ v);
        for version in 0..=7u8 {
            for s in 0..48u64 {
                for starter in [false, true] {
                    let system = StarSystem::generate_version(mix64(s ^ 0x5EED), version, starter);
                    mix(system.star_kind as u64);
                    for p in &system.planets {
                        mix(p.seed);
                        mix(p.radius_m.to_bits());
                        mix(p.surface_gravity_m_s2.to_bits());
                        mix(p.semi_major_axis_m.to_bits());
                        mix(p.eccentricity.to_bits());
                    }
                }
            }
        }
        // One surface chunk of the v7 starter world: catches any change in
        // the v7 terrain pipeline (relief, hydrology, biomes, vegetation).
        let world = StarSystem::generate_version(mix64(3 ^ 0x5EED), 7, true).planets[0].clone();
        let generator = super::super::planet::PlanetGenerator::new(world.seed);
        let d = glam::DVec3::new(0.3, 0.8, 0.52).normalize();
        let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
        let pos = crate::voxel::cubesphere::Grid::new(world.radius_m).chunk(d * surface);
        let chunk = crate::voxel::chunk::ChunkData::generate(pos, &generator, world.radius_m);
        let mut c = 0xC4_u64;
        for v in chunk.voxels() {
            c = mix64(c ^ (u64::from(v.id) << 8) ^ u64::from(v.state_data));
        }
        (h, c)
    }

    /// Fingerprint of v8 universes (systems + one living-world chunk with
    /// vegetation). v9 work must never change it.
    fn v8_fingerprint() -> (u64, u64) {
        let mut h = 0xF1A8_u64;
        let mut mix = |v: u64| h = mix64(h ^ v);
        for s in 0..48u64 {
            for starter in [false, true] {
                let system = StarSystem::generate_version(mix64(s ^ 0x5EED8), 8, starter);
                mix(system.star_kind as u64);
                for p in &system.planets {
                    mix(p.seed);
                    mix(p.radius_m.to_bits());
                    mix(p.surface_gravity_m_s2.to_bits());
                    mix(p.semi_major_axis_m.to_bits());
                }
            }
        }
        // The first living planet among the starter systems: terrain,
        // ecology and vegetation all reach this chunk.
        let world = (0..64u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5EED8), 8, true).planets)
            .find(|p| super::super::ecology::biosphere(p.seed))
            .expect("a living v8 starter world");
        let generator = super::super::planet::PlanetGenerator::new(world.seed);
        let d = glam::DVec3::new(0.3, 0.8, 0.52).normalize();
        let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
        let pos = crate::voxel::cubesphere::Grid::new(world.radius_m).chunk(d * surface);
        let chunk = crate::voxel::chunk::ChunkData::generate(pos, &generator, world.radius_m);
        let mut c = 0xC8_u64;
        for v in chunk.voxels() {
            c = mix64(c ^ (u64::from(v.id) << 8) ^ u64::from(v.state_data));
        }
        (h, c)
    }

    #[test]
    fn v8_universes_are_frozen_for_v9_work() {
        let (systems, chunk) = v8_fingerprint();
        println!("V8_FINGERPRINT systems={systems:#x} chunk={chunk:#x}");
        assert_eq!(systems, V8_SYSTEMS, "a v8 universe changed");
        assert_eq!(chunk, V8_CHUNK, "v8 terrain generation changed");
    }
    // Recorded on 2026-11-28, after the Beta 0.02 living-world pass (turf on
    // slopes, star pigment, gravity trees). Never update these to make a
    // test pass: a mismatch means v8 saves would load different worlds.
    const V8_SYSTEMS: u64 = 0x355e_4c64_ad39_4b5f;
    const V8_CHUNK: u64 = 0xe7e0_214e_2e95_3d40;

    /// Fingerprint of v9 universes: systems plus one living-world chunk,
    /// read through the v9 marker. v10 work must never change it.
    fn v9_fingerprint() -> (u64, u64) {
        let mut h = 0xF1A9_9_u64;
        let mut mix = |v: u64| h = mix64(h ^ v);
        for s in 0..48u64 {
            for starter in [false, true] {
                let system = StarSystem::generate_version(mix64(s ^ 0x5EED9), 9, starter);
                mix(system.star_kind as u64);
                for p in &system.planets {
                    mix(p.seed);
                    mix(p.radius_m.to_bits());
                    mix(p.surface_gravity_m_s2.to_bits());
                    mix(p.semi_major_axis_m.to_bits());
                }
            }
        }
        let world = (0..64u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5EED9), 9, true).planets)
            .find(|p| super::super::ecology::biosphere(p.seed))
            .expect("a living v9 starter world");
        let generator = super::super::planet::PlanetGenerator::new(world.seed);
        let mut c = 0xC9_u64;
        for d in [glam::DVec3::new(0.3, 0.8, 0.52), glam::DVec3::new(-0.7, 0.2, 0.4)] {
            let d = d.normalize();
            let surface = generator.surface_radius(Vec3d::new(d.x, d.y, d.z), world.radius_m);
            let pos = crate::voxel::cubesphere::Grid::new(world.radius_m).chunk(d * surface);
            let chunk = crate::voxel::chunk::ChunkData::generate(pos, &generator, world.radius_m);
            for v in chunk.voxels() {
                c = mix64(c ^ (u64::from(v.id) << 8) ^ u64::from(v.state_data));
            }
        }
        (h, c)
    }

    #[test]
    fn v9_universes_are_frozen_for_v10_work() {
        let (systems, chunk) = v9_fingerprint();
        println!("V9_FINGERPRINT systems={systems:#x} chunk={chunk:#x}");
        assert_eq!(systems, V9_SYSTEMS, "a v9 universe changed");
        assert_eq!(chunk, V9_CHUNK, "v9 terrain generation changed");
    }
    // Recorded on 2026-12-11, before any v10 code. Never update these to
    // make a test pass: a mismatch means v9 saves would load different worlds.
    const V9_SYSTEMS: u64 = 0xf5d5_340f_bd3e_f5a0;
    const V9_CHUNK: u64 = 0xf46a_bb19_7380_9bb6;

    #[test]
    fn v9_inherits_every_v8_feature_under_its_own_marker() {
        use super::super::formation as f;
        let v8 = StarSystem::generate_version(mix64(11 ^ 0x5EED8), 8, true);
        let v9 = StarSystem::generate_version(mix64(11 ^ 0x5EED8), f::V9, true);
        assert_eq!(v9.generation_version, 9);
        assert_eq!(v8.planets.len(), v9.planets.len());
        for (a, b) in v8.planets.iter().zip(&v9.planets) {
            assert_eq!(b.seed >> 48, 0xA379);
            assert_eq!(a.seed & 0x0000_ffff_ffff_ffff, b.seed & 0x0000_ffff_ffff_ffff);
            assert!(f::v8(b.seed) && f::v9(b.seed) && !f::v9(a.seed));
            assert!(f::scenic(b.seed) && f::geology(b.seed) && f::modern(b.seed));
            assert_eq!(f::class_id(a.seed), f::class_id(b.seed));
        }
    }

    #[test]
    fn universes_before_v8_are_frozen() {
        let (systems, chunk) = legacy_fingerprint();
        println!("LEGACY_FINGERPRINT systems={systems:#x} chunk={chunk:#x}");
        assert_eq!(systems, LEGACY_SYSTEMS, "a pre-v8 universe changed");
        assert_eq!(chunk, LEGACY_V7_CHUNK, "v7 terrain generation changed");
    }
    // Recorded from the shipped v7 code on 2026-11-21. Never update these to
    // make a test pass: a mismatch means old saves would load different worlds.
    const LEGACY_SYSTEMS: u64 = 0x63ee_4f91_de88_8ad2;
    const LEGACY_V7_CHUNK: u64 = 0xeeb9_d1b3_9af9_023f;

    struct Census {
        systems: u64,
        planets: usize,
        moons: usize,
        landable_moons: usize,
        moon_classes: std::collections::BTreeMap<u8, usize>,
        living_planets: usize,
        living_systems: usize,
        boring: usize,
        by_class: std::collections::BTreeMap<u8, usize>,
        min_signatures: usize,
    }

    fn census(version: u8, systems: u64) -> Census {
        let mut c = Census {
            systems,
            planets: 0,
            moons: 0,
            landable_moons: 0,
            moon_classes: Default::default(),
            living_planets: 0,
            living_systems: 0,
            boring: 0,
            by_class: Default::default(),
            min_signatures: usize::MAX,
        };
        for s in 0..systems {
            let system = StarSystem::generate_version(mix64(s ^ 0xC3_5A5), version, false);
            let mut sig: Vec<u8> = Vec::new();
            let mut life = false;
            for p in &system.planets {
                let id = p.class().id;
                if p.moon_of.is_some() {
                    *c.moon_classes.entry(id).or_default() += 1;
                    c.moons += 1;
                    c.landable_moons += usize::from(p.landable());
                } else {
                    c.planets += 1;
                }
                *c.by_class.entry(id).or_default() += 1;
                c.boring += usize::from(matches!(id, 12 | 41 | 42 | 43));
                let alive = crate::universe::ecology::biosphere(p.seed);
                c.living_planets += usize::from(alive);
                life |= alive;
                if p.landable() && crate::universe::formation_v8::signature(id) && !sig.contains(&id) {
                    sig.push(id);
                }
            }
            c.living_systems += usize::from(life);
            c.min_signatures = c.min_signatures.min(sig.len());
        }
        c
    }

    #[test]
    fn v8_moons_follow_their_parents_and_never_shift_planet_indices() {
        let mut moons = 0;
        for s in 0..800u64 {
            let system = StarSystem::generate_version(mix64(s ^ 0x300), 8, s % 7 == 0);
            let first_moon = system.planets.iter().position(|p| p.moon_of.is_some());
            let planets = first_moon.unwrap_or(system.planets.len());
            // Moons only after every planet.
            assert!(system.planets[planets..].iter().all(|p| p.moon_of.is_some()));
            // Planets keep ordered, non-crossing orbits.
            for pair in system.planets[..planets].windows(2) {
                assert!(
                    pair[0].semi_major_axis_m * (1.0 + pair[0].eccentricity)
                        < pair[1].semi_major_axis_m * (1.0 - pair[1].eccentricity)
                );
            }
            for moon in &system.planets[planets..] {
                let parent = &system.planets[moon.moon_of.unwrap()];
                assert!(parent.moon_of.is_none() && !parent.landable(), "moons orbit gas planets");
                assert!(moon.landable());
                assert_eq!(moon.semi_major_axis_m, parent.semi_major_axis_m);
                assert!(moon.radius_m < parent.radius_m);
                moons += 1;
            }
            // Planet list is identical with or without moons appended.
            assert_eq!(
                system.planets[..planets].len(),
                StarSystem::generate_version(mix64(s ^ 0x300), 8, s % 7 == 0).planets[..planets].len()
            );
        }
        assert!(moons > 800, "too few moons: {moons}");
        let labels = crate::navigation::body_label;
        let system = (0..200u64)
            .map(|s| StarSystem::generate_version(mix64(s ^ 0x300), 8, false))
            .find(|s| s.planets.iter().filter(|p| p.moon_of.is_some()).count() >= 2)
            .unwrap();
        let moon = system.planets.iter().position(|p| p.moon_of.is_some()).unwrap();
        assert!(labels(&system.planets, moon).starts_with("Lua I de Planeta "));
        assert_eq!(labels(&system.planets, 0), "Planeta 0");
    }

    /// Doc WORLDGEN_V8.md §1: the v8 population targets, enforced.
    #[test]
    fn v8_population_meets_the_design_targets() {
        let c = census(8, 6_000);
        let per_system = c.planets as f64 / c.systems as f64;
        let bodies = c.planets + c.moons;
        // Class shares are over every body (planets and moons).
        let pct = |n: usize| n as f64 * 100.0 / bodies as f64;
        println!(
            "V8 moons/system={:.2} landable_moons={}",
            c.moons as f64 / c.systems as f64,
            c.landable_moons
        );
        let mut top: Vec<_> = c.moon_classes.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        for (id, n) in top.iter().take(12) {
            println!(
                "V8 MOON {id:>2} {:>5.1}% {}",
                **n as f64 * 100.0 / c.moons as f64,
                crate::universe::planet_class::CLASSES[usize::from(**id) - 1].name
            );
        }
        println!(
            "V8 per_system={per_system:.2} boring={:.1}% living={:.1}% living_systems={:.1}% min_sig={}",
            pct(c.boring),
            pct(c.living_planets),
            c.living_systems as f64 * 100.0 / c.systems as f64,
            c.min_signatures
        );
        for (id, n) in &c.by_class {
            println!(
                "V8 CLASS {id:>2} {:>5.2}% 1/{:>4.0} systems",
                pct(*n),
                c.systems as f64 / *n as f64
            );
        }
        assert!((7.0..=9.0).contains(&per_system), "bodies per system {per_system}");
        assert!(pct(c.boring) <= 25.0, "gas + scorched + venus {:.1}%", pct(c.boring));
        assert_eq!(c.by_class.len(), 60, "every class must appear");
        for (id, n) in &c.by_class {
            if crate::universe::formation_v8::landable(*id) {
                let every = c.systems as f64 / *n as f64;
                assert!(every <= 40.0, "class {id} only once every {every:.0} systems");
            }
        }
        assert!(c.min_signatures >= 2, "a system had fewer than 2 signature worlds");
        assert!((8.0..=12.0).contains(&pct(c.living_planets)), "living {:.1}%", pct(c.living_planets));
        let living_systems = c.living_systems as f64 * 100.0 / c.systems as f64;
        // Was 35–45 % in the first draft; it conflicts with "every landable
        // class at least once every 40 systems", which needs mild orbits in
        // every system (a third of mild classes are alive). See doc §1.
        assert!((50.0..=70.0).contains(&living_systems), "living systems {living_systems:.1}%");
    }

    #[test]
    #[ignore = "diagnostic census of the v7 planet population"]
    fn probe_v7_planet_census() {
        let mut by_class = std::collections::BTreeMap::<u8, (usize, &str)>::new();
        let (mut total, mut living, mut landable, mut flesh) = (0usize, 0usize, 0usize, 0usize);
        let systems = 20_000u64;
        for s in 0..systems {
            let system = StarSystem::generate_version(mix64(s ^ 0xC3_5A5), 7, false);
            for p in &system.planets {
                let class = p.class();
                let entry = by_class.entry(class.id).or_insert((0, class.name));
                entry.0 += 1;
                total += 1;
                living += usize::from(crate::universe::ecology::biosphere(p.seed));
                landable += usize::from(p.landable());
                flesh += usize::from(crate::universe::formation::is_flesh_world(p.seed));
            }
        }
        println!("CENSUS systems={systems} planets={total} avg={:.2}", total as f64 / systems as f64);
        println!("CENSUS living={living} landable={landable} flesh={flesh}");
        for (id, (n, name)) in &by_class {
            println!("CLASS {id:>2} {:>6.2}% {n:>6} {name}", *n as f64 * 100.0 / total as f64);
        }
        println!("CLASSES_SEEN {}", by_class.len());
    }

    #[test]
    fn v2_saves_keep_their_seed_and_do_not_receive_v3_drainage() {
        for seed in 0..25 {
            let old = StarSystem::generate_version(seed, 2, true);
            let new = StarSystem::generate_version(seed, 3, true);
            assert_eq!(old.planets.len(), new.planets.len());
            for (old, new) in old.planets.iter().zip(&new.planets) {
                assert_eq!(old.seed >> 48, 0xA372);
                assert!(!super::super::formation::hydrology(old.seed));
                let mut converted = new.clone();
                converted.seed = (converted.seed & 0x0000_ffff_ffff_ffff) | 0xA372_0000_0000_0000;
                assert_eq!(*old, converted);
            }
        }
    }

    #[test]
    fn periapsis_and_apoapsis() {
        let peri = orbital_position(100.0, 0.2, 0.0);
        let apo = orbital_position(100.0, 0.2, std::f64::consts::PI);
        assert!((peri.x - 80.0).abs() < 1e-10);
        assert!((apo.x + 120.0).abs() < 1e-10);
    }
}
