//! Seabed relief and marine decor. The open ocean floor is not one flat
//! basin: depth bands select a zone, and each zone shapes its own floor.
//!
//! * Shore (< 6 m): wave-cut sand with ripples.
//! * Reef flat (6–18 m, warm water with life): shallow platforms where corals
//!   grow, cut by sand channels.
//! * Shelf (18–60 m): gentle sand and mud plain with kelp beds in cold water.
//! * Slope (60–200 m): terraced drop with gullies.
//! * Abyss (> 200 m): mud plain, seamounts and trenches.
use super::planet::value_noise;
use crate::core::math::Vec3d;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Zone {
    Shore,
    ReefFlat,
    Shelf,
    Slope,
    Abyss,
}

pub fn zone(depth_m: f64) -> Zone {
    match depth_m {
        d if d < 6.0 => Zone::Shore,
        d if d < 18.0 => Zone::ReefFlat,
        d if d < 60.0 => Zone::Shelf,
        d if d < 200.0 => Zone::Slope,
        _ => Zone::Abyss,
    }
}

fn noise(seed: u64, salt: u64, p: Vec3d, scale_m: f64) -> f64 {
    value_noise(seed, salt, p, 1.0 / scale_m)
}

/// Height added to the analytic seabed, in metres, for a column whose
/// unmodified floor lies `depth_m` below the sea surface. Positive raises
/// the floor; the result never lifts the floor above the water.
pub fn relief(seed: u64, p: Vec3d, depth_m: f64) -> f64 {
    let offset = match zone(depth_m) {
        Zone::Shore => {
            // Asymmetric sand ripples ~7 m apart, 0.4 m high.
            let warp = noise(seed, 0x4d52_5731, p, 40.0) * 2.0;
            let ripple = ((p.x * 0.6 + p.z * 0.5 + warp) * 0.9).sin();
            ripple.max(-0.6) * 0.4
        }
        Zone::ReefFlat => {
            // Flat-topped platforms (the reef) separated by sand channels.
            let field = noise(seed, 0x4d52_4546, p, 55.0);
            let plateau = ((field - 0.05) * 6.0).clamp(-1.0, 1.0);
            plateau * 2.5 + noise(seed, 0x4d52_4547, p, 9.0) * 0.5
        }
        Zone::Shelf => {
            noise(seed, 0x4d53_4846, p, 90.0) * 3.0 + noise(seed, 0x4d53_4847, p, 22.0) * 0.8
        }
        Zone::Slope => {
            // Terraces and gullies running down the slope.
            let gully = (1.0 - noise(seed, 0x4d53_4c50, p, 70.0).abs() * 3.0).max(0.0);
            let terrace = (noise(seed, 0x4d53_4c51, p, 120.0) * 4.0).round() * 2.5;
            terrace - gully * 9.0
        }
        Zone::Abyss => {
            // Rare seamounts and long trenches (ridged noise valleys).
            let mount = (noise(seed, 0x4d41_4253, p, 600.0) - 0.55).max(0.0) * 180.0;
            let trench = (1.0 - noise(seed, 0x4d41_4254, p, 900.0).abs() * 12.0).max(0.0);
            mount - trench * 60.0
        }
    };
    // Never surface the floor: keep at least 1 m of water over it.
    offset.min(depth_m - 1.0)
}

/// Floor block of the zone: sand near shore, coralline rubble on reefs, mud
/// on the shelf and abyss; the slope keeps the column's rock.
pub fn floor_block(seed: u64, p: Vec3d, depth_m: f64, rock: u16) -> u16 {
    match zone(depth_m) {
        Zone::Shore => 162,
        Zone::ReefFlat => {
            if noise(seed, 0x4d46_4c52, p, 14.0) > 0.2 {
                12
            } else {
                162
            }
        }
        Zone::Shelf => {
            if noise(seed, 0x4d46_4c53, p, 60.0) > 0.0 {
                162
            } else {
                18
            }
        }
        Zone::Slope => rock,
        Zone::Abyss => 18,
    }
}

/// Corals, kelp and seagrass on the floor of a living water ocean around
/// `anchor`. Sites are owned by a global 4 m 3-D cell (like land props), so the
/// result does not depend on where the player stands.
#[cfg(test)]
pub fn decor(seed: u64, radius: f64, anchor: glam::DVec3) -> Vec<super::props::Prop> {
    decor_with(&mut Memo::default(), seed, radius, anchor)
}

/// The sites of the last `decor_with`: what grows on each never changes.
#[derive(Default)]
pub struct Memo {
    planet: (u64, u64),
    known: std::collections::HashMap<(i64, i64, i64), Option<super::props::Prop>>,
}

/// `decor` for a caller that asks again and again around a moving player.
pub fn decor_with(memo: &mut Memo, seed: u64, radius: f64, anchor: glam::DVec3) -> Vec<super::props::Prop> {
    use super::props::{genome, Prop, PropKind};
    use crate::core::seed::{mix64, spatial_seed, unit_float};
    use glam::DVec3;
    const STEP: f64 = 4.0;
    const REACH: i64 = 10;
    if !super::ecology::biosphere(seed) {
        return Vec::new();
    }
    let generator = super::planet::PlanetGenerator::new(seed);
    let Some((270, sea_level)) = generator.sea() else {
        return Vec::new();
    };
    let ocean_top = radius + sea_level;
    let scenic = super::formation::scenic(seed);
    let warm = super::planet::Planet::atmosphere_from_seed(seed).surface_temperature_k > 290.0;
    let base = (anchor / STEP).floor();
    let top = anchor.length();
    let grow = |key: (i64, i64, i64), site: DVec3| -> Option<Prop> {
        let hash = spatial_seed(seed, 0x4d41_5249, key.0, key.1, key.2);
        if hash % 3 == 0 {
            return None;
        }
        let d = site.normalize();
        let column = generator.column(Vec3d::new(d.x, d.y, d.z), radius);
        let min_depth = if scenic { 1.2 } else { 0.5 };
        let Some((270, level)) = column.liquid().filter(|(_, l)| {
            *l > column.ground() + min_depth && (!scenic || *l <= ocean_top + 0.5)
        }) else {
            return None;
        };
        let home = d * column.ground();
        let owner = (home / STEP).floor();
        if (owner.x as i64, owner.y as i64, owner.z as i64) != key {
            return None;
        }
        let depth = level - column.ground();
        let roll = unit_float(mix64(hash ^ 0x4b49_4e44));
        let kind = match zone(depth) {
            Zone::Shore => PropKind::Seagrass,
            Zone::ReefFlat if warm && roll < 0.65 => PropKind::Coral,
            Zone::ReefFlat => PropKind::Seagrass,
            Zone::Shelf if !warm => PropKind::Kelp,
            Zone::Shelf if roll < 0.15 => PropKind::Coral,
            Zone::Shelf if roll < 0.5 => PropKind::Seagrass,
            _ => return None,
        };
        let mut params = genome(seed, column.biome(), kind);
        // Kelp reaches toward the light but never breaks the surface.
        if kind == PropKind::Kelp {
            params.height = params.height.min((depth - 1.0) as f32);
        }
        Some(Prop {
            cutout: 255,
            species: None,
            id: mix64(hash ^ 0x5245_4546),
            position: home,
            yaw: (unit_float(hash >> 7) * std::f64::consts::TAU) as f32,
            scale: (0.75 + unit_float(hash >> 21) * 0.5) as f32,
            kind,
            params,
            yields: kind.yield_item(false),
            emissive: 0.0,
        })
    };
    let mut known = std::mem::take(&mut memo.known);
    if std::mem::replace(&mut memo.planet, (seed, radius.to_bits())) != memo.planet {
        known.clear();
    }
    let mut found = Vec::new();
    for dx in -REACH..=REACH {
        for dy in -REACH..=REACH {
            for dz in -REACH..=REACH {
                let key = (base.x as i64 + dx, base.y as i64 + dy, base.z as i64 + dz);
                let site = (DVec3::new(key.0 as f64, key.1 as f64, key.2 as f64) + 0.5) * STEP;
                // Only the shell between the sea surface and ~60 m under it.
                let r = site.length();
                if r > top + 12.0 || r < top - 70.0 {
                    continue;
                }
                let grown = known.remove(&key).unwrap_or_else(|| grow(key, site));
                found.extend(grown);
                memo.known.insert(key, grown);
            }
        }
    }
    found.sort_by(|a, b| {
        a.position
            .distance_squared(anchor)
            .total_cmp(&b.position.distance_squared(anchor))
            .then(a.id.cmp(&b.id))
    });
    found.truncate(400);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Diagnostic: a shallow reef-flat column near the forest test site, to
    /// feed `AETHER_FORCE_SITE` for an underwater capture.
    #[test]
    #[ignore]
    fn probe_reef_site() {
        use crate::universe::planet::PlanetGenerator;
        use glam::DVec3;
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        let site = DVec3::new(-5939216.832629182, -835254.9713854063, 813439.2828765515);
        let up = site.normalize();
        let east = up.cross(DVec3::Z).normalize();
        let north = up.cross(east);
        for ring in 1..400 {
            let r = f64::from(ring) * 150.0;
            for k in 0..(ring * 6) {
                let a = f64::from(k) / f64::from(ring * 6) * std::f64::consts::TAU;
                let d = (up * planet.radius_m + east * (r * a.cos()) + north * (r * a.sin()))
                    .normalize();
                let column = generator.column(Vec3d::new(d.x, d.y, d.z), planet.radius_m);
                if let Some((270, level)) = column.liquid() {
                    let depth = level - column.ground();
                    if (8.0..14.0).contains(&depth) {
                        let p = d * column.ground();
                        eprintln!("recife a {r:.0} m, profundidade {depth:.1} m");
                        eprintln!("AETHER_FORCE_SITE={:.6},{:.6},{:.6}", p.x, p.y, p.z);
                        return;
                    }
                }
            }
        }
        eprintln!("nenhum recife em 60 km");
    }

    /// Diagnostic: what the reef site grows and which animals it spawns.
    #[test]
    #[ignore]
    fn probe_reef_contents() {
        use glam::DVec3;
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let site = DVec3::new(-5938190.539737, -838691.556819, 816162.177141);
        let props = decor(planet.seed, planet.radius_m, site);
        let mut kinds = std::collections::BTreeMap::new();
        for p in &props {
            *kinds.entry(format!("{:?}", p.kind)).or_insert(0) += 1;
        }
        eprintln!("decor {} {kinds:?}", props.len());
        let key = (site / 48.0).floor();
        let spawns = crate::simulation::biosphere::discover(
            &planet,
            (key.x as i64, key.y as i64, key.z as i64),
            Default::default(),
            &Default::default(),
            &[],
            &[],
        );
        for s in spawns.iter().filter(|s| s.water.is_some()) {
            eprintln!("  {} ({})", s.species.name, s.species.taxon.class);
        }
        eprintln!(
            "animais {} aquaticos {}",
            spawns.len(),
            spawns.iter().filter(|s| s.water.is_some()).count()
        );
    }

    /// Sea species come only from marine lineages, never from land plans.
    #[test]
    fn aquatic_species_are_marine_lineages() {
        use crate::universe::{biome::Biome, species};
        let biome = Biome::from_surface_id(161).unwrap();
        let mut classes = std::collections::BTreeSet::new();
        for seed in 0..300 {
            let s = species::aquatic(seed, biome, (seed % 4) as u8);
            assert_eq!(s.body, species::BodyPlan::Swimmer);
            assert!(matches!(
                s.taxon.class,
                "Actinopterygii"
                    | "Chondrichthyes"
                    | "Cephalopoda"
                    | "Malacostraca"
                    | "Scyphozoa"
                    | "Reptilia"
            ));
            classes.insert(s.taxon.class);
        }
        assert!(classes.len() >= 4, "{classes:?}");
    }

    /// The terrain mesher (`column`) and the analytic skin (`surface_radius`)
    /// must agree on the seabed, or props and animals float or sink.
    #[test]
    fn seabed_relief_agrees_between_column_and_surface_radius() {
        use crate::universe::planet::PlanetGenerator;
        let nav = crate::navigation::MothershipNavigationController::new(4242);
        let planet = nav.planets()[0].clone();
        let generator = PlanetGenerator::new(planet.seed);
        assert!(generator.sea().is_some());
        let radius = planet.radius_m;
        let mut checked = 0;
        for i in 0..900 {
            let a = f64::from(i) * 0.0070;
            let b = f64::from(i) * 0.0457;
            let d = Vec3d::new(a.cos() * b.cos(), b.sin(), a.sin() * b.cos());
            let column = generator.column(d, radius);
            if column.liquid().is_some_and(|(_, l)| l > column.ground()) {
                let analytic = generator.surface_radius(d, radius);
                assert!(
                    (analytic - column.ground()).abs() < 1e-6,
                    "leito {} vs {}",
                    column.ground(),
                    analytic
                );
                checked += 1;
            }
        }
        assert!(checked > 0, "nenhuma coluna oceânica testada");
    }

    #[test]
    fn relief_never_surfaces_the_floor_and_zones_differ() {
        let seed = 4242;
        let mut by_zone = std::collections::HashMap::<Zone, (f64, f64)>::new();
        for i in 0..4000 {
            let p = Vec3d::new(f64::from(i) * 7.3, 0.0, f64::from(i % 97) * 11.0);
            for depth in [2.0, 10.0, 35.0, 120.0, 900.0] {
                let r = relief(seed, p, depth);
                assert!(r.is_finite());
                assert!(depth - r >= 1.0 - 1e-9, "fundo emergiu: {depth} {r}");
                let e = by_zone.entry(zone(depth)).or_insert((f64::MAX, f64::MIN));
                e.0 = e.0.min(r);
                e.1 = e.1.max(r);
            }
        }
        // Abyss relief spans tens of metres (mounts / trenches), shore < 1 m.
        let span = |z| by_zone[&z].1 - by_zone[&z].0;
        assert!(span(Zone::Shore) < 1.5);
        assert!(span(Zone::Abyss) > 20.0);
        assert!(span(Zone::ReefFlat) > 2.0);
    }
}
