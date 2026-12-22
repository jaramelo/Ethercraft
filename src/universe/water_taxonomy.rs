//! Lineages of running and standing water. Form comes from continuous genes
//! (rivers) or from the lake's own id, so no two waters share one drawing;
//! the class names only read those genes back.
use crate::core::{math::Vec3d, seed::mix64};
use glam::DVec3;
use std::f64::consts::TAU;

fn unit(id: u64, gene: u64) -> f64 {
    super::v10::unit(id, gene.wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

/// Genes of the river country around `p`: smooth, so a river never jumps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverGenes {
    /// Sideways wander of the channel, metres.
    pub wander: f64,
    pub breadth: f64,
    pub depth: f64,
}

pub fn river(seed: u64, p: DVec3) -> RiverGenes {
    let gene = |domain| (super::v10::noise(seed, domain, p, 1.0 / 3000.0) + 1.0) * 0.5;
    RiverGenes {
        wander: 4.0 + gene(0x5249_5631) * 15.0,
        breadth: 0.7 + gene(0x5249_5632) * 0.8,
        depth: 0.7 + gene(0x5249_5633) * 0.9,
    }
}

/// Where `p` falls once the channel's wander is undone.
pub fn meander(seed: u64, p: DVec3, wander: f64) -> DVec3 {
    let n = |domain| super::planet::value_noise(seed, domain, Vec3d::new(p.x, p.y, p.z), 1.0 / 85.0);
    let w = DVec3::new(n(0x4d45_4131), n(0x4d45_4132), n(0x4d45_4133));
    let up = p.normalize();
    p + (w - up * w.dot(up)) * wander
}

pub fn river_name(seed: u64, p: DVec3, half_width: f64) -> String {
    let g = river(seed, p);
    let order = match half_width {
        w if w < 3.0 => "Córrego",
        w if w < 5.5 => "Ribeirão",
        _ => "Rio",
    };
    let family = match g.wander {
        w if w < 9.0 => "de leito reto",
        w if w < 13.5 => "sinuoso",
        _ => "meandrante",
    };
    let genus = if g.depth > 1.15 { "encaixado" } else { "raso" };
    let basin = (p / 6000.0).floor();
    let id = crate::core::seed::spatial_seed(seed, 0x4241_4349, basin.x as i64, basin.y as i64, basin.z as i64);
    format!("{order} {} · {family}, {genus}", super::taxonomy::proper_name(id))
}

/// Outline and floor of one lake, from its id alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lake {
    pub id: u64,
    pub radius: f64,
}

impl Lake {
    /// Widest outline relative to `radius`.
    pub const MAX_LOBE: f64 = 1.6;

    pub fn new(id: u64) -> Self {
        Self { id, radius: 12.0 + unit(id, 1).powi(2) * 42.0 }
    }

    /// Shore distance from the centre in the direction `angle`.
    pub fn shore(&self, angle: f64) -> f64 {
        let lobes: f64 = [(2.0, 0.28), (3.0, 0.17), (5.0, 0.10), (9.0, 0.05)]
            .iter()
            .enumerate()
            .map(|(i, (k, most))| {
                let i = i as u64;
                (angle * k + unit(self.id, 20 + i) * TAU).sin() * most * unit(self.id, 10 + i)
            })
            .sum();
        self.radius * (1.0 + lobes)
    }

    pub fn depth(&self) -> f64 {
        1.6 + self.radius * (0.05 + unit(self.id, 2) * 0.12)
    }

    /// Radius of the island in the middle, 0 for most lakes.
    pub fn island(&self) -> f64 {
        if self.radius > 24.0 && unit(self.id, 3) < 0.3 { self.radius * (0.12 + unit(self.id, 4) * 0.14) } else { 0.0 }
    }

    pub fn name(&self) -> String {
        let order = if self.radius < 20.0 { "Lagoa" } else { "Lago" };
        let family = match unit(self.id, 10) {
            u if u < 0.35 => "arredondado",
            u if u < 0.7 => "lobado",
            _ => "alongado",
        };
        let genus = if self.island() > 0.0 { "com ilha" } else if self.depth() > 6.0 { "profundo" } else { "raso" };
        format!("{order} {} · {family}, {genus}", super::taxonomy::proper_name(mix64(self.id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lakes_differ_and_stay_inside_their_bound() {
        let mut shapes = std::collections::HashSet::new();
        for i in 0..2000u64 {
            let lake = Lake::new(mix64(i));
            for k in 0..32 {
                let r = lake.shore(f64::from(k) * TAU / 32.0);
                assert!(r > lake.radius * 0.39 && r <= lake.radius * Lake::MAX_LOBE);
                assert!(lake.island() < r);
            }
            shapes.insert(format!("{:.2} {:.2} {:.2}", lake.radius, lake.shore(0.0), lake.shore(1.0)));
        }
        assert!(shapes.len() > 1900, "only {} outlines", shapes.len());
    }
}
