//! Final pass over every block layer: all blocks read as 32×32 pixel art.
//! Smooth procedural or photographic albedos are reduced to 32×32 with a
//! small hue-shifted palette; 16×16 art (4×4 texel blocks) is redrawn at
//! 32×32 with Scale2x so diagonals gain real detail instead of fat pixels.
use super::blocks_textures::TEX_SIZE;

/// Logical pixels per side of every block layer.
pub const ART: usize = 32;
/// Palette size for layers that were not drawn as pixel art.
const COLORS: usize = 12;

type Rgba = [u8; 4];

fn downsample(src: &[u8], from: usize, to: usize) -> Vec<Rgba> {
    let k = from / to;
    let binary = src.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255);
    (0..to * to)
        .map(|i| {
            let (x, y) = (i % to, i / to);
            let (mut sum, mut weight, mut alpha) = ([0.0_f32; 3], 0.0_f32, 0.0_f32);
            for dy in 0..k {
                for dx in 0..k {
                    let p = &src[((y * k + dy) * from + x * k + dx) * 4..][..4];
                    let a = f32::from(p[3]) / 255.0;
                    for c in 0..3 {
                        sum[c] += f32::from(p[c]) * a;
                    }
                    weight += a;
                    alpha += a;
                }
            }
            let alpha = alpha / (k * k) as f32;
            let rgb = if weight > 0.0 { sum.map(|c| c / weight) } else { [0.0; 3] };
            let a = if binary {
                if alpha >= 0.5 { 255 } else { 0 }
            } else {
                (alpha * 255.0).round() as u8
            };
            [rgb[0].round() as u8, rgb[1].round() as u8, rgb[2].round() as u8, a]
        })
        .collect()
}

/// True when the 32×32 image is made of uniform 2×2 blocks (16×16 art).
fn is_sixteen(img: &[Rgba]) -> bool {
    let close = |a: Rgba, b: Rgba| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 3);
    (0..16).all(|y| {
        (0..16).all(|x| {
            let p = img[y * 2 * ART + x * 2];
            close(p, img[y * 2 * ART + x * 2 + 1]) && close(p, img[(y * 2 + 1) * ART + x * 2]) && close(p, img[(y * 2 + 1) * ART + x * 2 + 1])
        })
    })
}

/// Scale2x (EPX) on a wrapping 16×16 image → 32×32.
fn scale2x(src: &[Rgba], n: usize) -> Vec<Rgba> {
    let at = |x: isize, y: isize| src[(y.rem_euclid(n as isize) as usize) * n + x.rem_euclid(n as isize) as usize];
    let mut out = vec![[0; 4]; n * n * 4];
    for y in 0..n as isize {
        for x in 0..n as isize {
            let p = at(x, y);
            let (a, b, c, d) = (at(x, y - 1), at(x + 1, y), at(x - 1, y), at(x, y + 1));
            let mut e = [p; 4];
            if c == a && c != d && a != b {
                e[0] = a;
            }
            if a == b && a != c && b != d {
                e[1] = b;
            }
            if d == c && d != b && c != a {
                e[2] = c;
            }
            if b == d && b != a && d != c {
                e[3] = d;
            }
            let (ox, oy, w) = (x as usize * 2, y as usize * 2, n * 2);
            out[oy * w + ox] = e[0];
            out[oy * w + ox + 1] = e[1];
            out[(oy + 1) * w + ox] = e[2];
            out[(oy + 1) * w + ox + 1] = e[3];
        }
    }
    out
}

fn luma(c: [f32; 3]) -> f32 {
    c[0] * 0.299 + c[1] * 0.587 + c[2] * 0.114
}

/// k-means palette (deterministic seeds at luminance quantiles), then a
/// pixel-art grade: darker entries lean cool, lighter ones warm.
fn quantize(img: &mut [Rgba]) {
    let opaque: Vec<[f32; 3]> = img.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]].map(f32::from)).collect();
    if opaque.is_empty() {
        return;
    }
    let mut distinct: Vec<[u8; 3]> = img.iter().filter(|p| p[3] > 0).map(|p| [p[0], p[1], p[2]]).collect();
    distinct.sort_unstable();
    distinct.dedup();
    if distinct.len() <= COLORS + 4 {
        return;
    }
    let mut sorted = opaque.clone();
    sorted.sort_by(|a, b| luma(*a).total_cmp(&luma(*b)));
    let mut centers: Vec<[f32; 3]> = (0..COLORS).map(|i| sorted[(i * 2 + 1) * sorted.len() / (COLORS * 2)]).collect();
    let nearest = |centers: &[[f32; 3]], c: [f32; 3]| {
        (0..centers.len())
            .min_by(|&a, &b| {
                let d = |k: usize| (0..3).map(|i| (centers[k][i] - c[i]).powi(2)).sum::<f32>();
                d(a).total_cmp(&d(b))
            })
            .unwrap_or(0)
    };
    for _ in 0..6 {
        let mut sums = vec![([0.0_f32; 3], 0_u32); COLORS];
        for &c in &opaque {
            let k = nearest(&centers, c);
            for i in 0..3 {
                sums[k].0[i] += c[i];
            }
            sums[k].1 += 1;
        }
        for (center, (sum, n)) in centers.iter_mut().zip(sums) {
            if n > 0 {
                *center = sum.map(|v| v / n as f32);
            }
        }
    }
    let mean = luma(opaque.iter().fold([0.0; 3], |acc, c| [acc[0] + c[0], acc[1] + c[1], acc[2] + c[2]]).map(|v| v / opaque.len() as f32));
    let graded: Vec<[f32; 3]> = centers
        .iter()
        .map(|&c| {
            let l = luma(c);
            // Contrast around the layer mean and a slight saturation lift.
            let t = ((l - mean) / 255.0 * 2.5).clamp(-1.0, 1.0);
            let sat = c.map(|v| l + (v - l) * 1.03);
            let contrast = 1.0 + 0.05 * t.signum() * t.abs().sqrt();
            let tint = if t < 0.0 { [1.0 + 0.05 * t, 1.0 + 0.02 * t, 1.0 - 0.06 * t] } else { [1.0 + 0.03 * t, 1.0 + 0.015 * t, 1.0 - 0.04 * t] };
            std::array::from_fn(|i| (sat[i] * contrast * tint[i]).clamp(0.0, 255.0))
        })
        .collect();
    for p in img.iter_mut().filter(|p| p[3] > 0) {
        let k = nearest(&centers, [p[0], p[1], p[2]].map(f32::from));
        let c = graded[k];
        p[0] = c[0].round() as u8;
        p[1] = c[1].round() as u8;
        p[2] = c[2].round() as u8;
    }
}

/// Rewrites a TEX_SIZE² RGBA layer in place as 32×32 pixel art.
pub fn finish(layer: &mut [u8]) {
    let size = TEX_SIZE as usize;
    if layer.len() != size * size * 4 || size % ART != 0 {
        return;
    }
    let mut img = downsample(layer, size, ART);
    if is_sixteen(&img) {
        let mut small: Vec<Rgba> = (0..16 * 16).map(|i| img[(i / 16) * 2 * ART + (i % 16) * 2]).collect();
        quantize(&mut small);
        img = scale2x(&small, 16);
    } else {
        quantize(&mut img);
    }
    let k = size / ART;
    for (i, p) in img.iter().enumerate() {
        let (x, y) = (i % ART, i / ART);
        for dy in 0..k {
            for dx in 0..k {
                layer[((y * k + dy) * size + x * k + dx) * 4..][..4].copy_from_slice(p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_become_crisp_32px_art_with_a_small_palette() {
        let size = TEX_SIZE as usize;
        // Smooth gradient → ≤ COLORS distinct colours on a 2×2 texel grid.
        let mut smooth: Vec<u8> = (0..size * size).flat_map(|i| [(i % size * 4) as u8, (i / size * 3) as u8, 90, 255]).collect();
        finish(&mut smooth);
        let mut colors: Vec<&[u8]> = smooth.chunks_exact(4).collect();
        colors.sort_unstable();
        colors.dedup();
        assert!(colors.len() <= COLORS, "{} colours", colors.len());
        let k = size / ART;
        assert_eq!(smooth[0..4], smooth[(k - 1) * 4..k * 4]);
        // 16×16 checker art gets Scale2x and keeps binary alpha.
        let mut sixteen: Vec<u8> = (0..size * size)
            .flat_map(|i| {
                let (x, y) = (i % size / (size / 16), i / size / (size / 16));
                if (x + y) % 2 == 0 { [200, 40, 40, 255] } else { [0, 0, 0, 0] }
            })
            .collect();
        finish(&mut sixteen);
        assert!(sixteen.chunks_exact(4).all(|p| p[3] == 0 || p[3] == 255));
    }
}
