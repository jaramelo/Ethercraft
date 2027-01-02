//! Isometric item thumbnails (v7 section 5), drawn once at startup from the
//! same albedo layers the world uses, so an icon always matches its block.
use super::{blocks_registry::DynamicBlockRegistry, blocks_textures::TEX_SIZE};
use crate::voxel::block::Voxel;
use std::collections::HashMap;

pub const ICON_SIZE: usize = 48;

fn tool_icon(id: u16) -> Option<egui::ColorImage> {
    use crate::tools::ToolKind;
    let tool = crate::tools::tool(id)?;
    let metal = crate::tools::material_color(id);
    let mut image = egui::ColorImage::new([ICON_SIZE; 2], egui::Color32::TRANSPARENT);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (u, v) = ((x / 2) as f32 - 12.0, (y / 2) as f32 - 12.0);
            let handle = u.abs() < 1.5 && (-4.0..=9.0).contains(&v);
            let head = match tool.kind {
                ToolKind::Pick => u.abs() < 9.0 && (v + 5.0 - u.abs() * 0.16).abs() < 1.6,
                ToolKind::Shovel => (u / 4.0).powi(2) + ((v + 5.0) / 4.5).powi(2) < 1.0,
                ToolKind::Axe => (-7.0..=1.0).contains(&u) && (-8.0..=-2.0).contains(&v),
                ToolKind::Sword if crate::tools::is_spear(id) => {
                    u.abs() + (v + 8.0).abs() < 3.5
                }
                ToolKind::Sword => {
                    (u.abs() < 2.0 && (-9.0..=1.0).contains(&v))
                        || (u.abs() < 5.0 && (1.0..=3.0).contains(&v))
                }
                ToolKind::Blaster => u.abs() < 8.0 && (-6.0..=-1.0).contains(&v),
                ToolKind::Shield => {
                    u.abs() < 7.5 && (-8.0..=5.0).contains(&v) && u.abs() + (v - 2.0).max(0.0) < 9.5
                }
            };
            if head || handle {
                let c = if head { metal } else { [0.43, 0.29, 0.17] };
                let shade = if u + v < -2.0 { 1.15 } else { 0.8 };
                image.pixels[y * ICON_SIZE + x] = egui::Color32::from_rgb(
                    (c[0] * shade * 255.0).min(255.0) as u8,
                    (c[1] * shade * 255.0).min(255.0) as u8,
                    (c[2] * shade * 255.0).min(255.0) as u8,
                );
            }
        }
    }
    Some(image)
}

/// Field gear: the container tells the use, the band tells the target.
fn gear_icon(id: u16) -> Option<egui::ColorImage> {
    use crate::expedition_kit::Use;
    let gear = crate::expedition_kit::get(id)?;
    const HAZARD: [[u8; 3]; 5] = [[90, 200, 250], [245, 130, 60], [190, 196, 204], [250, 214, 60], [150, 220, 80]];
    let (shape, band): (u8, [u8; 3]) = match gear.effect {
        Use::Guard(h, ..) => (if h.len() > 1 { 2 } else { 0 }, HAZARD[h[0]]),
        Use::Oxygen(_) => (1, [120, 200, 250]),
        Use::Battery(n) => (3, if n > 50.0 { [110, 220, 130] } else { [245, 176, 60] }),
        Use::Health(_) => (4, [226, 74, 74]),
        Use::Stamina(_) => (1, [250, 150, 190]),
        Use::Rush(..) => (2, [250, 90, 60]),
        Use::Dose(_) => (2, [250, 214, 60]),
        Use::Food(_) => (4, [196, 138, 74]),
        Use::Repair(_) => (0, [160, 168, 180]),
        Use::CargoPod => (5, [245, 176, 60]),
        Use::Probe => (5, [120, 200, 250]),
        Use::Part => (6, [110, 220, 150]),
    };
    let mut image = egui::ColorImage::new([ICON_SIZE; 2], egui::Color32::TRANSPARENT);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (u, v) = ((x / 2) as f32 - 12.0, (y / 2) as f32 - 12.0);
            let (body, mark, skin) = match shape {
                // Cartridge, bottle, injector, battery.
                0 => (u.abs() <= 5.0 && v.abs() <= 7.0, v.abs() <= 2.0, [84, 94, 108]),
                1 => ((u.abs() <= 5.0 && (-5.0..=9.0).contains(&v)) || (u.abs() <= 2.0 && (-9.0..-5.0).contains(&v)), (0.0..=5.0).contains(&v), [206, 216, 224]),
                2 => ((u.abs() <= 3.0 && (-6.0..=6.0).contains(&v)) || (u == 0.0 && (6.0..=10.0).contains(&v)) || (u.abs() <= 4.0 && (-9.0..=-8.0).contains(&v)) || (u == 0.0 && v == -7.0), u.abs() <= 1.0 && (-2.0..=5.0).contains(&v), [206, 216, 224]),
                3 => ((u.abs() <= 6.0 && (-6.0..=8.0).contains(&v)) || (u.abs() == 3.0 && (-8.0..-6.0).contains(&v)), (u + v * 0.5 - 1.0).abs() <= 1.0 && v.abs() <= 5.0, [58, 66, 80]),
                // Packet with a cross, capsule, circuit.
                4 => (u.abs() <= 8.0 && v.abs() <= 6.0, (u.abs() <= 1.0 && v.abs() <= 4.0) || (v.abs() <= 1.0 && u.abs() <= 4.0), [232, 228, 216]),
                5 => ((u.abs() <= 4.0 && v >= -4.0 && v <= 6.0) || (v < -4.0 && u.abs() <= v + 9.0) || (u.abs() <= 7.0 && (5.0..=9.0).contains(&v) && u.abs() >= 4.0), v.abs() <= 1.0, [206, 216, 224]),
                _ => (u.abs() <= 8.0 && v.abs() <= 8.0, (u.abs() <= 3.0 && v.abs() <= 3.0) || (u as i32 % 4 == 0 && v.abs() >= 5.0), [34, 74, 60]),
            };
            if body {
                let shade = if u + v < -4.0 { 1.12 } else if u + v > 7.0 { 0.74 } else { 0.95 };
                let c = if mark { band } else { skin };
                let [r, g, b] = c.map(|c| (f32::from(c) * shade).min(255.0) as u8);
                image.pixels[y * ICON_SIZE + x] = egui::Color32::from_rgb(r, g, b);
            }
        }
    }
    Some(image)
}

/// Rod, fish and fertiliser, drawn on the same 24x24 grid as the tools.
fn field_icon(id: u16) -> Option<egui::ColorImage> {
    use crate::comfort::{BIOFUNGICIDE, BIO_COMPASS, CORE_DRILL, CUTTING_CASE, FERTILIZER, FISH, FORK, GRILLED_FISH, MODULE_ANALYSIS, MODULE_SCOUTING, MODULE_SOCIAL, MODULE_UPKEEP, PORTABLE_LAB, ROD};
    if !(ROD..=crate::comfort::FLASK_SULFUR).contains(&id) {
        return None;
    }
    let mut image = egui::ColorImage::new([ICON_SIZE; 2], egui::Color32::TRANSPARENT);
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (u, v) = ((x / 2) as f32 - 12.0, (y / 2) as f32 - 12.0);
            let c = match id {
                FORK if u.abs() == 4.0 && (-9.0..1.0).contains(&v) => Some([214, 142, 84]),
                FORK if u.abs() <= 4.0 && (1.0..3.0).contains(&v) => Some([196, 122, 68]),
                FORK if u.abs() <= 1.0 && (3.0..9.0).contains(&v) => Some([168, 98, 54]),
                ROD if (u + v).abs() < 1.5 && u.abs() <= 8.0 => Some([138, 94, 52]),
                ROD if u == 8.0 && (-8.0..5.0).contains(&v) => Some([222, 226, 230]),
                ROD if (7.0..=9.0).contains(&u) && (5.0..=7.0).contains(&v) => Some([206, 60, 48]),
                FISH | GRILLED_FISH => {
                    let raw = id == FISH;
                    let hull = (u / 7.5).powi(2) + (v / 4.2).powi(2) <= 1.0;
                    let tail = u < -5.0 && u >= -10.0 && v.abs() <= -u - 5.0;
                    if (u, v) == (4.0, -1.0) {
                        Some([20, 22, 26])
                    } else if hull && !raw && (u + 12.0) % 4.0 < 1.0 {
                        Some([74, 42, 24])
                    } else if hull || tail {
                        Some(match (raw, v > 1.0) {
                            (true, false) => [92, 138, 168],
                            (true, true) => [198, 214, 220],
                            (false, false) => [182, 112, 56],
                            (false, true) => [214, 156, 92],
                        })
                    } else {
                        None
                    }
                }
                FERTILIZER => {
                    let heap = v <= 7.0 && v >= -4.0 + u.abs() * 1.1;
                    let green = (u as i32 * 5 + v as i32 * 3).rem_euclid(11) == 0;
                    heap.then_some(if green { [126, 176, 78] } else { [92, 62, 40] })
                }
                // A T handle, a tube with layers in it and a toothed crown.
                CORE_DRILL => {
                    if v == -9.0 || v == -8.0 {
                        (u.abs() <= 6.0).then_some([72, 84, 98])
                    } else if (-7.0..6.0).contains(&v) && u.abs() <= 2.0 {
                        Some(if u.abs() == 2.0 { [150, 166, 180] } else { [[150, 104, 62], [70, 62, 60], [196, 176, 128], [172, 78, 56]][((v + 7.0) as usize / 2) % 4] })
                    } else {
                        ((6.0..9.0).contains(&v) && u.abs() <= 3.0 && (v < 8.0 || u as i32 % 2 == 0)).then_some([236, 196, 92])
                    }
                }
                // A dial with a leaf for a needle.
                BIO_COMPASS => {
                    let r = u.hypot(v);
                    let leaf = (u + v).abs() < 3.0 && (u - v).abs() < 11.0;
                    if r > 9.0 {
                        None
                    } else if r > 7.0 {
                        Some([196, 156, 84])
                    } else if leaf {
                        Some(if u > v { [112, 206, 96] } else { [206, 92, 74] })
                    } else {
                        Some([28, 44, 48])
                    }
                }
                // A glass box with a sprout in earth.
                CUTTING_CASE => {
                    if u.abs() > 8.0 || !(-9.0..=8.0).contains(&v) {
                        None
                    } else if u.abs() == 8.0 || v == -9.0 || v == 8.0 {
                        Some([138, 94, 52])
                    } else if v >= 4.0 {
                        Some([92, 62, 40])
                    } else if u == 0.0 && v >= -4.0 || (u.abs() + v + 1.0).abs() < 1.0 && u.abs() <= 4.0 || v == -5.0 && u.abs() <= 1.0 {
                        Some([112, 206, 96])
                    } else {
                        Some([186, 220, 226])
                    }
                }
                // An open case: a lit screen in the lid, three vials in the tray.
                PORTABLE_LAB => {
                    let vial = [-5.0, 0.0, 5.0].iter().position(|c: &f32| (u - c).abs() <= 1.0);
                    if u.abs() > 9.0 || !(-9.0..=8.0).contains(&v) {
                        None
                    } else if u.abs() == 9.0 || matches!(v as i32, -9 | 0 | 8) {
                        Some([214, 220, 224])
                    } else if v < 0.0 {
                        Some(if (v + 5.0 - (u * 0.9).sin() * 2.0).abs() < 0.8 { [120, 246, 190] } else { [18, 52, 54] })
                    } else if let Some(k) = vial.filter(|_| (2.0..=6.0).contains(&v)) {
                        Some(if v < 4.0 { [196, 222, 230] } else { [[232, 128, 74], [112, 206, 96], [90, 178, 240]][k] })
                    } else {
                        Some([66, 76, 86])
                    }
                }
                // A flask with a green brew.
                BIOFUNGICIDE => {
                    let neck = u.abs() <= 2.0 && (-9.0..-2.0).contains(&v);
                    let flask = (-2.0..=8.0).contains(&v) && u.abs() <= 3.0 + (v + 2.0) * 0.6;
                    let inner = flask && v < 8.0 && u.abs() < 2.0 + (v + 2.0) * 0.6;
                    if u.abs() <= 3.0 && v == -9.0 {
                        Some([138, 94, 52])
                    } else if inner && v >= 1.0 {
                        Some(if (u as i32 * 3 + v as i32 * 5).rem_euclid(7) == 0 { [206, 246, 150] } else { [104, 190, 84] })
                    } else {
                        (neck || flask).then_some([196, 222, 230])
                    }
                }
                // A steel bottle with a window that shows what is inside.
                crate::comfort::FLASK..=crate::comfort::FLASK_SULFUR => {
                    let fill = [[40, 48, 56], [172, 132, 74], [190, 222, 250], [186, 224, 204], [186, 214, 60], [240, 168, 40]][usize::from(id - crate::comfort::FLASK)];
                    if (-9.0..-6.0).contains(&v) && u.abs() <= 2.0 {
                        Some([72, 84, 98])
                    } else if (-6.0..=8.0).contains(&v) && u.abs() <= 5.0 {
                        Some(if u.abs() <= 2.0 && (-3.0..=5.0).contains(&v) { fill } else if u <= -4.0 { [206, 216, 224] } else { [146, 158, 170] })
                    } else {
                        None
                    }
                }
                MODULE_SCOUTING..=MODULE_SOCIAL => {
                    // The same case for all, with contacts below; the sign tells them apart.
                    let r = u.hypot(v);
                    let (light, sign) = match id {
                        MODULE_SCOUTING => ([90, 218, 255], (r % 3.0 < 1.4 && u >= -1.0 && v.abs() <= u + 2.0) as u8),
                        MODULE_ANALYSIS => ([190, 120, 255], ((2.0..=3.6).contains(&r) || (u == v && (3.0..=5.0).contains(&u))) as u8),
                        MODULE_UPKEEP => ([255, 170, 70], ((2.0..=3.2).contains(&r) || (r <= 5.0 && (u == 0.0 || v == 0.0) && r > 3.0)) as u8),
                        _ => ([120, 240, 140], ((u.abs() + v <= 3.0 && v >= 0.0) || ((-2.0..0.0).contains(&v) && (1.0..=3.0).contains(&u.abs()))) as u8),
                    };
                    if u.abs() <= 7.0 && (-8.0..=6.0).contains(&v) {
                        let edge = u.abs() == 7.0 || v == -8.0 || v == 6.0;
                        Some(if edge { [112, 118, 132] } else if sign == 1 { light } else { [44, 48, 60] })
                    } else if (7.0..=9.0).contains(&v) && u.abs() <= 6.0 && u as i32 % 2 == 0 {
                        Some([222, 184, 92])
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some([r, g, b]) = c {
                image.pixels[y * ICON_SIZE + x] = egui::Color32::from_rgb(r, g, b);
            }
        }
    }
    Some(image)
}

/// Original pixel pictograms, shared palette and top-left lighting. Cooked
/// dishes display both ingredients rather than the generic resource diamond.
fn food_icon(id: u16) -> Option<egui::ColorImage> {
    let seed = crate::universe::food_plants::seed_slot(id);
    let base = crate::cuisine::base_produce(id);
    let dish = crate::cuisine::dish(id);
    if seed.is_none()
        && dish.is_none()
        && crate::tools::nutrition(id).is_none()
        && id != crate::tools::WATER
    {
        return None;
    }
    let palette = |id: u16| -> [u8; 3] {
        match crate::cuisine::base_produce(id) {
            590 => [225, 183, 83],
            591 => [188, 116, 57],
            592 => [136, 53, 100],
            593 => [76, 100, 178],
            594 => [212, 70, 54],
            595 => [126, 67, 148],
            551 => [187, 143, 102],
            556 => [235, 226, 197],
            557 => [193, 79, 77],
            558 => [142, 83, 49],
            563 => [91, 175, 210],
            crate::tools::EGG => [236, 228, 206],
            crate::tools::COOKED_EGG => [245, 240, 232],
            _ => crate::orchard::fruit_of(id).map_or([211, 160, 77], |k| crate::universe::arbor_life::LIVES[k].petal.color().map(|c| (c * 235.0) as u8)),
        }
    };
    let mut image = egui::ColorImage::new([ICON_SIZE; 2], egui::Color32::TRANSPARENT);
    let color = palette(seed.map_or(base, crate::cuisine::produce));
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            // Work on a 24x24 pixel grid, scaled cleanly without filtering.
            let (u, v) = ((x / 2) as f32 - 12.0, (y / 2) as f32 - 12.0);
            let ellipse = |cx: f32, cy: f32, a: f32, b: f32| {
                ((u - cx) / a).powi(2) + ((v - cy) / b).powi(2) <= 1.0
            };
            let mut c = color;
            let visible = if seed.is_some() {
                if u.abs() <= 6.0 && (-8.0..=8.0).contains(&v) {
                    if v < -4.0 || v > 5.0 {
                        c = [157, 113, 68];
                    } else if ellipse(0.0, 0.0, 3.0, 3.0) {
                        c = color;
                    } else {
                        c = [222, 206, 159];
                    }
                    true
                } else {
                    false
                }
            } else if let Some(d) = dish {
                if ellipse(0.0, 1.0, 10.0, 7.0) {
                    c = if ellipse(0.0, 0.0, 8.0, 5.0) {
                        let ingredient = if u < 0.0 { d.parts[0] } else { d.parts[1] };
                        let mut p = palette(ingredient);
                        if ((x / 2 + y / 2 + usize::from(id)) % 7) == 0 {
                            p = [107, 147, 70];
                        }
                        p
                    } else {
                        [193, 214, 218]
                    };
                    true
                } else {
                    false
                }
            } else if id == crate::tools::WATER || id == crate::tools::MILK {
                u.abs() <= 5.0 && (-7.0..=8.0).contains(&v)
            } else if (590..=591).contains(&base) {
                if u.abs() < 0.8 && v.abs() < 9.0 {
                    c = [112, 136, 63];
                    true
                } else {
                    [-5.0, -1.0, 3.0]
                        .iter()
                        .any(|dy| ellipse(-2.0, *dy, 2.2, 2.5) || ellipse(2.0, *dy - 1.0, 2.2, 2.5))
                }
            } else if (592..=593).contains(&base) {
                [(-3.0, -2.0), (3.0, -2.0), (0.0, 3.0)]
                    .iter()
                    .any(|(a, b)| ellipse(*a, *b, 4.0, 4.0))
            } else if base == 594 || base == 595 || id == crate::tools::FRUIT || crate::orchard::fruit_of(id).is_some() {
                if (-8.0..=-5.0).contains(&v) && (0.0..=4.0).contains(&u) {
                    c = [95, 151, 66];
                    true
                } else {
                    ellipse(0.0, 1.0, 7.0, 7.0)
                }
            } else if id == crate::tools::MUSHROOM {
                if (0.0..=8.0).contains(&v) && u.abs() < 2.0 {
                    c = [230, 214, 174];
                    true
                } else {
                    v < 2.0 && ellipse(0.0, 0.0, 8.0, 7.0)
                }
            } else if id == crate::tools::EGG {
                let taper = if v < 0.0 { 5.4 } else { 6.8 };
                if ((u / taper).powi(2) + ((v - 0.5) / 8.2).powi(2)) <= 1.0 {
                    if ((x / 2 * 5 + y / 2 * 3) % 11) == 0 {
                        c = [168, 146, 118];
                    }
                    true
                } else {
                    false
                }
            } else if id == crate::tools::COOKED_EGG {
                if ellipse(0.0, 1.0, 8.5, 6.8) {
                    if ellipse(0.5, 0.5, 3.8, 3.4) {
                        c = [242, 176, 38];
                    }
                    true
                } else {
                    false
                }
            } else {
                ellipse(0.0, 1.0, 9.0, 6.0)
            };
            if visible {
                // Cultivar-coloured stripe makes seed packets/fruit recognisable.
                let cultivar = seed.map(|s| s / 6).unwrap_or_else(|| {
                    if (750..786).contains(&id) {
                        ((id - 750 + 6) / 6) as u8
                    } else {
                        0
                    }
                });
                if cultivar > 0 && v > 3.0 && v < 5.0 {
                    c = [90 + cultivar * 20, 180 - cultivar * 12, 95 + cultivar * 17];
                }
                let shade = if u + v < -3.0 {
                    1.12
                } else if u + v > 6.0 {
                    0.72
                } else {
                    1.0
                };
                image.pixels[y * ICON_SIZE + x] = egui::Color32::from_rgb(
                    (f32::from(c[0]) * shade).min(255.0) as u8,
                    (f32::from(c[1]) * shade).min(255.0) as u8,
                    (f32::from(c[2]) * shade).min(255.0) as u8,
                );
            }
        }
    }
    Some(image)
}

fn texel(layer: &[u8], u: f32, v: f32, shade: f32) -> egui::Color32 {
    let n = TEX_SIZE as usize;
    let x = ((u * n as f32) as usize).min(n - 1);
    let y = ((v * n as f32) as usize).min(n - 1);
    let p = &layer[(y * n + x) * 4..];
    let c = |i: usize| (f32::from(p[i]) * shade) as u8;
    egui::Color32::from_rgb(c(0), c(1), c(2))
}

/// Top, left and right faces of a cube: light, medium and dark.
pub fn render(layer: &[u8]) -> egui::ColorImage {
    let size = ICON_SIZE as f32;
    let (a, b) = (size * 0.46, size * 0.23);
    let h = a * 1.05;
    let cx = size / 2.0;
    let top = (size - (2.0 * b + h)) / 2.0;
    let unit = |t: f32| (0.0..1.0).contains(&t);
    let mut pixels = vec![egui::Color32::TRANSPARENT; ICON_SIZE * ICON_SIZE];
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (dx, dy) = (px - cx, py - top);
            let (u, v) = ((dx / a + dy / b) / 2.0, (dy / b - dx / a) / 2.0);
            let color = if unit(u) && unit(v) {
                Some(texel(layer, u, v, 1.0))
            } else {
                // Side faces start at the left and bottom corners of the top.
                let (lx, ly) = (px - (cx - a), py - (top + b));
                let (lu, lv) = (lx / a, (ly - lx / a * b) / h);
                let (rx, ry) = (px - cx, py - (top + 2.0 * b));
                let (ru, rv) = (rx / a, (ry + rx / a * b) / h);
                if unit(lu) && unit(lv) {
                    Some(texel(layer, lu, lv, 0.72))
                } else if unit(ru) && unit(rv) {
                    Some(texel(layer, ru, rv, 0.50))
                } else {
                    None
                }
            };
            if let Some(color) = color {
                pixels[y * ICON_SIZE + x] = color;
            }
        }
    }
    egui::ColorImage {
        size: [ICON_SIZE, ICON_SIZE],
        pixels,
    }
}

/// Flat pictogram for things that are not blocks: suit parts and resources.
fn gadget(id: u16) -> egui::ColorImage {
    let (color, accent): ([u8; 3], [u8; 3]) = match id {
        300..=303 => ([170, 186, 196], [90, 200, 235]),
        // Mark suits: brighter trim as the Mark rises.
        crate::equipment::MARK_BASE..=crate::equipment::MARK_LAST => {
            let mark = (id - crate::equipment::MARK_BASE) as u8;
            ([150 + mark * 12, 160 + mark * 10, 170 + mark * 8], [255, 200 - mark * 20, 60 + mark * 35])
        }
        304..=308 => ([120, 132, 146], [255, 176, 60]),
        400 | 402 => ([96, 170, 92], [190, 240, 150]),
        401 => ([168, 112, 40], [235, 180, 90]),
        403 => ([190, 150, 235], [240, 225, 255]),
        404 => ([140, 142, 150], [210, 200, 170]),
        405 => ([160, 215, 240], [235, 250, 255]),
        406 => ([120, 92, 84], [190, 150, 120]),
        crate::tools::MEDKIT => ([228, 232, 236], [215, 58, 58]),
        crate::tools::ORE_DETECTOR => ([176, 112, 64], [120, 230, 255]),
        crate::tools::CLIMBING_GEAR => ([82, 96, 108], [255, 190, 70]),
        crate::tools::RTG_CELL => ([72, 92, 108], [90, 242, 195]),
        900..=907 => {
            let cover = match (id - 900) % 4 {
                0 => [146, 46, 44],
                1 => [44, 76, 134],
                2 => [64, 104, 68],
                _ => [118, 78, 42],
            };
            (cover, [238, 204, 98])
        }
        crate::codices::RELIC_GOPHER_TABLET => ([116, 72, 42], [232, 186, 86]),
        crate::codices::RELIC_ENOCH_ASTROLABE => ([198, 152, 62], [248, 228, 138]),
        crate::codices::RELIC_MANNA_AMPHORA => ([236, 232, 218], [238, 194, 88]),
        580..=585 => ([171, 129, 76], [119, 195, 101]),
        // Element units, tinted by crafting family.
        crate::fabrication::ELEMENT_BASE..=crate::fabrication::ELEMENT_LAST => {
            use crate::crafting::Family;
            let z = crate::fabrication::element_of(id).unwrap_or(26);
            match crate::fabrication::element_family(z) {
                Family::Ice => ([150, 205, 235], [235, 250, 255]),
                Family::Carbon => ([60, 60, 66], [150, 150, 160]),
                Family::Radioactive => ([90, 160, 70], [190, 255, 120]),
                Family::Sediment => ([214, 200, 170], [250, 240, 215]),
                _ if matches!(z, 29) => ([196, 112, 70], [240, 180, 130]),
                _ if matches!(z, 79 | 46 | 77 | 76 | 78 | 45 | 47) => ([214, 186, 90], [255, 240, 170]),
                _ => ([150, 156, 168], [220, 226, 236]),
            }
        }
        // Printed components and print heads.
        crate::fabrication::HEAD_MK2..=crate::fabrication::HEAD_MK4 => ([200, 160, 60], [255, 230, 150]),
        crate::fabrication::COMPONENT_FIRST..=crate::fabrication::COMPONENT_LAST => {
            ([70, 96, 124], [120, 220, 240])
        }
        _ if crate::arsenal::in_range(id) => {
            let c = crate::arsenal::color(id).map(|v| (v * 255.0) as u8);
            match id {
                crate::arsenal::VOLCANO => ([92, 78, 74], [255, 120, 30]),
                crate::arsenal::LAUNCHER => (c, [214, 120, 50]),
                3018..=3023 => ([205, 210, 212], c),
                3025..=3028 => (c, [255, 70, 40]),
                _ => (c, c.map(|v| v / 2 + 127)),
            }
        }
        _ => ([170, 205, 70], [230, 255, 140]),
    };
    let s = ICON_SIZE as f32;
    let mut pixels = vec![egui::Color32::TRANSPARENT; ICON_SIZE * ICON_SIZE];
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let (u, v) = (
                (x as f32 + 0.5) / s * 2.0 - 1.0,
                (y as f32 + 0.5) / s * 2.0 - 1.0,
            );
            let r = (u * u + v * v).sqrt();
            let in_box = |a: f32, b: f32, c: f32, d: f32| u >= a && u <= b && v >= c && v <= d;
            let (body, detail) = match id {
                580..=585 => (
                    in_box(-0.55, 0.55, -0.65, 0.75),
                    (u * u * 3.0 + (v + 0.1) * (v + 0.1) * 7.0) < 0.6
                        || in_box(-0.42, 0.42, 0.47, 0.55),
                ),
                300 => (r < 0.72, in_box(-0.5, 0.5, -0.25, 0.15)),
                301 => (
                    in_box(-0.5, 0.5, -0.6, 0.7) || in_box(-0.8, 0.8, -0.6, -0.25),
                    in_box(-0.15, 0.15, -0.2, 0.2),
                ),
                302 => (
                    in_box(-0.5, -0.1, -0.7, 0.8)
                        || in_box(0.1, 0.5, -0.7, 0.8)
                        || in_box(-0.5, 0.5, -0.7, -0.3),
                    in_box(-0.5, 0.5, -0.1, 0.05),
                ),
                303 => (
                    in_box(-0.4, 0.15, -0.7, 0.6) || in_box(-0.4, 0.75, 0.25, 0.6),
                    in_box(-0.4, 0.75, 0.6, 0.78),
                ),
                304 => (
                    in_box(-0.6, -0.1, -0.7, 0.35) || in_box(0.1, 0.6, -0.7, 0.35),
                    in_box(-0.5, -0.2, 0.35, 0.85) || in_box(0.2, 0.5, 0.35, 0.85),
                ),
                305 => (
                    u.abs() < 0.15 || v.abs() < 0.15 || (u - v).abs() < 0.2 || (u + v).abs() < 0.2,
                    r < 0.25,
                ),
                306 => (u.abs() + v.abs() < 0.9, u.abs() + v.abs() < 0.45),
                307 => (
                    r < 0.85 && r > 0.6,
                    (u - 0.0).abs() < 0.08 && v < 0.0 && r < 0.6,
                ),
                308 => (r < 0.85, r < 0.35),
                crate::tools::MEDKIT => (
                    in_box(-0.68, 0.68, -0.52, 0.58),
                    in_box(-0.14, 0.14, -0.32, 0.38) || in_box(-0.35, 0.35, -0.11, 0.17),
                ),
                crate::tools::RTG_CELL => (
                    in_box(-0.46, 0.46, -0.72, 0.72),
                    r < 0.32 || in_box(-0.28, 0.28, -0.82, -0.68),
                ),
                900..=907 => (
                    in_box(-0.56, 0.56, -0.72, 0.72),
                    in_box(-0.56, -0.38, -0.72, 0.72)
                        || in_box(-0.06, 0.14, -0.36, 0.28)
                        || in_box(-0.22, 0.30, -0.14, 0.04)
                        || in_box(0.38, 0.56, -0.10, 0.10),
                ),
                crate::codices::RELIC_GOPHER_TABLET => (
                    in_box(-0.52, 0.52, -0.74, 0.74),
                    in_box(-0.34, 0.34, -0.48, -0.36)
                        || in_box(-0.34, 0.34, -0.12, 0.0)
                        || in_box(-0.34, 0.24, 0.24, 0.36),
                ),
                crate::codices::RELIC_ENOCH_ASTROLABE => (
                    r < 0.78,
                    (r > 0.52 && r < 0.66)
                        || r < 0.18
                        || u.abs() < 0.07 && r < 0.76
                        || v.abs() < 0.07 && r < 0.76,
                ),
                crate::codices::RELIC_MANNA_AMPHORA => (
                    (u * u * 2.4 + (v - 0.08).powi(2) * 1.6) < 0.68
                        || in_box(-0.22, 0.22, -0.76, -0.40),
                    in_box(-0.30, 0.30, -0.82, -0.68) || (v - 0.08).abs() < 0.10 && u.abs() < 0.48,
                ),
                crate::arsenal::LAUNCHER => (
                    in_box(-0.85, 0.85, -0.35, 0.05) || in_box(-0.15, 0.05, 0.05, 0.65) || in_box(0.35, 0.50, 0.05, 0.45),
                    in_box(0.62, 0.85, -0.45, 0.15) || in_box(-0.85, -0.70, -0.42, 0.12) || in_box(-0.25, 0.15, -0.55, -0.40),
                ),
                3018..=3023 => {
                    // On its tail: nose, body and fins.
                    let nose = v < -0.45 && u.abs() < (v + 0.95) * 0.5;
                    let fins = v > 0.35 && v < 0.8 && u.abs() < 0.2 + (v - 0.35) * 0.9;
                    (in_box(-0.22, 0.22, -0.45, 0.72) || fins, nose || in_box(-0.22, 0.22, -0.1, 0.05) || fins && u.abs() > 0.25)
                }
                crate::arsenal::BLOOD => (
                    in_box(-0.18, 0.18, -0.85, -0.5) || u * u + (v - 0.2) * (v - 0.2) < 0.42,
                    in_box(-0.26, 0.26, -0.92, -0.76) || (u + 0.25).powi(2) + (v - 0.05).powi(2) < 0.03,
                ),
                3025..=3028 => {
                    let leg = |k: f32| {
                        let x = u.abs();
                        (v - (-0.35 + k * 0.28 + (x - 0.55).abs() * 1.1)).abs() < 0.07 && x > 0.2 && x < 0.95
                    };
                    (u * u * 1.6 + v * v < 0.16 || leg(0.0) || leg(1.0) || leg(2.0) || leg(-0.9), (u.abs() - 0.11).abs() < 0.06 && v.abs() < 0.07 || in_box(-0.07, 0.07, -0.62, -0.25))
                }
                crate::arsenal::COMETS => {
                    let (x, y) = (u + 0.35, v - 0.35);
                    let along = (x - y) * 0.707;
                    let off = (x + y).abs() * 0.707;
                    (along > 0.0 && along < 1.25 && off < 0.34 * (1.0 - along / 1.3), x * x + y * y < 0.09)
                }
                crate::arsenal::VOLCANO => {
                    let slope = 0.22 + (v + 0.15) * 0.75;
                    (v > -0.15 && v < 0.8 && u.abs() < slope, v > -0.2 && v < 0.15 && u.abs() < 0.2 || in_box(0.05, 0.16, 0.1, 0.5) || (v < -0.3 && (u * u + (v + 0.55).powi(2)) < 0.06))
                }
                // Harvested goods: faceted gem shape.
                _ => (
                    u.abs() * 0.8 + v.abs() < 0.85,
                    u.abs() + (v + 0.25).abs() < 0.35,
                ),
            };
            if detail {
                pixels[y * ICON_SIZE + x] =
                    egui::Color32::from_rgb(accent[0], accent[1], accent[2]);
            } else if body && r < 1.15 {
                pixels[y * ICON_SIZE + x] = egui::Color32::from_rgb(color[0], color[1], color[2]);
            }
        }
    }
    egui::ColorImage {
        size: [ICON_SIZE, ICON_SIZE],
        pixels,
    }
}

pub fn build(
    registry: &DynamicBlockRegistry,
    layers: &[Vec<u8>],
) -> HashMap<u16, egui::ColorImage> {
    crate::items::catalog()
        .into_iter()
        .map(|item| {
            if let Some(art) = tool_icon(item.id) {
                return (item.id, art);
            }
            if let Some(art) = super::compendium_art::icon(item.id, ICON_SIZE) {
                return (item.id, art);
            }
            if let Some(art) = gear_icon(item.id).or_else(|| field_icon(item.id)).or_else(|| food_icon(item.id)) {
                return (item.id, art);
            }
            if let Some(art) = super::blocks_pixel::icon(item.id, ICON_SIZE) {
                return (item.id, art);
            }
            if !crate::items::is_placeable(item.id)
                || crate::universe::food_plants::seed_slot(item.id).is_some()
            {
                return (item.id, gadget(item.id));
            }
            let index = registry.voxel_texture(Voxel {
                id: item.id,
                orientation: 0,
                state_data: 0,
            });
            (item.id, render(&layers[index as usize]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn produce_dishes_and_seeds_have_original_visible_icons() {
        let ids: Vec<_> = crate::cuisine::all_ids()
            .chain((0..42).map(crate::universe::food_plants::seed_id))
            .collect();
        for id in ids {
            let art = food_icon(id).unwrap();
            assert_eq!(art.pixels[0].a(), 0);
            assert!(art.pixels.iter().filter(|p| p.a() > 0).count() > 100);
        }
        let wheat = food_icon(590).unwrap();
        assert_ne!(wheat.pixels, food_icon(594).unwrap().pixels);
        assert_ne!(
            food_icon(600).unwrap().pixels,
            food_icon(601).unwrap().pixels
        );
        assert_ne!(
            food_icon(580).unwrap().pixels,
            food_icon(700).unwrap().pixels
        );
    }
    use crate::rendering::blocks_textures::build_layers;

    #[test]
    fn every_item_gets_an_icon_shaped_like_a_shaded_cube() {
        let registry = DynamicBlockRegistry::load_default();
        let layers = build_layers(&registry);
        let icons = build(&registry, &layers);
        assert_eq!(icons.len(), crate::items::catalog().len());
        let s = ICON_SIZE;
        for (id, icon) in &icons {
            assert_eq!(icon.pixels.len(), s * s);
            if !crate::items::is_placeable(*id)
                || crate::universe::food_plants::seed_slot(*id).is_some()
                || crate::orchard::sapling_slot(*id).is_some()
            {
                assert!(icon.pixels.iter().any(|p| p.a() == 255), "{id} is visible");
                continue;
            }
            assert_eq!(icon.pixels[0].a(), 0, "corners stay transparent");
            assert_eq!(icon.pixels[s * s - 1].a(), 0);
            for (x, y) in [
                (s / 2, s / 4),
                (s / 4, s * 3 / 4 - 4),
                (s * 3 / 4, s * 3 / 4 - 4),
            ] {
                assert_eq!(icon.pixels[y * s + x].a(), 255, "face at {x},{y}");
            }
        }
        // A flat white layer exposes the three face intensities.
        let white = vec![255u8; (TEX_SIZE * TEX_SIZE * 4) as usize];
        let icon = render(&white);
        let at = |x: usize, y: usize| icon.pixels[y * s + x].r();
        assert!(at(s / 2, s / 4) > at(s / 4, s * 3 / 4 - 4));
        assert!(at(s / 4, s * 3 / 4 - 4) > at(s * 3 / 4, s * 3 / 4 - 4));
    }
}
