//! Art-directed scattering families, deterministically derived from the
//! planet seed and pressure. Colors describe aerosol mixtures, not a claim of
//! spectroscopically calibrated atmospheric chemistry.
use crate::{core::seed::mix64, universe::planet::Planet};
use glam::Vec3;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SkyProfile {
    pub name: &'static str,
    pub zenith: [f32; 3],
    pub horizon: [f32; 3],
    pub rayleigh: [f32; 3],
    pub aerosol: [f32; 3],
    pub pressure: f32,
    pub scale_height: f32,
}
/// Hue (0..1) of the ground patches: across the wheel from the horizon, so
/// sky, rock and patches make three clear colours on every world.
pub fn ground_accent(horizon: [f32; 3]) -> f32 {
    let [r, g, b] = horizon;
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let span = (max - min).max(1.0e-4);
    let hue = if max == r {
        (g - b) / span
    } else if max == g {
        2.0 + (b - r) / span
    } else {
        4.0 + (r - g) / span
    } / 6.0;
    (hue + 0.42).rem_euclid(1.0).max(0.001)
}

impl SkyProfile {
    /// Art-directed stellar spectrum shared by sky and terrain lighting.
    pub fn stellar_light(
        kind: crate::universe::star_system::StarKind,
        elevation: f32,
        pressure: f32,
    ) -> [f32; 3] {
        use crate::universe::star_system::StarKind;
        let spectrum = match kind {
            StarKind::RedDwarf => Vec3::new(1.0, 0.55, 0.34),
            StarKind::YellowDwarf => Vec3::new(1.0, 0.96, 0.86),
            StarKind::BlueWhite => Vec3::new(0.82, 0.91, 1.0),
        };
        let warm = (1.0 - elevation.max(0.0) / 0.4).clamp(0.0, 1.0) * pressure.clamp(0.0, 1.0);
        (spectrum * Vec3::new(1.0, 1.0 - warm * 0.42, 1.0 - warm * 0.70)).to_array()
    }
    /// Starlight reaching `planet_seed`: zero on a v10 rogue, whose only
    /// light is a faint geothermal glow.
    pub fn starlight_for(planet_seed: u64, light: [f32; 3]) -> [f32; 3] {
        if crate::universe::space_v10::is_rogue(planet_seed) {
            let g = crate::universe::space_v10::internal_glow(planet_seed) as f32;
            [g * 0.9, g * 0.35, g * 0.2]
        } else {
            light
        }
    }
    pub fn for_planet(planet: &Planet) -> Self {
        let air = planet.atmosphere();
        // Visual cap: scattering is tuned near 1 atm and saturates above 2.
        let pressure = ((air.surface_pressure_pa / 101325.0) as f32).min(2.0);
        let family = if pressure < 0.01 {
            5
        } else if crate::universe::formation::is_flesh_world(planet.seed) {
            6
        } else if crate::universe::formation::v8(planet.seed) {
            // v8: every class has an explicit air chemistry (no random pick).
            match planet.class().id {
                9 | 10 | 26 | 28 | 40 | 43 | 60 => 7,
                19 | 21 | 37 => 8,
                16 | 31 => 9,
                5 | 6 | 7 | 8 | 38 | 47 | 50 | 59 => 10,
                57 => 11,
                11 | 23 | 24 | 27 | 30 => 3,
                17 | 18 | 20 | 25 | 39 | 55 => 4,
                1 | 2 | 3 | 22 | 29 | 33 | 44 | 46 | 48 | 49 | 51 | 54 | 56 => 0,
                12 | 13 | 14 | 15 | 32 | 34 | 35 | 36 | 45 | 52 | 53 | 58 => 1,
                _ => 2,
            }
        } else {
            match planet.class().id {
                // The class decides the air's chemistry where it is obvious.
                9 | 10 | 12 | 19 | 26 | 28 | 32 | 35 | 40 => 1,
                5 | 6 | 7 | 21 | 38 | 36 => 2,
                11 | 23 | 27 | 30 => 3,
                17 | 18 | 25 | 39 => 4,
                1 | 2 | 3 | 22 | 29 | 33 => 0,
                _ => (mix64(planet.seed ^ 0x534b_5943_4f4c) % 5) as usize,
            }
        };
        let (name, zenith, horizon, rayleigh, aerosol) = match family {
            0 => (
                "Azul de silicatos",
                [0.10, 0.30, 0.66],
                [0.52, 0.68, 0.82],
                [0.36, 0.65, 1.0],
                [0.8, 0.9, 1.0],
            ),
            1 => (
                "Âmbar de poeira",
                [0.36, 0.16, 0.065],
                [0.88, 0.54, 0.23],
                [1.0, 0.52, 0.22],
                [1.0, 0.64, 0.32],
            ),
            2 => (
                "Violeta de aerossol",
                [0.23, 0.12, 0.48],
                [0.67, 0.47, 0.73],
                [0.74, 0.38, 1.0],
                [0.85, 0.59, 0.90],
            ),
            3 => (
                "Turquesa de névoa",
                [0.045, 0.31, 0.32],
                [0.43, 0.74, 0.63],
                [0.25, 1.0, 0.82],
                [0.65, 1.0, 0.80],
            ),
            4 => (
                "Rosa mineral",
                [0.35, 0.14, 0.23],
                [0.84, 0.59, 0.52],
                [1.0, 0.40, 0.62],
                [1.0, 0.75, 0.61],
            ),
            6 => (
                "Névoa Hemoglobínica Quimera",
                [0.28, 0.05, 0.08],
                [0.78, 0.28, 0.26],
                [1.0, 0.28, 0.32],
                [0.95, 0.52, 0.48],
            ),
            // —— v8 families ——
            7 => (
                "Cinza vulcânico",
                [0.20, 0.12, 0.09],
                [0.60, 0.40, 0.31],
                [1.0, 0.55, 0.36],
                [0.72, 0.58, 0.50],
            ),
            8 => (
                "Laranja de tolinas",
                [0.40, 0.22, 0.05],
                [0.86, 0.58, 0.26],
                [1.0, 0.62, 0.22],
                [1.0, 0.72, 0.36],
            ),
            9 => (
                "Verde ionizado",
                [0.04, 0.20, 0.11],
                [0.40, 0.72, 0.48],
                [0.40, 1.0, 0.56],
                [0.60, 1.0, 0.66],
            ),
            10 => (
                "Azul glacial",
                [0.12, 0.28, 0.50],
                [0.72, 0.85, 0.93],
                [0.50, 0.80, 1.0],
                [0.86, 0.94, 1.0],
            ),
            11 => (
                "Tempestade de chumbo",
                [0.11, 0.12, 0.15],
                [0.38, 0.40, 0.45],
                [0.50, 0.56, 0.72],
                [0.70, 0.72, 0.78],
            ),
            _ => (
                "Exosfera tênue",
                [0.005, 0.009, 0.018],
                [0.08, 0.10, 0.15],
                [0.36, 0.65, 1.0],
                [0.8, 0.9, 1.0],
            ),
        };
        // v10: the sky colour follows the gas mix (methane, sulphide, dust, O₂).
        let v10 = (family != 5 && family != 6)
            .then(|| crate::universe::atmosphere_v10::composition(planet.seed))
            .flatten();
        let (name, zenith, horizon, rayleigh, aerosol) = match v10 {
            Some(c) => {
                let (z, h, r, a) = crate::universe::atmosphere_v10::sky_colors(&c);
                (crate::universe::atmosphere_v10::sky_name(&c), z, h, r, a)
            }
            None => (name, zenith, horizon, rayleigh, aerosol),
        };
        Self {
            name,
            zenith,
            horizon,
            rayleigh,
            aerosol,
            pressure,
            scale_height: air.scale_height_m as f32,
        }
    }
    pub fn fog_color(self, daylight: f32, elevation: f32, weather: f32) -> [f32; 3] {
        let dusk = (-elevation * elevation / 0.018).exp();
        let base = Vec3::from_array(self.horizon).lerp(Vec3::new(0.65, 0.29, 0.12), dusk * 0.55);
        (base * (daylight.sqrt() * 0.65 + dusk * 0.12) * (1.0 - weather * 0.2)
            + Vec3::new(0.0015, 0.0025, 0.006))
        .to_array()
    }
    pub fn ambient(self, daylight: f32) -> [f32; 3] {
        // Skylight fills the shadows with the sky's own hue. Around 1:2 of
        // the direct sun at noon: shaded faces read as cool, not black.
        // Half the sky's hue, half neutral: shaded earth stays brown, with
        // only a cool cast, instead of turning slate.
        let sky = Vec3::from_array(self.zenith).normalize_or_zero();
        let tint = sky * 0.5 + Vec3::splat(0.577) * 0.5;
        // Night floor: a cool moonlight the eye can still read terrain by,
        // as in Minecraft's surface nights (0.024..0.056 rendered black).
        // By day the floor stays low so shadows keep their depth.
        let day = daylight.clamp(0.0, 1.0).sqrt();
        let floor = Vec3::new(0.13, 0.15, 0.22).lerp(Vec3::new(0.024, 0.032, 0.056), day);
        (tint * 0.62 * day + floor)
        .to_array()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_accent_sits_across_from_the_sky() {
        let amber = ground_accent([0.88, 0.54, 0.23]);
        assert!((0.4..0.6).contains(&amber), "dusty sky, blue-green patches: {amber}");
        let blue = ground_accent([0.52, 0.68, 0.82]);
        assert!(!(0.2..0.9).contains(&blue), "blue sky, warm patches: {blue}");
    }
    #[test]
    fn stellar_spectra_differ_and_only_atmospheres_redden_sunset() {
        use crate::universe::star_system::StarKind::*;
        let red = SkyProfile::stellar_light(RedDwarf, 0.8, 1.0);
        let blue = SkyProfile::stellar_light(BlueWhite, 0.8, 1.0);
        assert!(red[0] > red[2]);
        assert!(blue[2] > blue[0]);
        let noon = SkyProfile::stellar_light(YellowDwarf, 0.8, 1.0);
        let dusk = SkyProfile::stellar_light(YellowDwarf, 0.0, 1.0);
        assert!(dusk[2] < noon[2] && dusk[1] < noon[1]);
        assert_eq!(
            SkyProfile::stellar_light(YellowDwarf, 0.0, 0.0),
            SkyProfile::stellar_light(YellowDwarf, 0.8, 0.0)
        );
    }
    #[test]
    fn v8_classes_get_their_family_sky() {
        use crate::universe::star_system::StarSystem;
        let mut seen = std::collections::HashMap::new();
        for s in 0..3000u64 {
            for planet in StarSystem::generate_version(mix64(s ^ 0x5C), 8, false).planets {
                if planet.atmosphere().surface_pressure_pa < 0.01 * 101_325.0
                    || crate::universe::formation::is_flesh_world(planet.seed)
                {
                    continue;
                }
                let name = SkyProfile::for_planet(&planet).name;
                seen.entry(planet.class().id).or_insert(name);
                // Deterministic per class: never a random pick on v8.
                assert_eq!(seen[&planet.class().id], name, "class {}", planet.class().id);
            }
        }
        for (class, name) in [(9, "Cinza vulcânico"), (21, "Laranja de tolinas"), (16, "Verde ionizado"), (7, "Azul glacial"), (57, "Tempestade de chumbo")] {
            if let Some(found) = seen.get(&class) {
                assert_eq!(*found, name, "class {class}");
            }
        }
        let families: std::collections::HashSet<_> = seen.values().collect();
        assert!(families.len() >= 9, "only {} sky families on v8", families.len());
    }

    #[test]
    fn families_are_deterministic_varied_and_night_is_dark() {
        let mut names = std::collections::HashSet::new();
        for seed in 0..80 {
            let planet = Planet::generate(seed, 0);
            let p = SkyProfile::for_planet(&planet);
            assert_eq!(p, SkyProfile::for_planet(&planet));
            names.insert(p.name);
            assert!(p.fog_color(0.0, -1.0, 0.0).iter().all(|c| *c < 0.01));
        }
        assert!(names.len() >= 5);
    }
}
