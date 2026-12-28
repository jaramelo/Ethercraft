//! Version-seven landscape composition. All fields are continuous 3-D fields
//! on the sphere, not XZ maps; adjacent chunks share exactly the same anchors.
use crate::core::math::SameHypot;
use super::planet::value_noise;
use crate::core::math::Vec3d;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composition {
    pub grove: f64,
    pub clearing: f64,
    pub flowers: f64,
    pub blossom: bool,
}

fn smooth(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn sample(seed: u64, p: Vec3d) -> Composition {
    let n = |salt, scale| (value_noise(seed, salt, p, 1.0 / scale) + 1.0) * 0.5;
    Composition {
        grove: smooth(0.25, 0.72, n(0x4752_4f56, 80.0)),
        clearing: smooth(0.55, 0.76, n(0x4f50_454e, 45.0)),
        flowers: smooth(0.47, 0.72, n(0x424c_4f4f, 12.0)),
        blossom: n(0x5049_4e4b, 180.0) > 0.62,
    }
}

use super::plant_genome::{Crown, PlantGenome};
use glam::DVec3;

/// Precompute branches once per tree, not trigonometry for every voxel.
pub struct TreeShape {
    branches: Vec<(DVec3, DVec3)>,
    lobes: Vec<(DVec3, DVec3)>,
}

impl TreeShape {
    pub fn new(g: &PlantGenome, salt: u64) -> Self {
        let mut shape = Self {
            branches: Vec::new(),
            lobes: Vec::new(),
        };
        if !matches!(
            g.crown,
            Crown::Sphere | Crown::Umbrella | Crown::Weeping | Crown::Domed | Crown::Oval | Crown::Irregular
        ) {
            return shape;
        }
        let flat = g.crown == Crown::Umbrella || g.crown == Crown::Domed;
        for i in 0..5 {
            let angle = i as f64 * 2.39996 + (salt & 255) as f64 * 0.0245;
            let base = if flat {
                g.height_m * (0.58 + i as f64 * 0.035)
            } else {
                g.height_m * (0.50 + i as f64 * 0.042)
            };
            let (x, z) = g.trunk_center(0, base, salt);
            let start = DVec3::new(x, base, z);
            let reach = g.crown_m
                * if flat {
                    0.62 + (i % 2) as f64 * 0.16
                } else {
                    0.52 + (i % 2) as f64 * 0.16
                };
            let rise = if flat {
                (g.height_m * 0.90 - base).max(g.height_m * 0.14)
            } else if g.crown == Crown::Weeping {
                g.height_m * 0.14
            } else {
                g.height_m * 0.20
            };
            let end = start + DVec3::new(angle.cos() * reach, rise, angle.sin() * reach);
            shape.branches.push((start, end));
            shape.lobes.push((
                end + DVec3::Y * if flat { 0.35 } else { 0.45 },
                DVec3::new(
                    g.crown_m * if flat { 0.52 } else { 0.48 },
                    if flat {
                        1.18
                    } else {
                        (g.height_m * 0.16).clamp(1.5, 3.1)
                    },
                    g.crown_m * if flat { 0.52 } else { 0.48 },
                ),
            ));
        }
        shape
    }

    pub fn wood(&self, p: DVec3) -> bool {
        self.branches.iter().any(|(a, b)| {
            let d = *b - *a;
            let t = ((p - *a).dot(d) / d.length_squared()).clamp(0.0, 1.0);
            p.distance(*a + d * t) < 0.62 - t * 0.18
        })
    }

    /// Best normalized squared distance inside any secondary crown lobe (`< 1.0`).
    pub fn lobe_distance_sq(&self, p: DVec3) -> Option<f64> {
        self.lobes
            .iter()
            .map(|(center, radius)| ((p - *center) / *radius).length_squared())
            .filter(|&d2| d2 < 1.0)
            .fold(None, |best, d2| Some(best.map_or(d2, |b: f64| b.min(d2))))
    }

    /// True if `p` hangs below the outer rim of a secondary weeping lobe.
    pub fn weeping_vine(&self, p: DVec3, vines_m: f64) -> bool {
        vines_m > 0.0
            && self.lobes.iter().any(|(center, radius)| {
                let radial = ((p.x - center.x) / radius.x).same_hypot((p.z - center.z) / radius.z);
                let bottom = center.y - radius.y * 0.55;
                (0.68..=1.02).contains(&radial) && p.y < bottom && p.y > bottom - vines_m * 0.85
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn composition_is_bounded_repeatable_and_spatially_coherent() {
        let p = Vec3d::new(120.0, 600.0, 300.0);
        assert_eq!(sample(7, p), sample(7, p));
        let a = sample(7, p);
        let b = sample(7, Vec3d::new(120.01, 600.0, 300.0));
        for x in [a.grove, a.clearing, a.flowers] {
            assert!((0.0..=1.0).contains(&x));
        }
        assert!((a.grove - b.grove).abs() < 0.01);
        assert!((a.clearing - b.clearing).abs() < 0.01);
    }

    #[test]
    fn scenic_climate_and_canopy_footprints_stay_deterministic_and_smooth() {
        use super::super::{biome::BiomeGenerator, galaxy::Galaxy, galaxy::GalaxyCell, vegetation};
        let system = Galaxy::new(4242)
            .system_at(GalaxyCell::ORIGIN)
            .expect("origin system");
        let planet = &system.planets[0];
        let bgen = BiomeGenerator::new(planet.seed);
        // Adjacent samples 80 m apart in scenic 2D climate space must not jump
        // directly from humid (>0.70) to hyper-arid (<0.18).
        for step in 0..120 {
            let angle = f64::from(step) * 0.012;
            let p0 = Vec3d::new(
                angle.cos() * planet.radius_m,
                0.15 * planet.radius_m,
                angle.sin() * planet.radius_m,
            );
            let p1 = Vec3d::new(p0.x + 60.0, p0.y, p0.z + 50.0);
            let h0 = bgen.sample(p0).def().humidity;
            let h1 = bgen.sample(p1).def().humidity;
            assert!(
                (h0 - h1).abs() < 0.52,
                "abrupt humidity jump across 80 m: {h0:.2} -> {h1:.2}"
            );
        }
        let gen = super::super::planet::PlanetGenerator::new(planet.seed);
        let anchor = DVec3::new(planet.radius_m, 0.0, 0.0);
        assert_eq!(
            vegetation::footprints_near(&gen, planet.radius_m, anchor, 32.0).len(),
            vegetation::footprints_near(&gen, planet.radius_m, anchor, 32.0).len()
        );
    }

    #[test]
    #[ignore]
    fn probe_scenic_biome_sites() {
        use super::super::{ecology, formations, geology, hydrology, planet::PlanetGenerator};
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let gen = PlanetGenerator::new(planet.seed);
        let r = planet.radius_m;
        let core = |v: DVec3| Vec3d::new(v.x, v.y, v.z);
        let (mut blossom, mut karst, mut canyon, mut spires, mut biolum) =
            (None, None, None, None, None);
        for i in 0..8000 {
            let y = -0.42 + 0.84 * (i as f64 + 0.5) / 8000.0;
            let rad = (1.0 - y * y).sqrt();
            let a = i as f64 * 2.399963229728653;
            let d = DVec3::new(rad * a.cos(), y, rad * a.sin());
            let col = gen.column(core(d), r);
            if col.water_level().is_some_and(|w| w > col.ground()) {
                continue;
            }
            let center = d * col.ground();
            let side = d.cross(DVec3::Z).normalize();
            let lp_dir = (center + side * 14.0).normalize();
            let ahead_dir = (center + side * 42.0).normalize();
            let far_dir = (center + side * 88.0).normalize();
            let lp = lp_dir * gen.surface_radius(core(lp_dir), r);
            let ahead = ahead_dir * gen.surface_radius(core(ahead_dir), r);
            let far = far_dir * gen.surface_radius(core(far_dir), r);
            let _c_lp = ecology::community(&gen, r, lp);
            let c_ahead = ecology::community(&gen, r, ahead);
            let l_ahead = sample(planet.seed, core(ahead));
            let l_lp = sample(planet.seed, core(lp));

            let slope_at = |pt: DVec3| {
                let u = pt.normalize();
                let e = u.cross(DVec3::Z).normalize();
                let n = u.cross(e);
                let g0 = pt.length();
                [e, -e, n, -n]
                    .into_iter()
                    .map(|s| (gen.surface_radius(core(pt + s * 6.0), r) - g0).abs() / 6.0)
                    .fold(0.0, f64::max)
            };
            let prov = geology::province(planet.seed, core(ahead));
            if blossom.is_none()
                && l_ahead.blossom
                && l_lp.blossom
                && l_lp.clearing > 0.45
                && l_ahead.grove > 0.65
                && l_ahead.clearing < 0.35
                && slope_at(lp) < 0.22
                && slope_at(ahead) < 0.28
                && matches!(
                    c_ahead.kind,
                    ecology::SubBiome::Woodland | ecology::SubBiome::CoastalGrove
                )
            {
                blossom = Some((center, c_ahead.kind));
            }
            if karst.is_none() && prov == geology::Province::Karst && slope_at(lp) < 0.35 {
                let mut water_seen = false;
                let mut peak_h = 0.0_f64;
                for dist in [26.0, 42.0, 64.0, 88.0, 112.0] {
                    let q_dir = (center + side * dist).normalize();
                    let q_col = gen.column(core(q_dir), r);
                    water_seen |= q_col
                        .water_level()
                        .is_some_and(|w| w > q_col.ground() + 0.6);
                    peak_h = peak_h.max(q_col.ground() - lp.length());
                }
                if water_seen && peak_h > 28.0 {
                    karst = Some((center, peak_h));
                }
            }
            if canyon.is_none()
                && prov == geology::Province::Rift
                && slope_at(lp) < 0.22
                && c_ahead.trees < 0.20
            {
                let wall_rise = (far.length() - lp.length()).max(ahead.length() - lp.length());
                if wall_rise > 42.0 {
                    canyon = Some((center, wall_rise));
                }
            }
            if spires.is_none() && prov == geology::Province::Batholith && slope_at(lp) < 0.26 {
                let peak_rise = far.length() - lp.length();
                if peak_rise > 65.0 {
                    spires = Some((center, peak_rise));
                }
            }
            if biolum.is_none()
                && matches!(gen.biome_at(core(ahead)).surface_id(), 166 | 229 | 241)
                && l_ahead.grove > 0.58
                && l_lp.clearing > 0.38
                && slope_at(lp) < 0.26
            {
                biolum = Some((center, c_ahead.kind));
            }
            let _ = (
                formations::HOT_BRINE,
                hydrology::never_build_on_this_thread as fn(),
            );
            if blossom.is_some()
                && karst.is_some()
                && canyon.is_some()
                && spires.is_some()
                && biolum.is_some()
            {
                break;
            }
        }
        eprintln!("BLOSSOM_W2={blossom:?}");
        eprintln!("KARST_WATER={karst:?}");
        eprintln!("CANYON={canyon:?}");
        eprintln!("SPIRES={spires:?}");
        eprintln!("BIOLUM={biolum:?}");
    }
}
