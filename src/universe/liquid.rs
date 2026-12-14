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
