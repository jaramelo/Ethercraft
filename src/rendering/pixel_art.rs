//! Crisp 32×32 pixel-art terrain layers. Every 64×64 layer is a 32×32 grid
//! of logical pixels (2×2 texels each) shaded from a hue-shifted tone ramp
//! of the material's colour, so terrain reads as hand-placed pixels. All
//! patterns wrap at 32 pixels: neighbouring blocks join without seams.
//! Original procedural art.
use super::blocks_textures::{TextureStyle, TEX_SIZE};
use crate::core::seed::mix64;

/// Logical pixels per side.
pub const N: i32 = 32;

/// Deterministic value in `[0, 1)` for logical pixel `(x, y)` (wrapped).
fn hash(seed: u32, x: i32, y: i32, salt: u32) -> f32 {
    let v = mix64(
        u64::from(seed)
            ^ ((x.rem_euclid(N) as u64) << 8)
            ^ ((y.rem_euclid(N) as u64) << 20)
            ^ (u64::from(salt) << 40),
    );
    (v & 0xFFFF) as f32 / 65_536.0
}

/// Smooth periodic blobs with `cells` features per block, in `[0, 1]`.
fn blob(seed: u32, x: i32, y: i32, cells: i32) -> f32 {
    let p = |v: i32| (v.rem_euclid(N) as f32 + 0.5) / N as f32 * cells as f32;
    let (fx, fy) = (p(x), p(y));
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (wx, wy) = (s(fx - ix as f32), s(fy - iy as f32));
    let corner = |dx: i32, dy: i32| {
        let a = (ix + dx).rem_euclid(cells) as u64;
        let b = (iy + dy).rem_euclid(cells) as u64;
        (mix64(u64::from(seed) ^ 0x9E37 ^ (a << 32) ^ (b << 4)) & 0xFFFF) as f32 / 65_535.0
    };
    let top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * wx;
    let bottom = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * wx;
    top + (bottom - top) * wy
}

/// Two octaves of `blob`: soft clusters with ragged edges.
fn fbm(seed: u32, x: i32, y: i32, cells: i32) -> f32 {
    blob(seed, x, y, cells) * 0.65 + blob(seed ^ 0x51, x, y, cells * 2) * 0.35
}

/// Periodic Voronoi over the 32×32 torus with a `g×g` grid of jittered
/// seeds: `(cell id, distance to nearest seam, offset to own seed)`.
fn voronoi(seed: u32, x: i32, y: i32, g: i32) -> (u32, f32, [f32; 2]) {
    let size = N as f32 / g as f32;
    let (px, py) = (x.rem_euclid(N) as f32 + 0.5, y.rem_euclid(N) as f32 + 0.5);
    let wrap = |d: f32| {
        let d = d.rem_euclid(N as f32);
        if d > N as f32 * 0.5 {
            d - N as f32
        } else {
            d
        }
    };
    let (mut d1, mut d2, mut id, mut off) = (f32::MAX, f32::MAX, 0_u32, [0.0, 0.0]);
    for gx in 0..g {
        for gy in 0..g {
            let h = mix64(u64::from(seed) ^ 0x5EED ^ ((gx as u64) << 16) ^ ((gy as u64) << 32));
            let jx = (h & 0xFF) as f32 / 255.0 * 0.7 + 0.15;
            let jy = ((h >> 8) & 0xFF) as f32 / 255.0 * 0.7 + 0.15;
            let (sx, sy) = ((gx as f32 + jx) * size, (gy as f32 + jy) * size);
            let (dx, dy) = (wrap(px - sx), wrap(py - sy));
            let d = (dx * dx + dy * dy).sqrt();
            if d < d1 {
                d2 = d1;
                d1 = d;
                id = (gx * g + gy) as u32;
                off = [dx / size, dy / size];
            } else if d < d2 {
                d2 = d;
            }
        }
    }
    (id, (d2 - d1) * 0.5, off)
}

/// Seven tones from dark to light, hue-shifted like hand-made pixel art:
/// shadows lean cool, highlights warm. Index 3 is the base colour.
fn ramp(base: [f32; 3]) -> [[f32; 3]; 7] {
    let luma = base[0] * 0.299 + base[1] * 0.587 + base[2] * 0.114;
    let vivid = base.map(|c| (luma + (c - luma) * 1.05).clamp(0.0, 1.0));
    let steps = [0.45, 0.60, 0.78, 0.93, 1.02, 1.10, 1.18];
    let shift = [
        [0.86, 0.92, 1.14],
        [0.91, 0.95, 1.09],
        [0.96, 0.98, 1.04],
        [1.0, 1.0, 1.0],
        [1.02, 1.01, 0.97],
        [1.05, 1.03, 0.93],
        [1.08, 1.05, 0.90],
    ];
    std::array::from_fn(|i| {
        std::array::from_fn(|c| (vivid[c] * steps[i] * shift[i][c] + if i == 6 { 0.04 } else { 0.0 }).clamp(0.0, 1.0))
    })
}

/// Near-white tinted by the material: ice highlights stay the ice's hue.
fn tones_light(base: [f32; 3]) -> [f32; 3] {
    base.map(|c| (c * 0.35 + 0.68).min(1.0))
}

/// A tone index (0 darkest..6 lightest), or an explicit colour.
#[derive(Clone, Copy)]
enum Px {
    Tone(i32),
    Color([f32; 3]),
}

/// Part of a small pebble on a sparse jittered grid of `g×g` slots:
/// `Some(1)` lit top, `Some(0)` body, `Some(-1)` shaded bottom,
/// `Some(-9)` the shadow it casts on the ground just below.
fn pebble(seed: u32, x: i32, y: i32, g: i32, chance: f32) -> Option<i32> {
    let slot = N / g;
    let (x, y) = (x.rem_euclid(N), y.rem_euclid(N));
    let (cx, cy) = (x / slot, y / slot);
    let h = mix64(u64::from(seed) ^ 0x9EB ^ ((cx as u64) << 12) ^ ((cy as u64) << 24));
    if (h & 0xFFFF) as f32 / 65_536.0 >= chance {
        return None;
    }
    let (w, hgt) = (2 + ((h >> 16) % 2) as i32, 2 + ((h >> 17) % 2) as i32);
    let ox = cx * slot + 1 + ((h >> 20) % (slot - w - 1).max(1) as u64) as i32;
    let oy = cy * slot + 1 + ((h >> 28) % (slot - hgt - 2).max(1) as u64) as i32;
    let (dx, dy) = (x - ox, y - oy);
    if dy == hgt && (1..=w).contains(&dx) {
        return Some(-9);
    }
    if !(0..w).contains(&dx) || !(0..hgt).contains(&dy) {
        return None;
    }
    // Rounded: drop the far corners of a 3×3 stone.
    if w == 3 && hgt == 3 && (dx != 1 && dy != 1) && (dx + dy) % 4 == 0 {
        return None;
    }
    Some(if dy == 0 { 1 } else if dy == hgt - 1 { -1 } else { 0 })
}

fn pixel(style: TextureStyle, seed: u32, base: [f32; 3], x: i32, y: i32) -> Px {
    let r = hash(seed, x, y, 1);
    let speck = |tone: i32| {
        if r < 0.018 {
            tone - 1
        } else if r > 0.988 {
            tone + 1
        } else {
            tone
        }
    };
    match style {
        TextureStyle::RegolithDust | TextureStyle::FerricDust | TextureStyle::RadiatedGrit => {
            // Sand: soft dune ripples, scattered grains and a few pebbles.
            let ripple = ((y as f32 + blob(seed, x, 0, 3) * 6.0) / 5.0 * std::f32::consts::TAU).sin();
            let drift = if fbm(seed, x, y, 4) > 0.55 { 4 } else { 3 };
            let tone = drift - i32::from(ripple > 0.75);
            let r2 = hash(seed, x, y, 2);
            if style == TextureStyle::FerricDust && r2 < 0.06 {
                return Px::Color([base[0] * 1.15 + 0.08, base[1] * 0.55, base[2] * 0.40]);
            }
            if style == TextureStyle::RadiatedGrit && r2 < 0.03 {
                return Px::Color([0.72, 1.0, 0.36]);
            }
            match pebble(seed, x, y, 4, 0.30) {
                Some(-9) => return Px::Tone(tone - 1),
                Some(d) => return Px::Color(base.map(|c| ((c * 0.55 + 0.18) * (1.0 + d as f32 * 0.18)).clamp(0.0, 1.0))),
                None => {}
            }
            if r2 > 0.965 {
                return Px::Tone(6);
            }
            Px::Tone(speck(tone))
        }
        TextureStyle::BasaltRock | TextureStyle::ScorchedBasalt | TextureStyle::VolcanicRock | TextureStyle::OreVein => {
            // Stone: irregular slabs with cracked seams, each slab lit from
            // the top-left and mottled inside.
            let g = if style == TextureStyle::ScorchedBasalt { 5 } else { 4 };
            let (id, edge, off) = voronoi(seed, x, y, g);
            let open_seam = hash(seed ^ 0x3A, id as i32, 0, 4) < 0.8;
            if edge < 0.6 && open_seam {
                if style == TextureStyle::VolcanicRock && hash(seed ^ 0xF1, id as i32, 0, 4) < 0.35 && hash(seed, x, y, 4) < 0.6 {
                    let heat = hash(seed, x, y, 5);
                    return Px::Color([1.0, 0.30 + heat * 0.30, 0.05]);
                }
                return Px::Tone(1);
            }
            if edge < 1.6 && open_seam && edge >= 0.6 {
                // Bevel: rim facing the light is bright, the other dark.
                return Px::Tone(if off[0] + off[1] < 0.0 { 5 } else { 2 });
            }
            let slab = 3 + i32::from(hash(seed ^ 0xA1, id as i32, 0, 6) > 0.6) - i32::from(hash(seed ^ 0xA2, id as i32, 0, 6) > 0.75);
            let mottle = fbm(seed ^ id, x, y, 8);
            let tone = slab + i32::from(mottle > 0.70) - i32::from(mottle < 0.28);
            let tone = if style == TextureStyle::ScorchedBasalt { tone - 1 } else { tone };
            if style == TextureStyle::OreVein && hash(seed, x, y, 7) < 0.08 {
                return Px::Color(base.map(|c| (c * 1.8 + 0.12).min(1.0)));
            }
            Px::Tone(speck(tone))
        }
        TextureStyle::CompactedSediment => {
            // Soil: crumbly clumps, dark pores, faint strata and small stones.
            match pebble(seed, x, y, 4, 0.35) {
                Some(-9) => return Px::Tone(1),
                Some(d) => return Px::Color(base.map(|c| ((c * 0.40 + 0.34) * (1.0 + d as f32 * 0.16)).clamp(0.0, 1.0))),
                None => {}
            }
            let wobble = (blob(seed, x, 0, 4) * 3.0) as i32;
            let stratum = (y + wobble).rem_euclid(N) % 11 == 0;
            let clump = fbm(seed, x, y, 6);
            let mut tone = if clump > 0.62 {
                4
            } else if clump < 0.34 {
                2
            } else {
                3
            };
            if stratum {
                tone -= 1;
            }
            // A pore: dark pixel with its lit lip just above.
            if hash(seed, x, y, 9) < 0.045 {
                return Px::Tone(1);
            }
            if hash(seed, x, y + 1, 9) < 0.045 {
                return Px::Tone(tone + 1);
            }
            Px::Tone(speck(tone))
        }
        TextureStyle::IceSheet => {
            let tone = if fbm(seed, x, y, 3) > 0.55 { 5 } else { 4 };
            let crack = |x: i32, y: i32| {
                let (id, edge, _) = voronoi(seed ^ 0x1CE, x, y, 3);
                edge < 0.5 && hash(seed ^ 0x1CE, id as i32, 0, 10) < 0.55
            };
            if crack(x, y) {
                return Px::Color(tones_light(base));
            }
            if crack(x, y - 1) || crack(x - 1, y) {
                return Px::Tone(2);
            }
            // Trapped bubbles.
            if hash(seed, x, y, 12) < 0.02 {
                return Px::Color([0.95, 0.98, 1.0]);
            }
            Px::Tone(if r < 0.06 { tone - 1 } else { tone })
        }
        TextureStyle::CrystalSilica => {
            let (id, edge, off) = voronoi(seed, x, y, 5);
            if edge < 0.5 {
                return Px::Tone(6);
            }
            if hash(seed, x, y, 13) < 0.02 {
                return Px::Color([1.0, 1.0, 1.0]);
            }
            // Facet gradient: lit toward the top-left of every crystal.
            let facet = 2 + (hash(seed ^ 0xC3, id as i32, 0, 14) * 2.99) as i32;
            Px::Tone(facet + i32::from(off[0] + off[1] < -0.2) - i32::from(off[0] + off[1] > 0.3))
        }
        TextureStyle::ToxicMud | TextureStyle::TarSludge => {
            let puddle = |x: i32, y: i32| fbm(seed, x, y, 4) < 0.38;
            if puddle(x, y) {
                if !puddle(x, y - 1) {
                    return Px::Tone(5);
                }
                // Bubbles: a bright ring pixel over a dark core.
                if hash(seed, x, y, 18) < 0.025 {
                    return Px::Tone(6);
                }
                return Px::Tone(if style == TextureStyle::TarSludge { 0 } else { 1 });
            }
            if puddle(x, y + 1) {
                return Px::Tone(2);
            }
            let tone = if fbm(seed ^ 0x77, x, y, 8) > 0.5 { 4 } else { 3 };
            Px::Tone(speck(tone))
        }
        TextureStyle::OrganicTurf => {
            // Grass seen from above: light and dark clumps, blade strokes
            // (dark root, mid stem, light tip) and the odd tiny flower.
            let clump = fbm(seed, x, y, 5);
            let base_tone = if clump > 0.64 {
                4
            } else if clump < 0.32 {
                2
            } else {
                3
            };
            for len in 0..3 {
                let h = hash(seed, x, y + len, 1);
                if h > 0.91 {
                    return Px::Tone(match len {
                        0 => base_tone + 2,
                        1 => base_tone + 1,
                        _ => base_tone - 1,
                    });
                }
            }
            let flower = hash(seed ^ 0xF10, x / 3, y / 3, 15);
            if flower < 0.010 && (x.rem_euclid(3) == 1 || y.rem_euclid(3) == 1) {
                let centre = x.rem_euclid(3) == 1 && y.rem_euclid(3) == 1;
                return Px::Color(if centre { [1.0, 0.86, 0.32] } else if hash(seed, x / 3, y / 3, 16) < 0.5 { [0.98, 0.96, 0.90] } else { [0.88, 0.52, 0.86] });
            }
            Px::Tone(speck(base_tone))
        }
        TextureStyle::ScratchedMetal | TextureStyle::CorrodedSteel => {
            let (px, py) = (x.rem_euclid(16), y.rem_euclid(16));
            if px == 0 || py == 0 {
                return Px::Tone(1);
            }
            if px == 1 || py == 1 {
                return Px::Tone(5);
            }
            if (px == 3 || px == 13) && (py == 3 || py == 13) {
                return Px::Tone(6);
            }
            if (px == 4 || px == 14) && (py == 4 || py == 14) {
                return Px::Tone(1);
            }
            if style == TextureStyle::CorrodedSteel && fbm(seed, x, y, 4) > 0.64 {
                let rust = hash(seed, x, y, 16);
                return Px::Color([0.55 + rust * 0.15, 0.26 + rust * 0.08, 0.12]);
            }
            let plate = 3 + i32::from(hash(seed ^ 0xD4, x / 16, y / 16, 17) > 0.5);
            // Brushed streaks along each plate.
            let streak = hash(seed, 0, y, 19) > 0.8;
            Px::Tone(if streak { plate + 1 } else if r < 0.05 { plate - 1 } else { plate })
        }
    }
}

/// Fresh snow: near-white drifts with cool blue hollows and glints.
fn snow_pixel(seed: u32, x: i32, y: i32) -> [f32; 3] {
    let drift = fbm(seed, x, y, 4);
    let hollow = |x: i32, y: i32| fbm(seed ^ 0x5A, x, y, 3) < 0.30;
    let mut c = if drift > 0.62 {
        [0.97, 0.98, 1.0]
    } else if drift > 0.38 {
        [0.90, 0.93, 0.98]
    } else {
        [0.83, 0.88, 0.96]
    };
    if hollow(x, y) {
        c = [0.76, 0.82, 0.94];
        if !hollow(x, y - 1) {
            c = [0.70, 0.77, 0.91];
        }
    }
    let h = hash(seed, x, y, 31);
    if h > 0.985 {
        c = [1.0, 1.0, 1.0];
    } else if h < 0.02 {
        c = c.map(|v| v * 0.93);
    }
    c
}

fn emit(size: usize, scale: usize, mut color_of: impl FnMut(i32, i32) -> [f32; 3]) -> Vec<u8> {
    let mut pixels = vec![255_u8; size * size * 4];
    for y in 0..N {
        for x in 0..N {
            let rgb = color_of(x, y).map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
            for dy in 0..scale {
                for dx in 0..scale {
                    let i = ((y as usize * scale + dy) * size + x as usize * scale + dx) * 4;
                    pixels[i..i + 3].copy_from_slice(&rgb);
                }
            }
        }
    }
    pixels
}

/// The RGBA8 layer for a terrain material of `style`.
pub fn layer(style: TextureStyle, base: [f32; 3], seed: u32) -> Vec<u8> {
    let tones = ramp(base);
    let size = TEX_SIZE as usize;
    emit(size, size / N as usize, |x, y| match pixel(style, seed, base, x, y) {
        Px::Tone(t) => tones[t.clamp(0, 6) as usize],
        Px::Color(c) => c,
    })
}

/// The RGBA8 layer for lying snow.
pub fn snow(seed: u32) -> Vec<u8> {
    let size = TEX_SIZE as usize;
    emit(size, size / N as usize, |x, y| snow_pixel(seed, x, y))
}

/// Foliage: overlapping leaf clusters lit from above, with irregular gaps
/// (alpha 0) the shader discards. `flowers` sprinkles blossoms of that
/// colour; `glow` makes dark foliage with luminous spore points.
pub fn leaves(tint: [f32; 3], seed: u32, flowers: Option<[f32; 3]>, glow: bool) -> Vec<u8> {
    let tones = ramp(tint.map(|c| (c * 1.10).min(1.0)));
    let size = TEX_SIZE as usize;
    let mut pixels = emit(size, size / N as usize, |x, y| {
        let (id, edge, off) = voronoi(seed, x, y, 10);
        if glow {
            let spark = hash(seed, x, y, 40) < 0.05 && edge > 0.8;
            return if spark { tint.map(|c| (c * 1.3).min(1.0)) } else { [0.05, 0.13, 0.12].map(|c| c * (0.8 + fbm(seed, x, y, 6) * 0.6)) };
        }
        if let Some(petal) = flowers {
            let h = hash(seed ^ 0xB10, x / 2, y / 2, 41);
            if h < 0.07 {
                return if (x + y) % 2 == 0 { petal } else { petal.map(|c| c * 0.8) };
            }
        }
        // Each cluster is lit top-left, shaded bottom-right; seams are dark.
        if edge < 0.5 && hash(seed, x, y, 47) < 0.7 {
            return tones[if clump_shadow(seed, x, y) { 0 } else { 1 }];
        }
        let lit = -(off[0] + off[1]) + (fbm(seed ^ 0x99, x, y, 3) - 0.5) * 0.8;
        let t = 3 + i32::from(lit > 0.25) + i32::from(lit > 0.55) - i32::from(lit < -0.3) + i32::from(hash(seed ^ 0x1EA, id as i32, 0, 42) > 0.7);
        let t = if hash(seed, x, y, 43) > 0.97 { t + 1 } else { t };
        tones[t.clamp(1, 6) as usize]
    });
    // Gaps between clusters let light and the sky through the crown.
    for y in 0..N {
        for x in 0..N {
            if !glow && (fbm(seed ^ 0x6A9, x, y, 8) < 0.13 || hash(seed, x, y, 48) < 0.03) {
                let k = size / N as usize;
                for dy in 0..k {
                    for dx in 0..k {
                        pixels[((y as usize * k + dy) * size + x as usize * k + dx) * 4 + 3] = 0;
                    }
                }
            }
        }
    }
    pixels
}

/// Lower half of each large leaf mass sits in shadow.
fn clump_shadow(seed: u32, x: i32, y: i32) -> bool {
    fbm(seed ^ 0xC1, x, y, 3) < 0.45
}

/// Log faces sampled from the bundled wood art (`default_tree*.png`) and
/// re-shaded with the bark's tone ramp: sides show bark, `top` shows rings.
pub fn wood(tint: [f32; 3], seed: u32, top: bool) -> Vec<u8> {
    let bytes: &[u8] = if top {
        include_bytes!("../../assets/textures/minetest/default_tree_top.png")
    } else {
        include_bytes!("../../assets/textures/minetest/default_tree.png")
    };
    let (width, rgba) = super::blocks_pixel::decode(bytes);
    let luma = |i: usize| f32::from(rgba[i * 4]) * 0.299 + f32::from(rgba[i * 4 + 1]) * 0.587 + f32::from(rgba[i * 4 + 2]) * 0.114;
    let mut sorted: Vec<f32> = (0..rgba.len() / 4).map(luma).collect();
    sorted.sort_by(f32::total_cmp);
    // Ring faces show pale inner wood, not the bark colour.
    let tint = if top { std::array::from_fn(|c| tint[c] * 0.4 + [0.56, 0.42, 0.26][c] * 0.6) } else { tint };
    let tones = ramp(tint);
    // Rolling bark sideways varies it per palette; grain stays seamless.
    let roll = if top { 0 } else { (seed % N as u32) as i32 };
    let size = TEX_SIZE as usize;
    emit(size, size / N as usize, |x, y| {
        let sx = (x + roll).rem_euclid(N) as usize * width / N as usize;
        let sy = y as usize * width / N as usize;
        // Brightness rank → tone: the art's whole range maps onto the ramp.
        let rank = sorted.partition_point(|&v| v < luma(sy * width + sx));
        tones[(rank * 7 / sorted.len()).min(6)]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_art_layers_are_crisp_seamless_and_varied() {
        let styles = [
            TextureStyle::RegolithDust,
            TextureStyle::BasaltRock,
            TextureStyle::VolcanicRock,
            TextureStyle::CompactedSediment,
            TextureStyle::IceSheet,
            TextureStyle::CrystalSilica,
            TextureStyle::ToxicMud,
            TextureStyle::OrganicTurf,
            TextureStyle::CorrodedSteel,
        ];
        let scale = TEX_SIZE as usize / N as usize;
        for style in styles {
            let px = layer(style, [0.55, 0.45, 0.35], 0x1234);
            let at = |x: usize, y: usize| {
                let i = (y * TEX_SIZE as usize + x) * 4;
                [px[i], px[i + 1], px[i + 2]]
            };
            // Each logical pixel is a uniform block.
            assert_eq!(at(2 * scale, 2 * scale), at(2 * scale + scale - 1, 2 * scale + scale - 1), "{style:?} not crisp");
            let mut tones: Vec<[u8; 3]> = (0..N as usize).flat_map(|y| (0..N as usize).map(move |x| (x, y))).map(|(x, y)| at(x * scale, y * scale)).collect();
            tones.sort_unstable();
            tones.dedup();
            assert!(tones.len() >= 4, "{style:?} has only {} tones", tones.len());
        }
        let snow = snow(7);
        assert!(snow.chunks_exact(4).all(|p| p[2] >= p[0]), "snow must stay cool white");
        assert_eq!(hash(7, -1, 3, 0), hash(7, N - 1, 3, 0));
        assert_eq!(voronoi(7, -1, 2, 3).0, voronoi(7, N - 1, 2, 3).0);
        assert_eq!(blob(7, -1, 2, 4), blob(7, N - 1, 2, 4));
    }
}
