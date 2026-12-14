//! Worldgen v8 relief profiles (docs/WORLDGEN_V8.md §5). Each class keeps
//! the shared regional relief but reshapes it with a profile: canyons cut
//! into plateaus, stepped mesas, overlapping crater fields, volcanic cones
//! with calderas, folded cordilleras, or flattened fractured ice plains.
//!
//! Pure functions of (seed, point on the reference sphere): chunks, the far
//! ring and the orbital globe all sample the same surface. Only v8 seeds call
//! this (v0–v7 terrain is frozen by `universes_before_v8_are_frozen`).
//!
//! Wall heights stay ≤ ~75 m so the chunk planner's 60 m surface band plus
//! its cliff check always streams the full face.
use super::planet::value_noise;
use crate::core::{
    math::Vec3d,
    seed::{mix64, spatial_seed, unit_float},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Rolling,
    Canyon,
    Mesa,
    CraterField,
    Volcanic,
    Cordillera,
    IcePlain,
}

pub const fn profile_of(class: u8) -> Profile {
    match class {
        11 | 28 | 34 | 36 => Profile::Canyon,
        32 | 35 | 45 => Profile::Mesa,
        13 | 14 | 15 | 16 | 20 | 31 => Profile::CraterField,
        9 | 10 | 40 | 43 | 60 => Profile::Volcanic,
        50 | 47 => Profile::Cordillera,
        5 | 7 | 38 | 59 => Profile::IcePlain,
        _ => Profile::Rolling,
    }
}

fn smooth(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// `(scale, add)`: the regional relief is multiplied by `scale`, then `add`
/// metres are added. `p` lies on the reference sphere (metres).
pub fn reshape(seed: u64, class: u8, p: Vec3d) -> (f64, f64) {
    match profile_of(class) {
        Profile::Rolling => (1.0, 0.0),
        Profile::Canyon => (0.7, canyon(seed, p)),
        Profile::Mesa => (0.55, mesa(seed, p)),
        Profile::CraterField => (0.8, crater_field(seed, p)),
        Profile::Volcanic => (0.75, volcanoes(seed, p)),
        Profile::Cordillera => (0.85, cordillera(seed, p)),
        Profile::IcePlain => (0.35, ice_plain(seed, p)),
    }
}

/// Plateau cut by a branching network of steep, stepped canyons.
fn canyon(seed: u64, p: Vec3d) -> f64 {
    let depth = 50.0 + unit_float(mix64(seed ^ 0xCA4)) * 22.0;
    let n = value_noise(seed, 0xCA1, p, 1.0 / 720.0) + 0.5 * value_noise(seed, 0xCA2, p, 1.0 / 240.0);
    let width = 0.05 + 0.03 * (value_noise(seed, 0xCA3, p, 1.0 / 1500.0) * 0.5 + 0.5);
    let channel = 1.0 - smooth(width * 0.45, width, n.abs());
    // Two ledges on the way down: canyon walls read as strata, not ramps.
    let stepped = (channel * 3.0).floor() / 3.0;
    let cut = stepped + (channel - stepped) * 0.35;
    24.0 - depth * cut
}

/// Flat-topped tablelands with cliff edges and a second, smaller tier.
fn mesa(seed: u64, p: Vec3d) -> f64 {
    let m = value_noise(seed, 0x3E5, p, 1.0 / 520.0) * 0.7 + value_noise(seed, 0x3E6, p, 1.0 / 190.0) * 0.3;
    let lift = 34.0 + unit_float(mix64(seed ^ 0x3E7)) * 22.0;
    let tier = smooth(0.10, 0.16, m) * lift + smooth(0.38, 0.43, m) * lift * 0.45;
    // Talus aprons soften only the foot of each cliff.
    tier + smooth(0.02, 0.10, m) * 4.0
}

/// Crater with bowl and raised rim; `d` is distance / crater radius.
fn crater_shape(d: f64, size: f64) -> f64 {
    if d >= 2.2 {
        return 0.0;
    }
    let depth = size * 0.25;
    let fade = 1.0 - d / 2.2;
    let bowl = if d < 1.0 { depth * (d * d - 1.0) } else { 0.0 };
    let rim = depth * 0.4 * (-((d - 1.0) / 0.28).powi(2)).exp();
    (bowl + rim) * fade
}

/// Cellular field of impacts at one scale; every crater that can reach the
/// point lies in the 3×3×3 neighbourhood (influence < cell).
fn craters_at(seed: u64, p: Vec3d, cell: f64, min: f64, max: f64, salt: u64, chance: f64) -> f64 {
    let base = [p.x, p.y, p.z].map(|v| (v / cell).floor() as i64);
    let mut total = 0.0;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let key = [base[0] + dx, base[1] + dy, base[2] + dz];
                let h = spatial_seed(seed, salt, key[0], key[1], key[2]);
                if unit_float(h) > chance {
                    continue;
                }
                let c = [0, 1, 2].map(|i| (key[i] as f64 + unit_float(mix64(h ^ (i as u64 + 7)))) * cell);
                let distance = ((c[0] - p.x).powi(2) + (c[1] - p.y).powi(2) + (c[2] - p.z).powi(2)).sqrt();
                let size = min + unit_float(mix64(h ^ 0x51)) * (max - min);
                total += crater_shape(distance / size, size);
            }
        }
    }
    total
}

/// Overlapping impacts at two scales on top of the class's big craters.
fn crater_field(seed: u64, p: Vec3d) -> f64 {
    // Influence ≤ 2.2·size: 2.2·70 = 154 < 220 and 2.2·20 = 44 < 70.
    craters_at(seed, p, 220.0, 22.0, 70.0, 0xC7A1, 0.75) + craters_at(seed, p, 70.0, 6.0, 20.0, 0xC7A2, 0.6)
}

/// Shield and strato volcanoes with summit calderas.
fn volcanoes(seed: u64, p: Vec3d) -> f64 {
    const CELL: f64 = 2600.0;
    let base = [p.x, p.y, p.z].map(|v| (v / CELL).floor() as i64);
    let mut peak: f64 = 0.0;
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let key = [base[0] + dx, base[1] + dy, base[2] + dz];
                let h = spatial_seed(seed, 0x701C, key[0], key[1], key[2]);
                if unit_float(h) > 0.55 {
                    continue;
                }
                let c = [0, 1, 2].map(|i| (key[i] as f64 + 0.2 + 0.6 * unit_float(mix64(h ^ (i as u64 + 3)))) * CELL);
                let distance = ((c[0] - p.x).powi(2) + (c[1] - p.y).powi(2) + (c[2] - p.z).powi(2)).sqrt();
                let radius = 500.0 + unit_float(mix64(h ^ 0x11)) * 600.0; // < CELL / 2
                if distance >= radius {
                    continue;
                }
                let height = 110.0 + unit_float(mix64(h ^ 0x12)) * 150.0;
                let t = distance / radius;
                let cone = height * (1.0 - t).powf(1.5);
                let caldera_r = 0.16;
                let shape = if t < caldera_r {
                    // Sunken summit crater with a flat floor.
                    let rim = height * (1.0 - caldera_r).powf(1.5);
                    rim - height * 0.22 * smooth(caldera_r, caldera_r * 0.55, t)
                } else {
                    cone
                };
                peak = peak.max(shape);
            }
        }
    }
    peak
}

/// Long folded ridges in belts, with sharp crests and U-shaped valleys.
fn cordillera(seed: u64, p: Vec3d) -> f64 {
    let belt = smooth(-0.15, 0.25, value_noise(seed, 0xC0D, p, 1.0 / 3200.0));
    let main = (1.0 - value_noise(seed, 0xC0E, p, 1.0 / 1100.0).abs()).powi(4);
    let spurs = (1.0 - value_noise(seed, 0xC0F, p, 1.0 / 320.0).abs()).powi(2);
    belt * (main * 240.0 + spurs * 45.0)
}

/// Flattened ice with long fracture grooves and low cryovolcanic domes.
fn ice_plain(seed: u64, p: Vec3d) -> f64 {
    let f = value_noise(seed, 0x1CE1, p, 1.0 / 210.0).abs();
    let groove = -5.0 * (1.0 - smooth(0.0, 0.035, f));
    let domes = smooth(0.35, 0.6, value_noise(seed, 0x1CE2, p, 1.0 / 420.0)) * 14.0;
    groove + domes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(seed: u64, class: u8, n: usize, span: f64) -> Vec<f64> {
        (0..n)
            .map(|i| {
                let x = (i % 80) as f64 * span / 80.0;
                let y = (i / 80) as f64 * span / 80.0;
                reshape(seed, class, Vec3d::new(4_000_000.0, x, y)).1
            })
            .collect()
    }

    fn range(v: &[f64]) -> (f64, f64) {
        v.iter().fold((f64::MAX, f64::MIN), |(lo, hi), x| (lo.min(*x), hi.max(*x)))
    }

    #[test]
    fn each_profile_has_its_signature() {
        // Canyons: deep narrow cuts in a plateau (most of it stays high).
        let c = sample(11, 34, 6400, 6000.0);
        let (lo, hi) = range(&c);
        let high = c.iter().filter(|h| **h > 20.0).count() as f64 / c.len() as f64;
        assert!(hi - lo > 40.0 && high > 0.6, "canyon {lo:.0}..{hi:.0} plateau {high:.2}");
        // Mesas: two populations (plain vs table top) with few slopes between.
        let m = sample(12, 45, 6400, 6000.0);
        let mid = m.iter().filter(|h| (8.0..28.0).contains(*h)).count() as f64 / m.len() as f64;
        let top = m.iter().filter(|h| **h > 30.0).count();
        assert!(top > 300 && mid < 0.2, "mesa tops {top} slopes {mid:.2}");
        // Volcanoes: real peaks.
        let v = sample(13, 9, 6400, 12000.0);
        assert!(range(&v).1 > 100.0, "no volcano above 100 m");
        // Craters: bowls below the datum.
        let k = sample(14, 13, 6400, 3000.0);
        assert!(range(&k).0 < -5.0, "no crater bowls");
        // Ice plains: gentle (small amplitude, scaled base relief).
        let i = sample(15, 7, 6400, 6000.0);
        let (lo, hi) = range(&i);
        assert!(hi - lo < 25.0 && reshape(15, 7, Vec3d::new(1.0, 0.0, 0.0)).0 < 0.5);
        // Untouched classes.
        assert_eq!(reshape(1, 1, Vec3d::new(4e6, 0.0, 0.0)), (1.0, 0.0));
    }

    #[test]
    fn profiles_are_continuous() {
        // No seams: a 1 m step never jumps more than a cliff's worth.
        for class in [34, 45, 9, 13, 50, 7] {
            let mut previous = None;
            for i in 0..20_000 {
                let p = Vec3d::new(4_000_000.0, i as f64 * 1.0, 37.0);
                let (s, a) = reshape(99, class, p);
                if let Some((ps, pa)) = previous {
                    assert!((a - pa as f64).abs() < 25.0, "class {class} jump at {i}: {pa} -> {a}");
                    assert_eq!(s, ps);
                }
                previous = Some((s, a));
            }
        }
    }
}
