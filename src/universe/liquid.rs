//! World liquids (ids 270..=277). They are voxels that are *not* solid: light,
//! raycasts and bodies pass through, and they mesh in their own translucent pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Liquid {
    pub id: u16,
    pub name: &'static str,
    pub rgb: [f32; 3],
    pub alpha: f32,
    /// Damage per second to an unprotected body.
    pub dps: f64,
    pub emissive: bool,
}

const fn l(
    id: u16,
    name: &'static str,
    rgb: [f32; 3],
    alpha: f32,
    dps: f64,
    emissive: bool,
) -> Liquid {
    Liquid {
        id,
        name,
        rgb,
        alpha,
        dps,
        emissive,
    }
}

pub const LIQUID_BASE: u16 = 270;
pub const FIRST_LAYER: u32 = 255;
pub static LIQUIDS: [Liquid; 8] = [
    l(270, "Água", [0.10, 0.30, 0.46], 0.68, 0.0, false),
    l(
        271,
        "Metano-etano líquido",
        [0.34, 0.27, 0.16],
        0.72,
        1.0,
        false,
    ),
    l(
        272,
        "Nitrogênio líquido",
        [0.62, 0.74, 0.86],
        0.45,
        3.0,
        false,
    ),
    l(273, "Lava", [1.00, 0.34, 0.05], 1.00, 24.0, true),
    l(274, "Solução ácida", [0.50, 0.62, 0.12], 0.74, 5.0, false),
    l(
        275,
        "Salmoura mineral",
        [0.14, 0.58, 0.56],
        0.84,
        0.0,
        false,
    ),
    l(276, "Enxofre fundido", [0.90, 0.62, 0.10], 0.96, 10.0, true),
    l(277, "Amônia líquida", [0.58, 0.70, 0.64], 0.55, 2.0, false),
];

pub fn get(id: u16) -> Option<&'static Liquid> {
    LIQUIDS.get(usize::from(id.checked_sub(LIQUID_BASE)?))
}

/// How a liquid carries a body and what it does to it. Handbook values near
/// the temperature it is liquid at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nature {
    pub density_kg_m3: f64,
    /// Times that of water.
    pub viscosity: f64,
    /// None: as warm as the land around it.
    pub temperature_k: Option<f64>,
}

const fn n(density_kg_m3: f64, viscosity: f64, temperature_k: Option<f64>) -> Nature {
    Nature { density_kg_m3, viscosity, temperature_k }
}

/// Same order as [`LIQUIDS`].
static NATURES: [Nature; 8] = [
    n(1000.0, 1.0, None),
    // Three parts of methane to one of ethane, as in the seas of Titan.
    n(550.0, 0.3, Some(94.0)),
    n(807.0, 0.16, Some(77.0)),
    n(2700.0, 100_000.0, Some(1400.0)),
    // Half water, half sulphuric acid.
    n(1400.0, 5.0, None),
    n(1200.0, 1.9, None),
    n(1800.0, 11.0, Some(400.0)),
    n(680.0, 0.26, Some(235.0)),
];

pub fn nature(id: u16) -> Nature {
    id.checked_sub(LIQUID_BASE).and_then(|k| NATURES.get(usize::from(k))).copied().unwrap_or(NATURES[0])
}

/// Swimming in a liquid, for a suited body that weighs about what water does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swim {
    /// Pace, compared with that in water.
    pub pace: f64,
    /// Vertical speeds, m/s: at rest, and while climbing and diving.
    pub idle: f64,
    pub up: f64,
    pub down: f64,
}

impl Nature {
    pub fn swim(&self) -> Swim {
        // Share of the weight of the body that the liquid does not carry (or
        // pushes up beyond it).
        let lift = self.density_kg_m3 / 1000.0 - 1.0;
        Swim {
            pace: self.viscosity.powf(-0.16).clamp(0.2, 1.3),
            idle: if lift > 0.0 { (lift * 3.0).min(2.0) } else { -0.15 + lift * 3.5 },
            up: (3.2 + lift * 2.5).clamp(1.2, 3.8),
            down: (-2.8 + lift * 2.5).clamp(-3.8, -0.2),
        }
    }

    /// Battery that the suit spends to keep warm in it, % per second.
    pub fn chill(&self) -> f64 {
        self.temperature_k.map_or(0.0, |k| ((273.0 - k) / 200.0).clamp(0.0, 1.0) * 0.8)
    }

    /// Does a thing of this density float on it?
    pub fn floats(&self, density_kg_m3: f64) -> bool {
        density_kg_m3 < self.density_kg_m3
    }

    pub fn describe(&self) -> &'static str {
        match self.density_kg_m3 {
            d if d < 900.0 => "leve: você afunda",
            d if d > 1100.0 => "densa: você boia",
            _ => "você quase não afunda",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_swims_as_it_always_did_and_the_others_do_not() {
        assert_eq!(nature(270).swim(), Swim { pace: 1.0, idle: -0.15, up: 3.2, down: -2.8 });
        assert_eq!(nature(1), nature(270));
        for id in [271, 272, 277] {
            let s = nature(id).swim();
            assert!(s.idle < -0.5 && s.pace > 1.0 && (1.2..3.2).contains(&s.up) && s.down < -2.8, "{id} {s:?}");
            assert!(nature(id).chill() > 0.1);
        }
        for id in [273, 274, 275, 276] {
            let s = nature(id).swim();
            assert!(s.idle > 0.3 && s.pace < 1.0 && s.up >= 3.2 && s.down > -2.8 && s.down < 0.0, "{id} {s:?}");
            assert_eq!(nature(id).chill(), 0.0);
        }
        assert!(nature(272).chill() > nature(277).chill());
        assert!(LIQUIDS.iter().zip(&NATURES).all(|(l, n)| nature(l.id) == *n));
    }
}
