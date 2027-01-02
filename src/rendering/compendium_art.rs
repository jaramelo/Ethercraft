//! Looks of the Compendium: one painted face per placed device and one icon
//! per item, drawn from what the thing does and seeded by its number.
use super::{blocks_registry::MaterialDef, blocks_textures::TEX_SIZE};
use crate::{
    compendium::{self as comp, Effect, Work},
    core::seed::mix64,
};
use std::sync::OnceLock;

fn devices() -> &'static [u16] {
    static ALL: OnceLock<Vec<u16>> = OnceLock::new();
    ALL.get_or_init(|| comp::devices().collect())
}

/// First layer, right after the log rings.
fn first_layer() -> u32 {
    super::blocks_textures::log_top_first() + 8
}

pub fn last_layer() -> u32 {
    first_layer() + devices().len() as u32 - 1
}

// 8×8 signs, one byte per row, most significant bit to the left.
const BOLT: [u8; 8] = [0x0C, 0x18, 0x30, 0x7E, 0x0C, 0x18, 0x30, 0x20];
const COG: [u8; 8] = [0x18, 0x5A, 0x3C, 0xE7, 0xE7, 0x3C, 0x5A, 0x18];
const SIGHT: [u8; 8] = [0x18, 0x3C, 0x42, 0xDB, 0xDB, 0x42, 0x3C, 0x18];
const LEAF: [u8; 8] = [0x07, 0x1F, 0x3E, 0x7E, 0x7C, 0x78, 0x40, 0x80];
const CRATE: [u8; 8] = [0xFF, 0x81, 0xBD, 0x81, 0xFF, 0x81, 0x81, 0xFF];
const SCREEN: [u8; 8] = [0xFF, 0x81, 0xB5, 0x81, 0xAD, 0x81, 0xFF, 0x18];
const DROP: [u8; 8] = [0x10, 0x10, 0x38, 0x7C, 0xFE, 0xFE, 0x7C, 0x38];
const SUN: [u8; 8] = [0x99, 0x5A, 0x3C, 0xFF, 0xFF, 0x3C, 0x5A, 0x99];
const CROSS: [u8; 8] = [0x18, 0x18, 0x18, 0xFF, 0xFF, 0x18, 0x18, 0x18];
const HAMMER: [u8; 8] = [0x7E, 0x7F, 0x7E, 0x18, 0x18, 0x18, 0x18, 0x18];
const ARROW: [u8; 8] = [0x08, 0x0C, 0xFE, 0xFF, 0xFE, 0x0C, 0x08, 0x00];
const DRILL: [u8; 8] = [0xFF, 0x7E, 0x42, 0x7E, 0x24, 0x3C, 0x18, 0x18];
const WAVE: [u8; 8] = [0x3C, 0x42, 0x99, 0x24, 0x5A, 0x18, 0x18, 0x18];

/// Sign and colour of what the device mainly does; `None` for plain plates.
fn sign(id: u16) -> Option<([u8; 8], [f32; 3])> {
    let item = comp::get(id)?;
    item.works().find_map(|w| {
        Some(match w {
            Work::Power(..) | Work::Fuel(..) | Work::Bank(_) | Work::Boost(_) => (BOLT, [0.98, 0.80, 0.22]),
            Work::Make(..) => (COG, [0.96, 0.58, 0.22]),
            Work::Turret { .. } | Work::Trap { .. } | Work::Repel(_) => (SIGHT, [0.95, 0.30, 0.26]),
            Work::Alarm(_) | Work::Beacon => (WAVE, [0.98, 0.52, 0.30]),
            Work::Farm(..) | Work::Pick(_) | Work::Lure(_) | Work::Catch(_) => (LEAF, [0.46, 0.84, 0.36]),
            Work::Store | Work::Depot(_) => (CRATE, [0.80, 0.66, 0.44]),
            Work::Terminal(_) => (SCREEN, [0.30, 0.86, 0.96]),
            Work::Sea(..) => (DROP, [0.30, 0.62, 0.98]),
            Work::Light => (SUN, [1.0, 0.93, 0.70]),
            Work::Aura(..) => (CROSS, [0.40, 0.92, 0.78]),
            Work::Bench(_) => (HAMMER, [0.90, 0.72, 0.40]),
            Work::Haul(_) | Work::Collect(_) | Work::Lift(_) => (ARROW, [0.72, 0.76, 0.96]),
            Work::Drill(..) | Work::Anchor(_) => (DRILL, [0.86, 0.70, 0.30]),
            Work::Load(_) | Work::Wall(_) => return None,
        })
    })
}

fn roll(id: u16, salt: u64) -> f32 {
    (mix64(0x434F_4D50 ^ u64::from(id) << 16 ^ salt) & 0xFFFF) as f32 / 65_536.0
}

/// Casing of a device: cool or warm greys, a little different each.
fn casing(id: u16) -> [f32; 3] {
    let light = 0.36 + roll(id, 1) * 0.26;
    let warm = (roll(id, 2) - 0.5) * 0.14;
    [light + warm, light + warm * 0.2, light - warm]
}

pub fn color(id: u16) -> Option<[f32; 3]> {
    comp::is_device(id).then(|| casing(id))
}

pub fn material(id: u16) -> Option<MaterialDef> {
    let index = devices().binary_search(&id).ok()?;
    Some(MaterialDef {
        id,
        name: comp::item_name(id),
        category: "Station".into(),
        hardness: comp::hardness(id) as f32,
        melting_point: 1_700.0,
        roughness: 0.5,
        metallic: 0.4,
        emission: if comp::emission(id) > 0 { 1.0 } else { 0.0 },
        corrosive_resistance: 0.8,
        texture_index: first_layer() + index as u32,
    })
}

/// 16×16 logical pixels: bevelled frame, bolts and the lit sign.
pub fn art(layer: u32) -> Option<Vec<u8>> {
    let id = *devices().get(layer.checked_sub(first_layer())? as usize)?;
    let (base, sign) = (casing(id), sign(id));
    let lamp = comp::emission(id) > 0;
    let size = TEX_SIZE as usize;
    let mut pixels = vec![255_u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let (px, py) = (x * 16 / size, y * 16 / size);
            let edge = px.min(py).min(15 - px).min(15 - py);
            let grain = 0.94 + roll(id, 64 + (py * 16 + px) as u64) * 0.10;
            let bolt = edge == 1 && matches!(px, 1 | 14) && matches!(py, 1 | 14);
            let seam = sign.is_none() && (px == (roll(id, 3) * 8.0) as usize + 4 || py == (roll(id, 4) * 8.0) as usize + 4);
            let shade = match edge {
                0 => if px.min(py) == 0 { 1.18 } else { 0.62 },
                1 => 0.86,
                2 => 0.70,
                _ => 1.0,
            };
            let mut c = base.map(|c| c * shade * grain * if seam { 0.72 } else { 1.0 });
            if bolt {
                c = [0.80, 0.82, 0.84];
            }
            if let Some((rows, tint)) = sign {
                if edge >= 3 {
                    // A dark screen under the sign; lamps shine whole.
                    c = if lamp { tint.map(|t| t * 0.72 * grain) } else { [0.07, 0.09, 0.12] };
                }
                if (4..12).contains(&px) && (4..12).contains(&py) && rows[py - 4] >> (11 - px) & 1 == 1 {
                    c = tint;
                }
            }
            let i = (y * size + x) * 4;
            for k in 0..3 {
                pixels[i + k] = (c[k] * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }
    Some(pixels)
}

fn hue(h: f32, s: f32, v: f32) -> [f32; 3] {
    [0.0, 4.0, 2.0].map(|o| {
        let k = ((h * 6.0 + o).rem_euclid(6.0) - 3.0).abs() - 1.0;
        v * (1.0 - s + s * k.clamp(0.0, 1.0))
    })
}

/// Everything that is neither a device nor a held tool, on a 24×24 grid.
pub fn icon(id: u16, size: usize) -> Option<egui::ColorImage> {
    let item = comp::get(id)?;
    if item.is_device() || crate::tools::tool(id).is_some() {
        return None;
    }
    let tint = hue(roll(id, 5), 0.35 + roll(id, 6) * 0.4, 0.62 + roll(id, 7) * 0.34);
    let (a, b) = (roll(id, 8), roll(id, 9));
    const STEEL: [f32; 3] = [0.58, 0.62, 0.68];
    const DARK: [f32; 3] = [0.18, 0.21, 0.27];
    let vehicle = item.effects.iter().any(|e| matches!(e, Effect::Ride { .. }));
    let slot = item.effects.iter().find_map(|e| if let Effect::Wear(s, _) = e { Some(*s as usize) } else { None });
    let paint = |u: f32, v: f32| -> Option<[f32; 3]> {
        let r = u.hypot(v);
        let angle = v.atan2(u);
        let boxed = |w: f32, h: f32| u.abs() <= w && v.abs() <= h;
        match &item.code[..3] {
            // A faceted stone.
            "MIN" => {
                let n = 5.0 + (a * 4.0).floor();
                let edge = 9.5 - ((angle * n / 2.0 + b * 6.0).sin().abs()) * 3.0;
                (r <= edge).then(|| tint.map(|c| c * (0.7 + 0.22 * ((angle * n / std::f32::consts::TAU + b).floor() as i32).rem_euclid(3) as f32)))
            }
            // An ingot, a coil or a sheet.
            "LIG" => match (a * 3.0) as u8 {
                0 => (v.abs() <= 5.0 && u.abs() <= 7.0 + v * 0.6).then(|| if v < -2.0 { tint.map(|c| c * 1.15) } else { tint.map(|c| c * 0.82) }),
                1 => ((4.0..=9.5).contains(&r)).then(|| tint.map(|c| c * if r as i32 % 2 == 0 { 1.0 } else { 0.72 })),
                _ => ((u + v * 0.5).abs() <= 8.0 && v.abs() <= 7.0).then(|| tint.map(|c| c * if (v as i32).rem_euclid(4) == 0 { 0.7 } else { 1.0 })),
            },
            // A gear, a screw or a pipe.
            "MEC" => match (a * 3.0) as u8 {
                0 => {
                    let teeth = if (angle * (4.0 + (b * 3.0).floor())).cos() > 0.0 { 9.5 } else { 7.0 };
                    (r <= teeth && r > 2.5).then(|| if r < 4.5 { tint } else { STEEL })
                }
                1 => (boxed(2.0, 9.0) || boxed(5.0, 9.0) && v < -5.0).then(|| if v < -5.0 { tint } else if v as i32 % 2 == 0 { STEEL } else { DARK }),
                _ => (boxed(9.0, 3.0) || u.abs() >= 7.0 && boxed(9.0, 5.0)).then(|| if u.abs() >= 7.0 { tint } else { STEEL }),
            },
            // A chip with its legs.
            "ELE" => {
                let legs = v.abs() > 6.0 && v.abs() <= 9.0 && (u as i32).rem_euclid(3) == 0 && u.abs() <= 7.0;
                if legs { Some([0.86, 0.78, 0.46]) } else { boxed(7.0, 6.0).then(|| if boxed(2.0 + a * 3.0, 2.0 + b * 2.0) { tint } else { [0.13, 0.30, 0.24] }) }
            }
            _ if vehicle => {
                let wheel = (u.abs() - 6.0).hypot(v - 6.0);
                if wheel <= 3.0 { Some(if wheel <= 1.2 { STEEL } else { DARK }) } else { (v <= 5.0 && v >= -2.0 && u.abs() <= 10.0 || v < -2.0 && v >= -7.0 && u.abs() <= 5.0 + a * 2.0).then(|| if v < -3.0 && u.abs() < 4.0 { [0.55, 0.85, 0.95] } else { tint }) }
            }
            // Clothes by where they go; modules are a hexagon.
            "TRA" | "VES" => match slot {
                Some(1) => (r <= 9.0).then(|| if v.abs() <= 3.0 && u > -6.0 && u < 7.0 { [0.45, 0.85, 0.95] } else { tint }),
                Some(3) => (boxed(5.0, 8.0) && v > -3.0 || v <= -3.0 && v >= -9.0 && (u as i32).rem_euclid(3) != 0 && u.abs() <= 6.0).then(|| if v > 5.0 { DARK } else { tint }),
                Some(4) => ((u >= -6.0 && u <= 0.0 && v.abs() <= 8.0) || (u.abs() <= 8.0 && v > 2.0 && v <= 8.0 && u >= -6.0)).then(|| if v > 6.0 { DARK } else { tint }),
                Some(5) => (boxed(7.0, 8.0)).then(|| if boxed(4.0, 2.0) { DARK } else if u.abs() > 5.0 { STEEL } else { tint }),
                Some(6) | None => (u.abs() * 0.87 + v.abs() * 0.5 <= 8.0 && v.abs() <= 9.0).then(|| if r <= 3.0 + a * 2.0 { tint } else if r <= 6.5 { DARK } else { STEEL }),
                _ => (boxed(5.0, 9.0) || v < -3.0 && v > -8.0 && u.abs() <= 9.0).then(|| if u.abs() < 1.0 { DARK } else { tint }),
            },
            // A flask, a pack or an ampoule.
            "CON" | "MED" => match (a * 3.0) as u8 {
                0 => (boxed(5.0, 9.0) && v > -4.0 || boxed(2.0, 9.0)).then(|| if v < -6.0 { DARK } else if v > 0.0 && v < 6.0 { tint } else { [0.86, 0.90, 0.93] }),
                1 => boxed(8.0, 6.0).then(|| if u.abs() <= 1.0 && v.abs() <= 4.0 || v.abs() <= 1.0 && u.abs() <= 4.0 { tint } else { [0.91, 0.90, 0.85] }),
                _ => (u.abs() <= 3.0 && v.abs() <= 7.0 || u.abs() < 1.0 && v.abs() <= 10.0).then(|| if v > -3.0 && v < 5.0 { tint } else { STEEL }),
            },
            // A leaf, a cell or a tuft.
            "BIO" | "AGR" => match (a * 3.0) as u8 {
                0 => ((u - v).abs() <= 9.0 - (u + v).abs() * 0.7 && r <= 10.0).then(|| if (u + v).abs() < 1.5 { tint.map(|c| c * 0.6) } else { tint }),
                1 => (r <= 8.5).then(|| if (u - 2.0).hypot(v + 1.0) <= 3.0 { tint.map(|c| c * 0.55) } else if r > 7.0 { tint.map(|c| c * 1.2) } else { tint }),
                _ => (v > -9.0 + (u * 1.7 + b * 6.0).sin().abs() * 6.0 && v <= 8.0 && u.abs() <= 7.0 - v * 0.3).then(|| tint.map(|c| c * (0.7 + 0.04 * (8.0 - v)))),
            },
            // An engine bell or a hull plate.
            "PRO" => (u.abs() <= 3.0 + (v + 3.0).max(0.0) * 0.55 && v.abs() <= 9.0).then(|| if v > 6.0 { [1.0, 0.62, 0.24] } else if v < -4.0 { tint } else { STEEL }),
            "NAV" => (boxed(9.0, 8.0) && u.abs() + v.abs() <= 14.0).then(|| if r <= 3.5 + a * 2.0 { tint } else if (u as i32).rem_euclid(5) == 0 { DARK } else { STEEL }),
            // A handheld with a screen, for everything else.
            _ => {
                let aerial = b > 0.5 && (u - 4.0).abs() <= 0.5 && (-11.0..-7.0).contains(&v);
                if aerial { Some(STEEL) } else { boxed(6.0, 8.0).then(|| if v < 1.0 && boxed(4.0, 6.0) { tint } else if v > 3.0 && (u as i32).rem_euclid(3) == 0 { STEEL } else { DARK }) }
            }
        }
    };
    let mut image = egui::ColorImage::new([size; 2], egui::Color32::TRANSPARENT);
    for y in 0..size {
        for x in 0..size {
            let (u, v) = ((x * 24 / size) as f32 - 11.5, (y * 24 / size) as f32 - 11.5);
            if let Some(c) = paint(u, v) {
                let light = (1.0 - (u + v) * 0.016).clamp(0.7, 1.2);
                let [r, g, b] = c.map(|c| (c * light * 255.0).clamp(0.0, 255.0) as u8);
                image.pixels[y * size + x] = egui::Color32::from_rgb(r, g, b);
            }
        }
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_can_be_seen_and_every_device_has_its_face() {
        for id in comp::ids() {
            if let Some(image) = icon(id, 48) {
                assert!(image.pixels.iter().filter(|p| p.a() > 0).count() > 100, "{}", comp::item_name(id));
            } else if comp::is_device(id) {
                let m = material(id).expect("a material");
                assert_eq!(art(m.texture_index).map(|p| p.len()), Some((TEX_SIZE * TEX_SIZE * 4) as usize));
            }
        }
        assert!(art(last_layer() + 1).is_none());
    }
}
