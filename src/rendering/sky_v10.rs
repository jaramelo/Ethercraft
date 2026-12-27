//! Worldgen v10 sky bodies: companion suns of binary/triple systems, a comet
//! with its tail when one is near perihelion, and the v10 aurora strength.
//! Packed as seven vec4 after the base atmosphere uniform.
use crate::universe::{atmosphere_v10, formation, space_v10, star_system::StarKind};
use glam::DVec3;

pub const SLOTS: usize = 9;

fn tint(kind: StarKind) -> [f32; 3] {
    match kind {
        StarKind::RedDwarf => [1.0, 0.55, 0.34],
        StarKind::YellowDwarf => [1.0, 0.96, 0.86],
        StarKind::BlueWhite => [0.82, 0.91, 1.0],
    }
}

/// `world_sun` and `basis` as the viewport uses them; `day` in game days.
pub fn extras(system_seed: u64, planet_seed: u64, world_sun: DVec3, basis: (DVec3, DVec3, DVec3), day: f64) -> [[f32; 4]; SLOTS] {
    let mut out = [[0.0f32; 4]; SLOTS];
    out[6][0] = -1.0; // legacy aurora
    if !formation::v10(planet_seed) {
        return out;
    }
    let local = |w: DVec3| [w.dot(basis.0) as f32, w.dot(basis.1) as f32, w.dot(basis.2) as f32];
    let sun = world_sun.normalize_or_zero();
    let right = sun.any_orthonormal_vector();
    let up = sun.cross(right);
    for (i, c) in space_v10::companions(system_seed, true, 40.0).iter().take(2).enumerate() {
        // Visual only: a fixed angular offset from the primary.
        let theta = 0.25 + (c.elevation.abs() + 0.1) * 1.4;
        let d = sun * theta.cos() + (right * c.azimuth.cos() + up * c.azimuth.sin()) * theta.sin();
        let l = local(d);
        out[i * 2] = [l[0], l[1], l[2], c.brightness as f32];
        let t = tint(c.kind);
        out[i * 2 + 1] = [t[0], t[1], t[2], 0.0];
    }
    for (k, comet) in space_v10::comets(system_seed, true).iter().enumerate() {
        let phase = (day / comet.period_days + comet.phase).rem_euclid(1.0);
        let near = 1.0 - (phase.min(1.0 - phase) / 0.12);
        if near <= 0.0 {
            continue;
        }
        let h = crate::core::seed::mix64(system_seed ^ 0x4341_5544 ^ k as u64);
        let a = (h % 6283) as f64 / 1000.0;
        let z = ((h >> 16) % 1000) as f64 / 1000.0 * 1.2 - 0.6;
        let head = DVec3::new((1.0 - z * z).sqrt() * a.cos(), z, (1.0 - z * z).sqrt() * a.sin());
        let tail = (head - sun * 0.6).normalize_or_zero();
        let l = local(head);
        let tl = local(tail);
        let strength = (near * (1.2 / comet.perihelion_au).min(1.5)) as f32;
        out[4] = [l[0], l[1], l[2], strength];
        out[5] = [tl[0], tl[1], tl[2], 0.10 + 0.12 * near as f32];
        break;
    }
    out[6][0] = atmosphere_v10::aurora_strength(planet_seed).unwrap_or(0.0);
    if let Some(r) = space_v10::ring(planet_seed) {
        let n = local(r.normal);
        out[7] = [n[0], n[1], n[2], r.opacity];
        out[8] = [r.inner as f32, r.outer as f32, if r.color[0] > 0.8 { 1.0 } else { 0.0 }, 0.0];
    }
    out
}

/// Sunlight left during a v10 eclipse: on a calendar eclipse day the moon
/// covers the sun around midday (day fraction 0.42..0.58), 8 % at totality.
pub fn eclipse_light(planet_seed: u64, has_moon: bool, day: f64) -> f32 {
    use crate::universe::atlas::{happens, SkyEvent};
    if !happens(planet_seed, has_moon, false, SkyEvent::Eclipse, day.floor() as i64) {
        return 1.0;
    }
    let x = ((day.rem_euclid(1.0) - 0.5) / 0.08).abs();
    if x >= 1.0 {
        1.0
    } else {
        let t = 1.0 - x;
        (1.0 - 0.92 * t * t * (3.0 - 2.0 * t)) as f32
    }
}

/// Sunlight left after the ring's shadow at `position` (planet-centred m).
pub fn ring_light(planet_seed: u64, radius_m: f64, position: DVec3, world_sun: DVec3) -> f32 {
    space_v10::ring(planet_seed).map_or(1.0, |r| 1.0 - space_v10::ring_shadow(&r, radius_m, position, world_sun.normalize_or_zero()) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn v9_sky_gets_nothing_and_binaries_get_a_second_sun() {
        let basis = (DVec3::X, DVec3::Y, DVec3::Z);
        let none = extras(7, 288 << 28, DVec3::Y, basis, 0.0);
        assert!(none[..6].iter().all(|v| v[3] == 0.0) && none[6][0] < 0.0);
        let seed = V10_MARKER | (2 << 40) | (288 << 28) | 1;
        let binary = (0..400u64).find(|s| !space_v10::companions(*s, true, 40.0).is_empty()).unwrap();
        let sky = extras(binary, seed, DVec3::Y, basis, 0.0);
        assert!(sky[0][3] > 0.0);
        let d = glam::Vec3::new(sky[0][0], sky[0][1], sky[0][2]);
        assert!((d.length() - 1.0).abs() < 1e-3 && d.dot(glam::Vec3::Y) < 0.999, "companion on top of the sun");
        let comet_day = (0..2000).map(|d| d as f64 * 0.5).find(|d| extras(binary, seed, DVec3::Y, basis, *d)[4][3] > 0.0);
        assert!(comet_day.is_some(), "no comet visible over 1000 days");
        // A ringed world packs its ring and dims the sun inside its shadow.
        let ringed = (0..20_000u64)
            .map(|i| V10_MARKER | (41 << 40) | (288 << 28) | i)
            .find(|s| space_v10::ring(*s).is_some())
            .unwrap();
        assert!(extras(binary, ringed, DVec3::Y, basis, 0.0)[7][3] > 0.0);
        let r = space_v10::ring(ringed).unwrap();
        let radius = 1_000.0;
        let shaded = (0..2000).find_map(|k| {
            let a = k as f64 * 0.0031;
            let sun = DVec3::new(a.cos(), a.sin() * 0.4, a.sin()).normalize();
            let p = -r.normal * radius;
            (ring_light(ringed, radius, p, sun) < 0.99).then_some(())
        });
        assert!(shaded.is_some(), "ring never shades the surface");
    }
}

#[cfg(test)]
mod eclipse_tests {
    use super::*;
    use crate::universe::{atlas, formation::V10_MARKER};

    #[test]
    fn announced_eclipse_darkens_the_sun_that_day() {
        let seed = (0..500u64)
            .map(|i| V10_MARKER | (2 << 40) | (288 << 28) | i)
            .find(|s| atlas::calendar(*s, true, false, 0, 200).iter().any(|e| e.1 == atlas::SkyEvent::Eclipse))
            .expect("no eclipse world");
        let (day, _) = *atlas::calendar(seed, true, false, 0, 200).iter().find(|e| e.1 == atlas::SkyEvent::Eclipse).unwrap();
        assert!(eclipse_light(seed, true, day as f64 + 0.5) < 0.1);
        assert_eq!(eclipse_light(seed, true, day as f64 + 0.1), 1.0);
        assert_eq!(eclipse_light(seed, false, day as f64 + 0.5), 1.0, "moonless world eclipsed");
    }
}

#[cfg(test)]
mod shader_tests {
    /// Every WGSL shader parses and validates, so a shader edit can never
    /// crash the game at pipeline creation.
    #[test]
    fn all_shaders_validate() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/shaders");
        let mut checked = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "wgsl") {
                let mut src = std::fs::read_to_string(&path).unwrap();
                if src.starts_with("// needs sunlight.wgsl") {
                    src.insert_str(0, include_str!("../../assets/shaders/sunlight.wgsl"));
                }
                let module = naga::front::wgsl::parse_str(&src)
                    .unwrap_or_else(|e| panic!("{}: {}", path.display(), e.emit_to_string(&src)));
                naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::all())
                    .validate(&module)
                    .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                checked += 1;
            }
        }
        assert!(checked >= 9);
    }
}
