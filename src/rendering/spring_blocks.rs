//! Special v9 blocks: hot-spring mats and crusts, plus the gem and
//! ornamental minerals of the natural wonders (ids 830..=847).
//!
//! Hot-spring blocks (worldgen v9 prismatic springs): microbial mats that
//! band by water temperature, and the white silica sinter they build on.
//! Thermophile mats are coloured by their pigments: green cyanobacteria in
//! the warm margin, then yellow, orange and rust carotenoid mats toward the
//! cooler run-off. Original procedural art.
use super::blocks_registry::MaterialDef;
use crate::core::seed::mix64;

pub const FIRST_ID: u16 = 817;
pub const MAT_GREEN: u16 = 817;
pub const MAT_YELLOW: u16 = 818;
pub const MAT_ORANGE: u16 = 819;
pub const MAT_RUST: u16 = 820;
pub const SINTER: u16 = 821;
// Mineral crusts for the other planet families' vents (v9).
pub const IRON_OXIDE: u16 = 822;
pub const SULFATE: u16 = 823;
pub const BLUE_ICE: u16 = 824;
pub const N2_FROST: u16 = 825;
pub const PLUME: u16 = 826;
pub const DARK_SAND: u16 = 827;
pub const AUTUNITE: u16 = 828;
pub const OCHRE: u16 = 829;
// Wonder minerals.
pub const OPAL: u16 = 830;
pub const SELENITE: u16 = 831;
pub const AMETHYST: u16 = 832;
pub const JADE: u16 = 833;
pub const LAPIS: u16 = 834;
pub const MALACHITE: u16 = 835;
pub const CHRYSOCOLLA: u16 = 836;
pub const ROSE_QUARTZ: u16 = 837;
pub const MICA: u16 = 838;
pub const PYRITE: u16 = 839;
pub const LABRADORITE: u16 = 840;
pub const SERPENTINITE: u16 = 841;
pub const TRAVERTINE: u16 = 842;
pub const BLACK_TOURMALINE: u16 = 843;
pub const BLUE_CALCITE: u16 = 844;
pub const CELESTINE: u16 = 845;
pub const JASPER: u16 = 846;
pub const WAVE_SANDSTONE: u16 = 847;
pub const FIRST_LAYER: u32 = super::rock_blocks::LAST_LAYER + 1;

struct Spring(&'static str, [u8; 3], f32, f32);

const BLOCKS: [Spring; 31] = [
    Spring("Tapete microbiano verde", [62, 150, 92], 1.0, 0.30),
    Spring("Tapete microbiano amarelo", [226, 192, 66], 1.0, 0.30),
    Spring("Tapete microbiano laranja", [226, 118, 38], 1.0, 0.32),
    Spring("Tapete microbiano ferrugem", [152, 62, 40], 1.0, 0.36),
    Spring("Sínter silicoso", [230, 226, 214], 4.5, 0.62),
    Spring("Crosta de óxido de ferro", [168, 70, 44], 3.5, 0.85),
    Spring("Crosta de sulfato", [178, 214, 74], 2.0, 0.55),
    Spring("Gelo azul compactado", [118, 168, 226], 2.5, 0.18),
    Spring("Geada de nitrogênio", [226, 234, 246], 1.5, 0.40),
    Spring("Depósito escuro de pluma", [60, 48, 42], 1.5, 0.90),
    Spring("Areia orgânica escura", [52, 40, 34], 1.0, 0.95),
    Spring("Autunita", [206, 228, 70], 2.5, 0.50),
    Spring("Crosta de ocre", [196, 146, 60], 3.0, 0.88),
    Spring("Opala nobre", [228, 232, 238], 5.5, 0.20),
    Spring("Selenita", [238, 240, 232], 2.0, 0.15),
    Spring("Ametista", [146, 88, 196], 7.0, 0.20),
    Spring("Jade", [108, 172, 122], 6.0, 0.30),
    Spring("Lápis-lazúli", [38, 66, 168], 5.5, 0.45),
    Spring("Malaquita", [38, 150, 92], 3.5, 0.40),
    Spring("Crisocola", [58, 180, 188], 2.5, 0.45),
    Spring("Quartzo rosa", [234, 178, 192], 7.0, 0.20),
    Spring("Mica", [204, 202, 190], 2.5, 0.25),
    Spring("Pirita", [204, 172, 72], 6.0, 0.25),
    Spring("Labradorita", [70, 80, 92], 6.0, 0.30),
    Spring("Serpentinito", [62, 104, 72], 4.0, 0.50),
    Spring("Travertino", [232, 222, 196], 3.0, 0.70),
    Spring("Turmalina negra", [32, 32, 38], 7.0, 0.30),
    Spring("Calcita azul", [150, 192, 232], 3.0, 0.30),
    Spring("Celestina", [172, 202, 236], 3.0, 0.25),
    Spring("Jaspe vermelho", [168, 50, 40], 6.5, 0.60),
    Spring("Arenito ondulado", [222, 122, 60], 3.0, 0.85),
];
pub const LAST_LAYER: u32 = FIRST_LAYER + BLOCKS.len() as u32 - 1;

fn block(id: u16) -> Option<&'static Spring> {
    BLOCKS.get(usize::from(id.checked_sub(FIRST_ID)?))
}

pub fn name(id: u16) -> Option<&'static str> {
    block(id).map(|b| b.0)
}

pub fn all_ids() -> impl Iterator<Item = u16> {
    FIRST_ID..FIRST_ID + BLOCKS.len() as u16
}

pub fn color(id: u16) -> Option<[f32; 3]> {
    block(id).map(|b| b.1.map(|c| f32::from(c) / 255.0))
}

pub fn material(id: u16) -> Option<MaterialDef> {
    let b = block(id)?;
    Some(MaterialDef {
        id,
        name: b.0.to_owned(),
        category: if id <= MAT_RUST { "Organic".to_owned() } else if id == PYRITE { "Metal".to_owned() } else { "Rock".to_owned() },
        hardness: b.2,
        melting_point: if id == SINTER { 1_900.0 } else { 400.0 },
        roughness: b.3,
        metallic: if id == PYRITE { 0.8 } else { 0.0 },
        // Autunite fluoresces green, as the real uranium mineral does.
        emission: if id == AUTUNITE { 0.6 } else { 0.0 },
        corrosive_resistance: 0.5,
        texture_index: FIRST_LAYER + u32::from(id - FIRST_ID),
    })
}

/// 16×16 logical pixels (4×4 texels each), seamless.
pub fn art(layer: u32) -> Option<Vec<u8>> {
    let index = layer.checked_sub(FIRST_LAYER)? as usize;
    let b = BLOCKS.get(index)?;
    let base = b.1.map(|c| f32::from(c) / 255.0);
    let size = super::blocks_textures::TEX_SIZE as usize;
    let mut pixels = vec![255_u8; size * size * 4];
    let h = |x: i32, y: i32, salt: u64| {
        let v = mix64(
            0x5350_5249 ^ salt ^ ((x.rem_euclid(16) as u64) << 8) ^ ((y.rem_euclid(16) as u64) << 20) ^ (index as u64) << 40,
        );
        (v & 0xFFFF) as f32 / 65_536.0
    };
    for y in 0..16_i32 {
        for x in 0..16_i32 {
            if index >= 13 {
                let rgb = gem_pixel(index, base, x, y, &h);
                let rgb = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
                for dy in 0..4 {
                    for dx in 0..4 {
                        let i = ((y as usize * 4 + dy) * size + x as usize * 4 + dx) * 4;
                        pixels[i..i + 3].copy_from_slice(&rgb);
                    }
                }
                continue;
            }
            let shade = if index >= 5 {
                // Mineral crusts: polygonal shrinkage cracks (salt-pan
                // style), glints on ices and frost, grain elsewhere.
                let cell = |x: i32, y: i32| ((x.div_euclid(5) + 7 * y.div_euclid(5)) as u64, ((x + 2 * y) % 3) as u64);
                let crack = cell(x, y).0 != cell(x + 1, y).0 || cell(x, y).0 != cell(x, y + 1).0;
                let icy = matches!(index, 7 | 8);
                let glint = icy && h(x, y, 7) < 0.05;
                if glint {
                    1.25
                } else if crack && h(x, y, 8) < 0.8 {
                    if icy { 1.10 } else { 0.70 }
                } else {
                    0.90 + h(x / 2, y / 2, 9) * 0.16
                }
            } else if index == 4 {
                // Sinter: thin horizontal laminae and a few pores.
                let lamina = if (y + (h(x, 0, 1) * 1.99) as i32).rem_euclid(4) == 0 { 0.86 } else { 1.0 };
                let pore = if h(x, y, 2) < 0.05 { 0.72 } else { 1.0 };
                lamina * pore * (0.96 + h(x, y, 3) * 0.08)
            } else {
                // Mat: soft mottling, gas bubbles with a lit rim, and darker
                // filament streaks.
                let mottle = 0.90 + h(x / 2, y / 2, 4) * 0.18;
                let bubble = h(x, y, 5) < 0.035;
                let rim = h(x, y + 1, 5) < 0.035;
                let streak = (x + y / 3).rem_euclid(7) == 0 && h(x, 0, 6) < 0.5;
                if bubble {
                    1.28
                } else if rim {
                    0.80
                } else if streak {
                    0.86 * mottle
                } else {
                    mottle
                }
            };
            let rgb = base.map(|c| ((c * shade).clamp(0.0, 1.0) * 255.0) as u8);
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = ((y as usize * 4 + dy) * size + x as usize * 4 + dx) * 4;
                    pixels[i..i + 3].copy_from_slice(&rgb);
                }
            }
        }
    }
    Some(pixels)
}

/// Pixel colour of a wonder mineral (block index 13+), by its habit.
fn gem_pixel(index: usize, base: [f32; 3], x: i32, y: i32, h: &dyn Fn(i32, i32, u64) -> f32) -> [f32; 3] {
    let id = FIRST_ID + index as u16;
    let n = h(x, y, 11);
    let scale = |k: f32| base.map(|c| c * k);
    match id {
        // Crystalline: facets of different brightness with bright edges.
        OPAL | SELENITE | AMETHYST | CHRYSOCOLLA | ROSE_QUARTZ | BLUE_CALCITE | CELESTINE => {
            let facet = h(x.div_euclid(4) + y.div_euclid(3), y.div_euclid(3), 12);
            let edge = (x + 2 * y).rem_euclid(7) == 0;
            let mut c = scale(0.82 + facet * 0.30);
            if edge {
                c = c.map(|v| (v * 1.18 + 0.05).min(1.0));
            }
            if id == OPAL && n < 0.12 {
                // Play of colour.
                let k = (n * 50.0) as usize % 3;
                c = [[0.55, 0.95, 0.75], [0.60, 0.75, 1.0], [1.0, 0.70, 0.85]][k];
            }
            c
        }
        // Banded: flowing bands.
        MALACHITE | WAVE_SANDSTONE | JASPER | TRAVERTINE => {
            let wave = ((x as f32) * std::f32::consts::TAU / 16.0 * 2.0).sin() * 1.5;
            let band = ((y as f32 + wave).round() as i32).rem_euclid(16) / 2;
            let k = if band % 2 == 0 { 1.0 } else { 0.78 };
            scale(k * (0.95 + n * 0.10))
        }
        // Lapis: deep blue with gold pyrite specks.
        LAPIS => if n < 0.07 { [0.86, 0.70, 0.28] } else { scale(0.85 + n * 0.25) },
        // Mica and pyrite: glitter / cubes.
        MICA => if n < 0.15 { [0.95, 0.95, 0.92] } else { scale(0.85 + n * 0.2) },
        PYRITE => {
            let cube = x.rem_euclid(4) == 0 || y.rem_euclid(4) == 0;
            scale(if cube { 0.72 } else { 0.95 + n * 0.15 })
        }
        // Labradorite: dark with blue-gold schiller flashes.
        LABRADORITE => {
            let flash = h(x / 3, y / 2, 13);
            if flash > 0.82 { [0.30, 0.55, 0.85] } else if flash > 0.76 { [0.75, 0.62, 0.30] } else { scale(0.85 + n * 0.2) }
        }
        // Tourmaline: vertical striations.
        BLACK_TOURMALINE => scale(if x.rem_euclid(3) == 0 { 1.6 } else { 0.9 + n * 0.2 }),
        // Jade, serpentinite: soft mottling with pale veins.
        JADE | SERPENTINITE => {
            let vein = (x - y).rem_euclid(9) == 0 && h(x, 0, 14) < 0.6;
            if vein { scale(1.35) } else { scale(0.85 + h(x / 2, y / 2, 15) * 0.25) }
        }
        _ => scale(0.9 + n * 0.2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_blocks_have_names_materials_and_art() {
        for id in all_ids() {
            assert!(name(id).is_some());
            let m = material(id).unwrap();
            let art = art(m.texture_index).unwrap();
            assert_eq!(art.len(), (super::super::blocks_textures::TEX_SIZE.pow(2) * 4) as usize);
        }
        assert_eq!(name(SINTER), Some("Sínter silicoso"));
        assert_eq!(name(OCHRE), Some("Crosta de ocre"));
        assert_eq!(name(WAVE_SANDSTONE), Some("Arenito ondulado"));
        assert!(name(WAVE_SANDSTONE + 1).is_none());
    }
}
