//! v10 scene decoration: 1000 botanical ornaments with full taxonomy and
//! 1000 lithological ornaments, all deterministic from their index.
//!
//! Botanical entries render as 16x16 cutout sprites packed four per texture
//! layer; lithic entries use the same sprite pipeline with a mineral palette.
//! Placement picks an index by biome, so the same world always draws the same
//! undergrowth.

use glam::DVec3;

use super::taxonomy::Taxon;

pub const FLORA: usize = 1000;
pub const ROCK: usize = 1000;
/// First cutout index of this catalog. 0..23 are the hand-drawn variants and
/// 23..64 stay reserved for legacy crop art, so the ranges never collide.
pub const CUTOUT_BASE: u16 = 64;
pub const COUNT: usize = FLORA + ROCK;
/// Sprites packed in a 2x2 grid inside one TEX_SIZE layer.
pub const PER_LAYER: usize = 4;
pub const LAYERS: usize = COUNT / PER_LAYER;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Fern,
    Mushroom,
    Grass,
    Flower,
    Broadleaf,
    Moss,
    Vine,
    Shrub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stone {
    Pebbles,
    Slab,
    Shard,
    Nodule,
    Pile,
    Crust,
}

#[derive(Clone, Copy, Debug)]
pub struct Deco {
    /// 0..FLORA botanical, FLORA..COUNT lithic.
    pub flora: bool,
    pub form: Form,
    pub stone: Stone,
    /// Botanical lineage (taxonomy) or lithic class name. Surfaced by the
    /// dossier when an ornament is catalogued.
    #[allow(dead_code)]
    pub taxon: Taxon,
    #[allow(dead_code)]
    pub stone_class: &'static str,
    pub height: f64,
    pub width: f64,
    pub glow: bool,
    pub spots: bool,
}

const STONE_CLASSES: [&str; 10] = [
    "Ígnea vulcânica",
    "Ígnea plutônica",
    "Sedimentar clástica",
    "Sedimentar química",
    "Metamórfica",
    "Evaporito",
    "Vidro de impacto",
    "Brecha hidrotermal",
    "Regolito",
    "Carbonato",
];

fn hash(i: usize, salt: u64) -> u64 {
    crate::core::seed::mix64(i as u64 ^ salt)
}

fn unit(i: usize, salt: u64) -> f64 {
    (hash(i, salt) & 0xffff) as f64 / 65535.0
}

/// The decoration `i` of the catalog.
pub fn get(i: usize) -> Deco {
    let i = i % COUNT;
    if i < FLORA {
        let form = match i % 8 {
            0 => Form::Fern,
            1 => Form::Mushroom,
            2 => Form::Grass,
            3 => Form::Flower,
            4 => Form::Broadleaf,
            5 => Form::Moss,
            6 => Form::Vine,
            _ => Form::Shrub,
        };
        // Mushrooms and flowers get their own lineages; ferns and shrubs
        // borrow the rosette/canopy pools so the taxonomy stays coherent.
        let (lineage_form, salt) = match form {
            Form::Mushroom => (crate::universe::species::FloraForm::Fungus, 0x4655_4e47),
            Form::Flower => (crate::universe::species::FloraForm::Flower, 0x464c_4f52),
            Form::Fern | Form::Moss => (crate::universe::species::FloraForm::Rosette, 0x4645_524e),
            Form::Vine => (crate::universe::species::FloraForm::Umbrella, 0x5649_4e45),
            _ => (crate::universe::species::FloraForm::Canopy, 0x4152_4255),
        };
        let taxon = super::taxonomy::flora(lineage_form, hash(i, salt));
        Deco {
            flora: true,
            form,
            stone: Stone::Pebbles,
            taxon,
            stone_class: "",
            height: 0.18 + unit(i, 11) * 0.55,
            width: 0.22 + unit(i, 12) * 0.45,
            glow: unit(i, 13) < 0.12,
            spots: unit(i, 14) < 0.35,
        }
    } else {
        let j = i - FLORA;
        let stone = match j % 6 {
            0 => Stone::Pebbles,
            1 => Stone::Slab,
            2 => Stone::Shard,
            3 => Stone::Nodule,
            4 => Stone::Pile,
            _ => Stone::Crust,
        };
        Deco {
            flora: false,
            form: Form::Moss,
            stone,
            taxon: super::taxonomy::flora(crate::universe::species::FloraForm::Canopy, hash(j, 0x524f_434b)),
            stone_class: STONE_CLASSES[(hash(j, 7) % STONE_CLASSES.len() as u64) as usize],
            height: 0.12 + unit(j, 21) * 0.4,
            width: 0.15 + unit(j, 22) * 0.4,
            glow: unit(j, 23) < 0.05,
            spots: unit(j, 24) < 0.4,
        }
    }
}

/// Packed location of sprite `i`: layer offset inside the decor range and the
/// lower-left UV of its quadrant.
pub fn packed(i: usize) -> (usize, f32, f32) {
    let i = i % COUNT;
    let q = i % PER_LAYER;
    (i / PER_LAYER, (q % 2) as f32 * 0.5, (q / 2) as f32 * 0.5)
}

/// Pick a decoration for a site: botanical ones for plants, lithic for rocks.
pub fn pick(seed: u64, rock: bool, biome: u16, near: DVec3) -> usize {
    let h = crate::core::seed::spatial_seed(
        seed ^ if rock { 0x524f_434b } else { 0x464c_4f52 },
        u64::from(biome),
        (near.x / 8.0) as i64,
        (near.y / 8.0) as i64,
        (near.z / 8.0) as i64,
    );
    let base = if rock { FLORA } else { 0 };
    base + (h % if rock { ROCK } else { FLORA } as u64) as usize
}

// ————————————————————— sprite art (16x16) —————————————————————

type Sprite = [[u8; 4]; 256];

const LEAF: [[u8; 3]; 8] = [
    [72, 139, 62],
    [54, 110, 48],
    [96, 158, 70],
    [118, 160, 74],
    [66, 128, 96],
    [130, 150, 84],
    [88, 120, 58],
    [58, 96, 74],
];
const MINERAL: [[u8; 3]; 8] = [
    [120, 120, 124],
    [92, 92, 98],
    [150, 146, 138],
    [128, 112, 96],
    [168, 160, 150],
    [100, 110, 120],
    [140, 128, 110],
    [80, 84, 92],
];

fn put(s: &mut Sprite, x: i32, y: i32, rgb: [u8; 3], alpha: u8) {
    if (0..16).contains(&x) && (0..16).contains(&y) {
        s[(y as usize) * 16 + x as usize] = [rgb[0], rgb[1], rgb[2], alpha];
    }
}

/// One 16x16 sprite for decoration `i`.
pub fn sprite(i: usize) -> Sprite {
    let d = get(i);
    let mut s: Sprite = [[0, 0, 0, 0]; 256];
    let palette = if d.flora { LEAF } else { MINERAL };
    let base = palette[(hash(i, 31) % palette.len() as u64) as usize];
    let accent = palette[(hash(i, 32) % palette.len() as u64) as usize];
    let shade = |c: [u8; 3], k: f32| c.map(|v| (f32::from(v) * k).min(255.0) as u8);
    // The descriptor's size drives the sprite: taller decorations reach
    // higher and wider ones spread more.
    let top = (16.0 - d.height * 18.0).clamp(4.0, 13.0) as i32;
    let wide = (d.width * 14.0).clamp(1.0, 7.0) as i32;
    if d.flora {
        match d.form {
            Form::Mushroom => {
                let stem = 1 + (hash(i, 43) % 3) as i32;
                for y in top..16 {
                    put(&mut s, 8, y, shade(base, 0.9), 255);
                    if stem > 1 {
                        put(&mut s, 7, y, shade(base, 0.75), 255);
                    }
                }
                for dx in -wide..=wide {
                    let lift = (wide - dx.abs()) / 3;
                    for dy in 0..=lift {
                        let c = if dy == 0 { accent } else { base };
                        put(&mut s, 8 + dx, top - dy, c, 255);
                    }
                }
                if d.spots {
                    for k in 0..3 {
                        put(&mut s, 8 + (hash(i, 44 + k) % wide as u64) as i32 - wide / 2, top - 1, shade(accent, 1.25), 255);
                    }
                }
            }
            Form::Fern => {
                let bend = if hash(i, 45) & 1 == 0 { 1 } else { -1 };
                for y in top..16 {
                    let t = (16 - y) as i32;
                    let x = 8 + bend * (t * t / 40);
                    put(&mut s, x, y, shade(base, 0.8), 255);
                    let reach = (wide - t / 3).max(1);
                    if t % 2 == 0 {
                        for k in 1..=reach {
                            put(&mut s, x - k, y - k / 2, base, 255);
                            put(&mut s, x + k, y - k / 2, shade(base, 0.85), 255);
                        }
                    }
                }
            }
            Form::Grass => {
                // Blades fan out from one crown: count, droop and seed heads
                // belong to the drawing, colour and stature to the species.
                let blades = 5 + (hash(i, 45) % 4) as i32;
                let droop = 2.0 + unit(i, 48) * 5.0;
                let seeds = hash(i, 49) % 3 == 0;
                for blade in 0..blades {
                    let side = (blade as f64 + 0.5) / f64::from(blades) * 2.0 - 1.0;
                    let tall = 9.0 + unit(i, 50 + blade as u64) * 7.0 - side.abs() * 3.0;
                    for y in 0..tall as i32 {
                        let t = f64::from(y) / tall;
                        let x = (7.5 + side * (3.0 + t * t * droop)).round() as i32;
                        let c = shade(if blade % 2 == 0 { base } else { accent }, 0.62 + 0.45 * t as f32);
                        put(&mut s, x, 15 - y, c, 255);
                        if t < 0.45 {
                            put(&mut s, x + 1, 15 - y, shade(c, 0.85), 255);
                        }
                        if seeds && blade % 2 == 1 && t > 0.72 {
                            put(&mut s, x + 1, 15 - y, [186, 160, 96], 255);
                        }
                    }
                }
            }
            Form::Flower => {
                for y in top..16 {
                    put(&mut s, 8, y, shade([70, 120, 54], 1.0), 255);
                    if y % 3 == 0 {
                        put(&mut s, 7, y, shade([60, 104, 46], 1.0), 255);
                    }
                }
                let petal = if d.spots { accent } else { base };
                for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
                    put(&mut s, 8 + dx, top - 1 + dy, petal, 255);
                }
                put(&mut s, 8, top - 1, shade(accent, 1.3), 255);
            }
            Form::Broadleaf => {
                let leaves = 3 + (hash(i, 47) % 3) as i32;
                for y in top..16 {
                    put(&mut s, 8, y, shade(base, 0.7), 255);
                }
                for k in 0..leaves {
                    let y = top + k * 2;
                    let side = if k % 2 == 0 { 1 } else { -1 };
                    for dx in 0..=wide.min(4) {
                        for dy in -1..=1 {
                            put(&mut s, 8 + side * dx, y + dy, if dy < 0 { accent } else { base }, 255);
                        }
                    }
                }
            }
            Form::Moss => {
                // A dense low mat first: hashed dots alone can overlap into a
                // nearly empty sprite (index 37 did).
                for x in 4..=11 {
                    put(&mut s, x, 15, base, 255);
                    put(&mut s, x, 14, if x % 3 == 0 { accent } else { shade(base, 0.85) }, 255);
                }
                for x in 5..=10 {
                    put(&mut s, x, 13, if x % 2 == 0 { accent } else { base }, 255);
                }
                for k in 0..8 {
                    let x = 3 + (hash(i, 50 + k) % 10) as i32;
                    let y = 11 + (hash(i, 80 + k) % 3) as i32;
                    put(&mut s, x, y, accent, 255);
                }
            }
            Form::Vine => {
                // Always hangs from the upper half: a short vine left only a
                // handful of pixels.
                let top = top.min(6);
                for y in top..16 {
                    let x = 8 + ((y as f32 * 0.6).sin() * 2.0) as i32;
                    put(&mut s, x, y, shade(base, 0.75), 255);
                    put(&mut s, x + 1, y, base, 255);
                    if y % 2 == 0 {
                        put(&mut s, x - 1, y, accent, 255);
                    }
                }
            }
            Form::Shrub => {
                let c = (8, top + 3);
                let rr = wide.max(3);
                for dx in -rr..=rr {
                    for dy in -rr..=rr {
                        if dx * dx + dy * dy <= rr * rr {
                            let c2 = if (dx + dy) % 3 == 0 { accent } else { base };
                            let hollow = (dx * 7 + dy * 13 + i as i32) % 11 == 0;
                            if !hollow {
                                put(&mut s, c.0 + dx, c.1 + dy, c2, 255);
                            }
                        }
                    }
                }
                for y in c.1 + rr..16 {
                    put(&mut s, 8, y, shade([90, 70, 46], 1.0), 255);
                }
            }
        }
    } else {
        match d.stone {
            Stone::Pebbles => {
                for k in 0..6 {
                    let x = 3 + (hash(i, 60 + k) % 10) as i32;
                    let y = 13 + (hash(i, 70 + k) % 3) as i32;
                    let r = 1 + (hash(i, 90 + k) % 2) as i32;
                    for dx in -r..=r {
                        put(&mut s, x + dx, y, if dx < 0 { base } else { accent }, 255);
                    }
                    put(&mut s, x, y - 1, shade(base, 1.15), 255);
                }
            }
            Stone::Slab => {
                for y in 12..=14 {
                    for x in 2..=13 {
                        put(&mut s, x, y, if y == 12 { accent } else { base }, 255);
                    }
                }
            }
            Stone::Shard => {
                for k in 0..4u64 {
                    let x = 4 + (k * 3) as i32;
                    let tall = 3 + (hash(i, 61 + k) % 6) as i32;
                    for y in 0..tall {
                        put(&mut s, x, 15 - y, if y > tall - 2 { shade(accent, 1.2) } else { base }, 255);
                    }
                }
            }
            Stone::Nodule => {
                let r = 2 + (hash(i, 62) % 3) as i32;
                for dx in -r..=r {
                    for dy in -r..=r {
                        if dx * dx + dy * dy <= r * r {
                            put(&mut s, 8 + dx, 11 + dy, if dx < 0 { base } else { accent }, 255);
                        }
                    }
                }
            }
            Stone::Pile => {
                for k in 0..5 {
                    let x = 3 + (hash(i, 63 + k) % 10) as i32;
                    let y = 14 - (hash(i, 73 + k) % 4) as i32;
                    let r = 1 + (hash(i, 83 + k) % 3) as i32;
                    for dx in -r..=r {
                        put(&mut s, x + dx, y, base, 255);
                    }
                    put(&mut s, x, y - 1, accent, 255);
                }
            }
            Stone::Crust => {
                for x in 2..14 {
                    let y = 12 + ((x as f32 * 0.8).sin() * 2.0) as i32;
                    put(&mut s, x, y, base, 255);
                    if x % 3 == 0 {
                        put(&mut s, x, y - 1, accent, 255);
                    }
                }
            }
        }
    }
    if d.glow {
        // Bioluminescent rim: brighten the outer opaque pixels.
        for px in s.iter_mut() {
            if px[3] == 255 {
                for c in 0..3 {
                    px[c] = px[c].saturating_add(30);
                }
            }
        }
    }
    s
}

/// Composes the four sprites of one packed layer into a TEX_SIZE RGBA layer.
pub fn layer(layer_offset: usize, tex_size: u32) -> Vec<u8> {
    let size = tex_size as usize;
    let half = size / 2;
    let mut out = vec![0_u8; size * size * 4];
    for q in 0..PER_LAYER {
        let index = layer_offset * PER_LAYER + q;
        if index >= COUNT {
            break;
        }
        let sprite = sprite(index);
        let (ox, oy) = ((q % 2) * half, (q / 2) * half);
        for y in 0..half {
            for x in 0..half {
                let src_x = x * 16 / half;
                // Sprites are drawn top-down; plants grow from the first row up.
                let src_y = 15 - y * 16 / half;
                let p = sprite[src_y * 16 + src_x];
                let i = ((oy + y) * size + ox + x) * 4;
                out[i..i + 4].copy_from_slice(&p);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_deterministic_and_layered() {
        assert_eq!(get(7).form, get(7).form);
        assert!(get(0).flora && !get(FLORA).flora);
        assert!((0..COUNT).all(|i| packed(i).0 < LAYERS));
        // Every sprite has opaque pixels and binary alpha. Thin ornaments
        // (short vines, flowers, mushrooms) are legitimately sparse, so this
        // guards against empty art instead of demanding a dense one.
        for i in (0..COUNT).step_by(37) {
            let s = sprite(i);
            let opaque = s.iter().filter(|p| p[3] == 255).count();
            assert!(opaque >= 4, "sprite {i} empty ({opaque} px)");
            assert!(s.iter().all(|p| p[3] == 0 || p[3] == 255));
        }
    }
}
