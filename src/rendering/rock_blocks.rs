//! Rochas das províncias geológicas: arte procedural original, gerada aqui.
use super::blocks_registry::MaterialDef;
use crate::core::seed::mix64;

pub const FIRST_ID: u16 = crate::universe::geology::GRANITE;
pub const FIRST_LAYER: u32 = super::ground_cover::LAST_LAYER + 1;

#[derive(Clone, Copy)]
enum Grain {
    Speckled,
    Foliated,
    Banded,
    Massive,
}

struct Rock(&'static str, [u8; 3], [u8; 3], Grain, f32);

/// The last six (ids 294–299) are worldgen-v8 signature resources, found
/// only on their own lifeless world class or inside meteorites.
/// 300+ belongs to suit equipment: this table cannot grow past 22 entries.
const ROCKS: [Rock; 22] = [
    Rock(
        "Granito",
        [168, 150, 142],
        [66, 58, 56],
        Grain::Speckled,
        6.5,
    ),
    Rock(
        "Gnaisse",
        [150, 144, 136],
        [62, 60, 64],
        Grain::Foliated,
        6.5,
    ),
    Rock(
        "Xisto",
        [112, 112, 96],
        [156, 150, 126],
        Grain::Foliated,
        4.0,
    ),
    Rock(
        "Xisto azul",
        [78, 92, 118],
        [48, 56, 78],
        Grain::Foliated,
        5.0,
    ),
    Rock(
        "Arenito",
        [186, 148, 98],
        [150, 112, 70],
        Grain::Banded,
        3.5,
    ),
    Rock("Folhelho", [84, 80, 80], [60, 56, 58], Grain::Banded, 2.5),
    Rock(
        "Calcário",
        [200, 194, 172],
        [166, 160, 136],
        Grain::Massive,
        3.0,
    ),
    Rock(
        "Mármore",
        [226, 224, 220],
        [150, 150, 158],
        Grain::Foliated,
        3.5,
    ),
    Rock(
        "Halita",
        [230, 222, 216],
        [196, 186, 190],
        Grain::Massive,
        2.0,
    ),
    Rock(
        "Gipsita",
        [216, 210, 194],
        [188, 176, 156],
        Grain::Banded,
        1.8,
    ),
    Rock(
        "Riolito",
        [176, 132, 122],
        [132, 96, 92],
        Grain::Speckled,
        6.0,
    ),
    Rock(
        "Andesito",
        [108, 104, 106],
        [76, 72, 76],
        Grain::Speckled,
        6.0,
    ),
    Rock(
        "Anortosito",
        [190, 190, 186],
        [120, 122, 124],
        Grain::Speckled,
        6.0,
    ),
    Rock(
        "Peridotito",
        [82, 100, 62],
        [44, 58, 38],
        Grain::Speckled,
        6.5,
    ),
    Rock(
        "Enxofre",
        [224, 196, 66],
        [176, 140, 36],
        Grain::Massive,
        2.0,
    ),
    Rock("Tolina", [126, 76, 40], [86, 48, 28], Grain::Banded, 1.5),
    // v8 exclusive resources (see universe::minerals).
    Rock(
        "Quartzo prismático",
        [232, 236, 240],
        [176, 196, 214],
        Grain::Foliated,
        7.0,
    ),
    Rock(
        "Silício púrpura",
        [140, 82, 176],
        [86, 44, 120],
        Grain::Foliated,
        6.5,
    ),
    Rock(
        "Fluorita luminosa",
        [96, 220, 196],
        [150, 96, 214],
        Grain::Banded,
        4.0,
    ),
    Rock(
        "Bismuto iridescente",
        [196, 150, 206],
        [86, 176, 196],
        Grain::Banded,
        2.5,
    ),
    Rock(
        "Vidro de impacto radioativo",
        [120, 214, 96],
        [56, 120, 52],
        Grain::Massive,
        5.5,
    ),
    Rock(
        "Nódulo de manganês",
        [58, 50, 48],
        [110, 88, 66],
        Grain::Speckled,
        4.5,
    ),
];

pub const QUARTZ: u16 = FIRST_ID + 16;
pub const PURPLE_SILICON: u16 = FIRST_ID + 17;
pub const FLUORITE: u16 = FIRST_ID + 18;
pub const BISMUTH: u16 = FIRST_ID + 19;
pub const IMPACT_GLASS: u16 = FIRST_ID + 20;
pub const MANGANESE: u16 = FIRST_ID + 21;
/// Every exclusive resource, for meteorite cores and tests.
pub const EXCLUSIVE: [u16; 6] = [QUARTZ, PURPLE_SILICON, FLUORITE, BISMUTH, IMPACT_GLASS, MANGANESE];

pub const LAST_LAYER: u32 = FIRST_LAYER + ROCKS.len() as u32 - 1;

fn rock(id: u16) -> Option<&'static Rock> {
    ROCKS.get(usize::from(id.checked_sub(FIRST_ID)?))
}

pub fn name(id: u16) -> Option<&'static str> {
    rock(id).map(|r| r.0)
}

pub fn all_ids() -> impl Iterator<Item = u16> {
    FIRST_ID..FIRST_ID + ROCKS.len() as u16
}

pub fn color(id: u16) -> Option<[f32; 3]> {
    rock(id).map(|r| r.1.map(|c| f32::from(c) / 255.0))
}

pub fn material(id: u16) -> Option<MaterialDef> {
    let r = rock(id)?;
    Some(MaterialDef {
        id,
        name: r.0.to_owned(),
        category: "Rock".to_owned(),
        hardness: r.4,
        melting_point: 1_300.0,
        roughness: if matches!(id, QUARTZ | PURPLE_SILICON | FLUORITE | IMPACT_GLASS) { 0.25 } else { 0.9 },
        metallic: if id == BISMUTH { 0.7 } else { 0.0 },
        // Fluorite and radioactive impact glass glow at night.
        emission: if matches!(id, FLUORITE | IMPACT_GLASS) { 0.6 } else { 0.0 },
        corrosive_resistance: 0.6,
        texture_index: FIRST_LAYER + u32::from(id - FIRST_ID),
    })
}

pub fn art(layer: u32) -> Option<Vec<u8>> {
    // Crisp 16×16 pixel art (4×4 texels per pixel), seamless at 16, in the
    // same style as the terrain layers: a five-tone ramp between the rock's
    // two colours, patterned by its grain.
    let index = layer.checked_sub(FIRST_LAYER)? as usize;
    let r = ROCKS.get(index)?;
    let size = super::blocks_textures::TEX_SIZE as usize;
    let a = r.1.map(|c| f32::from(c) / 255.0);
    let b = r.2.map(|c| f32::from(c) / 255.0);
    let mix = |t: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) };
    let tones = [
        mix(1.0).map(|c| c * 0.78),
        mix(1.0),
        mix(0.5),
        mix(0.0),
        mix(0.0).map(|c| (c * 1.12 + 0.03).min(1.0)),
    ];
    let h = |x: i32, y: i32, salt: u64| {
        let v = mix64(((x.rem_euclid(16) as u64) << 20) ^ ((y.rem_euclid(16) as u64) << 8) ^ index as u64 ^ (salt << 40));
        (v % 1000) as f32 / 1000.0
    };
    let wave = |x: i32| ((x as f32) * std::f32::consts::TAU / 16.0 * 2.0).sin();
    let mut pixels = vec![255_u8; size * size * 4];
    for y in 0..16_i32 {
        for x in 0..16_i32 {
            let n = h(x, y, 1);
            let tone: usize = match r.3 {
                Grain::Speckled => {
                    // Interlocking crystals: dark grains, a few bright ones.
                    if h(x / 2, y / 2, 2) > 0.72 || n > 0.86 {
                        if n > 0.5 { 0 } else { 1 }
                    } else if n < 0.06 {
                        4
                    } else {
                        3 - usize::from(n > 0.62)
                    }
                }
                Grain::Foliated => {
                    // Wavy foliation, periodic over the block, with mica.
                    let row = (y as f32 + wave(x) * 1.6).round() as i32;
                    let band = row.rem_euclid(16) / 3;
                    if n < 0.05 {
                        4
                    } else if band % 2 == 0 {
                        3 - usize::from(n > 0.75)
                    } else {
                        1 + usize::from(n > 0.7)
                    }
                }
                Grain::Banded => {
                    // Strata 4 pixels tall, each its own shade, thin partings.
                    let band = y.rem_euclid(16) / 4;
                    if y.rem_euclid(4) == 0 && h(x, band, 3) < 0.7 {
                        1
                    } else {
                        let shade = 2 + (h(band, 0, 4) * 2.0) as usize;
                        if n < 0.08 { shade.saturating_sub(1) } else if n > 0.95 { 4 } else { shade.min(4) }
                    }
                }
                Grain::Massive => {
                    // Mottled body with fine hairline fractures.
                    let crack = (x + y * 2).rem_euclid(11) == 0 && h(x, 0, 5) < 0.5;
                    if crack {
                        1
                    } else if h(x / 3, y / 3, 6) > 0.75 {
                        2
                    } else if n < 0.05 {
                        4
                    } else {
                        3
                    }
                }
            };
            let rgb = tones[tone].map(|c| (c.clamp(0.0, 1.0) * 255.0) as u8);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocks_have_layers_names_and_visible_grain() {
        for id in all_ids() {
            let m = material(id).unwrap();
            let pixels = art(m.texture_index).unwrap();
            let first = &pixels[..3];
            assert!(pixels.chunks_exact(4).any(|p| &p[..3] != first));
            assert!(name(id).is_some() && crate::items::definition(id).is_some());
        }
        assert_eq!(
            material(all_ids().last().unwrap()).unwrap().texture_index,
            LAST_LAYER
        );
    }
}
