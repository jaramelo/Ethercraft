//! Worldgen v10 · air: a composition per world (fractions of N₂, O₂, CO₂,
//! CH₄, H₂S, Ar and suspended dust) and the sky colour it produces, plus the
//! magnetosphere that decides auroras. Art-directed, not radiative transfer.
use super::v10::{on, unit, Feature};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Composition {
    pub n2: f64,
    pub o2: f64,
    pub co2: f64,
    pub ch4: f64,
    pub h2s: f64,
    pub ar: f64,
    pub dust: f64,
}

impl Composition {
    pub fn dominant(&self) -> &'static str {
        let parts = [
            (self.n2, "nitrogênio"),
            (self.o2, "oxigênio"),
            (self.co2, "dióxido de carbono"),
            (self.ch4, "metano"),
            (self.h2s, "sulfeto de hidrogênio"),
            (self.ar, "argônio"),
        ];
        parts.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or("—", |p| p.1)
    }

    pub fn describe(&self) -> String {
        format!(
            "N₂ {:.0}% · O₂ {:.0}% · CO₂ {:.0}% · CH₄ {:.0}% · H₂S {:.0}% · Ar {:.0}% · poeira {:.0}%",
            self.n2 * 100.0,
            self.o2 * 100.0,
            self.co2 * 100.0,
            self.ch4 * 100.0,
            self.h2s * 100.0,
            self.ar * 100.0,
            self.dust * 100.0
        )
    }
}

pub fn composition(seed: u64) -> Option<Composition> {
    if !on(seed, Feature::Atmosphere) {
        return None;
    }
    let class = super::planet_class::class_of(seed).id;
    let living = super::ecology::biosphere(seed);
    let t = super::formation::temperature(seed).unwrap_or(280.0);
    let j = |salt: u64| unit(seed, salt);
    let mut c = Composition { n2: 0.6 + j(1) * 0.2, o2: 0.0, co2: 0.02, ch4: 0.0, h2s: 0.0, ar: 0.01 + j(2) * 0.02, dust: 0.0 };
    if living {
        c.o2 = 0.12 + j(3) * 0.14;
    }
    match class {
        12 | 43 | 9 => c.co2 = 0.8 + j(4) * 0.15,
        21 | 19 | 37 => c.ch4 = 0.08 + j(4) * 0.2,
        10 | 24 | 28 | 40 => c.h2s = 0.06 + j(4) * 0.12,
        15 | 4 | 22 => c.dust = 0.05 + j(4) * 0.08,
        _ => {}
    }
    if t < 110.0 {
        c.ch4 += 0.05;
    }
    let total = c.n2 + c.o2 + c.co2 + c.ch4 + c.h2s + c.ar;
    for v in [&mut c.n2, &mut c.o2, &mut c.co2, &mut c.ch4, &mut c.h2s, &mut c.ar] {
        *v /= total;
    }
    Some(c)
}

/// Sky colours (zenith, horizon, rayleigh tint, aerosol tint) blended from the
/// gases: O₂/N₂ blue, CH₄ teal-to-orange haze, H₂S sulphur yellow-green,
/// CO₂ pale cream, dust amber.
pub fn sky_colors(c: &Composition) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
    let tints: [(f64, [f32; 3], [f32; 3], [f32; 3]); 6] = [
        (c.n2 + c.o2 * 1.4 + c.ar, [0.10, 0.30, 0.66], [0.55, 0.70, 0.84], [0.36, 0.65, 1.0]),
        (c.ch4 * 4.0, [0.08, 0.34, 0.36], [0.86, 0.58, 0.30], [0.30, 0.95, 0.85]),
        (c.h2s * 4.0, [0.30, 0.32, 0.08], [0.82, 0.80, 0.42], [0.85, 0.95, 0.30]),
        (c.co2 * 1.2, [0.42, 0.36, 0.26], [0.90, 0.84, 0.70], [1.0, 0.88, 0.65]),
        (c.dust * 8.0, [0.36, 0.17, 0.07], [0.88, 0.55, 0.25], [1.0, 0.55, 0.25]),
        (0.0, [0.0; 3], [0.0; 3], [0.0; 3]),
    ];
    let total: f64 = tints.iter().map(|t| t.0).sum::<f64>().max(1e-6);
    let mut out = ([0.0f32; 3], [0.0f32; 3], [0.0f32; 3], [0.0f32; 3]);
    for (w, z, h, r) in tints {
        let w = (w / total) as f32;
        for i in 0..3 {
            out.0[i] += z[i] * w;
            out.1[i] += h[i] * w;
            out.2[i] += r[i] * w;
        }
    }
    out.3 = [
        (out.1[0] * 1.1).min(1.0),
        (out.1[1] * 1.1).min(1.0),
        (out.1[2] * 1.1).min(1.0),
    ];
    out
}

pub fn sky_name(c: &Composition) -> &'static str {
    match c.dominant() {
        _ if c.dust > 0.05 => "Céu de poeira",
        _ if c.ch4 > 0.08 => "Céu de metano",
        _ if c.h2s > 0.06 => "Céu sulfuroso",
        "dióxido de carbono" => "Céu de dióxido de carbono",
        _ if c.o2 > 0.1 => "Céu de oxigênio",
        _ => "Céu de nitrogênio",
    }
}

/// Magnetic field strength 0..1; auroras need > 0.35 and some air.
pub fn magnetosphere(seed: u64) -> f64 {
    let class = super::planet_class::class_of(seed).id;
    let base = unit(seed, 0x4d41_474e);
    match class {
        41 | 42 => 1.0,
        9 | 10 | 24 | 40 => (base + 0.3).min(1.0),
        _ => base,
    }
}

pub fn aurora_strength(seed: u64) -> Option<f32> {
    on(seed, Feature::Atmosphere).then(|| (magnetosphere(seed) as f32 - 0.35).max(0.0) / 0.65)
}

/// Optical phenomena this sky can show (for the dossier and the sky shader).
pub fn optics(seed: u64, living: bool) -> Vec<&'static str> {
    let mut v = Vec::new();
    if let Some(c) = composition(seed) {
        if living || c.n2 > 0.5 {
            v.push("arco-íris");
        }
        if c.dust > 0.03 {
            v.push("halo de poeira");
        }
        if super::formation::temperature(seed).is_some_and(|t| t < 260.0) {
            v.push("pilares de luz");
            v.push("halo de 22°");
        }
        if magnetosphere(seed) > 0.35 {
            v.push("auroras");
        }
        v.push("miragem");
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::universe::formation::V10_MARKER;

    #[test]
    fn methane_sky_differs_from_oxygen_sky() {
        let methane = (0..4000u64)
            .map(|i| V10_MARKER | (21 << 40) | (95 << 28) | i)
            .find_map(composition)
            .unwrap();
        let oxygen = (0..4000u64)
            .map(|i| V10_MARKER | (1 << 40) | (288 << 28) | i)
            .filter(|s| super::super::ecology::biosphere(*s))
            .find_map(composition)
            .unwrap();
        assert!(methane.ch4 > 0.05 && oxygen.o2 > 0.08);
        let (mz, mh, ..) = sky_colors(&methane);
        let (oz, oh, ..) = sky_colors(&oxygen);
        let diff: f32 = (0..3).map(|i| (mz[i] - oz[i]).abs() + (mh[i] - oh[i]).abs()).sum();
        assert!(diff > 0.15, "{diff}");
        assert_ne!(sky_name(&methane), sky_name(&oxygen));
        let sum = methane.n2 + methane.o2 + methane.co2 + methane.ch4 + methane.h2s + methane.ar;
        assert!((sum - 1.0).abs() < 1e-9);
    }
}
