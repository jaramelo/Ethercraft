//! Species of grasses, ferns, reeds and wildflowers. A species is a 64-bit id
//! made from planet, biome, region and niche; lineage, name, colour, stature
//! and posture are all read from it, so the catalogue is never stored.
use super::{props::PropKind, taxonomy, v10::unit};
use crate::core::seed::{mix64, spatial_seed};
use glam::DVec3;

/// Metres of ground that share one set of species.
const REGION_M: f64 = 220.0;
/// Species of one kind living side by side in a region.
const NICHES: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Genes {
    pub height_m: f32,
    pub width_m: f32,
    /// RGB565 leaf colour, never 0 (0 means "no tint").
    pub tint: u16,
    /// Sideways reach of the tip, share of the height.
    pub arch: f32,
    /// Crossed planes per tuft.
    pub planes: u8,
    /// How far wind and boots bend it.
    pub supple: f32,
    pub glow: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Species {
    pub id: u64,
    pub genes: Genes,
}

/// The species growing at `p`. Neighbouring regions interleave: the lookup
/// point is shaken so their border is a mix, not a line.
pub fn at(planet: u64, biome: u16, kind: PropKind, p: DVec3, hash: u64) -> u64 {
    let shake = DVec3::new(unit(hash, 41), unit(hash, 42), unit(hash, 43)) - DVec3::splat(0.5);
    let r = ((p + shake * 70.0) / REGION_M).floor();
    let region = spatial_seed(planet ^ (kind as u64) << 8, u64::from(biome), r.x as i64, r.y as i64, r.z as i64);
    // Patches of ~9 m belong to one niche, with a few strays.
    let patch = (super::v10::noise(planet, 0x4e49_4348 ^ kind as u64, p, 1.0 / 9.0) + 1.0) * 0.5;
    let niche = if hash % 7 == 0 { unit(hash, 44) } else { patch };
    mix64(region ^ (niche.clamp(0.0, 0.999) * NICHES) as u64 ^ 0x5350_4543).max(1)
}

pub(super) fn rgb565(h: f64, s: f64, v: f64) -> u16 {
    let c = |k: f64| {
        let t = ((h + k).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0;
        v * (1.0 - s + s * t.clamp(0.0, 1.0))
    };
    let (r, g, b) = (c(0.0), c(2.0 / 3.0), c(1.0 / 3.0));
    (((r * 31.0) as u16) << 11 | ((g * 63.0) as u16) << 5 | (b * 31.0) as u16).max(1)
}

pub fn genes(planet: u64, id: u64, kind: PropKind) -> Genes {
    // Life on one world shares a leaf pigment; one in four left green behind.
    let exotic = unit(planet, 0x5049_4731) < 0.25;
    let base = if exotic { unit(planet, 0x5049_4732) } else { 0.20 + unit(planet, 0x5049_4733) * 0.17 };
    let hue = base + (unit(id, 1) - 0.5) * 0.11;
    let (low, span) = match kind {
        PropKind::Reeds => (0.9, 1.3),
        PropKind::Fern => (0.4, 0.8),
        PropKind::Flower => (0.25, 0.65),
        _ => (0.22, 1.35),
    };
    // Squared: lawns are common, two-metre grass is a find.
    let size = unit(id, 2).powi(2);
    Genes {
        height_m: (low + size * span) as f32,
        width_m: (0.65 + unit(id, 3) * 0.6 + size * 0.3) as f32,
        tint: rgb565(hue, 0.30 + unit(id, 4) * 0.45, 0.40 + unit(id, 5) * 0.27),
        arch: (unit(id, 6) * if kind == PropKind::Reeds { 0.10 } else { 0.30 }) as f32,
        planes: 2 + (unit(id, 7) * 2.0) as u8,
        supple: (0.45 + unit(id, 8) * 0.9) as f32,
        glow: if unit(id, 9) < 0.03 { 0.9 } else { 0.0 },
    }
}

/// Sprite of the shared catalogue closest to the kind.
pub fn sprite(id: u64, kind: PropKind) -> u16 {
    use super::decor::{get, Form, CUTOUT_BASE, FLORA};
    let wanted: &[Form] = match kind {
        PropKind::Fern => &[Form::Fern],
        PropKind::Flower => &[Form::Flower],
        _ => &[Form::Grass],
    };
    let first = (id % FLORA as u64) as usize;
    let index = (first..first + 8).map(|i| i % FLORA).find(|i| wanted.contains(&get(*i).form)).unwrap_or(first);
    CUTOUT_BASE + index as u16
}

pub fn taxon(id: u64, kind: PropKind) -> taxonomy::Taxon {
    use super::species::FloraForm;
    match kind {
        PropKind::Flower => taxonomy::flora(FloraForm::Flower, id),
        PropKind::Fern => taxonomy::flora(FloraForm::Rosette, id),
        _ => taxonomy::turf(id),
    }
}

pub fn name(id: u64, kind: PropKind) -> String {
    format!("{} {}", taxon(id, kind).genus, taxonomy::proper_name(id).to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_and_planets_keep_making_new_species() {
        let (mut ids, mut looks, mut names) = (std::collections::HashSet::new(), std::collections::HashSet::new(), std::collections::HashSet::new());
        for planet in 0..20u64 {
            for i in 0..500u64 {
                let p = DVec3::new(6.0e6, i as f64 * 400.0, 0.0);
                let id = at(planet, 28, PropKind::Grass, p, mix64(i));
                assert_eq!(id, at(planet, 28, PropKind::Grass, p, mix64(i)));
                let g = genes(planet, id, PropKind::Grass);
                assert!((0.2..2.2).contains(&g.height_m) && g.tint != 0 && (2..=3).contains(&g.planes));
                ids.insert(id);
                looks.insert((g.tint, (g.height_m * 50.0) as i32, (g.arch * 20.0) as i32));
                names.insert(name(id, PropKind::Grass));
            }
        }
        assert!(ids.len() > 9_500, "{} species", ids.len());
        assert!(looks.len() > 8_500, "{} looks", looks.len());
        assert!(names.len() > 8_000, "{} names", names.len());
    }

    #[test]
    fn one_spot_holds_a_few_species_not_a_speckle() {
        let near: std::collections::HashSet<u64> =
            (0..300u64).map(|i| at(9, 28, PropKind::Grass, DVec3::new(6.0e6 + 50.0, 50.0 + (i % 17) as f64, 50.0 + (i / 17) as f64), mix64(i))).collect();
        assert!((2..=32).contains(&near.len()), "{}", near.len());
    }
}
