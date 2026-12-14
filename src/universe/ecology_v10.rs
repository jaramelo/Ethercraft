//! Worldgen v10 · ecology. No new biome ids: the biome palette is read through
//! five factors (climate, soil, altitude, water, radiation); borders become
//! ecotones where both sides mix; flora competes in a static spatial
//! succession; wild animals reproduce under a population cap (no food chain,
//! no migration); rare micro-biomes of 50–200 m break monotony.
use super::v10::{noise, on, own_cell, smooth, unit, Feature};
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Factors {
    /// 0 cold .. 1 hot, from latitude and season-free mean climate.
    pub climate: f64,
    /// -1 draining/poor .. +1 water-holding/rich soil.
    pub soil: f64,
    /// Metres above datum (coarse).
    pub altitude: f64,
    /// 0 dry .. 1 wet.
    pub water: f64,
    /// 0 sheltered .. 1 irradiated.
    pub radiation: f64,
}

pub fn factors(seed: u64, dir: DVec3) -> Factors {
    let up = dir.normalize_or_zero();
    let lat = super::climate_v10::latitude(seed, up);
    let ground = up * 4e6;
    let altitude = noise(seed, 1, ground, 1.0 / 1500.0) * 180.0;
    let class = super::planet_class::class_of(seed).id;
    let wet = super::planet_class::sea_of(class).is_some() || super::ecology::biosphere(seed);
    use super::geology::Province::*;
    let soil = match super::geology::province(seed, crate::core::math::Vec3d::new(ground.x, ground.y, ground.z)) {
        Sedimentary | Alluvial | Karst => 0.7,
        Basaltic | FloodBasalt | VolcanicArc => 0.35,
        Eolian | Evaporite => -0.7,
        Glacial => -0.2,
        _ => 0.0,
    };
    let radiation = match class {
        16 | 31 | 27 => 0.8,
        _ => 0.1 + unit(seed, 0x5241_44) * 0.2,
    } * (1.0 - super::atmosphere_v10::magnetosphere(seed) * 0.5);
    Factors {
        climate: (1.0 - lat.sin().powi(2) * 1.3 - altitude.max(0.0) / 900.0).clamp(0.0, 1.0),
        soil,
        altitude,
        water: super::climate_v10::base_humidity(seed, up, wet),
        radiation,
    }
}

/// Palette coordinates (temperature quantile, humidity quantile) from the
/// five factors. Deterministic: the same factors always give the same biome.
pub fn quantiles(f: &Factors) -> (f64, f64) {
    let t = f.climate * 0.9 + 0.05 - f.radiation * 0.08;
    let h = f.water * 0.8 + f.soil * 0.12 + 0.04 - f.radiation * 0.05;
    (t.clamp(0.0, 0.999), h.clamp(0.0, 1.0))
}

/// Width of the ecotone dither: v10 borders mix over ~2x the v9 width.
pub const ECOTONE_T: f64 = 0.075;
pub const ECOTONE_H: f64 = 0.085;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Clearing,
    Young,
    Mature,
    OldGrowth,
}

impl Stage {
    /// Plant density multiplier for vegetation placement.
    pub const fn density(self) -> f64 {
        match self {
            Stage::Clearing => 0.15,
            Stage::Young => 0.7,
            Stage::Mature => 1.0,
            Stage::OldGrowth => 1.25,
        }
    }
    pub const fn label(self) -> &'static str {
        match self {
            Stage::Clearing => "clareira",
            Stage::Young => "mata jovem",
            Stage::Mature => "mata madura",
            Stage::OldGrowth => "dossel antigo",
        }
    }
}

/// Static succession in space: clearings, young stands, mature woods and old
/// growth whose dominant tree shades out the rest.
pub fn succession(seed: u64, p: DVec3) -> Stage {
    if !on(seed, Feature::Ecology) {
        return Stage::Mature;
    }
    match noise(seed, 0x5355_4343, p, 1.0 / 180.0) + noise(seed, 0x5355_4344, p, 1.0 / 45.0) * 0.3 {
        v if v < -0.45 => Stage::Clearing,
        v if v < -0.05 => Stage::Young,
        v if v < 0.45 => Stage::Mature,
        _ => Stage::OldGrowth,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Micro {
    CrystalGarden,
    HotSpringCrust,
    FungalRing,
    BoneYard,
    BlackSand,
}

impl Micro {
    pub const fn label(self) -> &'static str {
        match self {
            Micro::CrystalGarden => "jardim de cristais",
            Micro::HotSpringCrust => "crosta de fonte termal",
            Micro::FungalRing => "anel de fungos",
            Micro::BoneYard => "cemitério de ossos",
            Micro::BlackSand => "praia de areia negra",
        }
    }
    pub const fn block(self) -> u16 {
        match self {
            Micro::CrystalGarden => 12,
            Micro::HotSpringCrust => super::geology::GYPSUM,
            Micro::FungalRing => 28,
            Micro::BoneYard => crate::voxel::block::OSSIFIED_BONE,
            Micro::BlackSand => 1,
        }
    }
}

/// Few, small (50–200 m) patches with their own ground.
pub fn micro_biome(seed: u64, p: DVec3, radius: f64) -> Option<Micro> {
    if !on(seed, Feature::Ecology) {
        return None;
    }
    let c = own_cell(seed, 0x4d49_4352, p, radius, 1400.0, 260.0)?;
    if unit(c.hash, 7) > 0.22 {
        return None;
    }
    let r0 = 50.0 + unit(c.hash, 4) * 150.0;
    let edge = noise(seed, 0x4d45, p, 1.0 / 30.0) * 12.0;
    if p.distance(c.center) > r0 + edge {
        return None;
    }
    Some([Micro::CrystalGarden, Micro::HotSpringCrust, Micro::FungalRing, Micro::BoneYard, Micro::BlackSand][(c.hash % 5) as usize])
}

/// Per-species cap for wild reproduction in the active neighbourhood.
pub const SPECIES_CAP: usize = 5;

/// Whether a pair may produce one young this check (~every 45 s): needs two
/// adults within 12 m, room under both caps and a seeded chance.
pub fn may_breed(seed: u64, adults_nearby: usize, of_species: usize, total: usize, max_total: usize, tick: u64) -> bool {
    on(seed, Feature::Ecology)
        && adults_nearby >= 2
        && of_species < SPECIES_CAP
        && total < max_total
        && unit(seed ^ tick, 0x4252_4544) < 0.35
}

/// Ecology feeds gameplay: richer stands yield more, old growth and bone yards
/// hide more danger.
pub fn harvest_bonus(seed: u64, p: DVec3) -> f64 {
    succession(seed, p).density().sqrt()
}

pub fn danger(seed: u64, p: DVec3, radius: f64) -> f64 {
    let base = match succession(seed, p) {
        Stage::OldGrowth => 1.3,
        Stage::Clearing => 0.8,
        _ => 1.0,
    };
    base * if micro_biome(seed, p, radius) == Some(Micro::BoneYard) { 1.5 } else { 1.0 }
}

/// Ecotone width in the field (0..1 share of a border band that mixes).
pub fn ecotone_mix(seed: u64, p: DVec3) -> f64 {
    let band = smooth(-1.0, 1.0, noise(seed, 0x4543_4f54, p, 1.0 / 26.0));
    (band * (ECOTONE_T / ECOTONE_H)).clamp(0.0, 1.0)
}

/// Which side of a biome border an animal belongs to: inside the ecotone
/// band a share of spawns (up to half) take the neighbouring biome, so the
/// border holds species of both sides.
pub fn ecotone_pick<B: Copy + PartialEq>(seed: u64, p: DVec3, here: B, neighbour: B, hash: u64) -> B {
    if !on(seed, Feature::Ecology) || here == neighbour {
        return here;
    }
    if unit(hash, 0x4543_4f50) < ecotone_mix(seed, p) * 0.5 {
        neighbour
    } else {
        here
    }
}

/// Water warm enough for fish at this spot (v10 climate: no fish in water
/// that freezes, e.g. polar seas and high cold lakes).
pub fn fish_water(seed: u64, base_k: f64, p: DVec3, radius: f64) -> bool {
    !on(seed, Feature::Ecology) || super::climate_v10::ambient_k(seed, base_k, p, radius, 0.0) >= 271.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn ecotone_holds_species_of_both_sides_and_fish_avoid_frozen_water() {
        let seed = V10_MARKER | (1 << 40) | (288 << 28) | 5;
        let mut sides = std::collections::HashSet::new();
        for k in 0..2000u64 {
            let p = DVec3::new(k as f64 * 3.1, 7.0, 11.0) + DVec3::splat(2_000_000.0);
            sides.insert(ecotone_pick(seed, p, 1u8, 2u8, crate::core::seed::mix64(k)));
        }
        assert_eq!(sides.len(), 2, "ecotone held a single side");
        assert_eq!(ecotone_pick(288 << 28, DVec3::ONE, 1u8, 2u8, 9), 1, "v9 changed");
        let r = 2_000_000.0;
        let pole = super::super::climate_v10::pole(seed) * r;
        assert!(!fish_water(seed, 262.0, pole, r));
        assert!(fish_water(288 << 28, 262.0, pole, r));
    }

    #[test]
    fn biome_is_reproducible_from_the_five_factors() {
        let seed = V10_MARKER | (1 << 40) | (288 << 28) | 5;
        let d = DVec3::new(0.3, 0.5, 0.8).normalize();
        let a = factors(seed, d);
        assert_eq!(a, factors(seed, d));
        assert_eq!(quantiles(&a), quantiles(&a));
        let hot = Factors { climate: 0.9, ..a };
        let cold = Factors { climate: 0.1, ..a };
        assert!(quantiles(&hot).0 > quantiles(&cold).0);
        let wet = Factors { water: 0.9, ..a };
        let dry = Factors { water: 0.1, ..a };
        assert!(quantiles(&wet).1 > quantiles(&dry).1);
    }

    #[test]
    fn reproduction_respects_the_population_cap() {
        let seed = V10_MARKER | (1 << 40) | (288 << 28) | 5;
        assert!(!(0..400).any(|t| may_breed(seed, 3, SPECIES_CAP, 4, 24, t)));
        assert!(!(0..400).any(|t| may_breed(seed, 3, 1, 24, 24, t)));
        assert!(!(0..400).any(|t| may_breed(seed, 1, 1, 4, 24, t)));
        assert!((0..400).any(|t| may_breed(seed, 3, 1, 4, 24, t)));
    }

    #[test]
    fn succession_has_every_stage_and_micro_biomes_are_rare() {
        let seed = V10_MARKER | (1 << 40) | (288 << 28) | 5;
        let r = 3_000_000.0;
        let mut stages = std::collections::HashSet::new();
        let mut micro = 0;
        let n = 30_000;
        for i in 0..n {
            let a = i as f64 * 7.0 / r;
            let p = DVec3::new(a.cos(), 0.4, a.sin()).normalize() * r;
            stages.insert(succession(seed, p) as u8);
            micro += usize::from(micro_biome(seed, p, r).is_some());
        }
        assert_eq!(stages.len(), 4);
        assert!(micro > 0 && micro < n / 10, "{micro}");
    }
}
