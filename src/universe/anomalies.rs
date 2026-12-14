//! Worldgen v10 · anomalies. Rare catalogued anomaly worlds (egg, hive,
//! flesh, rogue) with dossier lore, and several extreme-danger zones per
//! planet: marked from afar, harsher than the land around them, with their
//! own rare loot.
use super::v10::{on, own_cell, unit, Feature};
use crate::core::seed::mix64;
use glam::DVec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anomaly {
    Egg,
    Hive,
    Flesh,
    Rogue,
}

impl Anomaly {
    pub const fn label(self) -> &'static str {
        match self {
            Anomaly::Egg => "mundo-ovo",
            Anomaly::Hive => "mundo-colmeia",
            Anomaly::Flesh => "mundo de carne",
            Anomaly::Rogue => "planeta errante",
        }
    }
    /// Dossier lore. Every anomaly descends from Earth life or physics: no aliens.
    pub const fn lore(self) -> &'static str {
        match self {
            Anomaly::Egg => "Crosta lisa e calcária sobre um oceano morno. Sondas pré-guerra encontraram embriões de recifes projetados, dormentes há milênios.",
            Anomaly::Hive => "Colônias de insetos sociais do Protocolo Quimera cobriram o planeta de torres de cera e argila; a rede ainda zumbe.",
            Anomaly::Flesh => "Um tapete microbiano vermelho, descendente de culturas de laboratório, recobre a rocha como pele viva e quente.",
            Anomaly::Rogue => "Ejetado de sua estrela, vaga no escuro. Só o calor do núcleo mantém lagos sob o gelo.",
        }
    }
}

/// The anomaly this world is, if any (about 1 in 120 v10 worlds besides rogues).
pub fn anomaly(seed: u64) -> Option<Anomaly> {
    if !on(seed, Feature::Anomalies) {
        return None;
    }
    if super::space_v10::is_rogue(seed) {
        return Some(Anomaly::Rogue);
    }
    let r = unit(seed, 0x414e_4f4d);
    match r {
        r if r < 0.003 => Some(Anomaly::Egg),
        r if r < 0.006 => Some(Anomaly::Hive),
        r if r < 0.008 => Some(Anomaly::Flesh),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hazard {
    Heat,
    Cold,
    Radiation,
    Toxic,
    Pressure,
}

impl Hazard {
    pub const fn label(self) -> &'static str {
        match self {
            Hazard::Heat => "zona de calor extremo",
            Hazard::Cold => "zona de frio extremo",
            Hazard::Radiation => "zona radioativa",
            Hazard::Toxic => "zona tóxica",
            Hazard::Pressure => "zona de sobrepressão",
        }
    }
    /// Beacon block placed on the rim so the zone reads from far away.
    pub const fn marker_block(self) -> u16 {
        match self {
            Hazard::Heat => super::geology::SULFUR,
            Hazard::Cold => crate::voxel::block::CRYSTAL_ORE,
            Hazard::Radiation | Hazard::Toxic | Hazard::Pressure => crate::voxel::block::LAMP_ID,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub hazard: Hazard,
    pub center: DVec3,
    pub radius_m: f64,
    /// HUD warns from here, well outside the harmful core.
    pub warning_m: f64,
    /// Damage multiplier on the environment at the centre (1 = normal).
    pub severity: f32,
    pub hash: u64,
}

impl Zone {
    /// 0 outside, 1 at the centre; smooth so damage ramps in, never surprises.
    pub fn intensity(&self, p: DVec3) -> f64 {
        let d = self.center.distance(p);
        if d >= self.radius_m {
            0.0
        } else {
            let t = 1.0 - d / self.radius_m;
            t * t * (3.0 - 2.0 * t)
        }
    }
    pub fn warns(&self, p: DVec3) -> bool {
        self.center.distance(p) < self.warning_m
    }
    /// Chest state for the zone's cache: always a relic chest.
    pub const fn loot_state(&self) -> u8 {
        super::ruins::RELIC_CHEST
    }
}

const ZONE_CELL: f64 = 7000.0;
const ZONE_DOMAIN: u64 = 0x5a4f_4e45_3130;

fn hazard_for(seed: u64, hash: u64) -> Hazard {
    let class = super::planet_class::class_of(seed).id;
    let hot = matches!(class, 9 | 10 | 11 | 12 | 45);
    let cold = matches!(class, 5 | 6 | 7 | 8 | 21);
    match (hash % 5, hot, cold) {
        (0 | 1, true, _) => Hazard::Heat,
        (0 | 1, _, true) => Hazard::Cold,
        (0, ..) => Hazard::Radiation,
        (1, ..) => Hazard::Toxic,
        (2, ..) => Hazard::Pressure,
        (3, ..) => Hazard::Radiation,
        _ => Hazard::Toxic,
    }
}

fn zone_in_cell(seed: u64, radius: f64, p: DVec3) -> Option<Zone> {
    let cell = own_cell(seed, ZONE_DOMAIN, p, radius, ZONE_CELL, 600.0)?;
    if unit(cell.hash, 9) > 0.22 {
        return None;
    }
    let r = 120.0 + unit(cell.hash, 4) * 260.0;
    Some(Zone {
        hazard: hazard_for(seed, cell.hash),
        center: cell.center,
        radius_m: r,
        warning_m: r + 150.0,
        severity: 2.0 + unit(cell.hash, 5) as f32 * 3.0,
        hash: cell.hash,
    })
}

/// The zone (if any) whose influence covers `p`.
pub fn zone_at(seed: u64, radius: f64, p: DVec3) -> Option<Zone> {
    if !on(seed, Feature::Anomalies) || radius <= 200_000.0 {
        return None;
    }
    let q = p.normalize_or_zero() * radius;
    let b = (q / ZONE_CELL).floor();
    for dx in -1..=1 {
        for dy in -1..=1 {
            for dz in -1..=1 {
                let probe = (b + DVec3::new(dx as f64, dy as f64, dz as f64) + DVec3::splat(0.5)) * ZONE_CELL;
                if let Some(z) = zone_in_cell(seed, radius, probe) {
                    if z.warns(q) {
                        return Some(z);
                    }
                }
            }
        }
    }
    None
}

/// Zones on a planet found by scanning a lattice around `near`, for the atlas.
pub fn zones_near(seed: u64, radius: f64, near: DVec3, reach_m: f64) -> Vec<Zone> {
    if !on(seed, Feature::Anomalies) {
        return Vec::new();
    }
    let k = (reach_m / ZONE_CELL).ceil() as i32;
    let mut out: Vec<Zone> = Vec::new();
    for dx in -k..=k {
        for dy in -k..=k {
            for dz in -k..=k {
                let q = near + DVec3::new(dx as f64, dy as f64, dz as f64) * ZONE_CELL;
                if let Some(z) = zone_in_cell(seed, radius, q) {
                    if z.center.distance(near) <= reach_m && !out.iter().any(|o| o.hash == z.hash) {
                        out.push(z);
                    }
                }
            }
        }
    }
    out
}

pub fn catalogue_key(seed: u64) -> Option<u64> {
    anomaly(seed).map(|a| mix64(seed ^ a as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::{formation, star_system::StarSystem};

    #[test]
    fn every_anomaly_kind_appears_and_has_lore() {
        let mut found = std::collections::HashSet::new();
        for s in 0..6000u64 {
            for p in StarSystem::generate_version(mix64(s ^ 0x41), formation::V10, false).planets {
                if let Some(a) = anomaly(p.seed) {
                    assert!(a.lore().len() > 40);
                    found.insert(a);
                }
            }
            if found.len() == 4 {
                break;
            }
        }
        assert_eq!(found.len(), 4, "missing anomaly kinds: {found:?}");
    }

    #[test]
    fn extreme_zones_are_several_marked_and_rewarding() {
        let seed = (0..200u64)
            .flat_map(|s| StarSystem::generate_version(mix64(s ^ 0x5a), formation::V10, false).planets)
            .find(|p| p.landable() && p.radius_m > 1_000_000.0 && on(p.seed, Feature::Anomalies))
            .unwrap();
        let near = DVec3::Z * seed.radius_m;
        let zones = zones_near(seed.seed, seed.radius_m, near, 60_000.0);
        assert!(zones.len() >= 3, "only {} zones", zones.len());
        for z in &zones {
            assert!(z.warning_m > z.radius_m, "invisible trap");
            assert_eq!(z.loot_state(), crate::universe::ruins::RELIC_CHEST);
            assert!(z.hazard.marker_block() != 0);
            assert!(z.intensity(z.center) > 0.99 && z.intensity(z.center + DVec3::X * z.radius_m * 1.01) == 0.0);
            let at = zone_at(seed.seed, seed.radius_m, z.center).expect("zone not found at its centre");
            assert_eq!(at.hash, z.hash);
        }
    }
}
