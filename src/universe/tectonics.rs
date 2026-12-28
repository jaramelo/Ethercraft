//! Worldgen v10 · volcanism: cinder cones, stratovolcanoes, calderas and
//! shields, hotspot chains, lava and ash fields around them, and rare
//! eruptions as world events. Relief stays inside the v9 amplitude.
use super::v10::{noise, on, own_cell, smooth, unit, Feature};
use crate::core::seed::mix64;
use glam::DVec3;

const CELL: f64 = 5200.0;
const MARGIN: f64 = 1500.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cone,
    Strato,
    Caldera,
    Shield,
}

impl Kind {
    pub const fn label(self) -> &'static str {
        match self {
            Kind::Cone => "cone de escória",
            Kind::Strato => "estratovulcão",
            Kind::Caldera => "caldeira",
            Kind::Shield => "vulcão-escudo",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volcano {
    pub center: DVec3,
    pub radius: f64,
    pub height: f64,
    pub kind: Kind,
    pub active: bool,
    pub hash: u64,
}

/// How volcanic the world is (0..1): hot and young classes erupt most.
pub fn activity(seed: u64) -> f64 {
    let class = super::planet_class::class_of(seed).id;
    match class {
        9 | 10 | 24 | 28 | 40 | 43 => 0.9,
        41 | 42 => 0.0,
        12 | 26 | 60 => 0.6,
        _ => 0.18 + unit(seed, 0x564f_4c43) * 0.25,
    }
}

/// Hotspot track: a seeded great circle; volcanoes near it are likelier,
/// so they line up in chains like Hawaii.
fn hotspot_axis(seed: u64) -> DVec3 {
    let a = unit(seed, 0x484f_5431) * std::f64::consts::TAU;
    let z = unit(seed, 0x484f_5432) * 2.0 - 1.0;
    let r = (1.0 - z * z).sqrt();
    DVec3::new(r * a.cos(), r * a.sin(), z)
}

pub fn volcano_near(seed: u64, p: DVec3, radius: f64) -> Option<Volcano> {
    if !on(seed, Feature::Tectonics) || radius < 200_000.0 {
        return None;
    }
    let cell = own_cell(seed, 0x564f_4c43_414e, p, radius, CELL, MARGIN)?;
    let along = cell.center.normalize().dot(hotspot_axis(seed)).abs();
    let chain = smooth(0.06, 0.0, along);
    let chance = activity(seed) * 0.35 + chain * 0.55;
    if unit(cell.hash, 9) >= chance {
        return None;
    }
    let kind = match mix64(cell.hash) % 10 {
        0..=3 => Kind::Cone,
        4..=6 => Kind::Strato,
        7 => Kind::Caldera,
        _ => Kind::Shield,
    };
    let (r, h) = match kind {
        Kind::Cone => (260.0 + unit(cell.hash, 4) * 260.0, 60.0 + unit(cell.hash, 5) * 70.0),
        Kind::Strato => (800.0 + unit(cell.hash, 4) * 500.0, 180.0 + unit(cell.hash, 5) * 80.0),
        Kind::Caldera => (900.0 + unit(cell.hash, 4) * 450.0, 110.0 + unit(cell.hash, 5) * 50.0),
        Kind::Shield => (1100.0 + unit(cell.hash, 4) * 300.0, 70.0 + unit(cell.hash, 5) * 50.0),
    };
    Some(Volcano {
        center: cell.center,
        radius: r,
        height: h,
        kind,
        active: unit(cell.hash, 6) < 0.25 + chain * 0.4,
        hash: cell.hash,
    })
}

impl Volcano {
    /// Height added at horizontal distance `d` from the summit axis.
    pub fn profile(&self, d: f64) -> f64 {
        let x = d / self.radius;
        if x >= 1.0 {
            return 0.0;
        }
        let rough = 1.0 + 0.04 * ((x * 37.0 + self.hash as f64 % 7.0).sin());
        match self.kind {
            Kind::Cone => {
                let crater = if x < 0.12 { (0.12 - x) * 2.2 } else { 0.0 };
                self.height * ((1.0 - x).powf(1.3) - crater) * rough
            }
            Kind::Strato => {
                let crater = if x < 0.06 { (0.06 - x) * 3.5 } else { 0.0 };
                self.height * ((1.0 - x).powf(2.2) - crater) * rough
            }
            Kind::Caldera => {
                let rim = (-((x - 0.55) / 0.18).powi(2)).exp();
                let floor = if x < 0.5 { 0.35 } else { 0.0 };
                self.height * (rim * (1.0 - x * 0.3) - floor * smooth(0.5, 0.35, x)) * rough
            }
            Kind::Shield => self.height * (1.0 - x * x).powf(1.5) * rough,
        }
    }

    fn distance(&self, p: DVec3) -> f64 {
        let up = self.center.normalize();
        let d = p - self.center;
        (d - up * d.dot(up)).length()
    }

    /// Lava fills the summit crater of an active cone or strato.
    pub fn lava_pool(&self, p: DVec3) -> bool {
        self.active && matches!(self.kind, Kind::Cone | Kind::Strato) && self.distance(p) < self.radius * 0.05
    }
}

/// Relief added by volcanoes (metres). Cheap: one hash per sample.
pub fn relief(seed: u64, p: DVec3, radius: f64) -> f64 {
    volcano_near(seed, p, radius).map_or(0.0, |v| v.profile(v.distance(p)))
}

/// Surface material around volcanoes: lava fields, ash and fresh basalt.
pub fn surface_block(seed: u64, p: DVec3, radius: f64) -> Option<u16> {
    let v = volcano_near(seed, p, radius)?;
    let x = v.distance(p) / v.radius;
    if v.lava_pool(p) {
        return Some(273);
    }
    let field = noise(seed, 0x4c41_5641, p, 1.0 / 60.0);
    if x < 0.35 && v.active {
        Some(24)
    } else if x < 0.9 && field > 0.15 {
        Some(1)
    } else if x < 1.0 && v.active && field < -0.35 {
        Some(super::geology::RHYOLITE)
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eruption {
    pub volcano: Volcano,
    /// 0..1 through the event.
    pub progress: f64,
}

const CYCLE_DAYS: f64 = 60.0;
const LASTS_DAYS: f64 = 0.6;

fn outbreak(hash: u64, slot: f64) -> f64 {
    slot * CYCLE_DAYS + unit(hash ^ slot as u64, 0x4552) * (CYCLE_DAYS - 1.0)
}

/// Day the next eruption of this volcano starts, from `day` on.
pub fn next_eruption(v: &Volcano, day: f64) -> f64 {
    next_eruption_of(v.hash, day)
}

pub fn next_eruption_of(volcano: u64, day: f64) -> f64 {
    let slot = (day / CYCLE_DAYS).floor();
    let start = outbreak(volcano, slot);
    if start >= day { start } else { outbreak(volcano, slot + 1.0) }
}

/// Rare eruptions: each active volcano erupts for 0.6 game days about once in
/// 60 days. Deterministic from the seed and the day.
pub fn eruption(seed: u64, p: DVec3, radius: f64, day: f64) -> Option<Eruption> {
    let v = volcano_near(seed, p, radius).filter(|v| v.active)?;
    let progress = (day - outbreak(v.hash, (day / CYCLE_DAYS).floor())) / LASTS_DAYS;
    (0.0..1.0).contains(&progress).then_some(Eruption { volcano: v, progress })
}

/// Cells an eruption has covered by `progress` (0..1): three lava tongues
/// run down the flanks from the summit; the advancing front (last 10 m) is
/// lava (273), the cooled flow behind it basalt (1). `surface` gives the
/// ground radius along a direction. Deterministic, so re-applying is a no-op.
pub fn flow_cells(v: &Volcano, progress: f64, surface: impl Fn(DVec3) -> f64) -> Vec<(DVec3, u16)> {
    let up = v.center.normalize();
    let (e, n) = super::v10::frame(up);
    let reach = v.radius * 0.9 * progress.clamp(0.0, 1.0);
    let mut out = Vec::new();
    for k in 0..3u64 {
        let az = unit(v.hash, 0x464c_4f57 + k) * std::f64::consts::TAU;
        let dir = e * az.cos() + n * az.sin();
        let mut s = v.radius * 0.06;
        while s <= reach {
            let wobble = (s / 23.0 + k as f64).sin() * 4.0;
            let side = dir.cross(up);
            let p = v.center + dir * s + side * wobble;
            let d = p.normalize();
            let r = surface(d);
            let block = if reach - s < 10.0 { 273 } else { 1 };
            for w in [-1.0, 0.0, 1.0] {
                let q = (p + side * w).normalize();
                out.push((q * (r + 0.5), block));
            }
            s += 1.0;
        }
    }
    out
}

/// Hot vents (geysers on wet worlds, fumaroles on dry ones) ring active
/// volcanoes; formations.rs draws them, this says where they belong.
pub fn vent_strength(seed: u64, p: DVec3, radius: f64) -> f64 {
    volcano_near(seed, p, radius)
        .filter(|v| v.active)
        .map_or(0.0, |v| {
            let x = v.distance(p) / v.radius;
            smooth(1.4, 1.0, x) * smooth(0.5, 0.8, x)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn eruption_flows_grow_with_progress_and_end_as_basalt() {
        let seed = hot_world();
        let r = 2_000_000.0;
        let v = (0..20_000)
            .find_map(|k| {
                let a = k as f64 * 0.0137;
                volcano_near(seed, DVec3::new(a.cos(), (a * 0.7).sin(), a.sin()).normalize() * r, r).filter(|v| v.active)
            })
            .expect("no active volcano");
        let flat = |d: DVec3| d.length() * r;
        let early = flow_cells(&v, 0.2, flat);
        let late = flow_cells(&v, 1.0, flat);
        assert!(!early.is_empty() && late.len() > early.len());
        assert!(late.iter().any(|c| c.1 == 273) && late.iter().any(|c| c.1 == 1));
        assert_eq!(late, flow_cells(&v, 1.0, flat), "flows not deterministic");
    }

    fn hot_world() -> u64 {
        V10_MARKER | (9 << 40) | (1400 << 28) | 0x77
    }

    #[test]
    fn volcanoes_are_seamless_bounded_and_include_every_kind() {
        let seed = hot_world();
        let r = 3_000_000.0;
        let mut kinds = std::collections::HashSet::new();
        let mut max: f64 = 0.0;
        for i in 0..20_000 {
            let a = i as f64 * 0.0137;
            let p = DVec3::new(a.cos(), (a * 0.31).sin(), a.sin()).normalize() * r;
            if let Some(v) = volcano_near(seed, p, r) {
                kinds.insert(v.kind as u8);
                // Neighbouring samples on either side agree on the volcano.
                let q = (p + DVec3::new(3.0, 0.0, 0.0)).normalize() * r;
                if v.distance(q) < v.radius * 0.9 {
                    assert_eq!(volcano_near(seed, q, r).map(|w| w.hash), Some(v.hash));
                }
            }
            max = max.max(relief(seed, p, r));
        }
        assert!(kinds.len() >= 3, "{kinds:?}");
        assert!(max > 50.0 && max < 300.0, "{max}");
    }

    #[test]
    fn eruptions_are_rare_and_deterministic() {
        let seed = hot_world();
        let r = 3_000_000.0;
        let p = (0..50_000)
            .map(|i| DVec3::new((i as f64 * 0.01).cos(), 0.3, (i as f64 * 0.01).sin()).normalize() * r)
            .find(|p| volcano_near(seed, *p, r).is_some_and(|v| v.active))
            .expect("an active volcano");
        let days: Vec<_> = (0..12_000).filter(|d| eruption(seed, p, r, *d as f64 * 0.05).is_some()).collect();
        assert!(!days.is_empty() && days.len() < 600, "{}", days.len());
        assert_eq!(eruption(seed, p, r, 3.3), eruption(seed, p, r, 3.3));
    }
}
