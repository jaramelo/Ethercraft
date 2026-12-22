//! Worldgen v10 · scale and space: planet sizes, rogue and legend worlds,
//! rings with shadow, asteroid belts, companion stars and comets. Orbits stay
//! planar two-body Kepler; inclination and epoch are visual only (no N-body).
use super::v10::{on, unit, Feature};
use crate::core::seed::mix64;
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SizeClass {
    Dwarf,
    Small,
    Standard,
    Large,
}

impl SizeClass {
    pub const fn label(self) -> &'static str {
        match self {
            SizeClass::Dwarf => "planeta-anão",
            SizeClass::Small => "mundo pequeno",
            SizeClass::Standard => "mundo padrão",
            SizeClass::Large => "mundo grande",
        }
    }
}

const fn giant(class: u8) -> bool {
    matches!(class, 41 | 42)
}

/// Smaller worlds are the new tone: closer horizon, more intimate maps.
/// Smallest radius the chunk planner and structures accept.
pub const MIN_RADIUS_M: f64 = 650_000.0;

pub fn size_class(seed: u64) -> SizeClass {
    let class = super::planet_class::class_of(seed).id;
    if !on(seed, Feature::Space) || giant(class) {
        return SizeClass::Standard;
    }
    match unit(seed, 0x5349_5a45) {
        r if r < 0.16 => SizeClass::Dwarf,
        r if r < 0.58 => SizeClass::Small,
        r if r < 0.92 => SizeClass::Standard,
        _ => SizeClass::Large,
    }
}

/// Radius multiplier applied once when the system is built. Dwarfs stay above
/// ~700 km so the chunk planner keeps whole patches.
pub fn radius_factor(seed: u64) -> f64 {
    let r = unit(seed, 0x5241_4449);
    match size_class(seed) {
        SizeClass::Dwarf => 0.22 + r * 0.12,
        SizeClass::Small => 0.45 + r * 0.20,
        SizeClass::Standard => 1.0,
        SizeClass::Large => 1.15 + r * 0.25,
    }
}

/// Cold, starless wanderer: only icy classes can be rogues (their own thermal
/// envelope already fits a world heated from inside).
pub fn is_rogue(seed: u64) -> bool {
    let class = super::planet_class::class_of(seed).id;
    on(seed, Feature::Space)
        && matches!(class, 5 | 6 | 7 | 8 | 21 | 38 | 59)
        && mix64((seed & 0x0fff_ffff) ^ 0x524f_4755_45) % 9 == 0
}

/// Geothermal glow that replaces starlight on a rogue (0..1, art scale).
pub fn internal_glow(seed: u64) -> f64 {
    if is_rogue(seed) {
        0.08 + unit(seed, 0x474c_4f57) * 0.07
    } else {
        0.0
    }
}

/// One per region at most, catalogued in the dossier.
pub fn is_legend(seed: u64) -> bool {
    on(seed, Feature::Space)
        && !giant(super::planet_class::class_of(seed).id)
        && mix64(seed ^ 0x4c45_4745_4e44) % 1400 == 0
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// In planet radii.
    pub inner: f64,
    pub outer: f64,
    pub normal: DVec3,
    pub color: [f32; 3],
    pub opacity: f32,
}

pub fn ring(seed: u64) -> Option<Ring> {
    if !on(seed, Feature::Space) {
        return None;
    }
    let class = super::planet_class::class_of(seed).id;
    let chance = match class {
        41 => 0.7,
        42 => 0.4,
        _ => 0.05,
    };
    if unit(seed, 0x5249_4e47) >= chance {
        return None;
    }
    let tilt = (unit(seed, 0x5449_4c54) - 0.5) * 0.9;
    let spin = unit(seed, 0x5350_494e) * std::f64::consts::TAU;
    let normal = DVec3::new(tilt.sin() * spin.cos(), tilt.cos(), tilt.sin() * spin.sin()).normalize();
    let inner = 1.25 + unit(seed, 0x494e) * 0.4;
    let icy = unit(seed, 0x4943_59) < 0.6;
    Some(Ring {
        inner,
        outer: inner + 0.6 + unit(seed, 0x4f55_54) * 1.1,
        normal,
        color: if icy { [0.86, 0.84, 0.8] } else { [0.62, 0.5, 0.4] },
        opacity: 0.35 + unit(seed, 0x4f50) as f32 * 0.5,
    })
}

/// Fraction of starlight a ring blocks at `point` (planet-centred, metres):
/// the sun ray crosses the ring plane between the inner and outer edges.
pub fn ring_shadow(ring: &Ring, radius_m: f64, point: DVec3, sun: DVec3) -> f64 {
    let denom = sun.dot(ring.normal);
    if denom.abs() < 1e-4 {
        return 0.0;
    }
    let t = -point.dot(ring.normal) / denom;
    if t <= 0.0 {
        return 0.0;
    }
    let hit = (point + sun * t).length() / radius_m;
    if hit >= ring.inner && hit <= ring.outer {
        f64::from(ring.opacity) * (1.0 - (hit - ring.inner) / (ring.outer - ring.inner) * 0.4)
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GiantBands {
    pub bands: u8,
    pub storm_latitude: f64,
    pub storm_size: f64,
    /// Habitable cloud deck altitude (km above the 1 bar level), rare.
    pub habitable_layer_km: Option<f64>,
}

pub fn giant_bands(seed: u64) -> Option<GiantBands> {
    if !on(seed, Feature::Space) || !giant(super::planet_class::class_of(seed).id) {
        return None;
    }
    Some(GiantBands {
        bands: 6 + (mix64(seed ^ 0x4241_4e44) % 12) as u8,
        storm_latitude: (unit(seed, 0x5354_4f52) - 0.5) * 1.2,
        storm_size: 0.03 + unit(seed, 0x5353) * 0.12,
        habitable_layer_km: (unit(seed, 0x4841_4249) < 0.06).then(|| 40.0 + unit(seed, 0x4b4d) * 60.0),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub inner_au: f64,
    pub outer_au: f64,
    pub icy: bool,
    pub density: f64,
}

/// Belts fill wide gaps between consecutive planets (never a planet's orbit).
pub fn belts(system_seed: u64, planets: &[super::planet::Planet]) -> Vec<Belt> {
    let au = super::formation::AU;
    let mut orbits: Vec<(f64, f64)> = planets
        .iter()
        .filter(|p| p.moon_of.is_none())
        .map(|p| (p.semi_major_axis_m / au, p.eccentricity))
        .collect();
    if orbits.first().is_none_or(|_| !planets.iter().any(|p| on(p.seed, Feature::Space))) {
        return Vec::new();
    }
    orbits.sort_by(|a, b| a.0.total_cmp(&b.0));
    orbits
        .windows(2)
        .enumerate()
        .filter_map(|(i, w)| {
            let (a, ea) = w[0];
            let (b, eb) = w[1];
            let lo = a * (1.0 + ea) * 1.15;
            let hi = b * (1.0 - eb) * 0.87;
            let h = mix64(system_seed ^ (i as u64) ^ 0x4245_4c54);
            // Orbits are at most 1.9x apart, 1.44x once the margins are taken.
            (hi / lo > 1.15 && h % 3 == 0).then(|| Belt {
                inner_au: lo + (hi - lo) * 0.2,
                outer_au: lo + (hi - lo) * 0.6,
                icy: b > 3.0,
                density: 0.3 + unit(h, 1) * 0.7,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Companion {
    pub kind: super::star_system::StarKind,
    pub separation_au: f64,
    /// Fixed sky direction offset from the primary (radians).
    pub azimuth: f64,
    pub elevation: f64,
    pub brightness: f64,
}

/// Binary (24%) and triple (6%) systems. Companions are wide (S-type), so the
/// two-body planet orbits stay stable by construction.
pub fn companions(system_seed: u64, v10_system: bool, outer_au: f64) -> Vec<Companion> {
    if !v10_system {
        return Vec::new();
    }
    let r = unit(system_seed, 0x4249_4e41);
    let n = if r < 0.06 { 2 } else if r < 0.30 { 1 } else { 0 };
    (0..n)
        .map(|i| {
            let h = mix64(system_seed ^ 0x434f_4d50 ^ i as u64);
            use super::star_system::StarKind::*;
            let kind = match h % 10 {
                0..=6 => RedDwarf,
                7..=8 => YellowDwarf,
                _ => BlueWhite,
            };
            let separation = (outer_au * 4.0).max(60.0) + unit(h, 1) * 900.0;
            Companion {
                kind,
                separation_au: separation,
                azimuth: unit(h, 2) * std::f64::consts::TAU,
                elevation: (unit(h, 3) - 0.5) * 0.5,
                brightness: (40.0 / separation).clamp(0.04, 0.6),
            }
        })
        .collect()
}

/// A companion is a binary pair when the system has one, triple with two.
pub fn multiplicity(companions: &[Companion]) -> &'static str {
    match companions.len() {
        0 => "estrela única",
        1 => "sistema binário",
        _ => "sistema triplo",
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comet {
    pub perihelion_au: f64,
    pub aphelion_au: f64,
    pub period_days: f64,
    pub phase: f64,
    pub interstellar: bool,
}

pub fn comets(system_seed: u64, v10_system: bool) -> Vec<Comet> {
    if !v10_system {
        return Vec::new();
    }
    let n = 1 + (mix64(system_seed ^ 0x434f_4d45) % 4) as usize;
    (0..n)
        .map(|i| {
            let h = mix64(system_seed ^ 0x4b45_504c ^ (i as u64) << 8);
            let q = 0.2 + unit(h, 1) * 1.8;
            let interstellar = unit(h, 4) < 0.08;
            Comet {
                perihelion_au: q,
                aphelion_au: if interstellar { f64::INFINITY } else { 8.0 + unit(h, 2) * 60.0 },
                period_days: 24.0 + unit(h, 3) * 90.0,
                phase: unit(h, 5),
                interstellar,
            }
        })
        .collect()
}

impl Comet {
    /// Visible tail strength (0..1) on game day `day`: bright near perihelion.
    pub fn brightness(&self, day: f64) -> f64 {
        let t = (day / self.period_days + self.phase).fract();
        let near = (-((t - 0.5) / 0.06).powi(2)).exp();
        near * (1.0 / self.perihelion_au).min(1.5) / 1.5
    }
}

/// Extra moons for v10 giants ("sem limite fixo"): copies of the formation's
/// own moons with fresh terrain seeds, so their classes keep thermal sense.
pub fn extra_moons(planets: &mut Vec<super::planet::Planet>) {
    let base: Vec<super::planet::Planet> = planets.iter().filter(|p| p.moon_of.is_some()).cloned().collect();
    for moon in base {
        if !on(moon.seed, Feature::Space) {
            continue;
        }
        let extra = mix64(moon.seed ^ 0x4d4f_4f4e) % 3;
        for k in 0..extra {
            let h = mix64(moon.seed ^ 0x4558_5452 ^ k);
            let mut copy = moon.clone();
            copy.seed = (moon.seed & 0xffff_ffff_f000_0000) | (h & 0x0fff_ffff);
            let parent = &planets[moon.moon_of.unwrap()];
            // Some moons are giants of their own, larger than small planets.
            let scale = if unit(h, 1) < 0.15 { 1.6 } else { 0.5 + unit(h, 2) * 0.8 };
            copy.radius_m = (moon.radius_m * scale).min(parent.radius_m * 0.45).max(MIN_RADIUS_M);
            copy.surface_gravity_m_s2 = moon.surface_gravity_m_s2 * copy.radius_m / moon.radius_m;
            planets.push(copy);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation, star_system::StarSystem};

    #[test]
    fn living_moons_have_life_biomes_and_fauna() {
        use super::super::{ecology, planet::PlanetGenerator, species};
        use crate::core::math::Vec3d;
        let mut living = 0;
        for moon in v10_planets(400).into_iter().filter(|p| p.moon_of.is_some() && p.landable() && ecology::biosphere(p.seed)) {
            living += 1;
            let generator = PlanetGenerator::new(moon.seed);
            let biomes: Vec<_> = (0..64)
                .map(|i| {
                    let t = f64::from(i) * 2.399;
                    let z = 1.0 - 2.0 * (f64::from(i) + 0.5) / 64.0;
                    let r = (1.0 - z * z).sqrt() * moon.radius_m;
                    generator.biome_at(Vec3d::new(t.cos() * r, t.sin() * r, z * moon.radius_m))
                })
                .collect();
            // Fauna spawns wherever its habitat tolerates the moon's air.
            let air = super::super::planet::Planet::atmosphere_from_seed(moon.seed);
            let homes = biomes
                .iter()
                .flat_map(|b| (0..3).map(move |n| species::fauna(moon.seed, *b, n)))
                .filter(|f| f.habitat.supports(air.surface_temperature_k, air.surface_pressure_pa))
                .count();
            assert!(homes > 0, "living moon {:x} class {} {:.0} K {:.0} Pa has no animal it can host", moon.seed, super::super::planet_class::class_of(moon.seed).id, air.surface_temperature_k, air.surface_pressure_pa);
        }
        assert!(living > 0, "no living moon in 400 v10 systems");
    }

    fn v10_planets(n: u64) -> Vec<super::super::planet::Planet> {
        (0..n)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x10), formation::V10, false).planets)
            .collect()
    }

    #[test]
    fn all_sixty_classes_stay_reachable_in_v10() {
        let mut seen = std::collections::HashSet::new();
        for i in 0..6000u64 {
            for p in crate::universe::star_system::StarSystem::generate_version(mix64(i ^ 0x60), crate::universe::formation::V10, false).planets {
                seen.insert(crate::universe::planet_class::class_of(p.seed).id);
            }
            if seen.len() == 60 {
                break;
            }
        }
        assert_eq!(seen.len(), 60, "unreached classes: {:?}", (1..=60).filter(|c| !seen.contains(c)).collect::<Vec<_>>());
    }

    #[test]
    fn binary_companions_sit_far_outside_the_planets() {
        let mut checked = 0;
        for i in 0..3000u64 {
            let seed = mix64(i ^ 0xb1);
            let sys = crate::universe::star_system::StarSystem::generate_version(seed, crate::universe::formation::V10, false);
            let outer = sys.planets.iter().map(|p| p.semi_major_axis_m / crate::universe::formation::AU).fold(0.0, f64::max);
            for c in companions(seed, true, outer) {
                // S-type stability (Holman & Wiegert): planets inside ~0.2 of the binary separation.
                assert!(outer < 0.25 * c.separation_au, "outer {outer} AU vs companion at {} AU", c.separation_au);
                checked += 1;
            }
        }
        assert!(checked > 100);
    }

    #[test]
    fn rogue_worlds_get_no_starlight() {
        let rogue = (0..200_000u64)
            .map(|i| crate::universe::formation::V10_MARKER | (5 << 40) | (288 << 28) | i)
            .find(|s| is_rogue(*s))
            .expect("no rogue seed");
        let mut env = crate::simulation::environment::Environment::new(rogue);
        for f in [0.0, 0.25, 0.5, 0.75] {
            env.set_day_fraction(f, [1.0, 0.0, 0.0]);
            assert!(env.sun_elevation([1.0, 0.0, 0.0]) < 0.0);
        }
        let light = crate::rendering::sky_profile::SkyProfile::starlight_for(rogue, [1.0; 3]);
        assert!(light.iter().all(|c| *c < 0.2) && light[0] > 0.0, "{light:?}");
        assert_eq!(crate::rendering::sky_profile::SkyProfile::starlight_for(288 << 28, [1.0; 3]), [1.0; 3]);
    }

    #[test]
    fn sizes_rogues_rings_and_legends_appear_in_a_large_sample() {
        let worlds = v10_planets(1500);
        let sizes: std::collections::HashSet<_> = worlds.iter().map(|p| size_class(p.seed) as u8).collect();
        assert_eq!(sizes.len(), 4);
        assert!(worlds.iter().any(|p| is_rogue(p.seed)), "no rogue world");
        assert!(worlds.iter().any(|p| ring(p.seed).is_some()));
        assert!(worlds.iter().all(|p| p.radius_m > 600_000.0), "a world too small for the planner");
        let legends = (0..4_000_000u64)
            .step_by(97)
            .filter(|s| is_legend(formation::V10_MARKER | (1 << 40) | (288 << 28) | s))
            .count();
        assert!(legends > 0, "no legend world");
    }

    #[test]
    fn ring_shadow_falls_only_behind_the_ring() {
        let ring = Ring { inner: 1.3, outer: 2.2, normal: DVec3::Y, color: [1.0; 3], opacity: 0.8 };
        let r = 1000.0;
        // Sun low over the ring plane, point below it: the ray crosses the ring.
        let sun = DVec3::new(1.0, 0.25, 0.0).normalize();
        assert_eq!(ring_shadow(&ring, r, DVec3::new(0.0, r, 0.0), sun), 0.0, "no ring between sunlit pole and sun");
        let point = DVec3::new(0.0, -0.4 * r, 0.9 * r);
        let towards = (DVec3::new(1.7 * r, 0.0, 0.9 * r) - point).normalize();
        assert!(ring_shadow(&ring, r, point, towards) > 0.0);
        assert_eq!(ring_shadow(&ring, r, point, -towards), 0.0);
    }

    #[test]
    fn binary_systems_keep_stable_planet_orbits() {
        let mut binaries = 0;
        for s in 0..400u64 {
            let system = StarSystem::generate_version(mix64(s ^ 0xB1), formation::V10, false);
            let outer = system.planets.iter().map(|p| p.semi_major_axis_m).fold(0.0, f64::max) / formation::AU;
            let c = companions(system.system_seed, true, outer);
            binaries += usize::from(!c.is_empty());
            // S-type stability: companion well beyond the outermost orbit.
            for k in &c {
                assert!(k.separation_au > outer * 3.0);
            }
        }
        assert!(binaries > 40);
    }

    #[test]
    fn comets_peak_once_per_period() {
        let c = comets(77, true)[0];
        let peak = (0..2000).map(|d| c.brightness(d as f64 * c.period_days / 1000.0)).fold(0.0, f64::max);
        assert!(peak > 0.1);
    }
}
