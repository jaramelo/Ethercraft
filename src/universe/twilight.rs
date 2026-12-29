//! Worlds of endless twilight (worldgen v17): planets locked by the tide, with
//! one face always under their star and the other always in the dark. Heat
//! depends only on how high the star stands, so there is a scorched side with
//! dried seas, a frozen side with ice over deep water, and between them a
//! narrow belt with forests and open seas. Pure functions of seed and place.
use super::{
    biome::Biome,
    formation,
    v10::{frame, noise, smooth, unit},
};
use crate::core::math::Vec3d;
use glam::DVec3;
use std::sync::OnceLock;

/// "Mundo de Crepúsculo Eterno" in the class table.
pub const CLASS: u8 = 22;
/// What a moon of that class becomes: a moon is locked to its planet, not to
/// the star, so it keeps its days.
pub const MOON_CLASS: u8 = 33;

/// Height of the star (sine) in the middle of the belt: about 3 degrees, low
/// enough for an endless dawn and high enough to stay in sight. The landing
/// meridian (+X) is there.
const DAWN: f64 = 0.06;
/// The world rocks a little on its axis: the star dips and climbs once a "day".
const ROCKING: f64 = 0.035;
const DAY_GAIN: f64 = 105.0;
const NIGHT_LOSS: f64 = 112.0;
const STEEPNESS: f64 = 4.0;

/// Sea ice covers water in air colder than this.
const FREEZES_K: f64 = 264.0;
/// Streams dry up in air hotter than this.
const DRIES_K: f64 = 314.0;
/// The seabed of the day side was pushed up and dried between these.
const SEA_ENDS_K: (f64, f64) = (306.0, 322.0);
const DRY_SEA_M: f64 = 44.0;

/// Block of the ice over the frozen seas ("Gelo Antigo Azul").
pub const SEA_ICE: u16 = 54;

pub fn locked(seed: u64) -> bool {
    formation::v17(seed) && formation::class_id(seed) == Some(CLASS)
}

/// Mean air of the belt. The orbit still counts, but the belt sits where the
/// star is low, so it stays mild on every world of this kind.
pub fn belt_k(orbit_k: f64) -> f64 {
    287.0 + ((orbit_k - 287.0) * 0.2).clamp(-9.0, 9.0)
}

/// Where the star stands, in the planet's own frame.
pub fn star(seed: u64) -> DVec3 {
    let a = unit(seed, 0x5354_4152) * std::f64::consts::TAU;
    (DVec3::X * DAWN + (DVec3::Y * a.cos() + DVec3::Z * a.sin()) * (1.0 - DAWN * DAWN).sqrt()).normalize()
}

/// The star as it is seen at `phase` of the rocking (0 highest, 0.5 lowest
/// over the landing meridian).
pub fn star_at(seed: u64, phase: f64) -> DVec3 {
    (star(seed) + DVec3::X * ROCKING * (phase * std::f64::consts::TAU).cos()).normalize()
}

/// Sine of the star's height at `dir`: 1 under it, 0 at the edge, -1 behind.
pub fn height(seed: u64, dir: DVec3) -> f64 {
    dir.normalize_or_zero().dot(star(seed))
}

/// Daylight as life feels it: the glow of the edge is not night.
pub fn daylight(sine: f64) -> f64 {
    ((sine + 0.12) / 0.5).clamp(0.0, 1.0)
}

/// Mean air at sea level, K.
pub fn air_k(seed: u64, dir: DVec3) -> f64 {
    let d = dir.normalize_or_zero();
    let h = height(seed, d) - DAWN;
    let face = if h >= 0.0 {
        DAY_GAIN * (1.0 - (-h * STEEPNESS).exp())
    } else {
        -NIGHT_LOSS * (1.0 - (h * STEEPNESS).exp())
    };
    let base = formation::temperature(seed).unwrap_or(287.0);
    // Regional weather bends the edges of the belt.
    base + face + noise(seed, 0x5457_4931, d, 9.0) * 5.0 + noise(seed, 0x5457_4932, d, 40.0) * 3.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Zone {
    Night,
    Cold,
    Belt,
    Warm,
    Day,
}

impl Zone {
    pub const fn label(self) -> &'static str {
        match self {
            Zone::Night => "lado da noite",
            Zone::Cold => "borda fria",
            Zone::Belt => "faixa de crepúsculo",
            Zone::Warm => "borda quente",
            Zone::Day => "lado do dia",
        }
    }
}

pub fn zone(air: f64) -> Zone {
    match air {
        k if k < 252.0 => Zone::Night,
        k if k < 272.0 => Zone::Cold,
        k if k < 304.0 => Zone::Belt,
        k if k < 322.0 => Zone::Warm,
        _ => Zone::Day,
    }
}

/// Moisture 0..1: rain falls in the belt, where the hot and the cold air meet.
pub fn humidity(seed: u64, dir: DVec3) -> f64 {
    let off = (air_k(seed, dir) - 286.0) / 18.0;
    (0.08 + 0.66 * (-off * off).exp() + noise(seed, 0x4855_4d49, dir * 1000.0, 1.0 / 260.0) * 0.14).clamp(0.0, 1.0)
}

/// Near the ground the cold air of the night side runs toward the star.
pub fn wind(seed: u64, dir: DVec3) -> DVec3 {
    let up = dir.normalize_or_zero();
    let to = star(seed);
    let flat = (to - up * to.dot(up)).normalize_or_zero();
    if flat == DVec3::ZERO { frame(up).0 } else { flat }
}

const NIGHT: [u16; 6] = [220, 82, 54, 10, 86, 50];
const COLD: [u16; 6] = [179, 160, 85, 149, 168, 10];
const BELT: [u16; 10] = [219, 80, 241, 140, 166, 5, 252, 254, 128, 123];
const WARM: [u16; 6] = [83, 158, 171, 162, 238, 158];
const DAY: [u16; 7] = [221, 81, 157, 88, 12, 144, 172];

fn lists() -> &'static [Vec<Biome>; 5] {
    static LISTS: OnceLock<[Vec<Biome>; 5]> = OnceLock::new();
    LISTS.get_or_init(|| [&NIGHT[..], &COLD, &BELT, &WARM, &DAY].map(|ids| ids.iter().map(|id| Biome::from_surface_id(*id).expect("twilight biome in catalog")).collect()))
}

/// The biome at `p`: its zone by the air, then patches of a few kilometres.
pub fn biome(seed: u64, p: Vec3d) -> Biome {
    let d = DVec3::new(p.x, p.y, p.z).normalize_or_zero();
    let ground = d * 4e6;
    let air = air_k(seed, d) + noise(seed, 0x5457_4233, ground, 1.0 / 3000.0) * 3.0 + noise(seed, 0x5457_4234, ground, 1.0 / 26.0) * 0.8;
    let list = &lists()[zone(air) as usize];
    let field = noise(seed, 0x5457_4235, ground, 1.0 / 3800.0) + noise(seed, 0x5457_4236, ground, 1.0 / 900.0) * 0.4 + noise(seed, 0x5457_4237, ground, 1.0 / 26.0) * 0.04;
    let share = 1.0 / (1.0 + (-field / 0.24).exp());
    list[((share * list.len() as f64) as usize).min(list.len() - 1)]
}

/// Biomes that grow forests here although their family is mineral elsewhere.
pub fn fertile(seed: u64, biome: Biome) -> bool {
    matches!(biome.surface_id(), 80 | 85 | 219) && locked(seed)
}

/// Relief (m) once the seas of the day side dried: their basins became plains
/// a few metres above the sea level of the belt. Land already higher stays.
pub fn dry_seas(seed: u64, dir: DVec3, relief: f64, sea: f64) -> f64 {
    let floor = sea + DRY_SEA_M;
    if relief >= floor || !locked(seed) {
        return relief;
    }
    let k = smooth(SEA_ENDS_K.0, SEA_ENDS_K.1, air_k(seed, dir));
    let plain = sea + 12.0 + (DRY_SEA_M - 12.0) * ((relief - floor) / 200.0).exp();
    relief + (plain - relief) * k
}

/// Salt left on the bed of a dried sea, `above_sea` metres over the old level.
pub fn salt(seed: u64, dir: DVec3, above_sea: f64) -> Option<u16> {
    if above_sea > DRY_SEA_M || !locked(seed) || air_k(seed, dir) < SEA_ENDS_K.1 {
        return None;
    }
    let ground = dir * 4e6;
    match noise(seed, 0x5457_5341, ground, 1.0 / 140.0) + noise(seed, 0x5457_5342, ground, 1.0 / 30.0) * 0.4 {
        n if n > 0.02 => Some(super::geology::HALITE),
        n if n > -0.35 => Some(super::geology::GYPSUM),
        _ => None,
    }
}

/// No running water this close to the star.
pub fn parched(seed: u64, dir: DVec3) -> bool {
    locked(seed) && air_k(seed, dir) > DRIES_K
}

/// Ice over the water at a point of the reference sphere: its thickness, m.
/// Near the belt it breaks into floes.
pub fn ice_sheet(seed: u64, at: DVec3) -> Option<f64> {
    if !locked(seed) {
        return None;
    }
    let air = air_k(seed, at);
    if air > FREEZES_K + 5.0 {
        return None;
    }
    let floes = noise(seed, 0x5457_4943, at, 1.0 / 60.0) * 3.5 + noise(seed, 0x5457_4944, at, 1.0 / 15.0) * 1.5;
    (air + floes < FREEZES_K).then(|| ((FREEZES_K + 5.0 - air) * 0.35).clamp(1.0, 14.0))
}

/// Snow drifts over the sea ice.
pub fn drift(seed: u64, at: DVec3) -> bool {
    noise(seed, 0x5457_534e, at, 1.0 / 45.0) + noise(seed, 0x5457_534f, at, 1.0 / 11.0) * 0.4 > 0.05
}

/// Way to the nearest place of `goal` along the line of the star: metres to
/// walk and whether it lies toward the star. `None` when already there.
pub fn way_to(seed: u64, radius: f64, at: DVec3, goal: Zone) -> Option<(DVec3, f64, bool)> {
    let up = at.normalize_or_zero();
    let here = zone(air_k(seed, up));
    if here == goal {
        return None;
    }
    let toward = here < goal;
    let side = wind(seed, up) * if toward { 1.0 } else { -1.0 };
    (1..=1500).find_map(|k| {
        let a = f64::from(k) * 0.002;
        let d = up * a.cos() + side * a.sin();
        (zone(air_k(seed, d)) == goal).then_some((d, a * radius, toward))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{ecology, planet::{Planet, PlanetGenerator}, star_system::StarSystem};

    fn worlds() -> Vec<Planet> {
        (0..600_u64)
            .flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5457), formation::V17, true).planets)
            .filter(|p| locked(p.seed))
            .take(6)
            .collect()
    }
    fn sphere(n: usize) -> impl Iterator<Item = DVec3> {
        (0..n).map(move |i| {
            let z = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
            let (r, a) = ((1.0 - z * z).sqrt(), i as f64 * 2.399_963);
            DVec3::new(r * a.cos(), r * a.sin(), z)
        })
    }
    fn core(p: DVec3) -> Vec3d {
        Vec3d::new(p.x, p.y, p.z)
    }

    #[test]
    fn only_v17_planets_are_locked_and_their_moons_are_not() {
        let mut found = 0;
        for s in 0..400_u64 {
            let system = |v| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5457), v, true).planets;
            assert!(system(formation::V16).iter().all(|p| !locked(p.seed)));
            for p in system(formation::V17) {
                if p.class().id == CLASS {
                    assert!(p.moon_of.is_none());
                    assert!(ecology::biosphere(p.seed));
                    assert!(PlanetGenerator::new(p.seed).sea().is_some());
                    found += 1;
                }
            }
        }
        println!("LOCKED {found} planets in 400 systems");
        assert!(found > 20);
    }

    #[test]
    fn heat_only_depends_on_the_star_and_every_zone_exists() {
        for w in worlds() {
            let s = star(w.seed);
            let far = (s.any_orthonormal_vector() + s * DAWN).normalize();
            assert!(air_k(w.seed, s) > 370.0 && air_k(w.seed, -s) < 190.0, "{} {}", air_k(w.seed, s), air_k(w.seed, -s));
            assert!((268.0..306.0).contains(&air_k(w.seed, far)));
            let mut share = [0; 5];
            for d in sphere(4000) {
                share[zone(air_k(w.seed, d)) as usize] += 1;
            }
            assert!(share.iter().all(|n| *n > 40), "{share:?}");
            assert!(share[Zone::Belt as usize] < 800, "the belt is narrow: {share:?}");
            // Whoever lands without choosing a place lands in the belt.
            assert!((264.0..=310.0).contains(&air_k(w.seed, DVec3::X)));
        }
    }

    #[test]
    fn the_day_side_is_dry_the_night_side_frozen_and_the_belt_wet_and_green() {
        let (mut open, mut iced, mut trees) = (0, 0, 0);
        for w in worlds() {
            let g = PlanetGenerator::new(w.seed);
            for d in sphere(500) {
                let air = air_k(w.seed, d);
                let c = g.column(core(d), w.radius_m);
                let wet = c.liquid().is_some_and(|(_, l)| l > c.ground());
                assert!((g.surface_radius(core(d), w.radius_m) - c.ground()).abs() < 1e-6, "both views agree on the ground");
                if air > 330.0 {
                    assert!(!wet && !c.on_ice(), "water at {air:.0} K");
                    assert_eq!(ecology::community(&g, w.radius_m, d).trees, 0.0);
                }
                if air < 255.0 {
                    assert!(!wet, "open water at {air:.0} K");
                    iced += usize::from(c.on_ice());
                }
                if zone(air) == Zone::Belt {
                    open += usize::from(wet);
                    trees += usize::from(ecology::community(&g, w.radius_m, d).trees > 0.2);
                }
            }
        }
        println!("BELT open {open} trees {trees} ICE {iced}");
        assert!(open > 10 && trees > 10 && iced > 50);
    }

    #[test]
    fn there_is_water_and_a_bed_under_the_ice() {
        let mut seen = 0;
        for w in worlds() {
            let g = PlanetGenerator::new(w.seed);
            for d in sphere(400) {
                let c = g.column(core(d), w.radius_m);
                let Some(bed) = c.under_ice().filter(|b| c.ground() - b > 30.0) else { continue };
                let at = |r: f64| g.voxel_in_column(core(d * r), w.radius_m, &c).id;
                assert_eq!(at(c.ground() - 1.0), SEA_ICE);
                assert_eq!(at(c.ground() - 20.0), 270);
                assert!(!matches!(at(bed - 2.0), 0 | 270 | SEA_ICE));
                assert_eq!(at(c.ground() + 3.0), 0);
                seen += 1;
            }
        }
        assert!(seen > 30, "{seen}");
    }

    #[test]
    fn the_ground_has_no_steps_where_the_seas_end() {
        for w in worlds().into_iter().take(3) {
            let g = PlanetGenerator::new(w.seed);
            // Walk from the belt to the day side; the macro relief may be
            // rough, but the drying itself must add no cliff.
            let mut last: Option<f64> = None;
            let (from, side) = (DVec3::X, wind(w.seed, DVec3::X));
            for k in 0..4000 {
                let a = f64::from(k) * 0.0001;
                let d = from * a.cos() + side * a.sin();
                let added = dry_seas(w.seed, d, -300.0, g.sea().unwrap().1);
                if let Some(l) = last {
                    assert!((added - l).abs() < 6.0, "step of {} m over {:.0} m", added - l, 0.0001 * w.radius_m);
                }
                last = Some(added);
            }
        }
    }

    #[test]
    fn the_way_back_to_the_belt_follows_the_star() {
        for w in worlds() {
            let s = star(w.seed);
            let (d, m, toward) = way_to(w.seed, w.radius_m, -s + DVec3::X * 0.3, Zone::Belt).unwrap();
            assert!(toward && m > 100_000.0 && zone(air_k(w.seed, d)) == Zone::Belt);
            let (_, _, toward) = way_to(w.seed, w.radius_m, s + DVec3::X * 0.3, Zone::Belt).unwrap();
            assert!(!toward);
        }
    }

    /// `cargo test --release twilight_cost -- --ignored --nocapture`
    #[test]
    #[ignore = "measures time"]
    fn twilight_cost() {
        let plain = |class| (0..400_u64).flat_map(|s| StarSystem::generate_version(crate::core::seed::mix64(s ^ 0x5457), formation::V17, false).planets).find(|p| p.class().id == class && p.landable()).unwrap();
        for w in [plain(1), plain(33), plain(CLASS)] {
            let g = PlanetGenerator::new(w.seed);
            let grid = crate::voxel::cubesphere::Grid::new(w.radius_m);
            let t = std::time::Instant::now();
            let n = 60;
            for d in sphere(n) {
                let r = g.surface_radius(core(d), w.radius_m);
                std::hint::black_box(crate::voxel::chunk::ChunkData::generate(grid.chunk(d * r), &g, w.radius_m));
            }
            println!("class {} {:.2} ms per chunk", w.class().id, t.elapsed().as_secs_f64() * 1000.0 / n as f64);
        }
    }
}
